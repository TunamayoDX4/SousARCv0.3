//! Local Authority lookup. Only the owner of this exact writer can bind a
//! destination to its audit originals. Other destinations fail closed.
use super::*;
use crate::writer::{Handle, Snapshot, Writer};
use lookup::{Checked, Search, original};
use std::io::{BufRead, BufReader, Read};
use tokio::sync::oneshot;

// Only the local writer can rewind the very same pinned files.
// A custom archive is allowed to provide a single-use stream.
#[derive(Clone, Copy)]
pub(super) enum Source<'a> {
  Local(&'a LocalArchive),
  Custom(&'a dyn Archive),
}

impl Source<'_> {
  pub(super) fn search_limit(self) -> std::time::Duration {
    crate::writer::snapshot_limit(match self {
      Self::Local(local) => {
        Some(local.writer.status().audit_bytes)
      }
      Self::Custom(_) => None,
    })
  }

  pub(super) fn check_lease(self) -> Result<()> {
    match self {
      Self::Local(local) => local.check_lease(),
      Self::Custom(archive) => archive.check_lease(),
    }
  }
}

pub(super) struct LocalArchive {
  writer: Handle,
  site: DestinationId,
  owner: u64,
  held: Mutex<Option<Snapshot>>,
}

/// Keeps the exact authorization, state and physical lease alive until
/// publication. Never persist this value or reuse it for another query.
#[must_use]
pub struct LocalDisclosure<'a> {
  audit: &'a AuditHandle,
  request: &'a Lookup<'a>,
  auth: &'a dyn Authorizer,
  ctx: LogContext,
  archive: LocalArchive,
  frozen: Vec<u8>,
  expiry: Option<u64>,
}

impl LocalDisclosure<'_> {
  /// Consume the proof and release synchronously, with no intervening
  /// await or loss of the archive lease. Failures discard the staged data.
  pub async fn release(
    self,
    publish: impl FnOnce() -> Result<()>,
  ) -> Result<()> {
    self
      .ctx
      .scope(async {
        self
          .audit
          .recheck(
            self.request,
            self.auth,
            Source::Local(&self.archive),
            &self.frozen,
            self.expiry,
          )
          .await?;
        publish()
      })
      .await
  }
}

impl AuditHandle {
  /// Use the single-destination local writer. The caller must independently
  /// verify the requester, approval and operator in `auth`. No record is sent
  /// to the callback before both the durable lookup and the final checks.
  pub async fn lookup_local(
    &self,
    ctx: &LogContext,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
    writer: &Writer,
    page: impl FnMut(&[Record]) -> Result<()> + Send,
  ) -> Result<LookupResult> {
    let archive = self.local_archive(writer)?;
    self
      .lookup_checked(
        ctx,
        request,
        auth,
        Source::Local(&archive),
        page,
      )
      .await
      .map(Checked::result)
  }

  /// Like `lookup_local`, but keep the lease for a final release check
  /// after draining durable reservations and preparing a protected file.
  /// The callback may only stage data until `LocalDisclosure::release`.
  pub async fn lookup_for_release<'a>(
    &'a self,
    ctx: &LogContext,
    request: &'a Lookup<'a>,
    auth: &'a dyn Authorizer,
    writer: &Writer,
    page: impl FnMut(&[Record]) -> Result<()> + Send,
  ) -> Result<LocalDisclosure<'a>> {
    let archive = self.local_archive(writer)?;
    match self
      .lookup_checked(
        ctx,
        request,
        auth,
        Source::Local(&archive),
        page,
      )
      .await?
    {
      Checked::Ready { frozen, expiry, .. } => {
        Ok(LocalDisclosure {
          audit: self,
          request,
          auth,
          ctx: ctx.clone().quiet_db(),
          archive,
          frozen,
          expiry,
        })
      }
      Checked::Outside => Err(Code::AuditExpired),
      Checked::Incomplete => Err(Code::AuditUnavailable),
    }
  }

  fn local_archive(
    &self,
    writer: &Writer,
  ) -> Result<LocalArchive> {
    if !Arc::ptr_eq(&writer.logger().0, &self.0.logger.0)
      || self.0.owner == 0
    {
      return Err(Code::AuditUnavailable);
    }
    Ok(LocalArchive {
      writer: writer.handle(),
      site: self.destination().ok_or(Code::AuditUnavailable)?,
      owner: self.0.owner,
      held: Mutex::new(None),
    })
  }
}

// Validate even excluded lines. The digest binds the two passes
// against in-place changes inside the pinned byte range.
fn scan(
  snapshot: &mut Snapshot,
  cancelled: impl Fn() -> bool,
  mut visit: impl FnMut(&'static str, &[u8]) -> Result<()>,
) -> Result<blake3::Hash> {
  let mut digest = blake3::Hasher::new();
  let mut line = Vec::new();
  for segment in snapshot.segments().map_err(|e| e.code())? {
    segment.resume(0).map_err(|e| e.code())?;
    let file = segment.destination.file_name();
    let mut input = BufReader::new(segment);
    loop {
      if cancelled() {
        return Err(Code::AuditUnavailable);
      }
      line.clear();
      let len = (&mut input)
        .take(MAX_LINE as u64 + 1)
        .read_until(b'\n', &mut line)
        .map_err(|_| Code::AuditUnavailable)?;
      if len == 0 {
        break;
      }
      if len > MAX_LINE || line.last() != Some(&b'\n') {
        return Err(Code::AuditIntegrity);
      }
      digest.update(&line);
      visit(file, &line)?;
    }
    if input.get_ref().position() != input.get_ref().end() {
      return Err(Code::AuditIntegrity);
    }
  }
  snapshot.check().map_err(|_| Code::AuditUnavailable)?;
  Ok(digest.finalize())
}

impl LocalArchive {
  pub(super) async fn read(
    &self,
    site: DestinationId,
    owner: u64,
    mut search: Search,
  ) -> Result<Search> {
    if self.site != site || self.owner != owner {
      return Err(Code::AuditUnavailable);
    }
    let mut snapshot = self
      .writer
      .audit_snapshot()
      .await
      .map_err(|_| Code::AuditUnavailable)?;
    // Keep parsing and the bounded candidate map on the blocking
    // worker. Dropping the receiver on timeout stops the next read.
    let (tx, rx) = oneshot::channel();
    tokio::task::spawn_blocking(move || {
      let result = (|| {
        let first = scan(
          &mut snapshot,
          || tx.is_closed(),
          |file, line| {
            search.candidate(original(file, line)?, line.len())
          },
        )?;
        // A conflicting copy may precede the matching one, or
        // differ only in a field that would exclude it.
        let second = scan(
          &mut snapshot,
          || tx.is_closed(),
          |file, line| search.verify_copy(file, line),
        )?;
        if first != second {
          return Err(Code::AuditIntegrity);
        }
        Ok((snapshot, search))
      })();
      let _ = tx.send(result);
    });
    let (snapshot, search) =
      rx.await.map_err(|_| Code::AuditUnavailable)??;
    let mut held =
      self.held.lock().map_err(|_| Code::AuditUnavailable)?;
    if held.is_some() {
      return Err(Code::AuditIntegrity);
    }
    *held = Some(snapshot);
    Ok(search)
  }

  fn check_lease(&self) -> Result<()> {
    self
      .held
      .lock()
      .map_err(|_| Code::AuditUnavailable)?
      .as_ref()
      .ok_or(Code::AuditUnavailable)?
      .check()
      .map_err(|_| Code::AuditUnavailable)
  }
}
