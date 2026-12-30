//! SousARC JSONL v1 の閲覧と管理側の照合。
//!
//! # K11 での利用
//!
//! Linux の専用受渡しルートを指定する。管理者が同じ配備に属すると
//! 確認した入力だけを同じセッションに入れる。入力番号は画面表示用で、
//! パスや端末入力を診断に使わない。許可の取得元は OS で保護する。
//!
//! ```no_run
//! # #[cfg(target_os = "linux")]
//! # fn run() -> Result<(), sousarc_log_reader::Error> {
//! use sousarc_log_reader::*;
//! use sousarc_log_schema::{Service, Timestamp};
//! let source = Source::new(1, "/srv/log-view", Service::Content, 1001);
//! let grant = Grant::operational(1, Timestamp::from_millis(2_000_000_000_000).unwrap(),
//!     Timestamp::from_millis(0).unwrap()..Timestamp::from_millis(2_000_000_000_000).unwrap(),
//!     vec![source]);
//! // 実運用では呼ぶたびに管理者の許可を確認し、失効・確認不能なら None。
//! let mut reader = Reader::open(move || Some(grant.clone()), Query::default(), Mode::Snapshot)?;
//! reader.scan()?;
//! let page = reader.page(0, 50)?;
//! for entry in page.rows {
//!     let _detail = entry.record.code.map(|code| (code.meaning(), code.remedy()));
//! }
//! # Ok(())
//! # }
//! ```
//!
//! [Reader] は同期 API。別スレッドで実行し、通知は検索世代付きで最大8件。
//! [Reader::interrupt] は別スレッドから使える。画面移動・更新の直前にも
//! [Reader::check] を呼び、失効時は画面、通知、外部の履歴も破棄する。
//! [Mode::Follow] は500 msごとに [Reader::poll] を呼ぶ。休止中は
//! [Reader::check] を呼び、再開時に poll する。上限・中断時の
//! [Reader::resume] は同じセッション内の続きから読む。
//! バイト数・行数の上限は走査単位、保持数・容量の上限は表示区間単位。
//! 保持上限での再開は新しい区間を作る。衝突検出と重複排除は区間内限定。
//! [Error::Incomplete] は実体変更や欠落の可能性を表す。通知して [Reader::scan]
//! で再走査する。旧カーソルを他のセッションに移さない。
//! 日付逆行のある配備では管理側の作成順を [Reader::with_order] から渡す。
//! 管理情報を取得できないときは区画の作成時刻を使い、順序が曖昧なら
//! 診断を付ける。作成時刻を保持しない複写では順序情報も引き渡す。
//! [Permission] による公開入力では、[Reader::publication] で表示用の
//! 複製に対応する公開範囲を取得し、許可と [Publication::current] を
//! 再表示前に確認する。期限切れや置換時は旧表示を破棄して取得し直す。
//! [Manifest] の系列が継続している場合は追従時に追加分だけを読む。
//! 通常の区画では追従時に変更された区画の読取済み部分を再照合する。一つの区画で
//! 照合範囲が [MAX_BYTES] を超える場合は [Error::Incomplete] を返す。
//! [Progress::lines] は許可範囲内の有効行数、[Progress::matches] は現在の
//! 表示区間の論理件数。未検査、欠落、保留は [Progress::files] で確認する。
//! 参照先の有無を表示するには [Reader::references] を使う。
//!
//! # K12・K13 での利用
//!
//! [extract] は管理者が固定した原本集合に対する読取専用処理。
//! 配送中の予約と保存世代を合わせる場合は予約を先に取得し、
//! その後に各区画の実体と終端を固定する。返された行だけを、
//! 許可した受渡先へ同名で配置する。本人照会や再配送には使用しない。

#![forbid(unsafe_code)]

mod access;
mod extract;
mod group;
mod search;

#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod inventory;
#[cfg(target_os = "linux")]
mod lines;
#[cfg(target_os = "linux")]
mod permission;
#[cfg(target_os = "linux")]
mod publication;
#[cfg(target_os = "linux")]
mod reader;
#[cfg(target_os = "linux")]
mod related;

pub use access::*;
pub use extract::*;
#[cfg(target_os = "linux")]
pub use files::Generation;
#[cfg(target_os = "linux")]
pub use permission::Permission;
#[cfg(target_os = "linux")]
pub use publication::{Manifest, Publication};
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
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
