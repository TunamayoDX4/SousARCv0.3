//! Durable, PAT-bound browsing cursors. Reads renew the idle deadline only
//! after a successful projection or a successful prepare/finalize handshake.
use super::{
  AuthorityAccess, Catalog, Generations, JsonBuffer,
  LOCATOR_BYTES, METADATA_BYTES, Namespace, ReadError,
  STABLE_READ_ATTEMPTS, permits,
};
use crate::catalog::{decode, encode};
use crate::observe;
use axum::{
  Json, Router,
  extract::{
    DefaultBodyLimit, Path, State, rejection::JsonRejection,
  },
  http::{StatusCode, header},
  response::{IntoResponse, Response},
  routing::{get, patch, post},
};
use serde::{Deserialize, Serialize};
use sousarc_logging::{Operation as Logged, Outcome, Stage};
use sousarc_model::external::browsing::{
  BrowseSession, CursorAction, MoveCursor, StartSession,
};
use sousarc_store::{Batch, SharedStore, deadline_expired};
use std::{collections::BTreeMap, num::NonZeroU64};
pub use storage::start_browse_session_cleanup;
use storage::{
  SLOTS, Session, expiry_key, now, random_token, record_key,
  scope, session_code, slot_key,
};
mod cursor;
mod storage;
#[cfg(test)]
mod tests;

const INVALID: ReadError =
  ReadError(StatusCode::BAD_REQUEST, "invalid_request");
const EMPTY: ReadError =
  ReadError(StatusCode::CONFLICT, "empty_position");
const STALE: ReadError =
  ReadError(StatusCode::CONFLICT, "stale_revision");
const BUSY: ReadError =
  ReadError(StatusCode::SERVICE_UNAVAILABLE, "unavailable");

#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "ConfiguredLimits")]
pub struct BrowseSessionLimits {
  idle: NonZeroU64,
  max: NonZeroU64,
}

#[derive(Default, Deserialize)]
struct ConfiguredLimits {
  session_idle_seconds: Option<NonZeroU64>,
  session_max_idle_seconds: Option<NonZeroU64>,
}

impl TryFrom<ConfiguredLimits> for BrowseSessionLimits {
  type Error = &'static str;
  fn try_from(
    value: ConfiguredLimits,
  ) -> Result<Self, Self::Error> {
    Self::from_seconds(
      value.session_idle_seconds,
      value.session_max_idle_seconds,
    )
  }
}

impl BrowseSessionLimits {
  pub fn from_seconds(
    idle: Option<NonZeroU64>,
    max: Option<NonZeroU64>,
  ) -> Result<Self, &'static str> {
    let defaults = Self::default();
    let idle = idle.unwrap_or(defaults.idle);
    let max = max.unwrap_or(defaults.max);
    if idle > max {
      return Err(
        "session_idle_seconds must be <= session_max_idle_seconds",
      );
    }
    Ok(Self { idle, max })
  }
}
impl Default for BrowseSessionLimits {
  fn default() -> Self {
    Self {
      idle: NonZeroU64::new(86_400).unwrap(),
      max: NonZeroU64::new(604_800).unwrap(),
    }
  }
}

#[derive(Clone)]
struct SessionState {
  store: SharedStore,
  max_bytes: usize,
  limits: BrowseSessionLimits,
}

pub(super) fn routes(
  store: SharedStore,
  max_bytes: usize,
  limits: BrowseSessionLimits,
) -> Router {
  Router::new()
    .route(
      "/sessions",
      get(list)
        .layer(axum::middleware::from_fn_with_state(
          observe::Read(Logged::BrowseList, Stage::Read),
          observe::read,
        ))
        .merge(post(create).layer(
          axum::middleware::from_fn_with_state(
            Logged::BrowseOpen,
            observe::mutation,
          ),
        )),
    )
    .route(
      "/sessions/{code}",
      get(status)
        .layer(axum::middleware::from_fn_with_state(
          Logged::BrowseExtend,
          observe::mutation,
        ))
        .merge(axum::routing::delete(close).layer(
          axum::middleware::from_fn_with_state(
            Logged::BrowseClose,
            observe::mutation,
          ),
        )),
    )
    .route(
      "/sessions/{code}/position",
      get(position).layer(
        axum::middleware::from_fn_with_state(
          observe::Read(Logged::Browse, Stage::Read),
          observe::read,
        ),
      ),
    )
    .route(
      "/sessions/{code}/touch",
      patch(touch).layer(axum::middleware::from_fn_with_state(
        Logged::BrowseExtend,
        observe::mutation,
      )),
    )
    .route(
      "/sessions/{code}/cursor",
      patch(move_cursor).layer(
        axum::middleware::from_fn_with_state(
          Logged::BrowseMove,
          observe::mutation,
        ),
      ),
    )
    .layer(DefaultBodyLimit::max(LOCATOR_BYTES))
    .with_state(SessionState {
      store,
      max_bytes,
      limits,
    })
}

fn invalid_json(error: JsonRejection) -> ReadError {
  if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
    ReadError::TOO_LARGE
  } else {
    INVALID
  }
}

fn guarded(
  access: &AuthorityAccess,
  generations: Generations,
) -> Batch {
  let mut batch = Batch {
    checks: access.grant.checks.clone(),
    ..Default::default()
  };
  batch.checks.push((
    Namespace::Owner(access.owner).revision(),
    generations.owner,
  ));
  batch
    .checks
    .push((Namespace::Global.revision(), generations.global));
  batch
}

async fn credential(
  state: &SessionState,
  access: &AuthorityAccess,
) -> Result<(), ReadError> {
  let batch = Batch {
    checks: access.grant.checks.clone(),
    ..Default::default()
  };
  if state
    .store
    .commit_before(batch, Some(access.grant.expires_at))
    .await?
  {
    Ok(())
  } else {
    Err(ReadError::UNAUTHORIZED)
  }
}

fn empty_view(session: &Session) -> BrowseSession {
  BrowseSession {
    session_code: session.code.clone(),
    revision: session.revision,
    idle_seconds: session.idle_seconds,
    expires_at: session.expires_at,
    current: None,
    can_back: false,
    can_forward: false,
  }
}

fn json_response(
  value: &impl Serialize,
) -> Result<Response, ReadError> {
  let mut buffer = JsonBuffer::new(METADATA_BYTES);
  buffer.encode(value)?;
  Ok(
    (
      [(header::CONTENT_TYPE, "application/json")],
      buffer.bytes,
    )
      .into_response(),
  )
}

async fn create(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  body: Result<Json<StartSession>, JsonRejection>,
) -> Result<Response, ReadError> {
  let (name, prefix) = scope(&access)?;
  let idle = body
    .map_err(invalid_json)?
    .idle_seconds
    .unwrap_or(state.limits.idle.get());
  if idle == 0 || idle > state.limits.max.get() {
    return Err(INVALID);
  }
  for _ in 0..STABLE_READ_ATTEMPTS {
    let generations =
      Generations::load(&state.store, access.owner).await?;
    let mut rows = state
      .store
      .scan_limited(&prefix, usize::from(SLOTS))
      .await?
      .into_iter()
      .collect::<BTreeMap<_, _>>();
    let token = random_token();
    let at = now();
    let start = token[0] % SLOTS;
    let mut selected = None;
    for offset in 0..SLOTS {
      let slot = (start + offset) % SLOTS;
      let primary = slot_key(&prefix, slot);
      let old = rows.remove(&primary);
      let prior: Option<Session> =
        old.as_deref().map(decode).transpose()?;
      if prior.as_ref().is_none_or(|s| s.expires_at <= at) {
        selected = Some((slot, primary, old, prior));
        break;
      }
    }
    let Some((slot, primary, old, prior)) = selected else {
      return Err(ReadError(
        StatusCode::TOO_MANY_REQUESTS,
        "session_limit",
      ));
    };
    let session = Session {
      code: session_code(name, slot, token),
      revision: 0,
      idle_seconds: idle,
      expires_at: at
        .saturating_add(idle)
        .min(access.grant.expires_at),
      current: None,
      back: vec![],
      forward: vec![],
    };
    let mut batch = guarded(&access, generations);
    batch.checks.push((primary.clone(), old));
    if let Some(prior) = prior {
      batch
        .writes
        .push((expiry_key(prior.expires_at, &primary), None));
    }
    batch.writes.push((
      expiry_key(session.expires_at, &primary),
      Some(vec![]),
    ));
    batch.writes.push((primary, Some(encode(&session)?)));
    if state
      .store
      .commit_before(batch, Some(session.expires_at))
      .await?
    {
      observe::success(Logged::BrowseOpen, Stage::Commit);
      observe::access(Outcome::Success).await;
      return Ok(
        (StatusCode::CREATED, Json(empty_view(&session)))
          .into_response(),
      );
    }
    credential(&state, &access).await?;
  }
  Err(BUSY)
}

async fn view(
  state: &SessionState,
  access: &AuthorityAccess,
  catalog: &Catalog,
  session: &Session,
  require_heading: bool,
) -> Result<BrowseSession, ReadError> {
  let mut view = empty_view(session);
  if let Some(current) = session.current {
    view.current = cursor::position(
      state,
      access,
      catalog,
      current,
      require_heading,
    )
    .await?;
  }
  view.can_back =
    cursor::last_visible(&session.back, catalog, access)
      .is_some();
  view.can_forward =
    cursor::last_visible(&session.forward, catalog, access)
      .is_some();
  Ok(view)
}

#[derive(Serialize)]
struct SessionList {
  sessions: Vec<BrowseSession>,
}

async fn list(
  access: AuthorityAccess,
  State(state): State<SessionState>,
) -> Result<Response, ReadError> {
  let (_, prefix) = scope(&access)?;
  for _ in 0..STABLE_READ_ATTEMPTS {
    let generations =
      Generations::load(&state.store, access.owner).await?;
    let rows = state
      .store
      .scan_limited(&prefix, usize::from(SLOTS))
      .await?;
    let catalog =
      Catalog::load(&state.store, access.owner).await?;
    let mut batch = guarded(&access, generations);
    let mut sessions = Vec::new();
    let at = now();
    let mut deadline = access.grant.expires_at;
    for (key, bytes) in rows {
      let session: Session = decode(&bytes)?;
      if session.expires_at <= at {
        continue;
      }
      deadline = deadline.min(session.expires_at);
      sessions.push(
        view(&state, &access, &catalog, &session, false)
          .await?,
      );
      batch.checks.push((key, Some(bytes)));
    }
    let response = json_response(&SessionList { sessions })?;
    if state.store.commit_before(batch, Some(deadline)).await? {
      observe::access(Outcome::Success).await;
      return Ok(response);
    }
    credential(&state, &access).await?;
  }
  Err(BUSY)
}

enum Operation {
  Status,
  Close,
  Position,
  Touch(u64),
  Move(MoveCursor),
}

async fn operate(
  state: SessionState,
  access: AuthorityAccess,
  code: String,
  op: Operation,
) -> Result<Response, ReadError> {
  let primary = record_key(&access, &code)?;
  for _ in 0..STABLE_READ_ATTEMPTS {
    let generations =
      Generations::load(&state.store, access.owner).await?;
    let bytes = state
      .store
      .get(&primary)
      .await?
      .ok_or(ReadError::NOT_FOUND)?;
    let mut session: Session = decode(&bytes)?;
    let deadline =
      session.expires_at.min(access.grant.expires_at);
    if session.code != code || deadline_expired(Some(deadline))
    {
      return Err(ReadError::NOT_FOUND);
    }
    let expected = match &op {
      Operation::Touch(rev) => Some(*rev),
      Operation::Move(request) => Some(request.base_revision),
      _ => None,
    };
    if expected.is_some_and(|r| r != session.revision) {
      return Err(STALE);
    }
    let mut batch = guarded(&access, generations);
    batch.checks.push((primary.clone(), Some(bytes)));
    let response = match &op {
      Operation::Close => {
        batch.writes.push((
          expiry_key(session.expires_at, &primary),
          None,
        ));
        batch.writes.push((primary.clone(), None));
        StatusCode::NO_CONTENT.into_response()
      }
      Operation::Touch(_) => {
        // /position prepared the data. Finalization only checks that the
        // session still selects the same revision and that its document is
        // still visible; it does not decompress the snapshot a second time.
        if let Some(current) = session.current {
          let catalog =
            Catalog::load(&state.store, access.owner).await?;
          if !permits(&catalog, &access.grant, current.key) {
            return Err(ReadError::NOT_FOUND);
          }
        }
        session.renew(
          &primary,
          access.grant.expires_at,
          &mut batch,
        )?;
        StatusCode::NO_CONTENT.into_response()
      }
      Operation::Status
      | Operation::Position
      | Operation::Move(_) => {
        let catalog =
          Catalog::load(&state.store, access.owner).await?;
        if let Operation::Move(request) = &op {
          cursor::move_cursor(
            &mut session,
            request,
            &catalog,
            &access,
          )?;
        }
        let require_heading = matches!(&op, Operation::Move(request) if request.action == CursorAction::Open);
        let mut result = view(
          &state,
          &access,
          &catalog,
          &session,
          require_heading,
        )
        .await?;
        if matches!(op, Operation::Position) {
          if session.current.is_some()
            && result.current.is_none()
          {
            return Err(ReadError::NOT_FOUND);
          }
        } else {
          session.renew(
            &primary,
            access.grant.expires_at,
            &mut batch,
          )?;
          result.expires_at = session.expires_at;
        }
        json_response(&result)?
      }
    };
    // Compare the complete old record and enforce its OLD deadline while
    // holding the writer. A status/read renewal cannot resurrect a closed,
    // expired or replaced session and never increments the cursor revision.
    if state.store.commit_before(batch, Some(deadline)).await? {
      match op {
        Operation::Position => {}
        Operation::Close => {
          observe::success(Logged::BrowseClose, Stage::Commit)
        }
        Operation::Move(_) => {
          observe::success(Logged::BrowseMove, Stage::Commit)
        }
        Operation::Touch(_) => {
          observe::success(Logged::BrowseExtend, Stage::Commit)
        }
        Operation::Status => {
          observe::success(Logged::BrowseExtend, Stage::Read)
        }
      }
      observe::access(Outcome::Success).await;
      return Ok(response);
    }
    credential(&state, &access).await?;
  }
  Err(BUSY)
}

async fn status(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  Path(code): Path<String>,
) -> Result<Response, ReadError> {
  operate(state, access, code, Operation::Status).await
}

async fn position(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  Path(code): Path<String>,
) -> Result<Response, ReadError> {
  operate(state, access, code, Operation::Position).await
}

async fn close(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  Path(code): Path<String>,
) -> Result<Response, ReadError> {
  operate(state, access, code, Operation::Close).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Touch {
  base_revision: u64,
}

async fn touch(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  Path(code): Path<String>,
  body: Result<Json<Touch>, JsonRejection>,
) -> Result<Response, ReadError> {
  operate(
    state,
    access,
    code,
    Operation::Touch(body.map_err(invalid_json)?.base_revision),
  )
  .await
}

async fn move_cursor(
  access: AuthorityAccess,
  State(state): State<SessionState>,
  Path(code): Path<String>,
  body: Result<Json<MoveCursor>, JsonRejection>,
) -> Result<Response, ReadError> {
  operate(
    state,
    access,
    code,
    Operation::Move(body.map_err(invalid_json)?.0),
  )
  .await
}
