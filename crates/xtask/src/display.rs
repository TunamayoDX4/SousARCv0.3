//! Terminal display policy for untrusted configuration values. This is
//! intentionally separate from the server's validation of OS variable names.
use sousarc_startup::StartupError;
use std::{
  net::{Ipv6Addr, SocketAddrV6},
  path::{Component, Path},
};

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

// A user name or a numeric password can look exactly like a host
// or port before the '@' arrives. Keep URLs masked in free text.
pub(crate) fn visible_input(value: &str) -> bool {
  !value.contains("://") && visible_text(value)
}

#[derive(Clone, Copy)]
pub(crate) enum InputPolicy {
  Text,
  Url,
}

impl InputPolicy {
  pub(crate) fn visible(self, value: &str) -> bool {
    match self {
      Self::Text => visible_input(value),
      Self::Url => {
        visible_text(value)
          && !value.contains(['@', '?', '#'])
          && value.split("://").all(editable_authority)
      }
    }
  }

  pub(crate) fn confirmable(self, value: &str) -> bool {
    match self {
      Self::Text => confirmable_input(value),
      Self::Url => {
        self.visible(value)
          && value.split_once("://").is_some_and(
            |(scheme, rest)| {
              !scheme.is_empty()
                && !rest.is_empty()
                && !rest.starts_with('/')
            },
          )
          && confirmable_input(value)
      }
    }
  }
}

// While editing, a numeric password is indistinguishable from a
// port. Reject the first non-digit after ':' outside an IPv6 literal.
// Leave complete address and port checks until Enter, and server
// restrictions (origins, loopback HTTP, paths) until review.
fn editable_authority(rest: &str) -> bool {
  let authority = rest.split('/').next().unwrap_or_default();
  let digits =
    |port: &str| port.bytes().all(|b| b.is_ascii_digit());
  if let Some(ip) = authority.strip_prefix('[') {
    let (ip, tail) = ip.split_once(']').unwrap_or((ip, ""));
    return ip.bytes().all(|b| {
      b.is_ascii_hexdigit() || matches!(b, b':' | b'.')
    }) && (tail.is_empty()
      || tail.strip_prefix(':').is_some_and(digits));
  }
  authority
    .split_once(':')
    .is_none_or(|(_, port)| digits(port))
}

// On Enter, also reject unfinished user:password pairs in free
// text fields. Only a bracketed IPv6 address or a numeric port
// should introduce a colon in a URL authority without userinfo.
pub(crate) fn confirmable_input(value: &str) -> bool {
  visible_text(value)
    && value.split("://").skip(1).all(|rest| {
      let authority =
        rest.split('/').next().unwrap_or_default();
      if let Some(ip) = authority.strip_prefix('[') {
        return authority.parse::<SocketAddrV6>().is_ok()
          || ip
            .strip_suffix(']')
            .is_some_and(|ip| ip.parse::<Ipv6Addr>().is_ok());
      }
      authority.split_once(':').is_none_or(|(host, port)| {
        !host.is_empty()
          && port.bytes().all(|byte| byte.is_ascii_digit())
          && port.parse::<u16>().is_ok()
      })
    })
}

pub(crate) fn label(value: &str) -> &str {
  if visible_text(value) { value } else { HIDDEN }
}

// Absolute path resolution can collapse "scheme://" into "scheme:/".
// Check components so this also handles normalized paths and skips drive prefixes.
pub(crate) fn path(path: &Path) -> String {
  if path.components().any(|part| {
    matches!(part, Component::Normal(name) if name.to_string_lossy().ends_with(':'))
  }) {
    HIDDEN.to_owned()
  } else {
    label(&path.to_string_lossy()).to_owned()
  }
}

pub(crate) fn config_error(
  error: StartupError,
  file: &Path,
) -> StartupError {
  error.with_config(Path::new(&path(file)))
}

// Layout and permission errors can repeat a path or one of its components
// anywhere in the context chain. Do not attach that chain to the fallback.
pub(crate) fn path_error(
  path: &Path,
  error: anyhow::Error,
  fallback: &str,
) -> anyhow::Error {
  // The underlying operation may have resolved a relative path against
  // a working directory that itself must not appear in the diagnostic.
  let absolute = std::path::absolute(path);
  if self::path(absolute.as_deref().unwrap_or(path)) == HIDDEN
    || !visible_text(&format!("{error:#}"))
  {
    anyhow::anyhow!("{fallback} {}", HIDDEN)
  } else {
    error
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn url_fields_require_complete_ports_only_on_enter() {
    let policy = InputPolicy::Url;
    for url in [
      "https://example.org:9443",
      "https://[2001:db8::1]:8443",
      "http://[::1]:9000/s3/archive",
    ] {
      for end in 0..=url.len() {
        assert!(policy.visible(&url[..end]), "{}", &url[..end]);
      }
      assert!(policy.confirmable(url));
      assert!(!InputPolicy::Text.visible(url));
    }
    for draft in [
      "https:",
      "https://",
      "https://[::",
      "https://[::1]:",
      "https://host:",
      "https://host:65536",
    ] {
      assert!(policy.visible(draft));
      assert!(!policy.confirmable(draft));
    }
    for unsafe_value in [
      "user:password",
      "https://user:password",
      "https://user:1234@host",
      "https://[::1]:password",
      "https://host/path@file",
      "?token=secret",
      "#fragment",
      "https://host/-----BEGIN PRIVATE KEY-----",
      "https://host\r\n",
    ] {
      assert!(!policy.visible(unsafe_value));
      assert!(!policy.confirmable(unsafe_value));
    }
  }

  #[test]
  fn editing_and_confirmation_have_distinct_url_rules() {
    for url in [
      "https://app.example.test",
      "https://app.example.test:9443/path@file",
      "https://[2001:db8::1]",
      "https://[2001:db8::1]:9443",
    ] {
      assert!(!visible_input(url));
      assert!(confirmable_input(url));
      assert_eq!(label(url), url);
    }
    for value in [
      "demo://user:FAKE",
      "demo://user:1234@example.test",
      "demo://user:FAKE@[2001:db8::1]",
      "https://[2001:db8::1]:FAKE",
      "https://app.example.test/path#FAKE",
      "-----BEGIN PRIVATE KEY-----FAKE",
      "file\x1b[31m",
    ] {
      assert!(!visible_input(value));
      assert!(!confirmable_input(value));
    }
  }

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
