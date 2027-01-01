use super::*;
use axum::{
  body::to_bytes,
  http::{HeaderMap, HeaderValue, header},
};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::{
  future::Future,
  pin::pin,
  task::{Context, Poll, Waker},
};

fn accepts(lines: &[&str]) -> bool {
  let mut headers = HeaderMap::new();
  for line in lines {
    headers.append(header::ACCEPT, line.parse().unwrap());
  }
  prefers_html(&headers)
}

#[test]
fn accept_uses_quality_after_specificity() {
  assert!(!accepts(&[]));
  for (value, html) in [
    ("text/html", true),
    ("text/html,application/xhtml+xml,*/*;q=0.8", true),
    (
      "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
      true,
    ),
    ("application/json", false),
    ("application/xhtml+xml", false),
    ("*/*", false),
    ("text/*", true),
    ("text/html;q=0.5,application/json", false),
    ("application/json;q=0.1,text/html;q=0.101", true),
    ("text/html,*/*", true),
    ("*/*,text/html", true),
    ("text/html,application/*", true),
    ("text/html,application/json", false),
    ("application/json,text/html", false),
    ("text/*,application/*", false),
    ("text/*,*/*", false),
    ("text/html;q=0,*/*", false),
    ("application/json;q=0,text/html", true),
    ("text/html;q=0,application/json;q=0,*/*", false),
    ("text/html;q=0.1,text/*;q=0.9,*/*;q=0.5", false),
    (
      "application/json;q=0.1,application/*;q=0.9,text/*;q=0.5",
      true,
    ),
    ("text/*;q=0,*/*;q=1", false),
    ("application/*;q=0,*/*;q=1", true),
    ("TEXT/HTML ; Q=1.000, application/JSON;q=0.999", true),
    ("text/html;q=0.001,*/*;q=0.", true),
    ("text/html;q=1.,APPLICATION/JSON", false),
  ] {
    assert!(accepts(&[value]) == html, "Accept {value}");
  }
}

#[test]
fn accept_combines_field_lines_and_rejects_conflicts() {
  assert!(accepts(&["application/json;q=0.1", "text/html"]));
  assert!(accepts(&["text/html", "application/json;q=0.1"]));
  assert!(accepts(&["text/html", "TEXT/HTML;Q=1.0"]));
  assert!(!accepts(&["text/html", "TEXT/HTML;Q=0"]));
  assert!(!accepts(&["text/html;q=0", "text/html"]));
  assert!(!accepts(&["text/html", "*/*;q=0", "*/*;q=0.5"]));
  assert!(!accepts(&[
    "text/html",
    "text/plain;q=0.3,Text/Plain;q=0.4"
  ]));
  assert!(!accepts(&["text/html", "invalid"]));
  assert!(accepts(&[
    ",\ttext/HTML ;\tq=0.50,,",
    "application/json;q=0.1"
  ]));
}

#[test]
fn accept_accounts_for_parameters_and_quoted_delimiters() {
  assert!(accepts(&[r#"text/html; charset="UTF-8""#]));
  assert!(!accepts(&["text/html;charset=iso-8859-1"]));
  assert!(!accepts(&[
    "text/html;level=1,application/json;q=0.1"
  ]));
  assert!(!accepts(&[
    "text/html, text/html;charset=utf-8;q=0"
  ]));
  assert!(accepts(&["text/html;q=0, text/html;charset=utf-8"]));
  assert!(accepts(&[
    "text/html,application/json;charset=utf-8"
  ]));
  assert!(accepts(&[r#"text/plain;note="a,;\",b",text/html"#]));
  assert!(!accepts(&[r#"text/plain;note="a,text/html,b""#]));
  assert!(!accepts(&[
    "text/html; charset=UTF-8",
    r#"TEXT/HTML;CHARSET="utf-8";q=0"#
  ]));
}

#[test]
fn malformed_accept_falls_back_to_json_even_with_html() {
  for bad in [
    "text",
    "text/",
    "/html",
    "*/html",
    "text /html",
    "text/html extra",
    "text/html;q",
    "text/html;q=",
    "text/html;q=0.8;q=0.8",
    "text/html;q=1.001",
    "text/html;q=0.0000",
    "text/html;q=1.0000",
    "text/html;q=2",
    "text/html;q=-0",
    "text/html;q=+1",
    "text/html;q=.8",
    "text/html;q=01",
    "text/html;q=NaN",
    "text/html;q=1e0",
    "text/html;q=0.5x",
    "text/html;q =1",
    "text/html;q= 1",
    r#"text/html;q="1""#,
    r#"text/html;note="unterminated"#,
    "text/html;name=",
    "text/html;=value",
    "text/html;foo=a;Foo=b",
  ] {
    assert!(!accepts(&["text/html", bad]), "Accept {bad}");
  }
  let mut headers = HeaderMap::new();
  headers.insert(
    header::ACCEPT,
    HeaderValue::from_static("text/html"),
  );
  headers.append(
    header::ACCEPT,
    HeaderValue::from_bytes(&[0xff]).unwrap(),
  );
  assert!(!prefers_html(&headers));
}

fn html(problem: &Problem<'_>) -> String {
  let response = problem.render();
  assert_eq!(response.status(), problem.status);
  assert_eq!(
    response.headers()[header::CONTENT_TYPE],
    "text/html; charset=utf-8"
  );
  assert!(!response.headers().contains_key(header::LOCATION));
  // The page is a single in-memory body and needs no async runtime.
  let mut bytes =
    pin!(to_bytes(response.into_body(), 64 * 1024));
  let mut context = Context::from_waker(Waker::noop());
  let Poll::Ready(Ok(bytes)) =
    bytes.as_mut().poll(&mut context)
  else {
    panic!("expected an in-memory error page");
  };
  let body = String::from_utf8(bytes.to_vec()).unwrap();
  assert!(body.contains(r#"<section class="panel error""#));
  assert!(body.contains(
    "<details><summary>問い合わせ情報を表示</summary>"
  ));
  assert!(body.contains(&format!(
    "<dt>処理</dt><dd>{}</dd>",
    problem.step.label()
  )));
  assert!(body.contains(&format!(
    "<code>{}</code>（HTTP {}）",
    problem.error,
    problem.status.as_u16()
  )));
  assert!(body.contains("<dt>開発者の確認点</dt><dd>"));
  assert!(!body.contains("http-equiv="));
  assert!(!body.contains("<form"));
  assert!(!body.contains("<script"));
  assert_eq!(body.matches("href=").count(), 1);
  assert!(body.contains(&format!(
    r#"href="{}/">SousARC を開く</a>"#,
    problem.mount
  )));
  body
}

#[test]
fn diagnostics_show_only_public_details() {
  let trace = "0123456789abcdef0123456789abcdef";
  let mut problem = Problem {
    step: Step::Client,
    reason: Reason::ClientAuthMethod,
    status: StatusCode::BAD_REQUEST,
    error: "invalid_client",
    mount: "/docs",
    inquiry: Some(trace.parse().unwrap()),
  };
  let body = html(&problem);
  assert!(body.contains("連携先の確認"));
  assert!(body.contains("連携を開始できませんでした"));
  assert!(
    body.contains("アカウントの設定を変える必要はありません")
  );
  assert!(body.contains("CIMD の認証方式の一覧と単数形の整合"));
  assert!(body.contains("<code>client_auth_method</code>"));
  assert!(body.contains(&format!(
    "<dt>問い合わせ ID</dt><dd><code>{trace}</code></dd>"
  )));
  assert_eq!(body.matches(trace).count(), 1);
  for private in [
    "client_id=",
    "redirect_uri=",
    "state=",
    "Cookie:",
    "token=",
    "client_secret",
    "CimdMethodInvalid",
    "CimdMethodConflict",
    "CimdMethodUnsupported",
    "CimdSecret",
    "exception",
  ] {
    assert!(!body.contains(private));
  }
  problem.inquiry = None;
  problem.mount = "";
  let body = html(&problem);
  assert!(!body.contains("問い合わせ ID"));
  assert!(!body.contains(trace));
}

#[test]
fn guidance_matches_reason_and_recovery_action() {
  use Reason::*;
  use StatusCode as Status;
  use Step::*;
  for (step, reason, status, error, code, action) in [
    (
      Request,
      RequestIncomplete,
      Status::BAD_REQUEST,
      "invalid_request",
      "request_incomplete",
      "アプリの設定を開き",
    ),
    (
      Request,
      RequestInvalid,
      Status::BAD_REQUEST,
      "invalid_request",
      "request_invalid",
      "接続をやり直して",
    ),
    (
      Client,
      ClientIdInvalid,
      Status::BAD_REQUEST,
      "invalid_client",
      "client_id_invalid",
      "アプリの提供元",
    ),
    (
      Client,
      MetadataUnavailable,
      Status::SERVICE_UNAVAILABLE,
      "temporarily_unavailable",
      "metadata_unavailable",
      "しばらく待ち",
    ),
    (
      Client,
      MetadataUnverified,
      Status::BAD_REQUEST,
      "invalid_client",
      "metadata_unverified",
      "アプリの提供元",
    ),
    (
      Client,
      RedirectInvalid,
      Status::BAD_REQUEST,
      "invalid_client",
      "redirect_invalid",
      "戻り先 URL の構文",
    ),
    (
      Client,
      RedirectMismatch,
      Status::BAD_REQUEST,
      "invalid_client",
      "redirect_mismatch",
      "CIMD の登録値の照合",
    ),
    (
      Request,
      ResourceInvalid,
      Status::BAD_REQUEST,
      "invalid_target",
      "resource_invalid",
      "アプリで接続先を確認",
    ),
    (
      Request,
      ScopeInvalid,
      Status::BAD_REQUEST,
      "invalid_scope",
      "scope_invalid",
      "必要な権限を確認",
    ),
    (
      Consent,
      SessionRequired,
      Status::UNAUTHORIZED,
      "login_required",
      "session_required",
      "SousARC にログイン",
    ),
    (
      Consent,
      ConsentUnverified,
      Status::FORBIDDEN,
      "access_denied",
      "consent_unverified",
      "新しい同意画面",
    ),
    (
      Consent,
      TargetUnverified,
      Status::FORBIDDEN,
      "access_denied",
      "target_unverified",
      "前の画面に戻り",
    ),
    (
      Client,
      Busy,
      Status::TOO_MANY_REQUESTS,
      "temporarily_unavailable",
      "busy",
      "時間をおいて",
    ),
    (
      Consent,
      Unavailable,
      Status::SERVICE_UNAVAILABLE,
      "temporarily_unavailable",
      "unavailable",
      "接続をやり直して",
    ),
    (
      Consent,
      ResultUnknown,
      Status::SERVICE_UNAVAILABLE,
      "temporarily_unavailable",
      "result_unknown",
      "再送しないでください",
    ),
    (
      Relay,
      RequestInvalid,
      Status::BAD_REQUEST,
      "invalid_request",
      "request_invalid",
      "中継する前",
    ),
    (
      Relay,
      RequestInvalid,
      Status::PAYLOAD_TOO_LARGE,
      "invalid_request",
      "request_invalid",
      "接続をやり直して",
    ),
    (
      Relay,
      Unavailable,
      Status::BAD_GATEWAY,
      "unavailable",
      "unavailable",
      "認可サーバーから応答を受け取れませんでした",
    ),
    (
      Relay,
      ResultUnknown,
      Status::BAD_GATEWAY,
      "unavailable",
      "result_unknown",
      "再送しないでください",
    ),
  ] {
    let body = html(&Problem {
      step,
      reason,
      status,
      error,
      mount: "/docs",
      inquiry: None,
    });
    assert!(body.contains(&format!(
      "<dt>理由コード</dt><dd><code>{code}</code></dd>"
    )));
    assert!(body.contains(action), "{code}");
    assert!(!body.contains("問い合わせ ID"));
    assert_eq!(
      body.contains("前の画面に戻り"),
      reason == TargetUnverified
    );
    if reason == ConsentUnverified {
      assert!(body.contains("期限が切れた場合"));
    }
    if step == Relay && reason != ResultUnknown {
      assert!(body.contains("接続をやり直して"));
    }
    if reason == ResultUnknown {
      assert!(!body.contains("やり直し"));
      assert!(body.contains("確定記録を先に照合"));
    }
  }
}
