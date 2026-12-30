use crate::{Failure, Secrets};
use serde_json::Value;
use std::{
  collections::BTreeMap, fs::File, io::Read, path::Path,
};

/// 先に全出力先を check で照合する。空の出力と未採取を区別する。
#[derive(Default)]
pub struct Capture {
  streams: BTreeMap<String, Vec<u8>>,
}

pub struct Expected<'a> {
  pub stream: &'a str,
  pub token: &'a [u8],
  pub count: usize,
}

/// 合成試験で照合するフィールド。複数の条件は同じ行に必要。
pub struct JsonEvent<'a> {
  pub fields: &'a [(&'a str, Value)],
  pub count: usize,
}

impl Capture {
  pub fn add(
    &mut self,
    stream: &str,
    data: impl Into<Vec<u8>>,
  ) -> Result<(), Failure> {
    if stream.is_empty() || self.streams.contains_key(stream) {
      return Err(Failure::CaptureSet);
    }
    self.streams.insert(stream.into(), data.into());
    Ok(())
  }

  pub fn file(
    &mut self,
    stream: &str,
    path: &Path,
    limit: usize,
  ) -> Result<(), Failure> {
    let file =
      File::open(path).map_err(|_| Failure::CaptureIo)?;
    let mut bytes = Vec::new();
    file
      .take((limit as u64).saturating_add(1))
      .read_to_end(&mut bytes)
      .map_err(|_| Failure::CaptureIo)?;
    if bytes.len() > limit {
      return Err(Failure::Limit);
    }
    self.add(stream, bytes)
  }

  pub fn bytes(&self, stream: &str) -> Result<&[u8], Failure> {
    self
      .streams
      .get(stream)
      .map(Vec::as_slice)
      .ok_or(Failure::CaptureSet)
  }

  pub fn exact(
    &self,
    stream: &str,
    expected: &[u8],
  ) -> Result<(), Failure> {
    if self.bytes(stream)? != expected {
      return Err(Failure::ExpectedBytes);
    }
    Ok(())
  }

  /// 必須の出力先、禁止値、非重複の出現回数を照合する。
  pub fn check(
    &self,
    streams: &[&str],
    secrets: &Secrets,
    required: &[Expected<'_>],
  ) -> Result<(), Failure> {
    if streams.is_empty()
      || streams.len() != self.streams.len()
      || self
        .streams
        .keys()
        .any(|key| !streams.contains(&key.as_str()))
    {
      return Err(Failure::CaptureSet);
    }
    for data in self.streams.values() {
      secrets.check(data)?;
    }
    for rule in required {
      if rule.token.is_empty() {
        return Err(Failure::EmptyMarker);
      }
      let mut tail = self.bytes(rule.stream)?;
      let mut count = 0;
      while let Some(index) = tail
        .windows(rule.token.len())
        .position(|w| w == rule.token)
      {
        count += 1;
        tail = &tail[index + rule.token.len()..];
      }
      if count != rule.count {
        return Err(Failure::ExpectedCount);
      }
    }
    Ok(())
  }

  /// ログの行数と各事実を検査する。形式全体の検証には Reader を併用する。
  pub fn jsonl(
    &self,
    stream: &str,
    secrets: &Secrets,
    lines: usize,
    events: &[JsonEvent<'_>],
  ) -> Result<(), Failure> {
    let bytes = self.bytes(stream)?;
    secrets.check(bytes)?;
    let mut counts = vec![0; events.len()];
    let mut total = 0;
    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
      if line.len() > 16384
        || !line.ends_with(b"\n")
        || line.contains(&b'\r')
      {
        return Err(Failure::InvalidJsonl);
      }
      let row: Value = serde_json::from_slice(line)
        .map_err(|_| Failure::InvalidJsonl)?;
      if !row.is_object() {
        return Err(Failure::InvalidJsonl);
      }
      inspect_value(&row, secrets)?;
      total += 1;
      for (index, rule) in events.iter().enumerate() {
        if rule.fields.is_empty() {
          return Err(Failure::EmptyMarker);
        }
        if rule
          .fields
          .iter()
          .all(|(name, value)| row.get(*name) == Some(value))
        {
          counts[index] += 1;
        }
      }
    }
    if total != lines
      || events
        .iter()
        .zip(counts)
        .any(|(rule, count)| rule.count != count)
    {
      return Err(Failure::ExpectedCount);
    }
    Ok(())
  }
}

fn inspect_value(
  value: &Value,
  secrets: &Secrets,
) -> Result<(), Failure> {
  match value {
    Value::Object(fields) => {
      for (key, value) in fields {
        secrets.check(key.as_bytes())?;
        let name = key.to_ascii_lowercase().replace('-', "_");
        if matches!(
          name.as_str(),
          "id"
            | "uuid"
            | "user"
            | "user_id"
            | "user_key"
            | "owner"
            | "owner_id"
            | "login"
            | "login_id"
            | "display_name"
            | "email"
            | "ip"
            | "user_agent"
            | "document_id"
            | "grant_id"
            | "request_id"
            | "resource_id"
            | "cookie"
            | "set_cookie"
            | "session"
            | "session_id"
            | "authorization"
            | "headers"
            | "token"
            | "access_token"
            | "refresh_token"
            | "pat"
            | "oauth"
            | "state"
            | "authenticator"
            | "credential_id"
            | "password"
            | "pin"
            | "challenge"
            | "recovery_code"
            | "key"
            | "private_key"
            | "certificate"
            | "body"
            | "url"
            | "uri"
            | "path"
            | "search"
            | "query"
            | "sql"
            | "bindings"
            | "db_key"
            | "dsn"
            | "connection_string"
            | "message"
            | "error"
            | "debug"
            | "cause"
            | "source"
            | "backtrace"
            | "panic"
            | "args"
            | "config"
            | "raw"
        ) {
          return Err(Failure::ForbiddenKey);
        }
        inspect_value(value, secrets)?;
      }
    }
    Value::Array(items) => {
      for item in items {
        inspect_value(item, secrets)?;
      }
    }
    Value::String(text) => secrets.check(text.as_bytes())?,
    _ => {}
  }
  Ok(())
}
