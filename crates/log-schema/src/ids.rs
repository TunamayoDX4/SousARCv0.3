use crate::Invalid;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};
use time::{
  OffsetDateTime, PrimitiveDateTime, UtcOffset,
  macros::format_description,
};

// Store lowercase ASCII, never a UUID or a tracing ID.
// These are *read* types. Emission accepts no parsed IDs.
macro_rules! identifier {
  ($name:ident, $size:literal, $nonzero:literal) => {
    #[derive(Clone, Copy, Hash, Eq, Ord, PartialEq, PartialOrd)]
    pub struct $name([u8; $size]);

    impl $name {
      pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).expect("hexadecimal")
      }
    }

    impl FromStr for $name {
      type Err = Invalid;

      fn from_str(value: &str) -> Result<Self, Invalid> {
        let bytes = value.as_bytes();
        if !bytes.iter().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
          || ($nonzero && bytes.iter().all(|b| *b == b'0')) {
          return Err(Invalid::Identifier);
        }
        bytes.try_into().map(Self).map_err(|_| Invalid::Identifier)
      }
    }

    impl fmt::Debug for $name {
      fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(stringify!($name))
      }
    }

    impl Serialize for $name {
      fn serialize<S:Serializer>(&self, s:S) -> Result<S::Ok,S::Error> {
        s.serialize_str(self.as_str())
      }
    }
    impl<'de> Deserialize<'de> for $name {
      fn deserialize<D:Deserializer<'de>>(d:D) -> Result<Self,D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
      }
    }
  };
}

identifier!(LogEventId, 32, true);
identifier!(TraceId, 32, true);
identifier!(SpanId, 16, true);
identifier!(ConnectionId, 32, true);
identifier!(KeyId, 16, true);
identifier!(ActorHash, 64, false);

#[derive(
  Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash, Debug,
)]
pub struct Timestamp(i64);

impl Timestamp {
  pub fn now() -> Result<Self, Invalid> {
    Self::from_datetime(OffsetDateTime::now_utc())
  }

  pub fn from_datetime(
    time: OffsetDateTime,
  ) -> Result<Self, Invalid> {
    let ms = time.unix_timestamp_nanos().div_euclid(1_000_000);
    Self::from_millis(
      ms.try_into().map_err(|_| Invalid::Timestamp)?,
    )
  }

  pub fn from_millis(ms: i64) -> Result<Self, Invalid> {
    let time = OffsetDateTime::from_unix_timestamp_nanos(
      i128::from(ms) * 1_000_000,
    )
    .map_err(|_| Invalid::Timestamp)?;
    if !(1..=9999).contains(&time.year()) {
      return Err(Invalid::Timestamp);
    }
    Ok(Self(ms))
  }

  pub const fn millis(self) -> i64 {
    self.0
  }

  pub fn datetime(self) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp_nanos(
      i128::from(self.0) * 1_000_000,
    )
    .expect("validated UTC instant")
  }
}

impl fmt::Display for Timestamp {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let d = self.datetime();
    write!(
      f,
      "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
      d.year(),
      d.month() as u8,
      d.day(),
      d.hour(),
      d.minute(),
      d.second(),
      d.millisecond()
    )
  }
}

impl FromStr for Timestamp {
  type Err = Invalid;
  fn from_str(s: &str) -> Result<Self, Invalid> {
    if s.len() != 24 {
      return Err(Invalid::Timestamp);
    }
    let d=PrimitiveDateTime::parse(
      s,
      format_description!("[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z"),
    ).map_err(|_| Invalid::Timestamp)?;
    Self::from_datetime(d.assume_offset(UtcOffset::UTC))
  }
}

impl Serialize for Timestamp {
  fn serialize<S: Serializer>(
    &self,
    s: S,
  ) -> Result<S::Ok, S::Error> {
    s.collect_str(self)
  }
}

impl<'de> Deserialize<'de> for Timestamp {
  fn deserialize<D: Deserializer<'de>>(
    d: D,
  ) -> Result<Self, D::Error> {
    String::deserialize(d)?
      .parse()
      .map_err(serde::de::Error::custom)
  }
}
