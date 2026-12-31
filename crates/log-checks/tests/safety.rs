//! 構文検査と出力捕捉の自己検査。実プロセスの結合試験は e2e で行う。

#[path = "../../xtask/src/check_log_output/guard.rs"]
mod guard;

use serde_json::json;
use sousarc_log_checks::{
  Canaries, Capture, Expected, Failure, JsonEvent, Secrets,
};
use std::fs;

const STREAMS: &[&str] = &["stdout", "stderr", "db", "journal"];
const DB: &[u8] = b"{\"event\":\"db.open\"}\n";

// Run the same gate during ordinary workspace tests. Keep diagnostics
// here constant even if a file name itself contains a synthetic secret.
#[test]
fn workspace_output_sites_are_reviewed() {
  let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
    .ancestors()
    .nth(2)
    .unwrap();
  assert!(
    guard::scan(root).is_empty(),
    "run cargo xtask check-log-output"
  );
}

fn capture(db: &[u8], extra: Option<(&str, &[u8])>) -> Capture {
  let mut captured = Capture::default();
  for &stream in STREAMS {
    let mut bytes =
      if stream == "db" { db.to_vec() } else { vec![] };
    if let Some((name, data)) = extra
      && name == stream
    {
      bytes.extend_from_slice(data);
    }
    captured.add(stream, bytes).unwrap();
  }
  captured
}

fn check(
  captured: &Capture,
  secrets: &Secrets,
) -> Result<(), Failure> {
  captured.check(
    STREAMS,
    secrets,
    &[Expected {
      stream: "db",
      token: br#""event":"db.open""#,
      count: 1,
    }],
  )
}

#[test]
fn all_streams_and_exact_counts_are_required() {
  let mut secrets = Secrets::default();
  assert!(secrets.add("") == Err(Failure::EmptyMarker));
  secrets.add("CANARY_17").unwrap();
  let mut clean = capture(DB, None);
  assert!(check(&clean, &secrets).is_ok());
  assert!(clean.add("db", DB) == Err(Failure::CaptureSet));
  assert!(
    clean.check(&["db"], &secrets, &[])
      == Err(Failure::CaptureSet)
  );
  assert!(
    clean.exact("stdout", DB) == Err(Failure::ExpectedBytes)
  );
  assert!(
    check(&capture(b"", None), &secrets)
      == Err(Failure::ExpectedCount)
  );
  assert!(
    check(&capture(DB, Some(("db", DB))), &secrets)
      == Err(Failure::ExpectedCount)
  );
  assert!(
    check(&Capture::default(), &secrets)
      == Err(Failure::CaptureSet)
  );
  clean.add("unexpected", b"".to_vec()).unwrap();
  assert!(check(&clean, &secrets) == Err(Failure::CaptureSet));

  let dir = tempfile::tempdir().unwrap();
  let file = dir.path().join("db.log");
  let mut files = Capture::default();
  assert!(
    files.file("db", &file, 100) == Err(Failure::CaptureIo)
  );
  fs::write(&file, DB).unwrap();
  assert!(
    files.file("db", &file, DB.len() - 1)
      == Err(Failure::Limit)
  );
  files.file("db", &file, DB.len()).unwrap();
  assert!(files.exact("db", DB).is_ok());
}

#[test]
fn transformed_secrets_in_any_stream_are_rejected() {
  let mut secrets = Secrets::default();
  secrets.add("CANARY_17_a+あ/\r\n\x1b").unwrap();
  secrets.add(b"CANARY_18_\xff\x00\x80").unwrap();
  // acceptance.md の値を独立に符号化した期待値。
  let variants: &[&[u8]] = &[
    b"CANARY_17_a+\xe3\x81\x82/\r\n\x1b",
    b"43414e4152595f31375f612be381822f0d0a1b",
    b"43414E4152595F31375F612BE381822F0D0A1B",
    b"Q0FOQVJZXzE3X2Er44GCLw0KGw==",
    b"CANARY_17_a%2B%E3%81%82%2F%0D%0A%1B",
    br"CANARY_17_a+\u3042/\r\n\u001b",
    "CANARY_17_a+あ/\\r\\n\\u001b".as_bytes(),
    b"CANARY_18_\xff\x00\x80",
    b"43414e4152595f31385fff0080",
    b"43414E4152595F31385FFF0080",
    b"Q0FOQVJZXzE4X/8AgA==",
    b"Q0FOQVJZXzE4X_8AgA",
    b"CANARY_18_%FF%00%80",
  ];
  for &payload in variants {
    for &stream in STREAMS {
      let contaminated = capture(DB, Some((stream, payload)));
      assert!(
        check(&contaminated, &secrets)
          == Err(Failure::ForbiddenValue)
      );
    }
  }
}

#[test]
fn independent_inputs_and_fragments_are_detected() {
  let inputs = Canaries::new(17);
  let mut distinct = std::collections::BTreeSet::new();
  for (_, bytes) in inputs.values() {
    assert!(distinct.insert(bytes));
    let dirty = capture(DB, Some(("stdout", bytes)));
    assert!(
      check(&dirty, inputs.secrets())
        == Err(Failure::ForbiddenValue)
    );
  }
  for part in ["front", "middle", "end", "cause", "binary"] {
    let marker = format!("{part}_{:016x}", 17);
    let dirty =
      capture(DB, Some(("stderr", marker.as_bytes())));
    assert!(
      check(&dirty, inputs.secrets())
        == Err(Failure::ForbiddenValue)
    );
  }
  assert!(check(&capture(DB, None), inputs.secrets()).is_ok());
}

#[test]
fn decoded_json_keys_values_and_event_counts_are_checked() {
  let mut secrets = Secrets::default();
  secrets.add("CANARY_17").unwrap();
  let fields = [
    ("event", json!("db.open")),
    ("outcome", json!("success")),
  ];
  let rules = [JsonEvent {
    fields: &fields,
    count: 1,
  }];
  let verify = |bytes: &[u8]| {
    capture(bytes, None).jsonl("db", &secrets, 1, &rules)
  };
  assert!(
    verify(
      b"{\"outcome\":\"success\",\"event\":\"db.open\"}\n"
    )
    .is_ok()
  );
  assert!(verify(DB) == Err(Failure::ExpectedCount));
  assert!(verify(b"") == Err(Failure::ExpectedCount));
  assert!(verify(b"{}\r\n") == Err(Failure::InvalidJsonl));
  assert!(verify(b"{}\n{}") == Err(Failure::InvalidJsonl));
  assert!(
    verify(b"{\"a\":[{\"\\u0063ookie\":\"x\"}]}\n")
      == Err(Failure::ForbiddenKey)
  );
  assert!(
    verify(b"{\"a\":\"\\u0043ANARY_17\"}\n")
      == Err(Failure::ForbiddenValue)
  );
}

#[cfg(unix)]
#[test]
fn process_capture_rejects_leaks_missing_output_limits_and_timeouts()
 {
  use sousarc_log_checks::{capture_command, check_cli};
  use std::{
    os::unix::fs::PermissionsExt, process::Command,
    time::Duration,
  };
  let dir = tempfile::tempdir().unwrap();
  let exe = dir.path().join("test-cli");
  let script = |text: &str| {
    fs::write(&exe, text).unwrap();
    fs::set_permissions(
      &exe,
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
  };
  script(
    "#!/bin/sh\ncase \"$1\" in --help) echo usage;; *) echo invalid >&2; exit 2;; esac\n",
  );
  assert!(check_cli(&exe, b"usage", b"invalid").is_ok());
  for body in [
    "echo usage; echo \"$SOUSARC_ROOT_DIR\"",
    "echo usage; echo SYNTHETIC_PROGRAM",
    "case \"$1\" in --help) echo usage;; *) echo invalid \"$1\" >&2; exit 2;; esac",
    "exit 0",
    "echo usage; echo usage",
    "echo usage; echo unexpected >&2",
    "echo usage; exit 1",
  ] {
    script(&format!("#!/bin/sh\n{body}\n"));
    assert!(check_cli(&exe, b"usage", b"invalid").is_err());
  }
  script(
    "#!/bin/sh\nhead -c 131072 /dev/zero; head -c 131072 /dev/zero >&2; exit 1\n",
  );
  let timeout = Duration::from_secs(5);
  let (code, result) =
    capture_command(&mut Command::new(&exe), timeout, 131072)
      .unwrap();
  assert!(code == 1);
  assert!(result.exact("stdout", &vec![0; 131072]).is_ok());
  assert!(result.exact("stderr", &vec![0; 131072]).is_ok());
  assert!(matches!(
    capture_command(&mut Command::new(&exe), timeout, 100),
    Err(Failure::Limit)
  ));
  script("#!/bin/sh\nkill -TERM $$\n");
  assert!(matches!(
    capture_command(&mut Command::new(&exe), timeout, 100),
    Err(Failure::ExitStatus)
  ));
  script("#!/bin/sh\nprintf 'startup failed\\n' >&2; exit 1\n");
  let (code, failure) =
    capture_command(&mut Command::new(&exe), timeout, 100)
      .unwrap();
  assert!(code == 1);
  assert!(failure.exact("stdout", b"").is_ok());
  assert!(failure.exact("stderr", b"startup failed\n").is_ok());
  script("#!/bin/sh\nsleep 10\n");
  let deadline = Duration::from_millis(50);
  assert!(matches!(
    capture_command(&mut Command::new(&exe), deadline, 100),
    Err(Failure::Timeout)
  ));
}

fn init_git(dir: &std::path::Path) {
  let result = std::process::Command::new("git")
    .args(["init", "-q"])
    .current_dir(dir)
    .output()
    .unwrap();
  assert!(result.status.success());
}

#[test]
fn compilable_crate_is_rejected_only_after_inserting_a_sink() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let file = dir.path().join("lib.rs");
  let valid = r#"
mod sousarc_logging {
  pub struct LogWrapper;
  pub fn emit(_: LogWrapper) {}
}
use sousarc_logging::{LogWrapper, emit};
pub fn send(record: LogWrapper) { emit(record); }
"#;
  for mutation in [
    "",
    "pub fn send_raw(text: &str) { std::eprintln!(\"{text}\"); }",
    "use std::println as display; pub fn show(text: &str) { display!(\"{text}\"); }",
    "#[cfg(test)] pub fn show() { std::dbg!(42); }",
  ] {
    fs::write(&file, format!("{valid}{mutation}")).unwrap();
    let result = std::process::Command::new("rustc")
      .current_dir(dir.path())
      .args([
        "--edition=2024",
        "--crate-type=lib",
        "--emit=metadata",
        "--cfg",
        "test",
        "lib.rs",
      ])
      .output()
      .unwrap();
    assert!(
      result.status.success(),
      "fixture compilation failed"
    );
    let findings = guard::scan(dir.path());
    assert_eq!(findings.is_empty(), mutation.is_empty());
    assert!(
      findings
        .iter()
        .all(|v| v.to_string().ends_with("direct-output"))
    );
  }
}

#[test]
fn approved_inputs_and_private_text_buffers_are_accepted() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("src.rs");
  fs::write(&path, r#"
use sousarc_logging::{emit, LogWrapper, LogWrapperDiagnostic};
#[tracing::instrument(target = "sousarc::scope", skip_all)]
fn observe(event: LogWrapper, diagnostic: LogWrapperDiagnostic) {
  emit(event);
  sousarc_logging::emit_diagnostic(diagnostic);
  let mut text = String::new();
  write!(&mut text, "{}", 42).unwrap();
}
fn main() -> std::process::ExitCode {
  let _ = Args::try_parse();
  std::process::ExitCode::SUCCESS
}
"#).unwrap();
  let findings = guard::scan(dir.path());
  assert!(findings.is_empty(), "valid fixture failed");
}

#[test]
fn main_only_accepts_unit_and_the_standard_exit_code() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("main.rs");
  for source in [
    "fn main() {}",
    "fn main() -> () {}",
    "use std::process::ExitCode as Code; fn main() -> Code { Code::SUCCESS }",
    "type A = ::std::process::ExitCode; type B = A; fn main() -> B { A::SUCCESS }",
    "use std::process as p; type Output = p::ExitCode; fn main() -> Output { p::ExitCode::SUCCESS }",
    "type Unit = (); fn main() -> Unit {}",
  ] {
    fs::write(&path, source).unwrap();
    assert!(guard::scan(dir.path()).is_empty());
  }
  for source in [
    r#"type Output = Result<(), String>; fn main() -> Output { Err("SYNTHETIC".into()) }"#,
    "type ExitCode = Result<(), String>; fn main() -> ExitCode { Ok(()) }",
    "use std::process::ExitCode as Code; mod child { type Code = Result<(), String>; fn main() -> Code { Ok(()) } }",
    "use other::ExitCode as Code; fn main() -> Code { todo!() }",
    "use std::result::Result as Code; fn main() -> Code<(), String> { Ok(()) }",
    "mod other { pub struct ExitCode; } fn main() -> other::ExitCode { todo!() }",
    "mod std { pub mod process { pub struct ExitCode; } } fn main() -> std::process::ExitCode { todo!() }",
    "fn main() -> &std::process::ExitCode { todo!() }",
    "type A = B; type B = A; fn main() -> A { todo!() }",
  ] {
    fs::write(&path, source).unwrap();
    let findings = guard::scan(dir.path());
    assert!(findings.iter().any(|v| {
      let msg = v.to_string();
      msg.ends_with("implicit-cli-output")
        && !msg.contains("SYNTHETIC")
    }));
  }
}

#[test]
fn macro_aliases_are_scoped_to_their_module_and_block() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("lib.rs");
  let output = r#"mod a {
    use std::println as show;
    fn f() { show!("SYNTHETIC"); }
  }"#;
  let text = r#"mod b {
    use std::format as show;
    fn f() { let _ = show!("text"); }
  }"#;
  for source in [
    format!("{output}\n{text}"),
    format!("{text}\n{output}"),
    r#"fn f() {
      use std::println as show;
      { use std::format as show; let _ = show!("text"); }
      show!("SYNTHETIC");
    }"#.into(),
    r#"fn f() {
      { use std::println as format; format!("SYNTHETIC"); }
      let _ = format!("text");
    }"#.into(),
    r#"use std::println as show;
      mod nested {
        use super::*;
        use std::format as show;
        fn f() { let _ = show!("text"); }
      }
      fn f() { show!("SYNTHETIC"); }
    "#.into(),
    r#"use std::format as println;
      fn f() { tokio::select! { v = read() => std::println!("SYNTHETIC"), } }
    "#.into(),
    r#"fn f() {
      tokio::select! { v = read() => { use std::println as format; format!("SYNTHETIC"); } }
    }"#.into(),
  ] {
    fs::write(&path, source).unwrap();
    let findings = guard::scan(dir.path());
    assert_eq!(findings.len(), 1);
    assert!(findings[0].to_string().ends_with("direct-output"));
    assert!(!findings[0].to_string().contains("SYNTHETIC"));
  }
}

#[test]
fn redacted_comparisons_require_the_reviewed_macro_in_scope() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("test.rs");
  let import = "use sousarc_test_assertions::assert_eq_redacted as assert_eq;";
  let compare =
    r#"fn f() { assert_eq!(read(), "SYNTHETIC"); }"#;
  fs::write(&path, format!("{import} {compare}")).unwrap();
  assert!(guard::scan(dir.path()).is_empty());
  for source in [
    format!("mod other {{ {import} }} {compare}"),
    format!("#[cfg(any())] {import} {compare}"),
    format!(
      "{import} fn f() {{ std::assert_eq!(read(), 1); }}"
    ),
    format!(
      "use other::assert_eq_redacted as assert_eq; {compare}"
    ),
    format!(
      "{import} fn f() {{ assert_eq!(read(), dbg!(x)); }}"
    ),
    r#"#[cfg(any())] use std::format as println;
        fn f() { println!("SYNTHETIC"); }"#
      .into(),
  ] {
    fs::write(&path, source).unwrap();
    let findings = guard::scan(dir.path());
    assert!(!findings.is_empty());
    assert!(
      findings
        .iter()
        .all(|v| !v.to_string().contains("SYNTHETIC"))
    );
  }
}

#[test]
fn failed_comparisons_must_not_print_unverified_values() {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("test.rs");
  for source in [
    r#"#[test] fn accidental(){let details=String::from("SYNTHETIC"); assert_eq!(details,"");}"#,
    r#"fn f(raw: &[u8]) { assert_ne!(raw, b"SYNTHETIC"); }"#,
    r#"fn f() { assert_eq!("SYNTHETIC", ""); }"#,
    r#"fn f() { debug_assert_eq!(load(), expected()); }"#,
    r#"fn f() { debug_assert_ne!(record.value, other); }"#,
    r#"fn f() { assert_eq!(unknown, 1); }"#,
    r#"fn f() { assert_ne!(result, Err(Failure::Wrong)); }"#,
    r#"fn f() { assert_eq!(value["size"], 1); }"#,
    r#"fn f() { let n = 1; if let Some(n) = load() { assert_eq!(n, ""); } }"#,
    r#"fn f() { assert_eq!(value["token"], "SYNTHETIC"); }"#,
    r#"fn f() { assert_eq!(Some(details), Some("SYNTHETIC")); }"#,
    r#"fn f() { assert!(ok, "rejected {details:?}"); }"#,
    r#"fn f() { assert!(ok, "rejected {}", details); }"#,
    r#"fn f() { assert_eq!(n.len(), 2, "{details}"); }"#,
    r#"use std::assert_ne as compare; fn f() { compare!(a, b); }"#,
    r#"fn f() { tokio::select! { v = read() => std::assert_eq!(v, "SYNTHETIC"), } }"#,
    r#"use std::format as assert_eq; fn f() { tokio::select! { v = read() => std::assert_eq!(v, "SYNTHETIC"), } }"#,
  ] {
    fs::write(&path, source).unwrap();
    let findings = guard::scan(dir.path());
    assert!(findings.iter().any(|v| {
      let msg = v.to_string();
      msg.ends_with("diagnostic-replay")
        && !msg.contains("SYNTHETIC")
    }));
  }
  fs::write(
    &path,
    r#"
    const LIMIT: usize = 4;
    enum State { Ready, Done }
    fn ready() -> State { State::Ready }
    fn f(count: usize, state: State, details: String) {
      let actual = ready();
      assert_eq!(actual, State::Ready);
      assert_eq!(count, 2);
      assert_eq!(details.len(), LIMIT);
      assert_eq!(details.contains("key"), false);
      assert_eq!(response.status(), StatusCode::OK);
      assert_ne!(state, State::Ready);
      debug_assert_eq!(Some(State::Done), Some(State::Done));
      assert!(details == "", "unexpected text");
    }
  "#,
  )
  .unwrap();
  assert!(guard::scan(dir.path()).is_empty());
}

#[test]
fn failed_boolean_check_keeps_the_value_out_of_the_test_report()
{
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  fs::write(
    dir.path().join("test.rs"),
    r#"
    #[test] fn accidental() {
      let details = String::from("SYNTHETIC");
      assert!(details == "", "unexpected text");
    }
  "#,
  )
  .unwrap();
  assert!(guard::scan(dir.path()).is_empty());
  let compiled = std::process::Command::new("rustc")
    .current_dir(dir.path())
    .args([
      "--edition=2024",
      "--test",
      "test.rs",
      "-o",
      "fixture",
    ])
    .output()
    .unwrap();
  assert!(compiled.status.success());
  let failed =
    std::process::Command::new(dir.path().join("fixture"))
      .env("RUST_BACKTRACE", "0")
      .output()
      .unwrap();
  assert!(!failed.status.success());
  let report = [failed.stdout, failed.stderr].concat();
  let report = String::from_utf8_lossy(&report);
  assert!(report.contains("unexpected text"));
  assert!(!report.contains("SYNTHETIC"));
}

#[test]
fn prohibited_mutations_fail_at_the_definition_without_replaying_source()
 {
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let path = dir.path().join("tests/hidden.rs");
  fs::create_dir_all(path.parent().unwrap()).unwrap();
  let cases = [
    ("direct-output", "fn f(){ println!(\"SECRET\"); }"),
    ("direct-output", "fn f(){ std::eprint!(\"SECRET\"); }"),
    ("direct-output", "fn f(){ dbg!(secret); }"),
    (
      "direct-output",
      "use std::{println as out}; fn f(){ out!(\"SECRET\"); }",
    ),
    ("direct-output", "pub use std::eprintln as output;"),
    (
      "direct-output",
      "fn f(){ let stream = std::io::stderr; stream(); }",
    ),
    (
      "direct-output",
      "fn f(){ std::io::stdout().lock().write_all(data); }",
    ),
    (
      "direct-output",
      "fn f(){ let _ = vec![Some(eprintln!(\"SECRET\"))]; }",
    ),
    (
      "direct-output",
      "#[cfg(feature=\"test\")] fn f(){ println!(\"SECRET\"); }",
    ),
    (
      "unapproved-write",
      "fn f(){ let mut log = writer(); writeln!(log, \"SECRET\"); }",
    ),
    (
      "unapproved-write",
      "fn f(){ unsafe { libc::write(2, data, size); } }",
    ),
    (
      "unapproved-write",
      "use nix::unistd::write as send; fn f(){ send(fd, data); }",
    ),
    (
      "unapproved-write",
      "fn f(){ std::io::Write::write_all(&mut sink, data); }",
    ),
    (
      "unapproved-write",
      "fn f(){ let mut text = String::new(); let mut text = sink(); write!(text, \"SECRET\"); }",
    ),
    (
      "tracing-output",
      "fn f(){ tracing::event!(Level::ERROR, ?error); }",
    ),
    (
      "tracing-output",
      "use tracing::info as audit; fn f(){ audit!(%secret); }",
    ),
    (
      "tracing-output",
      "use log as l; fn f(){ l::log!(Level::Debug, \"SECRET\"); }",
    ),
    (
      "tracing-output",
      "fn f(){ tracing::info_span!(\"scope\", %secret); }",
    ),
    (
      "tracing-output",
      "fn f(){ tracing_subscriber::fmt().init(); }",
    ),
    ("tracing-output", "fn f(){ span.record_all(&raw); }"),
    ("tracing-output", "fn f(){ log::set_logger(&logger); }"),
    ("unsafe-instrument", "#[tracing::instrument] fn f(){}"),
    (
      "unsafe-instrument",
      "#[tracing::instrument(skip_all)] fn f(){}",
    ),
    (
      "unsafe-instrument",
      "#[tracing::instrument(target=\"sousarc::scope\", skip_all, ret)] fn f(){}",
    ),
    (
      "unsafe-instrument",
      "#[tracing::instrument(target=\"sousarc::scope\", skip_all, err)] fn f(){}",
    ),
    (
      "unsafe-instrument",
      "#[tracing::instrument(target=\"sousarc::scope\", skip_all, fields(user=%user))] fn f(){}",
    ),
    (
      "unsafe-instrument",
      "#[cfg_attr(test, tracing::instrument(target=\"wrong\", skip_all))] fn f(){}",
    ),
    (
      "unsafe-instrument",
      "use tracing::instrument as trace; #[trace(skip_all)] fn f(){}",
    ),
    (
      "unsafe-instrument",
      r#"use tracing::instrument; #[instrument(target="sousarc::scope",skip_all)] fn f(){}"#,
    ),
    (
      "unsafe-instrument",
      r#"#[tracing::instrument(target="sousarc::scope", skip_all, parent=parent)] fn f(){}"#,
    ),
    (
      "tracing-output",
      r#"fn f(){ tracing::span!(Level::TRACE, "scope"); }"#,
    ),
    (
      "unreviewed-generation",
      r#"#[cfg_attr(test, path="not-scanned.txt")] mod external;"#,
    ),
    (
      "unreviewed-generation",
      r#"#[path="../outside.rs"] mod external;"#,
    ),
    (
      "unreviewed-generation",
      "include!(concat!(env!(\"OUT_DIR\"), \"/file.rs\"));",
    ),
    (
      "unreviewed-generation",
      "fn gen(){ std::fs::write(dir.join(\"generated.rs\"), code); }",
    ),
    (
      "unreviewed-generation",
      "macro_rules! output { () => { println!(\"SECRET\") } }",
    ),
    (
      "unreviewed-generation",
      "#[derive(SecretGenerator)] struct X;",
    ),
    (
      "unreviewed-macro",
      "fn f(){ other::unknown!(\"SECRET\"); }",
    ),
    (
      "unapproved-attribute",
      "#[allow(clippy::disallowed_macros)] fn f(){}",
    ),
    ("untyped-output", "fn f(){ emit(\"SECRET\"); }"),
    ("untyped-output", "fn f(user: User){ emit(user); }"),
    (
      "untyped-output",
      "fn f(read_record: Record){ emit(read_record); }",
    ),
    (
      "untyped-output",
      "fn f(error: Error){ emit_diagnostic(error); }",
    ),
    (
      "untyped-output",
      "fn f(){ let LogWrapper = user; emit(LogWrapper); }",
    ),
    (
      "untyped-output",
      "fn f(){ /* LogWrapper */ emit(format!(\"{error:?}\")); }",
    ),
    (
      "untyped-output",
      "use sousarc_logging::LogWrapper; fn f(value: LogWrapper){ emit(&value); }",
    ),
    (
      "untyped-output",
      "use sousarc_logging::{emit as send, LogWrapper}; fn f(value: String){ send(value); }",
    ),
    ("untyped-output", "fn f(){ raw.emit(); }"),
    ("untyped-output", "fn f(){ raw.observe(); }"),
    (
      "untyped-output",
      "fn f(){ sousarc_logging::observe(error); }",
    ),
    (
      "untyped-output",
      "fn f(){ sousarc_logging::diagnose(error); }",
    ),
    (
      "unsafe-wrapper-api",
      "pub struct LogWrapper { value: String }",
    ),
    (
      "unsafe-wrapper-api",
      "#[derive(Debug)] pub struct LogWrapper;",
    ),
    (
      "unsafe-wrapper-api",
      "impl LogWrapper {pub fn user(self, v: User){}}",
    ),
    ("unsafe-wrapper-api", "pub fn emit(value: User) {}"),
    (
      "unsafe-wrapper-api",
      "pub fn emit<T: std::fmt::Display>(value: T) {}",
    ),
    (
      "unsafe-wrapper-api",
      "pub struct LogWrapper { pub data: String }",
    ),
    (
      "unsafe-wrapper-api",
      "impl LogWrapper { pub fn from_text(text: &str) -> Self { todo!() } }",
    ),
    (
      "unsafe-wrapper-api",
      "impl<T> From<T> for LogWrapper { fn from(value: T) -> Self { todo!() } }",
    ),
    (
      "unsafe-wrapper-api",
      "#[derive(Deserialize)] pub struct LogWrapper;",
    ),
    (
      "unsafe-wrapper-api",
      "fn f(){ let _ = LogWrapper { data: raw }; }",
    ),
    (
      "implicit-cli-output",
      "fn main() -> anyhow::Result<()> { Ok(()) }",
    ),
    ("implicit-cli-output", "fn f(){ Args::parse(); }"),
    ("implicit-cli-output", "fn f(){ error.exit(); }"),
    ("implicit-cli-output", "fn f(){ error.print(); }"),
    (
      "inherited-child-output",
      "fn f(){ Command::new(\"child\").spawn(); }",
    ),
    (
      "inherited-child-output",
      "fn f(){ let mut command = Command::new(\"child\"); command.status(); }",
    ),
    ("panic-hook", "fn f(){ std::panic::take_hook(); }"),
    (
      "diagnostic-replay",
      r#"fn f(){ panic!("received {private:?}"); }"#,
    ),
    (
      "diagnostic-replay",
      r#"fn f(){ tokio::select!{ x = future => panic!("{x:?}"), } }"#,
    ),
    (
      "diagnostic-replay",
      r#"fn f(){ tokio::select!{ x = future => assert_eq!(x.stderr, b""), } }"#,
    ),
    (
      "diagnostic-replay",
      r#"fn f(){ assert!(!error.is_empty(), "{error}"); }"#,
    ),
    (
      "diagnostic-replay",
      r#"fn f(){ assert!(ok, "{}", String::from_utf8_lossy(&result.stderr)); }"#,
    ),
    (
      "unsafe-instrument",
      r#"#[tracing::instrument(skip_all, target="sousarc::scope",fields(x=?value))] fn f(){}"#,
    ),
    (
      "diagnostic-replay",
      "fn f(){ assert_eq!(output.stderr, b\"SECRET\"); }",
    ),
  ];
  for (reason, source) in cases {
    fs::write(&path, format!("// SECRET\n{source}\n")).unwrap();
    let findings = guard::scan(dir.path());
    let messages: Vec<_> =
      findings.iter().map(ToString::to_string).collect();
    assert!(
      messages
        .iter()
        .any(|msg| msg.starts_with("tests/hidden.rs:2:")
          && msg.ends_with(reason)),
      "mutation rejected by the wrong rule"
    );
    assert!(
      messages.iter().all(|msg| !msg.contains("SECRET")),
      "mutation echoed source"
    );
  }
}

#[test]
fn tracked_missing_ignored_generated_and_unreadable_files_fail()
{
  let dir = tempfile::tempdir().unwrap();
  init_git(dir.path());
  let root = dir.path();
  fs::write(root.join(".gitignore"), "generated/\n").unwrap();
  fs::create_dir(root.join("generated")).unwrap();
  fs::write(
    root.join("generated/new.rs"),
    "fn f(){ println!(\"SECRET\"); }",
  )
  .unwrap();
  fs::write(
    root.join("build.rs"),
    "fn main(){ eprintln!(\"SECRET\"); }",
  )
  .unwrap();
  fs::write(root.join("broken.rs"), "fn SECRET( {").unwrap();
  fs::write(root.join("invalid.rs"), b"\xff").unwrap();
  fs::write(root.join("missing.rs"), "fn f(){}").unwrap();
  let result = std::process::Command::new("git")
    .args(["add", "missing.rs"])
    .current_dir(root)
    .output()
    .unwrap();
  assert!(result.status.success());
  fs::remove_file(root.join("missing.rs")).unwrap();
  let findings = guard::scan(root);
  let messages: Vec<_> =
    findings.iter().map(ToString::to_string).collect();
  for (path, reason) in [
    ("generated/new.rs", "direct-output"),
    ("build.rs", "direct-output"),
    ("broken.rs", "source-parse"),
    ("invalid.rs", "source-read"),
    ("missing.rs", "source-read"),
  ] {
    assert!(messages.iter().any(
      |msg| msg.starts_with(path) && msg.ends_with(reason)
    ));
  }
  assert!(messages.iter().all(|msg| !msg.contains("SECRET")));
}
