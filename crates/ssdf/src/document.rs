use anyhow::{Context, Result, bail, ensure};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

/// 各ノードに永続キーを付けた検証済みの文書。
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Document(Body);

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(crate) struct Body {
  schema_version: u8,
  #[serde(rename = "doc-root")]
  root: Block,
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
  title: NonBlank,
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

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(try_from = "String")]
struct NonBlank(String);

impl TryFrom<String> for NonBlank {
  type Error = anyhow::Error;

  fn try_from(text: String) -> Result<Self> {
    ensure!(!text.trim().is_empty(), "expected nonblank text");
    Ok(Self(text))
  }
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(try_from = "String")]
struct LinkTarget(String);

impl TryFrom<String> for LinkTarget {
  type Error = anyhow::Error;

  fn try_from(target: String) -> Result<Self> {
    validate_link(&target)?;
    Ok(Self(target))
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

fn internal_link(target: &str) -> Option<Uuid> {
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
      deserialize_with = "deserialize_caption",
      skip_serializing_if = "Option::is_none"
    )]
    caption: Option<NonBlank>,
    children: Vec<Row>,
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
    href: LinkTarget,
    children: Vec<Inline>,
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
    #[serde(default)]
    header: bool,
    children: Vec<Inline>,
  },
}

fn deserialize_caption<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> Result<Option<NonBlank>, D::Error> {
  NonBlank::deserialize(deserializer).map(Some)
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
    let body = deserialize_object(deserializer)?;
    Self::validate(body).map_err(serde::de::Error::custom)
  }
}

impl Document {
  fn validate(mut body: Body) -> Result<Self> {
    ensure!(
      matches!(body.schema_version, 1..=3),
      "unsupported SSDF version {}",
      body.schema_version
    );
    ensure!(
      matches!(&body.root, Block::Section { heading, .. } if heading.level.0 == 1),
      "SSDF doc-root must be a level-1 section"
    );

    let mut keys = HashSet::new();
    body.root.walk_keys(&mut KeyWalk::new(
      body.schema_version,
      &mut |key, _, position| {
        let Some(key) = *key else {
          bail!("missing SSDF node key at {position:?}");
        };
        ensure!(
          keys.insert(key),
          "duplicate SSDF node key at {position:?}"
        );
        Ok(())
      },
    ))?;
    Ok(Self(body))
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

    Self::validate(body)
  }

  /// Redirect references within a copied subtree, preserving document-local anchors.
  pub fn remap_links(
    &mut self,
    copies: &BTreeMap<Uuid, Uuid>,
  ) -> Result<()> {
    if self.0.schema_version == 1 || copies.is_empty() {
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
  inside_link: bool,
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
      inside_link: false,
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
        anchor, children, ..
      } => walk.visit(anchor, true, children),
      Self::Table {
        anchor, children, ..
      } => walk.visit(anchor, true, children),
      Self::Quote { key, children } => {
        walk.visit(key, false, children)
      }
      Self::Paragraph { key, children } => {
        walk.visit(key, false, children)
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
        if let Some(copies) = walk.copies
          && let Some(target) = remapped_link(&href.0, copies)
        {
          href.0 = target;
        }
        ensure!(
          walk.version >= 2,
          "link requires SSDF v2 or later"
        );
        ensure!(!walk.inside_link, "nested SSDF link");
        walk.inside_link = true;
        let result = walk.visit(key, false, children);
        walk.inside_link = false;
        result
      }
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

type SearchField = (String, String, String);

/// Visit the document UUID in each internal link, including links to an anchor.
pub fn visit_internal_links(
  document: &Document,
  mut visit: impl FnMut(Uuid),
) {
  if document.0.schema_version >= 2 {
    document.0.root.visit_links(&mut visit);
  }
}

impl Block {
  fn visit_links(&self, visit: &mut impl FnMut(Uuid)) {
    match self {
      Self::Section { children, .. }
      | Self::Quote { children, .. } => {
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
      Self::Code { .. } => {}
    }
  }
}

fn visit_inline_links(
  nodes: &[Inline],
  visit: &mut impl FnMut(Uuid),
) {
  for node in nodes {
    match node {
      Inline::Link { href, .. } => {
        if let Some(key) = internal_link(&href.0) {
          visit(key);
        }
      }
      Inline::Strong { children, .. }
      | Inline::Emphasis { children, .. }
      | Inline::Italic { children, .. }
      | Inline::Small { children, .. }
      | Inline::Strike { children, .. } => {
        visit_inline_links(children, visit);
      }
      Inline::Text { .. } | Inline::Code { .. } => {}
    }
  }
}

/// 見出しと本文を、そのセクションのアンカーと組にして検索に渡す。
pub fn search_fields(document: &Document) -> Vec<SearchField> {
  let mut fields = Vec::new();
  document.0.root.search("", &mut fields);
  fields
}

impl Block {
  fn search(
    &self,
    section: &str,
    fields: &mut Vec<SearchField>,
  ) {
    match self {
      Self::Section {
        anchor,
        heading,
        children,
      } => {
        let section = String::from(
          anchor.expect("validated section has a key"),
        );
        fields.push((
          "heading".into(),
          section.clone(),
          heading.title.0.clone(),
        ));
        for block in children {
          block.search(&section, fields);
        }
      }
      Self::Paragraph { children, .. } => {
        push_body(fields, section, inline_text(children))
      }
      Self::Code { text, .. } => {
        for line in text.lines() {
          push_body(fields, section, line.to_owned());
        }
      }
      Self::Quote { children, .. } => {
        for block in children {
          block.search(section, fields);
        }
      }
      Self::List { children, .. } => {
        for ListItem::ListItem { children, .. } in children {
          for block in children {
            block.search(section, fields);
          }
        }
      }
      Self::Table { children, .. } => {
        for Row::TableRow { children, .. } in children {
          for Cell::TableCell { children, .. } in children {
            push_body(fields, section, inline_text(children));
          }
        }
      }
    }
  }
}

fn push_body(
  fields: &mut Vec<SearchField>,
  section: &str,
  text: String,
) {
  if !text.trim().is_empty() {
    fields.push(("body".into(), section.into(), text));
  }
}

fn inline_text(nodes: &[Inline]) -> String {
  fn append(nodes: &[Inline], output: &mut String) {
    for node in nodes {
      match node {
        Inline::Text { text, .. }
        | Inline::Code { text, .. } => output.push_str(text),
        Inline::Strong { children, .. }
        | Inline::Emphasis { children, .. }
        | Inline::Italic { children, .. }
        | Inline::Small { children, .. }
        | Inline::Strike { children, .. }
        | Inline::Link { children, .. } => {
          append(children, output)
        }
      }
    }
  }
  let mut text = String::new();
  append(nodes, &mut text);
  text
}
