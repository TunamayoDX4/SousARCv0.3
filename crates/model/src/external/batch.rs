//! A bulk read is always scoped to an explicit selection.
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const MAX_DOCUMENTS: usize = 256;
pub const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(
  Clone,
  Copy,
  Debug,
  Default,
  Deserialize,
  Serialize,
  Eq,
  PartialEq,
)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub enum Resolution {
  Source,
  #[default]
  Resolved,
}

// A derived unit enum also accepts objects such as {"source": null}.
// Export bodies and URL queries both require the named string value.
impl TryFrom<String> for Resolution {
  type Error = &'static str;

  fn try_from(value: String) -> Result<Self, Self::Error> {
    match value.as_str() {
      "source" => Ok(Self::Source),
      "resolved" => Ok(Self::Resolved),
      _ => Err("resolution must be source or resolved"),
    }
  }
}

/// Wire contract shared by browser and authenticated internal requests.
/// Exactly one of root (tree order) and keys (caller order) is required.
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExportRequest {
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  pub root: Option<Uuid>,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  pub keys: Option<Vec<Uuid>>,
  #[serde(default)]
  pub resolution: Resolution,
  #[serde(default)]
  pub strict: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
  pub stamp: String,
}

// Serde also accepts positional arrays for structs. Require named fields
// while preserving the shared types' duplicate and unknown-field checks.
pub struct Object<T>(pub T);

impl<'de, T: serde::Deserialize<'de>> serde::Deserialize<'de>
  for Object<T>
{
  fn deserialize<D: serde::Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    use serde::de::{
      MapAccess, Visitor, value::MapAccessDeserializer,
    };
    struct Fields<T>(std::marker::PhantomData<T>);
    impl<'de, T: serde::Deserialize<'de>> Visitor<'de>
      for Fields<T>
    {
      type Value = Object<T>;
      fn expecting(
        &self,
        f: &mut std::fmt::Formatter,
      ) -> std::fmt::Result {
        f.write_str("an export request object")
      }
      fn visit_map<M: MapAccess<'de>>(
        self,
        map: M,
      ) -> Result<Self::Value, M::Error> {
        T::deserialize(MapAccessDeserializer::new(map))
          .map(Object)
      }
    }
    input.deserialize_map(Fields(std::marker::PhantomData))
  }
}

/// Optional selectors may be omitted, but explicit null is not a selection.
pub fn present<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
{
  T::deserialize(d).map(Some)
}

#[cfg(test)]
mod tests {
  use super::*;
  use serde::de::value::{Error, StrDeserializer};

  #[test]
  fn resolution_accepts_string_deserializers() {
    for (text, expected) in [
      ("source", Resolution::Source),
      ("resolved", Resolution::Resolved),
    ] {
      assert!(
        Resolution::deserialize(StrDeserializer::<Error>::new(
          text
        ))
        .unwrap()
          == expected
      );
    }
  }
}
