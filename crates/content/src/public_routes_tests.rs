//! Requests enter through the full Content router. A loopback
//! authority sees only the private paths and forwarded headers.
use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use tower::ServiceExt;

const PATH: &str = "/apps/arc";
const QUERY: &str = "?read=a%2fb%2Fc&x=a+b%20c&x=&q=%25?z";
const ORIGIN: &str = "https://example.test:8443";

async fn authority(app: Router) -> Upstream {
  let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
    .await
    .unwrap();
  let State(up) =
    tests::test_upstream(listener.local_addr().unwrap());
  tokio::spawn(async move {
    axum::serve(listener, app).await.unwrap()
  });
  up
}

fn mounted(up: &Upstream, path: &str) -> Router {
  let dir = tempfile::tempdir().unwrap();
  let mut up = up.clone();
  up.public_path = path.into();
  router(&Layout::new(dir.path(), Role::Content), up)
}

async fn request(
  app: &Router,
  method: Method,
  uri: &str,
) -> Response {
  let req = Request::builder()
    .method(method)
    .uri(uri)
    .header("x-forwarded-prefix", "/other")
    .body(Body::empty())
    .unwrap();
  app.clone().oneshot(req).await.unwrap()
}

#[tokio::test]
async fn only_the_exact_entry_redirects_get_and_head() {
  let State(up) =
    tests::test_upstream("127.0.0.1:0".parse().unwrap());
  let app = mounted(&up, PATH);
  for method in [Method::GET, Method::HEAD] {
    for query in ["", "?", QUERY] {
      let uri = format!("https://other.test{PATH}{query}");
      let r = request(&app, method.clone(), &uri).await;
      assert_eq!(r.status(), StatusCode::PERMANENT_REDIRECT);
      assert_eq!(
        r.headers()[header::LOCATION],
        format!("{PATH}/{query}")
      );
      assert_eq!(
        r.headers()[header::CACHE_CONTROL],
        "no-store"
      );
    }
  }
  for method in [Method::POST, Method::QUERY, Method::OPTIONS] {
    let r = request(&app, method, PATH).await;
    assert_eq!(r.status(), StatusCode::METHOD_NOT_ALLOWED);
    assert!(!r.headers().contains_key(header::LOCATION));
  }
  for path in [
    "/oauth/authorize",
    "/api/v1/auth/me",
    "/apps/arc0/api/v1/auth/me",
    "/apps/Arc/api/v1/auth/me",
    "/apps/%61rc/api/v1/auth/me",
    "/apps%2Farc/api/v1/auth/me",
    "/apps/arc%2Fapi/v1/auth/me",
    "/apps/arc//api/v1/auth/me",
    "/apps/arc/apps/arc/api/v1/auth/me",
    "/apps/arc/apps/arc/",
    "/internal/external/rest/principal",
    "/apps/arc/internal/external/rest/principal",
  ] {
    let r = request(&app, Method::GET, path).await;
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    assert!(!r.headers().contains_key(header::LOCATION));
  }
  for path in [
    "/apps/arc/api/v1/../../internal/external/rest/principal",
    "/apps/arc/api/v1/%2e%2e/%2E%2E/internal/external/rest/principal",
    "/apps/arc/oauth/..\\internal/external/rest/principal",
  ] {
    let r = request(&app, Method::GET, path).await;
    assert_eq!(r.status(), StatusCode::BAD_REQUEST);
  }
}

#[tokio::test]
async fn discovery_uses_exact_public_and_internal_paths() {
  const SERVER: &str =
    "/.well-known/oauth-authorization-server";
  const RESOURCE: &str =
    "/.well-known/oauth-protected-resource";
  let up = authority(Router::new().fallback(
    |req: Request| async move {
      assert!(
        !req.headers().contains_key("x-forwarded-prefix")
      );
      if req.method() == Method::HEAD {
        return StatusCode::NO_CONTENT.into_response();
      }
      assert_eq!(req.method(), Method::GET);
      req.uri().to_string().into_response()
    },
  ))
  .await;
  for path in ["", PATH] {
    let app = mounted(&up, path);
    for (name, suffix) in [
      (SERVER, ""),
      (RESOURCE, "/api/v1/mcp"),
      (RESOURCE, "/api/v1/external"),
      (RESOURCE, ""),
    ] {
      if name == RESOURCE
        && suffix.is_empty()
        && !path.is_empty()
      {
        continue;
      }
      let url = format!("{name}{path}{suffix}{QUERY}");
      let r = request(&app, Method::GET, &url).await;
      assert_eq!(r.status(), StatusCode::OK);
      assert_eq!(
        r.headers()[header::CACHE_CONTROL],
        "no-store"
      );
      assert_eq!(
        to_bytes(r.into_body(), 1024).await.unwrap(),
        format!("{name}{suffix}{QUERY}")
      );
      assert_eq!(
        request(&app, Method::HEAD, &url).await.status(),
        StatusCode::NO_CONTENT
      );
      assert_eq!(
        request(&app, Method::POST, &url).await.status(),
        StatusCode::METHOD_NOT_ALLOWED
      );
    }
  }
  let app = mounted(&up, PATH);
  for url in [
    SERVER.to_owned(),
    RESOURCE.to_owned(),
    format!("{RESOURCE}/api/v1/external"),
    format!("{RESOURCE}/api/v1/mcp"),
    format!("{RESOURCE}{PATH}"),
    format!("{PATH}{SERVER}"),
    format!("{PATH}{RESOURCE}/api/v1/mcp"),
    format!("{SERVER}{PATH}/"),
    format!("{SERVER}/apps/%61rc"),
    format!("{RESOURCE}{PATH}/api/v1/external/search"),
    format!("{RESOURCE}{PATH}/api/v1/mcp/"),
    format!("{RESOURCE}{PATH}/api/v1/%6dcp"),
    format!("{RESOURCE}{PATH}/internal/external/rest"),
  ] {
    assert_eq!(
      request(&app, Method::GET, &url).await.status(),
      StatusCode::NOT_FOUND
    );
  }
}

#[tokio::test]
async fn proxy_keeps_head_lengths_and_only_forwards_download_filenames()
 {
  let up = authority(Router::new().route(
    "/api/v1/{*path}",
    get(|| async {
      (
        [
          (header::CONTENT_DISPOSITION, "attachment"),
          (header::CONTENT_LENGTH, "7"),
        ],
        "payload",
      )
    }),
  ))
  .await;
  for mount in ["", "/apps/Arc-1.2_~/sousarcv3"] {
    let app = mounted(&up, mount);
    for resource in [
      "images/key",
      "search/dictionary/fp/metadata.json",
      "document-downloads/id",
    ] {
      let path = format!("{mount}/api/v1/{resource}");
      let res = request(&app, Method::HEAD, &path).await;
      assert_eq!(res.status(), StatusCode::OK);
      assert_eq!(res.headers()[header::CONTENT_LENGTH], "7");
      assert_eq!(
        res.headers().contains_key(header::CONTENT_DISPOSITION),
        resource.starts_with("document-downloads/")
      );
      assert!(
        to_bytes(res.into_body(), 0).await.unwrap().is_empty()
      );
    }
  }
}

#[tokio::test]
async fn unknown_external_routes_do_not_enter_the_browser_proxy()
 {
  let up = authority(
    Router::new().fallback(|| async { StatusCode::ACCEPTED }),
  )
  .await;
  for mount in
    ["", "/api/v1/external", "/apps/Arc-1.2_~/sousarcv3"]
  {
    let app = mounted(&up, mount);
    let prefix = format!("{mount}/api/v1/external");
    for suffix in
      ["", "/", "/nope", "/documents/handle/nope?x=1"]
    {
      let path = format!("{prefix}{suffix}");
      for method in [
        Method::GET,
        Method::POST,
        Method::QUERY,
        Method::OPTIONS,
        Method::PATCH,
        Method::DELETE,
      ] {
        let response =
          request(&app, method.clone(), &path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body =
          to_bytes(response.into_body(), 256).await.unwrap();
        assert_eq!(
          serde_json::from_slice::<serde_json::Value>(&body)
            .unwrap(),
          serde_json::json!({"error":"not_found"})
        );
      }
    }
    let search = format!("{prefix}/search");
    assert_eq!(
      request(&app, Method::GET, &search).await.status(),
      StatusCode::METHOD_NOT_ALLOWED
    );
    assert_eq!(
      request(&app, Method::OPTIONS, &search).await.status(),
      StatusCode::NO_CONTENT
    );
    let neighbor = format!("{prefix}2/nope");
    assert_eq!(
      request(&app, Method::GET, &neighbor).await.status(),
      StatusCode::ACCEPTED
    );
  }
}

#[tokio::test]
async fn mounted_proxy_preserves_methods_query_and_headers() {
  let up = authority(Router::new().fallback(
    |req: Request| async move {
      assert_eq!(req.headers()[header::ORIGIN], ORIGIN);
      assert_eq!(req.headers()[header::COOKIE], "session=test");
      assert_eq!(req.headers()["x-sousarc-csrf"], "1");
      assert!(
        !req.headers().contains_key("x-forwarded-prefix")
      );
      let path = req.uri().path();
      if path == "/api/v1/mcp" {
        assert_eq!(
          req.headers()[header::HOST],
          "example.test:8443"
        );
        assert_eq!(
          req.headers()["mcp-protocol-version"],
          "2025-11-25"
        );
      }
      if matches!(
        path,
        "/api/v1/mcp" | "/oauth/token" | "/oauth/revoke"
      ) {
        assert_eq!(
          req.headers()[header::AUTHORIZATION],
          "Bearer sarc_mcp_test"
        );
      } else {
        assert!(
          !req.headers().contains_key(header::AUTHORIZATION)
        );
      }
      let status = match path {
        "/oauth/authorize" => StatusCode::SEE_OTHER,
        "/api/v1/auth/me" => StatusCode::UNAUTHORIZED,
        _ => StatusCode::OK,
      };
      let result = format!("{} {}", req.method(), req.uri());
      assert_eq!(
        to_bytes(req.into_body(), 1024).await.unwrap(),
        "payload"
      );
      (
        status,
        [
          (
            header::LOCATION,
            "/apps/arc/oauth/authorize?step=2",
          ),
          (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'",
          ),
        ],
        result,
      )
    },
  ))
  .await;
  let app = mounted(&up, PATH);
  for (method, path, status) in [
    (Method::GET, "/api/v1/auth/me", 401),
    (Method::PATCH, "/api/v1/auth/api-tokens/id", 200),
    (Method::DELETE, "/api/v1/auth/oauth-grants/id", 200),
    (Method::QUERY, "/api/v1/search", 200),
    (Method::POST, "/api/v1/mcp", 200),
    (Method::GET, "/oauth/authorize", 303),
    (Method::POST, "/oauth/token", 200),
    (Method::POST, "/oauth/revoke", 200),
  ] {
    let req = Request::builder()
      .method(method.clone())
      .uri(format!("{ORIGIN}{PATH}{path}{QUERY}"))
      .header(header::ORIGIN, ORIGIN)
      .header(header::COOKIE, "session=test")
      .header(header::AUTHORIZATION, "Bearer sarc_mcp_test")
      .header("mcp-protocol-version", "2025-11-25")
      .header("x-sousarc-csrf", "1")
      .header("x-forwarded-prefix", "/other")
      .body(Body::from("payload"))
      .unwrap();
    let r = app.clone().oneshot(req).await.unwrap();
    assert_eq!(r.status().as_u16(), status);
    let oauth = path.starts_with("/oauth/");
    assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(
      r.headers()[header::CONTENT_SECURITY_POLICY],
      if oauth {
        "default-src 'none'"
      } else {
        SECURITY_POLICY
      }
    );
    assert_eq!(
      r.headers().contains_key(header::LOCATION),
      oauth
    );
    if oauth {
      assert_eq!(
        r.headers()[header::LOCATION],
        "/apps/arc/oauth/authorize?step=2"
      );
    }
    assert_eq!(
      to_bytes(r.into_body(), 1024).await.unwrap(),
      format!("{method} {path}{QUERY}")
    );
  }
  let r =
    request(&app, Method::OPTIONS, "/apps/arc/api/v1/search")
      .await;
  assert_eq!(r.status(), StatusCode::NO_CONTENT);
  assert_eq!(
    r.headers()[header::ALLOW],
    "GET, HEAD, QUERY, OPTIONS"
  );
  assert_eq!(r.headers()["accept-query"], "application/json");
}

#[tokio::test]
async fn bearer_challenges_pass_through_unchanged() {
  const MCP: &str = "Bearer resource_metadata=\"https://example.test:8443/.well-known/oauth-protected-resource/apps/arc/api/v1/mcp\", error=\"invalid_token\"";
  const REST: &str = "Bearer error=\"invalid_token\"";
  let up = authority(Router::new().fallback(
    |req: Request| async move {
      assert_eq!(req.method(), Method::GET);
      let challenge = match req.uri().path() {
        "/internal/external/rest/principal" => REST,
        "/internal/external/mcp/principal" => MCP,
        _ => panic!("unexpected private route"),
      };
      (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, challenge)],
      )
    },
  ))
  .await;
  let app = mounted(&up, PATH);
  for (method, path, expected) in [
    (Method::QUERY, "/apps/arc/api/v1/external/search", REST),
    (Method::POST, "/apps/arc/api/v1/mcp", MCP),
  ] {
    let r = request(&app, method, path).await;
    assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(r.headers()[header::WWW_AUTHENTICATE], expected);
    assert_eq!(r.headers()[header::CACHE_CONTROL], "no-store");
  }
}

#[tokio::test]
async fn authorization_errors_relay_every_vary_and_preserve_the_representation()
 {
  let up = authority(Router::new().fallback(
    |req: Request| async move {
      assert_eq!(req.uri().path(), "/oauth/authorize");
      let accept = req
        .headers()
        .get_all(header::ACCEPT)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect::<Vec<_>>();
      assert_eq!(
        accept,
        ["application/json;q=0.2", "text/html"]
      );
      (
        StatusCode::SERVICE_UNAVAILABLE,
        [
          (header::CONTENT_TYPE, "text/html; charset=utf-8"),
          (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'",
          ),
          (header::PRAGMA, "no-cache"),
        ],
        axum::response::AppendHeaders([
          (header::VARY, "Origin"),
          (header::VARY, "Accept"),
        ]),
        "authority response",
      )
    },
  ))
  .await;
  for mount in ["", PATH] {
    for method in [Method::GET, Method::POST] {
      let req = Request::builder()
        .uri(format!("{mount}/oauth/authorize"))
        .method(method)
        .header(header::ACCEPT, "application/json;q=0.2")
        .header(header::ACCEPT, "text/html")
        .body(Body::empty())
        .unwrap();
      let r = mounted(&up, mount).oneshot(req).await.unwrap();
      assert_eq!(r.status(), 503);
      let h = r.headers();
      assert_eq!(
        h[header::CONTENT_TYPE],
        "text/html; charset=utf-8"
      );
      assert_eq!(h[header::PRAGMA], "no-cache");
      assert_eq!(
        h[header::CONTENT_SECURITY_POLICY],
        "default-src 'none'"
      );
      let vary = h
        .get_all(header::VARY)
        .iter()
        .map(|v| v.to_str().unwrap())
        .collect::<Vec<_>>();
      assert_eq!(vary, ["Origin", "Accept"]);
      assert_eq!(
        to_bytes(r.into_body(), 128).await.unwrap(),
        "authority response"
      );
    }
  }
}

#[tokio::test]
async fn only_authorization_get_and_post_negotiate_local_errors()
 {
  let State(up) =
    tests::test_upstream("127.0.0.1:0".parse().unwrap());
  for mount in ["", PATH] {
    let app = mounted(&up, mount);
    for (method, path, status, reason, error) in [
      (
        Method::GET,
        "/oauth/authorize",
        502,
        Some("unavailable"),
        "unavailable",
      ),
      (
        Method::POST,
        "/oauth/authorize",
        502,
        Some("result_unknown"),
        "unavailable",
      ),
      (
        Method::POST,
        "/oauth/authorize",
        413,
        Some("request_invalid"),
        "invalid_request",
      ),
      (Method::POST, "/oauth/token", 502, None, "unavailable"),
      (
        Method::POST,
        "/oauth/revoke",
        413,
        None,
        "invalid_request",
      ),
    ] {
      for accept in ["text/html", "*/*", "application/json"] {
        let body = if status == 413 {
          Body::from(vec![1u8; SMALL_REQUEST_LIMIT + 1])
        } else {
          Body::empty()
        };
        let req = Request::builder()
          .uri(format!("{mount}{path}?state=PRIVATE_MARKER"))
          .method(method.clone())
          .header(header::ACCEPT, accept)
          .header("x-request-id", "PRIVATE_MARKER")
          .body(body)
          .unwrap();
        let r = app.clone().oneshot(req).await.unwrap();
        assert_eq!(r.status(), status);
        let h = r.headers();
        assert!(!h.contains_key(header::LOCATION));
        assert_eq!(h[header::CACHE_CONTROL], "no-store");
        assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(
          h[header::X_CONTENT_TYPE_OPTIONS],
          "nosniff"
        );
        let html = reason.is_some() && accept == "text/html";
        if reason.is_some() {
          assert_eq!(h[header::VARY], "Accept");
          assert_eq!(h[header::PRAGMA], "no-cache");
          let csp = h[header::CONTENT_SECURITY_POLICY]
            .to_str()
            .unwrap();
          assert!(csp.contains("default-src 'none'"));
          assert!(!csp.contains("unsafe-inline"));
          assert_eq!(csp.contains("style-src 'sha256-"), html);
        } else {
          assert!(!h.contains_key(header::VARY));
        }
        let media = if html {
          "text/html; charset=utf-8"
        } else {
          "application/json"
        };
        assert_eq!(h[header::CONTENT_TYPE], media);
        let body =
          to_bytes(r.into_body(), 32 * 1024).await.unwrap();
        let text = std::str::from_utf8(&body).unwrap();
        if let Some(reason) = reason.filter(|_| html) {
          assert!(
            text.contains(&format!("<code>{reason}</code>"))
          );
          assert!(text.contains(&format!("href=\"{mount}/\"")));
          assert!(!text.contains("PRIVATE_MARKER"));
          assert!(!text.contains("http-equiv=\"refresh\""));
        } else {
          assert_eq!(text, format!(r#"{{"error":"{error}"}}"#));
        }
      }
    }
  }
}
