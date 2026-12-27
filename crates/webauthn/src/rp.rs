use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde_json::Value;
use webauthn_rs::prelude::*;

const ES256: i64 = -7;

/// No input data in errors. The diagnostic app can show these
/// categories, the account API keeps its existing error contract.
#[derive(Debug, PartialEq, Eq)]
pub enum Rejection {
  Format,
  Context,
  Challenge,
  UserVerification,
  KeyPolicy,
  Credential,
  ExcludedOrAlgorithm,
  Proof,
  Counter,
  Unavailable,
}

impl From<WebauthnError> for Rejection {
  fn from(error: WebauthnError) -> Self {
    use WebauthnError::*;
    match error {
      MismatchedChallenge => Self::Challenge,
      CredentialCrossOrigin
      | InvalidRPOrigin
      | InvalidRPIDHash => Self::Context,
      UserNotVerified | UserNotPresent => {
        Self::UserVerification
      }
      CredentialAlteredAlgFromRequest => {
        Self::ExcludedOrAlgorithm
      }
      _ => Self::Proof,
    }
  }
}

type Result<T> = std::result::Result<T, Rejection>;

/// The COSE algorithm alone does not identify a valid curve.
pub fn allowed(key: &Passkey) -> bool {
  key.cred_algorithm() == &COSEAlgorithm::ES256
    && matches!(&key.get_public_key().key,
      COSEKeyType::EC_EC2(ec) if ec.curve == ECDSACurve::SECP256R1)
}

pub fn start_registration(
  rp: &Webauthn,
  user: Uuid,
  name: &str,
  display: &str,
  exclude: Option<Vec<CredentialID>>,
) -> Result<(CreationChallengeResponse, PasskeyRegistration)> {
  let (mut options, state) = rp
    .start_passkey_registration(user, name, display, exclude)
    .map_err(|_| Rejection::Unavailable)?;
  // 0.5.5 also permits RS256 internally. Restrict what
  // browsers see AND check the verified key before saving.
  let params = &mut options.public_key.pub_key_cred_params;
  params.retain(|p| p.type_ == "public-key" && p.alg == ES256);
  if params.len() != 1 {
    return Err(Rejection::Unavailable);
  }
  Ok((options, state))
}

pub fn finish_registration(
  rp: &Webauthn,
  state: &PasskeyRegistration,
  json: Value,
) -> Result<Passkey> {
  check_envelope(&json, true)?;
  let reported = json["response"]["publicKeyAlgorithm"]
    .as_i64()
    .and_then(|n| i32::try_from(n).ok())
    .ok_or(Rejection::Format)?;
  let reply: RegisterPublicKeyCredential =
    serde_json::from_value(json)
      .map_err(|_| Rejection::Format)?;
  check_id(&reply.type_, &reply.id, &reply.raw_id)?;
  let key = rp.finish_passkey_registration(&reply, state)?;
  if key.cred_id() != &reply.raw_id {
    return Err(Rejection::Credential);
  }
  if !Credential::from(key.clone()).user_verified {
    return Err(Rejection::UserVerification);
  }
  if !allowed(&key) || i64::from(reported) != ES256 {
    return Err(Rejection::KeyPolicy);
  }
  Ok(key)
}

pub fn start_authentication<'a>(
  rp: &Webauthn,
  keys: impl Iterator<Item = &'a Passkey>,
) -> Result<(RequestChallengeResponse, PasskeyAuthentication)> {
  let permitted: Vec<_> =
    keys.filter(|k| allowed(k)).cloned().collect();
  if permitted.is_empty() {
    return Err(Rejection::Credential);
  }
  rp.start_passkey_authentication(&permitted)
    .map_err(|_| Rejection::Unavailable)
}

pub fn finish_authentication<'a>(
  rp: &Webauthn,
  state: &PasskeyAuthentication,
  json: Value,
  user: Uuid,
  mut keys: impl Iterator<Item = &'a Passkey>,
) -> Result<AuthenticationResult> {
  check_envelope(&json, false)?;
  let reply: PublicKeyCredential = serde_json::from_value(json)
    .map_err(|_| Rejection::Format)?;
  let id = reply.get_credential_id();
  check_id(&reply.type_, &reply.id, id)?;
  if reply
    .get_user_unique_id()
    .is_some_and(|handle| handle != user.as_bytes())
    || !keys.any(|k| k.cred_id().as_slice() == id && allowed(k))
  {
    return Err(Rejection::Credential);
  }
  let result =
    rp.finish_passkey_authentication(&reply, state)?;
  if !result.user_verified() {
    return Err(Rejection::UserVerification);
  }
  if result.cred_id().as_slice() != id {
    return Err(Rejection::Credential);
  }
  Ok(result)
}

/// Re-check the latest value on every store transaction retry.
pub fn update(
  key: &mut Passkey,
  result: &AuthenticationResult,
) -> Result<()> {
  if !allowed(key) || key.cred_id() != result.cred_id() {
    return Err(Rejection::Credential);
  }
  let previous = Credential::from(key.clone()).counter;
  let current = result.counter();
  if (previous != 0 || current != 0) && current <= previous {
    return Err(Rejection::Counter);
  }
  key
    .update_credential(result)
    .ok_or(Rejection::Credential)?;
  Ok(())
}

fn check_id(kind: &str, id: &str, raw: &[u8]) -> Result<()> {
  if kind != "public-key"
    || !(1..=1023).contains(&raw.len())
    || id != URL_SAFE_NO_PAD.encode(raw)
  {
    return Err(Rejection::Credential);
  }
  Ok(())
}

// Validate Level 3 JSON before the more permissive protocol
// deserializer. Never re-serialize the signed client data.
fn check_envelope(
  credential: &Value,
  create: bool,
) -> Result<()> {
  let decode =
    |v: &Value| URL_SAFE_NO_PAD.decode(v.as_str()?).ok();
  let response = &credential["response"];
  let client_data = decode(&response["clientDataJSON"])
    .ok_or(Rejection::Format)?;
  let client: Value = serde_json::from_slice(&client_data)
    .map_err(|_| Rejection::Format)?;
  if client.get("crossOrigin").is_some_and(|v| v != false)
    || client.get("topOrigin").is_some()
  {
    return Err(Rejection::Context);
  }
  if decode(&credential["rawId"]).is_none()
    || !credential["clientExtensionResults"].is_object()
    || decode(&response["authenticatorData"]).is_none()
    || !matches!(
      credential["authenticatorAttachment"],
      Value::String(_) | Value::Null
    )
  {
    return Err(Rejection::Format);
  }
  if create {
    if decode(&response["attestationObject"]).is_none()
      || !response["transports"]
        .as_array()
        .is_some_and(|items| items.iter().all(Value::is_string))
      || (!response["publicKey"].is_null()
        && decode(&response["publicKey"]).is_none())
    {
      return Err(Rejection::Format);
    }
  } else if decode(&response["signature"]).is_none()
    || (!response["userHandle"].is_null()
      && decode(&response["userHandle"]).is_none())
  {
    return Err(Rejection::Format);
  }
  Ok(())
}
