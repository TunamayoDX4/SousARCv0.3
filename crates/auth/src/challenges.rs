use crate::{
  Auth, User,
  crypto::{
    decode, encode, hash, hash_secret, is_token,
    recovery_codes, token, valid_pin, verify_mldsa,
    verify_secret,
  },
  flows::{
    Active, IssuedPre, Limit, ensure_flow_live, issue_session,
  },
  records::*,
  router::{
    Cookies, CredentialsStart, Error, Finish, LoginStart,
    ReauthStart, Result, SignedIn, valid_id,
  },
};
use axum::{
  Json,
  http::StatusCode,
  response::{IntoResponse, Response},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sousarc_store::Batch;
use uuid::Uuid;
use webauthn_rs::prelude::{
  AuthenticationResult, Credential as WebauthnCredential,
  Passkey, PublicKeyCredential, RegisterPublicKeyCredential,
  WebauthnError,
};

#[derive(Deserialize)]
#[serde(tag = "method", deny_unknown_fields)]
enum CreateProof {
  #[serde(rename = "webauthn")]
  Webauthn { credential: Value },
  #[serde(rename = "ml-dsa-87")]
  MlDsa {
    public_key: String,
    signature: String,
    pin: String,
  },
}

#[derive(Deserialize)]
#[serde(tag = "method", deny_unknown_fields)]
enum GetProof {
  #[serde(rename = "webauthn")]
  Webauthn { credential: Value },
  #[serde(rename = "ml-dsa-87")]
  MlDsa {
    credential_id: String,
    signature: String,
    pin: String,
  },
}

fn passkeys(
  account: &Account,
) -> impl Iterator<Item = &Passkey> {
  account.credentials.iter().filter_map(|credential| {
    match credential {
      Credential::Webauthn(passkey) => Some(passkey.as_ref()),
      Credential::MlDsa { .. } => None,
    }
  })
}

fn mldsa_ids(account: &Account) -> Vec<String> {
  account
    .credentials
    .iter()
    .filter_map(|credential| match credential {
      Credential::Webauthn(_) => None,
      Credential::MlDsa { id, .. } => Some(id.clone()),
    })
    .collect()
}

fn mldsa_challenge(
  id: &str,
  purpose: Purpose,
  allowed: Vec<String>,
) -> Result<(ChallengeState, Value)> {
  let nonce = token::<32>()?;
  let response = json!({
      "challenge_id": id,
      "method": "ml-dsa-87",
      "nonce": nonce,
      "purpose": purpose.label(),
  });
  Ok((ChallengeState::MlDsa { nonce, allowed }, response))
}

fn credential_indexes(
  credential: &Credential,
) -> Result<[String; 2]> {
  let (id, key_hash) = match credential {
    Credential::Webauthn(passkey) => (
      encode(passkey.cred_id()),
      // 署名アルゴリズムの選択に依存しない形で公開鍵自体をハッシュする。
      hash(serde_json::to_vec(&passkey.get_public_key().key)?),
    ),
    Credential::MlDsa { id, .. } => (id.clone(), id.clone()),
  };
  Ok([credential_key(&id), public_key_index(&key_hash)])
}

fn creation_purpose(flow: &Flow) -> Result<Purpose> {
  match flow.state {
    FlowState::Register { token: None, .. } => {
      Ok(Purpose::Register)
    }
    FlowState::Add => Ok(Purpose::Add),
    FlowState::Replace => Ok(Purpose::Replace),
    _ => Err(Error::InvalidFlow),
  }
}

enum VerifiedAssertion {
  Webauthn(AuthenticationResult),
  MlDsa,
}

impl VerifiedAssertion {
  fn update(&self, account: &mut Account) -> Result<()> {
    let Self::Webauthn(result) = self else {
      return Ok(());
    };
    let key = account
      .credentials
      .iter_mut()
      .find_map(|credential| match credential {
        Credential::Webauthn(passkey)
          if passkey.cred_id() == result.cred_id() =>
        {
          Some(passkey)
        }
        _ => None,
      })
      .ok_or(Error::InvalidProof)?;
    let previous =
      WebauthnCredential::from(key.as_ref().clone()).counter;
    let current = result.counter();
    if (previous != 0 || current != 0) && current <= previous {
      return Err(Error::InvalidProof);
    }
    key
      .update_credential(result)
      .ok_or(Error::InvalidProof)?;
    Ok(())
  }
}

impl Auth {
  pub(crate) async fn login_start(
    &self,
    cookies: Cookies,
    body: LoginStart,
  ) -> Result<Response> {
    if !valid_id(&body.id) {
      return Err(Error::InvalidRequest);
    }
    self.require_signed_out(&cookies).await?;
    let pre = IssuedPre::new()?;
    let id = token::<32>()?;
    for _ in 0..CAS_RETRIES {
      let account = self
        .account(&body.id)
        .await?
        .ok_or(Error::InvalidProof)?;
      let (state, options) = self.assertion_challenge(
        &id,
        body.method,
        Purpose::Login,
        &account,
      )?;
      let challenge = Challenge {
        binding: pre.binding.clone(),
        id: body.id.clone(),
        generation: Some(account.generation),
        expires: (now() + CHALLENGE_TTL).min(pre.expires),
        purpose: Purpose::Login,
        flow_id: None,
        state,
      };
      let mut batch = Batch::default();
      account.check(&mut batch);
      pre.stage(&mut batch, &cookies)?;
      insert(&mut batch, challenge_key(&id), &challenge)?;
      if self.commit_before(batch, challenge.expires).await? {
        let mut response = Json(options).into_response();
        pre.write_cookie(&mut response);
        return Ok(response);
      }
    }
    Err(Error::Unavailable)
  }

  pub(crate) async fn reauth_start(
    &self,
    cookies: Cookies,
    body: ReauthStart,
  ) -> Result<Response> {
    let id = token::<32>()?;
    for _ in 0..CAS_RETRIES {
      let (binding, active, account) =
        self.session_account(&cookies).await?;
      let (state, options) = self.assertion_challenge(
        &id,
        body.method,
        Purpose::Reauth,
        &account,
      )?;
      let challenge = Challenge {
        binding,
        id: account.user.id.clone(),
        generation: Some(account.generation),
        expires: (now() + CHALLENGE_TTL).min(active.expires()),
        purpose: Purpose::Reauth,
        flow_id: None,
        state,
      };
      let mut batch = Batch::default();
      active.check(&mut batch);
      account.check(&mut batch);
      insert(&mut batch, challenge_key(&id), &challenge)?;
      if self.commit_before(batch, challenge.expires).await? {
        return Ok(Json(options).into_response());
      }
    }
    Err(Error::Unavailable)
  }

  fn assertion_challenge(
    &self,
    id: &str,
    method: Method,
    purpose: Purpose,
    account: &Account,
  ) -> Result<(ChallengeState, Value)> {
    match method {
      Method::Webauthn => {
        let keys: Vec<_> = passkeys(account).cloned().collect();
        if keys.is_empty() {
          return Err(Error::InvalidProof);
        }
        let (options, state) = self
          .0
          .webauthn
          .start_passkey_authentication(&keys)
          .map_err(|_| Error::Unavailable)?;
        Ok((
          ChallengeState::WebauthnGet(state),
          json!({
              "challenge_id": id, "method": "webauthn", "publicKey": options.public_key,
          }),
        ))
      }
      Method::MlDsa => {
        let ids = mldsa_ids(account);
        if ids.is_empty() {
          return Err(Error::InvalidProof);
        }
        mldsa_challenge(id, purpose, ids)
      }
    }
  }

  pub(crate) async fn credentials_start(
    &self,
    cookies: Cookies,
    body: CredentialsStart,
  ) -> Result<Response> {
    if !is_token::<32>(&body.flow_id) {
      return Err(Error::InvalidRequest);
    }
    let id = token::<32>()?;
    for _ in 0..CAS_RETRIES {
      let (flow, active) =
        self.read_flow(&body.flow_id, &cookies).await?;
      let purpose = creation_purpose(&flow)?;
      let account = self.flow_account(&flow).await?;
      let user = match (&flow.state, &account) {
        (FlowState::Register { user, .. }, None) => user,
        (_, Some(account)) => &account.user,
        _ => return Err(Error::Unavailable),
      };
      let (state, options) = match body.method {
        Method::Webauthn => {
          let exclude = account.as_ref().map(|account| {
            passkeys(account)
              .map(|passkey| passkey.cred_id().clone())
              .collect()
          });
          let (options, state) = self
            .0
            .webauthn
            .start_passkey_registration(
              user_key(user)?,
              &user.id,
              &user.display_name,
              exclude,
            )
            .map_err(|_| Error::Unavailable)?;
          (
            ChallengeState::WebauthnCreate(state),
            json!({
                "challenge_id": id, "method": "webauthn", "publicKey": options.public_key,
            }),
          )
        }
        Method::MlDsa => {
          mldsa_challenge(&id, purpose, Vec::new())?
        }
      };
      let challenge = Challenge {
        binding: flow.binding.clone(),
        id: flow.id.clone(),
        generation: flow.generation,
        expires: (now() + CHALLENGE_TTL).min(flow.expires),
        purpose,
        flow_id: Some(body.flow_id.clone()),
        state,
      };
      let mut next = flow.value.clone();
      let mut batch = Batch::default();
      if let Some(previous) = next.challenge.replace(id.clone())
      {
        batch.writes.push((challenge_key(&previous), None));
      }
      active.check(&mut batch);
      if let Some(account) = &account {
        account.check(&mut batch);
      }
      flow.replace(&mut batch, &next)?;
      insert(&mut batch, challenge_key(&id), &challenge)?;
      let expires =
        ensure_flow_live(&active, challenge.expires)?;
      if self.commit_before(batch, expires).await? {
        return Ok(Json(options).into_response());
      }
    }
    Err(Error::Unavailable)
  }

  async fn flow_account(
    &self,
    flow: &Flow,
  ) -> Result<Option<Stored<Account>>> {
    match flow.generation {
      Some(generation) => {
        Ok(Some(self.account_at(&flow.id, generation).await?))
      }
      None => Ok(None),
    }
  }

  async fn read_challenge(
    &self,
    id: &str,
    cookies: &Cookies,
  ) -> Result<(Stored<Challenge>, Active)> {
    let challenge =
      load::<Challenge>(&self.0.store, challenge_key(id))
        .await?
        .ok_or(Error::InvalidFlow)?;
    let active =
      self.active(cookies, &challenge.binding).await?;
    ensure_flow_live(&active, challenge.expires)?;
    if !active
      .matches_account(&challenge.id, challenge.generation)
    {
      return Err(Error::InvalidFlow);
    }
    Ok((challenge, active))
  }

  pub(crate) async fn assertion_finish(
    &self,
    cookies: Cookies,
    body: Finish,
    purpose: Purpose,
  ) -> Result<Response> {
    if !is_token::<32>(&body.challenge_id) {
      return Err(Error::InvalidRequest);
    }
    let mut verified = None;
    for _ in 0..CAS_RETRIES {
      let (challenge, active) = self
        .read_challenge(&body.challenge_id, &cookies)
        .await?;
      if challenge.purpose != purpose {
        return Err(Error::InvalidFlow);
      }
      let generation =
        challenge.generation.ok_or(Error::Unavailable)?;
      let account =
        self.account_at(&challenge.id, generation).await?;
      let verified = match &verified {
        Some(result) => result,
        None => {
          let result = match self
            .reserve_limit(
              Limit::Assertion,
              &challenge.id,
              challenge.expires.min(active.expires()),
            )
            .await
          {
            Ok(()) => {
              self
                .verify_assertion(&body, &challenge, &account)
                .await
            }
            Err(error) => Err(error),
          };
          verified.insert(result)
        }
      };
      let mut updated = account.value.clone();
      let outcome = verified
        .as_ref()
        .map_err(|error| *error)
        .and_then(|assertion| assertion.update(&mut updated));
      let mut batch = Batch::default();
      challenge.remove(&mut batch);
      let response = match outcome {
        Ok(()) => {
          account.replace(&mut batch, &updated)?;
          match purpose {
            Purpose::Login => {
              active.consume_pre(&mut batch)?;
              let issued = issue_session(&mut batch, &updated)?;
              let mut response = Json(SignedIn {
                user: updated.user,
                recovery_codes: None,
              })
              .into_response();
              issued.write_cookies(&mut response);
              Ok(response)
            }
            Purpose::Reauth => {
              active.check(&mut batch);
              let flow_id = token::<32>()?;
              let flow = Flow {
                binding: challenge.binding.clone(),
                id: challenge.id.clone(),
                generation: challenge.generation,
                expires: (now() + CHALLENGE_TTL)
                  .min(active.expires()),
                challenge: None,
                state: FlowState::Add,
              };
              insert(&mut batch, flow_key(&flow_id), &flow)?;
              Ok(
                Json(json!({ "flow_id": flow_id }))
                  .into_response(),
              )
            }
            _ => Err(Error::Unavailable),
          }
        }
        Err(error) => {
          active.check(&mut batch);
          account.check(&mut batch);
          Err(error)
        }
      };
      let expires =
        ensure_flow_live(&active, challenge.expires)?;
      if self.commit_before(batch, expires).await? {
        return response;
      }
    }
    Err(Error::Unavailable)
  }

  async fn verify_assertion(
    &self,
    body: &Finish,
    challenge: &Challenge,
    account: &Account,
  ) -> Result<VerifiedAssertion> {
    let proof = serde_json::from_value(body.proof.clone())
      .map_err(|_| Error::InvalidRequest)?;
    match (&challenge.state, proof) {
      (
        ChallengeState::WebauthnGet(state),
        GetProof::Webauthn { credential },
      ) => {
        validate_webauthn_json(&credential, false)?;
        let credential: PublicKeyCredential =
          serde_json::from_value(credential)
            .map_err(|_| Error::InvalidRequest)?;
        let key = user_key(&account.user)?;
        if !valid_webauthn_id(
          &credential.type_,
          &credential.id,
          credential.get_credential_id(),
        ) || credential
          .get_user_unique_id()
          .is_some_and(|handle| handle != key.as_bytes())
        {
          return Err(Error::InvalidProof);
        }
        let result = self
          .0
          .webauthn
          .finish_passkey_authentication(&credential, state)
          .map_err(|_| Error::InvalidProof)?;
        if !result.user_verified() {
          return Err(Error::InvalidProof);
        }
        Ok(VerifiedAssertion::Webauthn(result))
      }
      (
        ChallengeState::MlDsa { nonce, allowed },
        GetProof::MlDsa {
          credential_id,
          signature,
          pin,
        },
      ) => {
        if !is_token::<32>(&credential_id) || !valid_pin(&pin) {
          return Err(Error::InvalidRequest);
        }
        let signature =
          decode(&signature).ok_or(Error::InvalidRequest)?;
        if !allowed.contains(&credential_id) {
          return Err(Error::InvalidProof);
        }
        let (spki, pin_hash) = account
          .credentials
          .iter()
          .find_map(|credential| match credential {
            Credential::MlDsa { id, spki, pin_hash }
              if id == &credential_id =>
            {
              Some((spki, pin_hash))
            }
            _ => None,
          })
          .ok_or(Error::InvalidProof)?;
        let spki = decode(spki).ok_or(Error::Unavailable)?;
        let message = self.mldsa_message(
          &body.challenge_id,
          challenge.purpose,
          nonce,
        );
        if !verify_mldsa(&spki, &message, &signature) {
          return Err(Error::InvalidProof);
        }
        let pin_hash = pin_hash.clone();
        if !self
          .secret_work(move || verify_secret(&pin_hash, &pin))
          .await?
        {
          return Err(Error::InvalidProof);
        }
        Ok(VerifiedAssertion::MlDsa)
      }
      _ => Err(Error::InvalidProof),
    }
  }

  pub(crate) async fn credentials_finish(
    &self,
    cookies: Cookies,
    body: Finish,
  ) -> Result<Response> {
    if !is_token::<32>(&body.challenge_id) {
      return Err(Error::InvalidRequest);
    }
    let mut verified = None;
    let mut recovery = None;
    for _ in 0..CAS_RETRIES {
      let (challenge, active) = self
        .read_challenge(&body.challenge_id, &cookies)
        .await?;
      if !challenge.purpose.creates_credential() {
        return Err(Error::InvalidFlow);
      }
      let flow_id =
        challenge.flow_id.as_ref().ok_or(Error::Unavailable)?;
      let (flow, _) = self.read_flow(flow_id, &cookies).await?;
      if flow.challenge.as_ref() != Some(&body.challenge_id)
        || challenge.id != flow.id
        || challenge.generation != flow.generation
        || challenge.purpose != creation_purpose(&flow)?
      {
        return Err(Error::InvalidFlow);
      }
      let account = self.flow_account(&flow).await?;
      let mut batch = Batch::default();
      challenge.remove(&mut batch);
      let verified = match &verified {
        Some(result) => result,
        None => verified.insert(
          self.verify_creation(&body, &challenge).await,
        ),
      };
      let outcome = match verified {
        Ok(credential) => {
          let indexes = credential_indexes(credential)?;
          if self
            .registration_conflicts(&flow, &indexes)
            .await?
          {
            Err(Error::AlreadyRegistered)
          } else {
            for index in indexes {
              // 失効した鍵が再登録されないよう、置換後も旧鍵の索引を保持する。
              insert(&mut batch, index, &flow.id)?;
            }
            let codes = if challenge.purpose == Purpose::Add {
              None
            } else {
              if recovery.is_none() {
                recovery =
                  Some(self.secret_work(recovery_codes).await?);
              }
              recovery.as_ref()
            };
            self.stage_credential(
              &mut batch,
              &active,
              &flow,
              account.as_ref(),
              credential,
              codes,
            )
          }
        }
        Err(error) => Err(*error),
      };
      // 証明に失敗した試行を消費し、同じ手続きで新しいチャレンジを取得できるようにする。
      if outcome.is_err() {
        batch = Batch::default();
        challenge.remove(&mut batch);
        active.check(&mut batch);
        flow.check(&mut batch);
        if let Some(account) = &account {
          account.check(&mut batch);
        }
      }
      let expires = ensure_flow_live(
        &active,
        challenge.expires.min(flow.expires),
      )?;
      if self.commit_before(batch, expires).await? {
        return outcome;
      }
    }
    Err(Error::Unavailable)
  }

  async fn registration_conflicts(
    &self,
    flow: &Flow,
    indexes: &[String; 2],
  ) -> Result<bool> {
    Ok(
      (flow.generation.is_none()
        && self
          .0
          .store
          .get(&account_key(&flow.id))
          .await?
          .is_some())
        || self.0.store.get(&indexes[0]).await?.is_some()
        || self.0.store.get(&indexes[1]).await?.is_some(),
    )
  }

  fn stage_credential(
    &self,
    batch: &mut Batch,
    active: &Active,
    flow: &Stored<Flow>,
    previous: Option<&Stored<Account>>,
    credential: &Credential,
    recovery: Option<&(Vec<String>, Vec<Option<String>>)>,
  ) -> Result<Response> {
    let mut account = match (&flow.state, previous) {
      (FlowState::Register { user, email, .. }, None) => {
        Account {
          user: user.clone(),
          email: email.clone(),
          generation: 1,
          credentials: Vec::new(),
          recovery: Vec::new(),
        }
      }
      (FlowState::Replace, Some(previous)) => {
        let mut next = previous.value.clone();
        next.generation = next
          .generation
          .checked_add(1)
          .ok_or(Error::Unavailable)?;
        next.credentials.clear();
        next
      }
      (FlowState::Add, Some(previous)) => {
        previous.value.clone()
      }
      _ => return Err(Error::Unavailable),
    };
    account.credentials.push(credential.clone());
    let issued = if let Some((_, hashes)) = recovery {
      account.recovery = hashes.clone();
      active.consume_pre(batch)?;
      Some(issue_session(batch, &account)?)
    } else {
      active.check(batch);
      None
    };
    if let Some(previous) = previous {
      previous.replace(batch, &account)?;
    } else {
      insert(batch, account_key(&account.user.id), &account)?;
    }
    flow.remove(batch);
    let status = if previous.is_none() {
      StatusCode::CREATED
    } else {
      StatusCode::OK
    };
    let mut response = (
      status,
      Json(SignedIn {
        user: account.user,
        recovery_codes: recovery
          .map(|(codes, _)| codes.clone()),
      }),
    )
      .into_response();
    if let Some(issued) = issued {
      issued.write_cookies(&mut response);
    }
    Ok(response)
  }

  async fn verify_creation(
    &self,
    body: &Finish,
    challenge: &Challenge,
  ) -> Result<Credential> {
    let proof = serde_json::from_value(body.proof.clone())
      .map_err(|_| Error::InvalidRequest)?;
    match (&challenge.state, proof) {
      (
        ChallengeState::WebauthnCreate(state),
        CreateProof::Webauthn { credential },
      ) => {
        validate_webauthn_json(&credential, true)?;
        let credential: RegisterPublicKeyCredential =
          serde_json::from_value(credential)
            .map_err(|_| Error::InvalidRequest)?;
        if !valid_webauthn_id(
          &credential.type_,
          &credential.id,
          credential.raw_id.as_slice(),
        ) {
          return Err(Error::InvalidProof);
        }
        let passkey = match self
          .0
          .webauthn
          .finish_passkey_registration(&credential, state)
        {
          Ok(passkey) => passkey,
          Err(
            WebauthnError::CredentialAlteredAlgFromRequest,
          ) => {
            // excludeCredentials と一致した場合もライブラリは同じエラーを返す。
            if self
              .0
              .store
              .get(&credential_key(&credential.id))
              .await?
              .is_some()
            {
              return Err(Error::AlreadyRegistered);
            }
            return Err(Error::InvalidProof);
          }
          Err(_) => return Err(Error::InvalidProof),
        };
        if passkey.cred_id() != &credential.raw_id
          || !WebauthnCredential::from(passkey.clone())
            .user_verified
        {
          return Err(Error::InvalidProof);
        }
        Ok(Credential::Webauthn(Box::new(passkey)))
      }
      (
        ChallengeState::MlDsa { nonce, .. },
        CreateProof::MlDsa {
          public_key,
          signature,
          pin,
        },
      ) => {
        if !valid_pin(&pin) {
          return Err(Error::InvalidRequest);
        }
        let spki =
          decode(&public_key).ok_or(Error::InvalidRequest)?;
        let signature =
          decode(&signature).ok_or(Error::InvalidRequest)?;
        let message = self.mldsa_message(
          &body.challenge_id,
          challenge.purpose,
          nonce,
        );
        if !verify_mldsa(&spki, &message, &signature) {
          return Err(Error::InvalidProof);
        }
        let pin_hash =
          self.secret_work(move || hash_secret(&pin)).await?;
        Ok(Credential::MlDsa {
          id: hash(&spki),
          spki: public_key,
          pin_hash,
        })
      }
      _ => Err(Error::InvalidProof),
    }
  }

  fn mldsa_message(
    &self,
    challenge_id: &str,
    purpose: Purpose,
    nonce: &str,
  ) -> String {
    format!(
      "SousARC/auth/v1\n{}\n{}\n{challenge_id}\n{nonce}",
      self.0.origin,
      purpose.label()
    )
  }
}

fn user_key(user: &User) -> Result<Uuid> {
  Uuid::parse_str(&user.key).map_err(|_| Error::Unavailable)
}

fn valid_webauthn_id(
  kind: &str,
  id: &str,
  raw_id: &[u8],
) -> bool {
  kind == "public-key"
    && (1..=1023).contains(&raw_id.len())
    && id == encode(raw_id)
}

// 署名対象の確認はライブラリに委ねる。従来のバイナリ表現も受理する型なので、
// デシリアライズの前にブラウザから受けた JSON が Level 3 の形式か確かめる。
fn validate_webauthn_json(
  credential: &Value,
  registration: bool,
) -> Result<()> {
  let response = &credential["response"];
  let binary =
    |value: &Value| value.as_str().and_then(decode).is_some();
  if !binary(&credential["rawId"])
    || !credential["clientExtensionResults"].is_object()
    || !binary(&response["clientDataJSON"])
    || !binary(&response["authenticatorData"])
  {
    return Err(Error::InvalidRequest);
  }
  let attachment = &credential["authenticatorAttachment"];
  if !attachment.is_null() && !attachment.is_string() {
    return Err(Error::InvalidRequest);
  }
  if registration {
    let public_key = &response["publicKey"];
    if !binary(&response["attestationObject"])
      || !response["transports"]
        .as_array()
        .is_some_and(|items| items.iter().all(Value::is_string))
      || !response["publicKeyAlgorithm"]
        .as_i64()
        .is_some_and(|value| i32::try_from(value).is_ok())
      || (!public_key.is_null() && !binary(public_key))
    {
      return Err(Error::InvalidRequest);
    }
  } else {
    let handle = &response["userHandle"];
    if !binary(&response["signature"])
      || (!handle.is_null() && !binary(handle))
    {
      return Err(Error::InvalidRequest);
    }
  }
  Ok(())
}
