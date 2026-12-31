//! テスト専用の比較が両辺を再評価せず、失敗時も値を表示しないことを確認する。
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

#[test]
fn comparisons_borrow_each_operand_once_in_order() {
  #[derive(PartialEq)]
  struct Private(String);
  let mut sequence = Vec::new();
  let mut make = |side, value: &str| {
    sequence.push(side);
    Private(value.into())
  };
  assert_eq!(make(1, "one"), make(2, "one"));
  assert_ne!(make(3, "one"), make(4, "two"));
  assert_eq!(sequence, [1, 2, 3, 4]);
  let retained = Private("one".into());
  assert_eq!(retained, Private("one".into()));
  assert_ne!(retained, Private("two".into()));
}

#[cfg(unix)]
#[test]
fn failed_comparisons_report_the_location_and_omit_both_values()
{
  use sousarc_log_checks::{
    Expected, Secrets, capture_command,
  };
  use std::{env, process::Command, time::Duration};

  let secret = "SYNTHETIC_COMPARISON_VALUE";
  let other = "SYNTHETIC_OTHER_VALUE";
  let mode = "SOUSARC_TEST_COMPARISON_CHILD";
  if let Ok(which) = env::var(mode) {
    let left = String::from(secret);
    let right = String::from(other);
    if which == "equal" {
      assert_eq!(left, right);
    } else {
      assert_ne!(left, secret);
    }
    return;
  }
  let mut secrets = Secrets::default();
  secrets.add(secret).unwrap();
  secrets.add(other).unwrap();
  for (which, message) in [
    ("equal", "expected equal values"),
    ("different", "expected different values"),
  ] {
    let mut command = Command::new(env::current_exe().unwrap());
    command
      .env(mode, which)
      .env("RUST_BACKTRACE", "0")
      .args(["--exact", "failed_comparisons_report_the_location_and_omit_both_values", "--nocapture"]);
    let (status, output) = capture_command(
      &mut command,
      Duration::from_secs(10),
      128 * 1024,
    )
    .unwrap();
    assert_ne!(status, 0);
    output
      .check(
        &["stdout", "stderr"],
        &secrets,
        &["tests/comparison.rs:", message].map(|s| Expected {
          stream: "stderr",
          token: s.as_bytes(),
          count: 1,
        }),
      )
      .unwrap();
  }
}
