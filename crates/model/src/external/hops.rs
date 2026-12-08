//! Distance selection for public and authority document navigation.
use serde::{Deserialize, Serialize};
use std::{fmt, num::NonZeroU32, str::FromStr};

pub const fn default_max_relation_hops() -> NonZeroU32 {
  NonZeroU32::new(8).unwrap()
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HopRange {
  pub min: NonZeroU32,
  pub max: NonZeroU32,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Hops {
  UpTo(NonZeroU32),
  Range(HopRange),
}

impl Default for Hops {
  fn default() -> Self {
    Self::UpTo(NonZeroU32::MIN)
  }
}

impl Hops {
  /// Normalize equivalent selections and check the installation's limit.
  pub fn bounds(
    self,
    limit: NonZeroU32,
  ) -> Result<HopRange, &'static str> {
    let range = match self {
      Self::UpTo(max) => HopRange {
        min: NonZeroU32::MIN,
        max,
      },
      Self::Range(range) => range,
    };
    if range.min > range.max || range.max > limit {
      return Err("invalid hop range");
    }
    Ok(range)
  }
}

impl FromStr for Hops {
  type Err = &'static str;

  fn from_str(value: &str) -> Result<Self, Self::Err> {
    fn distance(
      text: &str,
    ) -> Result<NonZeroU32, &'static str> {
      if !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("expected a positive decimal integer");
      }
      text.parse().map_err(|_| "invalid hop distance")
    }
    if let Some((min, max)) = value.split_once("..=") {
      let range = HopRange {
        min: distance(min)?,
        max: distance(max)?,
      };
      if range.min > range.max {
        return Err("reversed hop range");
      }
      Ok(Self::Range(range))
    } else {
      distance(value).map(Self::UpTo)
    }
  }
}

impl fmt::Display for Hops {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      Self::UpTo(max) => write!(f, "{max}"),
      Self::Range(range) => {
        write!(f, "{}..={}", range.min, range.max)
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn parse_and_bound_inclusive_ranges() {
    for value in [
      "0",
      "-1",
      "+1",
      "1..3",
      "..=2",
      "3..=2",
      "2..=0",
      "4294967296",
    ] {
      assert!(value.parse::<Hops>().is_err(), "{value}");
    }
    for (s, min, max) in [
      ("1", 1, 1),
      ("8", 1, 8),
      ("2..=2", 2, 2),
      ("2..=7", 2, 7),
    ] {
      let range = s
        .parse::<Hops>()
        .unwrap()
        .bounds(default_max_relation_hops())
        .unwrap();
      assert_eq!(
        (range.min.get(), range.max.get()),
        (min, max)
      );
    }
    assert!(
      "9"
        .parse::<Hops>()
        .unwrap()
        .bounds(default_max_relation_hops())
        .is_err()
    );
  }
}
