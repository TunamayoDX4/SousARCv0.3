use super::{cimd, tokens, *};
use crate::{
  crypto::{hash, is_token, token},
  records::{Account, Session, account_key, session_key},
  router::{SESSION_COOKIE, cookie_hash, only_header},
};
use axum::{
  Form,
  extract::{
    OriginalUri, Query,
    rejection::{FormRejection, QueryRejection},
  },
  response::Html,
};
use sousarc_logging::Stage;
use sousarc_model::external::{GrantTarget, TargetKind};
use std::{collections::HashMap, sync::Mutex};
use url::Url;

const CONSENT_TTL: u64 = 600;

#[derive(Deserialize)]
pub(super) struct Authorization {
  response_type: String,
  client_id: String,
  redirect_uri: String,
  response_mode: Option<String>,
  state: Option<String>,
  scope: Option<String>,
  resource: String,
  code_challenge: String,
  code_challenge_method: String,
}

#[derive(Clone)]
struct Pending {
  request: tokens::Authorization,
  state: Option<String>,
  session_hash: String,
  expires: u64,
}
#[derive(Default)]
pub(super) struct Consents(Mutex<HashMap<String, Pending>>);

struct Browser {
  session_hash: String,
  session: Stored<Session>,
  account: Stored<Account>,
}

impl Browser {
  async fn load(
    auth: &Auth,
    headers: &HeaderMap,
  ) -> Result<Self> {
    let session_hash = cookie_hash(headers, SESSION_COOKIE)
      .ok_or(Error::Login)?;
    let session: Stored<Session> =
      read(auth, session_key(&session_hash), Error::Login)
        .await?;
    let account: Stored<Account> =
      read(auth, account_key(&session.id), Error::Login)
        .await?;
    if session.expires <= now()
      || account.generation != session.generation
      || account.user.id != session.id
    {
      return Err(Error::Login);
    }
    Ok(Self {
      session_hash,
      session,
      account,
    })
  }
}

fn escape(text: &str) -> String {
  text
    .replace('&', "&amp;")
    .replace('<', "&lt;")
    .replace('>', "&gt;")
    .replace('"', "&quot;")
    .replace('\'', "&#39;")
}
fn page(title: &str, body: String) -> Response {
  // Browsers suppress Origin on form POSTs under no-referrer. Send only
  // the origin (never the authorization query) when this document navigates.
  Html(format!("<!doctype html><html lang=\"ja\"><meta charset=utf-8><meta name=referrer content=strict-origin><meta name=viewport content=\"width=device-width, initial-scale=1\"><title>{title} · SousARC</title><main><h1>{title}</h1>{body}</main></html>")).into_response()
}

pub(super) async fn authorize(
  RequestOAuth(s): RequestOAuth,
  OriginalUri(uri): OriginalUri,
  headers: HeaderMap,
  query: std::result::Result<
    Query<Authorization>,
    QueryRejection,
  >,
) -> Result<Response> {
  let Query(q) = query.map_err(|_| Error::Request)?;
  if uri.to_string().len() > 8192
    || q.state.as_ref().is_some_and(|s| s.len() > 1024)
  {
    return Err(Error::Request);
  }
  if q.response_type != "code" {
    return Err(Error::ResponseType);
  }
  if q
    .response_mode
    .as_deref()
    .is_some_and(|mode| mode != "query")
    || q.code_challenge_method != "S256"
    || !is_token::<32>(&q.code_challenge)
  {
    return Err(Error::Request);
  }
  let client_url = cimd::identifier(&q.client_id)?;
  let redirect = cimd::redirect_url(&q.redirect_uri)?;
  let path = resource_path(&s.auth, &q.resource)?;
  let scopes =
    Scopes::parse(q.scope.as_deref().unwrap_or(READ))?;
  if path == MCP && scopes.write {
    return Err(Error::Scope);
  }
  let mount = s.auth.public_path();
  let authorize_path = format!("{mount}/oauth/authorize");
  let browser = match Browser::load(&s.auth, &headers).await {
    Err(Error::Login) => {
      // A Strict session cookie may also be absent on the first cross-site
      // navigation. A same-site Continue link resumes this exact request.
      let return_to = format!(
        "{authorize_path}?{}",
        uri.query().ok_or(Error::Request)?
      );
      let home = format!(
        "{mount}/?{}",
        url::form_urlencoded::Serializer::new(String::new())
          .append_pair("oauth_return", &return_to)
          .finish()
      );
      s.auth.stage(Stage::Pending);
      return Ok(page(
        "SousARC にログイン",
        format!(
          "<p>ログインしてから、この画面で連携の対象と権限を確認してください。</p><p><a href=\"{}\" target=_blank rel=\"noopener noreferrer\">SousARC を開いてログイン（新しいタブ）</a></p><p><a href=\"{}\">ログイン済みのアカウントで続ける</a></p>",
          escape(&home),
          escape(&return_to)
        ),
      ));
    }
    other => other?,
  };
  let client = s.clients.get(&q.client_id).await?;
  if !client.permits(&q.redirect_uri) {
    return Err(Error::Client);
  }
  client.check_scope(scopes)?;
  let refresh = client.refresh();
  let renewal = if refresh {
    format!(
      "<dt>継続アクセス</dt><dd>このクライアントは、最長{}日間、再度の同意なしにアクセスを更新できます。</dd>",
      tokens::RENEWAL_DAYS
    )
  } else {
    String::new()
  };
  let scope_text = match (scopes.read, scopes.write) {
    (true, true) => "文書の読み取りと書き込み",
    (_, true) => "文書の書き込み",
    _ => "文書の読み取り",
  };
  let batch_text = if scopes.batch_export {
    "、文書の一括取得"
  } else {
    ""
  };
  let image_text = if scopes.images {
    "、画像の読み取り（原本・縮小版）"
  } else {
    ""
  };
  let nonce = token::<32>()?;
  let body = format!(
    r#"<p>アカウント <bdi>{}</bdi> で、次のクライアントにアクセスを許可します。</p>
<dl><dt>連携先</dt><dd><bdi>{}</bdi></dd><dt>登録済みの戻り先</dt><dd><bdi>{}</bdi></dd><dt>アクセス先</dt><dd>{mount}{path}</dd><dt>要求された権限</dt><dd>{}{image_text}{batch_text}</dd>{renewal}</dl>
<form method="post" action="{authorize_path}">
<input type="hidden" name="consent" value="{}">
<p><label>対象の種類 <select name="kind"><option value="book">Book</option><option value="workshop">Workshop</option></select></label></p>
<p><label>対象の UUID <input name="key" required maxlength="36" autocomplete="off" spellcheck="false"></label></p>
<button type="submit" name="decision" value="allow">この対象へのアクセスを許可</button>
<button type="submit" name="decision" value="deny" formnovalidate>拒否</button></form>"#,
    escape(&browser.account.user.id),
    escape(client_url.as_str()),
    escape(&redirect.origin().ascii_serialization()),
    scope_text,
    nonce
  );
  let mut pending =
    s.consents.0.lock().map_err(|_| Error::Service)?;
  let time = now();
  pending.retain(|_, p| p.expires > time);
  if pending.len() >= 4096
    || pending
      .values()
      .filter(|p| p.session_hash == browser.session_hash)
      .take(32)
      .count()
      >= 32
  {
    return Err(Error::Busy);
  }
  pending.insert(
    hash(&nonce),
    Pending {
      request: tokens::Authorization {
        account_id: browser.account.user.id.clone(),
        user_key: browser.account.user.key.clone(),
        generation: browser.account.generation,
        client_id: q.client_id,
        redirect: q.redirect_uri,
        resource: q.resource,
        scopes,
        challenge: q.code_challenge,
        refresh,
      },
      session_hash: browser.session_hash,
      state: q.state,
      expires: browser.session.expires.min(time + CONSENT_TTL),
    },
  );
  s.auth.stage(Stage::Accepted);
  Ok(page("外部連携の許可", body))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
  consent: String,
  decision: String,
  kind: Option<TargetKind>,
  key: Option<String>,
}

pub(super) async fn decide(
  RequestOAuth(s): RequestOAuth,
  headers: HeaderMap,
  form: std::result::Result<Form<Decision>, FormRejection>,
) -> Result<Response> {
  if only_header(&headers, header::ORIGIN)
    != Some(s.auth.public_origin())
  {
    return Err(Error::Forbidden);
  }
  form_media(&headers)?;
  let Form(d) = form.map_err(|_| Error::Request)?;
  if !is_token::<32>(&d.consent) {
    return Err(Error::Forbidden);
  }
  let browser = Browser::load(&s.auth, &headers).await?;
  let nonce = hash(&d.consent);
  let pending = s
    .consents
    .0
    .lock()
    .map_err(|_| Error::Service)?
    .get(&nonce)
    .filter(|p| {
      p.session_hash == browser.session_hash
        && p.expires > now()
        && p.request.user_key == browser.account.user.key
        && p.request.account_id == browser.account.user.id
        && p.request.generation == browser.account.generation
    })
    .cloned()
    .ok_or(Error::Forbidden)?;
  let target = match d.decision.as_str() {
    "allow" => {
      let key = d.key.ok_or(Error::Request)?;
      let id = uuid::Uuid::parse_str(&key)
        .map_err(|_| Error::Request)?;
      if id.get_version_num() != 7 || id.to_string() != key {
        return Err(Error::Request);
      }
      let target = GrantTarget {
        kind: d.kind.ok_or(Error::Request)?,
        key,
      };
      if !sousarc_documents::grant_target_visible(
        &s.auth.0.store,
        &browser.account.user,
        &target,
      )
      .await?
      {
        return Err(Error::Forbidden);
      }
      Some(target)
    }
    "deny" => {
      s.auth.classify(Operation::OauthDeny);
      None
    }
    _ => return Err(Error::Request),
  };
  // Claim after validation so a wrong target can be corrected with Back.
  s.consents
    .0
    .lock()
    .map_err(|_| Error::Service)?
    .remove(&nonce)
    .ok_or(Error::Forbidden)?;
  let mut callback = Url::parse(&pending.request.redirect)
    .map_err(|_| Error::Client)?;
  if let Some(target) = target {
    let mut batch = Batch::default();
    browser.session.check(&mut batch);
    browser.account.check(&mut batch);
    tokens::prune(&s.auth).await?;
    let grant_id = uuid::Uuid::now_v7().to_string();
    let code = tokens::stage_code(
      &mut batch,
      pending.request,
      target,
      grant_id,
    )?;
    if !s
      .auth
      .grant(
        batch,
        pending.expires.min(browser.session.expires),
        Operation::OauthConsent,
        &browser.account.user,
      )
      .await?
    {
      return Err(Error::Forbidden);
    }
    callback.query_pairs_mut().append_pair("code", &code);
  } else {
    s.auth.denied();
    callback
      .query_pairs_mut()
      .append_pair("error", "access_denied");
  }
  if let Some(state) = pending.state {
    callback.query_pairs_mut().append_pair("state", &state);
  }
  callback
    .query_pairs_mut()
    .append_pair("iss", s.auth.public_base());
  // A CSP form-action 'self' can block an HTTP redirect on the form POST.
  // Finish with a new, script-free document navigation and an accessible link.
  let callback = escape(callback.as_str());
  Ok(Html(format!(r#"<!doctype html><html lang="ja"><head><meta charset="utf-8"><meta http-equiv="refresh" content="0;url={callback}"><title>連携先に戻る · SousARC</title></head><body><main><a rel="noreferrer" href="{callback}">連携先に戻る</a></main></body></html>"#)).into_response())
}
