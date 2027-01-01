use super::{
  browser::{Failure, PageResult},
  cimd, tokens, *,
};
use crate::{
  crypto::{hash, is_token, token},
  records::{Account, Session, account_key, session_key},
  router::{SESSION_COOKIE, cookie_hash, only_header},
};
use axum::{
  Form, extract::rejection::FormRejection, http::Uri,
};
use sousarc_logging::Stage;
use sousarc_model::external::{GrantTarget, TargetKind};
use sousarc_oauth_ui::problem::{Reason, Step};
use sousarc_oauth_ui::{Screen, escape, page};
use std::{collections::HashMap, sync::Mutex};
use url::Url;

const CONSENT_TTL: u64 = 600;
const ARROW: &str = r#"<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 12h15m-6-6 6 6-6 6"/></svg>"#;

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

pub(super) async fn authorize(
  s: &OAuth,
  uri: Uri,
  headers: &HeaderMap,
  q: Authorization,
) -> PageResult {
  if uri.to_string().len() > 8192
    || q.state.as_ref().is_some_and(|s| s.len() > 1024)
  {
    return Err(Error::Request.into());
  }
  if q.response_type != "code" {
    return Err(Error::ResponseType.into());
  }
  if q
    .response_mode
    .as_deref()
    .is_some_and(|mode| mode != "query")
    || q.code_challenge_method != "S256"
    || !is_token::<32>(&q.code_challenge)
  {
    return Err(Error::Request.into());
  }
  let client_url =
    cimd::identifier(&q.client_id).map_err(|e| {
      Failure::at(e, Step::Request, Reason::ClientIdInvalid)
    })?;
  let redirect =
    cimd::redirect_url(&q.redirect_uri).map_err(|e| {
      Failure::at(e, Step::Request, Reason::RedirectInvalid)
    })?;
  let path = resource_path(&s.auth, &q.resource)?;
  let scopes =
    Scopes::parse(q.scope.as_deref().unwrap_or(READ))?;
  if path == MCP && scopes.write {
    return Err(Error::Scope.into());
  }
  let mount = s.auth.public_path();
  let authorize_path = format!("{mount}/oauth/authorize");
  let browser = match Browser::load(&s.auth, headers).await {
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
        Screen::Login,
        "SousARC にログイン",
        &format!(
          r#"<p class="sub">連携に使うアカウントを確認します。ログイン後は、開いたタブで連携先と権限を確認してください。</p>
<div class="actions">
  <a class="call primary" href="{}" target="_blank" rel="noopener noreferrer">ログインする（新しいタブ）<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M13 4h7v7m-1-6-9 9m-1-9H5a1 1 0 0 0-1 1v13a1 1 0 0 0 1 1h13a1 1 0 0 0 1-1v-4"/></svg></a>
  <a class="call" href="{}">ログイン済みのアカウントで続ける{ARROW}</a>
</div>
<p class="hint">新しいタブでのログインと同意画面への自動復帰には JavaScript が必要です。</p>
<p class="tip">ここではまだアクセス権は付与されません。連携に心当たりがない場合は、このタブを閉じてください。</p>"#,
          escape(&home),
          escape(&return_to)
        ),
      ));
    }
    other => other?,
  };
  let client = s
    .clients
    .get(&q.client_id)
    .await
    .map_err(Failure::metadata)?;
  if !client.permits(&q.redirect_uri) {
    return Err(Failure::at(
      Error::RedirectMismatch,
      Step::Client,
      Reason::RedirectMismatch,
    ));
  }
  client.check_scope(scopes).map_err(|e| {
    Failure::at(e, Step::Client, Reason::ScopeInvalid)
  })?;
  let refresh = client.refresh();
  let renewal = if refresh {
    format!(
      "<dt>継続アクセス</dt><dd>最長{}日間、再度の同意なしにアクセスを更新できます。</dd>",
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
  let image_text = if scopes.images {
    "<br>画像の読み取り（原本・縮小版）"
  } else {
    ""
  };
  let batch_text = if scopes.batch_export {
    "<br>文書の一括取得"
  } else {
    ""
  };
  let resource = if path == MCP { "MCP" } else { "REST" };
  let nonce = token::<32>()?;
  // The first submit button is the implicit Enter target. Disable it
  // so both decisions require explicit activation, even without CSS.
  let body = format!(
    r#"<p class="sub">アカウント <bdi>{account}</bdi> で連携します。アプリが申告した名前と、連携先のアドレスを確認してください。</p>
<dl class="data">
  <dt>連携先</dt><dd><strong><bdi>{name}</bdi></strong><br><bdi>{identifier}</bdi></dd>
  <dt>登録済みの戻り先</dt><dd><bdi>{origin}</bdi></dd>
  <dt>アクセス先</dt><dd>{resource}　<bdi>{resource_path}</bdi></dd>
  <dt>要求された権限</dt><dd><strong>{scope_text}</strong>{image_text}{batch_text}</dd>
  {renewal}
</dl>
<form method="post" action="{action}">
  <input type="hidden" name="consent" value="{consent}">
  <button type="submit" disabled hidden></button>
  <fieldset>
    <legend>許可する対象</legend>
    <div class="fields">
      <label>対象の種類<select name="kind"><option value="book">Book</option><option value="workshop">Workshop</option></select></label>
      <label>対象の UUID<input name="key" required maxlength="36" autocomplete="off" spellcheck="false" aria-describedby="uuid-hint"></label>
    </div>
    <p class="hint" id="uuid-hint">UUID は小文字・ハイフン付きで入力してください。</p>
  </fieldset>
  <div class="actions split">
    <button class="call primary" type="submit" name="decision" value="allow">この対象へのアクセスを許可</button>
    <button class="call" type="submit" name="decision" value="deny" formnovalidate>拒否</button>
  </div>
</form>"#,
    account = escape(&browser.account.user.id),
    name = escape(&client.client_name),
    identifier = escape(client_url.as_str()),
    origin = escape(&redirect.origin().ascii_serialization()),
    resource_path = escape(&format!("{mount}{path}")),
    action = escape(&authorize_path),
    consent = escape(&nonce)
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
    return Err(Error::Busy.into());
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
  Ok(page(Screen::Consent, "外部連携の許可", &body))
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
  s: &OAuth,
  headers: &HeaderMap,
  form: std::result::Result<Form<Decision>, FormRejection>,
) -> PageResult {
  if only_header(headers, header::ORIGIN)
    != Some(s.auth.public_origin())
  {
    return Err(Error::Forbidden.into());
  }
  form_media(headers)?;
  let Form(d) = form.map_err(|_| Error::Request)?;
  if !is_token::<32>(&d.consent) {
    return Err(Error::Forbidden.into());
  }
  let browser = Browser::load(&s.auth, headers).await?;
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
      let invalid_target = || {
        Failure::at(
          Error::Request,
          Step::Consent,
          Reason::TargetUnverified,
        )
      };
      let key = d.key.ok_or_else(invalid_target)?;
      let id = uuid::Uuid::parse_str(&key)
        .map_err(|_| invalid_target())?;
      if id.get_version_num() != 7 || id.to_string() != key {
        return Err(invalid_target());
      }
      let target = GrantTarget {
        kind: d.kind.ok_or_else(invalid_target)?,
        key,
      };
      if !sousarc_documents::grant_target_visible(
        &s.auth.0.store,
        &browser.account.user,
        &target,
      )
      .await?
      {
        return Err(Failure::at(
          Error::Forbidden,
          Step::Consent,
          Reason::TargetUnverified,
        ));
      }
      Some(target)
    }
    "deny" => {
      s.auth.classify(Operation::OauthDeny);
      None
    }
    _ => return Err(Error::Request.into()),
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
  let allowed = target.is_some();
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
      return Err(Error::Forbidden.into());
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
  let (screen, title, message) = if allowed {
    (
      Screen::Allowed(callback.as_str()),
      "アクセスを許可しました",
      "連携先で接続の完了を確認してください。",
    )
  } else {
    (
      Screen::Denied(callback.as_str()),
      "連携を拒否しました",
      "この操作による新しいアクセス権は付与されません。",
    )
  };
  Ok(page(
    screen,
    title,
    &format!(
      r#"<p class="sub">{message}</p>
<p class="fact">自動で切り替わらない場合は、下のボタンから <bdi>{}</bdi> に戻ってください。</p>
<div class="actions"><a class="call primary" rel="noreferrer" href="{}">連携先に戻る{ARROW}</a></div>"#,
      escape(&callback.origin().ascii_serialization()),
      escape(callback.as_str())
    ),
  ))
}
