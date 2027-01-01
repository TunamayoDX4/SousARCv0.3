//! Public client method negotiation through the OAuth router.

use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

async fn reject_credentials(
  browser: &BrowserTest,
  endpoint: &str,
  params: &[(&str, &str)],
) {
  let request = Request::post(endpoint)
    .header(
      header::CONTENT_TYPE,
      "application/x-www-form-urlencoded",
    )
    .header(header::AUTHORIZATION, "Basic ignored")
    .body(Body::from(form(params)))
    .unwrap();
  let response =
    browser.app.clone().oneshot(request).await.unwrap();
  assert_eq!(response.status(), 400);
  let body =
    to_bytes(response.into_body(), 1024).await.unwrap();
  assert!(
    serde_json::from_slice::<Value>(&body).unwrap()
      == json!({"error":"invalid_client"})
  );

  for field in [
    ("client_secret", "ignored"),
    ("client_assertion", "ignored"),
    (
      "client_assertion_type",
      "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
    ),
    ("token_endpoint_auth_method", "private_key_jwt"),
  ] {
    let mut extra = params.to_vec();
    extra.push(field);
    let (status, body) =
      browser.call(endpoint, Some(&extra), None, None).await;
    assert_eq!(status, 400);
    assert!(
      serde_json::from_str::<Value>(&body).unwrap()
        == json!({"error":"invalid_client"})
    );
  }
}

#[tokio::test]
async fn chatgpt_style_metadata_uses_none_through_revocation() {
  let root = BrowserTest::new().await;
  root.remember(json!({
    "client_id": CLIENT,
    "client_name": "Tools",
    "redirect_uris": [CALLBACK],
    "token_endpoint_auth_method": "private_key_jwt",
    "token_endpoint_auth_methods_supported": ["none", "private_key_jwt"],
    "jwks_uri": "https://tools.example.org/jwks.json",
    "response_types": ["code"],
    "grant_types": ["authorization_code", "refresh_token"],
  }));
  let mounted = root.mounted("/sousarcv3");
  for browser in [&root, &mounted] {
    for (path, other) in [(REST, MCP), (MCP, REST)] {
      let resource =
        format!("{}{path}", browser.auth.public_base());
      let uri =
        browser.authorize_uri_for(&resource, Some(READ));
      let (status, page) = browser
        .call(&uri, None, Some(&browser.cookie), None)
        .await;
      assert_eq!(status, 200);
      let nonce =
        between(&page, "name=\"consent\" value=\"", "\"");
      let code = browser.approve(nonce).await;

      // Each rejected request must leave the same credential usable.
      let params = for_resource(exchange(&code), &resource);
      reject_credentials(browser, "/oauth/token", &params)
        .await;
      let (status, pair) = browser.exchange(&params).await;
      assert_eq!(status, 200);
      let access =
        bearer(pair["access_token"].as_str().unwrap());
      assert!(
        browser.auth.oauth_access(&access, path).await.is_ok()
      );
      assert_eq!(
        browser
          .auth
          .oauth_access(&access, other)
          .await
          .unwrap_err(),
        401
      );

      let raw = pair["refresh_token"].as_str().unwrap();
      let params = for_resource(refresh(raw), &resource);
      reject_credentials(browser, "/oauth/token", &params)
        .await;
      let (status, renewed) = browser.exchange(&params).await;
      assert_eq!(status, 200);
      assert!(
        renewed["refresh_token"] != pair["refresh_token"]
      );
      assert_eq!(
        browser
          .auth
          .oauth_access(&access, path)
          .await
          .unwrap_err(),
        401
      );

      let access =
        bearer(renewed["access_token"].as_str().unwrap());
      let raw = renewed["refresh_token"].as_str().unwrap();
      let revoke = [("client_id", CLIENT), ("token", raw)];
      reject_credentials(browser, "/oauth/revoke", &revoke)
        .await;
      assert!(
        browser.auth.oauth_access(&access, path).await.is_ok()
      );
      assert_eq!(
        browser
          .call("/oauth/revoke", Some(&revoke), None, None)
          .await
          .0,
        200
      );
      assert_eq!(
        browser
          .auth
          .oauth_access(&access, path)
          .await
          .unwrap_err(),
        401
      );
      let params = for_resource(refresh(raw), &resource);
      assert!(
        browser.exchange(&params).await.1["error"]
          == "invalid_grant"
      );
    }
  }
}
