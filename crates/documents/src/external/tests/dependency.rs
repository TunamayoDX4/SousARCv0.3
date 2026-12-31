use super::*;
use sousarc_ssdf::resolution::MAX_BYTES as BUDGET;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

async fn path(
  app: &Router,
  access: &ExternalAccess,
  entry: &Entry,
) -> String {
  let base = format!("/documents/{}", entry.key);
  let version: DocumentVersion = read_json(
    request(
      app,
      Some(access),
      &format!("{base}/version"),
      None,
    )
    .await,
  )
  .await;
  format!(
    "{base}/dependency?version={}&bytes=",
    version.version
  )
}

#[tokio::test]
async fn dependency_charges_json_and_expansion_before_sending_any_body()
 {
  let f = Fixture::new().await;
  let gate = BodyGate::new(&f);
  gate.armed.store(false, Ordering::SeqCst);
  let app = external_read_router(gate.clone(), BUDGET, None);
  let access = f.grant(TargetKind::Workshop);
  // Control characters require more bytes in JSON than in named MessagePack.
  let doc = body(
    &f.page,
    &format!(
      "{}{}",
      "x".repeat(9 * 1024 * 1024),
      "\t".repeat(128)
    ),
  );
  let stored = sousarc_ssdf::pack(&doc).unwrap();
  assert!(stored.len() < 1024 * 1024);
  let mut batch = Batch::default();
  batch.writes.push((gate.body_key.clone(), Some(stored)));
  advance(&mut batch, f.ns());
  assert!(f.store.commit(batch).await.unwrap());
  let base = path(&app, &access, &f.page).await;
  let read = |limit: usize| {
    let path = format!("{base}{limit}");
    let app = &app;
    let access = &access;
    async move { request(app, Some(access), &path, None).await }
  };
  assert_eq!(
    read(BUDGET + 1).await.status(),
    StatusCode::BAD_REQUEST
  );
  assert_eq!(
    read(1).await.status(),
    StatusCode::PAYLOAD_TOO_LARGE
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 0);
  let expected =
    serde_json::to_vec(&(&f.page.title, &doc)).unwrap();
  let cost = expected.len() - 3;
  let reply = read(cost).await;
  assert_eq!(reply.status(), StatusCode::OK);
  let bytes =
    to_bytes(reply.into_body(), cost + 3).await.unwrap();
  assert!(bytes.as_ref() == expected);
  let remaining = BUDGET - cost;
  for limit in [remaining, cost - 1] {
    let response = read(limit).await;
    assert_eq!(
      response.status(),
      StatusCode::PAYLOAD_TOO_LARGE
    );
    let error =
      to_bytes(response.into_body(), 128).await.unwrap();
    assert!(
      error.as_ref() == br#"{"error":"payload_too_large"}"#
    );
  }
  assert_eq!(gate.reads.load(Ordering::SeqCst), 3);

  let empty = path(&app, &access, &f.peer).await;
  let title = serde_json::to_vec(&f.peer.title).unwrap().len();
  let response = request(
    &app,
    Some(&access),
    &format!("{empty}{title}"),
    None,
  )
  .await;
  let view: Value = read_json(response).await;
  assert_eq!(view, json!([f.peer.title, null]));
}

#[tokio::test]
async fn dependency_checks_scope_and_does_not_refetch_after_drift()
 {
  let f = Fixture::new().await;
  let gate = BodyGate::new(&f);
  let app = external_read_router(gate.clone(), MAX_BYTES, None);
  let access = f.grant(TargetKind::Book);
  let base = path(&app, &access, &f.page).await;
  let outside = format!(
    "/documents/{}/dependency?version=unknown&bytes=1",
    f.outside.key
  );
  assert_eq!(
    request(&app, Some(&access), &outside, None)
      .await
      .status(),
    StatusCode::NOT_FOUND
  );
  let response = tokio::spawn(async move {
    request(
      &app,
      Some(&access),
      &format!("{base}{MAX_BYTES}"),
      None,
    )
    .await
  });
  gate.wait_for_read().await;
  let mut changes = Batch::default();
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());
  gate.release.notify_one();
  assert_eq!(
    response.await.unwrap().status(),
    StatusCode::CONFLICT
  );
  assert_eq!(gate.reads.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn corrupt_dependency_is_an_internal_failure() {
  let f = Fixture::new().await;
  let app = f.app();
  let access = f.grant(TargetKind::Book);
  let mut changes = Batch::default();
  changes.writes.push((
    f.ns().body(id(&f.page)),
    Some(b"invalid zstd".to_vec()),
  ));
  advance(&mut changes, f.ns());
  assert!(f.store.commit(changes).await.unwrap());
  let base = path(&app, &access, &f.page).await;
  assert_eq!(
    request(
      &app,
      Some(&access),
      &format!("{base}{MAX_BYTES}"),
      None
    )
    .await
    .status(),
    StatusCode::INTERNAL_SERVER_ERROR
  );
}
