//! Authenticated JSON writes at the internal external-API boundary.
mod tree;
pub(super) use tree::{NodeKeys, NodeOperation, edit_body};

use super::{
  Action, Change, Completed, Editor, Operation, base_revision,
  editable,
};
use crate::{
  api::{ApiError, ApiResult, no_store},
  catalog::{Catalog, Namespace, decode, encode, owner_key},
  external::{canonical_key, permits},
  hooks::DocumentHooks,
};
use anyhow::{Context, Result};
use axum::{
  Json, Router,
  body::to_bytes,
  extract::{Extension, Path, Request, State},
  http::{StatusCode, header},
  middleware,
  response::{IntoResponse, Response},
  routing::{patch, post},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use sousarc_model::{
  CreatePage, SaveReceipt, UpdateDocument,
  external::{
    ExternalAccess, created_page_receipt_limit,
    mutation_receipt_limit,
  },
};
use sousarc_ssdf::WriteDocument;
use sousarc_store::{Batch, SharedStore, deadline_expired};
use std::{
  collections::{BTreeMap, BTreeSet},
  io::{self, Write},
  time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const MAX_RESERVED: usize = 256;
const RESERVATION_TTL: u64 = 15 * 60;

pub fn external_write_router(
  store: SharedStore,
  max_bytes: usize,
  request_limit: usize,
  hooks: DocumentHooks,
) -> Router {
  Router::new()
    .route("/pages", post(create_page))
    .route("/documents/{key}", patch(update_document))
    .route("/documents/{key}/nodes", patch(edit))
    .layer(middleware::from_fn_with_state(
      super::Logged::DocumentWrite,
      crate::observe::mutation,
    ))
    .route(
      "/documents/{key}/node-reservations",
      post(reserve).layer(middleware::from_fn_with_state(
        super::Logged::DocumentCreate,
        crate::observe::mutation,
      )),
    )
    .layer(middleware::map_response(external_response))
    .with_state(Editor {
      store,
      max_bytes,
      request_limit,
      hooks,
    })
}

async fn external_response(response: Response) -> Response {
  let status = response.status();
  let response = if status.is_success() {
    response
  } else {
    let code = match status {
      StatusCode::BAD_REQUEST => "invalid_request",
      StatusCode::UNAUTHORIZED => "unauthorized",
      StatusCode::FORBIDDEN => "forbidden",
      StatusCode::NOT_FOUND => "not_found",
      StatusCode::CONFLICT => "conflict",
      StatusCode::PAYLOAD_TOO_LARGE => "payload_too_large",
      StatusCode::UNSUPPORTED_MEDIA_TYPE => {
        "unsupported_media_type"
      }
      StatusCode::METHOD_NOT_ALLOWED => "method_not_allowed",
      _ => "internal_error",
    };
    (status, Json(serde_json::json!({"error":code})))
      .into_response()
  };
  no_store(response).await
}

fn invalid() -> ApiError {
  ApiError(StatusCode::BAD_REQUEST)
}

fn writer(
  extension: Option<Extension<ExternalAccess>>,
) -> Result<(Uuid, ExternalAccess), ApiError> {
  let Extension(access) =
    extension.ok_or(ApiError(StatusCode::UNAUTHORIZED))?;
  if !access.write {
    return Err(ApiError(StatusCode::FORBIDDEN));
  }
  if deadline_expired(Some(access.expires_at)) {
    return Err(ApiError(StatusCode::UNAUTHORIZED));
  }
  let owner = owner_key(&access.user)
    .map_err(|_| ApiError(StatusCode::UNAUTHORIZED))?;
  Ok((owner, access))
}

async fn json_body<T: DeserializeOwned + Send + 'static>(
  request: Request,
  limit: usize,
) -> Result<T, ApiError> {
  let mut media =
    request.headers().get_all(header::CONTENT_TYPE).iter();
  if !media.next().and_then(|v| v.to_str().ok()).is_some_and(
    |v| {
      v.split(';')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("application/json")
    },
  ) || media.next().is_some()
  {
    return Err(ApiError(StatusCode::UNSUPPORTED_MEDIA_TYPE));
  }
  let bytes = to_bytes(request.into_body(), limit)
    .await
    .map_err(|_| ApiError(StatusCode::PAYLOAD_TOO_LARGE))?;
  crate::observe::spawn_blocking(move || {
    if bytes.iter().copied().find(|c| !c.is_ascii_whitespace())
      != Some(b'{')
    {
      return Err(invalid());
    }
    serde_json::from_slice(&bytes).map_err(|_| invalid())
  })
  .await
  .context("join external JSON decoder")?
}

fn with_scoped_receipt<T>(
  receipt: &mut SaveReceipt,
  access: &ExternalAccess,
  f: impl FnOnce(&SaveReceipt) -> T,
) -> T {
  // Preserve the internal entry when validating the projected receipt.
  let workshop = receipt.entry.workshop.clone();
  let parent = receipt.entry.parent.clone();
  if let Some(target) = &access.target {
    target.kind.project_entry(&mut receipt.entry);
  }
  let result = f(receipt);
  receipt.entry.workshop = workshop;
  receipt.entry.parent = parent;
  result
}

struct ReceiptWriter<W> {
  output: W,
  remaining: usize,
}

impl<W: Write> Write for ReceiptWriter<W> {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    let remaining = self
      .remaining
      .checked_sub(bytes.len())
      .ok_or_else(|| {
        io::Error::other(
          "external receipt exceeds its byte limit",
        )
      })?;
    self.output.write_all(bytes)?;
    self.remaining = remaining;
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    self.output.flush()
  }
}

fn write_receipt(
  value: &impl Serialize,
  limit: usize,
  output: impl Write,
) -> Result<(), ApiError> {
  match serde_json::to_writer(
    ReceiptWriter {
      output,
      remaining: limit,
    },
    value,
  ) {
    Ok(()) => Ok(()),
    // Only in-memory buffers and io::sink() are used as destinations.
    Err(error) if error.is_io() => {
      Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE))
    }
    Err(error) => {
      Err(error).context("encode external mutation receipt")?
    }
  }
}

fn json_receipt(
  value: &impl Serialize,
  limit: usize,
) -> ApiResult {
  let mut bytes = Vec::new();
  write_receipt(value, limit, &mut bytes)?;
  Ok(
    ([(header::CONTENT_TYPE, "application/json")], bytes)
      .into_response(),
  )
}

#[derive(Serialize)]
struct NodeEditReceipt<'a> {
  revision: &'a str,
  node_keys: &'a NodeKeys,
}

impl Completed {
  fn node_edit_receipt(&self) -> NodeEditReceipt<'_> {
    NodeEditReceipt {
      revision: &self.receipt.revision,
      node_keys: &self.node_keys,
    }
  }
}

pub(super) fn check_receipt(
  completed: &mut Completed,
  change: &Change,
  access: &ExternalAccess,
  request_limit: usize,
) -> Result<(), ApiError> {
  let limit = mutation_receipt_limit(request_limit);
  if !change.operations.is_empty() {
    return write_receipt(
      &completed.node_edit_receipt(),
      limit,
      io::sink(),
    );
  }
  let limit = if matches!(change.action, Action::Create { .. })
  {
    created_page_receipt_limit(request_limit)
  } else {
    limit
  };
  with_scoped_receipt(
    &mut completed.receipt,
    access,
    |receipt| write_receipt(receipt, limit, io::sink()),
  )
}

async fn create_page(
  access: Option<Extension<ExternalAccess>>,
  State(state): State<Editor>,
  request: Request,
) -> ApiResult {
  let (owner, access) = writer(access)?;
  let input: CreatePage<WriteDocument> =
    json_body(request, state.request_limit).await?;
  canonical_key(&input.parent_key)
    .ok_or(ApiError::NOT_FOUND)?;
  let change = Operation::Create(input).prepare()?;
  let mut completed =
    state.save(owner, change, Some(&access)).await?;
  let limit = created_page_receipt_limit(state.request_limit);
  with_scoped_receipt(
    &mut completed.receipt,
    &access,
    |receipt| json_receipt(receipt, limit),
  )
}

async fn update_document(
  access: Option<Extension<ExternalAccess>>,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let (owner, access) = writer(access)?;
  let key = canonical_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let input: UpdateDocument<WriteDocument> =
    json_body(request, state.request_limit).await?;
  if input
    .tag_changes
    .keys()
    .any(|s| canonical_key(s).is_none())
  {
    return Err(invalid());
  }
  let change = Operation::Update(key, input).prepare()?;
  let mut completed =
    state.save(owner, change, Some(&access)).await?;
  with_scoped_receipt(
    &mut completed.receipt,
    &access,
    |receipt| {
      json_receipt(
        receipt,
        mutation_receipt_limit(state.request_limit),
      )
    },
  )
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct EditRequest {
  request_id: String,
  base_revision: String,
  operations: Vec<NodeOperation>,
}

async fn edit(
  access: Option<Extension<ExternalAccess>>,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let (owner, access) = writer(access)?;
  let target =
    canonical_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let input: EditRequest =
    json_body(request, state.request_limit).await?;
  if input.request_id.trim().is_empty()
    || !(1..=256).contains(&input.operations.len())
  {
    return Err(invalid());
  }
  let base = base_revision(&input.base_revision)?;
  let fingerprint =
    fingerprint("node-edits", &access, target, &input)?;
  let change = Change {
    target,
    action: Action::Update { base },
    request_id: input.request_id,
    fingerprint,
    title: None,
    short_summary: None,
    overview_markdown: None,
    body: None,
    links: None,
    operations: input.operations,
    tag_changes: BTreeMap::new(),
  };
  let completed =
    state.save(owner, change, Some(&access)).await?;
  json_receipt(
    &completed.node_edit_receipt(),
    mutation_receipt_limit(state.request_limit),
  )
}

fn fingerprint<T: Serialize>(
  op: &str,
  access: &ExternalAccess,
  key: Uuid,
  input: &T,
) -> Result<[u8; 32], ApiError> {
  let mut hash = Sha256::new();
  rmp_serde::encode::write_named(
    &mut hash,
    &(op, &access.grant_id, key, input),
  )
  .context("hash external request")?;
  Ok(hash.finalize().into())
}

pub(super) fn require_scope(
  catalog: &Catalog,
  access: Option<&ExternalAccess>,
  key: Uuid,
) -> Result<(), ApiError> {
  if access.is_some_and(|a| !permits(catalog, a, key)) {
    return Err(ApiError::NOT_FOUND);
  }
  Ok(())
}

impl Completed {
  pub(super) fn matches(
    self,
    fingerprint: [u8; 32],
  ) -> Result<Self, ApiError> {
    if self.fingerprint != fingerprint {
      return Err(ApiError(StatusCode::CONFLICT));
    }
    Ok(self)
  }
}

pub(super) struct WriteAttempt<'a> {
  access: Option<&'a ExternalAccess>,
  pub(super) catalog: Catalog,
  pub(super) batch: Batch,
  pub(super) deadline: Option<u64>,
  pub(super) request_key: String,
  pub(super) completed: Option<Completed>,
  pub(super) owner_revision: Option<Vec<u8>>,
}

impl<'a> WriteAttempt<'a> {
  pub(super) async fn load(
    state: &Editor,
    owner: Uuid,
    access: Option<&'a ExternalAccess>,
    target: Uuid,
    tags: &BTreeMap<Uuid, bool>,
    request_id: &str,
  ) -> Result<Self, ApiError> {
    let namespace = Namespace::Owner(owner);
    let request_key =
      namespace.receipt(&request_digest(request_id));
    let owner_revision =
      state.store.get(&namespace.revision()).await?;
    let mut batch = Batch::default();
    batch
      .checks
      .push((namespace.revision(), owner_revision.clone()));
    if access.is_some() || !tags.is_empty() {
      let global = Namespace::Global.revision();
      batch.checks.push((
        global.clone(),
        state.store.get(&global).await?,
      ));
    }
    if let Some(access) = access {
      batch.checks.extend(access.checks.iter().cloned());
    }
    let catalog = Catalog::load(&state.store, owner).await?;
    require_scope(&catalog, access, target)?;
    for &key in tags.keys() {
      require_scope(&catalog, access, key)?;
    }
    let bytes = state.store.get(&request_key).await?;
    let completed = bytes.as_deref().map(decode).transpose()?;
    batch.checks.push((request_key.clone(), bytes));
    Ok(Self {
      access,
      catalog,
      batch,
      request_key,
      completed,
      owner_revision,
      deadline: access.map(|a| a.expires_at),
    })
  }

  pub(super) async fn commit(
    self,
    store: &SharedStore,
  ) -> Result<bool, ApiError> {
    if store.commit_before(self.batch, self.deadline).await? {
      return Ok(true);
    }
    if let Some(access) = self.access {
      if deadline_expired(Some(access.expires_at)) {
        return Err(ApiError(StatusCode::UNAUTHORIZED));
      }
      for (key, expected) in &access.checks {
        if store.get(key).await? != *expected {
          return Err(ApiError(StatusCode::UNAUTHORIZED));
        }
      }
    }
    Ok(false)
  }
}

fn request_digest(id: &str) -> String {
  format!("{:x}", Sha256::digest(id.as_bytes()))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ReserveRequest {
  request_id: String,
  count: usize,
}

#[derive(Deserialize, Serialize)]
struct ReservedIds {
  temp_ids: Vec<String>,
  expires_at: u64,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Reservation {
  grant_id: String,
  ids: ReservedIds,
  used: BTreeSet<String>,
}

async fn reserve(
  access: Option<Extension<ExternalAccess>>,
  State(state): State<Editor>,
  Path(key): Path<String>,
  request: Request,
) -> ApiResult {
  let (owner, access) = writer(access)?;
  let key = canonical_key(&key).ok_or(ApiError::NOT_FOUND)?;
  let input: ReserveRequest =
    json_body(request, state.request_limit).await?;
  if !(1..=MAX_RESERVED).contains(&input.count)
    || input.request_id.trim().is_empty()
  {
    return Err(invalid());
  }
  let fingerprint =
    fingerprint("node-reservations", &access, key, &input)?;
  loop {
    let mut attempt = WriteAttempt::load(
      &state,
      owner,
      Some(&access),
      key,
      &BTreeMap::new(),
      &input.request_id,
    )
    .await?;
    let row = editable(&attempt.catalog, key)?;
    let reused = attempt.completed.is_some();
    let completed =
      if let Some(found) = attempt.completed.take() {
        if !attempt.commit(&state.store).await? {
          continue;
        }
        found.matches(fingerprint)?
      } else {
        let digest = request_digest(&input.request_id);
        let expires_at = SystemTime::now()
          .duration_since(UNIX_EPOCH)
          .context("read reservation clock")?
          .as_secs()
          + RESERVATION_TTL;
        let ids = ReservedIds {
          temp_ids: (0..input.count)
            .map(|_| format!("tmp:{digest}:{}", Uuid::now_v7()))
            .collect(),
          expires_at,
        };
        let completed = Completed {
          fingerprint,
          receipt: SaveReceipt {
            entry: row.entry.clone(),
            revision: attempt
              .catalog
              .version(key)
              .revision
              .to_string(),
          },
          node_keys: BTreeMap::new(),
          reservation: Some(Reservation {
            grant_id: access.grant_id.clone(),
            ids,
            used: BTreeSet::new(),
          }),
        };
        attempt.batch.writes.push((
          attempt.request_key.clone(),
          Some(encode(&completed)?),
        ));
        attempt.deadline =
          Some(expires_at.min(access.expires_at));
        if !attempt.commit(&state.store).await? {
          continue;
        }
        completed
      };
    let reservation = completed
      .reservation
      .context("missing completed reservation")?;
    let (op, stage) = if reused {
      (super::Logged::DocumentReplay, super::Stage::Reused)
    } else {
      (super::Logged::DocumentCreate, super::Stage::Commit)
    };
    crate::observe::success(op, stage);
    crate::observe::access(super::Outcome::Success).await;
    return Ok(Json(reservation.ids).into_response());
  }
}

// The opaque ID embeds the reservation receipt's digest, so expiry needs no
// background sweeper. All IDs from one reservation share one checked record.
pub(super) async fn consume(
  store: &SharedStore,
  namespace: Namespace,
  access: &ExternalAccess,
  doc: Uuid,
  node_keys: &NodeKeys,
  batch: &mut Batch,
  deadline: &mut Option<u64>,
) -> Result<(), ApiError> {
  let mut groups: BTreeMap<&str, Vec<&String>> =
    BTreeMap::new();
  for temp in node_keys.keys() {
    let rest = temp.strip_prefix("tmp:").ok_or_else(invalid)?;
    let (digest, _) =
      rest.split_once(':').ok_or_else(invalid)?;
    if digest.len() != 64
      || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
      return Err(invalid());
    }
    groups.entry(digest).or_default().push(temp);
  }
  for (digest, ids) in groups {
    let key = namespace.receipt(digest);
    let bytes = store.get(&key).await?.ok_or_else(invalid)?;
    let mut completed: Completed = decode(&bytes)?;
    let reservation =
      completed.reservation.as_mut().ok_or_else(invalid)?;
    if completed.receipt.entry.key != doc.to_string()
      || reservation.grant_id != access.grant_id
      || deadline_expired(Some(reservation.ids.expires_at))
    {
      return Err(invalid());
    }
    for id in ids {
      if !reservation.ids.temp_ids.contains(id)
        || !reservation.used.insert(id.clone())
      {
        return Err(invalid());
      }
    }
    *deadline = Some(
      access
        .expires_at
        .min(deadline.unwrap_or(u64::MAX))
        .min(reservation.ids.expires_at),
    );
    batch.checks.push((key.clone(), Some(bytes)));
    batch.writes.push((key, Some(encode(&completed)?)));
  }
  Ok(())
}
