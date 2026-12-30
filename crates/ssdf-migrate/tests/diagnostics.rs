use std::process::Command;

#[test]
fn cli_never_repeats_argv_runtime_or_db_secrets() {
  const PRIVATE: &str = "synthetic-secret";
  for (arguments, expected) in [
    (vec!["--help"], 0),
    (vec![PRIVATE], 2),
    (
      vec!["apply", "--converter", PRIVATE, "--max-bytes", "0"],
      2,
    ),
    (vec!["check"], 1),
  ] {
    let mut child =
      Command::new(env!("CARGO_BIN_EXE_sousarc-ssdf-migrate"));
    #[cfg(unix)]
    {
      use std::os::unix::process::CommandExt;
      child.arg0(PRIVATE);
    }
    let output = child
      .args(arguments)
      .env("SOUSARC_DATABASE_URL", PRIVATE)
      .env("RUST_BACKTRACE", "full")
      .output()
      .unwrap();
    assert_eq!(output.status.code(), Some(expected));
    assert_eq!(output.stderr.is_empty(), expected == 0);
    assert_eq!(output.stdout.is_empty(), expected != 0);
    for bytes in [output.stdout, output.stderr] {
      assert!(
        !bytes
          .windows(PRIVATE.len())
          .any(|v| v == PRIVATE.as_bytes())
      );
    }
  }
}
