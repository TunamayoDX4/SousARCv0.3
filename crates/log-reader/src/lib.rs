//! Linux の配備ルートから SousARC JSONL v1 の原本を読む。
//!
//! ```no_run
//! # #[cfg(target_os = "linux")]
//! # fn run() -> Result<(), sousarc_log_reader::Error> {
//! use sousarc_log_reader::*;
//! let deployment = Deployment::open("/srv/sousarc")?;
//! let mut reader = Reader::open(deployment, Query::default(), Mode::Snapshot)?;
//! reader.scan()?;
//! let access = reader.access();
//! let page = reader.page(0, 50)?;
//! if access.current() {
//!     for entry in page.rows {
//!         let _detail = entry.record.code.map(|code| (code.meaning(), code.remedy()));
//!     }
//! }
//! # Ok(())
//! # }
//! ```
//!
//! [Reader] は同期 API。画面・通知・履歴と一緒に [Reader::access] の
//! 戻り値を保持し、採用前・再描画前・休止中にも [Access::current] を
//! 確認する。失効時は旧結果を破棄し、[Reader::scan] で再走査する。
//! [Mode::Follow] は [Reader::poll] で追記と切替を検査する。
//! [Reader::interrupt] は別スレッドで使える。上限・中断時は
//! [Reader::resume] で続行する。保持上限での再開は新しい表示区間を作る。
//! 突合・重複排除は保持中の区間内に限る。
//! [Progress::files] で未検査範囲・保留・各原本の状態を確認する。
//! [Error::Incomplete] は変更や欠落の可能性を表す。通知して再走査する。

#![forbid(unsafe_code)]

mod access;
mod search;

#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod group;
#[cfg(target_os = "linux")]
mod inventory;
#[cfg(target_os = "linux")]
mod lines;
#[cfg(target_os = "linux")]
mod reader;
#[cfg(target_os = "linux")]
mod related;

pub use access::*;
#[cfg(target_os = "linux")]
pub use files::{Deployment, Generation};
#[cfg(target_os = "linux")]
pub use inventory::Access;
#[cfg(target_os = "linux")]
pub use reader::*;
#[cfg(target_os = "linux")]
pub use related::*;
pub use search::*;

use sousarc_log_schema::Invalid;
use std::fmt;

pub const MAX_EVENTS: usize = 4096;
pub const MAX_BYTES: u64 = 256 << 20;
pub const MAX_LINES: u64 = 200_000;
pub const MAX_MEMORY: usize = 64 << 20;
pub const MAX_FILES: usize = 64;
/// 選択した固定名（未作成も含む）と保存世代の合計上限。
pub const MAX_SEGMENTS: usize = 16_384;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
  NotDeployed,
  Denied,
  Revoked,
  InvalidQuery,
  Cancelled,
  Limit,
  Incomplete,
  Invalid(Invalid),
  Absent,
}

impl fmt::Display for Error {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    f.write_str(match self {
      Self::NotDeployed => "配備先または役割が未配備",
      Self::Denied => "閲覧許可なし",
      Self::Revoked => "許可の変更・失効または確認不能",
      Self::InvalidQuery => "検索条件が不正または上限超過",
      Self::Cancelled => "読取を中断",
      Self::Limit => "上限に到達",
      Self::Incomplete => "記録不完全",
      Self::Invalid(e) => return e.fmt(f),
      Self::Absent => "閲覧範囲に参照先なし",
    })
  }
}

impl std::error::Error for Error {}

impl From<Invalid> for Error {
  fn from(value: Invalid) -> Self {
    Self::Invalid(value)
  }
}
