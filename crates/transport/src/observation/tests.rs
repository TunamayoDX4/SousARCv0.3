use super::*;
use axum::{
  body::{Body, Bytes, to_bytes},
  http::{HeaderValue, Method as HttpMethod},
  routing::{get, post},
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::sync::Mutex;
use tower::ServiceExt;

const PRIVATE: &str = "SENSITIVE_TEST_VALUE";
const SPOOF: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

#[derive(Default)]
struct Rows(Mutex<Vec<Record>>);

impl Sink for Rows {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    for line in [Some(item.full()), item.summary()]
      .into_iter()
      .flatten()
    {
      assert!(
        !line
          .windows(PRIVATE.len())
          .any(|w| w == PRIVATE.as_bytes())
      );
      self
        .0
        .lock()
        .unwrap()
        .push(Record::from_line(line).unwrap());
    }
    Ok(())
  }
}

fn configure(
  app: Router,
  role: Service,
  mount: &str,
) -> (Router, Arc<Rows>) {
  let rows = Arc::new(Rows::default());
  let mut settings = LoggingSettings::for_service(role);
  settings.level = Level::Trace;
  let logger =
    Logger::new(role, settings, rows.clone()).unwrap();
  (wrap(app, logger, mount), rows)
}

fn request(method: HttpMethod, uri: &str) -> Request {
  Request::builder()
    .uri(uri)
    .method(method)
    .header(TRACE_HEADER, SPOOF)
    .header(PARENT_HEADER, &SPOOF[..16])
    .header(REQUEST_HEADER, PRIVATE)
    .header(header::COOKIE, PRIVATE)
    .header(header::AUTHORIZATION, PRIVATE)
    .body(Body::empty())
    .unwrap()
}

#[tokio::test]
async fn ignored_public_ids_and_causal_links_on_a_prefixed_api()
{
  let app = Router::new().route(
    "/api/v1/auth/options",
    get(|req: Request| async move {
      assert!(!req.headers().contains_key(TRACE_HEADER));
      assert!(!req.headers().contains_key(REQUEST_HEADER));
      let ctx = LogContext::current().unwrap();
      assert_eq!(
        req
          .extensions()
          .get::<LogContext>()
          .unwrap()
          .trace_id(),
        ctx.trace_id()
      );
      let cause = ctx
        .child()
        .unwrap()
        .event(Event::UpstreamRequest, Level::Error)
        .stage(Stage::ServerCertificate)
        .code(Code::TlsServerNameMismatch)
        .outcome(Outcome::Failure)
        .emit()
        .unwrap();
      caused_by(cause);
      (
        StatusCode::BAD_GATEWAY,
        [(header::CACHE_CONTROL, "private, no-store")],
        PRIVATE,
      )
    }),
  );
  let (app, rows) = configure(
    Router::new().nest("/a/b", app),
    Service::Content,
    "/a/b",
  );
  let reply = app
    .oneshot(request(
      HttpMethod::GET,
      "/a/b/api/v1/auth/options?q=SENSITIVE_TEST_VALUE",
    ))
    .await
    .unwrap();
  assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);
  let id = reply.headers()[REQUEST_HEADER]
    .to_str()
    .unwrap()
    .parse::<TraceId>()
    .unwrap();
  assert_ne!(id.as_str(), SPOOF);
  let bytes = to_bytes(reply.into_body(), 1024).await.unwrap();
  assert!(bytes == PRIVATE);
  let rows = rows.0.lock().unwrap();
  assert_eq!(rows.len(), 5);
  assert!(rows.iter().all(|r| r.trace_id == id));
  assert_eq!(rows[2].route, Some(Route::AuthOptions));
  assert_eq!(rows[2].code, Some(Code::Http5xx));
  assert_eq!(
    rows[2].refs.as_ref().unwrap()[0].log_event_id,
    rows[0].log_event_id
  );
  assert_eq!(rows[4].event, Event::HttpBody);
  assert_eq!(rows[4].outcome, Some(Outcome::Success));
}

#[tokio::test]
async fn recovery_stays_private_during_errors_and_lazy_consumption()
 {
  for (role, mount) in
    [(Service::Content, "/nested"), (Service::Authority, "")]
  {
    let app =
      Router::new().fallback(|req: Request| async move {
        let ctx = LogContext::current().unwrap();
        assert!(ctx.is_restricted());
        assert_eq!(
          ctx
            .event(Event::JobRun, Level::Error)
            .code(Code::SmtpFailed)
            .emit(),
          Err(EmitFailure::Restricted)
        );
        assert!(!req.headers().contains_key(TRACE_HEADER));
        let mut reply = (
          StatusCode::SERVICE_UNAVAILABLE,
          [(header::CACHE_CONTROL, "no-store")],
          PRIVATE,
        )
          .into_response();
        reply.headers_mut().insert(
          REQUEST_HEADER,
          HeaderValue::from_static(PRIVATE),
        );
        reply
      });
    let (app, rows) = configure(app, role, mount);
    for op in ["start", "email"] {
      let mut req = request(
        HttpMethod::POST,
        &format!("{mount}/api/v1/auth/recovery/{op}"),
      );
      req.extensions_mut().insert(Connection::new().unwrap());
      let reply = app.clone().oneshot(req).await.unwrap();
      assert!(!reply.headers().contains_key(REQUEST_HEADER));
      assert_eq!(
        reply.status(),
        StatusCode::SERVICE_UNAVAILABLE
      );
      assert!(
        to_bytes(reply.into_body(), 1024).await.unwrap()
          == PRIVATE
      );
    }
    let rows = rows.0.lock().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r.event
      == Event::SecurityOperation
      && r.stage == Some(Stage::Start)
      && r.outcome == Some(Outcome::Unknown)
      && r.trace_id.as_str() != SPOOF
      && r.parent_span_id.is_none()
      && r.duration_ms.is_none()));
  }
}

#[tokio::test]
async fn trust_requires_local_peer_extension_and_queries_are_classified()
 {
  let (app, rows) = configure(
    Router::new().route(
      "/api/v1/search",
      crate::query::json_query(|| async {
        StatusCode::NO_CONTENT
      }),
    ),
    Service::Authority,
    "",
  );
  for peer in
    [Some(Service::Authority), Some(Service::Content), None]
  {
    let trusted = peer == Some(Service::Authority);
    let mut req = request(HttpMethod::QUERY, "/api/v1/search");
    req.extensions_mut().insert(Connection::new().unwrap());
    if let Some(peer) = peer {
      req
        .extensions_mut()
        .insert(crate::TlsPeer::for_test(peer));
    }
    let reply = app.clone().oneshot(req).await.unwrap();
    assert_eq!(reply.status(), StatusCode::NO_CONTENT);
    assert!(!reply.headers().contains_key(REQUEST_HEADER));
    let rows = rows.0.lock().unwrap();
    let r = rows.last().unwrap();
    assert_eq!(r.method, Some(Method::Query));
    assert_eq!(r.route, Some(Route::Search));
    assert_eq!(r.trace_id.as_str() == SPOOF, trusted);
    assert!(r.connection_id.is_some());
  }
}

#[tokio::test]
async fn fallback_wrong_method_head_and_static_have_no_inquiry_id()
 {
  let app = Router::new()
    .route("/assets/{asset}", get(|| async { PRIVATE }))
    .route(
      "/api/v1/images",
      post(|| async { StatusCode::PAYLOAD_TOO_LARGE }),
    );
  let (app, rows) = configure(app, Service::Content, "");
  for (path, method, status) in [
    ("/missing", HttpMethod::GET, 404),
    ("/api/v1/images", HttpMethod::GET, 405),
    ("/api/v1/images", HttpMethod::POST, 413),
    ("/assets/SENSITIVE_TEST_VALUE", HttpMethod::HEAD, 200),
    ("/assets/SENSITIVE_TEST_VALUE", HttpMethod::GET, 200),
  ] {
    let reply = app
      .clone()
      .oneshot(request(method, path))
      .await
      .unwrap();
    assert_eq!(reply.status().as_u16(), status);
    assert!(!reply.headers().contains_key(REQUEST_HEADER));
    drop(reply)
  }
  let rows = rows.0.lock().unwrap();
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::HttpResponse)
      .count(),
    5
  );
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::HttpBody)
      .count(),
    1
  );
  assert_eq!(
    rows.last().unwrap().outcome,
    Some(Outcome::Unknown)
  );
}

#[tokio::test]
async fn body_error_is_observed_once_without_reading_its_message()
 {
  use http_body::{Body as _, Frame};
  use std::{
    pin::Pin,
    task::{Context, Poll},
  };
  struct Failing;
  impl http_body::Body for Failing {
    type Data = Bytes;
    type Error = std::io::Error;
    fn poll_frame(
      self: Pin<&mut Self>,
      _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Self::Error>>> {
      Poll::Ready(Some(Err(std::io::Error::other(PRIVATE))))
    }
  }
  let app = Router::new().route(
    "/api/v1/images",
    post(|body: Body| async {
      assert!(to_bytes(body, 128).await.unwrap() == PRIVATE);
      Body::new(Failing)
    }),
  );
  let (app, rows) = configure(app, Service::Content, "");
  let req = request(HttpMethod::POST, "/api/v1/images")
    .map(|_| Body::from(PRIVATE));
  let reply = app.oneshot(req).await.unwrap();
  assert!(!reply.body().is_end_stream());
  assert!(to_bytes(reply.into_body(), 128).await.is_err());
  let rows = rows.0.lock().unwrap();
  assert_eq!(rows.len(), 3);
  assert_eq!(rows[0].outcome, Some(Outcome::Success));
  assert_eq!(rows[0].stage, Some(Stage::Receive));
  assert_eq!(rows[2].stage, Some(Stage::Send));
  assert_eq!(rows[2].code, Some(Code::BodyInterrupted));
}
