//! 文書転送形式 v1。整数はヘッダーではビッグエンディアン。
//!
//! * 8 バイトの `SARCDOC\0`、版 u8、種別 u8 (Book=1, Page=2, Tag=3)、
//!   マニフェスト長 u32、マニフェストの SHA-256 (32 バイト)。
//! * マニフェストは下記の構造体を宣言順に rmp-serde の
//!   `to_vec_named` で符号化した唯一の表現。省略値も nil で記録する。
//!   Entry 内の UUID は小文字ハイフン付き文字列、他の UUID は
//!   16 バイトのバイナリ。entries[0] がルートで、親は子に先行し、
//!   同じ親の子は出現順。tags は付与先タグの UUID の列。
//! * 直後に entries 順の本文 (なしはスキップ)、次いで images 順の
//!   画像原本を隙間なく置く。各 Part はこの領域先頭からの offset、
//!   格納長 length、展開長 expanded (いずれもバイト数)、格納バイトの
//!   SHA-256 (小文字 hex)。本文は SSDF pack_with_limit が生成する
//!   展開長付き Zstd 1 フレーム。画像は無圧縮。後続データは許さない。
//!
//! 文書と画像の合計は 1 万件まで。ファイル長と展開後の総量は
//! ヘッダー・マニフェストを含めてそれぞれ 512 MiB まで。
//! ハッシュは破損検出用で、送信者の真正性を保証するものではない。

use crate::{
  Archive, Asset, Item, MAX_BYTES, MAX_ENTRIES, VERSION,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Deserializer, Serialize, de};
use sha2::{Digest, Sha256};
use sousarc_model::{Entry, Kind, Scope};
use sousarc_ssdf::{self as ssdf, Document};
use std::{
  collections::{HashMap, HashSet},
  fs::File,
  io::{Read, Seek, Write},
};
use uuid::{Uuid, Variant};
use zstd::zstd_safe;

#[cfg(test)]
mod tests;

/// Distinguish configured size bounds from malformed input at the HTTP edge.
#[derive(Debug)]
pub struct LimitExceeded(&'static str);

impl std::fmt::Display for LimitExceeded {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    write!(f, "{} limit exceeded", self.0)
  }
}
impl std::error::Error for LimitExceeded {}

const MAGIC: &[u8; 8] = b"SARCDOC\0";
const HEADER: usize = MAGIC.len() + 1 + 1 + 4 + 32;

fn kind_code(kind: Kind) -> u8 {
  match kind {
    Kind::Book => 1,
    Kind::Page => 2,
    Kind::Tag => 3,
  }
}

fn check_count(entries: usize, images: usize) -> Result<()> {
  ensure!(
    entries + images <= MAX_ENTRIES,
    LimitExceeded("archive count")
  );
  Ok(())
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
  #[serde(deserialize_with = "limited_vec")]
  entries: Vec<Record>,
  #[serde(deserialize_with = "limited_vec")]
  images: Vec<Image>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
  entry: Entry,
  lineage: Uuid,
  #[serde(deserialize_with = "limited_vec")]
  bases: Vec<Uuid>,
  short_summary: Option<String>,
  overview_markdown: Option<String>,
  #[serde(deserialize_with = "limited_vec")]
  tags: Vec<Uuid>,
  body: Option<Part>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Image {
  key: Uuid,
  id: String,
  display_name: String,
  description: String,
  data: Part,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
  offset: usize,
  length: usize,
  expanded: usize,
  sha256: String,
}

// MessagePack は配列長が先頭にある。要素を確保する前に検査する。
fn limited_vec<'de, D, T>(input: D) -> Result<Vec<T>, D::Error>
where
  D: Deserializer<'de>,
  T: Deserialize<'de>,
{
  struct List<T>(std::marker::PhantomData<T>);
  impl<'de, T: Deserialize<'de>> de::Visitor<'de> for List<T> {
    type Value = Vec<T>;

    fn expecting(
      &self,
      f: &mut std::fmt::Formatter,
    ) -> std::fmt::Result {
      f.write_str("a bounded MessagePack array")
    }

    fn visit_seq<A: de::SeqAccess<'de>>(
      self,
      seq: A,
    ) -> Result<Self::Value, A::Error> {
      if seq.size_hint().is_none_or(|n| n > MAX_ENTRIES) {
        return Err(de::Error::custom(
          "archive count limit exceeded",
        ));
      }
      Vec::deserialize(de::value::SeqAccessDeserializer::new(
        seq,
      ))
    }
  }
  input.deserialize_seq(List(std::marker::PhantomData))
}

#[derive(Default)]
struct Layout {
  stored: usize,
  expanded: usize,
}

impl Layout {
  fn append(
    &mut self,
    bytes: &[u8],
    expanded: usize,
  ) -> Result<Part> {
    let part = Part {
      offset: self.stored,
      length: bytes.len(),
      expanded,
      sha256: format!("{:x}", Sha256::digest(bytes)),
    };
    self.accept(&part)?;
    Ok(part)
  }

  fn accept(&mut self, part: &Part) -> Result<()> {
    ensure!(
      part.offset == self.stored
        && part.length != 0
        && part.expanded != 0,
      "invalid archive part range"
    );
    ensure!(
      part.length <= MAX_BYTES - self.stored
        && part.expanded <= MAX_BYTES - self.expanded,
      LimitExceeded("archive size")
    );
    self.stored += part.length;
    self.expanded += part.expanded;
    Ok(())
  }

  fn total(&self, manifest_len: usize) -> Result<usize> {
    ensure!(
      HEADER + manifest_len
        <= MAX_BYTES - self.stored.max(self.expanded),
      LimitExceeded("archive size")
    );
    Ok(HEADER + manifest_len + self.stored)
  }
}

fn frame_size(bytes: &[u8]) -> Result<usize> {
  let size = zstd_safe::get_frame_content_size(bytes)
    .ok()
    .flatten()
    .context("missing SSDF frame size")?;
  Ok(usize::try_from(size)?)
}

pub fn write(
  out: &mut File,
  archive: &Archive,
  max_document_bytes: usize,
) -> Result<()> {
  validate(archive)?;
  let mut layout = Layout::default();
  let mut bodies = Vec::new();
  let mut entries = Vec::new();
  for item in &archive.entries {
    let body = if let Some(doc) = &item.body {
      let limit =
        max_document_bytes.min(MAX_BYTES - layout.expanded);
      let bytes = ssdf::pack_with_limit(doc, limit)?;
      let part = layout.append(&bytes, frame_size(&bytes)?)?;
      bodies.push(bytes);
      Some(part)
    } else {
      None
    };
    entries.push(Record {
      entry: item.entry.clone(),
      lineage: item.lineage,
      bases: item.bases.clone(),
      short_summary: item.short_summary.clone(),
      overview_markdown: item.overview_markdown.clone(),
      tags: item.tags.clone(),
      body,
    });
  }
  let mut images = Vec::new();
  for asset in &archive.images {
    images.push(Image {
      key: asset.key,
      id: asset.id.clone(),
      display_name: asset.display_name.clone(),
      description: asset.description.clone(),
      data: layout.append(&asset.bytes, asset.bytes.len())?,
    });
  }
  let manifest =
    rmp_serde::to_vec_named(&Manifest { entries, images })?;
  layout.total(manifest.len())?;
  out.rewind()?;
  out.set_len(0)?;
  out.write_all(MAGIC)?;
  out.write_all(&[
    VERSION,
    kind_code(archive.entries[0].entry.kind),
  ])?;
  out.write_all(&(manifest.len() as u32).to_be_bytes())?;
  out.write_all(&Sha256::digest(&manifest))?;
  out.write_all(&manifest)?;
  for bytes in bodies {
    out.write_all(&bytes)?;
  }
  for asset in &archive.images {
    out.write_all(&asset.bytes)?;
  }
  Ok(())
}

fn read_manifest(
  input: &mut File,
  size: usize,
) -> Result<(Manifest, usize)> {
  let mut header = [0; HEADER];
  input.read_exact(&mut header)?;
  ensure!(&header[..8] == MAGIC, "invalid archive magic");
  ensure!(header[8] == VERSION, "unsupported archive version");
  let len =
    u32::from_be_bytes(header[10..14].try_into()?) as usize;
  ensure!(len <= size - HEADER, "invalid manifest length");
  let mut bytes = vec![0; len];
  input.read_exact(&mut bytes)?;
  let hash = &header[14..];
  ensure!(
    Sha256::digest(&bytes)[..] == *hash,
    "manifest checksum mismatch"
  );
  let mut decoder =
    rmp_serde::Deserializer::from_read_ref(&bytes);
  decoder.set_max_depth(8);
  let manifest = Manifest::deserialize(&mut decoder)?;
  check_count(manifest.entries.len(), manifest.images.len())?;
  // Serde 単体では構造体の位置配列、列挙型の番号、Entry の未知の
  // フィールド、末尾の余分な値なども通る。正規形と照合して排除する。
  let mut canonical = Sha256::new();
  rmp_serde::encode::write_named(&mut canonical, &manifest)?;
  ensure!(
    canonical.finalize()[..] == *hash,
    "noncanonical manifest"
  );
  let root =
    manifest.entries.first().context("missing root")?;
  ensure!(
    kind_code(root.entry.kind) == header[9],
    "archive kind mismatch"
  );
  Ok((manifest, len))
}

impl Part {
  fn read(&self, input: &mut File) -> Result<Vec<u8>> {
    let mut bytes = vec![0; self.length];
    input.read_exact(&mut bytes)?;
    ensure!(
      format!("{:x}", Sha256::digest(&bytes)) == self.sha256,
      "part checksum mismatch"
    );
    Ok(bytes)
  }

  fn document(&self, input: &mut File) -> Result<Document> {
    let bytes = self.read(input)?;
    ensure!(
      zstd_safe::find_frame_compressed_size(&bytes)
        == Ok(bytes.len())
        && frame_size(&bytes)? == self.expanded,
      "invalid SSDF frame length"
    );
    ssdf::unpack(&bytes, self.expanded)
  }
}

pub fn read(
  input: &mut File,
  max_document_bytes: usize,
  max_image_bytes: usize,
) -> Result<Archive> {
  input.rewind()?;
  let size = usize::try_from(input.metadata()?.len())?;
  ensure!(
    (HEADER..=MAX_BYTES).contains(&size),
    "invalid archive size"
  );
  let (manifest, len) = read_manifest(input, size)?;
  // 展開・画像の確保に先立って全範囲を確認する。
  let mut layout = Layout::default();
  for part in
    manifest.entries.iter().filter_map(|e| e.body.as_ref())
  {
    ensure!(
      part.expanded <= max_document_bytes,
      LimitExceeded("document size")
    );
    layout.accept(part)?;
  }
  for image in &manifest.images {
    ensure!(
      image.data.expanded == image.data.length,
      "invalid image length"
    );
    ensure!(
      image.data.length <= max_image_bytes,
      LimitExceeded("image size")
    );
    layout.accept(&image.data)?;
  }
  ensure!(
    layout.total(len)? == size,
    "archive length mismatch"
  );

  let mut entries = Vec::new();
  for record in manifest.entries {
    entries.push(Item {
      entry: record.entry,
      lineage: record.lineage,
      bases: record.bases,
      short_summary: record.short_summary,
      overview_markdown: record.overview_markdown,
      tags: record.tags,
      body: record
        .body
        .map(|part| part.document(input))
        .transpose()?,
    });
  }
  let mut images = Vec::new();
  for image in manifest.images {
    images.push(Asset {
      key: image.key,
      id: image.id,
      display_name: image.display_name,
      description: image.description,
      bytes: image.data.read(input)?.into(),
    });
  }
  let archive = Archive { entries, images };
  validate(&archive)?;
  Ok(archive)
}

fn v7(key: Uuid) -> bool {
  key.get_version_num() == 7
    && key.get_variant() == Variant::RFC4122
}

fn validate_metadata(item: &Item) -> Result<Uuid> {
  let entry = &item.entry;
  let key = Uuid::parse_str(&entry.key)?;
  ensure!(
    v7(key) && key.to_string() == entry.key && v7(item.lineage),
    "invalid document UUID"
  );
  ensure!(entry.workshop.is_none(), "unexpected workshop");
  ensure!(!entry.title.trim().is_empty(), "missing title");
  if let Some(id) = &entry.id {
    ensure!(
      (4..=32).contains(&id.len())
        && id.bytes().all(|c| c.is_ascii_alphanumeric()
          || matches!(c, b'-' | b'_')),
      "invalid document ID"
    );
  }
  if let Some(summary) = &item.short_summary {
    ensure!(
      !summary.contains([
        '\n', '\r', '\u{b}', '\u{c}', '\u{85}', '\u{2028}',
        '\u{2029}'
      ]) && ssdf::summary_units(summary) <= 80,
      "invalid short summary"
    );
  }
  if let Some(markdown) = &item.overview_markdown {
    ensure!(
      ssdf::try_analyze_overview(markdown)?.units <= 600,
      "invalid overview"
    );
  }
  let mut bases = HashSet::new();
  ensure!(
    (1..=8).contains(&item.bases.len())
      && item
        .bases
        .iter()
        .all(|id| !id.is_nil() && bases.insert(id)),
    "invalid comparison IDs"
  );
  Ok(key)
}

fn validate(archive: &Archive) -> Result<()> {
  check_count(archive.entries.len(), archive.images.len())?;
  let root =
    &archive.entries.first().context("missing root")?.entry;
  ensure!(root.parent.is_none(), "unexpected root parent");
  ensure!(
    root.kind != Kind::Tag || archive.entries.len() == 1,
    "expected a standalone tag"
  );
  let mut documents = HashMap::new();
  let mut tags = HashSet::new();
  let mut required_images = HashSet::new();
  let mut dependencies = HashSet::new();
  for (index, item) in archive.entries.iter().enumerate() {
    let key = validate_metadata(item)?;
    let entry = &item.entry;
    let parent = entry.parent.as_deref();
    match entry.kind {
      Kind::Tag => {
        let scope = entry.scope.context("missing tag scope")?;
        let attached =
          scope == Scope::Book && root.kind == Kind::Book;
        ensure!(
          parent == attached.then_some(root.key.as_str()),
          "invalid tag parent"
        );
        ensure!(
          item.tags.is_empty(),
          "tag cannot have assignments"
        );
        tags.insert(key);
        if !attached && index != 0 {
          dependencies.insert(key);
        }
      }
      Kind::Book | Kind::Page => {
        ensure!(
          entry.scope.is_none(),
          "unexpected document scope"
        );
        if index != 0 {
          ensure!(
            entry.kind == Kind::Page
              && matches!(
                parent.and_then(|id| documents.get(id)),
                Some(Kind::Book | Kind::Page)
              ),
            "expected an earlier Book or Page parent"
          );
        }
      }
    }
    ensure!(
      documents
        .insert(entry.key.as_str(), entry.kind)
        .is_none(),
      "duplicate document UUID"
    );
    if let Some(doc) = &item.body {
      required_images.extend(doc.image_keys());
    }
  }

  for item in &archive.entries {
    let mut assigned = HashSet::new();
    for key in &item.tags {
      ensure!(
        tags.contains(key) && assigned.insert(key),
        "invalid tag assignment"
      );
      dependencies.remove(key);
    }
    // sarcdoc リンクは収録範囲外も指せる。独立して同梱するタグは
    // 本体からの直接参照または付与が必要。タグ同士の循環だけでは不可。
    if dependencies.is_empty()
      || (item.entry.kind == Kind::Tag
        && item.entry.parent.is_none())
    {
      continue;
    }
    mark_linked_tags(item, &mut dependencies);
  }
  ensure!(dependencies.is_empty(), "unused tag dependency");

  for asset in &archive.images {
    ensure!(
      v7(asset.key)
        && !documents
          .contains_key(asset.key.to_string().as_str())
        && required_images.remove(&asset.key),
      "duplicate or unreferenced image UUID"
    );
  }
  ensure!(required_images.is_empty(), "missing image");
  Ok(())
}

fn mark_linked_tags(item: &Item, unused: &mut HashSet<Uuid>) {
  if let Some(body) = &item.body {
    ssdf::visit_internal_links(body, |key| {
      unused.remove(&key);
    });
  }
  let mut visit = |href: &str| {
    if let Some(address) = href.strip_prefix("sarcdoc:")
      && let Some(key) = address.split('#').next()
      && let Ok(key) = Uuid::parse_str(key)
    {
      unused.remove(&key);
    }
  };
  if let Some(body) = &item.body {
    for link in body.explicit_links() {
      visit(&link.href);
    }
  }
  if let Some(markdown) = &item.overview_markdown {
    ssdf::visit_overview_link_hrefs(markdown, visit);
  }
}
