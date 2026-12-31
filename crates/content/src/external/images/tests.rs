use super::*;
use axum::{Json, body::Body, http::HeaderMap};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use tower::ServiceExt;

const OWNER: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09f";
const DOC: &str = "0193dea2-2bf5-7404-bc1e-d95f336cf09d";
const NODE: &str = "AAAAAAAAAAE";

#[test]
fn only_canonical_resource_identifiers_are_accepted() {
  let uri = resource_uri(
    "AAAAAAAAAAA",
    "12",
    NODE,
    ImageVariant::Stored,
  );
  assert_eq!(
    resource_parts(&uri).ok(),
    Some(("AAAAAAAAAAA", "12", NODE, ImageVariant::Stored))
  );
  for (from, to) in [
    ("sousarc://", "https://"),
    ("documents", "documents:80"),
    ("documents", "user@documents"),
    ("documents", "private-assets"),
    ("AAAAAAAAAAA", "AAAAAAAAAAB"),
    ("12", "012"),
    ("12", "+12"),
    ("12", "18446744073709551616"),
    ("12", "%31%32"),
    ("images", "images/../images"),
    (NODE, "AAAAAAAAAA/"),
    (NODE, "AAAAAAAAAAF"),
    ("stored", "stored/"),
    ("stored", "stored?variant=vision"),
    ("stored", "stored#123"),
    ("stored", "original"),
  ] {
    assert!(resource_parts(&uri.replace(from, to)).is_err());
  }
}

async fn private(req: Request) -> Response {
  let headers = req.headers();
  assert!(!headers.contains_key(header::COOKIE));
  let bearer = headers[header::AUTHORIZATION].to_str().unwrap();
  let (channel, path) = req
    .uri()
    .path()
    .strip_prefix("/internal/external/")
    .unwrap()
    .split_once('/')
    .unwrap();
  if path == "principal" {
    return Json(
      json!({"user_key":OWNER,"grant_id":"test","read":true,
      "write":false,"images":bearer == "Bearer images"}),
    )
    .into_response();
  }
  assert_eq!(bearer, "Bearer images");
  if path == format!("documents/{DOC}/image-links") {
    assert_eq!(req.method(), Method::QUERY);
    let body = axum::body::to_bytes(req.into_body(), SMALL)
      .await
      .unwrap();
    let mut input: ImageNodes =
      serde_json::from_slice(&body).unwrap();
    assert!(input.nodes.len() <= IMAGE_NODE_BATCH);
    match input.revision.as_str() {
      "0" => input.nodes.retain(|n| n == NODE),
      "1" => input.revision = "0".into(),
      "2" => input.nodes = vec!["AAAAAAAAAAI".into()],
      _ => panic!(),
    }
    return Json(input).into_response();
  }
  assert_eq!(req.method(), Method::GET);
  assert_eq!(path, format!("documents/{DOC}/images/{NODE}"));
  match (channel, req.uri().query().unwrap()) {
    ("rest", "revision=0&variant=vision") => {
      ([(header::CONTENT_TYPE, "image/png")], b"png")
        .into_response()
    }
    ("mcp", "revision=0&variant=stored") => {
      ([(header::CONTENT_TYPE, "image/webp")], b"webp")
        .into_response()
    }
    (_, "revision=1&variant=vision") => {
      ([(header::CONTENT_TYPE, "text/html")], b"invalid")
        .into_response()
    }
    (_, "revision=4&variant=vision") => {
      ([(header::CONTENT_TYPE, "image/png")], Body::empty())
        .into_response()
    }
    (_, "revision=2&variant=vision") => (
      [(header::CONTENT_TYPE, "image/jpeg")],
      vec![0; VISION_MAX_BYTES + 1],
    )
      .into_response(),
    (_, "revision=3&variant=vision") => (
      StatusCode::CONFLICT,
      Json(json!({"error":"revision_conflict"})),
    )
      .into_response(),
    _ => panic!(),
  }
}

async fn fixture() -> (Upstream, Handle) {
  let listener =
    tokio::net::TcpListener::bind(("127.0.0.1", 0))
      .await
      .unwrap();
  let State(up) =
    crate::tests::test_upstream(listener.local_addr().unwrap());
  tokio::spawn(async move {
    axum::serve(listener, Router::new().fallback(private))
      .await
      .unwrap()
  });
  let handle = up
    .handles
    .issue(OWNER.parse().unwrap(), DOC.parse().unwrap(), now())
    .await
    .unwrap();
  (up, handle)
}

async fn rest(
  up: &Upstream,
  handle: &Handle,
  token: &str,
  query: &str,
) -> Response {
  routes()
    .with_state(up.clone())
    .oneshot(
      Request::get(format!(
        "/documents/{}/images/{NODE}?{query}",
        handle.id
      ))
      .header(header::AUTHORIZATION, token)
      .header(header::COOKIE, "redacted")
      .body(Body::empty())
      .unwrap(),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn media_reads_validate_grants_versions_and_content() {
  let (up, handle) = fixture().await;
  let r =
    rest(&up, &handle, "Bearer images", "revision=0").await;
  assert_eq!(r.status(), StatusCode::OK);
  assert_eq!(r.headers()[header::CONTENT_TYPE], "image/png");
  assert_eq!(r.headers()[header::CONTENT_LENGTH], "3");
  assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
  assert_eq!(
    r.headers()[header::X_CONTENT_TYPE_OPTIONS],
    "nosniff"
  );
  for (token, query, status) in [
    ("Bearer reader", "revision=0", 404),
    ("Bearer images", "", 400),
    ("Bearer images", "revision=1&revision=0", 400),
    ("Bearer images", "revision=01", 400),
    ("Bearer images", "revision=0&variant=other", 400),
    ("Bearer images", "revision=0&key=uuid", 400),
    ("Bearer images", "revision=1", 502),
    ("Bearer images", "revision=2", 502),
    ("Bearer images", "revision=3", 409),
  ] {
    assert_eq!(
      rest(&up, &handle, token, query).await.status().as_u16(),
      status
    );
  }
  let mut headers = HeaderMap::new();
  headers.insert(
    header::AUTHORIZATION,
    "Bearer images".parse().unwrap(),
  );
  let grant =
    authenticate_mcp(&up, &headers).await.ok().unwrap();
  assert!(grant.images());
  let uri = grant.0.image_uri(
    &handle.id,
    "0",
    NODE,
    ImageVariant::Vision,
  );
  let image = grant
    .image(&uri, Some(ImageVariant::Stored))
    .await
    .ok()
    .unwrap();
  assert_eq!(image.uri, uri.replace("/vision", "/stored"));
  assert_eq!(image.variant, ImageVariant::Stored);
  assert_eq!(image.mime_type, "image/webp");
  assert_eq!(image.bytes.as_ref(), b"webp");
  assert!(grant.image(&image.uri, None).await.is_ok());
}

#[tokio::test]
async fn links_are_batched_and_validated_against_the_requested_nodes()
 {
  let (up, handle) = fixture().await;
  let mut headers = HeaderMap::new();
  headers.insert(
    header::AUTHORIZATION,
    "Bearer images".parse().unwrap(),
  );
  let call =
    Call::start(&up, "rest", &headers).await.ok().unwrap();
  let mut ids: Vec<_> = (2..IMAGE_NODE_BATCH + 2)
    .map(|n| URL_SAFE_NO_PAD.encode((n as u64).to_be_bytes()))
    .collect();
  ids.push(NODE.into());
  let available = call
    .available_images(
      handle.key,
      "0",
      ids.iter().map(String::as_str),
    )
    .await
    .ok()
    .unwrap();
  assert_eq!(available, HashSet::from([NODE.into()]));
  for rev in ["1", "2"] {
    assert!(
      call
        .available_images(
          handle.key,
          rev,
          std::iter::once(NODE)
        )
        .await
        .is_err()
    );
  }
}

#[tokio::test]
async fn rejected_image_headers_have_one_cause_and_a_separate_http_result()
 {
  use sousarc_logging::{Code, Event, Level, Relation, Stage};
  let (up, handle) = fixture().await;
  for revision in [1, 4] {
    let (logger, sink) = crate::logging_tests::capture();
    let app = sousarc_transport::observation::wrap(
      routes().with_state(up.clone()),
      logger,
      "",
    );
    let reply = app
      .oneshot(
        Request::get(format!(
          "/documents/{}/images/{NODE}?revision={revision}",
          handle.id
        ))
        .header(header::AUTHORIZATION, "Bearer images")
        .body(Body::empty())
        .unwrap(),
      )
      .await
      .unwrap();
    assert_eq!(reply.status(), StatusCode::BAD_GATEWAY);
    let rows = sink.rows();
    let mut errors = rows
      .iter()
      .filter(|r| r.code == Some(Code::InvalidResponse));
    let cause = errors.next().unwrap();
    assert!(errors.next().is_none());
    assert_eq!(cause.level, Level::Error);
    assert_eq!(cause.stage, Some(Stage::Headers));
    assert_eq!(
      cause.event,
      if revision == 1 {
        Event::UpstreamBody
      } else {
        Event::ResourceOperation
      }
    );
    assert!(rows.iter().any(|r| r.event
      == Event::HttpResponse
      && r.status == Some(502)
      && r.refs.as_ref().is_some_and(|refs| {
        refs.iter().any(|link| {
          link.relation == Relation::CausedBy
            && link.log_event_id == cause.log_event_id
        })
      })));
  }
}
