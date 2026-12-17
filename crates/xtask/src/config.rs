use crate::{
  RollbackFailed, certs, check_absent, interactive, tui, wizard,
};
use anyhow::{Context, Result, anyhow};
use std::{
  fs,
  io::{self, Write},
  path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use toml::{Table, Value};

const LOCAL_EXAMPLE: &str =
  include_str!("../../../examples/local.toml");

pub(crate) const DEFAULT_DIR: &str = "target/local-config";
pub(crate) const DEFAULT_DB_ENV: &str = "SOUSARC_DATABASE_URL";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Certificates {
  Existing,
  Generate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Database {
  Fjall,
  Postgres,
}

impl Database {
  pub(crate) fn table(self, value: String) -> Value {
    let (driver, key) = match self {
      Self::Fjall => ("fjall", "path"),
      Self::Postgres => ("postgresql", "url_env"),
    };
    Value::Table(Table::from_iter([
      ("driver".into(), Value::String(driver.into())),
      (key.into(), Value::String(value)),
    ]))
  }
}

pub(crate) const TLS_FIELDS: [(&str, &str, &str); 8] = [
  ("authority", "cert", "権威サーバーの TLS 証明書"),
  ("authority", "key", "権威サーバーの秘密鍵"),
  (
    "authority",
    "client_ca",
    "権威がクライアント証明書を検証する CA",
  ),
  (
    "content",
    "cert",
    "ブラウザーに提示するコンテンツサーバーの TLS 証明書",
  ),
  ("content", "key", "コンテンツサーバーの HTTPS 用秘密鍵"),
  (
    "content",
    "authority_ca",
    "コンテンツが権威のサーバー証明書を検証する CA",
  ),
  (
    "content",
    "client_cert",
    "コンテンツが権威に提示するクライアント証明書",
  ),
  (
    "content",
    "client_key",
    "クライアント証明書に対応する秘密鍵",
  ),
];

pub(crate) fn tls_path_mut<'a>(
  authority: &'a mut Table,
  content: &'a mut Table,
  section: &str,
  key: &str,
) -> Result<&'a mut Value> {
  let config = if section == "authority" {
    authority
  } else {
    content
  };
  config
    .get_mut(section)
    .and_then(|table| table.get_mut(key))
    .with_context(|| {
      format!("Missing TLS setting {section}.{key}")
    })
}

pub(crate) fn valid_env_name(name: &str) -> bool {
  !name.is_empty()
    && name.bytes().enumerate().all(|(index, byte)| {
      byte == b'_'
        || byte.is_ascii_alphabetic()
        || (index > 0 && byte.is_ascii_digit())
    })
}

pub(crate) fn check_output_paths(
  dir: &Path,
) -> Result<[PathBuf; 2]> {
  let paths =
    [dir.join("authority.toml"), dir.join("content.toml")];
  for path in &paths {
    check_absent(path)?;
  }
  Ok(paths)
}

pub(crate) fn generate(
  root: &Path,
  dir: &Path,
  interactive: bool,
) -> Result<()> {
  if interactive
    && tui::available()
    && let Some(dir) = dir.to_str()
  {
    let mut form = wizard::ConfigForm::new(root, dir)?;
    return tui::run_job(
      &mut form,
      |form, action| match action {
        wizard::Navigation::Save => form.save(),
        _ => Ok(()),
      },
    );
  }
  check_output_paths(dir)?;
  let (mut authority, mut content) = tables(root)?;
  let certificates = if interactive {
    let Some(choice) = interactive::configure(
      io::stdin().lock(),
      io::stdout().lock(),
      &mut authority,
      &mut content,
    )?
    else {
      return Ok(());
    };
    choice
  } else {
    Certificates::Existing
  };
  write(dir, certificates, &authority, &content)
}

pub(crate) fn write(
  dir: &Path,
  certificates: Certificates,
  authority: &Table,
  content: &Table,
) -> Result<()> {
  let [authority_path, content_path] = check_output_paths(dir)?;
  fs::create_dir_all(dir).with_context(|| {
    format!("Create configuration directory {}", dir.display())
  })?;
  let authority = stage(dir, authority)?;
  let content = stage(dir, content)?;

  authority
    .persist_noclobber(&authority_path)
    .with_context(|| {
      format!("Write {}", authority_path.display())
    })?;
  if let Err(error) = content.persist_noclobber(&content_path) {
    if let Err(restore) = fs::remove_file(&authority_path) {
      return Err(
        anyhow!(
          "Write {}: {}; remove newly generated {}: {restore}",
          content_path.display(),
          error.error,
          authority_path.display()
        )
        .context(RollbackFailed),
      );
    }
    return Err(error).with_context(|| {
      format!("Write {}", content_path.display())
    });
  }

  if certificates == Certificates::Generate {
    let cert_dir = dir.join("certs");
    if let Err(error) = certs::generate(&cert_dir) {
      let mut failures = Vec::new();
      for path in [&content_path, &authority_path] {
        if let Err(cleanup) = fs::remove_file(path) {
          failures
            .push(format!("{}: {cleanup}", path.display()));
        }
      }
      if !failures.is_empty() {
        return Err(anyhow!(
          "Generate development certificates: {error:#}; remove new configuration files: {}",
          failures.join(", ")
        ).context(RollbackFailed));
      }
      return Err(
        error.context("Generate development certificates"),
      );
    }
    println!(
      "ブラウザーで信頼する開発用 CA: {}",
      cert_dir.join("public-ca.pem").display()
    );
  }
  println!("Generated {}", authority_path.display());
  println!("Generated {}", content_path.display());
  Ok(())
}

pub(crate) fn tables(root: &Path) -> Result<(Table, Table)> {
  let mut example: Table = toml::from_str(LOCAL_EXAMPLE)
    .context("Read defaults from examples/local.toml")?;
  let mut authority = Table::new();
  for section in ["authority", "storage", "auth", "images"] {
    let value = example.remove(section).with_context(|| {
      format!("Missing [{section}] in examples/local.toml")
    })?;
    authority.insert(section.into(), value);
  }
  let mut limits = Table::new();
  for key in ["max_document_bytes", "max_relation_hops"] {
    let value =
      authority["authority"].get(key).with_context(|| {
        format!(
          "Missing authority.{key} in examples/local.toml"
        )
      })?;
    limits.insert(key.into(), value.clone());
  }
  let max_upload_bytes =
    authority["images"].get("max_upload_bytes").context(
      "Missing images.max_upload_bytes in examples/local.toml",
    )?;
  let image_limits = Table::from_iter([(
    "max_upload_bytes".into(),
    max_upload_bytes.clone(),
  )]);
  let mut web = example
    .remove("content")
    .context("Missing [content] in examples/local.toml")?;
  let ui_dir = root.join("web/dist");
  let ui_dir = ui_dir.to_str().context(
    "The Web directory path must be valid UTF-8 for TOML",
  )?;
  web
    .as_table_mut()
    .context("[content] must be a TOML table")?
    .insert("ui_dir".into(), Value::String(ui_dir.into()));
  let content = Table::from_iter([
    ("content".into(), web),
    ("authority".into(), Value::Table(limits)),
    ("images".into(), Value::Table(image_limits)),
  ]);
  Ok((authority, content))
}

fn stage(dir: &Path, config: &Table) -> Result<NamedTempFile> {
  let mut file =
    NamedTempFile::new_in(dir).with_context(|| {
      format!(
        "Create temporary configuration in {}",
        dir.display()
      )
    })?;
  let text = toml::to_string_pretty(config)?;
  file.write_all(text.as_bytes()).with_context(|| {
    format!(
      "Write temporary configuration in {}",
      dir.display()
    )
  })?;
  Ok(file)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn generates_separate_configs_with_matching_limits()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("作業 'SousARC'");
    let dest = dir.path().join("local config");
    generate(&root, &dest, false)?;

    let authority: Table = toml::from_str(
      &fs::read_to_string(dest.join("authority.toml"))?,
    )?;
    let content: Table = toml::from_str(&fs::read_to_string(
      dest.join("content.toml"),
    )?)?;
    assert_eq!(authority.len(), 4);
    assert_eq!(
      authority["storage"]["driver"].as_str(),
      Some("fjall")
    );
    assert_eq!(
      authority["auth"]["email_delivery_enabled"].as_bool(),
      Some(false)
    );
    assert_eq!(
      authority["auth"]["api_verifier"]["enabled"],
      Value::Array(vec!["http".into(), "mcp".into()])
    );
    assert_eq!(
      authority["authority"]["cert"].as_str(),
      Some("certs/authority.pem")
    );
    assert_eq!(
      authority["authority"]["session_idle_seconds"]
        .as_integer(),
      Some(86400)
    );
    assert_eq!(
      authority["authority"]["session_max_idle_seconds"]
        .as_integer(),
      Some(604800)
    );
    assert_eq!(content.len(), 3);
    assert_eq!(
      content["authority"].as_table().unwrap().len(),
      2
    );
    assert_eq!(
      content["authority"]["max_document_bytes"],
      authority["authority"]["max_document_bytes"]
    );
    assert_eq!(
      authority["authority"]["max_relation_hops"].as_integer(),
      Some(8)
    );
    assert_eq!(
      content["authority"]["max_relation_hops"],
      authority["authority"]["max_relation_hops"]
    );
    let images = authority["images"].as_table().unwrap();
    assert_eq!(images.len(), 4);
    assert_eq!(
      images["active_storage"].as_str(),
      Some("local")
    );
    assert_eq!(
      images["default_user_quota_bytes"].as_integer(),
      Some(268435456)
    );
    assert_eq!(
      images["max_upload_bytes"].as_integer(),
      Some(33554432)
    );
    let storages = images["storages"].as_table().unwrap();
    assert_eq!(storages.len(), 1);
    assert_eq!(
      storages["local"]["kind"].as_str(),
      Some("filesystem")
    );
    assert_eq!(
      storages["local"]["root"].as_str(),
      Some("resources/images")
    );
    let content_images = content["images"].as_table().unwrap();
    assert_eq!(content_images.len(), 1);
    assert_eq!(
      content_images["max_upload_bytes"],
      images["max_upload_bytes"]
    );
    assert_eq!(
      content["content"]["cert"].as_str(),
      Some("certs/web.pem")
    );
    assert_eq!(
      Path::new(content["content"]["ui_dir"].as_str().unwrap()),
      root.join("web/dist")
    );
    Ok(())
  }

  #[test]
  fn wizard_maps_postgres_and_each_tls_identity() -> Result<()>
  {
    let (mut authority, mut content) = tables(Path::new("."))?;
    let answers = b"2\npostgresql://localhost/db\nAPP_DATABASE_URL\n1\na.crt\na.key\nclients.ca\nweb.crt\nweb.key\nauth.ca\nmtls.crt\nmtls.key\n";
    let mode = interactive::configure(
      &answers[..],
      std::io::sink(),
      &mut authority,
      &mut content,
    )?;
    assert!(mode == Some(Certificates::Existing));
    let db = authority["storage"].as_table().unwrap();
    assert_eq!(db.len(), 2);
    assert_eq!(db["driver"].as_str(), Some("postgresql"));
    assert_eq!(
      db["url_env"].as_str(),
      Some("APP_DATABASE_URL")
    );
    for (config, paths) in [
      (
        &authority["authority"],
        &[
          ("cert", "a.crt"),
          ("key", "a.key"),
          ("client_ca", "clients.ca"),
        ][..],
      ),
      (
        &content["content"],
        &[
          ("cert", "web.crt"),
          ("key", "web.key"),
          ("authority_ca", "auth.ca"),
          ("client_cert", "mtls.crt"),
          ("client_key", "mtls.key"),
        ][..],
      ),
    ] {
      for &(key, path) in paths {
        assert_eq!(config[key].as_str(), Some(path));
      }
    }
    Ok(())
  }

  #[test]
  fn leaves_existing_config_and_does_not_generate_a_partial_pair()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let content = dir.path().join("content.toml");
    fs::write(&content, "existing content config")?;
    assert!(generate(dir.path(), dir.path(), false).is_err());
    assert_eq!(
      fs::read_to_string(content)?,
      "existing content config"
    );
    assert!(!dir.path().join("authority.toml").exists());
    Ok(())
  }
}
