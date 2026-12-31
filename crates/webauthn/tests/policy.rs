use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde_json::{Value, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use sousarc_webauthn::*;
use webauthn_authenticator_rs::{
  WebauthnAuthenticator, softpasskey::SoftPasskey,
};
use webauthn_rs::prelude::*;

struct Fixture {
  origin: Url,
  rp: Webauthn,
  user: Uuid,
  device: WebauthnAuthenticator<SoftPasskey>,
}

impl Fixture {
  fn new() -> Self {
    let origin = Url::parse("https://localhost:9443").unwrap();
    let rp = WebauthnBuilder::new("localhost", &origin)
      .unwrap()
      .build()
      .unwrap();
    Self {
      origin,
      rp,
      user: Uuid::now_v7(),
      device: WebauthnAuthenticator::new(SoftPasskey::new(
        true,
      )),
    }
  }

  fn registration(&mut self) -> (PasskeyRegistration, Value) {
    let (options, state) = start_registration(
      &self.rp, self.user, "test", "Test", None,
    )
    .unwrap();
    let request = json!(options.public_key);
    assert!(
      request["pubKeyCredParams"]
        == json!([{"alg":-7, "type":"public-key"}])
    );
    assert!(
      request["authenticatorSelection"]["userVerification"]
        == "required"
    );
    assert!(
      request["authenticatorSelection"]["residentKey"]
        == "discouraged"
    );
    let reply = self
      .device
      .do_registration(self.origin.clone(), options)
      .unwrap();
    let mut data = json!(reply);
    data["clientExtensionResults"] = data
      .as_object_mut()
      .unwrap()
      .remove("extensions")
      .unwrap();
    // SoftPasskey exposes the real authData inside the attestation.
    data["response"]["authenticatorData"] = json!("AA");
    data["response"]["publicKeyAlgorithm"] = json!(-7);
    data["response"]["transports"] = json!(["usb", "nfc"]);
    (state, data)
  }

  fn registered(&mut self) -> Passkey {
    let (state, data) = self.registration();
    finish_registration(&self.rp, &state, data).unwrap()
  }

  fn login(
    &mut self,
    key: &Passkey,
  ) -> (PasskeyAuthentication, Value) {
    let (options, state) =
      start_authentication(&self.rp, std::iter::once(key))
        .unwrap();
    assert!(
      json!(options.public_key)["userVerification"]
        == "required"
    );
    let proof = self
      .device
      .do_authentication(self.origin.clone(), options)
      .unwrap();
    let mut data = json!(proof);
    data["clientExtensionResults"] = data
      .as_object_mut()
      .unwrap()
      .remove("extensions")
      .unwrap();
    (state, data)
  }
}

#[test]
fn only_verified_es256_keys_can_advance() {
  let mut f = Fixture::new();
  let mut key = f.registered();
  let (state, data) = f.login(&key);
  let proof = finish_authentication(
    &f.rp,
    &state,
    data,
    f.user,
    std::iter::once(&key),
  )
  .unwrap();
  assert!(proof.user_verified());
  update(&mut key, &proof).unwrap();
  assert!(proof.counter() > 0);
  assert!(update(&mut key, &proof) == Err(Rejection::Counter));
}

#[test]
fn registration_requires_correct_envelope_and_algorithm() {
  let mut f = Fixture::new();
  let (state, data) = f.registration();
  let mut wrong = data.clone();
  wrong["response"]["publicKeyAlgorithm"] = json!(-257);
  assert_eq!(
    finish_registration(&f.rp, &state, wrong).unwrap_err(),
    Rejection::KeyPolicy
  );
  let mut missing = data.clone();
  missing["response"]
    .as_object_mut()
    .unwrap()
    .remove("publicKeyAlgorithm");
  assert_eq!(
    finish_registration(&f.rp, &state, missing).unwrap_err(),
    Rejection::Format
  );
  let mut wrong_id = data.clone();
  wrong_id["id"] = json!("different");
  assert_eq!(
    finish_registration(&f.rp, &state, wrong_id).unwrap_err(),
    Rejection::Credential
  );
  let (other, _) = f.registration();
  assert_eq!(
    finish_registration(&f.rp, &other, data).unwrap_err(),
    Rejection::Challenge
  );
}

#[test]
fn rejects_non_es256_and_wrong_curve_even_on_an_old_challenge()
{
  let mut f = Fixture::new();
  let key = f.registered();
  let (state, data) = f.login(&key);
  let verified = finish_authentication(
    &f.rp,
    &state,
    data.clone(),
    f.user,
    std::iter::once(&key),
  )
  .unwrap();
  for algorithm in [
    COSEAlgorithm::RS256,
    COSEAlgorithm::RS384,
    COSEAlgorithm::RS512,
    COSEAlgorithm::PS256,
    COSEAlgorithm::PS384,
    COSEAlgorithm::PS512,
    COSEAlgorithm::INSECURE_RS1,
    COSEAlgorithm::ES384,
    COSEAlgorithm::ES512,
    COSEAlgorithm::EDDSA,
  ] {
    let mut old = Credential::from(key.clone());
    old.cred.type_ = algorithm;
    let mut old = Passkey::from(old);
    assert!(!allowed(&old));
    assert!(
      start_authentication(&f.rp, std::iter::once(&old))
        .is_err()
    );
    assert_eq!(
      finish_authentication(
        &f.rp,
        &state,
        data.clone(),
        f.user,
        std::iter::once(&old)
      )
      .unwrap_err(),
      Rejection::Credential
    );
    assert!(update(&mut old, &verified).is_err());
  }
  let mut wrong = Credential::from(key);
  let COSEKeyType::EC_EC2(ec) = &mut wrong.cred.key else {
    panic!()
  };
  ec.curve = ECDSACurve::SECP384R1;
  assert!(!allowed(&wrong.into()));
}

#[test]
fn excluded_ids_include_disallowed_keys_but_login_does_not() {
  let mut f = Fixture::new();
  let key = f.registered();
  let mut old = Credential::from(f.registered());
  old.cred.type_ = COSEAlgorithm::RS256;
  old.cred.key = COSEKeyType::RSA(COSERSAKey {
    n: vec![0; 256].into(),
    e: [1, 0, 1],
  });
  let old = Passkey::from(old);
  let keys = [old, key];
  let ids =
    keys.iter().map(|key| key.cred_id().clone()).collect();
  let (options, _) = start_registration(
    &f.rp,
    f.user,
    "test",
    "Test",
    Some(ids),
  )
  .unwrap();
  assert_eq!(
    options.public_key.exclude_credentials.unwrap().len(),
    2
  );
  let (login, _) =
    start_authentication(&f.rp, keys.iter()).unwrap();
  assert_eq!(login.public_key.allow_credentials.len(), 1);
  assert!(
    &login.public_key.allow_credentials[0].id
      == keys[1].cred_id()
  );
}

#[test]
fn rejects_other_handle_embedded_context_and_invalid_signature()
{
  let mut f = Fixture::new();
  let key = f.registered();
  let (state, data) = f.login(&key);
  let reject = |value| {
    finish_authentication(
      &f.rp,
      &state,
      value,
      f.user,
      std::iter::once(&key),
    )
    .unwrap_err()
  };
  let mut wrong = data.clone();
  wrong["response"]["userHandle"] =
    json!(URL_SAFE_NO_PAD.encode([0; 16]));
  assert_eq!(reject(wrong), Rejection::Credential);
  for field in [
    json!({"crossOrigin":true}),
    json!({"topOrigin":"https://other.test"}),
  ] {
    let mut embedded = data.clone();
    embedded["response"]["clientDataJSON"] =
      json!(URL_SAFE_NO_PAD.encode(field.to_string()));
    assert_eq!(reject(embedded), Rejection::Context);
  }
  let mut invalid = data;
  invalid["response"]["signature"] = json!("AA");
  assert_eq!(reject(invalid), Rejection::Proof);
}
