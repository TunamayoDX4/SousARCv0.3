//! Content observes a public operation once. Internal sends, body transfers
//! and lease changes have their own boundaries.
use crate::{
  DocumentTransferRoute, api_error, document_transfer_route,
};
use axum::{
  extract::MatchedPath,
  http::{Method, StatusCode},
  response::Response,
};
use sousarc_logging::{
  Code, Event, Level, LogContext, Operation, Outcome, Stage,
};
use sousarc_transport::observation;

#[derive(Clone, Copy)]
struct Rejection(Stage, Code);

pub(super) fn reject(
  stage: Stage,
  code: Code,
  status: StatusCode,
  message: &'static str,
) -> Response {
  let mut response = api_error(status, message);
  response.extensions_mut().insert(Rejection(stage, code));
  response
}

pub(super) fn upstream(
  method: &Method,
  path: &str,
) -> Operation {
  use Operation::*;
  match path {
    "/api/v1/auth/options" => AuthOptions,
    "/api/v1/auth/me"
      if matches!(*method, Method::GET | Method::HEAD) =>
    {
      AuthMe
    }
    "/api/v1/mcp" => McpCall,
    "/api/v1/search" => DocumentSearch,
    "/api/v1/document-exports" => DocumentExport,
    "/api/v1/search/dictionary" => Dictionary,
    _ if path.starts_with("/api/v1/auth/") => Auth,
    _ if path.starts_with("/oauth/") => OauthRequest,
    _ if path.starts_with("/.well-known/") => OauthDiscovery,
    _ if path.starts_with("/api/v1/search/dictionary/") => {
      Dictionary
    }
    _ if path.starts_with("/api/v1/search/") => SearchSnapshot,
    _ => resource(method, path).unwrap_or(Api),
  }
}

fn resource(method: &Method, path: &str) -> Option<Operation> {
  use Operation::*;
  if let Some(route) = document_transfer_route(method, path) {
    return Some(match route {
      DocumentTransferRoute::Upload => DocumentImport,
      DocumentTransferRoute::Preview => DocumentPreview,
      DocumentTransferRoute::Download => DocumentExport,
      DocumentTransferRoute::Control => DocumentTransfer,
    });
  }
  match (method, path) {
    (&Method::QUERY, "/api/v1/document-exports") => {
      Some(DocumentExport)
    }
    (&Method::POST, "/api/v1/pages") => Some(DocumentCreate),
    (&Method::POST, "/api/v1/images") => Some(ImageWrite),
    (&Method::POST, "/api/v1/library/command") => {
      Some(LibraryChange)
    }
    // The small-body changes also need an operation. The separate
    // editor limit must not be widened by the logging classifier.
    (&Method::POST, p) => {
      let (collection, tail) =
        p.strip_prefix("/api/v1/")?.split_once('/')?;
      let (key, action) = tail.split_once('/')?;
      if key.is_empty() {
        return None;
      }
      match (collection, action) {
        ("documents", "edit") => Some(DocumentWrite),
        (
          "workshops",
          "tree/move-entries" | "tree/move-page"
          | "tree/reorder",
        ) => Some(DocumentMove),
        ("images", "metadata") => Some(ImageUpdate),
        ("images", "delete") => Some(ImageDelete),
        _ => None,
      }
    }
    (&Method::GET | &Method::HEAD, p)
      if p == crate::IMAGE_COLLECTION
        || member(p, "/api/v1/images/")
        || p.strip_suffix("/metadata").is_some_and(
          |path| member(path, "/api/v1/images/"),
        ) =>
    {
      Some(ImageFetch)
    }
    (&Method::GET | &Method::HEAD | &Method::QUERY, _) => {
      match observation::classify(path) {
        sousarc_logging::Route::Documents => Some(DocumentRead),
        sousarc_logging::Route::Search => Some(DocumentSearch),
        _ => None,
      }
    }
    _ => None,
  }
}

pub(super) fn proxy(
  method: &Method,
  path: &str,
) -> Option<Operation> {
  use Operation::*;
  let op = match (method, path) {
    (&Method::POST, "/api/v1/auth/register/start") => {
      RegisterStart
    }
    (&Method::POST, "/api/v1/auth/register/email") => {
      RegisterEmail
    }
    (&Method::POST, "/api/v1/auth/login/start") => LoginStart,
    (&Method::POST, "/api/v1/auth/login/finish") => LoginFinish,
    (&Method::POST, "/api/v1/auth/profile") => AccountProfile,
    (&Method::POST, "/api/v1/auth/logout") => Logout,
    (&Method::POST, "/api/v1/auth/reauth/start") => ReauthStart,
    (&Method::POST, "/api/v1/auth/reauth/finish") => {
      ReauthFinish
    }
    (&Method::POST, "/api/v1/auth/recovery/verify") => {
      RecoveryVerify
    }
    (&Method::POST, "/api/v1/auth/credentials/start") => {
      CredentialStart
    }
    (&Method::POST, "/api/v1/auth/credentials/finish") => {
      CredentialFinish
    }
    (&Method::POST, "/api/v1/auth/api-tokens") => PatIssue,
    (&Method::GET, "/api/v1/auth/api-tokens") => PatList,
    (&Method::GET, "/api/v1/auth/oauth-grants") => OauthList,
    (&Method::GET, "/api/v1/auth/integrations") => {
      IntegrationList
    }
    (&Method::POST, "/api/v1/auth/integrations/revoke") => {
      IntegrationRevoke
    }
    (&Method::POST, "/api/v1/search/delegations") => {
      DelegationIssue
    }
    (&Method::GET, "/oauth/authorize") => OauthAuthorize,
    (&Method::POST, "/oauth/authorize") => OauthConsent,
    (&Method::POST, "/oauth/token") => OauthExchange,
    (&Method::POST, "/oauth/revoke") => OauthRevoke,
    (&Method::POST, "/api/v1/mcp") => McpCall,
    (&Method::PATCH, p)
      if member(p, "/api/v1/auth/api-tokens/") =>
    {
      PatUpdate
    }
    (&Method::DELETE, p)
      if member(p, "/api/v1/auth/api-tokens/") =>
    {
      PatRevoke
    }
    (&Method::DELETE, p)
      if member(p, "/api/v1/auth/oauth-grants/") =>
    {
      OauthRevoke
    }
    (&Method::GET, p)
      if p
        .strip_prefix("/api/v1/auth/integrations/")
        .is_some_and(|tail| {
          tail.split_once('/').is_some_and(|(kind, id)| {
            !kind.is_empty()
              && !id.is_empty()
              && !id.contains('/')
          })
        }) =>
    {
      IntegrationDetail
    }
    _ => return resource(method, path),
  };
  Some(op)
}

fn member(path: &str, prefix: &str) -> bool {
  path
    .strip_prefix(prefix)
    .is_some_and(|id| !id.is_empty() && !id.contains('/'))
}

pub(super) fn external(
  method: &Method,
  path: Option<&MatchedPath>,
) -> Option<Operation> {
  use Operation::*;
  let path = path?.as_str();
  let path = path
    .split_once("/api/v1/external/")
    .map_or(path, |(_, tail)| tail);
  let path = path.trim_start_matches('/');
  match (method, path) {
    (&Method::QUERY, "search") => Some(DocumentSearch),
    (&Method::QUERY, "document-exports") => {
      Some(DocumentExport)
    }
    (&Method::POST, "pages") => Some(DocumentCreate),
    (&Method::POST, "handles") => Some(ExternalRequest),
    (&Method::POST, "documents/{h}/node-reservations") => {
      Some(DocumentWrite)
    }
    (
      &Method::PATCH,
      "documents/{h}" | "documents/{h}/nodes",
    ) => Some(DocumentWrite),
    (&Method::POST, "sessions") => Some(BrowseOpen),
    (&Method::GET | &Method::HEAD, "sessions") => {
      Some(BrowseList)
    }
    (&Method::DELETE, "sessions/{code}") => Some(BrowseClose),
    (&Method::PATCH, "sessions/{code}/cursor") => {
      Some(BrowseMove)
    }
    (&Method::GET | &Method::HEAD, "sessions/{code}") => {
      Some(BrowseExtend)
    }
    (&Method::QUERY, "sessions/{code}/search") => {
      Some(DocumentSearch)
    }
    (
      &Method::GET | &Method::HEAD,
      "documents/{h}/images/{n}",
    ) => Some(ImageFetch),
    (&Method::GET | &Method::HEAD, "documents/{h}/export") => {
      Some(DocumentExport)
    }
    (&Method::GET | &Method::HEAD, p)
      if p.starts_with("documents/")
        || p.starts_with("sessions/")
        || matches!(p, "ssdf" | "handles/{h}") =>
    {
      Some(DocumentRead)
    }
    _ => None,
  }
}

pub(super) async fn finish(
  operation: Option<Operation>,
  response: &mut Response,
) {
  let Some(ctx) =
    LogContext::current().filter(|ctx| !ctx.is_restricted())
  else {
    return;
  };
  let status = response.status();
  let rejection =
    response.extensions().get::<Rejection>().copied();
  if response.extensions().get::<LocalPermission>().is_some() {
    access(Stage::Verify, Code::AuthRejected).await;
    return;
  }
  if response
    .extensions()
    .get::<PrincipalFailure>()
    .is_some()
  {
    let outcome = if status.is_server_error() {
      Outcome::Unknown
    } else {
      Outcome::Denied
    };
    let mut row = ctx
      .event(Event::SecurityOperation, Level::Info)
      .operation(Operation::ExternalAuthorize)
      .stage(Stage::Verify)
      .outcome(outcome)
      .refs(observation::causes());
    if outcome == Outcome::Denied {
      row = row.code(Code::AuthRejected);
    }
    let _ = row.observe().await;
    return;
  }
  let Some(op) = operation else {
    // A relayed 401 on the session probe means "signed out".
    // HTTP and relay observations already cover that read.
    let session_probe = matches!(
      response.extensions().get::<Relayed>(),
      Some(Relayed(Operation::AuthMe))
    );
    if let Some(Rejection(stage, code)) = rejection {
      access(stage, code).await;
    } else if status == StatusCode::FORBIDDEN
      || (status == StatusCode::UNAUTHORIZED && !session_probe)
    {
      access(Stage::Verify, Code::AuthRejected).await;
    }
    return;
  };
  if status.is_success()
    && let Some(partial) =
      response.extensions_mut().remove::<Partial>()
  {
    partial.record(op);
    return;
  }
  let audit = op.is_security() || op.is_account();
  if !audit
    && matches!(
      status,
      StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
    )
  {
    access(Stage::Verify, Code::AuthRejected).await;
    return;
  }
  let event = if op.is_security() {
    Event::SecurityOperation
  } else if op.is_account() {
    Event::AccountOperation
  } else {
    Event::ResourceOperation
  };
  let (stage, outcome, code) =
    if let Some(Rejection(stage, code)) = rejection {
      (stage, Outcome::Denied, Some(code))
    } else if audit {
      // Even a 2xx response cannot establish the identity, mutation or
      // consumption of a credential. The Authority owns those facts.
      (Stage::Receive, Outcome::Unknown, None)
    } else if status.is_server_error() {
      let local = response.extensions().get::<LocalFailure>();
      match local {
        Some(LocalFailure(stage, code)) => {
          (*stage, Outcome::Failure, Some(*code))
        }
        None
          if response
            .extensions()
            .get::<Relayed>()
            .is_some() =>
        {
          (
            Stage::Receive,
            Outcome::Unknown,
            Some(Code::UpstreamStatus),
          )
        }
        None => (Stage::Receive, Outcome::Unknown, None),
      }
    } else if status.is_client_error() {
      (Stage::Verify, Outcome::Denied, Some(Code::HttpDenied))
    } else if response.extensions().get::<Relayed>().is_some() {
      (Stage::Headers, Outcome::Unknown, None)
    } else {
      (Stage::Confirmed, Outcome::Success, None)
    };
  let level = if outcome == Outcome::Failure {
    Level::Error
  } else if audit || outcome == Outcome::Denied {
    Level::Info
  } else if code.is_some() {
    Level::Warn
  } else {
    Level::Debug
  };
  let mut row = ctx
    .event(event, level)
    .operation(op)
    .stage(stage)
    .outcome(outcome)
    .refs(observation::causes());
  if let Some(code) = code {
    row = row.code(code);
  }
  if audit {
    let _ = row.observe().await;
  } else if let Ok(id) = row.emit()
    && outcome == Outcome::Failure
  {
    observation::caused_by(id);
  }
}

#[derive(Clone, Copy)]
pub(super) struct Relayed(pub Operation);

#[derive(Clone, Copy)]
pub(super) struct LocalPermission;

#[derive(Clone, Copy)]
pub(super) struct PrincipalFailure;

#[derive(Clone, Copy)]
pub(super) struct LocalFailure(pub Stage, pub Code);

/// A bounded projection returned placeholders. REST reports it as the
/// operation result. MCP reports the read after the RPC's final checks.
#[derive(Clone, Copy)]
pub(super) struct Partial;

impl Partial {
  pub(super) fn record(self, op: Operation) {
    if let Some(ctx) =
      LogContext::current().filter(|ctx| !ctx.is_restricted())
    {
      let _ = ctx
        .event(Event::ResourceOperation, Level::Warn)
        .operation(op)
        .stage(Stage::Incomplete)
        .outcome(Outcome::Success)
        .code(Code::PartialResult)
        .refs(observation::causes())
        .emit();
    }
  }
}

pub(super) async fn access(stage: Stage, code: Code) {
  if let Some(ctx) = LogContext::current() {
    let _ = ctx
      .event(Event::SecurityOperation, Level::Info)
      .operation(Operation::AccessCheck)
      .stage(stage)
      .outcome(Outcome::Denied)
      .refs(observation::causes())
      .code(code)
      .observe()
      .await;
  }
}

pub(super) fn cache(op: Operation, stage: Stage) {
  if let Some(ctx) = LogContext::current() {
    // A different revision is a valid probe that requires a fresh snapshot.
    let verified =
      matches!(stage, Stage::Reused | Stage::Verify);
    let mut row = if verified {
      ctx
        .event(Event::ResourceOperation, Level::Debug)
        .outcome(Outcome::Success)
    } else {
      ctx
        .event(Event::ResourceOperation, Level::Warn)
        .outcome(Outcome::Failure)
        .code(Code::CacheInvalid)
        .refs(observation::causes())
    };
    row = row.operation(op).stage(stage);
    let _ = row.emit();
  }
}
