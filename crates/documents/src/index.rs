use crate::catalog::{
  Catalog, EntryRow, Namespace, advance, decode, encode,
  owner_key, parse_key,
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sousarc_model::{Hit, User};
use sousarc_ssdf::{Document, search_fields, unpack};
use sousarc_store::{Batch, Record, SharedStore};
use std::{collections::BTreeMap, fmt::Write};
use unicode_normalization::UnicodeNormalization;
use uuid::Uuid;

// UTF-8 の途中で切っても前方一致が成り立つよう、バイト列の先頭を16進表記にする。
// 入力と区切りを区別でき、キー全体は700バイト未満になる。
const INDEXED_BYTES: usize = 256;
const SNIPPET_CHARS: usize = 160;

fn normalized(text: &str) -> String {
  let normalized: String =
    text.nfkc().flat_map(char::to_lowercase).collect();
  normalized.trim().to_owned()
}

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
  ) -> Option<Self> {
    let normalized = normalized(text);
    if normalized.is_empty() {
      return None;
    }
    let mut chars = text.trim().chars();
    let mut snippet: String =
      chars.by_ref().take(SNIPPET_CHARS).collect();
    if chars.next().is_some() {
      snippet.push('…');
    }
    Some(Self {
      entry,
      ordinal,
      field,
      anchor,
      text: normalized,
      snippet,
    })
  }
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
  let title = std::iter::once((
    "title".into(),
    None,
    row.entry.title.clone(),
  ));
  let id = row
    .entry
    .id
    .iter()
    .map(|id| ("id".into(), None, id.clone()));
  let body = body
    .into_iter()
    .flat_map(search_fields)
    .map(|(field, anchor, text)| (field, Some(anchor), text));
  title
    .chain(id)
    .chain(body)
    .enumerate()
    .filter_map(|(ordinal, (field, anchor, text))| {
      IndexRow::new(key, ordinal, field, anchor, &text)
    })
    .map(|row| {
      let head = encoded_head(&row.text);
      let ordinal = row.ordinal;
      Ok((
        format!("{prefix}{head}/{key}/{ordinal:020}"),
        encode(&row)?,
      ))
    })
    .collect()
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
  let query = normalized(query);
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

  let mut matches = BTreeMap::<_, (&EntryRow, IndexRow)>::new();
  for (namespace, scope) in scopes {
    let prefix = prefix(namespace, scope);
    for (_, bytes) in
      store.scan(&format!("{prefix}{head}")).await?
    {
      let row: IndexRow = decode(&bytes)?;
      if !row.text.starts_with(&query) {
        continue;
      }
      let Some(entry) = catalog.entry(row.entry) else {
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
      if matches.get(&key).is_none_or(|(_, current)| {
        row.ordinal < current.ordinal
      }) {
        matches.insert(key, (entry, row));
      }
    }
  }

  let mut best: Vec<_> = matches.into_values().collect();
  best.sort_by(|(left, a), (right, b)| {
    left
      .sort_key()
      .cmp(&right.sort_key())
      .then(a.ordinal.cmp(&b.ordinal))
  });
  Ok(
    best
      .into_iter()
      .map(|(entry, row)| Hit {
        entry: entry.entry.clone(),
        field: row.field,
        anchor: row.anchor,
        snippet: row.snippet,
      })
      .collect(),
  )
}

/// 所有者の文書と共有 Global Tag の索引を一括で更新する。
/// 本文の展開には文書 API と同じ上限を適用する。
pub async fn reindex(
  store: &SharedStore,
  user: &User,
  max_bytes: usize,
) -> Result<()> {
  let owner = owner_key(user)?;
  let local = Namespace::Owner(owner);
  let global = Namespace::Global;

  loop {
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
    update(store, &mut batch, local, local_records).await?;
    update(store, &mut batch, global, global_records).await?;
    if batch.writes.is_empty() || store.commit(batch).await? {
      return Ok(());
    }
  }
}

async fn update(
  store: &SharedStore,
  batch: &mut Batch,
  namespace: Namespace,
  mut next: BTreeMap<String, Vec<u8>>,
) -> Result<()> {
  let start = batch.writes.len();
  for (key, old) in store.scan(&namespace.index()).await? {
    match next.remove(&key) {
      Some(new) if old == new => {}
      value => batch.writes.push((key, value)),
    }
  }
  batch.writes.extend(
    next.into_iter().map(|(key, bytes)| (key, Some(bytes))),
  );
  if batch.writes.len() != start {
    advance(batch, namespace);
  }
  Ok(())
}
