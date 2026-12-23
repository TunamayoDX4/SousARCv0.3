use crate::{
  catalog::{
    Namespace, StoredDescriptions, advance, claim, encode,
    owner_key,
  },
  index,
};
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use sousarc_model::{Entry, Kind, Scope, User, Workshop};
use sousarc_ssdf::{Document, from_mock, pack_with_limit};
use sousarc_store::{Batch, Record, SharedStore};
use std::collections::BTreeSet;
use uuid::Uuid;

macro_rules! fixture {
  ($path:literal) => {
    include_bytes!(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/",
      $path
    ))
  };
}

macro_rules! document_fixture {
  ($path:literal) => {
    include_bytes!(concat!(
      env!("CARGO_MANIFEST_DIR"),
      "/../../tests/ssdf-v9/",
      $path
    ))
  };
}

fn asset(path: &str) -> Result<&'static [u8]> {
  let bytes: &[u8] = match path {
    "books/sprite-ideas.json" => {
      fixture!("books/sprite-ideas.json")
    }
    "documents/sprite-settings.json" => {
      document_fixture!("documents/sprite-settings.json")
    }
    "documents/sprites-life.json" => {
      document_fixture!("documents/sprites-life.json")
    }
    "documents/sprites-childcare.json" => {
      document_fixture!("documents/sprites-childcare.json")
    }
    "documents/sprites-culture.json" => {
      document_fixture!("documents/sprites-culture.json")
    }
    "documents/sprites-education.json" => {
      document_fixture!("documents/sprites-education.json")
    }
    "documents/sprites-technology.json" => {
      document_fixture!("documents/sprites-technology.json")
    }
    "documents/sprites-money.json" => {
      document_fixture!("documents/sprites-money.json")
    }
    _ => bail!("unknown sprite fixture {path}"),
  };
  Ok(bytes)
}

#[derive(Deserialize)]
struct WorkshopFixture {
  workshop_id: String,
  workshop_title: String,
  books: Vec<String>,
}

#[derive(Deserialize)]
struct BookFixture {
  book_title: String,
  book_id: Option<String>,
  book_uuid: Uuid,
  #[serde(flatten)]
  descriptions: StoredDescriptions,
  body_path: Option<String>,
  child_pages: Vec<PageFixture>,
  #[serde(rename = "book-tags")]
  tags: Vec<TagFixture>,
}

#[derive(Deserialize)]
struct PageFixture {
  page_title: String,
  page_id: Option<String>,
  page_uuid: Uuid,
  #[serde(flatten)]
  descriptions: StoredDescriptions,
  body_path: Option<String>,
  child_pages: Vec<PageFixture>,
}

#[derive(Deserialize)]
struct TagFixture {
  tag_title: String,
  tag_id: Option<String>,
  #[serde(flatten)]
  descriptions: StoredDescriptions,
}

struct Sample {
  max_bytes: usize,
  fresh_keys: bool,
  namespace: Namespace,
  workshop: Uuid,
  claims: BTreeSet<Uuid>,
  rows: Vec<Record>,
  next_order: usize,
}

impl Sample {
  fn load(
    owner: Uuid,
    max_bytes: usize,
    fresh_keys: bool,
  ) -> Result<Self> {
    let fixture: WorkshopFixture =
      serde_json::from_slice(fixture!("workshop-info.json"))?;
    let namespace = Namespace::Owner(owner);
    let workshop = Uuid::now_v7();
    let mut sample = Self {
      max_bytes,
      fresh_keys,
      namespace,
      workshop,
      claims: BTreeSet::from([workshop]),
      rows: vec![(
        namespace.workshop(workshop),
        encode(&Workshop {
          key: workshop.to_string(),
          id: fixture.workshop_id,
          title: fixture.workshop_title,
        })?,
      )],
      next_order: 0,
    };
    for path in fixture.books {
      let book: BookFixture =
        serde_json::from_slice(asset(&path)?)?;
      sample.book(book)?;
    }
    Ok(sample)
  }

  fn book(&mut self, book: BookFixture) -> Result<()> {
    let key = if self.fresh_keys {
      Uuid::now_v7()
    } else {
      book.book_uuid
    };
    self.entry(
      key,
      Entry {
        key: key.to_string(),
        kind: Kind::Book,
        id: book.book_id,
        title: book.book_title,
        parent: None,
        workshop: Some(self.workshop.to_string()),
        scope: None,
      },
      book.descriptions,
      book.body_path.as_deref(),
    )?;
    for page in book.child_pages {
      self.page(key, page)?;
    }
    for definition in book.tags {
      let tag = Uuid::now_v7();
      self.entry(
        tag,
        Entry {
          key: tag.to_string(),
          kind: Kind::Tag,
          id: definition.tag_id,
          title: definition.tag_title,
          parent: Some(key.to_string()),
          workshop: Some(self.workshop.to_string()),
          scope: Some(Scope::Book),
        },
        definition.descriptions,
        None,
      )?;
      self.rows.push((
        self.namespace.assignment(tag, key),
        Vec::new(),
      ));
    }
    Ok(())
  }

  fn page(
    &mut self,
    parent: Uuid,
    page: PageFixture,
  ) -> Result<()> {
    let key = if self.fresh_keys {
      Uuid::now_v7()
    } else {
      page.page_uuid
    };
    self.entry(
      key,
      Entry {
        key: key.to_string(),
        kind: Kind::Page,
        id: page.page_id,
        title: page.page_title,
        parent: Some(parent.to_string()),
        workshop: Some(self.workshop.to_string()),
        scope: None,
      },
      page.descriptions,
      page.body_path.as_deref(),
    )?;
    for child in page.child_pages {
      self.page(key, child)?;
    }
    Ok(())
  }

  fn entry(
    &mut self,
    key: Uuid,
    entry: Entry,
    descriptions: StoredDescriptions,
    path: Option<&str>,
  ) -> Result<()> {
    ensure!(
      self.claims.insert(key),
      "duplicate sprite fixture UUID {key}"
    );
    let row = descriptions.into_row(entry, self.next_order);
    self.next_order += 1;
    let body = path
      .map(|path| from_mock(&row.entry.key, asset(path)?))
      .transpose()?
      .map(Document::into_current);
    self
      .rows
      .push((self.namespace.entry(key), encode(&row)?));
    if let Some(body) = &body {
      let packed = pack_with_limit(body, self.max_bytes)
        .with_context(|| {
          format!(
            "文書 {} の投入に失敗しました",
            row.entry.title
          )
        })?;
      self.rows.push((self.namespace.body(key), packed));
    }
    self.rows.extend(index::records(
      self.namespace,
      key,
      &row,
      body.as_ref(),
    )?);
    Ok(())
  }
}

/// スプライトの WorkShop、文書、Tag の付与、索引を一括で保存する。
pub async fn seed_sprites(
  store: &SharedStore,
  user: &User,
  max_bytes: usize,
) -> Result<()> {
  seed_sprites_with_fresh_keys(store, user, max_bytes, false)
    .await
}

/// 必要に応じて文書 UUID を新規発行し、他の所有者と共存させる。
pub async fn seed_sprites_with_fresh_keys(
  store: &SharedStore,
  user: &User,
  max_bytes: usize,
  fresh_keys: bool,
) -> Result<()> {
  let owner = owner_key(user)?;
  let namespace = Namespace::Owner(owner);
  let marker = namespace.seed_marker();
  let sample = Sample::load(owner, max_bytes, fresh_keys)
    .context("prepare sprite sample")?;
  if store.get(&marker).await?.is_some() {
    return Ok(());
  }
  let revision = namespace.revision();
  let owner_bytes = owner.as_bytes();
  let claims: Vec<_> =
    sample.claims.into_iter().map(claim).collect();

  let mut writes: Vec<_> = sample
    .rows
    .into_iter()
    .map(|(key, data)| (key, Some(data)))
    .collect();
  writes.push((marker.clone(), Some(Vec::new())));
  writes.extend(
    claims
      .iter()
      .map(|key| (key.clone(), Some(owner_bytes.to_vec()))),
  );

  loop {
    let before = store.get(&revision).await?;
    let mut batch = Batch {
      checks: vec![
        (revision.clone(), before),
        (marker.clone(), None),
      ],
      writes: writes.clone(),
    };
    batch
      .checks
      .extend(claims.iter().map(|key| (key.clone(), None)));
    advance(&mut batch, namespace);
    if store.commit(batch).await?
      || store.get(&marker).await?.is_some()
    {
      return Ok(());
    }
    for key in &claims {
      if let Some(existing) = store.get(key).await? {
        // マーカー確認後に同じ所有者の並行処理が確定した場合も成功とする。
        if existing == owner_bytes
          && store.get(&marker).await?.is_some()
        {
          return Ok(());
        }
        bail!("sprite sample UUID already claimed: {key}");
      }
    }
  }
}
