//! 役割ごとに一つの書込スレッドを起動する。
//! Linux と macOS では開いたディレクトリ FD を固定して列挙し、
//! ファイル操作は親 FD からの相対名で行う。配置検査済みの
//! `Layout::log()` と `Layout::data()` を渡す。
//! Linux ではログだけを役割単位で委任できる。既定は 0700 / 0600。
//! 管理者がログディレクトリを専用の非ゼロ GID と 2750 にした場合、
//! 新たに作る原本はその GID の 0640 とする。既存の 0600 は維持する。
//! ログの設定検証に成功してから `open` を呼ぶ。
//! 検証前の起動診断には固定診断を使う。
//!
//! ```no_run
//! # use sousarc_logging::{writer::Writer, Service, LoggingSettings, EmitFailure, Event, Level, Stage};
//! # use std::{path::Path, time::Duration};
//! # async fn serve(log: &Path, data: &Path) -> Result<(), EmitFailure> {
//! let writer = Writer::open(Service::Authority,
//!   LoggingSettings::for_service(Service::Authority), log, data)?;
//! let logger = writer.logger();
//! let handle = writer.handle();
//! // 両サーバーの実行入口だけで一度登録する。
//! sousarc_logging::subscriber::install()?;
//! logger.install()?;
//! logger.root()?.event(Event::ServiceStart, Level::Info)
//!   .stage(Stage::Start).emit()?;
//! // 受付と定期処理を止め、予約配送と DB 閉鎖を先に終える。
//! let _ = logger.root()?.event(Event::ServiceStop, Level::Info)
//!   .stage(Stage::Stop).emit();
//! writer.shutdown(Duration::from_secs(5)).await?;
//! # Ok(()) }
//! ```
//!
//! `Writer::maintenance` は Authority の保守 CLI 用。
//! 排他競合時は `log-state/maintenance` に引き渡す。
//! ログの失敗と処理結果は独立に扱う。保守 CLI は
//! グローバルな subscriber を登録せず、処理ごとに
//! 新しい root のスコープ内で DB 観測を行う。
//!
//! ```no_run
//! # use sousarc_logging::{writer::Writer, Event, Level, Stage, Outcome, Operation, LoggingSettings, Service};
//! # use std::{path::Path, time::Duration};
//! # async fn reindex(log: &Path, data: &Path) {
//! let settings = LoggingSettings::for_service(Service::Authority);
//! if let Ok(writer) = Writer::maintenance(settings, log, data) {
//!   if let Ok(ctx) = writer.logger().root() {
//!     let job = || ctx.event(Event::JobRun, Level::Info)
//!       .operation(Operation::AdminReindex);
//!     let _ = job().stage(Stage::Start).emit();
//!     ctx.clone().scope(async { /* DB 処理 */ }).await;
//!     let _ = job().stage(Stage::Stop).outcome(Outcome::Success).emit();
//!   }
//!   let _ = writer.shutdown(Duration::from_secs(5)).await;
//! }
//! # }
//! ```
//!
//! K03 の予約配送は `logger.deliver(item).await` の成功後に
//! DB の条件付き削除を行う。書込・同期・容量・受付・停止の
//! 失敗時は予約を維持し、同じ ID で再配送する。
//! 監視側は `handle.status()` で容量、受付、欠落と出力先の状態を読む。
//!
//! 本人照会は予約を先に取得し、次に `handle.audit_snapshot().await`
//! で監査原本を取得する。管理側の全列照合は `handle.snapshot()`。
//! 各区画は `generation` 順の読取専用 FD と取得時の終端を持つ。
//! 全列の保留は30秒。監査専用は容量に応じて30〜180秒。
//! 照会結果を確定する前に `snapshot.check()`、権限、論理期限を
//! 再検査する。原本は管理用の機密情報であり、外部に提供しない。
//! 通常のログ閲覧はサーバーのスナップショットを必要としない。

use crate::{
  Category, EmitFailure, Logger, LoggingSettings, Service,
  Timestamp,
};
use serde::{Deserialize, Serialize};
use std::{
  fs::File,
  io::{self, Read, Seek, SeekFrom},
  path::Path,
  sync::Arc,
  time::{Duration, Instant},
};

mod health;
pub use health::Status;

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub(crate) mod fs;
#[cfg(windows)]
#[path = "writer/windows.rs"]
pub(crate) mod fs;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod maintenance;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod queue;
#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod storage;

/// Keep the standard short hold for general snapshots and small
/// archives. A local audit lookup validates the entire archive twice.
/// This bounds the physical hold only, never the right to disclose.
pub(crate) fn snapshot_limit(
  audit_bytes: Option<u64>,
) -> Duration {
  let seconds = audit_bytes.unwrap_or(0).div_ceil(64 << 20);
  Duration::from_secs(seconds.clamp(30, 180))
}

#[derive(
  Clone,
  Copy,
  Debug,
  Eq,
  Ord,
  PartialOrd,
  Hash,
  PartialEq,
  Serialize,
  Deserialize,
)]
pub enum Destination {
  Full(Category),
  Error,
}

impl Destination {
  pub fn file_name(self) -> &'static str {
    match self {
      Self::Full(category) => category.file_name(),
      Self::Error => "error.log",
    }
  }

  fn audit(self) -> bool {
    matches!(self, Self::Full(category) if category.is_audit())
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Failure {
  Io,
  Invalid,
  Capacity,
  Fragment,
  Sync,
  Rotation,
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
type Result<T, E = Failure> = std::result::Result<T, E>;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Failure {
  fn code(self) -> crate::Code {
    match self {
      Self::Invalid => crate::Code::LogInvalid,
      Self::Capacity => crate::Code::LogCapacity,
      Self::Rotation => crate::Code::LogRotation,
      Self::Io | Self::Fragment | Self::Sync => {
        crate::Code::LogIo
      }
    }
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl From<io::Error> for Failure {
  fn from(_: io::Error) -> Self {
    Self::Io
  }
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
impl From<nix::errno::Errno> for Failure {
  fn from(_: nix::errno::Errno) -> Self {
    Self::Io
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl From<Failure> for EmitFailure {
  fn from(e: Failure) -> Self {
    match e {
      Failure::Invalid => Self::Invalid,
      Failure::Capacity => Self::Full,
      _ => Self::Io,
    }
  }
}

#[cfg(not(any(
  target_os = "linux",
  target_os = "macos",
  windows
)))]
type Result<T, E = EmitFailure> = std::result::Result<T, E>;

/// A bounded, read-only view of the selected role's files.
/// The generation increases across all six destinations.
pub struct Snapshot {
  lease: Arc<Instant>,
  segments: Vec<SegmentReader>,
}

impl Snapshot {
  pub fn check(&self) -> Result<(), EmitFailure> {
    if Instant::now() >= *self.lease {
      return Err(EmitFailure::Timeout);
    }
    Ok(())
  }

  pub fn segments(
    &mut self,
  ) -> Result<&mut [SegmentReader], EmitFailure> {
    self.check()?;
    Ok(&mut self.segments)
  }
}

/// Read ends at the captured byte offset even if the active
/// file grows. A premature EOF is an incomplete lookup.
pub struct SegmentReader {
  pub destination: Destination,
  pub generation: u64,
  pub opened: Timestamp,
  pub closed: Option<Timestamp>,
  pub expires: Timestamp,
  lease: Arc<Instant>,
  file: File,
  end: u64,
  position: u64,
}

impl SegmentReader {
  pub fn end(&self) -> u64 {
    self.end
  }
  pub fn position(&self) -> u64 {
    self.position
  }

  /// Resume only on the same pinned generation. The reader
  /// must supply a previously verified line boundary.
  pub fn resume(
    &mut self,
    position: u64,
  ) -> Result<(), EmitFailure> {
    if Instant::now() >= *self.lease {
      return Err(EmitFailure::Timeout);
    }
    if position > self.end {
      return Err(EmitFailure::Invalid);
    }
    self
      .file
      .seek(SeekFrom::Start(position))
      .map_err(|_| EmitFailure::Io)?;
    self.position = position;
    Ok(())
  }
}

impl Read for SegmentReader {
  fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
    if Instant::now() >= *self.lease {
      return Err(io::ErrorKind::TimedOut.into());
    }
    let limit = (self.end - self.position)
      .min(buffer.len() as u64) as usize;
    if limit == 0 {
      return Ok(0);
    }
    let n = self.file.read(&mut buffer[..limit])?;
    if n == 0 {
      return Err(io::ErrorKind::UnexpectedEof.into());
    }
    self.position += n as u64;
    Ok(n)
  }
}

/// A clone does not own the writer or postpone shutdown.
#[derive(Clone)]
pub struct Handle {
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  queue: Arc<queue::Queue>,
}

impl Handle {
  pub fn status(&self) -> Status {
    #[cfg(any(
      target_os = "linux",
      target_os = "macos",
      windows
    ))]
    return self.queue.status();
    #[cfg(not(any(
      target_os = "linux",
      target_os = "macos",
      windows
    )))]
    Status::default()
  }

  /// Trusted management code only. The caller must apply
  /// authorization and logical expiry to each row.
  pub async fn snapshot(
    &self,
  ) -> Result<Snapshot, EmitFailure> {
    #[cfg(any(
      target_os = "linux",
      target_os = "macos",
      windows
    ))]
    return self.queue.snapshot(false).await;
    #[cfg(not(any(
      target_os = "linux",
      target_os = "macos",
      windows
    )))]
    Err(EmitFailure::Io)
  }

  /// Only the two Authority audit originals. A damaged
  /// unrelated operational file does not block this view.
  pub async fn audit_snapshot(
    &self,
  ) -> Result<Snapshot, EmitFailure> {
    #[cfg(any(
      target_os = "linux",
      target_os = "macos",
      windows
    ))]
    return self.queue.snapshot(true).await;
    #[cfg(not(any(
      target_os = "linux",
      target_os = "macos",
      windows
    )))]
    Err(EmitFailure::Io)
  }
}

#[must_use]
pub struct Writer {
  logger: Logger,
  handle: Handle,
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  done: tokio::sync::oneshot::Receiver<Result<(), EmitFailure>>,
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  thread: Option<std::thread::JoinHandle<()>>,
}

impl Writer {
  /// Synchronous startup before accepting requests. Both
  /// role directories must already exist and belong to the
  /// effective user. On Unix both default to 0700. Linux
  /// also permits 2750 with a nonzero GID for logs only.
  /// Pass validated settings.
  pub fn open(
    service: Service,
    settings: LoggingSettings,
    log: &Path,
    data: &Path,
  ) -> Result<Self, EmitFailure> {
    Self::start(service, settings, log, data, false)
  }

  /// Authority maintenance uses a separate handoff only
  /// for confirmed contention on the role's log directory.
  pub fn maintenance(
    settings: LoggingSettings,
    log: &Path,
    data: &Path,
  ) -> Result<Self, EmitFailure> {
    Self::start(Service::Authority, settings, log, data, true)
  }

  #[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    windows
  )))]
  fn start(
    _: Service,
    _: LoggingSettings,
    _: &Path,
    _: &Path,
    _: bool,
  ) -> Result<Self, EmitFailure> {
    Err(EmitFailure::Io)
  }

  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  fn start(
    service: Service,
    settings: LoggingSettings,
    log: &Path,
    data: &Path,
    maintenance: bool,
  ) -> Result<Self, EmitFailure> {
    let queue =
      Arc::new(queue::Queue::new(service, maintenance));
    let logger = Logger::new(service, settings, queue.clone())?;
    let health =
      health::Health::new(service, queue.status.clone());
    let backend = storage::Backend::open(
      service,
      settings,
      log,
      data,
      maintenance,
      health,
    )?;
    let (tx, done) = tokio::sync::oneshot::channel();
    let run = queue.clone();
    let report_context = logger.clone();
    let thread = std::thread::Builder::new()
      .name("sousarc-log".into())
      .spawn(move || {
        let result = backend.run(&run, &report_context);
        run.close();
        let _ = tx.send(result);
      })
      .map_err(|_| EmitFailure::Io)?;
    Ok(Self {
      logger,
      handle: Handle { queue },
      done,
      thread: Some(thread),
    })
  }

  pub fn logger(&self) -> Logger {
    self.logger.clone()
  }
  pub fn handle(&self) -> Handle {
    self.handle.clone()
  }
  pub fn status(&self) -> Status {
    self.handle.status()
  }

  /// Close all submissions, drain accepted items, sync and
  /// join. On timeout the thread retains its lock until it
  /// finishes. A lost receipt must be retried by the owner.
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  pub async fn shutdown(
    mut self,
    timeout: Duration,
  ) -> Result<(), EmitFailure> {
    self.handle.queue.close();
    let result =
      match tokio::time::timeout(timeout, &mut self.done).await
      {
        Ok(result) => result.map_err(|_| EmitFailure::Io)?,
        Err(_) => {
          crate::diagnose(
            crate::LogWrapperDiagnostic::new(
              crate::Code::StopTimeout,
            )
            .service(self.logger.service()),
          );
          return Err(EmitFailure::Timeout);
        }
      };
    if let Some(thread) = self.thread.take() {
      thread.join().map_err(|_| EmitFailure::Io)?;
    }
    result
  }

  #[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    windows
  )))]
  pub async fn shutdown(
    self,
    _: Duration,
  ) -> Result<(), EmitFailure> {
    Err(EmitFailure::Io)
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
impl Drop for Writer {
  fn drop(&mut self) {
    self.handle.queue.close();
  }
}
