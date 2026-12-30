//! API で共有する文書メタデータ。共有キーの外部表現は UUID の文字列。
pub mod external;
mod library;
pub use library::{
  DeletedItem, LibraryCommand, LibraryResult, TransferMode,
  TransferTarget,
};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A non-root public mount, checked *before* URL parsing removes dot
/// segments. The root has no mount and is represented separately by "".
pub fn valid_public_path(path: &str) -> bool {
  let Some(path) = path.strip_prefix('/') else {
    return false;
  };
  path.split('/').enumerate().all(|(i, segment)| {
    !matches!(segment, "" | "." | "..")
      && !(i == 0 && segment == ".well-known")
      && segment.bytes().all(|byte| {
        byte.is_ascii_alphanumeric()
          || matches!(byte, b'-' | b'.' | b'_' | b'~')
      })
  })
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct User {
  pub key: String,
  pub id: String,
  pub display_name: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Workshop {
  pub key: String,
  pub id: String,
  pub title: String,
}

#[derive(
  Clone,
  Copy,
  Debug,
  PartialEq,
  Eq,
  PartialOrd,
  Ord,
  Serialize,
  Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
  Book,
  Page,
  Tag,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
  Global,
  Workshop,
  Book,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Entry {
  pub key: String,
  pub kind: Kind,
  pub id: Option<String>,
  pub title: String,
  pub parent: Option<String>,
  pub workshop: Option<String>,
  pub scope: Option<Scope>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct DocumentCrumb {
  pub segment: String,
  pub entry: Option<Entry>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct DocumentHeader {
  pub entry: Entry,
  pub breadcrumbs: Vec<DocumentCrumb>,
  pub tags: Vec<Entry>,
  pub summary: Option<String>,
  #[serde(default)]
  pub can_create_child_page: bool,
  #[serde(default)]
  pub can_update_document: bool,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub short_summary: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub overview_markdown: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct CollectionItem {
  pub entry: Entry,
  pub path: String,
  pub tags: Vec<Entry>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub short_summary: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub overview_markdown: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub snippet: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct CollectionResponse {
  pub items: Vec<CollectionItem>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub order_revision: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tag_order_revision: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct EditSnapshot<D> {
  pub entry: Entry,
  pub body: Option<D>,
  pub revision: String,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub short_summary: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub overview_markdown: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub tags: Option<Vec<Entry>>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct CreatePage<D> {
  pub parent_key: String,
  pub request_id: String,
  pub id: Option<String>,
  pub title: String,
  pub body: D,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub short_summary: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub overview_markdown: Option<String>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct UpdateDocument<D> {
  pub request_id: String,
  pub base_revision: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub title: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub body: Option<D>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub short_summary: Option<String>,
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub overview_markdown: Option<String>,
  #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
  pub tag_changes: BTreeMap<String, bool>,
  #[serde(
    default,
    deserialize_with = "document_links",
    skip_serializing_if = "Option::is_none"
  )]
  pub links: Option<Vec<external::DocumentLink>>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct SaveReceipt {
  pub entry: Entry,
  pub revision: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Tree {
  pub workshop: Workshop,
  pub entries: Vec<Entry>,
  #[serde(default)]
  pub order_versions: Vec<GroupVersion>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct GroupVersion {
  pub parent: Option<String>,
  pub kind: Kind,
  pub revision: String,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Placement {
  Before,
  After,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct ReorderEntries {
  pub source_key: String,
  pub anchor_key: String,
  #[serde(deserialize_with = "enum_name")]
  pub placement: Placement,
  pub base_revision: String,
}

// MessagePack の列挙型は番号でも表現できる。API は JSON と共通の文字列名を受け取る。
fn enum_name<
  'de,
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
>(
  input: D,
) -> Result<T, D::Error> {
  use serde::de::IntoDeserializer;
  T::deserialize(
    String::deserialize(input)?.into_deserializer(),
  )
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum PagePlacement {
  Before,
  After,
  Last,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct MovePage {
  pub source_key: String,
  pub source_parent_key: String,
  pub destination_parent_key: String,
  #[serde(deserialize_with = "Option::deserialize")]
  pub anchor_key: Option<String>,
  #[serde(deserialize_with = "enum_name")]
  pub placement: PagePlacement,
  pub source_revision: String,
  pub destination_revision: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct MoveEntrySource {
  pub source_key: String,
  #[serde(deserialize_with = "Option::deserialize")]
  pub source_parent_key: Option<String>,
  pub source_revision: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub struct MoveEntries {
  #[serde(deserialize_with = "named_objects")]
  pub entries: Vec<MoveEntrySource>,
  #[serde(deserialize_with = "Option::deserialize")]
  pub destination_parent_key: Option<String>,
  pub destination_revision: String,
  #[serde(deserialize_with = "enum_name")]
  pub placement: PagePlacement,
  #[serde(deserialize_with = "Option::deserialize")]
  pub anchor_key: Option<String>,
}

fn document_links<'de, D: serde::Deserializer<'de>>(
  input: D,
) -> Result<Option<Vec<external::DocumentLink>>, D::Error> {
  named_objects(input).map(Some)
}

fn named_objects<
  'de,
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
>(
  input: D,
) -> Result<Vec<T>, D::Error> {
  // WASM also accepts this DTO from JSON, where struct arrays must be rejected.
  #[derive(Deserialize)]
  #[serde(transparent)]
  #[serde(bound(deserialize = "T: Deserialize<'de>"))]
  struct Named<T>(
    #[serde(deserialize_with = "named_object")] T,
  );

  Ok(
    Vec::<Named<T>>::deserialize(input)?
      .into_iter()
      .map(|source| source.0)
      .collect(),
  )
}

fn named_object<
  'de,
  D: serde::Deserializer<'de>,
  T: Deserialize<'de>,
>(
  input: D,
) -> Result<T, D::Error> {
  use serde::de::{
    MapAccess, Visitor, value::MapAccessDeserializer,
  };

  struct ObjectVisitor<T>(std::marker::PhantomData<T>);
  impl<'de, T: Deserialize<'de>> Visitor<'de>
    for ObjectVisitor<T>
  {
    type Value = T;

    fn expecting(
      &self,
      f: &mut std::fmt::Formatter,
    ) -> std::fmt::Result {
      f.write_str("a named object")
    }

    fn visit_map<M: MapAccess<'de>>(
      self,
      map: M,
    ) -> Result<Self::Value, M::Error> {
      T::deserialize(MapAccessDeserializer::new(map))
    }
  }

  input.deserialize_map(ObjectVisitor(std::marker::PhantomData))
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct SuspendedTag {
  pub page_key: String,
  pub tag_key: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct MovePageReceipt {
  pub suspended_tags: Vec<SuspendedTag>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct ConflictingPageId {
  pub id: String,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct MovePageConflict {
  pub conflicts: Vec<ConflictingPageId>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
pub struct Hit {
  pub entry: Entry,
  pub field: String,
  pub anchor: Option<String>,
  pub snippet: String,
}
