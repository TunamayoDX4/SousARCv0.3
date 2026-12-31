use super::decision;
use axum::{
  Json, Router,
  body::{Body, to_bytes},
  extract::{DefaultBodyLimit, FromRequest, Request, State},
  http::{HeaderMap, HeaderValue, StatusCode, header},
  middleware,
  response::{IntoResponse, Response},
  routing::post,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use sousarc_auth::Auth;
use sousarc_logging::{Code, LogContext, Operation, Stage};
use sousarc_model::{User, external::ExternalAccess};
use tower::ServiceExt;
use uuid::Uuid;

use sousarc_mcp::{
  MAX_REQUEST_BYTES, MAX_SEARCH_RESPONSE_BYTES, RpcError,
  Service, ToolCall, search_tools, tool_error,
};
#[cfg(test)]
use sousarc_mcp::{SUPPORTED_VERSIONS, VERSION_HEADER};
#[derive(Clone)]
struct Mcp {
  auth: Auth,
  read: Router,
}

pub(crate) fn router(auth: Auth, read: Router) -> Router {
  Router::new()
    .route("/search/delegations", post(issue))
    .route("/mcp", post(rpc))
    .layer(DefaultBodyLimit::max(MAX_REQUEST_BYTES))
    .layer(middleware::map_response(no_store))
    .with_state(Mcp { auth, read })
}

async fn no_store(mut response: Response) -> Response {
  response.headers_mut().insert(
    header::CACHE_CONTROL,
    HeaderValue::from_static("no-store"),
  );
  response
}

#[derive(Deserialize)]
struct DelegationRequest {
  book: Uuid,
  #[serde(flatten)]
  extra: Map<String, Value>,
}

async fn issue(
  State(mcp): State<Mcp>,
  req: Request,
) -> Result<Response, StatusCode> {
  let headers = req.headers().clone();
  let input =
    Json::<DelegationRequest>::from_request(req, &mcp).await;
  let session = mcp.auth.delegation_session(&headers).await?;
  let book = match input {
    Ok(Json(input)) if input.extra.is_empty() => Ok(input.book),
    Ok(_) => Err(StatusCode::UNPROCESSABLE_ENTITY),
    Err(error) => Err(error.status()),
  };
  let book = match book {
    Ok(book) => book,
    Err(status) => {
      decision(
        Operation::DelegationIssue,
        Stage::Decode,
        Some(Code::AuthRejected),
      )
      .await;
      return Err(status);
    }
  };
  mcp.check_book(session.user(), book).await?;
  let grant =
    mcp.auth.issue_search_delegation(session, book).await?;
  Ok((StatusCode::CREATED, Json(grant)).into_response())
}

impl Mcp {
  async fn check_book(
    &self,
    user: &User,
    book: Uuid,
  ) -> Result<(), StatusCode> {
    let request =
      Request::get(format!("/search/books/{book}/revision"))
        .extension(user.clone())
        .body(Body::empty())
        .expect("valid Book revision URI");
    let response =
      LogContext::bind(self.read.clone().oneshot(request))
        .await
        .unwrap();
    let result = match response.status() {
      StatusCode::OK => Ok(()),
      // Give invisible and absent Books the same response.
      StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
        Err(StatusCode::NOT_FOUND)
      }
      StatusCode::UNAUTHORIZED => Err(StatusCode::UNAUTHORIZED),
      _ => Err(StatusCode::SERVICE_UNAVAILABLE),
    };
    let failure = result.err().map(|status| {
      if status.is_server_error() {
        Code::AuthUnavailable
      } else {
        Code::AuthRejected
      }
    });
    decision(Operation::AccessCheck, Stage::Lookup, failure)
      .await;
    result
  }
}

async fn rpc(State(mcp): State<Mcp>, req: Request) -> Response {
  sousarc_mcp::respond(&mcp, req).await
}

fn auth_error(status: StatusCode) -> Response {
  let mut response = status.into_response();
  if status == StatusCode::UNAUTHORIZED {
    response.headers_mut().insert(
      header::WWW_AUTHENTICATE,
      HeaderValue::from_static("Bearer realm=\"sousarc-mcp\""),
    );
  }
  response
}

#[async_trait::async_trait]
impl Service for Mcp {
  type Grant = (ExternalAccess, Uuid);
  fn name(&self) -> &'static str {
    "sousarc-search"
  }
  fn public_origin<'a>(
    &'a self,
    _: &'a Self::Grant,
  ) -> Option<&'a str> {
    // The mTLS proxy preserves the public request authority on this route.
    Some(self.auth.public_origin())
  }

  fn accepts_origin(&self, headers: &HeaderMap) -> bool {
    self.auth.accepts_mcp_origin(headers)
  }
  async fn authenticate(
    &self,
    headers: &HeaderMap,
  ) -> Result<Self::Grant, Response> {
    let (access, book) = self
      .auth
      .delegated_search_user(headers)
      .await
      .map_err(auth_error)?;
    self
      .check_book(&access.user, book)
      .await
      .map_err(auth_error)?;
    Ok((access, book))
  }
  fn tools(&self) -> Value {
    search_tools()
  }
  async fn call(
    &self,
    (access, book): Self::Grant,
    params: Map<String, Value>,
  ) -> Result<Value, RpcError> {
    let ToolCall {
      name,
      mut arguments,
    } = serde_json::from_value(Value::Object(params))
      .map_err(|_| RpcError::INVALID_PARAMS)?;
    if name != "search" {
      return Err(RpcError(-32602, "Unknown tool"));
    }
    if arguments.contains_key("book")
      || arguments.contains_key("workshop")
    {
      return Ok(tool_error(
        "The delegation sets the Book scope. Omit book and workshop.",
      ));
    }
    arguments.insert("book".into(), json!(book));
    let request = Request::builder()
      .method(axum::http::Method::QUERY)
      .uri("/search")
      .header(header::CONTENT_TYPE, "application/json")
      .extension(access.user.clone())
      .extension(access)
      .body(Body::from(Value::Object(arguments).to_string()))
      .expect("valid search request");
    let response =
      LogContext::bind(self.read.clone().oneshot(request))
        .await
        .unwrap();
    match response.status() {
      StatusCode::OK => {}
      StatusCode::BAD_REQUEST
      | StatusCode::UNPROCESSABLE_ENTITY => {
        return Ok(tool_error(
          "Search arguments were rejected. Check the search options and query.",
        ));
      }
      StatusCode::FORBIDDEN | StatusCode::NOT_FOUND => {
        return Ok(tool_error(
          "The delegated Book is no longer visible.",
        ));
      }
      StatusCode::PAYLOAD_TOO_LARGE => {
        return Ok(tool_error(
          "Search exceeded the service limit. Narrow the query.",
        ));
      }
      _ => return Err(RpcError::SEARCH_FAILED),
    }
    let bytes =
      to_bytes(response.into_body(), MAX_SEARCH_RESPONSE_BYTES)
        .await
        .map_err(|_| RpcError::SEARCH_FAILED)?;
    let response: Value = serde_json::from_slice(&bytes)
      .map_err(|_| RpcError::SEARCH_FAILED)?;
    if !response.get("hits").is_some_and(Value::is_array)
      || !response
        .get("incomplete")
        .is_some_and(Value::is_boolean)
    {
      return Err(RpcError::SEARCH_FAILED);
    }
    Ok(json!({
      "structuredContent": response,
      "content": [{"type": "text", "text": response.to_string()}]
    }))
  }
}

#[cfg(test)]
mod tests;
