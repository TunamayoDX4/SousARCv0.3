use super::*;
use crate::crypto::token;
use sousarc_model::external::{
  ExternalAccess, GrantTarget, TargetKind,
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const MANAGEMENT: &str = "/api-tokens";
const REST: &str = "/api/v1/external";
const MCP: &str = "/api/v1/mcp";
const BOOK: &str = "01a1cdde-1b0b-7a36-8d65-29143df2e2f1";

async fn login(auth: &Auth, id: &str) -> (User, Client) {
  let user = User {
    id: id.into(),
    key: Uuid::now_v7().to_string(),
    display_name: id.into(),
  };
  let account = Account {
    user: user.clone(),
    email: None,
    generation: 1,
    credentials: vec![],
    recovery: vec![],
  };
  let cookie = token::<32>().unwrap();
  let session = Session {
    id: id.into(),
    generation: 1,
    expires: now() + 3600,
  };
  let mut batch = Batch::default();
  records::insert(&mut batch, account_key(id), &account)
    .unwrap();
  records::insert(
    &mut batch,
    session_key(&hash(&cookie)),
    &session,
  )
  .unwrap();
  assert!(auth.0.store.commit(batch).await.unwrap());
  let client = Client {
    app: auth.router(),
    pre: None,
    session: Some(cookie),
  };
  (user, client)
}

fn bearer(value: &str) -> HeaderMap {
  let mut headers = HeaderMap::new();
  headers.insert(
    header::AUTHORIZATION,
    format!("Bearer {value}").parse().unwrap(),
  );
  headers
}

fn browser(client: &Client) -> HeaderMap {
  let mut headers = HeaderMap::new();
  headers.insert(
    header::COOKIE,
    format!(
      "{SESSION_COOKIE}={}",
      client.session.as_ref().unwrap()
    )
    .parse()
    .unwrap(),
  );
  headers.insert(header::ORIGIN, ORIGIN.parse().unwrap());
  headers.insert("x-sousarc-csrf", "1".parse().unwrap());
  headers
}

fn create(name: &str) -> Value {
  json!({
    "name": name,
    "target": {"kind": "book", "key": BOOK},
    "read": true,
    "write": false,
  })
}

async fn guard_passes(
  auth: &Auth,
  access: &ExternalAccess,
) -> bool {
  auth
    .0
    .store
    .commit_before(
      Batch {
        checks: access.checks.clone(),
        ..Default::default()
      },
      Some(access.expires_at),
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn personal_token_is_private_and_revocable() {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, reader) = login(&auth, "reader").await;
  let (_, stranger) = login(&auth, "stranger").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  let issued = reader.post(MANAGEMENT, create("c")).await;
  issued.expect(201);
  let token = issued.field("token");
  let id = issued.field("id");
  assert!(token.starts_with("sarc_pat_"));
  let expires = issued.json["expires_at"].as_u64().unwrap();
  let listed = reader.call(MANAGEMENT, None).await;
  listed.expect(200);
  let created =
    listed.json["tokens"][0]["created_at"].as_u64().unwrap();
  assert!(expires - created == 30 * 24 * 60 * 60);
  assert!(
    listed.json
      == json!({"tokens": [{
        "id": id, "name": "c",
        "target": {"kind": "book", "key": BOOK},
        "read": true, "write": false, "sessions": false, "images": false, "batch_export": false,
        "created_at": created, "expires_at": expires
      }]})
  );
  for (key, value) in store.scan("auth/").await.unwrap() {
    assert!(!key.contains(token));
    assert!(!String::from_utf8_lossy(&value).contains(token));
  }

  let headers = bearer(token);
  let access =
    auth.personal_access(&headers, REST).await.unwrap();
  assert!(access.user == user);
  assert!(access.grant_id == id);
  assert!(
    access.target
      == Some(GrantTarget {
        kind: TargetKind::Book,
        key: BOOK.into()
      })
  );
  assert!(access.read && !access.write && !access.images);
  assert!(access.session_name.is_none());
  assert!(access.public_origin == ORIGIN);
  assert!(access.expires_at == expires);
  assert!(guard_passes(&auth, &access).await);
  assert!(auth.personal_access(&headers, MCP).await.is_ok());
  let revoke = format!("{MANAGEMENT}/{id}");
  let mut other_request =
    Request::delete(&revoke).body(Body::empty()).unwrap();
  *other_request.headers_mut() = browser(&stranger);
  stranger
    .send(other_request)
    .await
    .error(404, "not_found");
  assert!(
    stranger.call(MANAGEMENT, None).await.json
      == json!({"tokens":[]})
  );
  stranger
    .post(MANAGEMENT, create("hidden"))
    .await
    .error(404, "not_found");
  let mut req = Request::builder()
    .method("DELETE")
    .uri(&revoke)
    .body(Body::empty())
    .unwrap();
  *req.headers_mut() = browser(&reader);
  let result = auth.router().oneshot(req).await.unwrap();
  assert_eq!(result.status(), StatusCode::NO_CONTENT);
  assert!(
    result.headers()[header::CACHE_CONTROL] == "no-store"
  );
  assert!(
    reader.call(MANAGEMENT, None).await.json
      == json!({"tokens":[]})
  );
  assert_eq!(
    auth.personal_access(&headers, REST).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(!guard_passes(&auth, &access).await);
  for prefix in
    ["auth/personal/grants/", "auth/personal/bearer/"]
  {
    assert!(store.scan(prefix).await.unwrap().is_empty());
  }
}

fn persisted_token(
  batch: &mut Batch,
  prefix: &str,
  index: u16,
  owner: &str,
  generation: u64,
) -> String {
  let id = format!("00000000-0001-7000-8000-{index:012x}");
  records::insert(batch, format!("{prefix}{id}"), &json!({
    "info": {
      "id": id, "name": format!("token-{index}"), "target": {"kind": "book", "key": BOOK},
      "read": true, "write": false, "created_at": 1, "expires_at": 2
    },
    "user_key": owner, "generation": generation, "digest": format!("digest-{index}")
  })).unwrap();
  id
}

fn list_after(page: &Reply) -> String {
  format!("{MANAGEMENT}?cursor={}", page.field("next_cursor"))
}

#[tokio::test]
async fn personal_token_pages_are_bounded_through_old_generations()
 {
  let directory = tempfile::tempdir().unwrap();
  let store =
    sousarc_fjall::open(&directory.path().join("store"))
      .unwrap();
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, reader) = login(&auth, "reader").await;
  let (stranger_user, stranger) =
    login(&auth, "reader-other").await;
  let mut batch = Batch::default();
  let prefix = "auth/personal/grants/reader/";
  let valid: Vec<_> = (1..=28)
    .rev()
    .map(|index| {
      persisted_token(&mut batch, prefix, index, &user.key, 1)
    })
    .collect();
  for index in 29..=128 {
    let (owner, generation) = if index % 2 == 0 {
      (&user.key, 0)
    } else {
      (&stranger_user.key, 1)
    };
    persisted_token(
      &mut batch, prefix, index, owner, generation,
    );
  }
  persisted_token(
    &mut batch,
    "auth/personal/grants/reader-other/",
    129,
    &stranger_user.key,
    1,
  );
  assert!(store.commit(batch).await.unwrap());

  let first = reader.call(MANAGEMENT, None).await;
  first.expect(200);
  assert!(first.json["tokens"] == json!([]));
  assert!(
    first.json == reader.call(MANAGEMENT, None).await.json
  );
  let next = list_after(&first);
  stranger
    .call(&next, None)
    .await
    .error(400, "invalid_request");
  for query in ["?cursor=", "?cursor=bad", "?cursor=a&cursor=b"]
  {
    reader
      .call(&format!("{MANAGEMENT}{query}"), None)
      .await
      .error(400, "invalid_request");
  }

  let second = reader.call(&next, None).await;
  second.expect(200);
  let third = reader.call(&list_after(&second), None).await;
  third.expect(200);
  assert_eq!(
    second.json["tokens"].as_array().unwrap().len(),
    25
  );
  assert_eq!(third.json["tokens"].as_array().unwrap().len(), 3);
  assert!(third.json.get("next_cursor").is_none());
  let ids = [&second, &third]
    .into_iter()
    .flat_map(|page| {
      page.json["tokens"].as_array().unwrap().iter().map(
        |row| {
          assert_eq!(row["expires_at"], 2);
          assert!(row["images"] == false);
          assert!(row.get("digest").is_none());
          row["id"].as_str().unwrap()
        },
      )
    })
    .collect::<Vec<_>>();
  assert!(ids == valid);
}

#[tokio::test]
async fn personal_token_cursor_survives_revoke_and_restarts_after_issuance()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, reader) = login(&auth, "reader").await;
  let (other, stranger) = login(&auth, "reader-other").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  sousarc_documents::seed_sprites_with_fresh_keys(
    &store,
    &other,
    8 << 20,
    true,
  )
  .await
  .unwrap();
  let mut batch = Batch::default();
  let ids: Vec<_> = (1..=26)
    .map(|index| {
      persisted_token(
        &mut batch,
        "auth/personal/grants/reader/",
        index,
        &user.key,
        1,
      )
    })
    .collect();
  assert!(store.commit(batch).await.unwrap());

  let first = reader.call(MANAGEMENT, None).await;
  first.expect(200);
  let next = list_after(&first);
  let revoke = format!("{MANAGEMENT}/{}", ids[1]);
  let mut request = Request::builder()
    .method("DELETE")
    .uri(revoke)
    .body(Body::empty())
    .unwrap();
  *request.headers_mut() = browser(&reader);
  assert_eq!(
    auth.router().oneshot(request).await.unwrap().status(),
    StatusCode::NO_CONTENT
  );
  let workshops = store
    .scan(&format!("documents/catalog/{}/workshop/", other.key))
    .await
    .unwrap();
  let other_workshop =
    workshops[0].0.rsplit('/').next().unwrap();
  let mut input = create("unrelated-issuance");
  input["target"] =
    json!({"kind":"workshop", "key":other_workshop});
  stranger.post(MANAGEMENT, input).await.expect(201);
  let second = reader.call(&next, None).await;
  second.expect(200);
  assert!(second.json["tokens"][0]["id"] == ids[0]);
  assert!(second.json.get("next_cursor").is_none());

  let issued =
    reader.post(MANAGEMENT, create("new-issuance")).await;
  issued.expect(201);
  reader
    .call(&next, None)
    .await
    .error(409, "stale_cursor");
  let restarted = reader.call(MANAGEMENT, None).await;
  restarted.expect(200);
  assert!(
    restarted.json["tokens"][0]["id"] == issued.field("id")
  );
}

#[tokio::test]
async fn personal_tokens_require_session_scope_and_live_account()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  let unauthenticated = Client {
    session: None,
    ..client.clone()
  };
  unauthenticated
    .call(MANAGEMENT, None)
    .await
    .error(401, "unauthenticated");
  unauthenticated
    .post(MANAGEMENT, create("reader"))
    .await
    .error(401, "unauthenticated");

  let mut input = create("reader");
  input["read"] = json!(false);
  client
    .post(MANAGEMENT, input.clone())
    .await
    .error(400, "invalid_request");
  input["write"] = json!(true);
  input["target"]["kind"] = json!("workshop");
  client
    .post(MANAGEMENT, input.clone())
    .await
    .error(404, "not_found");
  let workshops = store
    .scan(&format!("documents/catalog/{}/workshop/", user.key))
    .await
    .unwrap();
  let workshop = workshops[0].0.rsplit('/').next().unwrap();
  input["target"]["key"] = json!(workshop);
  let issued = client.post(MANAGEMENT, input).await;
  issued.expect(201);
  let headers = bearer(issued.field("token"));
  let access =
    auth.personal_access(&headers, MCP).await.unwrap();
  assert!(
    access.target
      == Some(GrantTarget {
        kind: TargetKind::Workshop,
        key: workshop.into()
      })
  );
  assert!(!access.read && access.write && !access.images);
  assert!(access.session_name.is_none());
  assert_eq!(
    auth
      .personal_access(&headers, "/api/v1/auth")
      .await
      .unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  for invalid in [
    browser(&client),
    bearer("sarc_mcp_invalid"),
    bearer("sarc_oauth_invalid"),
    bearer(issued.field("id")),
    {
      let mut duplicate = headers.clone();
      duplicate.append(
        header::AUTHORIZATION,
        headers[header::AUTHORIZATION].clone(),
      );
      duplicate
    },
  ] {
    assert_eq!(
      auth.personal_access(&invalid, REST).await.unwrap_err(),
      StatusCode::UNAUTHORIZED
    );
  }
  let mut account =
    load::<Account>(&store, account_key(&user.id))
      .await
      .unwrap()
      .unwrap()
      .value;
  account.generation += 1;
  assert!(
    store
      .commit(Batch {
        writes: vec![(
          account_key(&user.id),
          Some(serde_json::to_vec(&account).unwrap())
        )],
        ..Default::default()
      })
      .await
      .unwrap()
  );
  assert_eq!(
    auth.personal_access(&headers, MCP).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(!guard_passes(&auth, &access).await);
  client
    .call(MANAGEMENT, None)
    .await
    .error(401, "unauthenticated");
}

#[tokio::test]
async fn browsing_pat_requires_read_and_an_unreserved_name() {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();

  for name in [
    "",
    " client",
    "client ",
    "two words",
    "閲覧",
    "a:b",
    "a/b",
    "a%b",
    &"a".repeat(81),
  ] {
    client
      .post(MANAGEMENT, create(name))
      .await
      .error(400, "invalid_request");
  }

  let mut input = create("writer");
  input["read"] = json!(false);
  input["write"] = json!(true);
  input["sessions"] = json!(true);
  client
    .post(MANAGEMENT, input)
    .await
    .error(400, "invalid_request");

  let name = "Az09-._~".repeat(10);
  let mut input = create(&name);
  input["sessions"] = json!(true);
  let reply = client.post(MANAGEMENT, input).await;
  reply.expect(201);
  let id = reply.field("id");
  let headers = bearer(reply.field("token"));
  for resource in [REST, MCP] {
    let access =
      auth.personal_access(&headers, resource).await.unwrap();
    assert!(access.grant_id == id);
    assert!(
      access.session_name.as_deref() == Some(name.as_str())
    );
    assert!(guard_passes(&auth, &access).await);
  }
  let list = client.call(MANAGEMENT, None).await;
  assert!(list.json["tokens"][0]["name"] == name);
  assert!(list.json["tokens"][0]["sessions"] == true);
  let details = client
    .call(&format!("/integrations/pat/{id}"), None)
    .await;
  assert!(details.json["sessions"] == true);
  let integrations = client.call("/integrations", None).await;
  assert!(integrations.json["items"][0] == details.json);
}

#[tokio::test]
async fn personal_token_issuance_checks_expiry_at_commit() {
  use std::time::{SystemTime, UNIX_EPOCH};

  let store = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(
    &auth.0.store,
    &user,
    8 << 20,
  )
  .await
  .unwrap();
  let expires = now() + 2;
  let key =
    session_key(&hash(client.session.as_ref().unwrap()));
  let session = Session {
    id: user.id,
    generation: 1,
    expires,
  };
  store
    .rows
    .lock()
    .await
    .insert(key, serde_json::to_vec(&session).unwrap());
  let writer = store.writer.lock().await;
  let issue = client.post(MANAGEMENT, create("queued"));
  tokio::pin!(issue);
  let remaining = (UNIX_EPOCH + Duration::from_secs(expires))
    .duration_since(SystemTime::now())
    .unwrap();
  tokio::select! {
    biased;
    _ = &mut issue => panic!("issuance completed with writer held"),
    () = tokio::time::sleep(remaining) => {}
  }
  drop(writer);
  issue.await.error(401, "unauthenticated");
  assert!(
    store.scan("auth/personal/").await.unwrap().is_empty()
  );
}

#[tokio::test]
async fn personal_token_outlives_browser_and_database_restart_until_expiry()
 {
  let dir = tempfile::tempdir().unwrap();
  let path = dir.path().join("authority");
  let headers = {
    let store = sousarc_fjall::open(&path).unwrap();
    let auth = Auth::unmeasured_for_test(
      store.clone(),
      config_without_smtp(),
    )
    .unwrap();
    let (user, client) = login(&auth, "reader").await;
    sousarc_documents::seed_sprites(&store, &user, 8 << 20)
      .await
      .unwrap();
    let issued =
      client.post(MANAGEMENT, create("persistent")).await;
    issued.expect(201);
    let id = issued.field("id");
    let grant_key =
      format!("auth/personal/grants/{}/{id}", user.id);
    let raw = store.get(&grant_key).await.unwrap().unwrap();
    let mut legacy: Value =
      serde_json::from_slice(&raw).unwrap();
    legacy["info"]["name"] = json!("旧トークン");
    legacy["info"]
      .as_object_mut()
      .unwrap()
      .remove("sessions");
    legacy["info"].as_object_mut().unwrap().remove("images");
    assert!(
      store
        .commit(Batch {
          checks: vec![(grant_key.clone(), Some(raw))],
          writes: vec![(
            grant_key,
            Some(serde_json::to_vec(&legacy).unwrap())
          )],
        })
        .await
        .unwrap()
    );
    client.post("/logout", json!({})).await.expect(200);
    bearer(issued.field("token"))
  };
  let store = sousarc_fjall::open(&path).unwrap();
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let access =
    auth.personal_access(&headers, REST).await.unwrap();
  assert!(access.session_name.is_none());
  assert!(!access.images);
  assert!(guard_passes(&auth, &access).await);

  // Advance the persisted deadline to the present.
  let key =
    format!("auth/personal/grants/reader/{}", access.grant_id);
  let original = store.get(&key).await.unwrap().unwrap();
  let mut grant: Value =
    serde_json::from_slice(&original).unwrap();
  grant["info"]["expires_at"] = json!(now());
  assert!(
    store
      .commit(Batch {
        checks: vec![(key.clone(), Some(original))],
        writes: vec![(
          key,
          Some(serde_json::to_vec(&grant).unwrap())
        )],
      })
      .await
      .unwrap()
  );
  assert_eq!(
    auth.personal_access(&headers, REST).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(!guard_passes(&auth, &access).await);
}

#[tokio::test]
async fn external_session_requires_csrf_and_is_revoked_on_logout()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  let headers = browser(&client);
  let access = auth.external_session(&headers).await.unwrap();
  assert!(access.user == user);
  assert!(access.target.is_none());
  assert!(access.read && !access.write && !access.images);
  assert!(access.session_name.is_none());
  assert!(guard_passes(&auth, &access).await);
  for header in ["origin", "x-sousarc-csrf"] {
    let mut invalid = headers.clone();
    invalid.remove(header);
    assert_eq!(
      auth.external_session(&invalid).await.unwrap_err(),
      StatusCode::FORBIDDEN
    );
    for (method, path) in
      [("POST", MANAGEMENT), ("DELETE", "/api-tokens/id")]
    {
      let mut req = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
      *req.headers_mut() = invalid.clone();
      client.send(req).await.error(403, "forbidden");
    }
  }
  let mut cross_origin = headers.clone();
  cross_origin.insert(
    header::ORIGIN,
    "https://example.com".parse().unwrap(),
  );
  assert_eq!(
    auth.external_session(&cross_origin).await.unwrap_err(),
    StatusCode::FORBIDDEN
  );
  client.post("/logout", json!({})).await.expect(200);
  assert_eq!(
    auth.external_session(&headers).await.unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(!guard_passes(&auth, &access).await);
}

#[tokio::test]
async fn integration_selection_and_all_revoke_span_pages_and_preserve_document_guards()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (owner, reader) = login(&auth, "reader").await;
  let (_, stranger) = login(&auth, "stranger").await;
  sousarc_documents::seed_sprites(&store, &owner, 8 << 20)
    .await
    .unwrap();

  let mut issued = Vec::new();
  for i in 0..27 {
    let reply = reader
      .post(MANAGEMENT, create(&format!("client-{i}")))
      .await;
    reply.expect(201);
    issued.push(reply);
  }
  let list = "/integrations";
  let revoke = "/integrations/revoke";
  let first = reader.call(list, None).await;
  assert_eq!(first.json["total"], 27);
  assert_eq!(first.json["items"].as_array().unwrap().len(), 25);
  let next =
    format!("{list}?cursor={}", first.field("next_cursor"));
  let last = reader.call(&next, None).await;
  assert!(last.json["revision"] == first.json["revision"]);
  assert_eq!(last.json["items"].as_array().unwrap().len(), 2);
  assert!(last.json["next_cursor"].is_null());
  let head = &first.json["items"][0];
  let tail = &last.json["items"][1];
  for row in [head, tail] {
    let path =
      format!("{list}/pat/{}", row["id"].as_str().unwrap());
    assert!(&reader.call(&path, None).await.json == row);
    stranger.call(&path, None).await.error(404, "not_found");
  }
  let refs = json!({"items": [
    {"kind":"pat","id":head["id"]}, {"kind":"pat","id":tail["id"]}
  ]});
  let invalid = json!({"items": [
    {"kind":"pat","id":head["id"]}, {"kind":"oauth","id":tail["id"]}
  ]});
  reader
    .post(revoke, invalid)
    .await
    .error(404, "not_found");
  stranger
    .post(revoke, refs.clone())
    .await
    .error(404, "not_found");
  for (origin, csrf) in
    [(ORIGIN, "0"), ("https://other.example", "1")]
  {
    let request = Request::post(revoke)
      .header(header::CONTENT_TYPE, "application/json")
      .header(
        header::COOKIE,
        format!(
          "{SESSION_COOKIE}={}",
          reader.session.as_ref().unwrap()
        ),
      )
      .header(header::ORIGIN, origin)
      .header("x-sousarc-csrf", csrf)
      .body(Body::from(refs.to_string()))
      .unwrap();
    reader.send(request).await.error(403, "forbidden");
  }
  let guard = auth
    .personal_access(&bearer(issued[0].field("token")), REST)
    .await
    .unwrap();
  assert!(
    reader.post(revoke, refs).await.json
      == json!({"revoked":2})
  );
  assert!(!guard_passes(&auth, &guard).await);
  reader
    .call(&next, None)
    .await
    .error(409, "stale_cursor");
  reader
    .post(
      revoke,
      json!({"all":true,"revision":first.field("revision")}),
    )
    .await
    .error(409, "stale_cursor");
  let remaining = reader.call(list, None).await;
  assert_eq!(remaining.json["total"], 25);
  for name in ["additional", "one-more"] {
    reader.post(MANAGEMENT, create(name)).await.expect(201);
  }
  reader.post(revoke, json!({"all":true,"revision":remaining.field("revision")})).await.error(409, "stale_cursor");
  let fresh = reader.call(list, None).await;
  assert_eq!(fresh.json["total"], 27);
  assert!(
    reader
      .post(
        revoke,
        json!({"all":true,"revision":fresh.field("revision")})
      )
      .await
      .json
      == json!({"revoked":27})
  );
  assert_eq!(reader.call(list, None).await.json["total"], 0);
  assert!(
    reader.call(MANAGEMENT, None).await.json["tokens"]
      == json!([])
  );
  for credential in issued {
    assert!(
      auth
        .personal_access(
          &bearer(credential.field("token")),
          MCP
        )
        .await
        .is_err()
    );
  }
}

#[tokio::test]
async fn integration_pat_migration_and_reissue_preserve_live_and_expired_originals()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (owner, reader) = login(&auth, "reader").await;
  let (_, stranger) = login(&auth, "stranger").await;
  sousarc_documents::seed_sprites(&store, &owner, 8 << 20)
    .await
    .unwrap();

  let mut batch = Batch::default();
  let expired = persisted_token(
    &mut batch,
    "auth/personal/grants/reader/",
    1,
    &owner.key,
    1,
  );
  assert!(store.commit(batch).await.unwrap());
  let mut original = create("original");
  original["sessions"] = json!(true);
  let old = reader.post(MANAGEMENT, original).await;
  old.expect(201);
  let live_owner_key = crate::integrations::record_key(
    &owner.key,
    1,
    crate::integrations::Kind::Pat,
    old.field("id"),
  );
  assert!(
    store
      .commit(Batch {
        writes: vec![(live_owner_key, None)],
        ..Default::default()
      })
      .await
      .unwrap()
  );
  let (a, b) = tokio::join!(
    reader.call("/integrations", None),
    reader.call("/integrations", None)
  );
  assert!(a.json == b.json);
  assert_eq!(a.json["total"], 1);
  assert!(a.json["items"][0]["sessions"] == true);
  let detail = format!("/integrations/pat/{expired}");
  let expired_detail = reader.call(&detail, None).await;
  assert_eq!(expired_detail.json["expires_at"], 2);
  assert!(expired_detail.json["sessions"] == false);
  stranger
    .call(&detail, None)
    .await
    .error(404, "not_found");
  let mut invalid_name = create(" original ");
  invalid_name["replaces_id"] = json!(old.field("id"));
  reader
    .post(MANAGEMENT, invalid_name)
    .await
    .error(400, "invalid_request");
  for (previous, sessions) in
    [(expired.as_str(), true), (old.field("id"), false)]
  {
    let mut input = create("replacement");
    input["replaces_id"] = json!(previous);
    if sessions {
      input["sessions"] = json!(true);
    }
    let replacement = reader.post(MANAGEMENT, input).await;
    replacement.expect(201);
    let id = replacement.field("id");
    let detail = reader
      .call(&format!("/integrations/pat/{id}"), None)
      .await;
    assert!(detail.json["replaces_id"] == previous);
    assert!(detail.json["sessions"] == sessions);
    let list = reader.call(MANAGEMENT, None).await;
    assert!(list.json["tokens"][0]["replaces_id"] == previous);
    assert!(list.json["tokens"][0]["sessions"] == sessions);
    let access = auth
      .personal_access(
        &bearer(replacement.field("token")),
        REST,
      )
      .await
      .unwrap();
    assert!(access.grant_id == id);
    assert!(
      access.session_name.as_deref()
        == sessions.then_some("replacement")
    );
  }
  let old_headers = bearer(old.field("token"));
  let old_access =
    auth.personal_access(&old_headers, REST).await.unwrap();
  assert!(
    old_access.session_name.as_deref() == Some("original")
  );
  let mut missing = create("invalid-replacement");
  missing["replaces_id"] = json!(Uuid::now_v7());
  reader
    .post(MANAGEMENT, missing)
    .await
    .error(404, "not_found");
  assert_eq!(
    reader.call("/integrations", None).await.json["total"],
    3
  );
  assert_eq!(
    store
      .scan("auth/integrations/owner/")
      .await
      .unwrap()
      .len(),
    4
  );
  reader
    .post("/integrations/revoke", json!({ "items": [{"kind":"pat", "id":old.field("id")}] }))
    .await
    .expect(200);
  assert_eq!(
    auth
      .personal_access(&old_headers, REST)
      .await
      .unwrap_err(),
    StatusCode::UNAUTHORIZED
  );
  assert!(!guard_passes(&auth, &old_access).await);
}

#[tokio::test]
async fn integration_all_rolls_back_when_one_member_expires_waiting_for_the_writer()
 {
  use std::time::{SystemTime, UNIX_EPOCH};

  let store = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(
    &auth.0.store,
    &user,
    8 << 20,
  )
  .await
  .unwrap();
  let live =
    client.post(MANAGEMENT, create("still-live")).await;
  live.expect(201);
  let mut batch = Batch::default();
  let prefix = "auth/personal/grants/reader/";
  let deadline = now() + 2;
  let id = persisted_token(&mut batch, prefix, 1, &user.key, 1);
  let raw = batch.writes[0].1.as_ref().unwrap();
  let mut legacy: Value = serde_json::from_slice(raw).unwrap();
  legacy["info"]["expires_at"] = json!(deadline);
  batch.writes[0].1 =
    Some(serde_json::to_vec(&legacy).unwrap());
  assert!(store.commit(batch).await.unwrap());

  let page = client.call("/integrations", None).await;
  assert_eq!(page.json["total"], 2);
  let writer = store.writer.lock().await;
  let revoke = client.post(
    "/integrations/revoke",
    json!({"all":true,"revision":page.field("revision")}),
  );
  tokio::pin!(revoke);
  let wait = (UNIX_EPOCH + Duration::from_secs(deadline))
    .duration_since(SystemTime::now())
    .unwrap();
  tokio::select! {
    biased;
    _ = &mut revoke => panic!("revocation completed while the writer was held"),
    () = tokio::time::sleep(wait) => {}
  }
  drop(writer);
  revoke.await.error(409, "stale_cursor");
  assert!(
    auth
      .personal_access(&bearer(live.field("token")), REST)
      .await
      .is_ok()
  );
  assert!(
    store
      .get(&format!("{prefix}{id}"))
      .await
      .unwrap()
      .is_some()
  );
  assert_eq!(
    client.call("/integrations", None).await.json["total"],
    1
  );
}

#[tokio::test]
async fn personal_image_permissions_require_explicit_read_and_survive_reissue()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();

  let mut input = create("images");
  input["images"] = json!(true);
  input["read"] = json!(false);
  input["write"] = json!(true);
  client
    .post(MANAGEMENT, input.clone())
    .await
    .error(400, "invalid_request");
  input["read"] = json!(true);
  let original = client.post(MANAGEMENT, input.clone()).await;
  original.expect(201);
  let id = original.field("id");
  let headers = bearer(original.field("token"));

  for resource in [REST, MCP] {
    let access =
      auth.personal_access(&headers, resource).await.unwrap();
    assert!(access.images && access.read);
    assert!(guard_passes(&auth, &access).await);
  }
  let detail = client
    .call(&format!("/integrations/pat/{id}"), None)
    .await;
  detail.expect(200);
  assert!(detail.json["images"] == true);
  assert!(
    client.call("/integrations", None).await.json["items"][0]
      == detail.json
  );
  assert_eq!(
    client.call(MANAGEMENT, None).await.json["tokens"][0]["images"],
    true
  );

  // Reissuing is a new grant. Omission must not inherit the original permission.
  let mut replacement = create("replacement");
  replacement["replaces_id"] = json!(id);
  let omitted =
    client.post(MANAGEMENT, replacement.clone()).await;
  omitted.expect(201);
  replacement["images"] = json!(false);
  let explicit_false =
    client.post(MANAGEMENT, replacement.clone()).await;
  explicit_false.expect(201);
  replacement["images"] = json!(true);
  let explicit_true =
    client.post(MANAGEMENT, replacement).await;
  explicit_true.expect(201);
  for (reply, allowed) in [
    (&omitted, false),
    (&explicit_false, false),
    (&explicit_true, true),
  ] {
    let id = reply.field("id");
    let detail = client
      .call(&format!("/integrations/pat/{id}"), None)
      .await;
    assert!(detail.json["images"] == allowed);
    for resource in [REST, MCP] {
      let access = auth
        .personal_access(
          &bearer(reply.field("token")),
          resource,
        )
        .await
        .unwrap();
      assert!(access.images == allowed);
    }
  }
  let access =
    auth.personal_access(&headers, REST).await.unwrap();
  assert!(access.images);
  client
    .post(
      "/integrations/revoke",
      json!({"items":[{"kind":"pat","id":id}]}),
    )
    .await
    .expect(200);
  assert!(auth.personal_access(&headers, REST).await.is_err());
  assert!(auth.personal_access(&headers, MCP).await.is_err());
  assert!(!guard_passes(&auth, &access).await);
}

#[tokio::test]
async fn legacy_indexed_pat_has_no_image_or_batch_permission() {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = batch_enabled_auth(store.clone());
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  let reply = client.post(MANAGEMENT, create("legacy")).await;
  reply.expect(201);
  let id = reply.field("id");
  client.call("/integrations", None).await.expect(200);
  let mut batch = Batch::default();
  for (key, field) in [
    (format!("auth/personal/grants/reader/{id}"), "info"),
    (
      crate::integrations::record_key(
        &user.key,
        1,
        crate::integrations::Kind::Pat,
        id,
      ),
      "item",
    ),
  ] {
    let raw = store.get(&key).await.unwrap().unwrap();
    let mut old: Value = serde_json::from_slice(&raw).unwrap();
    old[field].as_object_mut().unwrap().remove("images");
    old[field]
      .as_object_mut()
      .unwrap()
      .remove("batch_export");
    old
      .as_object_mut()
      .unwrap()
      .remove("batch_export_generation");
    batch
      .writes
      .push((key, Some(serde_json::to_vec(&old).unwrap())));
  }
  assert!(store.commit(batch).await.unwrap());

  assert_eq!(
    client.call(MANAGEMENT, None).await.json["tokens"][0]["images"],
    false
  );
  assert_eq!(
    client.call("/integrations", None).await.json["items"][0]["images"],
    false
  );
  assert_eq!(
    client
      .call(&format!("/integrations/pat/{id}"), None)
      .await
      .json["images"],
    false
  );
  for resource in [REST, MCP] {
    let access = auth
      .personal_access(&bearer(reply.field("token")), resource)
      .await
      .unwrap();
    assert!(
      access.read && !access.images && !access.batch_export
    );
  }
  assert_eq!(
    client.call("/integrations", None).await.json["items"][0]["batch_export"],
    false
  );
  patch_permission(
    &client,
    id,
    browser(&client),
    json!({"batch_export":true}),
    204,
  )
  .await;
  assert!(
    auth
      .personal_access(&bearer(reply.field("token")), REST)
      .await
      .unwrap()
      .batch_export
  );
}

async fn patch_permission(
  client: &Client,
  id: &str,
  headers: HeaderMap,
  body: Value,
  expected: u16,
) {
  let mut request = Request::builder()
    .method("PATCH")
    .uri(format!("{MANAGEMENT}/{id}"))
    .body(Body::from(body.to_string()))
    .unwrap();
  *request.headers_mut() = headers;
  request.headers_mut().insert(
    header::CONTENT_TYPE,
    "application/json".parse().unwrap(),
  );
  let response =
    client.app.clone().oneshot(request).await.unwrap();
  assert_eq!(response.status(), expected);
  assert!(
    response.headers()[header::CACHE_CONTROL] == "no-store"
  );
  if expected == 204 {
    assert!(
      to_bytes(response.into_body(), 1)
        .await
        .unwrap()
        .is_empty()
    );
  }
}

#[tokio::test]
async fn batch_export_requires_authority_read_and_explicit_permission()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = batch_enabled_auth(store.clone());
  let off = Auth::unmeasured_for_test(
    store.clone(),
    config_without_smtp(),
  )
  .unwrap();
  let (user, client) = login(&auth, "reader").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  assert_eq!(
    client.call("/options", None).await.json["batch_export_enabled"],
    true
  );
  assert!(
    auth
      .external_session(&browser(&client))
      .await
      .unwrap()
      .batch_export
  );
  assert!(
    !off
      .external_session(&browser(&client))
      .await
      .unwrap()
      .batch_export
  );

  let mut input = create("batch");
  input["batch_export"] = json!(true);
  let issued = client.post(MANAGEMENT, input.clone()).await;
  issued.expect(201);
  let headers = bearer(issued.field("token"));
  for path in [REST, MCP] {
    let access =
      auth.personal_access(&headers, path).await.unwrap();
    assert!(access.batch_export && !access.images);
    let disabled =
      off.personal_access(&headers, path).await.unwrap();
    assert!(disabled.read && !disabled.batch_export);
  }

  input["read"] = json!(false);
  input["write"] = json!(true);
  client
    .post(MANAGEMENT, input.clone())
    .await
    .error(400, "invalid_request");
  input["batch_export"] = json!(false);
  let write_only = client.post(MANAGEMENT, input).await;
  write_only.expect(201);
  patch_permission(
    &client,
    write_only.field("id"),
    browser(&client),
    json!({"batch_export":true}),
    400,
  )
  .await;
}

#[tokio::test]
async fn batch_export_patch_is_owner_only_and_invalidates_in_flight_checks()
 {
  let store: SharedStore = Arc::new(MemoryStore::default());
  let auth = batch_enabled_auth(store.clone());
  let (user, client) = login(&auth, "reader").await;
  let (_, other) = login(&auth, "other").await;
  sousarc_documents::seed_sprites(&store, &user, 8 << 20)
    .await
    .unwrap();
  let issued = client.post(MANAGEMENT, create("batch")).await;
  let id = issued.field("id");
  let headers = bearer(issued.field("token"));
  let before =
    auth.personal_access(&headers, REST).await.unwrap();
  assert!(!before.batch_export);

  let mut missing_csrf = browser(&client);
  missing_csrf.remove("x-sousarc-csrf");
  let mut cross_site = browser(&client);
  cross_site.insert(
    header::ORIGIN,
    "https://other.example".parse().unwrap(),
  );
  let mut bearer_only = browser(&client);
  bearer_only.remove(header::COOKIE);
  bearer_only.extend(headers.clone());
  for (request_headers, status) in [
    (missing_csrf, 403),
    (cross_site, 403),
    (bearer_only, 401),
    (browser(&other), 404),
  ] {
    patch_permission(
      &client,
      id,
      request_headers,
      json!({"batch_export":true}),
      status,
    )
    .await;
  }
  for body in [
    json!({}),
    json!([true]),
    json!({"batch_export":null}),
    json!({"batch_export":true,"write":true}),
  ] {
    patch_permission(&client, id, browser(&client), body, 400)
      .await;
  }
  assert!(guard_passes(&auth, &before).await);
  let revision_key =
    format!("auth/personal/list-revision/{}", user.key);
  let mut revision =
    store.get(&revision_key).await.unwrap().unwrap();
  let mut integrations =
    client.call("/integrations", None).await;
  let mut active = None;
  for enabled in [true, false, true] {
    patch_permission(
      &client,
      id,
      browser(&client),
      json!({"batch_export":enabled}),
      204,
    )
    .await;
    let current =
      auth.personal_access(&headers, REST).await.unwrap();
    assert_eq!(current.batch_export, enabled);
    assert!(current.grant_id == id);
    assert!(current.expires_at == before.expires_at);
    assert!(current.target == before.target);
    assert!(!current.write && current.read);
    let page = client.call(MANAGEMENT, None).await;
    assert!(page.json["tokens"][0]["batch_export"] == enabled);
    let next = store.get(&revision_key).await.unwrap().unwrap();
    assert!(next != revision);
    revision = next;
    let after = client.call("/integrations", None).await;
    assert!(after.json["items"][0]["batch_export"] == enabled);
    assert!(
      after.json["revision"] != integrations.json["revision"]
    );
    integrations = after;
    if enabled && active.is_none() {
      active = Some(current);
    }
  }
  assert!(!guard_passes(&auth, &active.unwrap()).await);
}

#[cfg(unix)]
mod audited {
  use super::*;
  use crate::observation_tests::{
    AuditFixture, FaultStore, operation, verified,
  };
  use sousarc_logging::{Code, Operation, Outcome, Stage};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::sync::atomic::Ordering::SeqCst;

  async fn setup()
  -> (AuditFixture, Arc<FaultStore>, User, Client) {
    let db = Arc::new(FaultStore::default());
    let fixture =
      AuditFixture::new(db.clone(), config_without_smtp())
        .await;
    let (user, reader) =
      login(&fixture.auth, "synthetic_reader").await;
    sousarc_documents::seed_sprites(
      &fixture.auth.0.store,
      &user,
      8 << 20,
    )
    .await
    .unwrap();
    (fixture, db, user, reader)
  }

  #[tokio::test]
  async fn pat_and_bulk_revoke_are_reserved_only_for_changes() {
    let (fixture, db, user, reader) = setup().await;
    let issued =
      reader.post(MANAGEMENT, create("private_name")).await;
    issued.expect(201);
    let id = issued.field("id");
    let token = issued.field("token");
    let mut next = create("next");
    next["replaces_id"] = json!(id);
    reader.post(MANAGEMENT, next).await.expect(201);
    let original =
      verified(&fixture.rows().await, Operation::PatIssue)
        .actor_hash;
    assert!(original.is_some());
    for enabled in [true, true] {
      patch_permission(
        &reader,
        id,
        browser(&reader),
        json!({"batch_export":enabled}),
        204,
      )
      .await;
    }
    let rows = fixture.rows().await;
    let updates = operation(&rows, Operation::PatUpdate);
    assert_eq!(updates.len(), 2);
    assert!(
      updates.iter().any(|r| r.stage == Some(Stage::Unchanged)
        && r.actor_hash.is_none())
    );
    assert!(updates.iter().any(|r| r.actor_hash == original));
    assert!(
      verified(&rows, Operation::PatReissue).actor_hash
        == original
    );
    assert!(
      fixture
        .auth
        .personal_access(&bearer(token), REST)
        .await
        .unwrap()
        .batch_export
    );
    let rev = reader.call("/integrations", None).await;
    let revision = rev.field("revision");
    reader
      .post(
        "/integrations/revoke",
        json!({"all":true,"revision":revision}),
      )
      .await
      .expect(200);
    let rows = fixture.rows().await;
    assert!(
      verified(&rows, Operation::IntegrationRevoke).count
        == Some(2)
    );
    assert!(
      operation(&rows, Operation::AccessCheck)
        .iter()
        .all(|r| r.actor_hash.is_none())
    );
    assert!(
      db.scan("auth/personal/grants/")
        .await
        .unwrap()
        .is_empty()
    );
    fixture.check_private(&[
      &user.key,
      &user.id,
      id,
      token,
      "private_name",
      BOOK,
      revision,
      reader.session.as_deref().unwrap(),
    ]);
  }

  #[tokio::test]
  async fn missing_key_stops_expansion_but_preserves_shrink_and_revoke()
   {
    let (fixture, db, _, reader) = setup().await;
    let issued =
      reader.post(MANAGEMENT, create("before")).await;
    issued.expect(201);
    let id = issued.field("id");
    patch_permission(
      &reader,
      id,
      browser(&reader),
      json!({"batch_export":true}),
      204,
    )
    .await;
    fixture.lose_keys();
    patch_permission(
      &reader,
      id,
      browser(&reader),
      json!({"batch_export":false}),
      204,
    )
    .await;
    patch_permission(
      &reader,
      id,
      browser(&reader),
      json!({"batch_export":true}),
      503,
    )
    .await;
    assert!(
      !fixture
        .auth
        .personal_access(&bearer(issued.field("token")), REST)
        .await
        .unwrap()
        .batch_export
    );
    reader
      .post(MANAGEMENT, create("blocked"))
      .await
      .error(503, "unavailable");
    let mut request =
      Request::delete(format!("{MANAGEMENT}/{id}"))
        .body(Body::empty())
        .unwrap();
    *request.headers_mut() = browser(&reader);
    assert_eq!(
      reader
        .app
        .clone()
        .oneshot(request)
        .await
        .unwrap()
        .status(),
      204
    );
    assert!(
      db.scan("auth/personal/grants/")
        .await
        .unwrap()
        .is_empty()
    );
    let rows = fixture.rows().await;
    assert!(
      operation(&rows, Operation::PatRevoke)
        .iter()
        .any(|r| r.outcome == Some(Outcome::Success)
          && r.actor_hash.is_none())
    );
    assert!(
      operation(&rows, Operation::PatUpdate)
        .iter()
        .any(|r| r.outcome == Some(Outcome::Failure))
    );
    assert!(
      operation(&rows, Operation::PatUpdate)
        .iter()
        .any(|r| r.outcome == Some(Outcome::Success)
          && r.actor_hash.is_none())
    );
  }

  #[tokio::test]
  async fn lost_ack_is_pending_without_resubmission() {
    let (fixture, db, _, reader) = setup().await;
    db.lose.store(true, SeqCst);
    reader
      .post(MANAGEMENT, create("lost"))
      .await
      .error(503, "unavailable");
    assert!(db.commits.load(SeqCst) == 1);
    assert_eq!(
      db.scan("auth/personal/grants/").await.unwrap().len(),
      1
    );
    let rows = fixture.rows().await;
    let issued = operation(&rows, Operation::PatIssue);
    assert_eq!(issued.len(), 2);
    let unknown = issued
      .iter()
      .find(|r| r.outcome == Some(Outcome::Unknown))
      .unwrap();
    let success = issued
      .iter()
      .find(|r| r.outcome == Some(Outcome::Success))
      .unwrap();
    assert!(unknown.code == Some(Code::DbResultUnknown));
    assert!(unknown.actor_hash.is_none());
    assert!(
      unknown.log_event_id != success.log_event_id
        && unknown.trace_id == success.trace_id
    );
    fixture.check_private(&[
      "synthetic_private_db_error",
      "synthetic_reader",
    ]);
  }

  #[tokio::test]
  async fn disconnected_caller_cannot_cancel_a_submitted_batch()
  {
    let (fixture, db, _, reader) = setup().await;
    db.pause.store(true, SeqCst);
    let request = tokio::spawn(async move {
      reader.post(MANAGEMENT, create("detached")).await;
    });
    tokio::time::timeout(
      std::time::Duration::from_secs(3),
      db.entered.notified(),
    )
    .await
    .unwrap();
    request.abort();
    assert!(request.await.is_err());
    db.resume.notify_one();
    fixture.auth.wait_for_commits().await;
    assert_eq!(
      db.scan("auth/personal/grants/").await.unwrap().len(),
      1
    );
    verified(&fixture.rows().await, Operation::PatIssue);
  }

  #[tokio::test]
  async fn unconfigured_library_denies_protected_writes() {
    let store: SharedStore = Arc::new(MemoryStore::default());
    let auth =
      Auth::new(store.clone(), config_without_smtp()).unwrap();
    let (user, reader) = login(&auth, "unconfigured").await;
    sousarc_documents::seed_sprites(&store, &user, 8 << 20)
      .await
      .unwrap();
    reader
      .post(MANAGEMENT, create("denied"))
      .await
      .error(503, "unavailable");
    assert!(
      store
        .scan("auth/personal/grants/")
        .await
        .unwrap()
        .is_empty()
    );
    reader.post("/logout", json!({})).await.expect(200);
    assert!(
      store.scan("auth/session/").await.unwrap().is_empty()
    );
  }
}

#[cfg(unix)]
#[tokio::test]
async fn audited_peers_keep_distinct_issuers_and_share_verified_identity()
 {
  use crate::observation_tests::{
    AuditFixture, operation, verified,
  };
  use sousarc_logging::{Operation, Outcome};
  let store: SharedStore = Arc::new(MemoryStore::default());
  let fixture =
    AuditFixture::new(store.clone(), config_without_smtp())
      .await;
  let (user, reader) =
    login(&fixture.auth, "synthetic_owner").await;
  let headers = browser(&reader);
  let session =
    fixture.auth.delegation_session(&headers).await.unwrap();
  let book = Uuid::now_v7();
  let issued = fixture
    .auth
    .issue_search_delegation(session, book)
    .await
    .unwrap();
  let token = bearer(&issued.token);
  let other = Auth::from_prepared_authority_observed(
    store,
    config_without_smtp().prepare().unwrap(),
    "synthetic_peer",
    fixture.logger.clone(),
    fixture.handle.clone(),
  )
  .await
  .unwrap();
  assert!(other.delegated_search_user(&token).await.is_err());
  assert!(
    fixture.auth.delegated_search_user(&token).await.is_ok()
  );
  let peer = Client {
    app: other.router(),
    ..reader.clone()
  };
  peer
    .post(
      "/profile",
      json!({"display_name":"synthetic_profile"}),
    )
    .await
    .expect(200);
  reader.post("/logout", json!({})).await.expect(200);
  assert!(
    fixture
      .auth
      .delegated_search_user(&token)
      .await
      .is_err()
  );
  let rows = fixture.rows().await;
  let grant = verified(&rows, Operation::DelegationIssue);
  for op in [Operation::AccountProfile, Operation::Logout] {
    assert_eq!(
      verified(&rows, op).actor_hash,
      grant.actor_hash
    );
  }
  let checks = operation(&rows, Operation::AccessCheck);
  assert!(checks.iter().all(|r| r.actor_hash.is_none()));
  assert!(
    checks
      .iter()
      .any(|r| r.outcome == Some(Outcome::Denied))
  );
  assert!(
    checks
      .iter()
      .any(|r| r.outcome == Some(Outcome::Success))
  );
  fixture.check_private(&[
    &user.id,
    &user.key,
    &issued.token,
    "synthetic_profile",
    &book.to_string(),
  ]);
}

#[cfg(unix)]
#[tokio::test]
async fn audited_grant_still_expires_in_the_commit_queue() {
  use crate::observation_tests::{
    AuditFixture, FaultStore, operation,
  };
  use sousarc_logging::{Operation, Outcome};
  use std::sync::atomic::Ordering::SeqCst;
  let store = Arc::new(FaultStore::default());
  let fixture =
    AuditFixture::new(store.clone(), config_without_smtp())
      .await;
  let (_, client) = login(&fixture.auth, "expiry_case").await;
  let key =
    session_key(&hash(client.session.as_deref().unwrap()));
  let mut session =
    records::load::<Session>(&fixture.auth.0.store, key)
      .await
      .unwrap()
      .unwrap();
  session.value.expires = now() + 2;
  let deadline = session.expires;
  let mut batch = Batch::default();
  session.replace(&mut batch, &session.value).unwrap();
  assert!(store.commit(batch).await.unwrap());
  store.pause.store(true, SeqCst);
  let request = tokio::spawn(async move {
    client
      .post(
        "/profile",
        json!({"display_name":"synthetic_late"}),
      )
      .await
      .status
  });
  tokio::time::timeout(
    std::time::Duration::from_secs(3),
    store.entered.notified(),
  )
  .await
  .unwrap();
  while now() < deadline {
    tokio::time::sleep(std::time::Duration::from_millis(10))
      .await;
  }
  store.resume.notify_one();
  assert_eq!(request.await.unwrap(), 401);
  let account = fixture
    .auth
    .account("expiry_case")
    .await
    .unwrap()
    .unwrap();
  assert!(account.user.display_name == "expiry_case");
  let rows = fixture.rows().await;
  let changes = operation(&rows, Operation::AccountProfile);
  assert_eq!(changes.len(), 1);
  assert_eq!(changes[0].outcome, Some(Outcome::Denied));
  assert!(changes[0].actor_hash.is_none());
  fixture.check_private(&["expiry_case", "synthetic_late"]);
}
