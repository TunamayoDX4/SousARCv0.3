use crate::{
  RollbackFailed, certs, check_absent, interactive,
  settings::Revision, tui, wizard,
};
use anyhow::{Context, Result, ensure};
use sousarc_layout::{Layout, Role, absolute_root, check_path};
use std::{
  fs,
  io::{self, ErrorKind, Write},
  path::{Path, PathBuf},
};
use toml::{Table, Value};

const LOCAL_EXAMPLE: &str =
  include_str!("../../../examples/local.toml");

pub(crate) use sousarc_config::DEFAULT_DB_ENV;

#[derive(
  Clone, Copy, Debug, Default, PartialEq, Eq, clap::ValueEnum,
)]
pub enum Certificates {
  #[default]
  Existing,
  Generate,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TlsChoices {
  pub internal: Certificates,
  pub https: Certificates,
}

impl TlsChoices {
  pub fn mode(self, field: TlsField) -> Certificates {
    if field.is_https() {
      self.https
    } else {
      self.internal
    }
  }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Database {
  #[default]
  Fjall,
  Postgres,
}

// The numbers are part of the line-oriented gen-config interface.
#[derive(Clone, Copy)]
pub(crate) struct Choice<T> {
  pub(crate) id: T,
  pub(crate) number: usize,
  pub(crate) label: &'static str,
  pub(crate) line_label: Option<&'static str>,
}

pub(crate) const DATABASES: [Choice<Database>; 2] = [
  Choice {
    id: Database::Fjall,
    number: 1,
    label: "Fjall（配備ルート内の DB）",
    line_label: None,
  },
  Choice {
    id: Database::Postgres,
    number: 2,
    label: "PostgreSQL",
    line_label: None,
  },
];

pub(crate) const TLS_MODES: [Choice<Certificates>; 2] = [
  Choice {
    id: Certificates::Existing,
    number: 1,
    label: "既存の PEM ファイルを使う",
    line_label: Some("既存の PEM ファイルのパスを指定"),
  },
  Choice {
    id: Certificates::Generate,
    number: 2,
    label: "localhost 用の証明書を各サービスの tls/ に生成する",
    line_label: Some(
      "localhost 用の開発証明書と秘密鍵を各サービスの tls/ に生成",
    ),
  },
];

impl Database {
  pub(crate) fn table(self, value: String) -> Value {
    let driver = match self {
      Self::Fjall => "fjall",
      Self::Postgres => "postgresql",
    };
    let mut table = Table::from_iter([(
      "driver".into(),
      Value::String(driver.into()),
    )]);
    if self == Self::Postgres {
      table.insert("url_env".into(), Value::String(value));
    }
    Value::Table(table)
  }
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
pub(crate) enum TlsField {
  AuthorityCert,
  AuthorityKey,
  ClientCa,
  WebCert,
  WebKey,
  AuthorityCa,
  ClientCert,
  ClientKey,
}

// Prompt order only. The settings editor and both generators resolve
// each field independently of its position.
pub(crate) const TLS_FIELDS: [TlsField; 8] = [
  TlsField::AuthorityCert,
  TlsField::AuthorityKey,
  TlsField::ClientCa,
  TlsField::WebCert,
  TlsField::WebKey,
  TlsField::AuthorityCa,
  TlsField::ClientCert,
  TlsField::ClientKey,
];

pub(crate) struct TlsSpec {
  pub(crate) role: Role,
  pub(crate) key: &'static str,
  pub(crate) label: &'static str,
  pub(crate) default: &'static str,
}

impl TlsField {
  pub(crate) fn is_https(self) -> bool {
    matches!(self, Self::WebCert | Self::WebKey)
  }

  pub(crate) fn spec(self) -> TlsSpec {
    let (role, key, label, default) = match self {
      Self::AuthorityCert => (
        Role::Authority,
        "cert",
        "権威サーバーの TLS 証明書",
        "tls/authority.pem",
      ),
      Self::AuthorityKey => (
        Role::Authority,
        "key",
        "権威サーバーの秘密鍵",
        "tls/authority.key",
      ),
      Self::ClientCa => (
        Role::Authority,
        "client_ca",
        "権威がクライアント証明書を検証する CA",
        "tls/client-ca.pem",
      ),
      Self::WebCert => (
        Role::Content,
        "cert",
        "ブラウザーに提示するコンテンツサーバーの TLS 証明書",
        "tls/web.pem",
      ),
      Self::WebKey => (
        Role::Content,
        "key",
        "コンテンツサーバーの HTTPS 用秘密鍵",
        "tls/web.key",
      ),
      Self::AuthorityCa => (
        Role::Content,
        "authority_ca",
        "コンテンツが権威のサーバー証明書を検証する CA",
        "tls/authority-ca.pem",
      ),
      Self::ClientCert => (
        Role::Content,
        "client_cert",
        "コンテンツが権威に提示するクライアント証明書",
        "tls/client.pem",
      ),
      Self::ClientKey => (
        Role::Content,
        "client_key",
        "クライアント証明書に対応する秘密鍵",
        "tls/client.key",
      ),
    };
    TlsSpec {
      role,
      key,
      label,
      default,
    }
  }
}

impl TlsSpec {
  pub(crate) fn path_mut<'a>(
    &self,
    authority: &'a mut Table,
    content: &'a mut Table,
  ) -> Result<&'a mut Value> {
    let config = match self.role {
      Role::Authority => authority,
      Role::Content => content,
    };
    let section = self.role.name();
    config
      .get_mut(section)
      .and_then(|table| table.get_mut(self.key))
      .with_context(|| {
        format!("Missing TLS setting {section}.{}", self.key)
      })
  }
}

pub(crate) fn valid_env_name(name: &str) -> bool {
  !name.is_empty()
    && name.bytes().enumerate().all(|(index, byte)| {
      byte == b'_'
        || byte.is_ascii_alphabetic()
        || (index > 0 && byte.is_ascii_digit())
    })
}

// A missing file is acceptable during initial installation. Links and other
// file types at a managed location are errors, including in its ancestors.
pub(crate) fn regular_file_exists(path: &Path) -> Result<bool> {
  check_path(path)?;
  match fs::symlink_metadata(path) {
    Ok(metadata) => {
      ensure!(
        metadata.is_file(),
        "Expected a regular file: {}",
        path.display()
      );
      Ok(true)
    }
    Err(error) if error.kind() == ErrorKind::NotFound => {
      Ok(false)
    }
    Err(error) => Err(error)
      .with_context(|| format!("Check {}", path.display())),
  }
}

fn standalone_root(dir: &Path) -> Result<PathBuf> {
  let dir = absolute_root(dir)?;
  crate::staging::outside_build_output(&dir)?;
  ensure!(
    dir.parent().is_some(),
    "gen-config cannot write directly to the system root"
  );
  Ok(dir)
}

pub(crate) fn check_output_paths(
  dir: &Path,
) -> Result<[PathBuf; 2]> {
  let dir = standalone_root(dir)?;
  let paths =
    Role::ALL.map(|role| Layout::new(&dir, role).config());
  for path in &paths {
    regular_file_exists(path)?;
  }
  Ok(paths)
}

#[expect(
  clippy::disallowed_methods,
  reason = "Interactive configuration prompts with echo disabled"
)]
pub fn generate(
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
        wizard::Navigation::Save => {
          form.save().map(|()| tui::Flow::Done)
        }
        _ => Ok(tui::Flow::Cancel),
      },
    );
  }
  check_output_paths(dir)?;
  let (mut authority, mut content) = tables()?;
  let certificates = if interactive {
    let _echo = interactive::disable_echo()?;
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
    TlsChoices::default()
  };
  write(dir, certificates, &authority, &content)
}

pub(crate) fn write(
  dir: &Path,
  certificates: TlsChoices,
  authority: &Table,
  content: &Table,
) -> Result<()> {
  let dir = standalone_root(dir)?;
  let mut outputs = check_output_paths(&dir)?.to_vec();
  outputs.extend(certs::local_outputs(&dir, certificates));
  let plan = crate::conflict::Plan::files(&outputs)?;
  // Stay on the destination filesystem, even when the root itself has
  // yet to be created. Publish only after every file is prepared.
  let mut ancestor = dir.as_path();
  while !ancestor.try_exists()? {
    ancestor = ancestor
      .parent()
      .context("No existing parent directory")?;
  }
  let stage = tempfile::Builder::new()
    .prefix(".gen-config.")
    .tempdir_in(ancestor)?;
  certs::restrict_stage(stage.path())?;
  // Publish the two configuration files first to claim the new settings.
  // A concurrent generator cannot reuse certificates from a transaction
  // that subsequently rolls them back on a configuration collision.
  let mut files = Vec::new();
  for (role, settings) in
    [(Role::Authority, authority), (Role::Content, content)]
  {
    files.push(stage_config(stage.path(), role, settings)?);
  }
  let configs = files.len();
  files.extend(certs::stage_local_choices(
    stage.path(),
    certificates,
  )?);
  plan.replace(|| {
    publish(stage.path(), &dir, &files, |published| {
      if certificates.https == certificates.internal {
        return Ok(());
      }
      let mut external = Vec::new();
      for field in TLS_FIELDS {
        if certificates.mode(field) == Certificates::Existing {
          let spec = field.spec();
          let settings = match spec.role {
            Role::Authority => authority,
            Role::Content => content,
          };
          let path = settings[spec.role.name()][spec.key]
            .as_str()
            .context("証明書のパスがありません。")?;
          external.push(
            Layout::new(&dir, spec.role)
              .config_dir()
              .join(path),
          );
        }
      }
      certs::check_separation(
        published[configs..].iter().cloned(),
        &external,
      )
    })
  })?;
  if certificates.https == Certificates::Generate {
    crate::diagnostic::Progress::PublicTls.send()?;
  }
  for role in Role::ALL {
    crate::diagnostic::Progress::Config(role, true).send()?;
  }
  Ok(())
}

/// Populate an installer's private stage with new settings only. Its
/// transaction owns final placement, permissions and rollback.
pub(crate) fn stage_defaults(
  existing: &Path,
  stage: &Path,
  roles: &[Role],
  development: bool,
) -> Result<()> {
  let existing = absolute_root(existing)?;
  let stage = absolute_root(stage)?;
  ensure!(
    existing != stage && stage.is_dir(),
    "Expected a separate staging directory"
  );
  let mut pending = Vec::new();
  for role in Role::ALL {
    if roles.contains(&role)
      && !regular_file_exists(
        &Layout::new(&existing, role).config(),
      )?
    {
      let path = Layout::new(&stage, role).config();
      check_path(&path)?;
      check_absent(&path)?;
      pending.push(role);
    }
  }
  let (authority, content) = tables()?;
  if development && !roles.is_empty() {
    // gen-config can precede a build. Issue the paired development
    // certificates if any new role still uses the managed TLS paths.
    let mut issue = !pending.is_empty();
    for &role in roles {
      if issue {
        break;
      }
      let path = Layout::new(&existing, role).config();
      let text = fs::read_to_string(path)?;
      issue = uses_development_tls(&text, role);
    }
    certs::stage_development(&existing, &stage, issue)?;
  }
  if pending.is_empty() {
    return Ok(());
  }
  for role in pending {
    let settings = match role {
      Role::Authority => &authority,
      Role::Content => &content,
    };
    stage_config(&stage, role, settings)?;
  }
  Ok(())
}

fn uses_development_tls(text: &str, role: Role) -> bool {
  text.parse::<Table>().is_ok_and(|settings| {
    TLS_FIELDS
      .into_iter()
      .map(TlsField::spec)
      .filter(|spec| spec.role == role)
      .all(|spec| {
        settings
          .get(role.name())
          .and_then(|t| t.get(spec.key))
          .and_then(Value::as_str)
          == Some(spec.default)
      })
  })
}

/// Stage the accepted TOML bytes, including edits to pre-generated
/// settings. As with development builds, only a new service can
/// request issuance of the paired development certificates.
pub(crate) fn stage_revisions(
  existing: &Path,
  stage: &Path,
  revisions: &[Revision],
  fresh: &[Role],
  development: bool,
) -> Result<()> {
  if development && !fresh.is_empty() {
    let issue = revisions.iter().any(|revision| {
      let role = revision.source.role;
      fresh.contains(&role)
        && uses_development_tls(&revision.text, role)
    });
    certs::stage_development(existing, stage, issue)?;
  }
  for revision in revisions.iter().filter(|r| r.changed()) {
    stage_config_text(
      stage,
      revision.source.role,
      &revision.text,
    )?;
  }
  Ok(())
}

fn stage_config(
  stage: &Path,
  role: Role,
  settings: &Table,
) -> Result<PathBuf> {
  stage_config_text(
    stage,
    role,
    &toml::to_string_pretty(settings)?,
  )
}

fn stage_config_text(
  stage: &Path,
  role: Role,
  text: &str,
) -> Result<PathBuf> {
  let path = Layout::new(stage, role).config();
  check_path(&path)?;
  fs::create_dir_all(
    path
      .parent()
      .context("Missing configuration directory")?,
  )?;
  let mut options = fs::OpenOptions::new();
  options.write(true).create_new(true);
  #[cfg(unix)]
  {
    use std::os::unix::fs::OpenOptionsExt;
    options.mode(0o640);
  }
  let mut file = options
    .open(&path)
    .with_context(|| format!("Create {}", path.display()))?;
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    // The staged file is private. Set the exact final mode even with umask 077.
    file.set_permissions(fs::Permissions::from_mode(0o640))?;
  }
  file
    .write_all(text.as_bytes())
    .with_context(|| format!("Write {}", path.display()))?;
  Ok(path)
}

pub(crate) fn create_dirs(
  path: &Path,
  created: &mut Vec<PathBuf>,
) -> Result<()> {
  check_path(path)?;
  if path.try_exists()? {
    ensure!(
      path.is_dir(),
      "Expected a directory: {}",
      path.display()
    );
    return Ok(());
  }
  create_dirs(
    path.parent().context("Missing parent directory")?,
    created,
  )?;
  crate::staging::create_private_dir(path)
    .with_context(|| format!("Create {}", path.display()))?;
  created.push(path.to_owned());
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(
      path,
      fs::Permissions::from_mode(0o750),
    )?;
  }
  Ok(())
}

fn publish(
  stage: &Path,
  dir: &Path,
  files: &[PathBuf],
  check: impl FnOnce(&[PathBuf]) -> Result<()>,
) -> Result<()> {
  let mut created_dirs = Vec::new();
  let mut published = Vec::new();
  let result: Result<()> = (|| {
    for source in files {
      let dest = dir.join(source.strip_prefix(stage)?);
      create_dirs(
        dest
          .parent()
          .context("Missing configuration directory")?,
        &mut created_dirs,
      )?;
      check_path(&dest)?;
      fs::hard_link(source, &dest).with_context(|| {
        format!("Publish {}", dest.display())
      })?;
      published.push(dest);
    }
    check(&published)
  })();
  if let Err(error) = result {
    let mut failed = false;
    for path in published.iter().rev() {
      failed |= fs::remove_file(path).is_err();
    }
    for path in created_dirs.iter().rev() {
      failed |= fs::remove_dir(path).is_err();
    }
    if failed {
      return Err(error.context(RollbackFailed));
    }
    return Err(error);
  }
  Ok(())
}

pub(crate) fn tables() -> Result<(Table, Table)> {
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
  let web = example
    .remove("content")
    .context("Missing [content] in examples/local.toml")?;
  let mut content = Table::from_iter([
    ("content".into(), web),
    ("authority".into(), Value::Table(limits)),
    ("images".into(), Value::Table(image_limits)),
  ]);
  for (role, table) in [
    (Role::Authority, &mut authority),
    (Role::Content, &mut content),
  ] {
    let parsed = sousarc_config::validate(
      role,
      &Layout::new("", role).config(),
      &toml::to_string(table)?,
    )?;
    table.insert(
      "logging".into(),
      Value::try_from(parsed.logging)?,
    );
  }
  Ok((authority, content))
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[test]
  fn generates_separate_configs_with_matching_limits()
  -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("作業 'SousARC'");
    let dest = dir.path().join("local config");
    generate(&root, &dest, false)?;

    let authority: Table =
      toml::from_str(&fs::read_to_string(
        Layout::new(&dest, Role::Authority).config(),
      )?)?;
    let content: Table = toml::from_str(&fs::read_to_string(
      Layout::new(&dest, Role::Content).config(),
    )?)?;
    for table in [&authority, &content] {
      let rolling = &table["logging"]["rolling"];
      assert_eq!(
        rolling["interval_seconds"].as_integer(),
        Some(86400)
      );
      assert_eq!(rolling["max_files"].as_integer(), Some(0));
    }
    assert_eq!(authority.len(), 5);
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
      Some("tls/authority.pem")
    );
    assert_eq!(
      authority["authority"]["batch_export_enabled"].as_bool(),
      Some(false)
    );
    assert!(
      content["authority"]
        .get("batch_export_enabled")
        .is_none()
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
    assert_eq!(content.len(), 4);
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
    assert!(storages["local"].get("root").is_none());
    let content_images = content["images"].as_table().unwrap();
    assert_eq!(content_images.len(), 1);
    assert_eq!(
      content_images["max_upload_bytes"],
      images["max_upload_bytes"]
    );
    assert_eq!(
      content["content"]["cert"].as_str(),
      Some("tls/web.pem")
    );
    assert!(content["content"].get("ui_dir").is_none());
    assert!(content["content"].get("handle_store").is_none());
    assert!(authority["storage"].get("path").is_none());
    assert!(
      !Layout::new(&dest, Role::Authority).tls().exists()
    );
    assert!(!Layout::new(&dest, Role::Content).tls().exists());
    Ok(())
  }

  #[test]
  fn local_wizard_issues_only_the_selected_group() -> Result<()>
  {
    use Certificates::{Existing, Generate};
    for (internal, https, answers) in [
      (
        Generate,
        Existing,
        "1\n2\n1\nexternal/web.pem\nexternal/web.key\n",
      ),
      (Existing, Generate, "1\n1\n2\n\n\n\n\n\n\n"),
    ] {
      let temp = tempfile::tempdir()?;
      let root = temp.path().join("local");
      let (mut a, mut c) = tables()?;
      let choices = interactive::configure(
        answers.as_bytes(),
        io::sink(),
        &mut a,
        &mut c,
      )?
      .unwrap();
      assert_eq!(choices, TlsChoices { internal, https });
      write(&root, choices, &a, &c)?;
      let authority = Layout::new(&root, Role::Authority).tls();
      let content = Layout::new(&root, Role::Content).tls();
      assert_eq!(
        authority.join("authority.pem").exists(),
        internal == Generate
      );
      assert_eq!(
        content.join("client.key").exists(),
        internal == Generate
      );
      for file in ["web.key", "web.pem", "public-ca.pem"] {
        assert_eq!(
          content.join(file).exists(),
          https == Generate
        );
      }
      assert_eq!(fs::read_dir(&content)?.count(), 3);
      if https == Existing {
        assert_eq!(
          c["content"]["cert"].as_str(),
          Some("external/web.pem")
        );
        assert_eq!(
          c["content"]["key"].as_str(),
          Some("external/web.key")
        );
        let external = Layout::new(&root, Role::Content)
          .config_dir()
          .join("external");
        fs::create_dir_all(&external)?;
        fs::write(external.join("web.pem"), "operator")?;
        fs::write(external.join("web.key"), "operator")?;
        let stage = tempfile::tempdir()?;
        stage_defaults(&root, stage.path(), &Role::ALL, true)?;
        assert_eq!(fs::read_dir(stage.path())?.count(), 0);
      }
    }
    Ok(())
  }

  #[test]
  fn wizard_maps_postgres_and_each_tls_identity() -> Result<()>
  {
    let (mut authority, mut content) = tables()?;
    let answers = b"2\npostgresql://localhost/db\nAPP_DATABASE_URL\n1\n1\na.crt\na.key\nclients.ca\nweb.crt\nweb.key\nauth.ca\nmtls.crt\nmtls.key\n";
    let mode = interactive::configure(
      &answers[..],
      std::io::sink(),
      &mut authority,
      &mut content,
    )?;
    assert_eq!(mode, Some(TlsChoices::default()));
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
    let content =
      Layout::new(dir.path(), Role::Content).config();
    fs::create_dir_all(content.parent().unwrap())?;
    fs::write(&content, "existing content config")?;
    assert!(generate(dir.path(), dir.path(), false).is_err());
    assert_eq!(
      fs::read_to_string(content)?,
      "existing content config"
    );
    assert!(
      !Layout::new(dir.path(), Role::Authority)
        .config()
        .exists()
    );
    Ok(())
  }

  #[test]
  fn production_stage_preserves_existing_config_and_only_adds_selected_roles()
  -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let existing = scratch.path().join("deployment");
    let stage = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(
      &existing,
      stage.path(),
      &[Role::Content],
      false,
    )?;
    let content = Layout::new(stage.path(), Role::Content);
    assert!(content.config().is_file());
    assert!(!content.tls().exists());
    assert!(
      !Layout::new(stage.path(), Role::Authority)
        .config_dir()
        .exists()
    );
    assert!(!existing.exists());

    let installed = Layout::new(&existing, Role::Content);
    fs::create_dir_all(installed.config_dir())?;
    fs::write(installed.config(), "operator settings")?;
    let stage = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(
      &existing,
      stage.path(),
      &[Role::Content],
      true,
    )?;
    assert_eq!(fs::read_dir(stage.path())?.count(), 0);
    stage_defaults(&existing, stage.path(), &Role::ALL, false)?;
    assert_eq!(
      fs::read_to_string(installed.config())?,
      "operator settings"
    );
    assert!(
      !Layout::new(stage.path(), Role::Content)
        .config()
        .exists()
    );
    assert!(
      Layout::new(stage.path(), Role::Authority)
        .config()
        .is_file()
    );
    Ok(())
  }

  #[test]
  fn partial_development_tls_is_staged_only_for_managed_paths()
  -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let existing = scratch.path().join("deployment");
    let first = Layout::new(&existing, Role::Authority)
      .tls()
      .join("authority.pem");
    fs::create_dir_all(first.parent().unwrap())?;
    fs::write(&first, "existing certificate")?;
    let stage = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(&existing, stage.path(), &Role::ALL, true)?;
    assert_eq!(
      fs::read_to_string(first)?,
      "existing certificate"
    );
    assert!(
      Layout::new(stage.path(), Role::Content)
        .tls()
        .join("client.pem")
        .is_file()
    );
    let stage = tempfile::tempdir_in(scratch.path())?;
    let (authority, content) = tables()?;
    assert!(
      write(
        &existing,
        TlsChoices {
          internal: Certificates::Generate,
          https: Certificates::Generate
        },
        &authority,
        &content
      )
      .is_err()
    );
    assert!(
      !Layout::new(&existing, Role::Authority)
        .config()
        .exists()
    );
    assert!(
      !Layout::new(&existing, Role::Content).config().exists()
    );
    // Do not generate a managed set for an unrecognized configuration.
    let installed = Layout::new(&existing, Role::Authority);
    fs::write(installed.config(), "operator settings")?;
    let error = stage_defaults(
      &existing,
      stage.path(),
      &[Role::Authority],
      true,
    )
    .unwrap_err();
    assert!(
      error
        .to_string()
        .contains("Incomplete development TLS set")
    );
    assert_eq!(fs::read_dir(stage.path())?.count(), 0);
    Ok(())
  }

  #[test]
  fn accepted_development_settings_use_final_tls_paths()
  -> Result<()> {
    use crate::settings::Source;

    let scratch = tempfile::tempdir()?;
    let existing = scratch.path().join("deployment");
    let stage = tempfile::tempdir_in(scratch.path())?;
    let (defaults, _) = tables()?;
    let original = toml::to_string_pretty(&defaults)?;
    let layout = Layout::new(&existing, Role::Authority);
    fs::create_dir_all(layout.tls())?;
    fs::write(layout.config(), &original)?;
    let custom = layout.tls().join("custom.key");
    fs::write(&custom, "custom material")?;
    let mut edited = defaults.clone();
    edited["authority"]["key"] =
      Value::String("tls/custom.key".into());
    let revision = Revision {
      source: Source::at_root(&existing, Role::Authority)?,
      text: toml::to_string_pretty(&edited)?,
    };
    stage_revisions(
      &existing,
      stage.path(),
      &[revision],
      &[Role::Authority],
      true,
    )?;
    let staged = Layout::new(stage.path(), Role::Authority);
    assert_eq!(fs::read_to_string(layout.config())?, original);
    assert_eq!(fs::read_to_string(&custom)?, "custom material");
    assert!(!staged.tls().exists());
    assert_eq!(
      fs::read_to_string(staged.config())?.parse::<Table>()?,
      edited
    );

    // Even accepting custom paths does not replace an incomplete managed
    // TLS suite. The original revision and certificate survive the failure.
    let stage = tempfile::tempdir_in(scratch.path())?;
    let managed = layout.tls().join("authority.pem");
    fs::write(&managed, "original certificate")?;
    let revision = Revision {
      source: Source::at_root(&existing, Role::Authority)?,
      text: toml::to_string_pretty(&edited)?,
    };
    let error = stage_revisions(
      &existing,
      stage.path(),
      &[revision],
      &[Role::Authority],
      true,
    )
    .unwrap_err();
    assert!(
      error
        .to_string()
        .contains("Incomplete development TLS set")
    );
    assert_eq!(
      fs::read_to_string(managed)?,
      "original certificate"
    );
    assert_eq!(fs::read_dir(stage.path())?.count(), 0);

    // A new settings document retaining the default TLS paths requests the
    // paired issuance, even for a single selected service.
    let new_root = scratch.path().join("new");
    let revision = Revision {
      source: Source::at_root(&new_root, Role::Authority)?,
      text: original,
    };
    stage_revisions(
      &new_root,
      stage.path(),
      &[revision],
      &[Role::Authority],
      true,
    )?;
    assert!(
      Layout::new(stage.path(), Role::Authority)
        .tls()
        .join("authority.key")
        .is_file()
    );
    assert!(
      Layout::new(stage.path(), Role::Content)
        .tls()
        .join("client.key")
        .is_file()
    );
    assert!(!new_root.exists());
    Ok(())
  }

  #[test]
  fn development_stage_issues_one_set_for_both_roles_and_reuses_it()
  -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let existing = scratch.path().join("deployment");
    let stage = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(
      &existing,
      stage.path(),
      &[Role::Authority],
      true,
    )?;
    let authority = Layout::new(stage.path(), Role::Authority);
    let content = Layout::new(stage.path(), Role::Content);
    assert!(authority.config().is_file());
    assert!(!content.config().exists());
    assert!(!authority.db().exists());
    assert!(!content.db().exists());
    assert!(!existing.exists());
    let mut files = vec![authority.config()];
    for layout in [&authority, &content] {
      let tls = layout.tls();
      for entry in fs::read_dir(tls)? {
        files.push(entry?.path());
      }
    }
    assert_eq!(files.len(), 10);
    for (ca, cert, purpose) in [
      (
        content.tls().join("authority-ca.pem"),
        authority.tls().join("authority.pem"),
        "sslserver",
      ),
      (
        authority.tls().join("client-ca.pem"),
        content.tls().join("client.pem"),
        "sslclient",
      ),
      (
        content.tls().join("public-ca.pem"),
        content.tls().join("web.pem"),
        "sslserver",
      ),
    ] {
      let output = std::process::Command::new("openssl")
        .args(["verify", "-purpose", purpose, "-CAfile"])
        .arg(ca)
        .arg(cert)
        .output()?;
      assert!(
        output.status.success(),
        "certificate verification"
      );
    }
    publish(stage.path(), &existing, &files, |_| Ok(()))?;
    let installed_authority =
      Layout::new(&existing, Role::Authority);
    let installed_content =
      Layout::new(&existing, Role::Content);
    let key =
      fs::read(installed_content.tls().join("client.key"))?;
    let next = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(
      &existing,
      next.path(),
      &[Role::Content],
      true,
    )?;
    assert!(
      Layout::new(next.path(), Role::Content)
        .config()
        .is_file()
    );
    assert!(
      !Layout::new(next.path(), Role::Content).tls().exists()
    );
    assert!(
      !Layout::new(next.path(), Role::Authority)
        .config_dir()
        .exists()
    );
    assert_eq!(
      fs::read(installed_content.tls().join("client.key"))?,
      key
    );
    assert!(installed_authority.config().exists());
    let next = tempfile::tempdir_in(scratch.path())?;
    let (_, content_defaults) = tables()?;
    let revision = Revision {
      source: crate::settings::Source::at_root(
        &existing,
        Role::Content,
      )?,
      text: toml::to_string_pretty(&content_defaults)?,
    };
    stage_revisions(
      &existing,
      next.path(),
      &[revision],
      &[Role::Content],
      true,
    )?;
    assert!(
      Layout::new(next.path(), Role::Content)
        .config()
        .is_file()
    );
    assert!(
      !Layout::new(next.path(), Role::Content).tls().exists()
    );
    assert_eq!(
      fs::read(installed_content.tls().join("client.key"))?,
      key
    );
    Ok(())
  }

  #[test]
  fn publish_rolls_back_on_a_late_conflict() -> Result<()> {
    let scratch = tempfile::tempdir()?;
    let existing = scratch.path().join("deployment");
    let stage = tempfile::tempdir_in(scratch.path())?;
    stage_defaults(&existing, stage.path(), &Role::ALL, false)?;
    let occupied =
      Layout::new(&existing, Role::Content).config();
    fs::create_dir_all(occupied.parent().unwrap())?;
    fs::write(&occupied, "operator settings")?;
    let files = Role::ALL
      .map(|role| Layout::new(stage.path(), role).config());
    assert!(
      publish(stage.path(), &existing, &files, |_| Ok(()))
        .is_err()
    );
    assert_eq!(
      fs::read_to_string(occupied)?,
      "operator settings"
    );
    assert!(
      !Layout::new(&existing, Role::Authority)
        .config_dir()
        .exists()
    );
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn standalone_rejects_system_root_and_links_and_uses_restrictive_modes()
  -> Result<()> {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let scratch = tempfile::tempdir()?;
    assert!(check_output_paths(Path::new("/")).is_err());
    let dir = scratch.path().join("deployment");
    let link = scratch.path().join("link");
    symlink(&dir, &link)?;
    assert!(generate(scratch.path(), &link, false).is_err());
    let stage = tempfile::tempdir_in(scratch.path())?;
    assert!(
      stage_defaults(&link, stage.path(), &Role::ALL, false)
        .is_err()
    );
    assert!(!dir.exists());
    generate(scratch.path(), &dir, false)?;
    let authority = Layout::new(&dir, Role::Authority);
    for path in [dir.clone(), authority.config_dir()] {
      assert_eq!(
        fs::metadata(path)?.permissions().mode() & 0o027,
        0
      );
    }
    assert_eq!(
      fs::metadata(authority.config())?.permissions().mode()
        & 0o137,
      0
    );

    // A dangling link in the second role's TLS directory must fail even
    // when staging just the first role.
    let separate = scratch.path().join("separate");
    let tls = Layout::new(&separate, Role::Content).tls();
    fs::create_dir_all(tls.parent().unwrap())?;
    symlink(scratch.path().join("missing"), &tls)?;
    assert!(
      stage_defaults(
        &separate,
        stage.path(),
        &[Role::Authority],
        true
      )
      .is_err()
    );
    assert_eq!(fs::read_dir(stage.path())?.count(), 0);
    Ok(())
  }
}
