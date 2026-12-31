mod links;
#[cfg(test)]
mod tests;
pub(crate) mod usages;

pub(crate) use links::{LinkTraversal, linked_documents};

use crate::catalog::{
  Catalog, EntryRow, Namespace, advance, decode, encode,
  owner_key, parse_key,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sousarc_model::{Hit, User};
use sousarc_search::normalize;
use sousarc_ssdf::{
  Document, analyze_overview, searchable_nodes, unpack,
};
use sousarc_store::{Batch, Record, SharedStore};
use std::{collections::BTreeMap, fmt::Write};
use uuid::Uuid;

// UTF-8 の途中で切っても前方一致が成り立つよう、バイト列の先頭を16進表記にする。
// 入力と区切りを区別でき、キー全体は700バイト未満になる。
const INDEXED_BYTES: usize = 256;
const SNIPPET_CHARS: usize = 160;

fn encoded_head(text: &str) -> String {
  let mut head =
    String::with_capacity(2 * text.len().min(INDEXED_BYTES));
  for byte in text.bytes().take(INDEXED_BYTES) {
    write!(head, "{byte:02x}")
      .expect("writing to a String succeeds");
  }
  head
}

fn prefix(
  namespace: Namespace,
  workshop: Option<Uuid>,
) -> String {
  match workshop {
    Some(key) => format!("{}{key}/", namespace.index()),
    None => namespace.index(),
  }
}

#[derive(Serialize, Deserialize)]
struct IndexRow {
  entry: Uuid,
  ordinal: usize,
  field: String,
  anchor: Option<String>,
  text: String,
  snippet: String,
}

impl IndexRow {
  fn new(
    entry: Uuid,
    ordinal: usize,
    field: String,
    anchor: Option<String>,
    text: &str,
    source: &str,
  ) -> Option<Self> {
    let normalized = normalize(text);
    if normalized.is_empty() {
      return None;
    }
    Some(Self {
      entry,
      ordinal,
      field,
      anchor,
      text: normalized,
      snippet: excerpt(source),
    })
  }

  fn position(&self) -> (u8, usize) {
    let group = match self.field.as_str() {
      "title" | "id" => 0,
      "summary" => 1,
      "overview" => 2,
      _ => 3,
    };
    (group, self.ordinal)
  }

  fn record(&self, prefix: &str) -> Result<Record> {
    let head = encoded_head(&self.text);
    Ok((
      format!(
        "{prefix}{head}/{}/{}/{:020}",
        self.entry, self.field, self.ordinal
      ),
      encode(self)?,
    ))
  }
}

fn excerpt(text: &str) -> String {
  let mut chars = text.trim().chars();
  let mut snippet: String =
    chars.by_ref().take(SNIPPET_CHARS).collect();
  if chars.next().is_some() {
    snippet.push('…');
  }
  snippet
}

pub(crate) fn records(
  namespace: Namespace,
  key: Uuid,
  row: &EntryRow,
  body: Option<&Document>,
) -> Result<Vec<Record>> {
  let workshop =
    row.entry.workshop.as_deref().and_then(parse_key);
  ensure!(
    (namespace == Namespace::Global) == workshop.is_none(),
    "search index namespace and workshop mismatch"
  );
  let prefix = prefix(namespace, workshop);
  let mut records = Vec::new();
  let mut add = |ordinal,
                 field: &str,
                 anchor,
                 text: &str,
                 source: &str|
   -> Result<()> {
    if let Some(index) = IndexRow::new(
      key,
      ordinal,
      field.into(),
      anchor,
      text,
      source,
    ) {
      records.push(index.record(&prefix)?);
    }
    Ok(())
  };
  add(0, "title", None, &row.entry.title, &row.entry.title)?;
  if let Some(id) = &row.entry.id {
    add(1, "id", None, id, id)?;
  }
  if let Some(summary) = &row.short_summary {
    add(0, "summary", None, summary, summary)?;
  }
  let overview =
    row.overview_markdown.as_deref().map(analyze_overview);
  if let Some(overview) = &overview {
    for (ordinal, block) in overview.blocks.iter().enumerate() {
      add(ordinal, "overview", None, block, block)?;
    }
  }
  let mut lead = None;
  if let Some(body) = body {
    let mut ordinal = 0;
    for node in searchable_nodes(body) {
      if lead.is_none() && node.field == "body" {
        lead = Some(excerpt(&node.text));
      }
      add(
        ordinal,
        node.field,
        Some(node.anchor.clone()),
        &node.text,
        &node.text,
      )?;
      ordinal += 1;
      for (offset, reading) in &node.readings {
        // Start close enough to include the base even in a long paragraph.
        let start = node.text[..*offset]
          .char_indices()
          .rev()
          .nth(39)
          .map_or(0, |(i, _)| i);
        add(
          ordinal,
          node.field,
          Some(node.anchor.clone()),
          reading,
          &node.text[start..],
        )?;
        ordinal += 1;
      }
    }
  }

  // Non-hex keys never match a query prefix. Keep the body lead independent
  // so editing metadata does not require loading or reindexing the body.
  if let Some(lead) = lead {
    records
      .push((format!("{prefix}!lead/{key}"), encode(&lead)?));
  }
  if let Some(overview) = overview
    && !overview.text.trim().is_empty()
  {
    records.push((
      format!("{prefix}!overview/{key}"),
      encode(&excerpt(&overview.text))?,
    ));
  }
  links::append_records(
    &mut records,
    namespace,
    key,
    row,
    body,
  )?;
  if let Some(body) = body {
    usages::append_records(&mut records, namespace, key, body)?;
  }
  Ok(records)
}

// 再生成した文書1件分の索引だけを差し替える。元の行は既存の生成規則で特定する。
pub(crate) fn replacement(
  namespace: Namespace,
  key: Uuid,
  previous: Option<&EntryRow>,
  previous_body: Option<&Document>,
  next: &EntryRow,
  next_body: Option<&Document>,
) -> Result<Vec<(String, Option<Vec<u8>>)>> {
  let mut old: BTreeMap<_, _> = match previous {
    Some(row) => records(namespace, key, row, previous_body)?
      .into_iter()
      .collect(),
    None => BTreeMap::new(),
  };
  let mut writes = Vec::new();
  for (index_key, bytes) in
    records(namespace, key, next, next_body)?
  {
    if old.remove(&index_key).as_deref() != Some(&bytes) {
      writes.push((index_key, Some(bytes)));
    }
  }
  writes.extend(old.into_keys().map(|key| (key, None)));
  Ok(writes)
}

pub(crate) async fn search(
  store: &SharedStore,
  owner: Uuid,
  catalog: &Catalog,
  workshop: Option<Uuid>,
  query: &str,
) -> Result<Vec<Hit>> {
  let query = normalize(query);
  if query.is_empty() {
    return Ok(Vec::new());
  }
  let head = encoded_head(&query);
  let scopes = catalog
    .workshops
    .keys()
    .copied()
    .filter(|&key| {
      workshop.is_none_or(|selected| selected == key)
    })
    .map(|key| (Namespace::Owner(owner), Some(key)))
    .chain(std::iter::once((Namespace::Global, None)));

  let mut matches =
    BTreeMap::<_, (usize, &EntryRow, IndexRow)>::new();
  for (namespace, scope) in scopes {
    let prefix = prefix(namespace, scope);
    for (_, bytes) in
      store.scan(&format!("{prefix}{head}")).await?
    {
      let row: IndexRow = decode(&bytes)?;
      if !row.text.starts_with(&query) {
        continue;
      }
      let Some((rank, entry)) = catalog.ranked_entry(row.entry)
      else {
        continue;
      };
      if entry.namespace(owner) != namespace
        || entry.entry.workshop.as_deref().and_then(parse_key)
          != scope
      {
        continue;
      }
      // 節内で最初に出現する一致を採用する。見出しは本文より先に現れる。
      let key = (row.entry, row.anchor.clone());
      if matches.get(&key).is_none_or(|(_, _, current)| {
        row.position() < current.position()
      }) {
        matches.insert(key, (rank, entry, row));
      }
    }
  }

  let mut best: Vec<_> = matches.into_values().collect();
  best.sort_unstable_by_key(|(rank, _, row)| {
    (*rank, row.position())
  });
  let mut hits = Vec::with_capacity(best.len());
  let mut current = None;
  let mut description = None;
  for (_, entry, row) in best {
    let scope =
      entry.entry.workshop.as_deref().and_then(parse_key);
    let prefix = prefix(entry.namespace(owner), scope);
    if current != Some(row.entry) {
      current = Some(row.entry);
      description = match &entry.short_summary {
        Some(summary) => Some(summary.clone()),
        None if entry.overview_markdown.is_some() => {
          read_excerpt(store, &prefix, "overview", row.entry)
            .await?
        }
        None => None,
      };
    }
    let snippet = match &description {
      _ if row.field == "table" => row.snippet,
      Some(value) => value.clone(),
      None if row.anchor.is_some() => row.snippet,
      None => read_excerpt(store, &prefix, "lead", row.entry)
        .await?
        .unwrap_or_default(),
    };
    hits.push(Hit {
      entry: entry.entry.clone(),
      field: row.field,
      anchor: row.anchor,
      snippet,
    });
  }
  Ok(hits)
}

async fn read_excerpt(
  store: &SharedStore,
  prefix: &str,
  field: &str,
  entry: Uuid,
) -> Result<Option<String>> {
  store
    .get(&format!("{prefix}!{field}/{entry}"))
    .await?
    .as_deref()
    .map(decode)
    .transpose()
}

pub(crate) async fn body_lead(
  store: &SharedStore,
  owner: Uuid,
  row: &EntryRow,
  key: Uuid,
) -> Result<Option<String>> {
  let workshop =
    row.entry.workshop.as_deref().and_then(parse_key);
  let prefix = prefix(row.namespace(owner), workshop);
  Ok(
    read_excerpt(store, &prefix, "lead", key)
      .await?
      .filter(|lead| !lead.is_empty())
      .map(|lead| lead.chars().take(SNIPPET_CHARS).collect()),
  )
}

/// 所有者の文書と共有 Global Tag の索引を一括で更新する。
/// 本文の展開には文書 API と同じ上限を適用する。
pub async fn reindex(
  store: &SharedStore,
  user: &User,
  max_bytes: usize,
) -> Result<()> {
  rebuild(store, owner_key(user)?, max_bytes, true).await
}

pub(crate) async fn ensure_current(
  store: &SharedStore,
  owner: Uuid,
  max_bytes: usize,
) -> Result<()> {
  rebuild(store, owner, max_bytes, false).await
}

async fn rebuild(
  store: &SharedStore,
  owner: Uuid,
  max_bytes: usize,
  force: bool,
) -> Result<()> {
  let result =
    rebuild_index(store, owner, max_bytes, force).await;
  if result.is_err() {
    crate::observe::resource(
      sousarc_logging::Operation::SearchReindex,
      sousarc_logging::Stage::Prepare,
      sousarc_logging::Level::Error,
      sousarc_logging::Outcome::Failure,
      Some(sousarc_logging::Code::UnknownFailure),
    );
  }
  result
}

async fn rebuild_index(
  store: &SharedStore,
  owner: Uuid,
  max_bytes: usize,
  force: bool,
) -> Result<()> {
  let local = Namespace::Owner(owner);
  let global = Namespace::Global;

  let local_format =
    format!("{}/index-format", local.revision());
  let global_format =
    format!("{}/index-format", global.revision());
  const FORMAT: &[u8] = b"7";
  loop {
    let (local_stamp, global_stamp) = tokio::try_join!(
      store.get(&local_format),
      store.get(&global_format)
    )?;
    let rebuild_local =
      force || local_stamp.as_deref() != Some(FORMAT);
    let rebuild_global =
      force || global_stamp.as_deref() != Some(FORMAT);
    if !rebuild_local && !rebuild_global {
      return Ok(());
    }
    // 走査の前に版を読み、確定までに投入や再索引が行われた場合は再試行する。
    let local_revision = local.revision();
    let global_revision = global.revision();
    let (before_local, before_global) = tokio::try_join!(
      store.get(&local_revision),
      store.get(&global_revision)
    )?;
    let catalog = Catalog::load(store, owner).await?;
    let mut local_records = BTreeMap::new();
    let mut global_records = BTreeMap::new();
    for (key, row) in catalog.visible() {
      let namespace = row.namespace(owner);
      if (namespace == local && !rebuild_local)
        || (namespace == global && !rebuild_global)
      {
        continue;
      }
      let body =
        store.get(&catalog.body_key(namespace, key)).await?;
      let body = body
        .as_deref()
        .map(|bytes| unpack(bytes, max_bytes))
        .transpose()
        .with_context(|| format!("read stored SSDF {key}"))?;
      let records =
        records(namespace, key, row, body.as_ref())?;
      match namespace {
        Namespace::Global => global_records.extend(records),
        Namespace::Owner(_) => local_records.extend(records),
      }
    }

    let mut batch = Batch {
      checks: vec![
        (local_revision, before_local),
        (global_revision, before_global),
      ],
      ..Batch::default()
    };
    for (required, namespace, records, stamp_key, stamp) in [
      (
        rebuild_local,
        local,
        local_records,
        &local_format,
        local_stamp,
      ),
      (
        rebuild_global,
        global,
        global_records,
        &global_format,
        global_stamp,
      ),
    ] {
      if required {
        update(store, &mut batch, namespace, records).await?;
        if stamp.as_deref() != Some(FORMAT) {
          batch.checks.push((stamp_key.clone(), stamp));
          batch
            .writes
            .push((stamp_key.clone(), Some(FORMAT.to_vec())));
        }
      }
    }
    if batch.writes.is_empty() {
      return Ok(());
    }
    if store.commit(batch).await? {
      crate::observe::success(
        sousarc_logging::Operation::SearchReindex,
        sousarc_logging::Stage::Commit,
      );
      return Ok(());
    }
    crate::observe::retry(
      sousarc_logging::Operation::SearchReindex,
    );
  }
}

async fn visit_index<E: From<anyhow::Error>>(
  store: &SharedStore,
  prefix: &str,
  mut visit: impl FnMut(&str, &[u8]) -> Result<(), E>,
) -> Result<(), E> {
  const PAGE: usize = 64;
  let mut before = None;
  loop {
    let rows = store
      .scan_before(prefix, before.as_deref(), PAGE)
      .await?;
    for (key, bytes) in &rows {
      visit(
        key
          .strip_prefix(prefix)
          .context("invalid index key")?,
        bytes,
      )?;
    }
    if rows.len() < PAGE {
      return Ok(());
    }
    before = rows
      .last()
      .map(|(key, _)| key[prefix.len()..].to_owned());
  }
}

async fn update(
  store: &SharedStore,
  batch: &mut Batch,
  namespace: Namespace,
  mut next: BTreeMap<String, Vec<u8>>,
) -> Result<()> {
  let start = batch.writes.len();
  let prefix = namespace.index();
  visit_index(store, &prefix, |suffix, old| -> Result<()> {
    let key = format!("{prefix}{suffix}");
    match next.remove(&key) {
      Some(new) if old == new => {}
      value => batch.writes.push((key, value)),
    }
    Ok(())
  })
  .await?;
  batch.writes.extend(
    next.into_iter().map(|(key, bytes)| (key, Some(bytes))),
  );
  if batch.writes.len() != start {
    advance(batch, namespace);
  }
  Ok(())
}
