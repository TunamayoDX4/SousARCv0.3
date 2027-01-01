//! Exercise the rendered pages through the local OAuth router.
use super::*;
use aws_lc_rs::digest::{SHA256, digest};
use base64::{Engine, engine::general_purpose::STANDARD};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

// The templates escape angle brackets in attribute values. Match opening
// tags by name, then read attributes independently of order and quoting.
fn tags<'a>(
  html: &'a str,
  name: &'a str,
) -> impl Iterator<Item = &'a str> {
  html.split('<').skip(1).filter_map(move |part| {
    let (tag, _) = part.split_once('>')?;
    let attrs = tag.strip_prefix(name)?;
    (attrs.is_empty() || attrs.starts_with(char::is_whitespace))
      .then_some(attrs)
  })
}

fn attr<'a>(mut tag: &'a str, key: &str) -> Option<&'a str> {
  tag = tag.trim_start();
  while !tag.is_empty() {
    let end = tag
      .find(|c: char| c == '=' || c.is_ascii_whitespace())
      .unwrap_or(tag.len());
    let (name, rest) = tag.split_at(end);
    tag = rest.trim_start();
    let mut value = "";
    if let Some(rest) = tag.strip_prefix('=') {
      let rest = rest.trim_start();
      (value, tag) = match rest.chars().next()? {
        quote @ ('"' | '\'') => rest[1..].split_once(quote)?,
        _ => rest.split_at(
          rest.find(char::is_whitespace).unwrap_or(rest.len()),
        ),
      };
      tag = tag.trim_start();
    }
    if name == key {
      return Some(value);
    }
  }
  None
}

pub(super) fn assert_style(headers: &HeaderMap, html: &str) {
  assert_eq!(
    headers[header::CONTENT_TYPE],
    "text/html; charset=utf-8"
  );
  let css = between(html, "<style>", "</style>");
  let hash = STANDARD.encode(digest(&SHA256, css.as_bytes()));
  let csp = &headers[header::CONTENT_SECURITY_POLICY];
  assert_eq!(
    headers
      .get_all(header::CONTENT_SECURITY_POLICY)
      .iter()
      .count(),
    1
  );
  assert!(
    csp
      .to_str()
      .unwrap()
      .contains(&format!("style-src 'sha256-{hash}'"))
  );
}

fn assert_page(html: &str, title: &str) {
  assert!(html.starts_with("<!doctype html>"));
  assert_eq!(
    attr(tags(html, "html").next().unwrap(), "lang"),
    Some("ja")
  );
  let viewport = tags(html, "meta")
    .find(|tag| attr(tag, "name") == Some("viewport"))
    .unwrap();
  assert_eq!(
    attr(viewport, "content"),
    Some("width=device-width,initial-scale=1")
  );
  assert!(
    html.contains(&format!("<title>{title} · SousARC</title>"))
  );
  assert_eq!(tags(html, "main").count(), 1);
  assert_eq!(tags(html, "h1").count(), 1);
  let h1 = tags(html, "h1").next().unwrap();
  assert_eq!(attr(h1, "id"), Some("title"));
  assert!(html.contains(&format!(">{title}</h1>")));
  assert!(!html.contains("<script"));
  assert!(!html.contains("<nav"));
}

fn assert_strict_origin(html: &str) {
  let meta = tags(html, "meta")
    .find(|tag| attr(tag, "name") == Some("referrer"))
    .unwrap();
  assert_eq!(attr(meta, "content"), Some("strict-origin"));
}

pub(super) fn assert_login(
  html: &str,
  mount: &str,
  return_to: &str,
) {
  assert_page(html, "SousARC にログイン");
  assert_strict_origin(html);
  assert!(html.contains("ログインする（新しいタブ）"));
  assert!(html.contains("ログイン済みのアカウントで続ける"));
  assert!(html.contains("JavaScript が必要です"));
  assert_eq!(tags(html, "form").count(), 0);
  assert_eq!(tags(html, "input").count(), 0);
  let mut links = tags(html, "a");
  let login = links.next().unwrap();
  assert_eq!(attr(login, "target"), Some("_blank"));
  let rel = attr(login, "rel").unwrap();
  assert!(rel.split_whitespace().any(|v| v == "noopener"));
  assert!(rel.split_whitespace().any(|v| v == "noreferrer"));
  let query = form(&[("oauth_return", return_to)]);
  assert_eq!(
    attr(login, "href").unwrap(),
    format!("{mount}/?{query}")
  );
  let resume = links.next().unwrap();
  assert_eq!(attr(resume, "target"), None);
  assert_eq!(
    attr(resume, "href").unwrap(),
    return_to.replace('&', "&amp;").replace('\'', "&#39;")
  );
  assert!(links.next().is_none());
}

pub(super) fn consent_nonce(html: &str) -> &str {
  assert_page(html, "外部連携の許可");
  assert_strict_origin(html);
  let input = tags(html, "input")
    .find(|tag| attr(tag, "name") == Some("consent"))
    .unwrap();
  assert_eq!(attr(input, "type"), Some("hidden"));
  attr(input, "value").unwrap()
}

pub(super) fn result_callback(
  html: &str,
  allowed: bool,
) -> Url {
  if allowed {
    assert_page(html, "アクセスを許可しました");
    assert!(
      html.contains("連携先で接続の完了を確認してください。")
    );
  } else {
    assert_page(html, "連携を拒否しました");
    assert!(
      html.contains("新しいアクセス権は付与されません。")
    );
  }
  assert!(html.contains("連携先に戻る"));
  assert_eq!(tags(html, "form").count(), 0);
  assert_eq!(tags(html, "a").count(), 1);
  let link = tags(html, "a").next().unwrap();
  assert_eq!(attr(link, "rel"), Some("noreferrer"));
  assert_eq!(attr(link, "target"), None);
  let href = attr(link, "href").unwrap();
  let refresh = tags(html, "meta")
    .find(|tag| attr(tag, "http-equiv") == Some("refresh"))
    .unwrap();
  assert_eq!(
    attr(refresh, "content").unwrap(),
    format!("0;url={href}")
  );
  assert!(
    !tags(html, "meta")
      .any(|tag| attr(tag, "name") == Some("referrer"))
  );
  let raw = href.replace("&amp;", "&").replace("&#39;", "'");
  assert_eq!(href, sousarc_oauth_ui::escape(&raw));
  let url = Url::parse(&raw).unwrap();
  let origin = url.origin().ascii_serialization();
  assert!(html.contains(&format!("<bdi>{origin}</bdi>")));
  let body =
    between(html, "<body>", "</body>").replace(href, "");
  for (key, value) in url.query_pairs() {
    if matches!(key.as_ref(), "code" | "state")
      && !value.is_empty()
    {
      assert!(!body.contains(value.as_ref()));
    }
  }
  url
}

#[tokio::test]
async fn consent_identifies_the_app_and_requires_an_explicit_choice()
 {
  let f = BrowserTest::new().await;
  let mut client = metadata();
  client["client_name"] =
    json!("アプリ\u{202e}</bdi><script>'\"&</script>");
  f.remember(client);
  let uri = f.authorize_uri_for(
    RESOURCE,
    Some("documents:read documents:write images:read documents:batch-read"),
  );
  let (status, html) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 200);
  assert!(html.contains("アカウント <bdi>test</bdi>"));
  assert!(html.contains("<bdi>アプリ\u{202e}&lt;/bdi&gt;&lt;script&gt;&#39;&quot;&amp;&lt;/script&gt;</bdi>"));
  assert!(html.contains(&format!("<bdi>{CLIENT}</bdi>")));
  assert!(html.contains("<bdi>http://127.0.0.1:8765</bdi>"));
  assert!(html.contains("REST　<bdi>/api/v1/external</bdi>"));
  for item in [
    "文書の読み取りと書き込み",
    "画像の読み取り（原本・縮小版）",
    "文書の一括取得",
    "最長30日間、再度の同意なしにアクセスを更新できます。",
  ] {
    assert!(html.contains(item));
  }
  let form_tag = tags(&html, "form").next().unwrap();
  assert_eq!(attr(form_tag, "method"), Some("post"));
  assert_eq!(
    attr(form_tag, "action"),
    Some("/oauth/authorize")
  );
  let fieldset = between(&html, "<fieldset>", "</fieldset>");
  assert!(fieldset.contains("<legend>許可する対象</legend>"));
  assert!(fieldset.contains("<label>対象の種類<select"));
  assert!(fieldset.contains("<label>対象の UUID<input"));
  let kind = tags(fieldset, "select").next().unwrap();
  assert_eq!(attr(kind, "name"), Some("kind"));
  let options: Vec<_> = tags(fieldset, "option")
    .map(|tag| attr(tag, "value").unwrap())
    .collect();
  assert_eq!(options, ["book", "workshop"]);
  let key = tags(fieldset, "input").next().unwrap();
  assert_eq!(attr(key, "name"), Some("key"));
  assert_eq!(attr(key, "maxlength"), Some("36"));
  assert_eq!(attr(key, "autocomplete"), Some("off"));
  assert!(attr(key, "required").is_some());
  let hint = tags(fieldset, "p").next().unwrap();
  assert_eq!(attr(key, "aria-describedby"), attr(hint, "id"));
  assert!(attr(hint, "id").is_some());
  assert!(
    fieldset.contains("小文字・ハイフン付きで入力してください")
  );
  let buttons: Vec<_> = tags(&html, "button").collect();
  let [guard, allow, deny] = buttons.as_slice() else {
    panic!("unexpected buttons")
  };
  for button in &buttons {
    assert_eq!(attr(button, "type"), Some("submit"));
  }
  assert!(attr(guard, "hidden").is_some());
  assert!(attr(guard, "disabled").is_some());
  for button in [allow, deny] {
    assert_eq!(attr(button, "name"), Some("decision"));
    assert_eq!(attr(button, "hidden"), None);
    assert_eq!(attr(button, "disabled"), None);
  }
  assert_eq!(attr(allow, "value"), Some("allow"));
  assert_eq!(attr(allow, "formnovalidate"), None);
  assert_eq!(attr(deny, "value"), Some("deny"));
  assert!(attr(deny, "formnovalidate").is_some());
  assert!(html.contains("この対象へのアクセスを許可</button>"));
  assert!(html.contains("拒否</button>"));
  let nonce = consent_nonce(&html);
  let (status, _) = f
    .call(
      "/oauth/authorize",
      Some(&decision(nonce, "")),
      Some(&f.cookie),
      Some(ORIGIN),
    )
    .await;
  assert_eq!(status, 400);
  f.approve(nonce).await;
}

#[tokio::test]
async fn write_only_consent_and_denial_without_state() {
  let f = BrowserTest::new().await;
  let id = format!(
    "https://tools.example.org/A&B'{}",
    "a".repeat(2000)
  );
  let redirect =
    "https://tools.example.org/callback?first=1&second=2";
  let client = json!({
    "client_id": id,
    "client_name": "Tools",
    "redirect_uris": [redirect]
  });
  f.clients
    .remember(&id, serde_json::from_value(client).unwrap(), 300)
    .unwrap();
  let uri = format!(
    "/oauth/authorize?{}",
    form(&[
      ("client_id", &id),
      ("redirect_uri", redirect),
      ("response_type", "code"),
      ("code_challenge_method", "S256"),
      ("code_challenge", CHALLENGE),
      ("resource", RESOURCE),
      ("scope", WRITE),
    ])
  );
  let (status, html) =
    f.call(&uri, None, Some(&f.cookie), None).await;
  assert_eq!(status, 200);
  let escaped = id.replace('&', "&amp;").replace('\'', "&#39;");
  assert!(html.contains(&format!("<bdi>{escaped}</bdi>")));
  assert!(html.contains("文書の書き込み"));
  for item in
    ["読み取り", "一括取得", "継続アクセス", "最長30日間"]
  {
    assert!(!html.contains(item));
  }
  let deny =
    [("consent", consent_nonce(&html)), ("decision", "deny")];
  let (status, html) = f
    .call(
      "/oauth/authorize",
      Some(&deny),
      Some(&f.cookie),
      Some(ORIGIN),
    )
    .await;
  assert_eq!(status, 200);
  assert_eq!(
    result_callback(&html, false).as_str(),
    format!(
      "{redirect}&{}",
      form(&[("error", "access_denied"), ("iss", ORIGIN)])
    )
  );
}

#[tokio::test]
async fn login_preserves_the_largest_query_in_both_links() {
  let root = BrowserTest::new().await;
  let f = root.mounted("/apps/arc");
  let resource = format!("{ORIGIN}/apps/arc{MCP}");
  let base = format!(
    "{}&extra='",
    f.authorize_uri_for(&resource, Some(READ))
  );
  let uri = format!("{base}{}", "&".repeat(8192 - base.len()));
  let (status, html) = f
    .call_with_limit(&uri, None, None, None, 96 * 1024)
    .await;
  assert_eq!(status, 200);
  assert!(html.len() > 32 * 1024);
  assert_login(&html, "/apps/arc", &format!("/apps/arc{uri}"));
  let (status, _) =
    f.call(&format!("{uri}&"), None, None, None).await;
  assert_eq!(status, 400);
}
