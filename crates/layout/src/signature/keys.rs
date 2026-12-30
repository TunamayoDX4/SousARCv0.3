use super::{
  algorithm::{PrivateKey, PublicKey},
  files,
};
use crate::{Layout, Role};
use anyhow::{Context, Result, ensure};
use std::path::{Path, PathBuf};

struct KeySet {
  private: PathBuf,
  public: PathBuf,
  certificate: Option<PathBuf>,
}

impl KeySet {
  fn common(root: &Path) -> Self {
    let dir = Layout::new(root, Role::Authority).keys();
    Self {
      private: dir.join("private/signature-priv.pem"),
      public: dir.join("public/signature.pem"),
      certificate: None,
    }
  }

  fn product(root: &Path, role: Role) -> Self {
    let dir = Layout::new(root, role).product_keys();
    let name = role.product_key();
    Self {
      private: dir.join(format!("private/{name}-priv.pem")),
      public: dir.join(format!("public/{name}.pem")),
      certificate: Some(
        dir.join(format!("public/{name}.pem.sig")),
      ),
    }
  }

  fn exists(&self) -> Result<bool> {
    let private = files::is_file(&self.private)?;
    let public = files::is_file(&self.public)?;
    let certified = match &self.certificate {
      Some(path) => files::is_file(path)?,
      None => public,
    };
    ensure!(
      private == public && public == certified,
      "署名鍵の組が揃っていません {}",
      self.public.display()
    );
    Ok(private)
  }

  fn read_public(&self) -> Result<PublicKey> {
    PublicKey::decode(&files::read(&self.public)?)
  }

  fn read_certified(
    &self,
    common: &PublicKey,
    role: Role,
  ) -> Result<PublicKey> {
    let pem = files::read(&self.public)?;
    let certificate = files::read(
      self.certificate.as_ref().expect("product key"),
    )?;
    common
      .verify(&product_message(role, &pem), &certificate)?;
    PublicKey::decode(&pem)
  }

  fn read_pair(
    &self,
    public: &PublicKey,
  ) -> Result<PrivateKey> {
    let private = PrivateKey::read(&self.private)?;
    ensure!(
      public.matches(&private),
      "秘密鍵と公開鍵が一致しません {}",
      self.public.display()
    );
    Ok(private)
  }

  fn generate(&self) -> Result<PrivateKey> {
    let key = PrivateKey::generate()?;
    key.write(&self.private)?;
    files::write_new(
      &self.public,
      key.public().pem()?.as_bytes(),
      0o644,
    )?;
    Ok(key)
  }

  fn generate_product(
    &self,
    common: &PrivateKey,
    role: Role,
  ) -> Result<()> {
    self.generate()?;
    let pem = files::read(&self.public)?;
    let signature =
      common.sign(&product_message(role, &pem))?;
    files::write_new(
      self.certificate.as_ref().expect("product key"),
      &signature,
      0o644,
    )
  }
}

// The role and a domain identifier are part of the signed bytes. Bind the
// exact published PEM, including its encoding, to the role.
fn product_message(role: Role, pem: &[u8]) -> Vec<u8> {
  let mut message =
    format!("sousarc-product-key-v1\0{}\0", role.name())
      .into_bytes();
  message.extend_from_slice(pem);
  message
}

fn select<'a>(
  existing: &'a KeySet,
  staged: &'a KeySet,
) -> Result<Option<&'a KeySet>> {
  match (existing.exists()?, staged.exists()?) {
    (true, true) => anyhow::bail!(
      "既存鍵と一時ルートの鍵が重複しています {}",
      existing.public.display()
    ),
    (true, false) => Ok(Some(existing)),
    (false, true) => Ok(Some(staged)),
    (false, false) => Ok(None),
  }
}

pub(super) fn stage(
  existing: &Path,
  stage: &Path,
  roles: &[Role],
) -> Result<()> {
  let existing_common = KeySet::common(existing);
  let staged_common = KeySet::common(stage);
  let common = select(&existing_common, &staged_common)?
    .map(|set| set.read_pair(&set.read_public()?))
    .transpose()?;
  let common_public = common.as_ref().map(PrivateKey::public);
  let has_common = existing_common.exists()?;

  // Inspect every existing role, including roles outside this update. A
  // missing common key must never be replaced if a product key survives.
  // Finish validation before generating any new key material.
  if !has_common {
    for path in crate::LogsPaths::managed(existing) {
      ensure!(
        !files::is_file(&path)?,
        "既存の閲覧ツールの共通署名鍵がありません。"
      );
    }
  }
  let mut missing = Vec::new();
  for role in Role::ALL {
    let existing_product = KeySet::product(existing, role);
    let staged_product = KeySet::product(stage, role);
    if existing_product.exists()? {
      ensure!(has_common, "既存の共通署名鍵がありません。");
    } else {
      ensure!(
        !has_artifacts(&Layout::new(existing, role))?,
        "既存のサーバー署名鍵がありません {}",
        role.name()
      );
    }
    if let Some(set) =
      select(&existing_product, &staged_product)?
    {
      let public = set.read_certified(
        common_public
          .as_ref()
          .context("共通署名鍵がありません。")?,
        role,
      )?;
      set.read_pair(&public)?;
    } else if roles.contains(&role) {
      missing.push(role);
    }
  }
  if missing.is_empty() {
    return Ok(());
  }
  let common = match common {
    Some(key) => key,
    None => staged_common.generate()?,
  };
  for role in missing {
    KeySet::product(stage, role)
      .generate_product(&common, role)?;
  }
  Ok(())
}

// Presence of any managed artifact identifies an existing deployment even
// after all of its keys have been removed.
fn has_artifacts(layout: &Layout) -> Result<bool> {
  for path in [
    layout.executable(),
    layout.build_info(),
    layout.manifest(),
    layout.manifest_signature(),
  ] {
    if files::is_file(&path)? {
      return Ok(true);
    }
  }
  Ok(
    layout.role() == Role::Content
      && (files::is_dir(&layout.frontend())?
        || files::is_file(&layout.web_info())?),
  )
}

pub(super) fn signing_key(
  existing: &Path,
  stage: &Path,
  role: Role,
) -> Result<PrivateKey> {
  let existing_common = KeySet::common(existing);
  let staged_common = KeySet::common(stage);
  let common = select(&existing_common, &staged_common)?
    .context("共通署名鍵がありません。")?
    .read_public()?;

  let existing_product = KeySet::product(existing, role);
  let staged_product = KeySet::product(stage, role);
  let product = select(&existing_product, &staged_product)?
    .context("サーバー署名鍵がありません。")?;
  let public = product.read_certified(&common, role)?;
  product.read_pair(&public)
}

pub(super) fn common_signing_key(
  existing: &Path,
  stage: &Path,
) -> Result<PrivateKey> {
  let existing = KeySet::common(existing);
  let staged = KeySet::common(stage);
  let common = select(&existing, &staged)?
    .context("共通署名鍵がありません。")?;
  common.read_pair(&common.read_public()?)
}

pub(super) fn common_verifying_key(
  root: &Path,
) -> Result<PublicKey> {
  KeySet::common(root).read_public()
}

pub(super) fn verifying_key(
  root: &Path,
  role: Role,
) -> Result<PublicKey> {
  let common = common_verifying_key(root)?;
  KeySet::product(root, role).read_certified(&common, role)
}
