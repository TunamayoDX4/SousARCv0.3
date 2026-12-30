use crate::{
  Auth, User,
  config::{email_hint, normalize_email},
  crypto::{
    hash, is_token, matches_hash, token, verify_recovery,
  },
  records::*,
  router::{
    Cookies, EmailConfirmation, Error, PRE_COOKIE,
    ProfileUpdate, RecoveryEmail, RecoveryMethod,
    RecoveryStart, RecoveryVerify, RegisterStart, Result,
    SESSION_COOKIE, SignedIn, empty, set_cookie, valid_id,
    valid_name,
  },
};
use axum::{
  Json,
  http::StatusCode,
  response::{IntoResponse, Response},
};
use serde_json::json;
use sousarc_logging::{Code, Operation, Stage};
use sousarc_store::Batch;
use uuid::Uuid;

pub(crate) enum Active {
  Pre(Stored<Pre>),
  Session(Stored<Session>),
}

impl Active {
  pub fn expires(&self) -> u64 {
    match self {
      Self::Pre(pre) => pre.expires,
      Self::Session(session) => session.expires,
    }
  }

  pub fn check(&self, batch: &mut Batch) {
    match self {
      Self::Pre(pre) => pre.check(batch),
      Self::Session(session) => session.check(batch),
    }
  }

  pub fn consume_pre(&self, batch: &mut Batch) -> Result<()> {
    match self {
      Self::Pre(pre) => {
        pre.remove(batch);
        Ok(())
      }
      Self::Session(_) => Err(Error::Unavailable),
    }
  }

  pub fn matches_account(
    &self,
    id: &str,
    generation: Option<u64>,
  ) -> bool {
    match self {
      Self::Pre(_) => true,
      Self::Session(session) => {
        session.id == id
          && Some(session.generation) == generation
      }
    }
  }
}

pub(crate) struct IssuedSession {
  token: String,
  expires: u64,
}

impl IssuedSession {
  pub fn write_cookies(self, response: &mut Response) {
    set_cookie(response, PRE_COOKIE, "", 0);
    set_cookie(
      response,
      SESSION_COOKIE,
      &self.token,
      self.expires,
    );
  }
}

pub(crate) fn issue_session(
  batch: &mut Batch,
  account: &Account,
) -> Result<IssuedSession> {
  let token = token::<32>()?;
  let expires = now() + SESSION_TTL;
  let session = Session {
    id: account.user.id.clone(),
    generation: account.generation,
    expires,
  };
  insert(batch, session_key(&hash(&token)), &session)?;
  Ok(IssuedSession { token, expires })
}

pub(crate) struct IssuedPre {
  pub binding: Binding,
  token: String,
  pub expires: u64,
}

impl IssuedPre {
  pub fn new() -> Result<Self> {
    let token = token::<32>()?;
    Ok(Self {
      binding: Binding::Pre(hash(&token)),
      token,
      expires: now() + PRE_TTL,
    })
  }

  pub fn stage(
    &self,
    batch: &mut Batch,
    cookies: &Cookies,
  ) -> Result<()> {
    let Binding::Pre(hash) = &self.binding else {
      return Err(Error::Unavailable);
    };
    insert(
      batch,
      pre_key(hash),
      &Pre {
        expires: self.expires,
      },
    )?;
    if let Some(previous) = &cookies.pre {
      batch.writes.push((pre_key(previous), None));
    }
    Ok(())
  }

  pub fn write_cookie(self, response: &mut Response) {
    set_cookie(response, PRE_COOKIE, &self.token, self.expires);
  }
}

#[derive(Clone, Copy)]
pub(crate) enum Limit {
  SendEmail,
  VerifyEmail,
  Assertion,
}

impl Limit {
  fn key(self, subject: &str) -> String {
    match self {
      Self::SendEmail => {
        format!("auth/rate/send/{}", hash(subject))
      }
      Self::VerifyEmail => format!("auth/rate/email/{subject}"),
      Self::Assertion => {
        format!("auth/rate/assertion/{subject}")
      }
    }
  }

  fn max(self) -> u8 {
    match self {
      Self::SendEmail => 3,
      Self::VerifyEmail | Self::Assertion => 5,
    }
  }
}

fn new_email_token(
  value: &str,
  flow_expires: u64,
) -> EmailToken {
  EmailToken {
    hash: hash(value),
    expires: flow_expires.min(now() + EMAIL_TTL),
  }
}

fn verify_email_token(
  expected: Option<&EmailToken>,
  value: &str,
) -> Result<u64> {
  expected
    .filter(|token| {
      token.expires > now() && matches_hash(&token.hash, value)
    })
    .map(|token| token.expires)
    .ok_or(Error::InvalidProof)
}

pub(crate) fn ensure_flow_live(
  active: &Active,
  expires: u64,
) -> Result<u64> {
  let expires = expires.min(active.expires());
  if now() >= expires {
    Err(Error::InvalidFlow)
  } else {
    Ok(expires)
  }
}

impl Auth {
  pub(crate) async fn commit_before(
    &self,
    batch: Batch,
    expires: u64,
  ) -> Result<bool> {
    self
      .0
      .store
      .commit_before(batch, Some(expires))
      .await
      .map_err(|e| {
        if e
          .downcast_ref::<sousarc_logging::storage::DbFailure>()
          .is_some()
        {
          Error::from(e)
        } else {
          Error::Unknown
        }
      })
  }

  pub(crate) async fn active(
    &self,
    cookies: &Cookies,
    binding: &Binding,
  ) -> Result<Active> {
    match binding {
      Binding::Pre(hash) => {
        if cookies.pre.as_ref() != Some(hash) {
          return Err(Error::Forbidden);
        }
        let pre = crate::observation::quiet(load::<Pre>(
          &self.0.store,
          pre_key(hash),
        ))
        .await?
        .filter(|pre| pre.expires > now())
        .ok_or(Error::InvalidFlow)?;
        Ok(Active::Pre(pre))
      }
      Binding::Session(hash) => {
        if cookies.session.as_ref() != Some(hash) {
          return Err(Error::Forbidden);
        }
        let session = crate::observation::quiet(
          load::<Session>(&self.0.store, session_key(hash)),
        )
        .await?
        .filter(|session| session.expires > now())
        .ok_or(Error::Unauthenticated)?;
        Ok(Active::Session(session))
      }
    }
  }

  pub(crate) async fn account(
    &self,
    id: &str,
  ) -> Result<Option<Stored<Account>>> {
    Ok(
      crate::observation::quiet(load(
        &self.0.store,
        account_key(id),
      ))
      .await?,
    )
  }

  pub(crate) async fn account_at(
    &self,
    id: &str,
    generation: u64,
  ) -> Result<Stored<Account>> {
    self
      .account(id)
      .await?
      .filter(|account| {
        account.generation == generation
          && account.user.id == id
      })
      .ok_or(Error::InvalidFlow)
  }

  pub(crate) async fn session_account(
    &self,
    cookies: &Cookies,
  ) -> Result<(Binding, Active, Stored<Account>)> {
    let hash =
      cookies.session.as_ref().ok_or(Error::Unauthenticated)?;
    let binding = Binding::Session(hash.clone());
    let active = self.active(cookies, &binding).await?;
    let Active::Session(session) = &active else {
      return Err(Error::Unavailable);
    };
    let account = self
      .account(&session.id)
      .await?
      .filter(|account| {
        account.user.id == session.id
          && account.generation == session.generation
      })
      .ok_or(Error::Unauthenticated)?;
    if session.expires <= now() {
      return Err(Error::Unauthenticated);
    }
    Ok((binding, active, account))
  }

  pub(crate) async fn require_signed_out(
    &self,
    cookies: &Cookies,
  ) -> Result<()> {
    match self.session_account(cookies).await {
      Ok(_) => Err(Error::InvalidFlow),
      Err(Error::Unauthenticated) => Ok(()),
      Err(error) => Err(error),
    }
  }

  pub(crate) async fn read_flow(
    &self,
    id: &str,
    cookies: &Cookies,
  ) -> Result<(Stored<Flow>, Active)> {
    let flow = crate::observation::quiet(load::<Flow>(
      &self.0.store,
      flow_key(id),
    ))
    .await?
    .ok_or(Error::InvalidFlow)?;
    let active = self.active(cookies, &flow.binding).await?;
    ensure_flow_live(&active, flow.expires)?;
    if !active.matches_account(&flow.id, flow.generation) {
      return Err(Error::InvalidFlow);
    }
    Ok((flow, active))
  }

  async fn stage_limit(
    &self,
    batch: &mut Batch,
    limit: Limit,
    subject: &str,
  ) -> Result<u64> {
    let key = limit.key(subject);
    let stored = crate::observation::quiet(load::<Rate>(
      &self.0.store,
      key.clone(),
    ))
    .await?;
    let current = now();
    let mut rate = Rate {
      expires: current + RATE_WINDOW,
      count: 1,
    };
    if let Some(stored) = stored {
      if stored.expires > current {
        if stored.count >= limit.max() {
          return Err(Error::RateLimited(
            stored.expires - current,
          ));
        }
        rate = Rate {
          expires: stored.expires,
          count: stored.count + 1,
        };
      }
      stored.replace(batch, &rate)?;
    } else {
      insert(batch, key, &rate)?;
    }
    Ok(rate.expires)
  }

  pub(crate) async fn reserve_limit(
    &self,
    limit: Limit,
    subject: &str,
    expires: u64,
  ) -> Result<()> {
    for _ in 0..CAS_RETRIES {
      let mut batch = Batch::default();
      if now() >= expires {
        return Err(Error::InvalidFlow);
      }
      let window =
        self.stage_limit(&mut batch, limit, subject).await?;
      let work = crate::observation::Work::start(
        Operation::Auth,
        Stage::Attempt,
      );
      match self.commit_before(batch, expires.min(window)).await
      {
        Ok(true) => {
          work.success();
          return Ok(());
        }
        Ok(false) => {
          work.denied(Code::DbNotApplied);
          self.retry();
        }
        Err(error) => {
          work.failed(Code::DbUnavailable);
          return Err(error);
        }
      }
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn register_start(
    &self,
    cookies: Cookies,
    body: RegisterStart,
  ) -> Result<Response> {
    if !valid_id(&body.id) || !valid_name(&body.display_name) {
      return Err(Error::InvalidRequest);
    }
    let delivery = match (&self.0.mailer, body.email.as_deref())
    {
      (Some(mailer), Some(email)) => Some((
        mailer,
        normalize_email(email).ok_or(Error::InvalidRequest)?,
      )),
      (None, None) => None,
      _ => return Err(Error::InvalidRequest),
    };
    self.require_signed_out(&cookies).await?;
    let user = User {
      key: Uuid::now_v7().to_string(),
      id: body.id,
      display_name: body.display_name,
    };
    let flow_id = token::<32>()?;
    let pre = IssuedPre::new()?;
    let (email, proof, next_step) =
      if let Some((mailer, email)) = delivery {
        let email_token = token::<32>()?;
        let proof = new_email_token(&email_token, pre.expires);
        self
          .reserve_limit(
            Limit::SendEmail,
            &email,
            proof.expires,
          )
          .await?;
        mailer
          .send(
            &email,
            self.public_base(),
            &flow_id,
            &email_token,
          )
          .await?;
        (Some(email), Some(proof), "verify_email")
      } else {
        (None, None, "register_credential")
      };
    let expires = proof
      .as_ref()
      .map_or(pre.expires, |proof| proof.expires);
    let flow = Flow {
      binding: pre.binding.clone(),
      id: user.id.clone(),
      generation: None,
      expires: pre.expires,
      challenge: None,
      state: FlowState::Register {
        user,
        email,
        token: proof,
      },
    };

    let mut batch = Batch::default();
    pre.stage(&mut batch, &cookies)?;
    insert(&mut batch, flow_key(&flow_id), &flow)?;
    if self.commit_before(batch, expires).await? {
      let mut response = (
        StatusCode::ACCEPTED,
        Json(
          json!({ "flow_id": flow_id, "next_step": next_step }),
        ),
      )
        .into_response();
      pre.write_cookie(&mut response);
      return Ok(response);
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn register_email(
    &self,
    cookies: Cookies,
    body: EmailConfirmation,
  ) -> Result<Response> {
    if !is_token::<32>(&body.flow_id)
      || !is_token::<32>(&body.email_token)
    {
      return Err(Error::InvalidRequest);
    }
    let mut reserved = false;
    for _ in 0..CAS_RETRIES {
      let (flow, active) =
        self.read_flow(&body.flow_id, &cookies).await?;
      let mut next = flow.value.clone();
      let FlowState::Register { token, .. } = &mut next.state
      else {
        return Err(Error::InvalidFlow);
      };
      let expected =
        token.as_ref().ok_or(Error::InvalidFlow)?;
      if !reserved {
        self
          .reserve_limit(
            Limit::VerifyEmail,
            &flow.id,
            flow.expires.min(active.expires()),
          )
          .await?;
        reserved = true;
      }
      let expires =
        verify_email_token(Some(expected), &body.email_token)?;
      *token = None;
      let mut batch = Batch::default();
      active.check(&mut batch);
      flow.replace(&mut batch, &next)?;
      let flow_expires =
        ensure_flow_live(&active, flow.expires)?;
      if self
        .commit_before(batch, expires.min(flow_expires))
        .await?
      {
        return Ok(empty(StatusCode::OK));
      }
      self.retry();
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn recovery_start(
    &self,
    cookies: Cookies,
    body: RecoveryStart,
  ) -> Result<Response> {
    if !valid_id(&body.id) {
      return Err(Error::InvalidRequest);
    }
    self.require_signed_out(&cookies).await?;
    let email_delivery_enabled = self.0.mailer.is_some();
    let method =
      body.method.unwrap_or(if email_delivery_enabled {
        RecoveryMethod::EmailAndCode
      } else {
        RecoveryMethod::Code
      });
    let state = match method {
      RecoveryMethod::EmailAndCode
        if email_delivery_enabled =>
      {
        FlowState::RecoveryEmail { token: None }
      }
      RecoveryMethod::EmailAndCode => {
        return Err(Error::Unavailable);
      }
      RecoveryMethod::Code => FlowState::RecoveryCode,
    };
    let pre = IssuedPre::new()?;
    let flow_id = token::<32>()?;
    for _ in 0..CAS_RETRIES {
      let account = self.account(&body.id).await?;
      let flow = Flow {
        binding: pre.binding.clone(),
        id: body.id.clone(),
        generation: account
          .as_ref()
          .map(|account| account.generation),
        expires: pre.expires,
        challenge: None,
        state: state.clone(),
      };
      let mut batch = Batch::default();
      pre.stage(&mut batch, &cookies)?;
      insert(&mut batch, flow_key(&flow_id), &flow)?;
      if let Some(account) = &account {
        account.check(&mut batch);
      } else {
        batch.checks.push((account_key(&body.id), None));
      }
      let response = match method {
        RecoveryMethod::EmailAndCode => {
          let hint = match account
            .as_ref()
            .and_then(|account| account.email.as_deref())
          {
            Some(email) => email_hint(email),
            None => self.dummy_email_hint(&body.id).await?,
          };
          json!({
            "flow_id": flow_id,
            "next_step": "recovery_email",
            "email_hint": hint,
          })
        }
        RecoveryMethod::Code => json!({
          "flow_id": flow_id,
          "next_step": "recovery_code",
        }),
      };
      if self.commit_before(batch, pre.expires).await? {
        let mut response = Json(response).into_response();
        pre.write_cookie(&mut response);
        return Ok(response);
      }
      self.retry();
    }
    Err(Error::Unavailable)
  }

  async fn dummy_email_hint(&self, id: &str) -> Result<String> {
    // 未登録 ID のヒントは、再起動後や別の権威プロセスでも同じ値を返す。
    const KEY: &str = "auth/settings/recovery-hint-key";
    for _ in 0..CAS_RETRIES {
      let secret =
        match load::<[u8; 32]>(&self.0.store, KEY.to_owned())
          .await?
        {
          Some(secret) => secret.value,
          None => {
            let secret = crate::crypto::random::<32>()?;
            let mut batch = Batch::default();
            insert(&mut batch, KEY.to_owned(), &secret)?;
            if !self.0.store.commit(batch).await? {
              continue;
            }
            secret
          }
        };
      let key = aws_lc_rs::hmac::Key::new(
        aws_lc_rs::hmac::HMAC_SHA256,
        &secret,
      );
      let digest = aws_lc_rs::hmac::sign(&key, id.as_bytes());
      let prefix: String = digest.as_ref()[..3]
        .iter()
        .map(|byte| char::from(b'a' + byte % 26))
        .collect();
      let suffixes = ["com", "net", "org", "jp"];
      let suffix = suffixes
        [usize::from(digest.as_ref()[3]) % suffixes.len()];
      return Ok(format!("{prefix}******@******.{suffix}"));
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn recovery_email(
    &self,
    cookies: Cookies,
    body: RecoveryEmail,
  ) -> Result<Response> {
    if !is_token::<32>(&body.flow_id) {
      return Err(Error::InvalidRequest);
    }
    let email = normalize_email(&body.email)
      .ok_or(Error::InvalidRequest)?;
    let mut reserved = false;
    let email_token = token::<32>()?;
    for _ in 0..CAS_RETRIES {
      let (flow, active) =
        self.read_flow(&body.flow_id, &cookies).await?;
      if !matches!(flow.state, FlowState::RecoveryEmail { .. })
      {
        return Err(Error::InvalidFlow);
      }
      let mailer =
        self.0.mailer.as_ref().ok_or(Error::Unavailable)?;
      let account = match flow.generation {
        Some(generation) => {
          Some(self.account_at(&flow.id, generation).await?)
        }
        None => None,
      };
      if !reserved {
        self
          .reserve_limit(
            Limit::VerifyEmail,
            &flow.id,
            flow.expires.min(active.expires()),
          )
          .await?;
        reserved = true;
      }
      let Some(account) = account.filter(|account| {
        account.email.as_deref() == Some(email.as_str())
      }) else {
        return Ok(empty(StatusCode::ACCEPTED));
      };
      let mut next = flow.value.clone();
      let proof = new_email_token(&email_token, flow.expires);
      let proof_expires = proof.expires;
      next.state =
        FlowState::RecoveryEmail { token: Some(proof) };
      let mut batch = Batch::default();
      let window = self
        .stage_limit(&mut batch, Limit::SendEmail, &email)
        .await?;
      active.check(&mut batch);
      account.check(&mut batch);
      flow.replace(&mut batch, &next)?;
      let expires = ensure_flow_live(&active, flow.expires)?;
      if self
        .commit_before(
          batch,
          expires.min(proof_expires).min(window),
        )
        .await?
      {
        mailer
          .send(
            &email,
            self.public_base(),
            &body.flow_id,
            &email_token,
          )
          .await?;
        return Ok(empty(StatusCode::ACCEPTED));
      }
      self.retry();
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn recovery_verify(
    &self,
    cookies: Cookies,
    body: RecoveryVerify,
  ) -> Result<Response> {
    if !is_token::<32>(&body.flow_id)
      || body
        .email_token
        .as_deref()
        .is_some_and(|token| !is_token::<32>(token))
      || !is_token::<24>(&body.recovery_code)
    {
      return Err(Error::InvalidRequest);
    }
    let mut reserved = false;
    let mut verified = None;
    for _ in 0..CAS_RETRIES {
      let (flow, active) =
        self.read_flow(&body.flow_id, &cookies).await?;
      let email_proof = match &flow.state {
        FlowState::RecoveryEmail { token } => Some((
          token.as_ref(),
          body
            .email_token
            .as_deref()
            .ok_or(Error::InvalidRequest)?,
        )),
        FlowState::RecoveryCode => None,
        _ => return Err(Error::InvalidFlow),
      };
      if !reserved {
        self
          .reserve_limit(
            Limit::VerifyEmail,
            &flow.id,
            flow.expires.min(active.expires()),
          )
          .await?;
        reserved = true;
      }
      let proof_expires = match email_proof {
        Some((expected, value)) => {
          verify_email_token(expected, value)?
        }
        None => flow.expires,
      };
      let generation =
        flow.generation.ok_or(Error::InvalidProof)?;
      let account =
        self.account_at(&flow.id, generation).await?;
      if account.email.is_some() != email_proof.is_some() {
        return Err(Error::InvalidProof);
      }
      let (index, phc) = match &verified {
        Some(verified) => verified,
        None => {
          let hashes = account.recovery.clone();
          let code = body.recovery_code.clone();
          let index = self
            .secret_work(move || verify_recovery(hashes, &code))
            .await?
            .ok_or(Error::InvalidProof)?;
          verified
            .insert((index, account.recovery[index].clone()))
        }
      };
      if account.recovery.get(*index) != Some(phc) {
        return Err(Error::InvalidProof);
      }
      let mut updated = account.value.clone();
      updated.recovery[*index] = None;
      let mut next = flow.value.clone();
      next.expires =
        (now() + CHALLENGE_TTL).min(active.expires());
      next.state = FlowState::Replace;
      let mut batch = Batch::default();
      active.check(&mut batch);
      account.replace(&mut batch, &updated)?;
      flow.replace(&mut batch, &next)?;
      let expires = ensure_flow_live(&active, flow.expires)?;
      if self
        .grant(
          batch,
          expires.min(proof_expires).min(next.expires),
          Operation::RecoveryVerify,
          &account.user,
        )
        .await?
      {
        return Ok(empty(StatusCode::OK));
      }
      self.retry();
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn update_profile(
    &self,
    cookies: Cookies,
    body: ProfileUpdate,
  ) -> Result<Json<SignedIn>> {
    for _ in 0..CAS_RETRIES {
      let (_, active, account) =
        self.session_account(&cookies).await?;
      if !valid_name(&body.display_name) {
        return Err(Error::InvalidRequest);
      }
      let mut updated = account.value.clone();
      updated.user.display_name.clone_from(&body.display_name);
      let mut batch = Batch::default();
      active.check(&mut batch);
      account.replace(&mut batch, &updated)?;
      if self
        .grant(
          batch,
          active.expires(),
          Operation::AccountProfile,
          &account.user,
        )
        .await?
      {
        return Ok(Json(SignedIn {
          user: updated.user,
          recovery_codes: None,
        }));
      }
      self.retry();
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn logout(
    &self,
    cookies: Cookies,
  ) -> Result<Response> {
    let mut batch = Batch::default();
    if let Some(pre) = &cookies.pre {
      batch.writes.push((pre_key(pre), None));
    }
    if let Some(session) = &cookies.session {
      batch.writes.push((session_key(session), None));
    }
    if batch.writes.is_empty() {
      self.stage(Stage::Unchanged);
    } else if let Ok((_, active, account)) =
      self.session_account(&cookies).await
    {
      // A verified actor needs the same account and session at commit.
      // On a race, retry just the original deletion without attribution.
      let mut checked = batch.clone();
      active.check(&mut checked);
      account.check(&mut checked);
      if !self
        .revoke(
          checked,
          None,
          Operation::Logout,
          Some(&account.user),
          None,
        )
        .await?
      {
        self.retry();
        self.remove_cookies(batch).await?;
      }
    } else {
      self.remove_cookies(batch).await?;
    }
    let mut response = empty(StatusCode::OK);
    set_cookie(&mut response, PRE_COOKIE, "", 0);
    set_cookie(&mut response, SESSION_COOKIE, "", 0);
    Ok(response)
  }

  async fn remove_cookies(&self, batch: Batch) -> Result<()> {
    // Unknown, stale and expired cookies are always cleared. A missing
    // row is a no-op and cannot establish the identity of a session.
    let mut changed = false;
    for (key, _) in &batch.writes {
      let value =
        crate::observation::quiet(self.0.store.get(key)).await;
      if !matches!(value, Ok(None)) {
        changed = true;
        break;
      }
    }
    if !changed {
      self.stage(Stage::Unchanged);
      return Ok(());
    }
    if !self
      .revoke(batch, None, Operation::Logout, None, None)
      .await?
    {
      return Err(Error::Unavailable);
    }
    Ok(())
  }
}
