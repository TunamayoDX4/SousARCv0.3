//! OS 管理下の JSONL 閲覧用受渡し。
//!
//! 配備検証済みの役割別コマンドから、専用の Tokio ランタイムで呼ぶ。
//! 原本と管理情報は実行 UID 所有の 0700/0600。絶対パスの専用 root は
//! 管理者が実行 UID 所有、閲覧グループの GID で 0750 に設定し、
//! 同じ所有者・グループの grant.json (0440) を先に用意する。
//! 個人用は 0700/0400。実行 UID と閲覧者を分離する。
//!
//! ```no_run
//! use sousarc_logging::{Code, LoggingSettings, Service, writer::transfer::serve_view};
//! use std::path::Path;
//! async fn view(log: &Path, data: &Path, settings: LoggingSettings) -> Result<(), Code> {
//!   serve_view(Service::Content, settings, log, data, Path::new("/srv/log-view")).await
//! }
//! ```
//!
//! Writer、DB、鍵を開かず、同じ配備の許可対象の役割だけを公開する。
//! 役割別に独立したスナップショットを更新する。参照はその役割の
//! 公開行に限定する。世代は管理情報の順に固定名へまとめる。
//! 同名の既存領域がある場合は拒否する。詳細は [運用手順](transfer/README.md)。

use crate::{Code, LoggingSettings, Service};
use std::path::Path;

#[cfg(target_os = "linux")]
mod source;
#[cfg(target_os = "linux")]
mod view;

/// SIGTERM、SIGINT、SIGHUP で公開を撤去して正常終了する。
/// 許可の変更・失効、上限、読取・公開失敗は固定の診断コードで返す。
pub async fn serve_view(
  service: Service,
  settings: LoggingSettings,
  log: &Path,
  data: &Path,
  view: &Path,
) -> Result<(), Code> {
  #[cfg(target_os = "linux")]
  {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())
      .map_err(|_| Code::LogIo)?;
    let mut interrupt = signal(SignalKind::interrupt())
      .map_err(|_| Code::LogIo)?;
    let mut hangup =
      signal(SignalKind::hangup()).map_err(|_| Code::LogIo)?;
    let stop = Stop::default();
    let worker = stop.0.clone();
    let (log, data, view) =
      (log.to_owned(), data.to_owned(), view.to_owned());
    let mut task = tokio::task::spawn_blocking(move || {
      run(service, settings, &log, &data, &view, worker)
    });
    tokio::select! {
      biased;
      _ = term.recv() => (),
      _ = interrupt.recv() => (),
      _ = hangup.recv() => (),
      result = &mut task => return result.map_err(|_| Code::LogIo)?,
    }
    drop(stop);
    task.await.map_err(|_| Code::LogIo)?
  }
  #[cfg(not(target_os = "linux"))]
  {
    let _ = (service, settings, log, data, view);
    Err(Code::LogIo)
  }
}

#[cfg(target_os = "linux")]
use sousarc_log_reader::{Grant, Permission};
#[cfg(target_os = "linux")]
use std::{
  cell::Cell,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
  },
  time::{Duration, Instant},
};

#[cfg(target_os = "linux")]
#[derive(Default)]
struct Stop(Arc<AtomicBool>);

#[cfg(target_os = "linux")]
impl Drop for Stop {
  fn drop(&mut self) {
    self.0.store(true, Ordering::Release);
  }
}

#[cfg(target_os = "linux")]
struct Session {
  permit: Permission,
  grant: Grant,
  stop: Arc<AtomicBool>,
  started: Cell<Instant>,
  published_until: Cell<Option<crate::Timestamp>>,
}

#[cfg(target_os = "linux")]
impl Session {
  fn current(&self) -> Option<Grant> {
    self.check().ok()?;
    Some(self.grant.clone())
  }

  fn check(&self) -> Result<(), Code> {
    if self.stop.load(Ordering::Acquire)
      || self.permit.checked().is_none()
    {
      return Err(Code::AuditLookupDenied);
    }
    // Bound the entire refresh, including retries, extraction and
    // staging. Keep checking the OLD publication during that work.
    if self.started.get().elapsed() >= Duration::from_secs(3600)
    {
      return Err(Code::LogCapacity);
    }
    if self.published_until.get().is_some_and(|until| {
      !crate::Timestamp::now().is_ok_and(|now| now < until)
    }) {
      return Err(Code::LogRotation);
    }
    Ok(())
  }

  fn begin(&self, output: &mut view::View) -> Result<(), Code> {
    self.started.set(Instant::now());
    if let Some(until) = self.published_until.get()
      && crate::Timestamp::now()
        .map_err(|_| Code::LogRotation)?
        >= until
    {
      // An idle poll reached a retention boundary. Withdraw first,
      // then recompute the surviving rows with a fresh cutoff.
      output.withdraw()?;
      self.published_until.set(None);
    }
    self.check()
  }

  fn delay(&self) -> Result<Duration, Code> {
    let now =
      crate::Timestamp::now().map_err(|_| Code::LogRotation)?;
    let until = self
      .published_until
      .get()
      .unwrap_or(self.grant.expires())
      .min(self.grant.expires());
    let remaining =
      (until.millis() - now.millis()).clamp(0, 200);
    Ok(Duration::from_millis(remaining as u64))
  }
}

#[cfg(target_os = "linux")]
fn run(
  service: Service,
  settings: LoggingSettings,
  log: &Path,
  data: &Path,
  view: &Path,
  stop: Arc<AtomicBool>,
) -> Result<(), Code> {
  settings.validate(service)?;
  let permit = Permission::open(view)
    .map_err(|_| Code::AuditLookupDenied)?;
  let grant =
    permit.current().ok_or(Code::AuditLookupDenied)?;
  if !grant.targets().any(|t| t.service == service) {
    return Err(Code::AuditLookupDenied);
  }
  let session = Session {
    permit,
    grant,
    stop,
    started: Cell::new(Instant::now()),
    published_until: Cell::new(None),
  };
  let mut source =
    source::Source::open(service, settings, log, data, view)?;
  let mut output = view::View::open(&session, service)?;
  let mut integrity_reported = false;
  let result = loop {
    let next = session.begin(&mut output).and_then(|_| {
      output.check()?;
      let published =
        source.refresh_with(&session, |source, export| {
          let conflict = !export.integrity.conflicts.is_empty();
          let expires = source.expires();
          // Until the exchange, protect both the previous output and
          // the rows being staged, even if the new deadline is later.
          let old =
            session.published_until.get().unwrap_or(expires);
          session.published_until.set(Some(old.min(expires)));
          output.publish(&session, export, expires, || {
            source.verify(&session)
          })?;
          session.published_until.set(Some(expires));
          Ok(conflict)
        })?;
      if let Some(conflict) = published {
        if conflict && !integrity_reported {
          crate::diagnose(
            crate::LogWrapperDiagnostic::new(
              Code::AuditIntegrity,
            )
            .service(service),
          );
        }
        integrity_reported = conflict;
      }
      session.check()?;
      session.delay()
    });
    match next {
      Ok(delay) => std::thread::sleep(delay),
      Err(code) => break Err(code),
    }
  };
  output.close()?;
  if session.stop.load(Ordering::Acquire) {
    return Ok(());
  }
  result
}
