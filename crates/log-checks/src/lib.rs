//! SousARC JSONL v1 の合成入力と出力検査。
//! 各出力先を別名で登録し、欠落・禁止値・期待件数を一緒に検査する。
//! 捕捉結果は Debug を実装せず、失敗理由は固定値だけを返す。

mod canary;
mod capture;
#[cfg(unix)]
mod process;

pub use canary::{Canaries, Secrets};
pub use capture::{Capture, Expected, JsonEvent};
#[cfg(unix)]
pub use process::{capture_command, check_cli};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Failure {
  CaptureSet,
  CaptureIo,
  Limit,
  Timeout,
  ExitStatus,
  EmptyMarker,
  ForbiddenValue,
  ForbiddenKey,
  InvalidJsonl,
  ExpectedCount,
  ExpectedBytes,
}
