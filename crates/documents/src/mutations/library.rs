mod transfer;
pub(super) use transfer::serial_id;

use super::{Editor, editable, msgpack_body, valid_id};
use crate::observe;
use crate::{
  api::{ApiError, ApiResult, Owner, msgpack},
  catalog::{
    Catalog, EntryRow, Group, Namespace, OrderRecord,
    WorkingEntry, WorkingVersion, advance, claim, decode,
    encode, parse_key,
  },
  index,
};
use anyhow::{Context, Result};
use axum::{
  extract::{Request, State},
  http::StatusCode,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_logging::{Operation, Stage};
use sousarc_model::{
  DeletedItem, Entry, Kind, LibraryCommand, LibraryResult,
  Scope, Workshop,
};
use sousarc_ssdf::{Document, decode_named, unpack};
use sousarc_store::Batch;
use uuid::Uuid;

const INVALID: ApiError = ApiError(StatusCode::BAD_REQUEST);
const CONFLICT: ApiError = ApiError(StatusCode::CONFLICT);

fn uuid(key: &str) -> Result<Uuid, ApiError> {
  parse_key(key).ok_or(ApiError::NOT_FOUND)
}

#[derive(Serialize, Deserialize)]
struct Completed {
  fingerprint: [u8; 32],
  result: LibraryResult,
}

fn request_id(input: &LibraryCommand) -> Option<&str> {
  use LibraryCommand::*;
  match input {
    CreateWorkshop { request_id, .. }
    | CreateBook { request_id, .. }
    | CreateTag { request_id, .. }
    | Paste { request_id, .. }
    | Delete { request_id, .. }
    | Restore { request_id, .. } => Some(request_id),
    CheckDelete { .. }
    | CheckPaste { .. }
    | ListDeleted { .. } => None,
  }
}

fn revision(bytes: Option<&[u8]>) -> Result<String> {
  bytes
    .map(Uuid::from_slice)
    .transpose()
    .context("invalid catalog revision")
    .map(|v| v.map_or_else(|| "0".into(), |v| v.to_string()))
}

pub(super) async fn command(
  Owner { key: owner, .. }: Owner,
  State(editor): State<Editor>,
  request: Request,
) -> ApiResult {
  let bytes =
    msgpack_body(request, editor.request_limit).await?;
  let input: LibraryCommand =
    decode_named(&bytes).map_err(|_| INVALID)?;
  let operation = if request_id(&input).is_some() {
    Operation::LibraryChange
  } else {
    Operation::DocumentRead
  };
  let result = execute(owner, editor, input).await;
  if let Err(error) = &result {
    observe::rejected(operation, Stage::Verify, error.0).await;
  }
  result
}

async fn execute(
  owner: Uuid,
  editor: Editor,
  input: LibraryCommand,
) -> ApiResult {
  let ns = Namespace::Owner(owner);
  let request = request_id(&input)
    .map(|id| {
      if id.trim().is_empty() {
        return Err(INVALID);
      }
      let key = ns.receipt(&format!(
        "library/{:x}",
        Sha256::digest(id.as_bytes())
      ));
      let fingerprint: [u8; 32] =
        Sha256::digest(encode(&input)?).into();
      Ok((key, fingerprint))
    })
    .transpose()?;
  let local_revision = ns.revision();
  let global_revision = Namespace::Global.revision();
  loop {
    let (local, global) = tokio::try_join!(
      editor.store.get(&local_revision),
      editor.store.get(&global_revision)
    )?;
    if let Some((key, fingerprint)) = &request
      && let Some(bytes) = editor.store.get(key).await?
    {
      let completed: Completed = decode(&bytes)?;
      return if completed.fingerprint == *fingerprint {
        observe::success(
          Operation::DocumentReplay,
          Stage::Reused,
        );
        msgpack(&completed.result)
      } else {
        Err(CONFLICT)
      };
    }
    let global_token = revision(global.as_deref())?;
    let token = format!(
      "{}/{}",
      revision(local.as_deref())?,
      global_token
    );
    match &input {
      LibraryCommand::Paste { revision, .. }
      | LibraryCommand::Delete { revision, .. }
      | LibraryCommand::Restore { revision, .. }
        if revision != &token =>
      {
        return Err(CONFLICT);
      }
      _ => {}
    }
    let library = Library {
      catalog: Catalog::load(&editor.store, owner).await?,
      editor: &editor,
      owner,
      ns,
    };
    let mut batch = Batch::default();
    let outcome = library.apply(&input, &mut batch).await;
    match (&request, outcome) {
      (Some((key, fingerprint)), Ok(mut result)) => {
        batch.checks.extend([
          (local_revision.clone(), local),
          (global_revision.clone(), global),
          (key.clone(), None),
        ]);
        result.revision = format!(
          "{}/{}",
          advance(&mut batch, ns),
          global_token
        );
        let completed = Completed {
          fingerprint: *fingerprint,
          result,
        };
        batch
          .writes
          .push((key.clone(), Some(encode(&completed)?)));
        if editor.store.commit(batch).await? {
          let stage = match input {
            LibraryCommand::Delete { .. } => Stage::Deleted,
            LibraryCommand::Restore { .. } => Stage::Recover,
            LibraryCommand::Paste { .. } => Stage::Commit,
            _ => Stage::Created,
          };
          observe::success(Operation::LibraryChange, stage);
          return msgpack(&completed.result);
        }
        observe::retry(Operation::LibraryChange);
      }
      (_, outcome) => {
        // A concurrent retry can commit the receipt while validation is
        // reading the catalog. Recheck even when reporting a failed command.
        let (now, shared) = tokio::try_join!(
          editor.store.get(&local_revision),
          editor.store.get(&global_revision)
        )?;
        if now == local && shared == global {
          let mut result = outcome?;
          result.revision = token;
          observe::resource(
            Operation::DocumentRead,
            Stage::Verify,
            sousarc_logging::Level::Debug,
            sousarc_logging::Outcome::Success,
            None,
          );
          return msgpack(&result);
        }
      }
    }
  }
}

struct Library<'a> {
  catalog: Catalog,
  editor: &'a Editor,
  owner: Uuid,
  ns: Namespace,
}

struct NewDocument<'a> {
  title: &'a str,
  id: Option<&'a str>,
  short_summary: Option<&'a str>,
  overview_markdown: Option<&'a str>,
}

impl Library<'_> {
  fn workshop(&self, key: &str) -> Result<&Workshop, ApiError> {
    self
      .catalog
      .workshops
      .get(&uuid(key)?)
      .ok_or(ApiError::NOT_FOUND)
  }

  fn claim(&self, batch: &mut Batch, key: Uuid) {
    batch.checks.push((claim(key), None));
    batch
      .writes
      .push((claim(key), Some(self.owner.as_bytes().to_vec())));
  }

  async fn body(
    &self,
    key: Uuid,
    row: &EntryRow,
  ) -> Result<Option<Document>> {
    let path =
      self.catalog.body_key(row.namespace(self.owner), key);
    let Some(bytes) = self.editor.store.get(&path).await?
    else {
      return Ok(None);
    };
    let limit = self.editor.max_bytes;
    crate::observe::spawn_blocking(move || {
      unpack(&bytes, limit)
    })
    .await
    .context("join library document read")?
    .map(Some)
  }

  async fn apply(
    &self,
    input: &LibraryCommand,
    batch: &mut Batch,
  ) -> Result<LibraryResult, ApiError> {
    use LibraryCommand::*;
    match input {
      CreateWorkshop { title, id, .. } => {
        validate_name(title, Some(id))?;
        if self.catalog.workshops.values().any(|w| &w.id == id)
        {
          return Err(CONFLICT);
        }
        let key = Uuid::now_v7();
        self.claim(batch, key);
        let workshop = Workshop {
          key: key.to_string(),
          title: title.clone(),
          id: id.clone(),
        };
        batch.writes.push((
          self.ns.workshop(key),
          Some(encode(&workshop)?),
        ));
        Ok(LibraryResult {
          workshop: Some(workshop),
          count: 1,
          ..Default::default()
        })
      }
      CreateBook {
        workshop_key,
        title,
        id,
        short_summary,
        overview_markdown,
        ..
      } => self.create_entry(
        batch,
        Kind::Book,
        workshop_key,
        None,
        NewDocument {
          title,
          id: id.as_deref(),
          short_summary: short_summary.as_deref(),
          overview_markdown: overview_markdown.as_deref(),
        },
      ),
      CreateTag {
        workshop_key,
        book_key,
        title,
        id,
        short_summary,
        overview_markdown,
        ..
      } => self.create_entry(
        batch,
        Kind::Tag,
        workshop_key,
        book_key.as_deref(),
        NewDocument {
          title,
          id: id.as_deref(),
          short_summary: short_summary.as_deref(),
          overview_markdown: overview_markdown.as_deref(),
        },
      ),
      CheckPaste { target } | Paste { target, .. } => {
        let plan = self.plan_transfer(target)?;
        if matches!(input, CheckPaste { .. }) {
          Ok(LibraryResult {
            count: plan.rows.len(),
            ..Default::default()
          })
        } else {
          self.transfer(plan, batch).await
        }
      }
      CheckDelete { key } | Delete { key, .. } => {
        let key = uuid(key)?;
        let row = editable(&self.catalog, key)?;
        let subtree = self.catalog.subtree(key, false);
        if matches!(input, Delete { .. }) {
          self.mark(batch, key, row, &subtree, true).await?;
        }
        Ok(LibraryResult {
          count: subtree.len(),
          ..Default::default()
        })
      }
      ListDeleted { workshop_key } => {
        let workshop = self.workshop(workshop_key)?;
        let mut deleted = Vec::new();
        for (key, row) in self.catalog.retained_rows() {
          if self.catalog.marks.contains(&key)
            && row.entry.workshop.as_ref()
              == Some(&workshop.key)
          {
            deleted.push(DeletedItem {
              entry: row.entry.clone(),
              count: self.catalog.subtree(key, false).len(),
            });
          }
        }
        Ok(LibraryResult {
          deleted,
          ..Default::default()
        })
      }
      Restore { key, .. } => {
        let key = uuid(key)?;
        let row = self
          .catalog
          .retained_entry(key)
          .filter(|_| self.catalog.marks.contains(&key))
          .ok_or(ApiError::NOT_FOUND)?;
        if let Some(parent) = &row.entry.parent
          && self.catalog.entry(uuid(parent)?).is_none()
        {
          return Err(CONFLICT);
        }
        let subtree = self.catalog.subtree(key, false);
        self.mark(batch, key, row, &subtree, false).await?;
        Ok(LibraryResult {
          entry: Some(row.entry.clone()),
          count: subtree.len(),
          ..Default::default()
        })
      }
    }
  }

  async fn mark(
    &self,
    batch: &mut Batch,
    root: Uuid,
    row: &EntryRow,
    subtree: &[Uuid],
    deleted: bool,
  ) -> Result<()> {
    batch
      .writes
      .push((self.ns.deletion(root), deleted.then(Vec::new)));
    let group = Group::of(&row.entry)
      .context("marked row has no group")?;
    let siblings = self
      .catalog
      .retained()
      .siblings(group)
      .context("marked group missing")?;
    OrderRecord::replace(
      batch,
      self.ns,
      group,
      siblings.keys.clone(),
    )?;
    for &key in subtree {
      let row = self
        .catalog
        .retained_entry(key)
        .context("missing subtree row")?;
      let body = self.body(key, row).await?;
      for (path, bytes) in
        index::records(self.ns, key, row, body.as_ref())?
      {
        batch.writes.push((path, (!deleted).then_some(bytes)));
      }
    }
    Ok(())
  }

  fn create_entry(
    &self,
    batch: &mut Batch,
    kind: Kind,
    workshop: &str,
    book: Option<&str>,
    document: NewDocument<'_>,
  ) -> Result<LibraryResult, ApiError> {
    let NewDocument {
      title,
      id,
      short_summary,
      overview_markdown,
    } = document;
    validate_name(title, id)?;
    let workshop = &self.workshop(workshop)?.key;
    let parent = book.map(uuid).transpose()?;
    let scope = match parent {
      Some(book) => {
        let row = editable(&self.catalog, book)?;
        if row.entry.workshop.as_ref() != Some(workshop) {
          return Err(ApiError::NOT_FOUND);
        }
        if row.entry.kind != Kind::Book {
          return Err(INVALID);
        }
        if id.is_some_and(|id| {
          self.catalog.book_ids(book).any(|taken| taken == id)
        }) {
          return Err(CONFLICT);
        }
        Some(Scope::Book)
      }
      None => {
        if id.is_some_and(|id| {
          self
            .catalog
            .workshop_ids(workshop)
            .any(|taken| taken == id)
        }) {
          return Err(CONFLICT);
        }
        (kind == Kind::Tag).then_some(Scope::Workshop)
      }
    };
    let key = Uuid::now_v7();
    let mut row = EntryRow {
      entry: Entry {
        kind,
        key: key.to_string(),
        title: title.into(),
        id: id.map(str::to_owned),
        parent: parent.map(|k| k.to_string()),
        workshop: Some(workshop.clone()),
        scope,
      },
      order: self.catalog.next_order(workshop)?,
      short_summary: None,
      overview_markdown: None,
    };
    row
      .update_descriptions(short_summary, overview_markdown)?;
    self.claim(batch, key);
    batch.writes.extend(
      index::records(self.ns, key, &row, None)?
        .into_iter()
        .map(|(k, v)| (k, Some(v))),
    );
    let working = WorkingEntry {
      row,
      version: WorkingVersion {
        revision: 1,
        has_working_body: false,
      },
    };
    batch.writes.push((
      self.ns.working_entry(key),
      Some(encode(&working)?),
    ));
    Ok(LibraryResult {
      entry: Some(working.row.entry),
      count: 1,
      ..Default::default()
    })
  }
}

fn validate_name(
  title: &str,
  id: Option<&str>,
) -> Result<(), ApiError> {
  if title.trim().is_empty()
    || id.is_some_and(|id| !valid_id(id))
  {
    Err(INVALID)
  } else {
    Ok(())
  }
}
