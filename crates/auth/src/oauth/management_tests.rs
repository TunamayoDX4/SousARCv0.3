use super::*;
use axum::http::request::Builder;
use grants::{
  GRANT_PREFIX, Grant, OWNER_PREFIX, expiry_key, grant_key,
};

const LIST: &str = "/oauth-grants";

async fn manage(
  f: &BrowserTest,
  req: Builder,
  cookie: Option<&str>,
) -> (StatusCode, Value) {
  let req = match cookie {
    Some(c) => req
      .header(header::COOKIE, format!("{SESSION_COOKIE}={c}")),
    None => req,
  };
  let response = f
    .auth
    .router()
    .oneshot(req.body(Body::empty()).unwrap())
    .await
    .unwrap();
  assert_eq!(
    response.headers()[header::CACHE_CONTROL],
    "no-store"
  );
  let status = response.status();
  let bytes =
    to_bytes(response.into_body(), 32 * 1024).await.unwrap();
  (
    status,
    if bytes.is_empty() {
      Value::Null
    } else {
      serde_json::from_slice(&bytes).unwrap()
    },
  )
}

fn disconnect(path: &str) -> Builder {
  Request::delete(path)
    .header(header::ORIGIN, ORIGIN)
    .header("x-sousarc-csrf", "1")
}

async fn list(f: &BrowserTest, cookie: &str) -> Value {
  let (status, body) =
    manage(f, Request::get(LIST), Some(cookie)).await;
  assert_eq!(status, 200);
  body["grants"].clone()
}

#[tokio::test]
async fn owner_can_reach_every_connection_across_pages() {
  let f = BrowserTest::new().await;
  for _ in 0..26 {
    f.issue().await;
  }
  let (status, first) =
    manage(&f, Request::get(LIST), Some(&f.cookie)).await;
  assert_eq!(status, 200);
  let first_rows = first["grants"].as_array().unwrap();
  assert_eq!(first_rows.len(), 25);
  let cursor = first["next_cursor"].as_str().unwrap();
  let (status, second) = manage(
    &f,
    Request::get(format!("{LIST}?cursor={cursor}")),
    Some(&f.cookie),
  )
  .await;
  assert_eq!(status, 200);
  let tail = second["grants"].as_array().unwrap();
  assert_eq!(tail.len(), 1);
  assert!(!first_rows.iter().any(|r| r["id"] == tail[0]["id"]));
  assert!(second["next_cursor"].is_null());
}

#[tokio::test]
async fn owner_disconnect_requires_a_live_session_origin_and_csrf()
 {
  let f = BrowserTest::new().await;
  let pair = f.issue().await;
  let id = list(&f, &f.cookie).await[0]["id"]
    .as_str()
    .unwrap()
    .to_owned();
  let path = format!("{LIST}/{id}");
  assert_eq!(manage(&f, Request::get(LIST), None).await.0, 401);
  assert_eq!(manage(&f, disconnect(&path), None).await.0, 401);
  for req in [
    Request::delete(&path).header(header::ORIGIN, ORIGIN),
    Request::delete(&path).header("x-sousarc-csrf", "1"),
    disconnect(&path)
      .header(header::ORIGIN, "https://another.example"),
  ] {
    assert_eq!(manage(&f, req, Some(&f.cookie)).await.0, 403);
  }
  let other = token::<32>().unwrap();
  let mut batch = Batch::default();
  let account =
    load::<Account>(&f.auth.0.store, account_key("test"))
      .await
      .unwrap()
      .unwrap();
  let mut stranger = account.value.clone();
  stranger.user.id = "other".into();
  stranger.user.key = Uuid::now_v7().to_string();
  insert(&mut batch, account_key("other"), &stranger).unwrap();
  insert(
    &mut batch,
    session_key(&hash(&other)),
    &Session {
      id: "other".into(),
      generation: 1,
      expires: now() + 3600,
    },
  )
  .unwrap();
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert_eq!(list(&f, &other).await, json!([]));
  assert_eq!(
    manage(&f, disconnect(&path), Some(&other)).await.0,
    404
  );
  for id in ["invalid", "%2F", &id.to_uppercase()] {
    assert_eq!(
      manage(
        &f,
        disconnect(&format!("{LIST}/{id}")),
        Some(&f.cookie)
      )
      .await
      .0,
      404
    );
  }
  let h = bearer(pair["access_token"].as_str().unwrap());
  assert!(f.auth.oauth_access(&h, REST).await.is_ok());

  let mut batch = Batch::default();
  let mut recovered = account.value.clone();
  recovered.generation += 1;
  account.replace(&mut batch, &recovered).unwrap();
  let new_session = token::<32>().unwrap();
  insert(
    &mut batch,
    session_key(&hash(&new_session)),
    &Session {
      id: "test".into(),
      generation: recovered.generation,
      expires: now() + 3600,
    },
  )
  .unwrap();
  assert!(f.auth.0.store.commit(batch).await.unwrap());
  assert_eq!(
    manage(&f, disconnect(&path), Some(&f.cookie)).await.0,
    401
  );
  assert_eq!(list(&f, &new_session).await, json!([]));
  assert_eq!(
    manage(&f, disconnect(&path), Some(&new_session))
      .await
      .0,
    404
  );
}

#[tokio::test]
async fn owner_list_and_disconnect_follow_the_grant_family_through_rotation()
 {
  let f = BrowserTest::new().await;
  assert_eq!(list(&f, &f.cookie).await, json!([]));
  let pair = f.issue().await;
  let grants = list(&f, &f.cookie).await;
  let summary = &grants[0];
  assert_eq!(grants.as_array().unwrap().len(), 1);
  let id = summary["id"].as_str().unwrap();
  let grant = load::<Grant>(&f.auth.0.store, grant_key(id))
    .await
    .unwrap()
    .unwrap();
  assert_eq!(
    summary,
    &json!({
      "id":id, "client_id":CLIENT, "target":{"kind":"book","key":BOOK}, "resource":RESOURCE,
      "read":true, "write":true, "expires_at":grant.expires,
    })
  );
  let mut scope =
    refresh(pair["refresh_token"].as_str().unwrap());
  scope.push(("scope", "documents:read"));
  let (status, next) = f.exchange(&scope).await;
  assert_eq!(status, 200);
  assert_eq!(
    list(&f, &f.second_cookie).await[0]["write"],
    false
  );
  let guard = f
    .auth
    .oauth_access(
      &bearer(next["access_token"].as_str().unwrap()),
      REST,
    )
    .await
    .unwrap();
  let independent = f.issue().await;
  let path = format!("{LIST}/{id}");
  let rotate = refresh(next["refresh_token"].as_str().unwrap());
  let (removed, rotated) = tokio::join!(
    manage(&f, disconnect(&path), Some(&f.second_cookie)),
    f.exchange(&rotate)
  );
  assert_eq!(removed, (StatusCode::NO_CONTENT, Value::Null));
  if rotated.0 == 200 {
    assert!(
      f.auth
        .oauth_access(
          &bearer(rotated.1["access_token"].as_str().unwrap()),
          REST
        )
        .await
        .is_err()
    );
    assert_eq!(
      f.exchange(&refresh(
        rotated.1["refresh_token"].as_str().unwrap()
      ))
      .await
      .1["error"],
      "invalid_grant"
    );
  } else {
    assert_eq!(rotated.1["error"], "invalid_grant");
  }
  assert_eq!(
    f.exchange(&rotate).await.1["error"],
    "invalid_grant"
  );
  assert!(
    !f.auth
      .0
      .store
      .commit(Batch {
        checks: guard.checks,
        writes: vec![]
      })
      .await
      .unwrap()
  );
  assert!(
    f.auth
      .0
      .store
      .get(&expiry_key(&grant_key(id), grant.expires))
      .await
      .unwrap()
      .is_none()
  );
  assert_eq!(
    manage(&f, disconnect(&path), Some(&f.cookie)).await.0,
    404
  );
  assert!(
    f.auth
      .oauth_access(
        &bearer(independent["access_token"].as_str().unwrap()),
        REST
      )
      .await
      .is_ok()
  );
  let remaining = list(&f, &f.cookie).await;
  assert_eq!(remaining.as_array().unwrap().len(), 1);
  assert_ne!(remaining[0]["id"], id);
}

#[tokio::test]
async fn existing_unindexed_grants_get_their_effective_expiry_and_are_pruned()
 {
  let f = BrowserTest::new().await;
  f.issue().await;
  let store = &f.auth.0.store;
  let (key, raw) =
    store.scan(GRANT_PREFIX).await.unwrap().pop().unwrap();
  let mut legacy: Grant = serde_json::from_slice(&raw).unwrap();
  legacy.refresh_hash = None;
  legacy.family_hash = None;
  let id = key.strip_prefix(GRANT_PREFIX).unwrap();
  let expired_id = Uuid::now_v7().to_string();
  let expired_key = grant_key(&expired_id);
  let mut expired = legacy.clone();
  expired.access_expires = now();
  let mut batch = Batch::default();
  for (owner_key, _) in store.scan(OWNER_PREFIX).await.unwrap()
  {
    batch.writes.push((owner_key, None));
  }
  for (key, row) in [(&key, &legacy), (&expired_key, &expired)]
  {
    batch.writes.push((
      key.clone(),
      Some(serde_json::to_vec(row).unwrap()),
    ));
    batch
      .writes
      .push((expiry_key(key, row.expires), Some(Vec::new())));
  }
  assert!(store.commit(batch).await.unwrap());
  let grants = list(&f, &f.cookie).await;
  assert_eq!(grants.as_array().unwrap().len(), 1);
  assert_eq!(grants[0]["id"], id);
  assert_eq!(grants[0]["expires_at"], legacy.access_expires);
  tokens::prune(&f.auth).await.unwrap();
  assert!(store.get(&expired_key).await.unwrap().is_none());
  assert!(
    store
      .get(&expiry_key(&expired_key, expired.expires))
      .await
      .unwrap()
      .is_none()
  );
  assert_eq!(store.scan(OWNER_PREFIX).await.unwrap().len(), 1);
  assert_eq!(
    manage(
      &f,
      disconnect(&format!("{LIST}/{id}")),
      Some(&f.cookie)
    )
    .await
    .0,
    204
  );
  assert!(store.scan(OWNER_PREFIX).await.unwrap().is_empty());
}
