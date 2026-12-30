mod body_function;
use body_function::FunctionRegion;
pub(crate) mod external;
pub(crate) mod formula;
mod grid_target;
mod image;
mod occurrences;
pub(crate) mod plain_text;
mod range_target;
pub mod reference;
pub mod resolution;
mod table;
mod target;

use anyhow::{Context, Result, bail, ensure};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use image::Thumbnail;
use serde::{Deserialize, Deserializer, Serialize};
use sousarc_model::external::DocumentLink;
use std::{
  collections::{BTreeMap, BTreeSet, HashSet},
  num::NonZeroU32,
};
use table::{TableBody, TableHeader};
#[cfg(test)]
use target::target_blocks;
use uuid::Uuid;

/// 各ノードに永続キーを付けた検証済みの文書。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Document(Body);

#[cfg(not(target_arch = "wasm32"))]
mod edit;

/// Preserve the original version for the write request fingerprint.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct WriteDocument {
  body: Body,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
  schema_version: u8,
  #[serde(
    rename = "doc-root",
    deserialize_with = "deserialize_object"
  )]
  root: Block,
  #[serde(
    default,
    deserialize_with = "deserialize_metadata",
    skip_serializing_if = "Option::is_none"
  )]
  metadata: Option<Metadata>,
}

#[derive(
  Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
struct Metadata {
  #[serde(
    default,
    deserialize_with = "deserialize_metadata_items",
    skip_serializing_if = "Option::is_none"
  )]
  links: Option<Vec<DocumentLink>>,
  #[serde(
    default,
    deserialize_with = "deserialize_metadata_items",
    skip_serializing_if = "Option::is_none"
  )]
  exports: Option<Vec<reference::Export>>,
}

fn deserialize_metadata<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<Metadata>, D::Error> {
  deserialize_object(input).map(Some)
}

fn deserialize_metadata_items<
  'de,
  D: Deserializer<'de>,
  T: Deserialize<'de>,
>(
  input: D,
) -> Result<Option<Vec<T>>, D::Error> {
  deserialize_nodes(input).map(Some)
}

#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  Hash,
  Serialize,
  Deserialize,
)]
#[serde(try_from = "String", into = "String")]
struct NodeKey([u8; 8]);

impl TryFrom<String> for NodeKey {
  type Error = anyhow::Error;

  fn try_from(text: String) -> Result<Self> {
    Self::try_from(text.as_str())
  }
}

impl TryFrom<&str> for NodeKey {
  type Error = anyhow::Error;

  fn try_from(text: &str) -> Result<Self> {
    ensure!(
      text.len() == 11,
      "expected a 64-bit Base64URL node key"
    );
    let mut bytes = [0; 8];
    let len = URL_SAFE_NO_PAD.decode_slice(text, &mut bytes)?;
    ensure!(
      len == bytes.len(),
      "expected a 64-bit Base64URL node key"
    );
    Ok(Self(bytes))
  }
}

impl From<NodeKey> for String {
  fn from(key: NodeKey) -> Self {
    URL_SAFE_NO_PAD.encode(key.0)
  }
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
struct Heading {
  level: HeadingLevel,
  title: String,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(try_from = "u8", into = "u8")]
struct HeadingLevel(u8);

impl TryFrom<u8> for HeadingLevel {
  type Error = anyhow::Error;

  fn try_from(level: u8) -> Result<Self> {
    ensure!(
      (1..=6).contains(&level),
      "heading level must be 1–6"
    );
    Ok(Self(level))
  }
}

impl From<HeadingLevel> for u8 {
  fn from(level: HeadingLevel) -> Self {
    level.0
  }
}

fn valid_url_chars(target: &str) -> bool {
  !target.chars().any(|c| {
    c.is_whitespace()
      || c.is_control()
      || matches!(c, '\\' | '\u{feff}')
  })
}

pub(crate) fn validate_link(
  target: &str,
) -> Result<Option<Uuid>> {
  if let Some(address) = target.strip_prefix("sarcdoc:") {
    let (key, _) = internal_address(address)?;
    return Ok(Some(key));
  }
  let (scheme, _) = target
    .split_once("://")
    .context("expected a link URL")?;
  ensure!(
    (scheme.eq_ignore_ascii_case("http")
      || scheme.eq_ignore_ascii_case("https"))
      && valid_url_chars(target),
    "expected an HTTP(S) link"
  );
  ensure!(
    url::Url::parse(target)?.has_host(),
    "expected a link host"
  );
  Ok(None)
}

/// Return the canonical public base (HTTPS origin plus mount, no
/// trailing slash) and the decoded document address. A stored link
/// may point at any deployment. Callers resolving it must match the base.
pub fn parse_reader_url(
  input: &str,
) -> Option<(String, String)> {
  // Inspect the literal path before URL parsing can remove dot
  // segments, whitespace or backslashes.
  let (base, _) =
    input.strip_prefix("https://")?.split_once('?')?;
  let (authority, path) = base.split_at(base.find('/')?);
  let mount = path.strip_suffix('/')?;
  if authority.is_empty()
    || authority.contains('@')
    || (!mount.is_empty()
      && !sousarc_model::valid_public_path(mount))
    || !valid_url_chars(input)
  {
    return None;
  }
  let url = url::Url::parse(input).ok()?;
  let mut query = url.query_pairs();
  let (name, address) = query.next()?;
  if url.fragment().is_some()
    || name != "read"
    || address.is_empty()
    || query.next().is_some()
  {
    return None;
  }
  let mut base = url.origin().ascii_serialization();
  base.push_str(mount);
  Some((base, address.into_owned()))
}

fn validate_explicit_links(
  links: &[DocumentLink],
) -> Result<()> {
  for link in links {
    if let Some(address) = link.href.strip_prefix("sarcdoc:") {
      internal_address(address)?;
    } else {
      parse_reader_url(&link.href)
        .context("expected an absolute HTTPS reader URL with a single read address")?;
    }
  }
  Ok(())
}

fn internal_address(address: &str) -> Result<(Uuid, &str)> {
  let (id, suffix) = address
    .split_at(address.find('#').unwrap_or(address.len()));
  if let Some(anchor) = suffix.strip_prefix('#') {
    NodeKey::try_from(anchor)?;
  }
  let key =
    Uuid::parse_str(id).context("invalid sarcdoc UUID")?;
  ensure!(
    key.hyphenated().to_string() == id,
    "expected canonical sarcdoc UUID"
  );
  Ok((key, suffix))
}

pub(crate) fn internal_link(target: &str) -> Option<Uuid> {
  let (key, _) =
    internal_address(target.strip_prefix("sarcdoc:")?).ok()?;
  Some(key)
}

pub(crate) fn remapped_link(
  target: &str,
  copies: &BTreeMap<Uuid, Uuid>,
) -> Option<String> {
  let (key, suffix) =
    internal_address(target.strip_prefix("sarcdoc:")?).ok()?;
  let copy = copies.get(&key)?;
  (*copy != key).then(|| format!("sarcdoc:{copy}{suffix}"))
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
struct ImageElement {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  key: Option<NodeKey>,
  #[serde(
    serialize_with = "image::serialize_key",
    deserialize_with = "image::deserialize_key"
  )]
  image_key: Uuid,
  viewer_enabled: bool,
  #[serde(deserialize_with = "image::deserialize_alt")]
  alt: String,
  #[serde(deserialize_with = "image::deserialize_description")]
  element_description: String,
  #[serde(
    default,
    deserialize_with = "image::deserialize_thumbnail",
    skip_serializing_if = "Option::is_none"
  )]
  thumbnail: Option<Thumbnail>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Block {
  #[serde(rename = "block_function")]
  Function(FunctionRegion),
  Section {
    #[serde(default)]
    anchor: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_object")]
    heading: Heading,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Block>,
  },
  Paragraph {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Inline>,
  },
  #[serde(rename = "block_reference")]
  Reference {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      rename = "ref",
      deserialize_with = "deserialize_object"
    )]
    spec: reference::Reference,
  },
  HorizontalRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
  },
  Image(ImageElement),
  #[serde(rename = "code_block")]
  Code {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    language: String,
    text: String,
  },
  Quote {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Block>,
  },
  Collapse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    title: Option<String>,
    default_close: bool,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Block>,
  },
  Box {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    title: Option<String>,
    kind: BoxKind,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Block>,
  },
  List {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    ordered: bool,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<ListItem>,
  },
  Table {
    #[serde(deserialize_with = "deserialize_object")]
    header: TableHeader,
    #[serde(deserialize_with = "deserialize_object")]
    body: TableBody,
  },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum BoxKind {
  Plain,
  Note,
  Tip,
  Important,
  Warning,
  Caution,
}

impl<'de> Deserialize<'de> for BoxKind {
  fn deserialize<D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Self, D::Error> {
    match String::deserialize(deserializer)?.as_str() {
      "plain" => Ok(Self::Plain),
      "note" => Ok(Self::Note),
      "tip" => Ok(Self::Tip),
      "important" => Ok(Self::Important),
      "warning" => Ok(Self::Warning),
      "caution" => Ok(Self::Caution),
      _ => {
        Err(serde::de::Error::custom("invalid SSDF box kind"))
      }
    }
  }
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Inline {
  #[serde(rename = "inline_function")]
  Function(FunctionRegion),
  #[serde(rename = "inline_reference")]
  Reference {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      rename = "ref",
      deserialize_with = "deserialize_object"
    )]
    spec: reference::Reference,
  },
  #[serde(rename = "inline_image")]
  Image(ImageElement),
  Text {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    text: String,
  },
  Code {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    text: String,
  },
  Strong {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Emphasis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Italic {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Small {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Strike {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Link {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    href: String,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  Ruby {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_reading")]
    reading: String,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  TextColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_color")]
    color: String,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
  BackgroundColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_color")]
    color: String,
    #[serde(deserialize_with = "deserialize_nested_inlines")]
    children: Vec<Inline>,
  },
}

impl Inline {
  fn children(&self) -> &[Self] {
    match self {
      Self::Strong { children, .. }
      | Self::Emphasis { children, .. }
      | Self::Italic { children, .. }
      | Self::Small { children, .. }
      | Self::Strike { children, .. }
      | Self::Link { children, .. }
      | Self::Ruby { children, .. }
      | Self::TextColor { children, .. }
      | Self::BackgroundColor { children, .. } => children,
      Self::Text { .. }
      | Self::Code { .. }
      | Self::Reference { .. }
      | Self::Function(_)
      | Self::Image(_) => &[],
    }
  }
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum ListItem {
  ListItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Block>,
  },
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Row {
  TableRow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_nodes")]
    cols: Vec<Cell>,
  },
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Cell {
  Dummy {
    count: NonZeroU32,
  },
  #[serde(rename = "table_cell")]
  Inline {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    rowspan: Option<NonZeroU32>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    colspan: Option<NonZeroU32>,
    #[serde(deserialize_with = "deserialize_nodes")]
    children: Vec<Inline>,
  },
  #[serde(rename = "function_cell")]
  Function {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    rowspan: Option<NonZeroU32>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    colspan: Option<NonZeroU32>,
    #[serde(deserialize_with = "deserialize_object")]
    formula: formula::Formula,
  },
}

fn deserialize_present<
  'de,
  D: Deserializer<'de>,
  T: Deserialize<'de>,
>(
  deserializer: D,
) -> Result<Option<T>, D::Error> {
  T::deserialize(deserializer).map(Some)
}

fn nonblank_line(value: &str) -> bool {
  !value.trim().is_empty()
    && !value.chars().any(|ch| {
      ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')
    })
}

fn deserialize_reading<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<String, D::Error> {
  let reading = String::deserialize(deserializer)?;
  if !nonblank_line(&reading) {
    return Err(serde::de::Error::custom(
      "expected a nonblank one-line ruby reading",
    ));
  }
  Ok(reading)
}

fn deserialize_color<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<String, D::Error> {
  let color = String::deserialize(deserializer)?;
  let valid = color.strip_prefix('#').is_some_and(|hex| {
    hex.len() == 6
      && hex.bytes().all(|byte| {
        byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)
      })
  });
  if !valid {
    return Err(serde::de::Error::custom(
      "expected lowercase SSDF color #rrggbb",
    ));
  }
  Ok(color)
}

// derive した構造体は位置指定の配列も受理するため、SSDF では JSON・MessagePack ともに名前付きマップを検査する。
pub(crate) fn deserialize_object<'de, D, T>(
  deserializer: D,
) -> Result<T, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  use serde::de::{
    MapAccess, Visitor, value::MapAccessDeserializer,
  };

  struct Object<T>(std::marker::PhantomData<T>);

  impl<'de, T: Deserialize<'de>> Visitor<'de> for Object<T> {
    type Value = T;

    fn expecting(
      &self,
      f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
      f.write_str("an object")
    }

    fn visit_map<A: MapAccess<'de>>(
      self,
      map: A,
    ) -> Result<T, A::Error> {
      T::deserialize(MapAccessDeserializer::new(map))
    }
  }

  deserializer.deserialize_map(Object(std::marker::PhantomData))
}

fn deserialize_nodes<'de, D, T>(
  input: D,
) -> Result<Vec<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  #[derive(Deserialize)]
  #[serde(
    transparent,
    bound(deserialize = "T: Deserialize<'de>")
  )]
  struct NamedNode<T>(
    #[serde(deserialize_with = "deserialize_object")] T,
  );
  Ok(
    Vec::<NamedNode<T>>::deserialize(input)?
      .into_iter()
      .map(|node| node.0)
      .collect(),
  )
}

fn deserialize_nested_inlines<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Vec<Inline>, D::Error> {
  let children = deserialize_nodes(input)?;
  if children.iter().any(|child| {
    matches!(
      child,
      Inline::Image(_)
        | Inline::Reference { .. }
        | Inline::Function(_)
    )
  }) {
    return Err(serde::de::Error::custom(
      "invalid child of SSDF inline formatting",
    ));
  }
  Ok(children)
}

impl<'de> Deserialize<'de> for Document {
  fn deserialize<D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Self, D::Error> {
    WriteDocument::deserialize(deserializer)?
      .into_document()
      .map_err(serde::de::Error::custom)
  }
}

impl<'de> Deserialize<'de> for WriteDocument {
  fn deserialize<D: Deserializer<'de>>(
    deserializer: D,
  ) -> Result<Self, D::Error> {
    let body = deserialize_object(deserializer)?;
    Self::validate(body).map_err(serde::de::Error::custom)
  }
}

impl WriteDocument {
  fn validate(mut body: Body) -> Result<Self> {
    body.validate(true)?;
    Ok(Self { body })
  }

  /// Whether this write supplied metadata.links, including an empty array.
  pub fn has_explicit_links(&self) -> bool {
    self.body.explicit_links().is_some()
  }

  /// An explicit empty export list clears the previous definitions.
  pub fn has_exports(&self) -> bool {
    self.body.exports().is_some()
  }

  pub fn into_document(self) -> Result<Document> {
    Ok(Document(self.body))
  }
}

impl Body {
  fn exports(&self) -> Option<&[reference::Export]> {
    self.metadata.as_ref()?.exports.as_deref()
  }

  fn validate_exports(
    &self,
    exports: &[reference::Export],
    check_targets: bool,
  ) -> Result<()> {
    ensure!(
      exports.len() <= reference::MAX_EXPORTS,
      "too many SSDF exports"
    );
    let mut ids = HashSet::new();
    for export in exports {
      export.validate()?;
      ensure!(
        ids.insert(&export.id),
        "duplicate SSDF export ID"
      );
      ensure!(
        !check_targets
          || target::valid(&self.root, &export.target),
        "invalid SSDF export target"
      );
    }
    Ok(())
  }

  fn explicit_links(&self) -> Option<&[DocumentLink]> {
    self.metadata.as_ref()?.links.as_deref()
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn validate_draft(mut self) -> Result<Self> {
    self.validate(false)?;
    Ok(self)
  }

  fn validate(&mut self, validate_text: bool) -> Result<()> {
    ensure!(
      (9..=crate::SCHEMA_VERSION)
        .contains(&self.schema_version),
      "unsupported SSDF version {}",
      self.schema_version
    );
    if validate_text && let Some(links) = self.explicit_links()
    {
      validate_explicit_links(links)?;
    }
    ensure!(
      matches!(&self.root, Block::Section { heading, .. } if heading.level.0 == 1),
      "SSDF doc-root must be a level-1 section"
    );

    let mut keys = HashSet::new();
    let mut collect =
      |key: &mut Option<NodeKey>, _, position: &[u64]| {
        let Some(key) = *key else {
          bail!("missing SSDF node key at {position:?}");
        };
        ensure!(
          keys.insert(key),
          "duplicate SSDF node key at {position:?}"
        );
        Ok(())
      };
    let mut walk = KeyWalk::new(&mut collect);
    walk.validate_text = validate_text;
    walk.schema = Some(self.schema_version);
    self.root.walk_keys(&mut walk)?;
    ensure!(
      self.schema_version >= 11
        || (walk.references == 0 && self.exports().is_none()),
      "SSDF references and exports require v11"
    );
    ensure!(
      self.schema_version >= 13
        || (!walk.partial
          && !self
            .exports()
            .unwrap_or_default()
            .iter()
            .any(|e| e.target.partial())),
      "partial references require SSDF v13"
    );
    let mut ids = HashSet::new();
    self.root.visit_tables(&mut |header, body| {
      if validate_text {
        header.metadata.validate(&mut ids)?;
      }
      table::validate(
        self.schema_version,
        header.settings.header_position,
        &mut body.rows,
      )
    })?;
    // A subset selector may rely on validated spans and identities.
    if let Some(exports) = self.exports() {
      ensure!(
        self.schema_version >= 14
          || !exports.iter().any(|e| matches!(
            e.target,
            reference::Target::Result { .. }
          )),
        "function result exports require SSDF v14"
      );
      self.validate_exports(exports, validate_text)?;
    }
    Ok(())
  }
}

/// One consumer's range retrievals. Verify them against bundled originals
/// before remapping any IDs, including forward and self references.
#[derive(Default)]
pub struct RangeCopies {
  pending: BTreeMap<Uuid, Vec<(String, reference::Reference)>>,
  verified:
    BTreeMap<String, (reference::Reference, Uuid, String)>,
}

impl RangeCopies {
  pub fn sources(&self) -> Vec<Uuid> {
    self.pending.keys().copied().collect()
  }

  /// Process one source at a time so a library copy need not keep a
  /// subtree's decompressed documents alive together.
  pub fn verify(
    &mut self,
    old: Uuid,
    new: Uuid,
    source: &Document,
  ) {
    for (key, spec) in
      self.pending.remove(&old).unwrap_or_default()
    {
      if let reference::Reference::Retrieve {
        target,
        basis: Some(basis),
        ..
      } = &spec
        && source.range_basis(old, target).as_ref()
          == Some(basis)
        && let Some(next) = source.range_basis(new, target)
      {
        self.verified.insert(key, (spec, new, next));
      }
    }
  }

  fn remap(
    &self,
    key: Option<NodeKey>,
    spec: &mut reference::Reference,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> Result<()> {
    let verified = key
      .and_then(|key| self.verified.get(&String::from(key)))
      .filter(|(original, _, _)| original == spec);
    spec.remap(copies)?;
    if let Some((_, new, next)) = verified
      && let reference::Reference::Retrieve {
        document,
        basis,
        ..
      } = spec
      && *document == new.to_string()
    {
      *basis = Some(next.clone());
    }
    Ok(())
  }
}

impl Document {
  pub fn schema_version(&self) -> u8 {
    self.0.schema_version
  }

  /// Compare the authored content without cloning either body or treating
  /// the wire version itself as an edit.
  pub fn same_content(&self, other: &Self) -> bool {
    self.0.root == other.0.root
      && self.0.metadata == other.0.metadata
  }

  /// Promote only at a write boundary, never on a read or before replay checks.
  pub fn into_current(mut self) -> Self {
    self.0.schema_version = self.0.schema_version.max(10);
    self
  }

  /// Build a blank document with durable keys for link-only writes.
  #[cfg(not(target_arch = "wasm32"))]
  pub fn empty_with_title(title: &str) -> Result<Self> {
    fn key() -> NodeKey {
      let uuid = Uuid::new_v4();
      NodeKey(
        uuid.as_bytes()[8..].try_into().expect("eight bytes"),
      )
    }

    let body = Body {
      schema_version: 10,
      root: Block::Section {
        anchor: Some(key()),
        heading: Heading {
          level: HeadingLevel(1),
          title: title.into(),
        },
        children: vec![Block::Paragraph {
          key: Some(key()),
          children: Vec::new(),
        }],
      },
      metadata: None,
    };
    WriteDocument::validate(body)?.into_document()
  }

  pub fn exports(&self) -> &[reference::Export] {
    self.0.exports().unwrap_or_default()
  }

  /// Resolve an export ID only inside the authorized source snapshot.
  /// The consumer checks the target kind before opening a table.
  fn export_target(
    &self,
    id: &str,
  ) -> Option<&reference::Target> {
    self
      .exports()
      .iter()
      .find(|e| e.id == id)
      .map(|e| &e.target)
  }

  /// Validate against this document before replacing any definitions.
  pub fn set_exports(
    &mut self,
    exports: Vec<reference::Export>,
  ) -> Result<()> {
    self.0.validate_exports(&exports, true)?;
    self.0.schema_version = self.0.schema_version.max(
      if exports.iter().any(|e| {
        matches!(e.target, reference::Target::Result { .. })
      }) {
        14
      } else if exports.iter().any(|e| e.target.partial()) {
        13
      } else {
        11
      },
    );
    self
      .0
      .metadata
      .get_or_insert_with(Metadata::default)
      .exports = Some(exports);
    Ok(())
  }

  /// Authored references stored in the SSDF metadata, in their original order.
  pub fn explicit_links(&self) -> &[DocumentLink] {
    self.0.explicit_links().unwrap_or_default()
  }

  /// Replace authored references.
  pub fn set_explicit_links(
    &mut self,
    links: Vec<DocumentLink>,
  ) -> Result<()> {
    validate_explicit_links(&links)?;
    self
      .0
      .metadata
      .get_or_insert_with(Metadata::default)
      .links = Some(links);
    Ok(())
  }

  /// Collect the distinct asset UUIDs referenced by images in the body.
  pub fn image_keys(&self) -> BTreeSet<Uuid> {
    let mut keys = BTreeSet::new();
    self.0.root.collect_image_keys(&mut keys);
    keys
  }

  #[cfg(not(target_arch = "wasm32"))]
  pub(crate) fn from_mock_json(
    uuid: [u8; 16],
    json: &[u8],
  ) -> Result<Self> {
    use sha2::{Digest, Sha256};

    let mut deserializer =
      serde_json::Deserializer::from_slice(json);
    let mut body: Body = deserialize_object(&mut deserializer)?;
    deserializer.end()?;

    // 取り込み時に文書 UUID とルートからの子番号列でキーを決め、保存後も同じキーを使う。
    let mut seed = Sha256::new();
    seed.update(b"sousarc-ssdf-node-key-v1\0");
    seed.update(uuid);
    body.root.walk_keys(&mut KeyWalk::new(
      &mut |key, _, position| {
        let mut hash = seed.clone();
        for index in position {
          hash.update(index.to_be_bytes());
        }
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&hash.finalize()[..8]);
        *key = Some(NodeKey(bytes));
        Ok(())
      },
    ))?;

    WriteDocument::validate(body)?.into_document()
  }

  pub fn copied_ranges(
    &self,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> RangeCopies {
    let mut ranges = RangeCopies::default();
    if self.schema_version() >= 13 {
      self.visit_references(|_, key, spec| {
        if let reference::Reference::Retrieve {
          document,
          target: reference::Target::Range { .. },
          ..
        } = spec
          && let Ok(old) = Uuid::parse_str(document)
          && copies.get(&old).is_some_and(|new| *new != old)
        {
          ranges
            .pending
            .entry(old)
            .or_default()
            .push((key, spec.clone()));
        }
      });
    }
    ranges
  }

  /// Keep an expired selection from binding to a retained source after
  /// transfer. Keys identify the surviving incoming insertions only.
  pub fn invalidate_range_bases(
    &mut self,
    keys: &BTreeSet<String>,
  ) -> Result<()> {
    let mut keep_keys =
      |_: &mut Option<NodeKey>, _: bool, _: &[u64]| Ok(());
    let mut walk = KeyWalk::new(&mut keep_keys);
    walk.expired = Some(keys);
    self.0.root.walk_keys(&mut walk)
  }

  /// Redirect references within a copied subtree, preserving document-local anchors.
  pub fn remap_links(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> Result<()> {
    self.remap_references(
      copies,
      &BTreeMap::new(),
      &BTreeMap::new(),
    )
  }

  /// Redirect document and asset references independently. Reader URLs
  /// are resolved by the caller against the sender's authorized catalog.
  pub fn remap_references(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
    images: &BTreeMap<Uuid, Uuid>,
    reader_urls: &BTreeMap<String, Uuid>,
  ) -> Result<()> {
    self.remap_with_ranges(
      copies,
      images,
      reader_urls,
      &RangeCopies::default(),
    )
  }

  /// Redirect the same document's range bases only for proven matches.
  /// Missing or stale selections keep their original basis and stay broken.
  pub fn remap_with_ranges(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
    images: &BTreeMap<Uuid, Uuid>,
    reader_urls: &BTreeMap<String, Uuid>,
    ranges: &RangeCopies,
  ) -> Result<()> {
    if copies.is_empty()
      && images.is_empty()
      && reader_urls.is_empty()
    {
      return Ok(());
    }
    if let Some(links) = self
      .0
      .metadata
      .as_mut()
      .and_then(|metadata| metadata.links.as_mut())
    {
      for link in links {
        if let Some(href) =
          redirect(&link.href, copies, reader_urls)
        {
          link.href = href;
        }
      }
    }
    let mut keep_keys =
      |_: &mut Option<NodeKey>, _: bool, _: &[u64]| Ok(());
    let mut walk = KeyWalk::new(&mut keep_keys);
    walk.copies = Some((copies, ranges));
    walk.reader_urls = Some(reader_urls);
    walk.images = Some(images);
    self.0.root.walk_keys(&mut walk)
  }

  #[cfg(any(target_arch = "wasm32", test))]
  pub(crate) fn into_render(mut self) -> Result<Body> {
    // Reference targets and formula evaluation need durable node identities.
    if self.0.schema_version >= 11
      || (self.0.schema_version == 10 && self.0.has_formulas())
    {
      return Ok(self.0);
    }
    self.0.root.walk_keys(&mut KeyWalk::new(
      &mut |key, anchored, _| {
        if !anchored {
          *key = None;
        }
        Ok(())
      },
    ))?;
    Ok(self.0)
  }
}

pub(crate) fn redirect(
  href: &str,
  copies: &BTreeMap<Uuid, Uuid>,
  reader_urls: &BTreeMap<String, Uuid>,
) -> Option<String> {
  remapped_link(href, copies).or_else(|| {
    reader_urls
      .get(href)
      .map(|uuid| format!("sarcdoc:{uuid}"))
  })
}

type KeyOperation<'a> = dyn FnMut(&mut Option<NodeKey>, bool, &[u64]) -> Result<()>
  + 'a;

struct KeyWalk<'a> {
  schema: Option<u8>,
  references: usize,
  partial: bool,
  inline_formats: Vec<&'static str>,
  validate_text: bool,
  copies: Option<(&'a BTreeMap<Uuid, Uuid>, &'a RangeCopies)>,
  expired: Option<&'a BTreeSet<String>>,
  images: Option<&'a BTreeMap<Uuid, Uuid>>,
  reader_urls: Option<&'a BTreeMap<String, Uuid>>,
  position: Vec<u64>,
  operation: &'a mut KeyOperation<'a>,
}

impl<'a> KeyWalk<'a> {
  fn new(operation: &'a mut KeyOperation<'a>) -> Self {
    Self {
      schema: None,
      references: 0,
      partial: false,
      inline_formats: Vec::new(),
      validate_text: false,
      copies: None,
      expired: None,
      images: None,
      reader_urls: None,
      position: Vec::new(),
      operation,
    }
  }

  fn formula_input(
    &mut self,
    key: Option<NodeKey>,
    formula: &mut formula::Formula,
  ) -> Result<()> {
    if let Some(spec) = formula.input.as_deref_mut() {
      self.references += 1;
      ensure!(
        self.references <= 512,
        "too many SSDF references"
      );
      spec.validate()?;
      self.redirect_selection(key, spec)?;
    }
    Ok(())
  }

  fn redirect_selection(
    &self,
    key: Option<NodeKey>,
    spec: &mut reference::Reference,
  ) -> Result<()> {
    if let Some((copies, ranges)) = self.copies {
      ranges.remap(key, spec, copies)?;
    }
    if let (Some(keys), Some(key)) = (self.expired, key)
      && let reference::Reference::Retrieve {
        basis: Some(basis),
        ..
      } = spec
      && keys.contains(&String::from(key))
    {
      // Range retrievals require a syntactically valid 64-digit basis.
      *basis = "0".repeat(64);
    }
    Ok(())
  }

  fn image(&mut self, image: &mut ImageElement) -> Result<()> {
    if let Some(key) =
      self.images.and_then(|m| m.get(&image.image_key))
    {
      ensure!(
        key.get_version_num() == 7
          && key.get_variant() == uuid::Variant::RFC4122,
        "invalid replacement image key"
      );
      image.image_key = *key;
    }
    (self.operation)(&mut image.key, false, &self.position)
  }

  fn visit(
    &mut self,
    key: &mut Option<NodeKey>,
    anchored: bool,
    children: &mut [impl WalkKeys],
  ) -> Result<()> {
    (self.operation)(key, anchored, &self.position)?;
    for (index, child) in children.iter_mut().enumerate() {
      self.position.push(index as u64);
      child.walk_keys(self)?;
      self.position.pop();
    }
    Ok(())
  }

  fn visit_inline_format(
    &mut self,
    kind: &'static str,
    key: &mut Option<NodeKey>,
    children: &mut [Inline],
  ) -> Result<()> {
    ensure!(
      !self.inline_formats.contains(&kind),
      "nested SSDF {kind}"
    );
    self.inline_formats.push(kind);
    let result = self.visit(key, false, children);
    self.inline_formats.pop();
    result
  }
}

trait WalkKeys {
  fn walk_keys(&mut self, walk: &mut KeyWalk<'_>)
  -> Result<()>;
}

impl WalkKeys for Block {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    match self {
      Self::Function(region) => {
        if let Some(version) = walk.schema {
          ensure!(
            version >= 14,
            "body functions require SSDF v14"
          );
          region.validate(false, version)?;
        }
        walk.visit(&mut region.key, false, &mut region.outputs)
      }
      Self::Section {
        anchor,
        heading,
        children,
      } => {
        ensure!(
          !walk.validate_text
            || !heading.title.trim().is_empty(),
          "expected nonblank heading title"
        );
        walk.visit(anchor, true, children)
      }
      Self::Table { header, body } => walk.visit(
        &mut header.metadata.key,
        true,
        &mut body.rows,
      ),
      Self::Quote { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Collapse {
        key,
        title,
        children,
        ..
      }
      | Self::Box {
        key,
        title,
        children,
        ..
      } => {
        ensure!(
          !walk.validate_text
            || title
              .as_ref()
              .is_none_or(|title| nonblank_line(title)),
          "expected a nonblank one-line frame title"
        );
        walk.visit(key, false, children)
      }
      Self::Paragraph { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Reference { key, spec } => {
        walk.references += 1;
        ensure!(
          walk.references <= 512,
          "too many SSDF references"
        );
        spec.validate()?;
        ensure!(
          !matches!(spec, reference::Reference::Retrieve{target,..} if target.inline()),
          "expected block target"
        );
        walk.partial |= spec.partial();
        if let Some((copies, _)) = walk.copies {
          spec.remap(copies)?;
        }
        (walk.operation)(key, false, &walk.position)
      }
      Self::HorizontalRule { key } => {
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::Image(image) => walk.image(image),
      Self::Code { key, .. } => {
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::List { key, children, .. } => {
        walk.visit(key, false, children)
      }
    }
  }
}

impl WalkKeys for Inline {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    match self {
      Self::Function(region) => {
        if let Some(version) = walk.schema {
          ensure!(
            version >= 14,
            "body functions require SSDF v14"
          );
          region.validate(true, version)?;
        }
        walk.visit(&mut region.key, false, &mut region.outputs)
      }
      Self::Image(image) => walk.image(image),
      Self::Reference { key, spec } => {
        walk.references += 1;
        walk.partial = true;
        ensure!(
          walk.references <= 512,
          "too many SSDF references"
        );
        spec.validate()?;
        ensure!(
          match spec {
            reference::Reference::Import { .. } => true,
            reference::Reference::Retrieve {
              target, ..
            } => target.inline(),
            _ => false,
          },
          "expected inline target"
        );
        walk.redirect_selection(*key, spec)?;
        (walk.operation)(key, false, &walk.position)
      }
      Self::Text { key, .. } | Self::Code { key, .. } => {
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::Strong { key, children }
      | Self::Emphasis { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Italic { key, children }
      | Self::Small { key, children }
      | Self::Strike { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Link {
        key,
        href,
        children,
      } => {
        if walk.validate_text {
          validate_link(href)?;
        }
        if let (Some((copies, _)), Some(urls)) =
          (walk.copies, walk.reader_urls)
          && let Some(target) = redirect(href, copies, urls)
        {
          *href = target;
        }
        walk.visit_inline_format("link", key, children)
      }
      Self::Ruby { key, children, .. } => {
        walk.visit_inline_format("ruby", key, children)?;
        let base = plain_text::inline_text(children);
        ensure!(!base.is_empty(), "empty SSDF ruby base");
        ensure!(
          !base.contains([
            '\r', '\n', '\u{b}', '\u{c}', '\u{85}', '\u{2028}',
            '\u{2029}',
          ]),
          "expected a one-line SSDF ruby base"
        );
        Ok(())
      }
      Self::TextColor { key, children, .. } => {
        walk.visit_inline_format("text_color", key, children)
      }
      Self::BackgroundColor { key, children, .. } => walk
        .visit_inline_format("background_color", key, children),
    }
  }
}

impl WalkKeys for ListItem {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    let Self::ListItem { key, children } = self;
    walk.visit(key, false, children)
  }
}

impl WalkKeys for Row {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    let Self::TableRow { key, cols } = self;
    walk.visit(key, false, cols)
  }
}

impl WalkKeys for Cell {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    match self {
      Self::Inline { key, children, .. } => {
        ensure!(
          !children
            .iter()
            .any(|node| matches!(node, Inline::Function(_))),
          "inline_function requires a paragraph"
        );
        walk.visit(key, false, children)
      }
      Self::Function { key, formula, .. } => {
        walk.formula_input(*key, formula)?;
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::Dummy { .. } => Ok(()),
    }
  }
}

/// Visit the document UUID in each internal link, including links to an anchor.
pub fn visit_internal_links(
  document: &Document,
  mut visit: impl FnMut(Uuid),
) {
  document.0.root.visit_links(&mut |href, _| {
    if let Some(key) = internal_link(href) {
      visit(key);
    }
  });
}

/// Visit each inline link's href and persistent source node key in body order.
pub fn visit_body_link_hrefs(
  document: &Document,
  mut visit: impl FnMut(&str, Option<String>),
) {
  document.0.root.visit_links(&mut |href, key| {
    visit(href, key.map(String::from))
  });
}

impl Block {
  fn collect_image_keys(&self, keys: &mut BTreeSet<Uuid>) {
    match self {
      Self::Image(image) => {
        keys.insert(image.image_key);
      }
      Self::Section { children, .. }
      | Self::Quote { children, .. }
      | Self::Collapse { children, .. }
      | Self::Box { children, .. } => {
        for block in children {
          block.collect_image_keys(keys);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for block in children {
            block.collect_image_keys(keys);
          }
        }
      }
      Self::Table { body, .. } => {
        collect_inline_image_keys(body.inlines(), keys);
      }
      Self::Paragraph { children, .. } => {
        collect_inline_image_keys(children, keys);
      }
      Self::Code { .. }
      | Self::Function(_)
      | Self::HorizontalRule { .. }
      | Self::Reference { .. } => {}
    }
  }

  fn visit_links(
    &self,
    visit: &mut impl FnMut(&str, Option<NodeKey>),
  ) {
    match self {
      Self::Section { children, .. }
      | Self::Quote { children, .. }
      | Self::Collapse { children, .. }
      | Self::Box { children, .. } => {
        for block in children {
          block.visit_links(visit);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for block in children {
            block.visit_links(visit);
          }
        }
      }
      Self::Table { body, .. } => {
        visit_inline_links(body.inlines(), visit);
      }
      Self::Paragraph { children, .. } => {
        visit_inline_links(children, visit);
      }
      Self::Code { .. }
      | Self::Function(_)
      | Self::HorizontalRule { .. }
      | Self::Reference { .. }
      | Self::Image(_) => {}
    }
  }
}

fn collect_inline_image_keys<'a>(
  nodes: impl IntoIterator<Item = &'a Inline>,
  keys: &mut BTreeSet<Uuid>,
) {
  for node in nodes {
    if let Inline::Image(image) = node {
      keys.insert(image.image_key);
    }
  }
}

fn visit_inline_links<'a>(
  nodes: impl IntoIterator<Item = &'a Inline>,
  visit: &mut impl FnMut(&str, Option<NodeKey>),
) {
  for node in nodes {
    if let Inline::Link { href, key, .. } = node {
      visit(href, *key);
    }
    visit_inline_links(node.children(), visit);
  }
}

mod node_search;
pub use node_search::{
  SearchText, search_fields, search_node_fields,
  searchable_nodes,
};

#[cfg(test)]
mod v9_tests;

#[cfg(test)]
mod v11_tests;

#[cfg(test)]
mod v13_tests;
