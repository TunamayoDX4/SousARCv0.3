use crate::Failure;
use std::collections::BTreeSet;

/// 実行ごとに run を変える。値は投入用、secrets は再掲検査用。
pub struct Canaries {
  values: Vec<(&'static str, Vec<u8>)>,
  secrets: Secrets,
}

impl Canaries {
  pub fn new(run: u64) -> Self {
    let mut values = Vec::new();
    let mut secrets = Secrets::default();
    let mut add = |name, value: String| {
      secrets.insert(value.as_bytes());
      values.push((name, value.into_bytes()));
    };
    // UUID の末尾は12桁。先頭側にも実行番号を分けて入れる。
    let uuid = format!(
      "{:08x}-2091-4f00-8b00-{:012x}",
      0xa197_0000 | run >> 48,
      run & 0xffff_ffff_ffff
    );
    add("uuid", uuid);
    add("login", format!("login_{run:016x}"));
    add("name", format!("表示名{run:016x}"));
    add("email", format!("mail_{run:016x}@example.invalid"));
    add("cookie", format!("sid=cookie_{run:016x}"));
    add("session", format!("session_{run:016x}"));
    add("authorization", format!("Bearer auth_{run:016x}"));
    add("oauth", format!("oauth_{run:016x}"));
    add("pat", format!("pat_{run:016x}"));
    add("authenticator", format!("device_{run:016x}"));
    add("recovery", format!("recovery_{run:016x}"));
    add("body", format!("本文{run:016x}\r\n\u{1b}[2J"));
    add("sql", format!("SELECT 'sql_{run:016x}'"));
    add("db_key", format!("dbkey_{run:016x}"));
    add(
      "connection",
      format!(
        "postgresql://user:db_{run:016x}@db.invalid/test"
      ),
    );
    add("key", format!("key_{run:016x}"));
    add("cause", format!("source: cause_{run:016x}"));
    add("path", format!("/tmp/path_{run:016x}/private"));
    add("argument", format!("--arg_{run:016x}"));
    add(
      "url",
      format!("https://example.invalid/?q=search_{run:016x}"),
    );
    add(
      "long",
      format!(
        "front_{run:016x}{}middle_{run:016x}{}end_{run:016x}",
        "x".repeat(4096),
        "y".repeat(4096)
      ),
    );
    let mut bytes = format!("binary_{run:016x}").into_bytes();
    bytes.extend_from_slice(&[0xff, 0, 0x80]);
    secrets.insert(&bytes);
    values.push(("bytes", bytes));

    // 部分再掲を検知するため、識別できる断片も独立に登録する。
    for part in [
      "sid=cookie",
      "Bearer auth",
      "sql",
      "db",
      "cause",
      "path",
      "search",
      "front",
      "middle",
      "end",
      "binary",
    ] {
      secrets.insert(format!("{part}_{run:016x}").as_bytes());
    }
    Self { values, secrets }
  }

  pub fn values(
    &self,
  ) -> impl Iterator<Item = (&'static str, &[u8])> {
    self
      .values
      .iter()
      .map(|(name, bytes)| (*name, bytes.as_slice()))
  }

  pub fn secrets(&self) -> &Secrets {
    &self.secrets
  }
}

/// 変換前の値、変換後の値、識別できる部分列を登録する。
#[derive(Default)]
pub struct Secrets {
  patterns: BTreeSet<Vec<u8>>,
}

impl Secrets {
  /// 以前の起動時に投入した値の断片や変換後の表現も継続して検査する。
  pub fn extend(&mut self, other: &Self) {
    self.patterns.extend(other.patterns.iter().cloned());
  }

  pub fn add(
    &mut self,
    value: impl AsRef<[u8]>,
  ) -> Result<(), Failure> {
    let value = value.as_ref();
    if value.is_empty() {
      return Err(Failure::EmptyMarker);
    }
    self.insert(value);
    Ok(())
  }

  fn insert(&mut self, value: &[u8]) {
    self.patterns.insert(value.to_vec());
    for digits in [b"0123456789abcdef", b"0123456789ABCDEF"] {
      let mut hex = Vec::new();
      let mut quoted = Vec::new();
      for &byte in value {
        let pair = [
          digits[(byte >> 4) as usize],
          digits[(byte & 15) as usize],
        ];
        hex.extend(pair);
        if byte.is_ascii_alphanumeric()
          || b"-._~".contains(&byte)
        {
          quoted.push(byte);
        } else {
          quoted.push(b'%');
          quoted.extend(pair);
        }
      }
      self.patterns.insert(hex);
      self.patterns.insert(quoted);
    }
    for alphabet in [
      b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
      b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
    ] {
      let mut encoded = Vec::new();
      for block in value.chunks(3) {
        let a = block[0];
        let b = block.get(1).copied().unwrap_or(0);
        let c = block.get(2).copied().unwrap_or(0);
        let indices = [a >> 2, (a & 3) << 4 | b >> 4, (b & 15) << 2 | c >> 6, c & 63];
        encoded.extend(indices[..block.len()+1].iter().map(|&i| alphabet[i as usize]));
      }
      // パディング付きの表現にも、末尾の = を含めずに一致する。
      self.patterns.insert(encoded);
    }
    if let Ok(text) = std::str::from_utf8(value) {
      let json =
        serde_json::to_string(text).expect("string encoding");
      let escaped = &json[1..json.len() - 1];
      self.patterns.insert(escaped.as_bytes().to_vec());
      let mut ascii = String::new();
      for unit in escaped.encode_utf16() {
        if unit < 127 {
          ascii.push(char::from(unit as u8));
        } else {
          ascii.push_str(&format!("\\u{unit:04x}"));
        }
      }
      self.patterns.insert(ascii.into_bytes());
    }
  }

  pub(crate) fn check(
    &self,
    data: &[u8],
  ) -> Result<(), Failure> {
    if self.patterns.is_empty() {
      return Err(Failure::EmptyMarker);
    }
    if self.patterns.iter().any(|pattern| {
      data
        .windows(pattern.len())
        .any(|window| window == pattern)
    }) {
      return Err(Failure::ForbiddenValue);
    }
    Ok(())
  }
}
