use syn::{Expr, Path, Type};

pub const OUTPUT: &str = "direct-output";
pub const WRITE: &str = "unapproved-write";
pub const TRACING: &str = "tracing-output";
pub const ATTRIBUTE: &str = "unapproved-attribute";
pub const INSTRUMENT: &str = "unsafe-instrument";
pub const GENERATION: &str = "unreviewed-generation";
pub const MACRO: &str = "unreviewed-macro";
pub const EMIT: &str = "untyped-output";
pub const API: &str = "unsafe-wrapper-api";
pub const CLI: &str = "implicit-cli-output";
pub const PROCESS: &str = "inherited-child-output";
pub const HOOK: &str = "panic-hook";
pub const ASSERTION: &str = "diagnostic-replay";

pub fn name(path: &Path) -> String {
  path
    .segments
    .iter()
    .map(|part| {
      let ident = part.ident.to_string();
      ident.trim_start_matches("r#").to_owned()
    })
    .collect::<Vec<_>>()
    .join("::")
}

pub fn leaf(path: &str) -> &str {
  path.rsplit("::").next().unwrap_or_default()
}

/// 直接出力の別名・関数ポインタ・再公開にも同じ規則を適用する。
pub fn sink(path: &str) -> Option<&'static str> {
  match leaf(path) {
    "print" | "println" | "eprint" | "eprintln" | "dbg"
    | "stdout" | "stderr" | "_print" | "_eprint"
    | "dprintf" | "fprintf" | "printf" | "puts" | "putchar"
    | "print_help" | "print_long_help" | "print_version"
    | "print_long_version" | "Stdout" | "Stderr"
    | "StdoutLock" | "StderrLock" => Some(OUTPUT),
    "write" | "writeln" | "write_fmt" | "write_all"
    | "write_vectored" | "write_all_vectored" | "write_str"
    | "write_char" | "write_buf" | "writev" | "write_bytes"
    | "from_raw_fd" | "from_raw_handle" | "dup" | "dup2"
    | "dup3" | "STDOUT_FILENO" | "STDERR_FILENO"
    | "sendfile" | "write_console" | "WriteConsoleW"
    | "WriteFile" => Some(WRITE),
    "trace_span" | "debug_span" | "info_span" | "warn_span"
    | "error_span" | "set_global_default" | "set_default"
    | "with_default" | "set_logger" | "set_boxed_logger"
    | "set_logger_racy" | "set_max_level" | "LogTracer"
    | "EnvFilter" | "TraceLayer" | "SubscriberInitExt"
    | "try_init" | "connection_verbose" | "key_log"
    | "KeyLogFile" | "record_all" | "record_debug"
    | "on_event" | "on_record" | "tracing_subscriber"
    | "tracing_log" => Some(TRACING),
    "emit" | "emit_diagnostic" | "diagnose" | "log_event" => {
      Some(EMIT)
    }
    "exit"
    | "get_matches"
    | "get_matches_from"
    | "get_matches_from_mut"
    | "parse_from"
    | "parse_from_mut"
    | "update_from" => Some(CLI),
    "take_hook" | "set_hook" | "update_hook" | "panic_any"
    | "resume_unwind" => Some(HOOK),
    "inherit" | "exec" => Some(PROCESS),
    "include"
    | "macro_rules"
    | "global_asm"
    | "asm"
    | "proc_macro"
    | "proc_macro_attribute"
    | "proc_macro_derive"
    | "macro_export"
    | "macro_use" => Some(GENERATION),
    _ if path.starts_with("tracing_subscriber::")
      || path.starts_with("tracing_log::")
      || path.starts_with("log::")
      || path.starts_with("tracing::event::")
      || path.starts_with("tracing::dispatcher::")
      || path.starts_with("tracing::subscriber::") =>
    {
      Some(TRACING)
    }
    _ if path.starts_with("tracing::")
      && matches!(
        leaf(path),
        "trace"
          | "debug"
          | "info"
          | "warn"
          | "error"
          | "event"
          | "span"
          | "record"
          | "instrument"
      ) =>
    {
      Some(TRACING)
    }
    _ if path.ends_with("::Parser::parse") => Some(CLI),
    _ => None,
  }
}

/// マクロの追加は名前と用途のレビューを要求する。外部の同名マクロを許可しない。
pub fn macro_rule(path: &str) -> Option<&'static str> {
  // These two test macros only compare borrowed operands. Their
  // definitions are pinned, like all macro_rules!, in approved.tsv.
  if matches!(
    path,
    "sousarc_test_assertions::assert_eq_redacted"
      | "sousarc_test_assertions::assert_ne_redacted"
  ) {
    return None;
  }
  let short = path
    .strip_prefix("std::")
    .or_else(|| path.strip_prefix("core::"))
    .unwrap_or(path);
  match short {
    "assert"
    | "assert_eq"
    | "assert_ne"
    | "debug_assert"
    | "debug_assert_eq"
    | "debug_assert_ne"
    | "panic"
    | "unreachable"
    | "todo"
    | "unimplemented"
    | "matches"
    | "format"
    | "format_args"
    | "vec"
    | "cfg"
    | "concat"
    | "env"
    | "option_env"
    | "stringify"
    | "line"
    | "column"
    | "file"
    | "module_path"
    | "include_bytes"
    | "include_str"
    | "compile_error"
    | "anyhow"
    | "anyhow::anyhow"
    | "bail"
    | "anyhow::bail"
    | "ensure"
    | "anyhow::ensure"
    | "json"
    | "serde_json::json"
    | "tokio::join"
    | "tokio::try_join"
    | "tokio::pin"
    | "tokio::select"
    | "tokio::task_local"
    | "thread_local"
    | "time::macros::format_description"
    | "uuid::uuid"
    | "syn::Token"
    | "syn::parse_quote" => None,
    "execute" | "queue" | "crossterm::execute"
    | "crossterm::queue" => Some(OUTPUT),
    "trace" | "debug" | "info" | "warn" | "error" | "log"
    | "event" | "span" => Some(TRACING),
    "write" | "writeln" => Some(WRITE),
    _ => Some(sink(path).unwrap_or(MACRO)),
  }
}

pub fn attribute(path: &str) -> bool {
  matches!(
    path,
    "cfg"
      | "cfg_attr"
      | "derive"
      | "doc"
      | "allow"
      | "deny"
      | "forbid"
      | "warn"
      | "expect"
      | "must_use"
      | "repr"
      | "non_exhaustive"
      | "path"
      | "inline"
      | "cold"
      | "deprecated"
      | "test"
      | "ignore"
      | "should_panic"
      | "tokio::main"
      | "tokio::test"
      | "async_trait"
      | "async_trait::async_trait"
      | "wasm_bindgen"
      | "serde"
      | "error"
      | "source"
      | "from"
      | "transparent"
      | "command"
      | "arg"
      | "group"
      | "default"
      | "link"
  )
}

pub fn derive(path: &str) -> bool {
  matches!(
    path,
    "Debug"
      | "Clone"
      | "Copy"
      | "Default"
      | "PartialEq"
      | "Eq"
      | "PartialOrd"
      | "Ord"
      | "Hash"
      | "Deserialize"
      | "Serialize"
      | "serde::Deserialize"
      | "serde::Serialize"
      | "Parser"
      | "Subcommand"
      | "Args"
      | "ValueEnum"
      | "clap::Args"
      | "clap::Parser"
      | "clap::ValueEnum"
      | "clap::Subcommand"
      | "thiserror::Error"
  )
}

pub fn wrapper(name: &str) -> bool {
  matches!(name, "LogWrapper" | "LogWrapperDiagnostic")
}

pub fn type_name(ty: &Type) -> Option<String> {
  match ty {
    Type::Path(ty) if ty.qself.is_none() => {
      Some(name(&ty.path))
    }
    Type::Reference(ty) => type_name(&ty.elem),
    _ => None,
  }
}

pub fn expression_path(expr: &Expr) -> Option<String> {
  match expr {
    Expr::Path(expr) => Some(name(&expr.path)),
    Expr::Paren(expr) => expression_path(&expr.expr),
    Expr::Group(expr) => expression_path(&expr.expr),
    _ => None,
  }
}
