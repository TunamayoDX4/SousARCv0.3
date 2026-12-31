mod envelope;

use super::*;
use axum::{
  body::{Body, to_bytes},
  extract::Request,
  http::{
    HeaderValue, StatusCode, Uri, header, uri::Authority,
  },
  response::IntoResponse,
};
use rmcp::{
  ErrorData, RoleServer, ServerHandler,
  model::{
    CallToolRequestParams, CallToolResponse, CallToolResult,
    ErrorCode, Implementation, ListToolsResult,
    PaginatedRequestParams, ProtocolVersion,
    ReadResourceRequestParams, ReadResourceResponse,
    ReadResourceResult, ServerCapabilities, ServerConfig,
  },
  service::RequestContext,
  transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService,
    session::never::NeverSessionManager,
  },
};
use serde::de::DeserializeOwned;
use sousarc_logging::{
  Code, Event, Level, LogContext, Operation as Logged, Outcome,
  Stage,
};
use std::{borrow::Cow, sync::Arc};
use tokio::sync::{mpsc, oneshot};

const PROTOCOLS: &[ProtocolVersion] = &[
  ProtocolVersion::V_2025_06_18,
  ProtocolVersion::V_2025_11_25,
];

// rmcp owns its handler in a spawned task. The caller owns the service and
// freshly authenticated grant, which may borrow data and need not be Clone.
enum Operation {
  List,
  Call(Map<String, Value>),
  Read(String),
}

type Reply = oneshot::Sender<Result<Value, RpcError>>;

#[derive(Clone)]
struct Handler {
  name: &'static str,
  resources: bool,
  dispatch: mpsc::Sender<(Operation, Reply)>,
}

impl Handler {
  async fn dispatch<T: DeserializeOwned>(
    &self,
    op: Operation,
  ) -> Result<T, ErrorData> {
    let (reply, result) = oneshot::channel();
    let closed =
      || ErrorData::internal_error("Request closed", None);
    self
      .dispatch
      .send((op, reply))
      .await
      .map_err(|_| closed())?;
    let value = result.await.map_err(|_| closed())?.map_err(
      |RpcError(code, msg)| {
        ErrorData::new(ErrorCode(code), msg, None)
      },
    )?;
    serde_json::from_value(value).map_err(|_| {
      ErrorData::internal_error("Invalid service result", None)
    })
  }
}

impl ServerHandler for Handler {
  fn get_info(&self) -> ServerConfig {
    let builder = ServerCapabilities::builder().enable_tools();
    // rmcp's default list_resources returns an empty page when enabled.
    let capabilities = if self.resources {
      builder.enable_resources().build()
    } else {
      builder.build()
    };
    ServerConfig::new(capabilities)
      .with_protocol_version(ProtocolVersion::V_2025_11_25)
      .with_server_info(Implementation::new(
        self.name,
        env!("CARGO_PKG_VERSION"),
      ))
  }

  fn supported_protocol_versions(
    &self,
  ) -> Cow<'static, [ProtocolVersion]> {
    Cow::Borrowed(PROTOCOLS)
  }

  async fn list_tools(
    &self,
    _: Option<PaginatedRequestParams>,
    _: RequestContext<RoleServer>,
  ) -> Result<ListToolsResult, ErrorData> {
    self.dispatch(Operation::List).await
  }

  async fn call_tool(
    &self,
    call: CallToolRequestParams,
    _: RequestContext<RoleServer>,
  ) -> Result<CallToolResponse, ErrorData> {
    let mut params = Map::from_iter([(
      "name".into(),
      Value::String(call.name.into_owned()),
    )]);
    if let Some(arguments) = call.arguments {
      params
        .insert("arguments".into(), Value::Object(arguments));
    }
    self
      .dispatch::<CallToolResult>(Operation::Call(params))
      .await
      .map(Into::into)
  }

  async fn read_resource(
    &self,
    request: ReadResourceRequestParams,
    _: RequestContext<RoleServer>,
  ) -> Result<ReadResourceResponse, ErrorData> {
    self
      .dispatch::<ReadResourceResult>(Operation::Read(
        request.uri,
      ))
      .await
      .map(Into::into)
  }
}

async fn access(stage: Stage, status: StatusCode) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  // Authority records credential verification and Book visibility
  // separately. Only Content needs the upstream verification result.
  if stage == Stage::Verify
    && ctx.service() == sousarc_logging::Service::Authority
  {
    return;
  }
  let (level, outcome, code) = match status {
    StatusCode::BAD_GATEWAY
    | StatusCode::GATEWAY_TIMEOUT
    | StatusCode::SERVICE_UNAVAILABLE => (
      Level::Error,
      Outcome::Unknown,
      Some(Code::UpstreamTransport),
    ),
    status if status.is_server_error() => (
      Level::Error,
      Outcome::Failure,
      Some(Code::AuthUnavailable),
    ),
    status if status.is_success() => {
      (Level::Info, Outcome::Success, None)
    }
    _ => {
      (Level::Info, Outcome::Denied, Some(Code::AuthRejected))
    }
  };
  let mut event = ctx
    .event(Event::SecurityOperation, level)
    .operation(Logged::AccessCheck)
    .stage(stage)
    .outcome(outcome);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.observe().await;
}

fn rpc(
  op: Logged,
  stage: Stage,
  outcome: Outcome,
  code: Option<Code>,
) {
  let Some(ctx) = LogContext::current() else {
    return;
  };
  let level = match outcome {
    Outcome::Success => Level::Debug,
    Outcome::Denied => Level::Info,
    Outcome::Failure => Level::Warn,
    Outcome::Unknown => Level::Error,
  };
  let mut event = ctx
    .event(Event::ResourceOperation, level)
    .operation(op)
    .stage(stage)
    .outcome(outcome);
  if let Some(code) = code {
    event = event.code(code);
  }
  let _ = event.emit();
}

async fn rejected(
  op: Logged,
  stage: Stage,
  status: StatusCode,
) {
  match status {
    StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
      access(stage, status).await
    }
    StatusCode::BAD_GATEWAY
    | StatusCode::GATEWAY_TIMEOUT
    | StatusCode::SERVICE_UNAVAILABLE => rpc(
      op,
      stage,
      Outcome::Unknown,
      Some(Code::UpstreamTransport),
    ),
    StatusCode::PAYLOAD_TOO_LARGE => {
      rpc(op, stage, Outcome::Denied, Some(Code::LimitExceeded))
    }
    status if status.is_server_error() => {
      rpc(op, stage, Outcome::Failure, Some(Code::RpcFailed))
    }
    _ => rpc(op, stage, Outcome::Denied, Some(Code::RpcFailed)),
  }
}

pub async fn respond<S: Service>(
  service: &S,
  req: Request,
) -> Response {
  let (mut parts, body) = req.into_parts();
  if !service.accepts_origin(&parts.headers) {
    access(Stage::Headers, StatusCode::FORBIDDEN).await;
    return StatusCode::FORBIDDEN.into_response();
  }
  // Credentials can expire or be revoked while the upload is in flight.
  let bytes = to_bytes(body, MAX_REQUEST_BYTES).await;
  let grant = match service.authenticate(&parts.headers).await {
    Ok(grant) => grant,
    Err(response) => {
      access(Stage::Verify, response.status()).await;
      if let Some(MissingResourceTarget(tool)) =
        response.extensions().get::<MissingResourceTarget>()
        && let Ok(bytes) = &bytes
        && let Some(missing) =
          envelope::missing_resource(bytes, tool)
      {
        rpc(
          Logged::McpResource,
          Stage::Lookup,
          Outcome::Denied,
          Some(Code::AssetNotFound),
        );
        return missing;
      }
      return response;
    }
  };
  access(Stage::Verify, StatusCode::OK).await;
  let Ok(bytes) = bytes else {
    rpc(
      Logged::McpCall,
      Stage::Receive,
      Outcome::Denied,
      Some(Code::LimitExceeded),
    );
    return StatusCode::PAYLOAD_TOO_LARGE.into_response();
  };
  let config =
    match http_config(&parts, service.public_origin(&grant)) {
      Ok(config) => config,
      Err(status) => {
        access(Stage::Headers, status).await;
        return status.into_response();
      }
    };
  if let Err(error) = envelope::validate_version(&parts.headers)
  {
    rpc(
      Logged::McpCall,
      Stage::Verify,
      Outcome::Denied,
      Some(Code::RpcFailed),
    );
    return error.into_response();
  }
  if !parts
    .headers
    .get(header::CONTENT_TYPE)
    .and_then(|h| h.to_str().ok())
    .is_some_and(|s| {
      s.split(';')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("application/json")
    })
  {
    rpc(
      Logged::McpCall,
      Stage::Headers,
      Outcome::Denied,
      Some(Code::Http4xx),
    );
    return StatusCode::UNSUPPORTED_MEDIA_TYPE.into_response();
  }
  // Older JSON-only clients omit Accept or send the generic HTTP wildcard.
  if parts
    .headers
    .get(header::ACCEPT)
    .is_none_or(|h| h == "*/*" || h == "application/json")
  {
    parts.headers.insert(
      header::ACCEPT,
      HeaderValue::from_static(
        "application/json, text/event-stream",
      ),
    );
  }

  let resources = service.resources_for(&grant);
  let (bytes, id) = match envelope::validate(bytes, resources) {
    Ok(valid) => valid,
    Err(error) => {
      rpc(
        Logged::McpCall,
        Stage::Decode,
        Outcome::Denied,
        Some(Code::RpcFailed),
      );
      return error.into_response();
    }
  };
  let (dispatch, mut requests) = mpsc::channel(1);
  let handler = Handler {
    name: service.name(),
    resources,
    dispatch,
  };
  let sdk = StreamableHttpService::new(
    move || Ok(handler.clone()),
    Arc::new(NeverSessionManager::default()),
    config,
  );
  let http =
    sdk.handle(Request::from_parts(parts, Body::from(bytes)));
  tokio::pin!(http);
  let mut operation = Logged::McpCall;
  let mut completion = None;
  let mut overflow = envelope::Overflow::Rpc(
    "Tool response exceeded the size limit",
  );
  let response = tokio::select! {
    response = &mut http => response,
    Some((op, reply)) = requests.recv() => {
      let result = match op {
        Operation::List => {
          operation = Logged::McpList;
          Ok(service.tools_for(&grant))
        }
        Operation::Call(params) => {
          service.prepare_call(grant, params).await.map(|call| {
            completion = call.completion;
            if let Some(message) = call.overflow {
              overflow = if call.limit_exceeded {
                envelope::Overflow::Exceeded(message)
              } else {
                envelope::Overflow::Tool(message)
              };
            }
            call.result
          })
        }
        Operation::Read(uri) => {
          operation = Logged::McpResource;
          overflow = envelope::Overflow::Rpc(IMAGE_SIZE_ERROR);
          service.read_resource(grant, uri).await
        }
      };
      let result = match result {
        Ok(value) => Ok(value),
        Err(DispatchError::Rpc(error)) => Err(error),
        Err(DispatchError::Http(response)) => {
          rejected(operation, Stage::Dispatch, response.status()).await;
          return *response;
        }
      };
      let _ = reply.send(result);
      http.await
    }
  };
  envelope::bounded_response(
    response.map(Body::new),
    operation,
    id,
    completion,
    overflow,
  )
  .await
}

fn http_config(
  parts: &axum::http::request::Parts,
  origin: Option<&str>,
) -> Result<StreamableHttpServerConfig, StatusCode> {
  if parts.headers.get_all(header::HOST).iter().count() > 1
    || parts.headers.get_all(header::ORIGIN).iter().count() > 1
  {
    return Err(StatusCode::FORBIDDEN);
  }
  let config = StreamableHttpServerConfig::default()
    .with_legacy_session_mode(false)
    .with_json_response(true)
    .with_max_request_body_bytes(MAX_REQUEST_BYTES)
    .enforce_origin_validation();
  let Some(origin) = origin else {
    return Ok(config);
  };
  let uri = origin
    .parse::<Uri>()
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
  if uri.scheme_str() != Some("https") {
    return Err(StatusCode::INTERNAL_SERVER_ERROR);
  }
  let authority = uri
    .authority()
    .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
  // A portless SDK allowlist entry matches every port. Supply the effective
  // HTTPS port for Origin and check Host (or HTTP/2 :authority) likewise.
  let origin = format!(
    "https://{}:{}",
    authority.host(),
    authority.port_u16().unwrap_or(443)
  );
  let config = config.with_allowed_origins([origin]);
  let host = match parts.headers.get(header::HOST) {
    Some(host) => host.to_str().ok(),
    None => parts.uri.authority().map(Authority::as_str),
  }
  .ok_or(StatusCode::BAD_REQUEST)?;
  let matches = |host: &str| {
    host
      .strip_suffix(":443")
      .unwrap_or(host)
      .eq_ignore_ascii_case(
        authority
          .as_str()
          .strip_suffix(":443")
          .unwrap_or(authority.as_str()),
      )
  };
  if !matches(host)
    || parts
      .uri
      .authority()
      .is_some_and(|h| !matches(h.as_str()))
  {
    return Err(StatusCode::FORBIDDEN);
  }
  Ok(config.with_allowed_hosts([authority.host()]))
}
