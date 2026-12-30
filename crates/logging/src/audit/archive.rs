//! Local Authority lookup. Only the owner of this exact writer can bind a
//! destination to its audit originals. Other destinations fail closed.
use super::*;
use crate::writer::{Handle, Snapshot, Writer};
use std::io::{BufRead, BufReader, Read};
use tokio::sync::mpsc;

struct LocalArchive {
  writer: Handle,
  site: DestinationId,
  owner: u64,
  held: Mutex<Option<Snapshot>>,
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
    if !Arc::ptr_eq(&writer.logger().0, &self.0.logger.0)
      || self.0.owner == 0
    {
      return Err(Code::AuditUnavailable);
    }
    let archive = LocalArchive {
      writer: writer.handle(),
      site: self.destination().ok_or(Code::AuditUnavailable)?,
      owner: self.0.owner,
      held: Mutex::new(None),
    };
    self.lookup(ctx, request, auth, &archive, page).await
  }
}

type Line = (&'static str, Vec<u8>);

// Limit both the individual read and the in-flight buffer. A cancelled
// lookup closes the receiver, unblocking any pending send.
fn scan(
  mut snapshot: Snapshot,
  tx: mpsc::Sender<Line>,
) -> Result<Snapshot> {
  for segment in snapshot.segments().map_err(|e| e.code())? {
    let file = segment.destination.file_name();
    let mut input = BufReader::new(segment);
    loop {
      let mut line = Vec::new();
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
      tx.blocking_send((file, line))
        .map_err(|_| Code::AuditUnavailable)?;
    }
    if input.get_ref().position() != input.get_ref().end() {
      return Err(Code::AuditIntegrity);
    }
  }
  snapshot.check().map_err(|_| Code::AuditUnavailable)?;
  Ok(snapshot)
}

#[async_trait::async_trait]
impl Archive for LocalArchive {
  async fn read(
    &self,
    site: DestinationId,
    owner: u64,
    _: Timestamp,
    _: Timestamp,
    visit: &mut Visit<'_>,
  ) -> Result<()> {
    if self.site != site || self.owner != owner {
      return Err(Code::AuditUnavailable);
    }
    let snapshot = self
      .writer
      .audit_snapshot()
      .await
      .map_err(|_| Code::AuditUnavailable)?;
    let (tx, mut rx) = mpsc::channel(32);
    let task =
      tokio::task::spawn_blocking(move || scan(snapshot, tx));
    while let Some((name, line)) = rx.recv().await {
      visit(name, &line)?;
    }
    let snapshot =
      task.await.map_err(|_| Code::AuditUnavailable)??;
    let mut held =
      self.held.lock().map_err(|_| Code::AuditUnavailable)?;
    if held.is_some() {
      return Err(Code::AuditIntegrity);
    }
    *held = Some(snapshot);
    Ok(())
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
