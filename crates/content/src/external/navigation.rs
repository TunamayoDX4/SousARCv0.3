use super::{
  Call, Failure, JSON, Param, Result, decode, document_key,
  encode, query_path, response,
};
use axum::{
  extract::Query,
  http::{Method, Uri},
  response::Response,
};
use serde::{
  Deserialize, Deserializer, Serialize, de::IntoDeserializer,
};
use serde_json::json;
use sousarc_model::{
  Kind,
  external::{HopRange, Hops, Relation},
};
use std::{collections::HashSet, num::NonZeroU32};
use uuid::Uuid;

pub(crate) const DEFAULT_LIMIT: u16 = 25;
pub(crate) const MAX_LIMIT: u16 = 100;
pub(crate) const RELATIONS: [Relation; 8] = [
  Relation::Hierarchy,
  Relation::Children,
  Relation::Siblings,
  Relation::Tags,
  Relation::TagMembers,
  Relation::SharedTags,
  Relation::OutgoingLinks,
  Relation::IncomingLinks,
];

const RESPONSE_LIMIT: usize =
  sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES;
// Leave space for the public summary envelope and handle lease.
const SUMMARY_AUTHORITY_LIMIT: usize = RESPONSE_LIMIT - 128;

#[derive(
  Clone, Copy, PartialEq, Eq, Deserialize, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Include {
  Description,
  Snippet,
}

impl Include {
  fn name(self) -> &'static str {
    match self {
      Self::Description => "description",
      Self::Snippet => "snippet",
    }
  }
}

fn csv_include<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Vec<Include>, D::Error> {
  #[derive(Deserialize)]
  #[serde(untagged)]
  enum Input {
    Csv(String),
    List(Vec<Include>),
  }
  match Input::deserialize(deserializer)? {
    Input::List(items) => Ok(items),
    Input::Csv(value) => value
      .split(',')
      .map(|field| {
        Include::deserialize(field.into_deserializer())
      })
      .collect(),
  }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SummaryQuery {
  #[serde(default, deserialize_with = "csv_include")]
  include: Vec<Include>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RelationsQuery {
  relation: Relation,
  #[serde(default, deserialize_with = "parse_hops")]
  hops: Hops,
  #[serde(default, deserialize_with = "csv_include")]
  include: Vec<Include>,
  limit: Option<u16>,
  cursor: Option<String>,
}

impl SummaryQuery {
  pub(super) fn default_snippet(&mut self) {
    if self.include.is_empty() {
      self.include.push(Include::Snippet);
    }
  }
}

impl RelationsQuery {
  pub(super) fn valid(&self, max: NonZeroU32) -> bool {
    self
      .hops
      .bounds(max)
      .ok()
      .and_then(|hops| {
        relations_path(
          String::new(),
          self.relation,
          hops,
          &self.include,
          self.limit,
          self.cursor.as_deref(),
        )
      })
      .is_some()
  }
}

fn parse_hops<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Hops, D::Error> {
  #[derive(Deserialize)]
  #[serde(untagged)]
  enum Input {
    Text(String),
    Structured(Hops),
  }
  match Input::deserialize(deserializer)? {
    Input::Text(s) => {
      s.parse().map_err(serde::de::Error::custom)
    }
    Input::Structured(hops) => Ok(hops),
  }
}

fn include_query(
  path: String,
  query: &[(&str, &str)],
  include: &[Include],
) -> Option<String> {
  let include = match include {
    [] => return Some(query_path(path, query)),
    [one] => one.name().to_owned(),
    [first, second] if first != second => {
      format!("{},{}", first.name(), second.name())
    }
    _ => return None,
  };
  let mut query = query.to_vec();
  query.push(("include", &include));
  Some(query_path(path, &query))
}

pub(crate) fn summary_path(
  path: String,
  include: &[Include],
) -> Option<String> {
  include_query(path, &[], include)
}

pub(crate) fn relations_path(
  path: String,
  relation: Relation,
  hops: HopRange,
  include: &[Include],
  limit: Option<u16>,
  cursor: Option<&str>,
) -> Option<String> {
  if relation == Relation::Children
    && hops.max > NonZeroU32::MIN
  {
    return None;
  }
  if limit
    .is_some_and(|value| !(1..=MAX_LIMIT).contains(&value))
  {
    return None;
  }
  let relation = json!(relation);
  let mut query = vec![("relation", relation.as_str()?)];
  let hops = (hops.max > NonZeroU32::MIN).then(|| {
    if hops.min == NonZeroU32::MIN {
      Hops::UpTo(hops.max)
    } else {
      Hops::Range(hops)
    }
    .to_string()
  });
  if let Some(hops) = hops.as_deref() {
    query.push(("hops", hops));
  }
  let limit = limit.map(|value| value.to_string());
  if let Some(limit) = limit.as_deref() {
    query.push(("limit", limit));
  }
  if let Some(cursor) = cursor {
    query.push(("cursor", cursor));
  }
  include_query(path, &query, include)
}

#[derive(Deserialize, Serialize)]
struct Description {
  format: String,
  text: String,
}

#[derive(Deserialize, Serialize)]
struct Snippet {
  #[serde(rename = "type")]
  kind: String,
  text: String,
}

#[derive(Deserialize, Serialize)]
struct DocumentFields {
  kind: Kind,
  title: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  id: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  summary: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  description: Option<Description>,
  #[serde(skip_serializing_if = "Option::is_none")]
  snippet: Option<Snippet>,
}

impl DocumentFields {
  fn project(&mut self, include: &[Include]) {
    if !include.contains(&Include::Description) {
      self.description = None;
    }
    if !include.contains(&Include::Snippet) {
      self.snippet = None;
    }
  }
}

#[derive(Deserialize, Serialize)]
struct Summary {
  key: String,
  revision: String,
  #[serde(flatten)]
  fields: DocumentFields,
}

#[derive(Serialize)]
struct HandleDetails {
  handle: String,
  expires_at: u64,
  document: Summary,
}

pub(super) async fn summary(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  let Query(q) = Query::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  read_summary(&call, &id, q).await
}

pub(super) async fn read_summary(
  call: &Call,
  id: &str,
  q: SummaryQuery,
) -> Result<Response> {
  call.require(call.principal.read)?;
  let handle = call.lookup(id).await?;
  let path = summary_path(
    format!("/documents/{}/summary", handle.key),
    &q.include,
  )
  .ok_or_else(Failure::invalid)?;
  let (status, bytes) = call
    .request(Method::GET, &path, None, SUMMARY_AUTHORITY_LIMIT)
    .await?;
  let mut document: Summary = decode(&bytes)?;
  if document_key(&document.key)? != handle.key {
    return Err(Failure::upstream());
  }
  document.fields.project(&q.include);
  let handle = call
    .refresh(&handle)
    .await?
    .ok_or_else(Failure::missing)?;
  let body = encode(&HandleDetails {
    handle: handle.id,
    expires_at: handle.expires_at,
    document,
  })?;
  Ok(response(status, JSON, body, RESPONSE_LIMIT))
}

#[derive(Deserialize)]
struct KeyedDocument {
  #[serde(deserialize_with = "parse_document_key")]
  key: Uuid,
  #[serde(default, deserialize_with = "present")]
  hop: Option<NonZeroU32>,
  #[serde(flatten)]
  fields: DocumentFields,
}

fn parse_document_key<'de, D: Deserializer<'de>>(
  deserializer: D,
) -> std::result::Result<Uuid, D::Error> {
  let key = String::deserialize(deserializer)?;
  document_key(&key).map_err(|_| {
    serde::de::Error::custom("invalid document key")
  })
}

#[derive(Serialize)]
struct HandleSummary {
  handle: String,
  #[serde(skip_serializing_if = "Option::is_none")]
  hop: Option<NonZeroU32>,
  #[serde(flatten)]
  fields: DocumentFields,
}

#[derive(Deserialize, Serialize)]
#[serde(
  deny_unknown_fields,
  bound(deserialize = "D: Deserialize<'de>")
)]
struct RelationPage<D> {
  items: Vec<D>,
  // A one-hop hierarchy requires the parent field even if it is null.
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  parent: Option<Option<D>>,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  ancestors: Option<Vec<D>>,
  #[serde(
    default,
    deserialize_with = "present",
    skip_serializing_if = "Option::is_none"
  )]
  next_cursor: Option<String>,
}

fn present<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  deserializer: D,
) -> std::result::Result<Option<T>, D::Error> {
  T::deserialize(deserializer).map(Some)
}

impl RelationPage<KeyedDocument> {
  fn validate_and_project(
    &mut self,
    source: Uuid,
    query: &RelationsQuery,
    hops: HopRange,
  ) -> Result<()> {
    let multi = hops.max > NonZeroU32::MIN;
    let hierarchy = query.relation == Relation::Hierarchy;
    let ancestor_count =
      self.ancestors.as_ref().map_or(0, Vec::len);
    let count = self.items.len() + ancestor_count;
    if self.parent.is_some() != (hierarchy && !multi)
      || self.ancestors.is_some() != (hierarchy && multi)
      || count
        > usize::from(query.limit.unwrap_or(DEFAULT_LIMIT))
      || self
        .next_cursor
        .as_ref()
        .is_some_and(|cursor| count == 0 || cursor.is_empty())
      || !self.items.is_sorted_by_key(|item| item.hop)
      || self.ancestors.as_ref().is_some_and(|ancestors| {
        !ancestors.is_sorted_by(|a, b| a.hop < b.hop)
      })
    {
      return Err(Failure::upstream());
    }

    let max = match query.relation {
      Relation::Children
      | Relation::Siblings
      | Relation::Tags
      | Relation::TagMembers => NonZeroU32::MIN,
      _ => hops.max,
    };
    let mut seen = HashSet::from([source]);
    for doc in self
      .parent
      .iter_mut()
      .flatten()
      .chain(self.ancestors.iter_mut().flatten())
      .chain(&mut self.items)
    {
      if doc.hop.is_some() != multi
        || (query.relation == Relation::Children
          && doc.fields.kind != Kind::Page)
        || doc
          .hop
          .is_some_and(|hop| hop < hops.min || hop > max)
        || !seen.insert(doc.key)
      {
        return Err(Failure::upstream());
      }
      doc.fields.project(&query.include);
    }
    Ok(())
  }
}

async fn related_document(
  call: &Call,
  document: KeyedDocument,
) -> Result<HandleSummary> {
  Ok(HandleSummary {
    handle: call.issue(document.key).await?.id,
    hop: document.hop,
    fields: document.fields,
  })
}

async fn related_documents(
  call: &Call,
  documents: Vec<KeyedDocument>,
) -> Result<Vec<HandleSummary>> {
  let mut items = Vec::with_capacity(documents.len());
  for document in documents {
    items.push(related_document(call, document).await?);
  }
  Ok(items)
}

pub(super) async fn relations(
  call: Call,
  Param(id): Param<String>,
  uri: Uri,
) -> Result<Response> {
  let Query(q) = Query::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  read_relations(&call, &id, q).await
}

pub(super) async fn read_relations(
  call: &Call,
  id: &str,
  q: RelationsQuery,
) -> Result<Response> {
  call.require(call.principal.read)?;
  let hops = q
    .hops
    .bounds(call.up.max_relation_hops)
    .map_err(|_| Failure::invalid())?;
  let handle = call.lookup(id).await?;
  let path = relations_path(
    format!("/documents/{}/relations", handle.key),
    q.relation,
    hops,
    &q.include,
    q.limit,
    q.cursor.as_deref(),
  )
  .ok_or_else(Failure::invalid)?;
  let (status, bytes) = call
    .request(Method::GET, &path, None, RESPONSE_LIMIT)
    .await?;
  let mut page: RelationPage<KeyedDocument> = decode(&bytes)?;
  page.validate_and_project(handle.key, &q, hops)?;
  let parent = match page.parent {
    Some(Some(parent)) => {
      Some(Some(related_document(call, parent).await?))
    }
    Some(None) => Some(None),
    None => None,
  };
  let ancestors = match page.ancestors {
    Some(ancestors) => {
      Some(related_documents(call, ancestors).await?)
    }
    None => None,
  };
  let projected = RelationPage {
    items: related_documents(call, page.items).await?,
    parent,
    ancestors,
    next_cursor: page.next_cursor,
  };
  Ok(response(
    status,
    JSON,
    encode(&projected)?,
    RESPONSE_LIMIT,
  ))
}
