use super::*;
use axum::body::{Body, to_bytes};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use tower::ServiceExt;

const PORT: u16 = 43172;
const HOST: &str = "localhost:43172";
const ORIGIN: &str = "http://localhost:43172";

fn application(lab: &Arc<Lab>) -> Router {
  router(lab.clone(), Path::new("unused"))
}

async fn send(
  lab: &Arc<Lab>,
  endpoint: &str,
  tab: &str,
  host: &str,
  origin: &str,
  payload: Value,
) -> (Status, Value) {
  let request = Request::post(endpoint)
    .header(header::HOST, host)
    .header(header::ORIGIN, origin)
    .header(header::CONTENT_TYPE, "application/json")
    .header("x-sousarc-lab", tab)
    .body(Body::from(payload.to_string()))
    .unwrap();
  let response =
    application(lab).oneshot(request).await.unwrap();
  let status = response.status();
  let bytes =
    to_bytes(response.into_body(), 65536).await.unwrap();
  (status, serde_json::from_slice(&bytes).unwrap())
}

async fn start(lab: &Arc<Lab>, tab: &str) -> Value {
  let (status, value) = send(
    lab,
    "/lab/start",
    tab,
    HOST,
    ORIGIN,
    json!({"action":"register"}),
  )
  .await;
  assert_eq!(status, Status::OK);
  assert!(
    value["publicKey"]["pubKeyCredParams"]
      == json!([{"type":"public-key", "alg":-7}])
  );
  value["challenge_id"].clone()
}

async fn finish_invalid(
  lab: &Arc<Lab>,
  tab: &str,
  id: &Value,
) -> Value {
  let (status, value) = send(
    lab,
    "/lab/finish",
    tab,
    HOST,
    ORIGIN,
    json!({"challenge_id":id, "credential":{}}),
  )
  .await;
  assert!(!status.is_success());
  value["error"].clone()
}

#[tokio::test]
async fn local_origin_host_and_tab_are_required() {
  let lab = laboratory(PORT).unwrap();
  let tab = URL_SAFE_NO_PAD.encode([1; 32]);
  for (host, origin, id) in [
    (HOST, "http://localhost:43210", tab.as_str()),
    ("other.test:43172", ORIGIN, tab.as_str()),
    (HOST, "null", tab.as_str()),
    (HOST, ORIGIN, "bad"),
  ] {
    let (status, _) = send(
      &lab,
      "/lab/start",
      id,
      host,
      origin,
      json!({"action":"register"}),
    )
    .await;
    assert_eq!(status, Status::FORBIDDEN);
  }
  assert!(lab.tabs.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_late_or_foreign_reply_cannot_consume_a_new_attempt()
{
  let lab = laboratory(PORT).unwrap();
  let tab = URL_SAFE_NO_PAD.encode([2; 32]);
  let other = URL_SAFE_NO_PAD.encode([3; 32]);
  let old = start(&lab, &tab).await;
  let next = start(&lab, &tab).await;
  assert!(old != next);
  assert_eq!(finish_invalid(&lab, &tab, &old).await, "expired");
  assert!(
    finish_invalid(&lab, &other, &next).await == "expired"
  );
  assert!(finish_invalid(&lab, &tab, &next).await == "format");
  assert!(finish_invalid(&lab, &tab, &next).await == "expired");
}

#[tokio::test]
async fn expired_or_cleared_tabs_cannot_finish() {
  let lab = laboratory(PORT).unwrap();
  let tab = URL_SAFE_NO_PAD.encode([4; 32]);
  let id = start(&lab, &tab).await;
  lab
    .tabs
    .lock()
    .unwrap()
    .get_mut(&tab)
    .unwrap()
    .pending
    .as_mut()
    .unwrap()
    .expires = Instant::now();
  assert!(finish_invalid(&lab, &tab, &id).await == "expired");
  let id = start(&lab, &tab).await;
  lab.tabs.lock().unwrap().get_mut(&tab).unwrap().expires =
    Instant::now();
  assert!(finish_invalid(&lab, &tab, &id).await == "expired");
  let id = start(&lab, &tab).await;
  let (status, _) = send(
    &lab,
    "/lab/start",
    &tab,
    HOST,
    ORIGIN,
    json!({"action":"clear"}),
  )
  .await;
  assert_eq!(status, Status::OK);
  assert!(finish_invalid(&lab, &tab, &id).await == "expired");
  assert!(lab.tabs.lock().unwrap().is_empty());
}
