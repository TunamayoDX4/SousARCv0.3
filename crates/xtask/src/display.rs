//! Terminal display policy for untrusted configuration values. This is
//! intentionally separate from the server's validation of OS variable names.
use std::path::Path;

pub(crate) const HIDDEN: &str = "（非表示）";

pub(crate) fn env_character(ch: char) -> bool {
  ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}

pub(crate) fn visible_env(name: &str) -> bool {
  name.chars().all(env_character)
}

pub(crate) fn visible_text(value: &str) -> bool {
  !value.chars().any(char::is_control)
    && !value.contains("-----BEGIN ")
    && !value.split("://").skip(1).any(|rest| {
      rest
        .split('/')
        .next()
        .is_some_and(|host| host.contains('@'))
        || rest.contains(['?', '#'])
    })
}

pub(crate) fn label(value: &str) -> &str {
  if visible_text(value) { value } else { HIDDEN }
}

pub(crate) fn path(path: &Path) -> String {
  label(&path.to_string_lossy()).to_owned()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn names_and_general_text_have_distinct_display_rules() {
    assert!(visible_env("DB.接続-2_URL"));
    assert!(visible_text("https://example.invalid:9443"));
    assert!(!visible_env("https://example.invalid:9443"));
    assert!(!visible_env("DB=value"));
    for value in [
      "postgresql://user:secret@host/db",
      "path/-----BEGIN PRIVATE KEY-----",
      "https://example.invalid/path?token=test",
      "name\x1b[31m",
      "line\nbreak",
    ] {
      assert!(!visible_env(value));
      assert_eq!(label(value), HIDDEN);
    }
  }
}
