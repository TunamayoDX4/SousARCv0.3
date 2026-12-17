use super::deserialize_object;
use crate::summary_units;
use serde::{
  Deserialize, Deserializer, Serialize, Serializer, de::Error,
};
use uuid::{Uuid, Variant};

pub(super) fn serialize_key<S: Serializer>(
  key: &Uuid,
  serializer: S,
) -> Result<S::Ok, S::Error> {
  // UUIDs are canonical strings on both JSON and MessagePack wires.
  serializer.serialize_str(&key.to_string())
}

pub(super) fn deserialize_key<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Uuid, D::Error> {
  let text = String::deserialize(input)?;
  let key = Uuid::parse_str(&text).map_err(D::Error::custom)?;
  if key.get_version_num() != 7
    || key.get_variant() != Variant::RFC4122
    || key.to_string() != text
  {
    return Err(D::Error::custom(
      "expected canonical image UUIDv7",
    ));
  }
  Ok(key)
}

pub(super) fn deserialize_alt<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<String, D::Error> {
  let alt = String::deserialize(input)?;
  if alt.contains(['\r', '\n', '\u{2028}', '\u{2029}'])
    || summary_units(&alt) > 60
  {
    return Err(D::Error::custom(
      "expected one line of SSDF image alt text, up to 60 units",
    ));
  }
  Ok(alt)
}

pub(super) fn deserialize_description<
  'de,
  D: Deserializer<'de>,
>(
  input: D,
) -> Result<String, D::Error> {
  let description = String::deserialize(input)?;
  if summary_units(&description) > 200 {
    return Err(D::Error::custom(
      "SSDF image element_description exceeds 200 units",
    ));
  }
  Ok(description)
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct Thumbnail {
  #[serde(
    default,
    deserialize_with = "deserialize_dimension",
    skip_serializing_if = "Option::is_none"
  )]
  width: Option<String>,
  #[serde(
    default,
    deserialize_with = "deserialize_dimension",
    skip_serializing_if = "Option::is_none"
  )]
  height: Option<String>,
}

pub(super) fn deserialize_thumbnail<
  'de,
  D: Deserializer<'de>,
>(
  input: D,
) -> Result<Option<Thumbnail>, D::Error> {
  let thumbnail: Thumbnail = deserialize_object(input)?;
  if thumbnail.width.is_none() && thumbnail.height.is_none() {
    return Err(D::Error::custom(
      "SSDF image thumbnail requires width or height",
    ));
  }
  Ok(Some(thumbnail))
}

fn deserialize_dimension<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<String>, D::Error> {
  let value = String::deserialize(input)?;
  let valid = value
    .strip_suffix("px")
    .or_else(|| value.strip_suffix("em"))
    .is_some_and(|number| {
      let digits = |text: &str, max| {
        (1..=max).contains(&text.len())
          && text.bytes().all(|byte| byte.is_ascii_digit())
      };
      let (integer, fraction) = number
        .split_once('.')
        .map_or((number, None), |(left, right)| {
          (left, Some(right))
        });
      digits(integer, 5)
        && fraction.is_none_or(|text| digits(text, 3))
        && number
          .bytes()
          .any(|byte| (b'1'..=b'9').contains(&byte))
    });
  if !valid {
    return Err(D::Error::custom(
      "invalid SSDF image thumbnail dimension",
    ));
  }
  Ok(Some(value))
}
