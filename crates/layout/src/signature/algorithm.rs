//! Key formats and signature algorithm selection are local to this module.
use super::files;
use anyhow::{Context, Result, anyhow, ensure};
use ed25519_dalek::{
  Signature, Signer, SigningKey, VerifyingKey,
  pkcs8::{
    DecodePrivateKey, DecodePublicKey, EncodePrivateKey,
    EncodePublicKey,
  },
};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Algorithm {
  Ed25519,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Signed {
  algorithm: Algorithm,
  signature: String,
}

pub(super) struct PrivateKey(SigningKey);
pub(super) struct PublicKey(VerifyingKey);

impl PrivateKey {
  pub fn generate() -> Result<Self> {
    let mut seed = [0; 32];
    getrandom::fill(&mut seed)
      .context("署名鍵を生成できません。")?;
    let key = SigningKey::from_bytes(&seed);
    seed.fill(0);
    Ok(Self(key))
  }

  pub fn read(path: &Path) -> Result<Self> {
    files::require_file(path)?;
    SigningKey::read_pkcs8_pem_file(path).map(Self).map_err(
      |_| anyhow!("秘密鍵を読めません {}", path.display()),
    )
  }

  pub fn write(&self, path: &Path) -> Result<()> {
    let pem = self.0.to_pkcs8_pem(Default::default()).map_err(
      |_| anyhow!("秘密鍵を PEM に変換できません。"),
    )?;
    files::write_new(path, pem.as_bytes(), 0o400)
  }

  pub fn public(&self) -> PublicKey {
    PublicKey(self.0.verifying_key())
  }

  pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>> {
    let signature = self.0.sign(message).to_bytes();
    let signed = Signed {
      algorithm: Algorithm::Ed25519,
      signature: signature
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect(),
    };
    Ok(serde_json::to_vec(&signed)?)
  }
}

impl PublicKey {
  pub fn decode(bytes: &[u8]) -> Result<Self> {
    let text = std::str::from_utf8(bytes)?;
    let key = VerifyingKey::from_public_key_pem(text)
      .context("公開鍵の PEM 形式が正しくありません。")?;
    ensure!(!key.is_weak(), "弱い公開鍵は使用できません。");
    Ok(Self(key))
  }

  pub fn pem(&self) -> Result<String> {
    Ok(self.0.to_public_key_pem(Default::default())?)
  }

  pub fn matches(&self, private: &PrivateKey) -> bool {
    self.0 == private.0.verifying_key()
  }

  pub fn verify(
    &self,
    message: &[u8],
    signature: &[u8],
  ) -> Result<()> {
    let signed: Signed = serde_json::from_slice(signature)
      .context("署名の形式または方式が正しくありません。")?;
    match signed.algorithm {
      Algorithm::Ed25519 => {
        let hex = signed.signature.as_bytes();
        ensure!(
          hex.len() == 128
            && hex.iter().all(|b| {
              b.is_ascii_digit() || (b'a'..=b'f').contains(b)
            }),
          "署名の値が正しくありません。"
        );
        let mut bytes = [0; 64];
        for (byte, pair) in
          bytes.iter_mut().zip(hex.as_chunks::<2>().0)
        {
          *byte =
            u8::from_str_radix(std::str::from_utf8(pair)?, 16)?;
        }
        self
          .0
          .verify_strict(
            message,
            &Signature::from_bytes(&bytes),
          )
          .context("署名の検証に失敗しました。")
      }
    }
  }
}
