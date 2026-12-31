use crate::{
  api::{ApiError, ApiResult, DocumentState, Owner, msgpack},
  catalog::{Catalog, owner_key, parse_key},
  external::{AuthorityAccess, Generations, stable_read},
  index,
};
use anyhow::{Context, Result};
use axum::{
  Extension, Json, Router,
  extract::{
    DefaultBodyLimit, Path, Query, State,
    rejection::{JsonRejection, QueryRejection},
  },
  http::{StatusCode, header},
  response::{IntoResponse, Response},
  routing::get,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sousarc_logging::{Operation, Stage};
use sousarc_model::{
  Entry, Kind,
  external::{
    ExternalAccess, GrantTarget, TargetKind,
    browsing::BrowseScope,
  },
};
use sousarc_search::{
  Analyzer, Resolution, SearchProfile, SearchRequest,
  VECTOR_MODEL, validate_request,
};
use uuid::Uuid;

mod projection;
use projection::{Projection, collect, search_bytes};

const MAX_REQUEST_BYTES: usize = 32 * 1024;

pub(crate) fn routes() -> Router<DocumentState> {
  Router::new()
    .route(
      "/search",
      sousarc_transport::query::get_and_json_query(
        compat, search,
      )
      .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES)),
    )
    .route("/search/capabilities", get(capabilities))
    .layer(axum::middleware::from_fn_with_state(
      crate::observe::Read(
        Operation::DocumentSearch,
        Stage::Read,
      ),
      crate::observe::read,
    ))
    .route(
      "/search/books/{book}/snapshot",
      get(snapshot).layer(
        axum::middleware::from_fn_with_state(
          crate::observe::Read(
            Operation::SearchSnapshot,
            Stage::Read,
          ),
          crate::observe::read,
        ),
      ),
    )
    .route(
      "/search/books/{book}/revision",
      get(revision).layer(
        axum::middleware::from_fn_with_state(
          crate::observe::Read(
            Operation::SearchSnapshot,
            Stage::Lookup,
          ),
          crate::observe::read,
        ),
      ),
    )
}

/// Authenticated grant boundary shared with individual document operations.
#[derive(Clone, Copy)]
pub(crate) enum GrantScope {
  Book(Uuid),
  Workshop(Uuid),
}

impl GrantScope {
  pub(crate) fn parse(
    target: &GrantTarget,
  ) -> Result<Self, ApiError> {
    let key =
      parse_key(&target.key).ok_or(ApiError::NOT_FOUND)?;
    Ok(match target.kind {
      TargetKind::Book => Self::Book(key),
      TargetKind::Workshop => Self::Workshop(key),
    })
  }

  pub(crate) fn permits(
    self,
    catalog: &Catalog,
    key: Uuid,
    entry: &Entry,
  ) -> bool {
    match self {
      Self::Book(book) => {
        catalog.containing_book(key, entry) == Some(book)
      }
      Self::Workshop(workshop) => {
        entry.workshop.as_deref().and_then(parse_key)
          == Some(workshop)
      }
    }
  }
}

pub(crate) fn external_routes() -> Router<DocumentState> {
  Router::new().route(
    "/search",
    sousarc_transport::query::json_query(external_search)
      .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
      .layer(axum::middleware::from_fn_with_state(
        crate::observe::Read(
          Operation::DocumentSearch,
          Stage::Read,
        ),
        crate::observe::read,
      )),
  )
}

#[derive(Clone, Copy)]
struct Selection {
  workshop: Option<Uuid>,
  book: Option<Uuid>,
  grant: Option<GrantScope>,
}

impl Selection {
  fn parse(
    workshop: Option<&str>,
    book: Option<&str>,
  ) -> Result<Self, ApiError> {
    fn optional_uuid(
      key: Option<&str>,
    ) -> Result<Option<Uuid>, ApiError> {
      key
        .map(|key| {
          parse_key(key)
            .ok_or(ApiError(StatusCode::BAD_REQUEST))
        })
        .transpose()
    }
    Ok(Self {
      workshop: optional_uuid(workshop)?,
      book: optional_uuid(book)?,
      grant: None,
    })
  }

  fn restrict(
    mut self,
    grant: Option<GrantScope>,
  ) -> Result<Self, ApiError> {
    match grant {
      Some(GrantScope::Book(book)) => {
        if self.book.is_some_and(|requested| requested != book)
        {
          return Err(ApiError::NOT_FOUND);
        }
        self.book = Some(book);
      }
      Some(GrantScope::Workshop(workshop)) => {
        if self
          .workshop
          .is_some_and(|requested| requested != workshop)
        {
          return Err(ApiError::NOT_FOUND);
        }
        self.workshop = Some(workshop);
      }
      None => {}
    }
    self.grant = grant;
    Ok(self)
  }

  fn authorize(
    self,
    catalog: &Catalog,
  ) -> Result<(), ApiError> {
    if self
      .workshop
      .is_some_and(|key| !catalog.workshops.contains_key(&key))
    {
      return Err(ApiError::NOT_FOUND);
    }
    if let Some(book) = self.book {
      catalog
        .entry(book)
        .filter(|row| {
          row.entry.kind == Kind::Book
            && self.workshop.is_none_or(|workshop| {
              row.entry.workshop.as_deref().and_then(parse_key)
                == Some(workshop)
            })
        })
        .ok_or(ApiError::NOT_FOUND)?;
    }
    Ok(())
  }

  fn cross_scope(self) -> bool {
    self.workshop.is_none() && self.book.is_none()
  }
}

#[derive(Deserialize)]
struct CompatQuery {
  q: String,
  workshop: Option<String>,
}

async fn compat(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Query(query): Query<CompatQuery>,
) -> ApiResult {
  let selection = Selection {
    workshop: query
      .workshop
      .as_deref()
      .map(|key| parse_key(key).ok_or(ApiError::NOT_FOUND))
      .transpose()?,
    book: None,
    grant: None,
  };
  let state = &state;
  stable_read(state, owner, None, |catalog, _| {
    let query = &query.q;
    async move {
      selection.authorize(&catalog)?;
      if !query.trim().is_empty() {
        index::ensure_current(
          &state.store,
          owner,
          state.max_bytes,
        )
        .await?;
      }
      let hits = index::search(
        &state.store,
        owner,
        &catalog,
        selection.workshop,
        query,
      )
      .await?;
      msgpack(&hits)
    }
  })
  .await
}

async fn search(
  owner: Owner,
  State(state): State<DocumentState>,
  access: Option<Extension<ExternalAccess>>,
  request: Result<Json<SearchRequest>, JsonRejection>,
) -> ApiResult {
  let Json(request) = match request {
    Ok(request) => request,
    Err(error) => {
      return Ok(json_error(error.status(), error.body_text()));
    }
  };
  let access = access.as_ref().map(|Extension(value)| value);
  if let Some(access) = access {
    if !access.read
      || owner_key(&access.user).ok() != Some(owner.key)
      || access.user.id != owner.id
    {
      return Err(ApiError(StatusCode::FORBIDDEN));
    }
  } else if request.resolution == Resolution::Resolved {
    // Only legacy source callers may lack a recheckable session.
    return Err(ApiError(StatusCode::UNAUTHORIZED));
  }
  query_search(&state, owner.key, request, access, None, false)
    .await
}

#[derive(Deserialize)]
struct BrowseQuery {
  scope: Option<BrowseScope>,
  root: Option<Uuid>,
}

#[derive(Clone, Copy)]
struct BrowseSelection {
  root: Uuid,
  subtree: bool,
}

impl BrowseQuery {
  fn selection(
    self,
  ) -> Result<Option<BrowseSelection>, ApiError> {
    match (self.scope, self.root) {
      (None | Some(BrowseScope::Global), None) => Ok(None),
      (Some(BrowseScope::Document), Some(root)) => {
        Ok(Some(BrowseSelection {
          root,
          subtree: false,
        }))
      }
      (Some(BrowseScope::Subtree), Some(root)) => {
        Ok(Some(BrowseSelection {
          root,
          subtree: true,
        }))
      }
      _ => Err(ApiError(StatusCode::BAD_REQUEST)),
    }
  }
}

async fn external_search(
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  query: Result<Query<BrowseQuery>, QueryRejection>,
  request: Result<Json<SearchRequest>, JsonRejection>,
) -> Response {
  async fn run(
    state: &DocumentState,
    access: AuthorityAccess,
    query: Result<Query<BrowseQuery>, QueryRejection>,
    request: Result<Json<SearchRequest>, JsonRejection>,
  ) -> ApiResult {
    if !access.grant.read {
      return Err(ApiError(StatusCode::FORBIDDEN));
    }
    let Json(request) =
      request.map_err(|error| ApiError(error.status()))?;
    let Query(query) =
      query.map_err(|error| ApiError(error.status()))?;
    query_search(
      state,
      access.owner,
      request,
      Some(&access.grant),
      query.selection()?,
      true,
    )
    .await
  }

  match run(&state, access, query, request).await {
    Ok(response) => response,
    Err(ApiError(status)) => {
      let code = match status {
        StatusCode::BAD_REQUEST
        | StatusCode::UNPROCESSABLE_ENTITY
        | StatusCode::UNSUPPORTED_MEDIA_TYPE => {
          "invalid_request"
        }
        StatusCode::UNAUTHORIZED => "unauthorized",
        StatusCode::FORBIDDEN => "forbidden",
        StatusCode::NOT_FOUND => "not_found",
        StatusCode::PAYLOAD_TOO_LARGE => "payload_too_large",
        StatusCode::SERVICE_UNAVAILABLE => "unavailable",
        _ => "internal_error",
      };
      json_error(status, code.into())
    }
  }
}

async fn query_search(
  state: &DocumentState,
  owner: Uuid,
  mut request: SearchRequest,
  access: Option<&ExternalAccess>,
  browse: Option<BrowseSelection>,
  include_nodes: bool,
) -> ApiResult {
  let grant = access
    .and_then(|access| access.target.as_ref())
    .map(GrantScope::parse)
    .transpose()?;
  let selection = Selection::parse(
    request.workshop.as_deref(),
    request.book.as_deref(),
  )?
  .restrict(grant)?;
  if grant.is_some() {
    // The credential's scope is also the effective search profile.
    request.workshop =
      selection.workshop.map(|key| key.to_string());
    request.book = selection.book.map(|key| key.to_string());
  }
  if let Err(error) = validate_request(
    &request,
    selection.cross_scope(),
    state.dictionary.is_some(),
  ) {
    if include_nodes {
      return Err(ApiError(StatusCode::BAD_REQUEST));
    }
    return Ok(json_error(StatusCode::BAD_REQUEST, error));
  }
  stable_read(state, owner, access, |catalog, _| {
    let request = request.clone();
    async move {
      selection.authorize(&catalog)?;
      let rows =
        projection::candidates(&catalog, selection, browse)?;
      let projection = if request.condition.is_none()
        && request.query.trim().is_empty()
      {
        Projection::default()
      } else {
        collect(
          state,
          owner,
          &catalog,
          rows,
          projection::Options {
            transfer: search_bytes(state),
            include_relations: request
              .context
              .as_ref()
              .is_some_and(|context| {
                context.anchor_page.is_some()
                  || !context.active_documents.is_empty()
              }),
            include_nodes,
            resolution: request.resolution,
            grant,
          },
        )
        .await?
      };
      let dictionary = state.dictionary.clone();
      crate::observe::spawn_blocking(move || {
        let analyzer = dictionary
          .as_deref()
          .map(|value| value as &dyn Analyzer);
        let search_error = |error| {
          anyhow::anyhow!("run validated search: {error}")
        };
        let (mut response, incomplete) = if include_nodes {
          let mut result = sousarc_search::run_with_nodes(
            &request,
            &projection.documents,
            analyzer,
            &projection.node_keys,
          )
          .map_err(search_error)?;
          result.response.incomplete |= projection.incomplete;
          if matches!(grant, Some(GrantScope::Book(_))) {
            for hit in &mut result.response.hits {
              TargetKind::Book.project_entry(&mut hit.entry);
            }
          }
          let incomplete = result.response.incomplete;
          (Json(result).into_response(), incomplete)
        } else {
          let mut result = sousarc_search::run(
            &request,
            &projection.documents,
            analyzer,
          )
          .map_err(search_error)?;
          result.incomplete |= projection.incomplete;
          let incomplete = result.incomplete;
          (Json(result).into_response(), incomplete)
        };
        if incomplete {
          response
            .extensions_mut()
            .insert(crate::observe::Partial);
        }
        Ok::<_, ApiError>(response)
      })
      .await
      .context("join search task")?
    }
  })
  .await
}

fn json_error(
  status: StatusCode,
  error: String,
) -> axum::response::Response {
  (status, Json(serde_json::json!({ "error": error })))
    .into_response()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScopeQuery {
  workshop: Option<String>,
  book: Option<String>,
}

#[derive(Serialize)]
struct DictionaryIdentity<'a> {
  name: &'a str,
  fingerprint: &'a str,
}

fn dictionary_identity(
  state: &DocumentState,
) -> Option<DictionaryIdentity<'_>> {
  state
    .dictionary
    .as_deref()
    .map(|value| DictionaryIdentity {
      name: &value.name,
      fingerprint: &value.fingerprint,
    })
}

#[derive(Serialize)]
struct Capabilities<'a> {
  #[serde(flatten)]
  profile: SearchProfile,
  dictionary: Option<DictionaryIdentity<'a>>,
  #[serde(skip_serializing_if = "Option::is_none")]
  vector_model: Option<&'static str>,
}

async fn capabilities(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Query(query): Query<ScopeQuery>,
) -> ApiResult {
  let selection = Selection::parse(
    query.workshop.as_deref(),
    query.book.as_deref(),
  )?;
  let state = &state;
  stable_read(state, owner, None, |catalog, _| async move {
    selection.authorize(&catalog)?;
    let profile = SearchProfile::for_scope(
      selection.cross_scope(),
      state.dictionary.is_some(),
    );
    let capabilities = Capabilities {
      profile,
      dictionary: if profile.preprocess.contains(&"lindera") {
        dictionary_identity(state)
      } else {
        None
      },
      vector_model: profile
        .methods
        .contains(&"vector")
        .then_some(VECTOR_MODEL),
    };
    Ok(Json(capabilities).into_response())
  })
  .await
}

#[derive(Serialize)]
struct Revision {
  revision: String,
}

#[derive(Serialize)]
struct Snapshot {
  revision: String,
  documents: Vec<sousarc_search::SearchDocument>,
}

fn book_revision(
  state: &DocumentState,
  owner: Uuid,
  catalog: &Catalog,
  selection: Selection,
  versions: &Generations,
) -> Result<String> {
  let mut hash = Sha256::new();
  // Bump when projection or analysis changes so previous snapshots cannot be reused.
  hash.update(b"sousarc-search-snapshot-v4");
  hash.update(serde_json::to_vec(&(
    owner,
    selection.book,
    &versions.owner,
    &versions.global,
    dictionary_identity(state),
    VECTOR_MODEL,
    state.max_bytes,
  ))?);
  for (key, _) in projection::rows(catalog, selection) {
    hash.update(key.as_bytes());
  }
  Ok(format!("{:x}", hash.finalize()))
}

async fn snapshot(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(book): Path<String>,
) -> ApiResult {
  book_view(&state, owner, &book, true).await
}

async fn revision(
  Owner { key: owner, .. }: Owner,
  State(state): State<DocumentState>,
  Path(book): Path<String>,
) -> ApiResult {
  book_view(&state, owner, &book, false).await
}

async fn book_view(
  state: &DocumentState,
  owner: Uuid,
  book: &str,
  include_documents: bool,
) -> ApiResult {
  let selection = Selection {
    workshop: None,
    book: Some(parse_key(book).ok_or(ApiError::NOT_FOUND)?),
    grant: None,
  };
  stable_read(
    state,
    owner,
    None,
    |catalog, stamps| async move {
      selection.authorize(&catalog)?;
      let revision = book_revision(
        state, owner, &catalog, selection, &stamps,
      )?;
      if !include_documents {
        return Ok(Json(Revision { revision }).into_response());
      }
      let mut snapshot = Snapshot {
        revision,
        documents: Vec::new(),
      };
      let envelope = serde_json::to_vec(&snapshot)
        .context("encode search snapshot")?
        .len();
      let budget = search_bytes(state)
        .checked_sub(envelope)
        .ok_or(ApiError(StatusCode::PAYLOAD_TOO_LARGE))?;
      let projection = collect(
        state,
        owner,
        &catalog,
        projection::rows(&catalog, selection),
        projection::Options {
          transfer: budget,
          include_relations: true,
          include_nodes: false,
          resolution: Resolution::Source,
          grant: None,
        },
      )
      .await?;
      if projection.incomplete {
        return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
      }
      snapshot.documents = projection.documents;
      let bytes = crate::observe::spawn_blocking(move || {
        serde_json::to_vec(&snapshot)
      })
      .await
      .context("join search snapshot encode task")?
      .context("encode search snapshot")?;
      Ok(
        ([(header::CONTENT_TYPE, "application/json")], bytes)
          .into_response(),
      )
    },
  )
  .await
}
