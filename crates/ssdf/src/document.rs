pub(crate) mod external;
mod image;
pub(crate) mod plain_text;
mod table;

use anyhow::{Context, Result, bail, ensure};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use image::Thumbnail;
use serde::{Deserialize, Deserializer, Serialize};
use sousarc_model::external::DocumentLink;
use std::{
  collections::{BTreeMap, BTreeSet, HashSet},
  num::NonZeroU64,
};
use table::HeaderPosition;
use uuid::Uuid;

/// 各ノードに永続キーを付けた検証済みの文書。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Document(Body);

#[cfg(not(target_arch = "wasm32"))]
mod edit;

/// A validated request body in its original schema, for replaying persisted write requests.
/// Serialize this type for the request fingerprint, then upgrade it for storage.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct WriteDocument {
  body: Body,
  #[serde(skip)]
  keys: HashSet<NodeKey>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
  schema_version: u8,
  #[serde(rename = "doc-root")]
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
    deserialize_with = "deserialize_document_links",
    skip_serializing_if = "Option::is_none"
  )]
  links: Option<Vec<DocumentLink>>,
}

fn deserialize_metadata<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<Metadata>, D::Error> {
  deserialize_object(input).map(Some)
}

fn deserialize_document_links<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<Vec<DocumentLink>>, D::Error> {
  #[derive(Deserialize)]
  #[serde(transparent)]
  struct NamedLink(
    #[serde(deserialize_with = "deserialize_object")]
    DocumentLink,
  );

  Ok(Some(
    Vec::<NamedLink>::deserialize(input)?
      .into_iter()
      .map(|link| link.0)
      .collect(),
  ))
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
      && !target.chars().any(|c| c.is_whitespace()
        || c.is_control()
        || matches!(c, '\\' | '\u{feff}')),
    "expected an HTTP(S) link"
  );
  ensure!(
    url::Url::parse(target)?.has_host(),
    "expected a link host"
  );
  Ok(None)
}

fn validate_explicit_links(
  links: &[DocumentLink],
) -> Result<()> {
  for link in links {
    if validate_link(&link.href)?.is_none() {
      // Check the URL shape independently of the current public origin.
      // An imported URL may resolve after moving the document to another site.
      let (authority, path) = link
        .href
        .strip_prefix("https://")
        .and_then(|href| href.split_once('?'))
        .and_then(|(base, _)| base.split_once('/'))
        .context("expected an absolute HTTPS reader URL")?;
      ensure!(
        !authority.is_empty()
          && !authority.contains('@')
          && path.is_empty(),
        "expected an absolute HTTPS reader URL"
      );
      let url = url::Url::parse(&link.href)?;
      let mut query = url.query_pairs();
      ensure!(
        url.fragment().is_none()
          && query.next().is_some_and(|(name, path)| name
            == "read"
            && !path.is_empty())
          && query.next().is_none(),
        "expected a single read address in the HTTPS reader URL"
      );
    }
  }
  Ok(())
}

fn internal_address(address: &str) -> Result<(Uuid, &str)> {
  let (id, suffix) = address
    .split_at(address.find('#').unwrap_or(address.len()));
  if let Some(anchor) = suffix.strip_prefix('#') {
    NodeKey::try_from(anchor.to_owned())?;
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
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Block {
  Section {
    #[serde(default)]
    anchor: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_object")]
    heading: Heading,
    children: Vec<Block>,
  },
  Paragraph {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    children: Vec<Inline>,
  },
  HorizontalRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
  },
  Image {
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
    #[serde(
      deserialize_with = "image::deserialize_description"
    )]
    element_description: String,
    #[serde(
      default,
      deserialize_with = "image::deserialize_thumbnail",
      skip_serializing_if = "Option::is_none"
    )]
    thumbnail: Option<Thumbnail>,
  },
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
    children: Vec<Block>,
  },
  Collapse {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_frame_title",
      skip_serializing_if = "Option::is_none"
    )]
    title: Option<String>,
    default_close: bool,
    children: Vec<Block>,
  },
  Box {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_frame_title",
      skip_serializing_if = "Option::is_none"
    )]
    title: Option<String>,
    kind: BoxKind,
    children: Vec<Block>,
  },
  List {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    ordered: bool,
    children: Vec<ListItem>,
  },
  Table {
    #[serde(default)]
    anchor: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    caption: Option<String>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    header_position: Option<HeaderPosition>,
    children: Vec<Row>,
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
    children: Vec<Inline>,
  },
  Emphasis {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    children: Vec<Inline>,
  },
  Italic {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    children: Vec<Inline>,
  },
  Small {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    children: Vec<Inline>,
  },
  Strike {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    children: Vec<Inline>,
  },
  Link {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    href: String,
    children: Vec<Inline>,
  },
  Ruby {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_reading")]
    reading: String,
    children: Vec<Inline>,
  },
  TextColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_color")]
    color: String,
    children: Vec<Inline>,
  },
  BackgroundColor {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(deserialize_with = "deserialize_color")]
    color: String,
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
      Self::Text { .. } | Self::Code { .. } => &[],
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
    children: Vec<Cell>,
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
  TableCell {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key: Option<NodeKey>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    header: Option<bool>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    rowspan: Option<NonZeroU64>,
    #[serde(
      default,
      deserialize_with = "deserialize_present",
      skip_serializing_if = "Option::is_none"
    )]
    colspan: Option<NonZeroU64>,
    children: Vec<Inline>,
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

fn deserialize_frame_title<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<Option<String>, D::Error> {
  let title = String::deserialize(deserializer)?;
  if !nonblank_line(&title) {
    return Err(serde::de::Error::custom(
      "expected a nonblank one-line frame title",
    ));
  }
  Ok(Some(title))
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
    let keys = body.validate(true)?;
    Ok(Self { body, keys })
  }

  /// Whether this write supplied metadata.links, including an empty array.
  pub fn has_explicit_links(&self) -> bool {
    self.body.explicit_links().is_some()
  }

  pub fn into_document(self) -> Result<Document> {
    Ok(Document(self.body.upgrade_tables(self.keys)?))
  }
}

impl Body {
  fn explicit_links(&self) -> Option<&[DocumentLink]> {
    self.metadata.as_ref()?.links.as_deref()
  }

  #[cfg(target_arch = "wasm32")]
  pub(crate) fn upgrade_draft(mut self) -> Result<Self> {
    // Drafts can contain unfinished titles, captions and link targets.
    // All structural, key and original schema checks still apply.
    let keys = self.validate(false)?;
    self.upgrade_tables(keys)
  }

  fn validate(
    &mut self,
    validate_text: bool,
  ) -> Result<HashSet<NodeKey>> {
    ensure!(
      matches!(self.schema_version, 1..=8),
      "unsupported SSDF version {}",
      self.schema_version
    );
    ensure!(
      self.schema_version >= 5 || self.metadata.is_none(),
      "SSDF metadata requires v5"
    );
    if let Some(links) = self.explicit_links() {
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
    let mut walk =
      KeyWalk::new(self.schema_version, &mut collect);
    walk.validate_text = validate_text;
    self.root.walk_keys(&mut walk)?;
    self.root.visit_tables(&mut |position, rows| {
      table::validate(self.schema_version, *position, rows)
    })?;
    Ok(keys)
  }

  fn upgrade_tables(
    mut self,
    mut keys: HashSet<NodeKey>,
  ) -> Result<Self> {
    if self.schema_version < 4 {
      let mut remaining = table::MAX_PADDING_CELLS;
      self.root.visit_tables(&mut |position, rows| {
        *position = Some(table::upgrade(
          rows,
          &mut keys,
          &mut remaining,
        )?);
        self.schema_version = 4;
        Ok(())
      })?;
    }
    Ok(self)
  }
}

impl Document {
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
      schema_version: 1,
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

  /// Authored references stored in the SSDF metadata, in their original order.
  pub fn explicit_links(&self) -> &[DocumentLink] {
    self.0.explicit_links().unwrap_or_default()
  }

  /// Keep v6 and later after replacing a body, even after removing newer nodes.
  /// For legacy v1–v5 bodies keep the original full-replacement contract.
  pub fn upgrade_to_match(
    &self,
    previous: &Self,
  ) -> Option<Self> {
    if previous.0.schema_version < 6
      || self.0.schema_version >= previous.0.schema_version
    {
      return None;
    }
    let mut upgraded = self.clone();
    upgraded.0.schema_version = previous.0.schema_version;
    Some(upgraded)
  }

  /// Replace authored references, upgrading older bodies to at least v5.
  pub fn set_explicit_links(
    &mut self,
    links: Vec<DocumentLink>,
  ) -> Result<()> {
    validate_explicit_links(&links)?;
    self.0.schema_version = self.0.schema_version.max(5);
    self
      .0
      .metadata
      .get_or_insert_with(Metadata::default)
      .links = Some(links);
    Ok(())
  }

  /// Collect the distinct asset UUIDs referenced by image blocks in the body.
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
      body.schema_version,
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

  /// Redirect references within a copied subtree, preserving document-local anchors.
  pub fn remap_links(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> Result<()> {
    if copies.is_empty() {
      return Ok(());
    }
    if let Some(links) = self
      .0
      .metadata
      .as_mut()
      .and_then(|metadata| metadata.links.as_mut())
    {
      for link in links {
        if let Some(href) = remapped_link(&link.href, copies) {
          link.href = href;
        }
      }
    }
    if self.0.schema_version == 1 {
      return Ok(());
    }
    let mut keep_keys =
      |_: &mut Option<NodeKey>, _: bool, _: &[u64]| Ok(());
    let mut walk =
      KeyWalk::new(self.0.schema_version, &mut keep_keys);
    walk.copies = Some(copies);
    self.0.root.walk_keys(&mut walk)
  }

  #[cfg(target_arch = "wasm32")]
  pub(crate) fn into_render(mut self) -> Result<Body> {
    self.0.root.walk_keys(&mut KeyWalk::new(
      self.0.schema_version,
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

type KeyOperation<'a> = dyn FnMut(&mut Option<NodeKey>, bool, &[u64]) -> Result<()>
  + 'a;

struct KeyWalk<'a> {
  version: u8,
  inline_formats: Vec<&'static str>,
  validate_text: bool,
  copies: Option<&'a BTreeMap<Uuid, Uuid>>,
  position: Vec<u64>,
  operation: &'a mut KeyOperation<'a>,
}

impl<'a> KeyWalk<'a> {
  fn new(
    version: u8,
    operation: &'a mut KeyOperation<'a>,
  ) -> Self {
    Self {
      version,
      inline_formats: Vec::new(),
      validate_text: false,
      copies: None,
      position: Vec::new(),
      operation,
    }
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
    minimum_version: u8,
    key: &mut Option<NodeKey>,
    children: &mut [Inline],
  ) -> Result<()> {
    ensure!(
      self.version >= minimum_version,
      "{kind} requires SSDF v{minimum_version} or later"
    );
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
      Self::Table {
        anchor,
        caption,
        children,
        ..
      } => {
        ensure!(
          !walk.validate_text
            || caption
              .as_ref()
              .is_none_or(|text| !text.trim().is_empty()),
          "expected nonblank table caption"
        );
        walk.visit(anchor, true, children)
      }
      Self::Quote { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Collapse { key, children, .. }
      | Self::Box { key, children, .. } => {
        ensure!(
          walk.version >= 7,
          "block frame requires SSDF v7 or later"
        );
        walk.visit(key, false, children)
      }
      Self::Paragraph { key, children } => {
        walk.visit(key, false, children)
      }
      Self::HorizontalRule { key } => {
        ensure!(
          walk.version >= 6,
          "horizontal_rule requires SSDF v6 or later"
        );
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::Image { key, .. } => {
        ensure!(
          walk.version >= 8,
          "image requires SSDF v8 or later"
        );
        walk.visit(key, false, &mut [] as &mut [Self])
      }
      Self::Code { key, .. } => {
        ensure!(
          walk.version >= 2,
          "code_block requires SSDF v2 or later"
        );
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
        ensure!(
          walk.version >= 3,
          "text style requires SSDF v3"
        );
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
        if let Some(copies) = walk.copies
          && let Some(target) = remapped_link(href, copies)
        {
          *href = target;
        }
        walk.visit_inline_format("link", 2, key, children)
      }
      Self::Ruby { key, children, .. } => {
        walk.visit_inline_format("ruby", 7, key, children)?;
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
        walk.visit_inline_format("text_color", 7, key, children)
      }
      Self::BackgroundColor { key, children, .. } => walk
        .visit_inline_format(
          "background_color",
          7,
          key,
          children,
        ),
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
    let Self::TableRow { key, children } = self;
    walk.visit(key, false, children)
  }
}

impl WalkKeys for Cell {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    let Self::TableCell { key, children, .. } = self;
    walk.visit(key, false, children)
  }
}

/// Visit the document UUID in each internal link, including links to an anchor.
pub fn visit_internal_links(
  document: &Document,
  mut visit: impl FnMut(Uuid),
) {
  if document.0.schema_version >= 2 {
    document.0.root.visit_links(&mut |href, _| {
      if let Some(key) = internal_link(href) {
        visit(key);
      }
    });
  }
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
      Self::Image { image_key, .. } => {
        keys.insert(*image_key);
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
      Self::Code { .. }
      | Self::HorizontalRule { .. }
      | Self::Paragraph { .. }
      | Self::Table { .. } => {}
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
      Self::Table { children, .. } => {
        for Row::TableRow { children, .. } in children {
          for Cell::TableCell { children, .. } in children {
            visit_inline_links(children, visit);
          }
        }
      }
      Self::Paragraph { children, .. } => {
        visit_inline_links(children, visit);
      }
      Self::Code { .. }
      | Self::HorizontalRule { .. }
      | Self::Image { .. } => {}
    }
  }
}

fn visit_inline_links(
  nodes: &[Inline],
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
