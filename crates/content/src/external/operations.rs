//! Shared read operations. MCP passes typed inputs to the same document and
//! session services as the public REST endpoints.
use super::*;
use axum::http::HeaderMap;
use serde::de::DeserializeOwned;
use serde_json::Map;
use sousarc_mcp::RpcError;
use sousarc_model::external::{
  Hops,
  browsing::{BrowseScope, MoveCursor},
};

pub(super) enum DocumentRead {
  Summary(navigation::SummaryQuery),
  Relations(navigation::RelationsQuery),
  Project(Projection),
}

fn query<T: DeserializeOwned>(uri: &Uri) -> Result<T> {
  Query::<T>::try_from_uri(uri)
    .map(|q| q.0)
    .map_err(|_| Failure::invalid())
}

pub(super) fn document_query(
  path: &str,
  node: Option<&str>,
  uri: &Uri,
) -> Result<DocumentRead> {
  let projection = match path {
    "" | "summary" => {
      let mut q: navigation::SummaryQuery = query(uri)?;
      q.default_snippet();
      return Ok(DocumentRead::Summary(q));
    }
    "relations" => {
      return Ok(DocumentRead::Relations(query(uri)?));
    }
    "index" => Projection::Index(query(uri)?),
    "export" => Projection::Export(query(uri)?),
    "metadata" => Projection::Metadata,
    "ssdf" => Projection::Ssdf,
    "nodes" if node.is_none() => Projection::Nodes(query(uri)?),
    "node" | "nodes" => Projection::Node(
      node.ok_or_else(Failure::invalid)?.to_owned(),
    ),
    "section" => Projection::Section(query(uri)?),
    _ => return Err(Failure::missing()),
  };
  if matches!(
    projection,
    Projection::Export(_) | Projection::Section(_)
  ) {
    browsing::validate_query(uri)?;
    annotated::validate(&projection, true)?;
  }
  Ok(DocumentRead::Project(projection))
}

pub(super) fn focus_section(
  operation: &mut DocumentRead,
  heading: Option<Uuid>,
) {
  if let DocumentRead::Project(Projection::Section(q)) =
    operation
    && q.heading.is_none()
    && q.heading_id.is_none()
  {
    q.heading_id = heading;
  }
}

pub(super) async fn read_operation(
  call: &Call,
  handle: &str,
  operation: DocumentRead,
) -> Result<Response> {
  match operation {
    DocumentRead::Summary(q) => {
      navigation::read_summary(call, handle, q).await
    }
    DocumentRead::Relations(q) => {
      navigation::read_relations(call, handle, q).await
    }
    DocumentRead::Project(projection) => {
      read(call, handle, projection).await
    }
  }
}

type RpcResult<T> = std::result::Result<T, RpcError>;

struct Target {
  handle: Option<String>,
  session: Option<String>,
}

enum Operation {
  Batch(batch::Selection),
  Locate(Locator),
  Search {
    body: axum::body::Bytes,
    session: Option<String>,
    scope: BrowseScope,
  },
  Manage {
    action: String,
    code: Option<String>,
    idle: Option<u64>,
  },
  Move {
    code: String,
    movement: MoveCursor,
  },
  Read(Target, DocumentRead),
}

fn typed<T: DeserializeOwned>(value: Value) -> RpcResult<T> {
  serde_json::from_value(value)
    .map_err(|_| RpcError::INVALID_PARAMS)
}

fn take<T: DeserializeOwned>(
  args: &mut Map<String, Value>,
  key: &str,
) -> RpcResult<Option<T>> {
  args.remove(key).map(typed).transpose()
}

pub(super) fn handle_id(value: &str) -> bool {
  value.len() == 11
    && value.bytes().all(|b| {
      b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
    })
}

impl Operation {
  fn parse(
    up: &Upstream,
    name: &str,
    mut args: Map<String, Value>,
  ) -> RpcResult<Self> {
    if name == "resolve_document" {
      return Ok(Self::Locate(typed(Value::Object(args))?));
    }
    if name == "get_documents" {
      let selection: batch::Selection =
        typed(Value::Object(args))?;
      selection
        .validate()
        .map_err(|_| RpcError::INVALID_PARAMS)?;
      return Ok(Self::Batch(selection));
    }
    let session = take::<String>(&mut args, "session_code")?;
    match name {
      "manage_session" => {
        let action = take::<String>(&mut args, "action")?
          .ok_or(RpcError::INVALID_PARAMS)?;
        let idle = take(&mut args, "idle_seconds")?;
        let valid = match action.as_str() {
          "create" => session.is_none(),
          "list" => session.is_none() && idle.is_none(),
          "status" | "close" => {
            session.is_some() && idle.is_none()
          }
          _ => false,
        };
        if !valid || !args.is_empty() {
          return Err(RpcError::INVALID_PARAMS);
        }
        return Ok(Self::Manage {
          action,
          code: session,
          idle,
        });
      }
      "move_cursor" => {
        return Ok(Self::Move {
          code: session.ok_or(RpcError::INVALID_PARAMS)?,
          movement: typed(Value::Object(args))?,
        });
      }
      "search" => {
        let scope: Option<BrowseScope> =
          take(&mut args, "scope")?;
        if session.is_none()
          && matches!(
            scope,
            Some(BrowseScope::Document | BrowseScope::Subtree)
          )
        {
          return Err(RpcError::INVALID_PARAMS);
        }
        let request: sousarc_search::SearchRequest =
          typed(Value::Object(args))?;
        let body = serde_json::to_vec(&request)
          .map_err(|_| RpcError::INVALID_PARAMS)?
          .into();
        return Ok(Self::Search {
          body,
          session,
          scope: scope.unwrap_or_default(),
        });
      }
      _ => {}
    }
    let target = Target {
      handle: take(&mut args, "handle")?,
      session,
    };
    if target.handle.as_deref().is_some_and(|h| !handle_id(h))
      || target.handle.is_none() && target.session.is_none()
    {
      return Err(RpcError::INVALID_PARAMS);
    }
    if matches!(
      name,
      "get_document" | "get_node" | "get_section"
    ) && args.values().any(Value::is_null)
    {
      return Err(RpcError::INVALID_PARAMS);
    }
    let op = match name {
      "get_handle" => {
        let mut q: navigation::SummaryQuery =
          typed(Value::Object(args))?;
        if target.handle.is_none() {
          q.default_snippet();
        }
        DocumentRead::Summary(q)
      }
      "list_document_relations" => {
        if let Some(hops) = args.get("hops") {
          typed::<Hops>(hops.clone())?
            .bounds(up.max_relation_hops)
            .map_err(|_| RpcError::INVALID_PARAMS)?;
        }
        let q: navigation::RelationsQuery =
          typed(Value::Object(args))?;
        if !q.valid(up.max_relation_hops) {
          return Err(RpcError::INVALID_PARAMS);
        }
        DocumentRead::Relations(q)
      }
      "get_index" => DocumentRead::Project(Projection::Index(
        typed(Value::Object(args))?,
      )),
      "list_nodes" => DocumentRead::Project(Projection::Nodes(
        typed(Value::Object(args))?,
      )),
      "get_section" => {
        let mut q: SectionQuery = typed(Value::Object(args))?;
        q.format.get_or_insert_with(|| "markdown".into());
        DocumentRead::Project(Projection::Section(q))
      }
      "get_document" => {
        let q: ExportQuery = typed(Value::Object(args))?;
        if !matches!(
          q.part.as_deref(),
          None | Some("metadata" | "document")
        ) || q.node.is_some()
        {
          return Err(RpcError::INVALID_PARAMS);
        }
        DocumentRead::Project(Projection::Export(q))
      }
      "get_node" => {
        let node = take::<String>(&mut args, "node")?
          .filter(|s| handle_id(s))
          .ok_or(RpcError::INVALID_PARAMS)?;
        let mut q: ExportQuery = typed(Value::Object(args))?;
        if q.part.is_some() || q.node.is_some() {
          return Err(RpcError::INVALID_PARAMS);
        }
        q.node = Some(node);
        q.part = Some("node".into());
        DocumentRead::Project(Projection::Export(q))
      }
      _ => return Err(RpcError(-32602, "Unknown tool")),
    };
    if let DocumentRead::Project(projection) = &op {
      annotated::validate(
        projection,
        target.handle.is_none() && target.session.is_some(),
      )
      .map_err(|_| RpcError::INVALID_PARAMS)?;
    }
    Ok(Self::Read(target, op))
  }

  async fn run(self, call: &Call) -> Result<Response> {
    match self {
      Self::Batch(selection) => {
        batch::run(call, selection).await
      }
      Self::Locate(locator) => {
        resolve_handle(call, &locator).await
      }
      Self::Search {
        body,
        session: Some(code),
        scope,
      } => {
        browsing::search_position(call, &code, body, scope)
          .await
      }
      Self::Search {
        body,
        session: None,
        ..
      } => search::query(call, body, "/search").await,
      Self::Manage { action, code, idle } => {
        browsing::manage(call, &action, code.as_deref(), idle)
          .await
      }
      Self::Move { code, movement } => {
        browsing::move_position(call, &code, movement).await
      }
      Self::Read(target, mut op) => {
        if let Some(code) = target.session {
          let session = browsing::prepare(call, &code).await?;
          let handle = if let Some(h) = target.handle {
            h
          } else {
            let current = session.current.ok_or_else(|| {
              Failure::new(
                StatusCode::CONFLICT,
                "no_current_document",
              )
            })?;
            focus_section(&mut op, current.heading_id);
            current.handle.ok_or_else(Failure::upstream)?
          };
          let reply = read_operation(call, &handle, op).await?;
          browsing::finish_read(
            call,
            &code,
            session.revision,
            reply,
          )
          .await
        } else {
          read_operation(
            call,
            &target.handle.ok_or_else(Failure::invalid)?,
            op,
          )
          .await
        }
      }
    }
  }
}

pub(crate) struct McpGrant(pub(super) Call);

impl McpGrant {
  pub(crate) fn batch_export(&self) -> bool {
    self.0.principal.batch_export && self.0.principal.read
  }

  pub(crate) async fn finish_batch(
    &self,
    batch: PendingBatch,
  ) -> Result<()> {
    batch.finish(&self.0).await
  }

  pub(crate) async fn finish_read(
    &self,
    read: Option<PendingRead>,
    pending: Option<super::PendingSessionRead>,
  ) -> Result<()> {
    if let Some(read) = read {
      read.finish(&self.0).await?;
    }
    if let Some(pending) = pending {
      browsing::finish(
        &self.0,
        &pending.code,
        pending.revision,
      )
      .await?;
    }
    Ok(())
  }

  pub(crate) fn sessions(&self) -> bool {
    self.0.principal.sessions
  }

  pub(crate) fn public_origin(&self) -> Option<&str> {
    let origin = self.0.principal.public_origin.as_str();
    (!origin.is_empty()).then_some(origin)
  }
}

pub(crate) async fn authenticate_mcp(
  up: &Upstream,
  headers: &HeaderMap,
) -> Result<McpGrant> {
  let call = Call::start(up, "mcp", headers).await?;
  call.require(call.principal.read)?;
  Ok(McpGrant(call))
}

pub(crate) async fn invoke_mcp(
  grant: &McpGrant,
  name: &str,
  args: Map<String, Value>,
) -> RpcResult<Response> {
  let op = Operation::parse(&grant.0.up, name, args)?;
  Ok(op.run(&grant.0).await.into_response())
}
