use anyhow::{Result, anyhow};
use argon2::{
  Algorithm, Argon2, Params, Version,
  password_hash::{
    Error as PasswordError, PasswordHash, PasswordHasher,
    PasswordVerifier, SaltString,
  },
};
use aws_lc_rs::{
  digest::{SHA256, digest},
  rand::{SecureRandom, SystemRandom},
  signature::{ML_DSA_87, ParsedPublicKey},
};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use subtle::ConstantTimeEq;

pub(crate) fn encode(bytes: impl AsRef<[u8]>) -> String {
  URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn decode(value: &str) -> Option<Vec<u8>> {
  URL_SAFE_NO_PAD.decode(value).ok()
}

pub(crate) fn is_token<const N: usize>(value: &str) -> bool {
  decode(value).is_some_and(|bytes| bytes.len() == N)
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
  let mut bytes = [0; N];
  SystemRandom::new()
    .fill(&mut bytes)
    .map_err(|_| anyhow!("OS randomness unavailable"))?;
  Ok(bytes)
}

pub(crate) fn token<const N: usize>() -> Result<String> {
  Ok(encode(random::<N>()?))
}

pub(crate) fn hash(bytes: impl AsRef<[u8]>) -> String {
  encode(digest(&SHA256, bytes.as_ref()))
}

pub(crate) fn matches_hash(
  expected: &str,
  value: &str,
) -> bool {
  bool::from(expected.as_bytes().ct_eq(hash(value).as_bytes()))
}

pub(crate) fn valid_pin(pin: &str) -> bool {
  (8..=12).contains(&pin.len())
    && pin.bytes().all(|byte| byte.is_ascii_digit())
}

fn argon2() -> Argon2<'static> {
  let params = Params::new(65536, 3, 4, Some(32))
    .expect("valid auth Argon2 parameters");
  Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub(crate) fn hash_secret(secret: &str) -> Result<String> {
  let salt = SaltString::encode_b64(&random::<16>()?)
    .map_err(|_| anyhow!("encoding salt"))?;
  let phc = argon2()
    .hash_password(secret.as_bytes(), &salt)
    .map_err(|_| anyhow!("hashing secret"))?;
  Ok(phc.to_string())
}

pub(crate) fn verify_secret(
  phc: &str,
  secret: &str,
) -> Result<bool> {
  let phc = PasswordHash::new(phc)
    .map_err(|_| anyhow!("invalid stored hash"))?;
  match argon2().verify_password(secret.as_bytes(), &phc) {
    Ok(()) => Ok(true),
    Err(PasswordError::Password) => Ok(false),
    Err(_) => Err(anyhow!("verifying secret")),
  }
}

pub(crate) fn recovery_codes()
-> Result<(Vec<String>, Vec<Option<String>>)> {
  let mut codes = Vec::with_capacity(8);
  let mut hashes = Vec::with_capacity(8);
  while codes.len() < 8 {
    let code = token::<24>()?;
    if !codes.contains(&code) {
      hashes.push(Some(hash_secret(&code)?));
      codes.push(code);
    }
  }
  Ok((codes, hashes))
}

pub(crate) fn verify_recovery(
  hashes: Vec<Option<String>>,
  code: &str,
) -> Result<Option<usize>> {
  for (index, phc) in hashes.iter().enumerate() {
    if let Some(phc) = phc
      && verify_secret(phc, code)?
    {
      return Ok(Some(index));
    }
  }
  Ok(None)
}

pub(crate) fn verify_mldsa(
  spki: &[u8],
  message: &str,
  signature: &[u8],
) -> bool {
  // RFC 9881 SPKI for id-ml-dsa-87 (no parameters), with a 2592-byte public key.
  // AWS-LC also accepts raw keys. Check the exact DER framing before using it.
  const PREFIX: &[u8] = &[
    0x30, 0x82, 0x0a, 0x32, 0x30, 0x0b, 0x06, 0x09, 0x60, 0x86,
    0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13, 0x03, 0x82, 0x0a,
    0x21, 0x00,
  ];
  spki.len() == PREFIX.len() + 2592
    && spki.starts_with(PREFIX)
    && signature.len() == 4627
    && ParsedPublicKey::new(&ML_DSA_87, spki).is_ok_and(|key| {
      key.verify_sig(message.as_bytes(), signature).is_ok()
    })
}
