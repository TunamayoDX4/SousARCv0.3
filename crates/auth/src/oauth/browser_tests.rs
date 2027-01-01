//! Authorization is the only endpoint with an HTML error representation.
use super::*;
use axum::http::{Method, StatusCode};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const PRIVATE: &str = "private_CANARY_8452";
const FORGED: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const AUTHORIZE: &str = "/oauth/authorize";

fn get(uri: &str, cookie: &str) -> Request<Body> {
  Request::get(uri)
    .header(
      header::COOKIE,
      format!("{SESSION_COOKIE}={cookie}"),
    )
    .body(Body::empty())
    .unwrap()
}

fn post(
  fields: &[(&str, &str)],
  cookie: &str,
  origin: &str,
) -> Request<Body> {
  Request::post(AUTHORIZE)
    .header(
      header::CONTENT_TYPE,
      "application/x-www-form-urlencoded",
    )
    .header(header::ORIGIN, origin)
    .header(
      header::COOKIE,
      format!("{SESSION_COOKIE}={cookie}"),
    )
    .body(Body::from(form(fields)))
    .unwrap()
}

async fn check_error(
  f: &BrowserTest,
  make: impl Fn() -> Request<Body>,
  status: u16,
  error: &str,
  reason: &str,
  secrets: &[&str],
) {
  for accept in [
    "text/html,application/xhtml+xml,*/*;q=0.8",
    "application/json",
    "*/*",
  ] {
    let mut req = make();
    let h = req.headers_mut();
    h.insert(header::ACCEPT, accept.parse().unwrap());
    h.insert("x-request-id", FORGED.parse().unwrap());
    h.insert("x-sousarc-trace-id", FORGED.parse().unwrap());
    h.insert(
      "x-sousarc-parent-span-id",
      FORGED[..16].parse().unwrap(),
    );
    let r = f.app.clone().oneshot(req).await.unwrap();
    assert_eq!(r.status(), status);
    let h = r.headers();
    assert_eq!(h[header::VARY], "Accept");
    assert_eq!(h[header::CACHE_CONTROL], "no-store");
    assert_eq!(h[header::PRAGMA], "no-cache");
    assert_eq!(h[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
    assert!(!h.contains_key(header::LOCATION));
    assert!(!h.contains_key("x-request-id"));
    let html = accept.starts_with("text/html");
    let csp =
      h[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
    assert_eq!(csp.contains("style-src 'sha256-"), html);
    let expected = if html {
      "text/html; charset=utf-8"
    } else {
      "application/json"
    };
    assert_eq!(h[header::CONTENT_TYPE], expected);
    let bytes =
      to_bytes(r.into_body(), 32 * 1024).await.unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    for secret in [
      CLIENT, CALLBACK, CHALLENGE, PRIVATE, FORGED, BOOK,
      &f.cookie,
    ]
    .iter()
    .chain(secrets)
    {
      assert!(!text.contains(secret));
    }
    if html {
      assert!(text.contains("<details"));
      assert!(text.contains(&format!("<code>{reason}</code>")));
      assert!(text.contains(error));
      assert!(text.contains(&format!("HTTP {status}")));
      assert!(text.contains(&format!(
        "href=\"{}/\"",
        f.auth.public_path()
      )));
      assert!(!text.contains("http-equiv=\"refresh\""));
      assert!(!text.contains("問い合わせ ID</dt>"));
      assert!(!text.contains("strict-origin"));
    } else {
      assert_eq!(text, format!(r#"{{"error":"{error}"}}"#));
    }
  }
}

#[tokio::test]
async fn incomplete_and_rejected_requests_never_echo_parameters_or_redirect()
 {
  let original = BrowserTest::new().await;
  let mounted = original.mounted("/apps/arc");
  for f in [&original, &mounted] {
    let resource = format!("{}{MCP}", f.auth.public_base());
    let uri = f
      .authorize_uri_for(&resource, Some(READ))
      .replace("s%2F%26", PRIVATE);
    assert!(uri.contains(PRIVATE));
    for (path, error, reason) in [
      (
        AUTHORIZE.to_string(),
        "invalid_request",
        "request_incomplete",
      ),
      (
        format!("{AUTHORIZE}?state={PRIVATE}"),
        "invalid_request",
        "request_invalid",
      ),
      (
        uri.replace("S256", "plain"),
        "invalid_request",
        "request_invalid",
      ),
      (
        uri
          .replace("response_type=code", "response_type=token"),
        "unsupported_response_type",
        "request_invalid",
      ),
      (
        uri.replace("tools.example.org", "localhost"),
        "invalid_client",
        "client_id_invalid",
      ),
      (
        uri.replace("127.0.0.1", "example.org"),
        "invalid_client",
        "redirect_invalid",
      ),
      (
        uri.replace("app%3Dtest", "app%3Dother"),
        "invalid_client",
        "redirect_mismatch",
      ),
      (
        uri.replace("%2Fmcp", "%2Fother"),
        "invalid_target",
        "resource_invalid",
      ),
      (
        uri.replace("documents%3Aread", "documents%3Awrite"),
        "invalid_scope",
        "scope_invalid",
      ),
    ] {
      check_error(
        f,
        || get(&path, &f.cookie),
        400,
        error,
        reason,
        &[],
      )
      .await;
    }
  }
  let mut client = metadata();
  client["scope"] = json!(READ);
  original.remember(client);
  check_error(
    &original,
    || get(&original.authorize_uri(), &original.cookie),
    400,
    "invalid_scope",
    "scope_invalid",
    &[],
  )
  .await;
}

#[tokio::test]
async fn wrong_target_can_be_corrected_but_consumed_consent_cannot_be_replayed()
 {
  let f = BrowserTest::new().await;
  let nonce = f.nonce().await;
  let other = Uuid::now_v7().to_string();
  let values = decision(&nonce, BOOK);
  for (fields, cookie, origin, status, error, reason) in [
    (
      values,
      &f.cookie,
      "https://other.example",
      403,
      "access_denied",
      "consent_unverified",
    ),
    (
      values,
      &f.second_cookie,
      ORIGIN,
      403,
      "access_denied",
      "consent_unverified",
    ),
    (
      decision(&nonce, PRIVATE),
      &f.cookie,
      ORIGIN,
      400,
      "invalid_request",
      "target_unverified",
    ),
    (
      decision(&nonce, &other),
      &f.cookie,
      ORIGIN,
      403,
      "access_denied",
      "target_unverified",
    ),
    (
      decision(&nonce, BOOK),
      &PRIVATE.to_string(),
      ORIGIN,
      401,
      "login_required",
      "session_required",
    ),
  ] {
    check_error(
      &f,
      || post(&fields, cookie, origin),
      status,
      error,
      reason,
      &[&nonce, &other],
    )
    .await;
  }
  let code = f.approve(&nonce).await;
  check_error(
    &f,
    || post(&values, &f.cookie, ORIGIN),
    403,
    "access_denied",
    "consent_unverified",
    &[&nonce, &code],
  )
  .await;
}

#[tokio::test]
async fn discovery_exchange_and_revocation_keep_machine_responses_for_html_accept()
 {
  let f = BrowserTest::new().await;
  for (method, uri, status) in [
    (
      Method::GET,
      "/.well-known/oauth-authorization-server",
      StatusCode::OK,
    ),
    (
      Method::GET,
      "/.well-known/oauth-protected-resource/api/v1/mcp",
      StatusCode::OK,
    ),
    (Method::POST, "/oauth/token", StatusCode::BAD_REQUEST),
    (Method::POST, "/oauth/revoke", StatusCode::BAD_REQUEST),
  ] {
    let req = Request::builder()
      .method(method)
      .uri(uri)
      .header(header::ACCEPT, "text/html")
      .body(Body::empty())
      .unwrap();
    let r = f.app.clone().oneshot(req).await.unwrap();
    assert_eq!(r.status(), status);
    assert_eq!(
      r.headers()[header::CONTENT_TYPE],
      "application/json"
    );
    assert!(!r.headers().contains_key(header::VARY));
    assert!(
      !r.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap()
        .contains("style-src")
    );
    let bytes = to_bytes(r.into_body(), 4096).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    if status.is_client_error() {
      assert_eq!(body, json!({"error":"invalid_request"}));
    }
  }
}

#[cfg(unix)]
mod audited {
  use super::*;
  use crate::observation_tests::{
    AuditFixture, FaultStore, operation,
  };
  use sousarc_logging::{
    Code, Outcome, PARENT_HEADER, TRACE_HEADER,
  };
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::sync::atomic::Ordering::SeqCst;

  async fn setup()
  -> (BrowserTest, AuditFixture, Arc<FaultStore>) {
    let store = Arc::new(FaultStore::default());
    let config = serde_json::from_value(
      json!({"public_origin":ORIGIN,"rp_id":"localhost"}),
    )
    .unwrap();
    let fixture =
      AuditFixture::new(store.clone(), config).await;
    let f = BrowserTest::seed(fixture.auth.clone(), None).await;
    (f, fixture, store)
  }

  // The public receiver strips untrusted headers and supplies this context
  // only after Content has been verified on the internal connection.
  #[tokio::test]
  async fn inquiry_matches_the_relay_trace_and_redirect_diagnostics_stay_private()
   {
    let (f, fixture, _) = setup().await;
    let uri =
      f.authorize_uri().replace("app%3Dtest", "app%3Dother");
    let mut headers = HeaderMap::new();
    headers.insert(
      TRACE_HEADER,
      "12345678123456781234567812345678".parse().unwrap(),
    );
    headers.insert(
      PARENT_HEADER,
      "1122334455667788".parse().unwrap(),
    );
    for (valid, html) in
      [(true, true), (true, false), (false, true)]
    {
      if !valid {
        headers
          .append(PARENT_HEADER, "duplicate".parse().unwrap());
      }
      let ctx =
        fixture.logger.from_verified_peer(&headers).unwrap();
      let trace = ctx.trace_id();
      let mut req = get(&uri, &f.cookie);
      let accept = if html {
        "text/html"
      } else {
        "application/json"
      };
      req
        .headers_mut()
        .insert(header::ACCEPT, accept.parse().unwrap());
      req
        .headers_mut()
        .insert("x-request-id", FORGED.parse().unwrap());
      let r =
        ctx.scope(f.app.clone().oneshot(req)).await.unwrap();
      assert_eq!(r.status(), 400);
      let bytes =
        to_bytes(r.into_body(), 32 * 1024).await.unwrap();
      let text = std::str::from_utf8(&bytes).unwrap();
      assert_eq!(text.contains(trace.as_str()), valid && html);
      assert_eq!(text.contains("redirect_mismatch"), html);
      assert!(!text.contains(FORGED));
      assert!(!text.contains("OAUTH_REDIRECT_MISMATCH"));
    }
    let rows = fixture.rows().await;
    let attempts = operation(&rows, Operation::OauthAuthorize);
    assert_eq!(attempts.len(), 3);
    assert_eq!(
      attempts[0].trace_id.as_str(),
      "12345678123456781234567812345678"
    );
    assert_eq!(attempts[1].trace_id, attempts[0].trace_id);
    assert!(attempts[2].trace_id != attempts[0].trace_id);
    for row in attempts {
      assert_eq!(row.outcome, Some(Outcome::Denied));
      assert_eq!(row.code, Some(Code::OauthRedirectMismatch));
    }
    fixture.check_private(&[
      CLIENT, CALLBACK, FORGED, &f.cookie, CHALLENGE,
    ]);
  }

  #[tokio::test]
  async fn changed_redirect_is_diagnosed_at_exchange_and_refresh()
   {
    let (f, fixture, _) = setup().await;
    let code = f.authorize().await;
    let pair = f.issue().await;
    let token = pair["refresh_token"].as_str().unwrap();
    let mut changed = metadata();
    changed["redirect_uris"] =
      json!(["https://tools.example.org/new"]);
    f.remember(changed);
    for (op, form) in [
      (Operation::OauthExchange, exchange(&code)),
      (Operation::OauthRefresh, refresh(token)),
    ] {
      let ctx = fixture.logger.root().unwrap();
      let trace = ctx.trace_id();
      let (status, body) = ctx.scope(f.exchange(&form)).await;
      assert_eq!(status, 400);
      assert_eq!(body, json!({"error":"invalid_client"}));
      let rows = fixture.rows().await;
      let denied = operation(&rows, op)
        .into_iter()
        .find(|row| row.trace_id == trace)
        .unwrap();
      assert_eq!(denied.outcome, Some(Outcome::Denied));
      assert_eq!(
        denied.code,
        Some(Code::OauthRedirectMismatch)
      );
    }
    fixture.check_private(&[
      CLIENT, CALLBACK, &code, token, VERIFIER,
    ]);
    // A failed metadata check must not spend either credential.
    f.remember(metadata());
    assert_eq!(f.exchange(&exchange(&code)).await.0, 200);
    assert_eq!(f.exchange(&refresh(token)).await.0, 200);
  }

  #[tokio::test]
  async fn a_lost_commit_reply_never_prompts_resubmission_or_hides_the_unknown_outcome()
   {
    for html in [true, false] {
      let (f, fixture, store) = setup().await;
      let nonce = f.nonce().await;
      let values = decision(&nonce, BOOK);
      store.lose.store(true, SeqCst);
      let mut req = post(&values, &f.cookie, ORIGIN);
      if html {
        req
          .headers_mut()
          .insert(header::ACCEPT, "text/html".parse().unwrap());
      }
      let r = f.app.clone().oneshot(req).await.unwrap();
      assert_eq!(r.status(), 503);
      let bytes =
        to_bytes(r.into_body(), 32 * 1024).await.unwrap();
      let text = std::str::from_utf8(&bytes).unwrap();
      assert!(!text.contains("synthetic_private_db_error"));
      assert!(!text.contains(&nonce));
      if html {
        assert!(text.contains("result_unknown"));
        assert!(text.contains("再送しないでください"));
      } else {
        assert_eq!(
          text,
          r#"{"error":"temporarily_unavailable"}"#
        );
      }
      assert_eq!(store.commits.load(SeqCst), 1);
      let rows = fixture.rows().await;
      let attempts = operation(&rows, Operation::OauthConsent);
      assert_eq!(attempts.len(), 2);
      let unknown = attempts
        .iter()
        .find(|r| r.outcome == Some(Outcome::Unknown))
        .unwrap();
      assert_eq!(unknown.code, Some(Code::DbResultUnknown));
      assert!(
        attempts
          .iter()
          .any(|r| r.outcome == Some(Outcome::Success)
            && r.trace_id == unknown.trace_id)
      );
      fixture.check_private(&[
        &nonce,
        &f.cookie,
        BOOK,
        CLIENT,
        CALLBACK,
        "synthetic_private_db_error",
      ]);
    }
  }
}
