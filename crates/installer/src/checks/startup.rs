use super::detail::{
  Certificate, Detail, Label, Limit, Problem, TlsKey,
};
use super::{Report, environment, validate_source};
use crate::{
  display::{config_error, path_error},
  distribution,
  permissions::Policy,
  settings,
};
use anyhow::{Result, ensure};
use sousarc_config::{Inspection, Limits};
use sousarc_layout::{Layout, Role, check_path};
use sousarc_lindera::{DictionaryAnalyzer, ipadic_fingerprint};
use sousarc_startup::{StartupError, io_cause};
use sousarc_transport::{
  TlsFile, client_tls, server_tls, verify_client_certificate,
  verify_server_certificate,
};
use std::{
  collections::BTreeMap,
  fs,
  io::ErrorKind,
  net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
  path::{Component, Path},
};

pub(super) fn run(dest: &Path) -> Result<Report> {
  distribution::verified(dest, |root, found| {
    let mut report = Report::default();
    report.pass(Detail::Artifacts);
    let roles: Vec<_> = found.roles.keys().copied().collect();
    let policy = Policy::new(root.parent().is_none(), &roles)?;
    let mut configs = BTreeMap::new();
    for role in roles {
      let layout = Layout::new(root, role);
      report.pass(Detail::Layout(role));
      // Startup always uses the deployed file, even when the operator
      // keeps draft TOML files at the top of the same directory.
      let Some(source) = report.check(
        Label::ReadConfig(role),
        settings::Source::at_root(root, role).map_err(|e| {
          Problem::classify(path_error(
            &layout.config(),
            e,
            "設定を読めません。",
          ))
        }),
      ) else {
        continue;
      };
      let Some(config) = validate_source(&mut report, &source)
      else {
        report.unchecked(Detail::SkippedConfig(role));
        continue;
      };
      configs.insert(role, config);
    }
    inspect(&mut report, root, &policy, &configs);
    report.unchecked(Detail::StartupRuntime);
    Ok(report)
  })
}

/// Check the validated settings against the preview deployment. The caller
/// already holds the workspace lock. Return only warnings and failures.
#[cfg(target_os = "linux")]
pub fn preview_preflight(
  root: &Path,
  authority: Inspection,
  content: Inspection,
) -> Result<Report> {
  let policy = Policy::new(false, &Role::ALL)?;
  let configs = BTreeMap::from([
    (Role::Authority, authority),
    (Role::Content, content),
  ]);
  let mut report = Report {
    problems_only: true,
    ..Report::default()
  };
  inspect(&mut report, root, &policy, &configs);
  Ok(report)
}

fn inspect(
  report: &mut Report,
  root: &Path,
  policy: &Policy,
  configs: &BTreeMap<Role, Inspection>,
) {
  let mut peers = BTreeMap::new();
  for (&role, config) in configs {
    let layout = Layout::new(root, role);
    report.pass(Detail::Listener(role));
    if config.listen.port() == 0 {
      report.unchecked(Detail::DynamicPort(role));
    }
    if let Some(peer) = tls(report, &layout, policy, config) {
      peers.insert(role, peer);
    }
    dictionary(report, &layout, config);
    if role == Role::Authority {
      images(report, &layout, policy, config);
    }
    environment(report, role, config, true);
  }
  cross_check(report, configs, &peers);
}

// Only retain internal identities that passed file, key and TLS setup checks.
struct PeerTls<'a> {
  cert: TlsFile<'a>,
  ca: TlsFile<'a>,
}

fn tls<'a>(
  report: &mut Report,
  layout: &Layout,
  policy: &Policy,
  config: &'a Inspection,
) -> Option<PeerTls<'a>> {
  let mut files = BTreeMap::new();
  for &(setting, ref path) in &config.tls {
    // The server opens the exact configured path, also for certificates
    // managed by an external CA. Check the file type before reading PEM.
    let label = Label::TlsFile(TlsKey::from_name(setting));
    let result = (|| -> Result<(), Problem> {
      let meta =
        fs::metadata(path).map_err(|_| Problem::Unavailable)?;
      if !meta.is_file() {
        return Err(Problem::Unavailable);
      }
      if path.starts_with(layout.tls())
        && !path
          .components()
          .any(|part| part == Component::ParentDir)
      {
        policy.check(layout.root(), path).map_err(|e| {
          Problem::classify(path_error(
            path,
            e,
            "TLS ファイルの権限を確認できません。",
          ))
        })?;
      }
      Ok(())
    })();
    if report.check(label, result).is_some() {
      files.insert(setting, TlsFile { setting, path });
    }
  }
  let file = |setting| -> Result<TlsFile<'_>, Problem> {
    files.get(setting).copied().ok_or(Problem::Unavailable)
  };
  let with_config = |error| {
    Problem::Startup(config_error(error, &layout.config()))
  };
  let result = (|| -> Result<(), Problem> {
    match layout.role() {
      Role::Authority => {
        server_tls(
          file("authority.cert")?,
          file("authority.key")?,
          Some(file("authority.client_ca")?),
        )
        .map_err(with_config)?;
      }
      Role::Content => {
        server_tls(
          file("content.cert")?,
          file("content.key")?,
          None,
        )
        .map_err(with_config)?;
      }
    }
    Ok(())
  })();
  let server =
    report.check(Label::ServerTls(layout.role()), result);
  let (cert, ca) = if layout.role() == Role::Content {
    let result = (|| -> Result<(), Problem> {
      client_tls(
        file("content.authority_ca")?,
        file("content.client_cert")?,
        file("content.client_key")?,
      )
      .map_err(with_config)?;
      Ok(())
    })();
    report.check(Label::ClientTls, result)?;
    ("content.client_cert", "content.authority_ca")
  } else {
    server?;
    ("authority.cert", "authority.client_ca")
  };
  Some(PeerTls {
    cert: *files.get(cert)?,
    ca: *files.get(ca)?,
  })
}

fn check_certificates(
  report: &mut Report,
  peers: &BTreeMap<Role, PeerTls<'_>>,
  host: &str,
  direct: bool,
) {
  let (Some(authority), Some(content)) =
    (peers.get(&Role::Authority), peers.get(&Role::Content))
  else {
    report.unchecked(Detail::SkippedCertificates);
    return;
  };

  for (certificate, result) in [
    (
      Certificate::Server,
      verify_server_certificate(
        content.ca,
        authority.cert,
        host,
      ),
    ),
    (
      Certificate::Client,
      verify_client_certificate(authority.ca, content.cert),
    ),
  ] {
    match result {
      Err(error) if !direct => {
        report.warn(Detail::RelayCertificate(
          certificate,
          error.with_target(""),
        ));
      }
      result => {
        report.check(
          Label::Certificate(certificate),
          result.map_err(|error| {
            Problem::Startup(error.with_target(""))
          }),
        );
      }
    }
  }
}

fn dictionary(
  report: &mut Report,
  layout: &Layout,
  config: &Inspection,
) {
  let role = layout.role();
  let Some(name) = config.search_dictionary.as_deref() else {
    report.pass(Detail::DictionaryAbsent(role));
    return;
  };
  let dir = match layout.dictionary(name) {
    Ok(dir) => dir,
    Err(error) => {
      report.fail(Detail::DictionaryError(config_error(
        error,
        &layout.config(),
      )));
      return;
    }
  };
  // Both loaders can include metadata values in their errors. Only expose
  // the safe I/O category or a description of the failed validation.
  let loaded = match layout.role() {
    Role::Authority => {
      DictionaryAnalyzer::load(&dir).map(|_| ())
    }
    Role::Content => ipadic_fingerprint(&dir).map(|_| ()),
  };
  if role == Role::Content && loaded.is_err() {
    report.warn(Detail::DictionaryRelay);
    return;
  }
  let result = loaded.map_err(|error| {
    let cause = error
      .chain()
      .find_map(|cause| cause.downcast_ref::<std::io::Error>())
      .map(io_cause)
      .unwrap_or_else(|| {
        "辞書のメタデータ、形式または構成ファイルを読み込めません。".to_owned()
      });
    Problem::Startup(StartupError::new(
      "検索辞書の配置",
      cause,
      "辞書の形式と読み取り権限を確認してください。",
    ))
  });
  report.check(Label::Dictionary(role), result);
}

fn images(
  report: &mut Report,
  layout: &Layout,
  policy: &Policy,
  config: &Inspection,
) {
  if config.image_directories.is_empty() {
    return;
  }
  let base = layout.images().join(".storages");
  if !image_directory(report, layout, policy, &base) {
    return;
  }
  for name in &config.image_directories {
    image_directory(
      report,
      layout,
      policy,
      &base.join(format!("storage-{name}")),
    );
  }
}

// Missing additional storages are created by the authority at normal startup.
// Existing ones must be real directories under the managed image tree.
fn image_directory(
  report: &mut Report,
  layout: &Layout,
  policy: &Policy,
  path: &Path,
) -> bool {
  let result = (|| -> Result<bool> {
    check_path(path)?;
    match fs::symlink_metadata(path) {
      Ok(meta) => {
        ensure!(meta.is_dir(), "ディレクトリが必要です。");
        policy.check(layout.root(), path)?;
        Ok(true)
      }
      Err(error) if error.kind() == ErrorKind::NotFound => {
        Ok(false)
      }
      Err(error) => Err(anyhow::anyhow!(io_cause(&error))),
    }
  })();
  match result {
    Ok(true) => report.pass(Detail::ImageDirectory),
    Ok(false) => report.unchecked(Detail::ImageDirectoryAbsent),
    Err(_) => {
      report.fail(Detail::ImageDirectoryInvalid);
      return false;
    }
  }
  true
}

fn limits(report: &mut Report, a: Limits, c: Limits) {
  for (setting, authority, content) in [
    (
      Limit::DocumentBytes,
      a.max_document_bytes as u64,
      c.max_document_bytes as u64,
    ),
    (
      Limit::RelationHops,
      u64::from(a.max_relation_hops),
      u64::from(c.max_relation_hops),
    ),
    (
      Limit::UploadBytes,
      a.max_upload_bytes as u64,
      c.max_upload_bytes as u64,
    ),
  ] {
    if authority == content {
      report.pass(Detail::LimitMatch(setting));
    } else {
      report.fail(Detail::LimitMismatch(setting));
    }
  }
}

fn cross_check(
  report: &mut Report,
  configs: &BTreeMap<Role, Inspection>,
  peers: &BTreeMap<Role, PeerTls<'_>>,
) {
  super::check_public_url(report, configs);
  let content = configs.get(&Role::Content);
  // Configuration validation already rejects a zero destination port,
  // including when no local authority is installed.
  let target = content.and_then(|c| {
    let url = c.authority_url.as_ref()?;
    let port = url.port_or_known_default()?;
    // URL serialization brackets IPv6 addresses. A TLS server name uses
    // the literal itself, just like our listener comparison.
    let host = url
      .host_str()?
      .trim_start_matches('[')
      .trim_end_matches(']');
    Some((host, port))
  });
  let (Some(a), Some(c)) =
    (configs.get(&Role::Authority), content)
  else {
    report.unchecked(Detail::MissingPeer);
    return;
  };
  limits(report, a.limits, c.limits);
  // Same-family wildcard listeners overlap with all addresses of that family.
  // Cross-family wildcard behaviour depends on the OS's dual-stack policy.
  let same_port =
    a.listen.port() != 0 && a.listen.port() == c.listen.port();
  if same_port && overlap(a.listen, c.listen) {
    report.fail(Detail::ListenerConflict);
  } else if same_port
    && a.listen.is_ipv4() != c.listen.is_ipv4()
  {
    report.unchecked(Detail::SharedPort);
  } else {
    report.pass(Detail::NoConflict);
  }
  if let Some((host, port)) = target {
    let ip = host.parse::<IpAddr>().ok();
    let direct = if host.eq_ignore_ascii_case("localhost")
      || ip.is_some_and(|ip| ip.is_loopback())
    {
      check_loopback(report, ip, port, a.listen)
    } else if ip == Some(a.listen.ip())
      && !a.listen.ip().is_unspecified()
      && port == a.listen.port()
    {
      report.pass(Detail::DirectAddress);
      true
    } else {
      report.unchecked(Detail::PossibleRelay);
      false
    };
    check_certificates(report, peers, host, direct);
  }
  if let Some(url) = &a.public_origin {
    // WebAuthn requires a domain name, so only localhost can match locally.
    let host = url.host_str().unwrap_or_default();
    if c.listen.port() != 0
      && url.port_or_known_default() == Some(c.listen.port())
      && host.eq_ignore_ascii_case("localhost")
      && listens_on_default_loopback(c.listen.ip())
    {
      report.pass(Detail::PublicPortMatch);
    } else {
      // The browser-facing origin may be served by a reverse proxy, on a
      // different host or via port forwarding. Do not reject such layouts.
      report.unchecked(Detail::PublicRoute);
    }
  }
}

fn overlap(a: SocketAddr, b: SocketAddr) -> bool {
  a.ip() == b.ip()
    || (a.is_ipv4() == b.is_ipv4()
      && (a.ip().is_unspecified() || b.ip().is_unspecified()))
}

fn listens_on_default_loopback(listen: IpAddr) -> bool {
  listen.is_unspecified()
    || listen == Ipv4Addr::LOCALHOST
    || listen == Ipv6Addr::LOCALHOST
}

fn check_loopback(
  report: &mut Report,
  ip: Option<IpAddr>, // None for the name localhost.
  port: u16,
  listen: SocketAddr,
) -> bool {
  if listen.port() == 0 {
    report.unchecked(Detail::DynamicDestination);
    return false;
  }
  if port == listen.port() {
    if let Some(ip) = ip {
      if ip == listen.ip()
        || (ip.is_ipv4() == listen.is_ipv4()
          && listen.ip().is_unspecified())
      {
        report.pass(Detail::Loopback);
        return true;
      }
      if ip.is_ipv4()
        && listen.is_ipv6()
        && listen.ip().is_unspecified()
      {
        report.unchecked(Detail::DualStack);
        return false;
      }
    } else if listens_on_default_loopback(listen.ip()) {
      report.pass(Detail::Localhost);
      return true;
    } else if listen.ip().is_loopback() {
      report.unchecked(Detail::CheckResolution);
      return false;
    }
  }
  report.fail(Detail::LoopbackMismatch);
  false
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::checks::tests::{AUTHORITY, CONTENT, TestFailure};
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;

  #[cfg(unix)]
  #[test]
  fn tls_and_dictionary_errors_hide_configured_paths()
  -> Result<(), TestFailure> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir()?;
    let layout = Layout::new(dir.path(), Role::Content);
    let policy = Policy::new(false, &[Role::Content])?;
    let text = CONTENT
      .replace("[content]", "[content]\nsearch_dictionary = 'https://user:private-dict@example.invalid/path'")
      .replace("tls/web.pem", "tls/-----BEGIN PRIVATE KEY-----private-cert")
      .replace("tls/authority-ca.pem", "tls/private-ca\\u001B[31m")
      .replace("tls/client.key", "tls/https://private-key.invalid");
    let mut config = sousarc_config::validate(
      Role::Content,
      &layout.config(),
      &text,
    )?;
    config.tls.push((
      "private-setting\nprivate-input",
      layout.tls().join("private-extra"),
    ));
    for (_, path) in &config.tls {
      fs::create_dir_all(path.parent().unwrap())?;
      fs::write(path, "private-file-content")?;
      policy.apply(dir.path(), path)?;
    }
    // Existing files reach the TLS parser, whose own diagnostic has a target.
    let mut report = Report::default();
    tls(&mut report, &layout, &policy, &config);
    dictionary(&mut report, &layout, &config);
    let output = report.lines().join("\n");
    assert_eq!(report.failures, 2);
    assert!(output.contains("正常  TLS 設定項目（非表示）"));
    assert!(!report.to_string().contains("private-"));
    assert!(output.contains("設定項目　content.cert"));
    assert!(output.contains("設定項目　content.authority_ca"));
    assert!(!output.contains("private-cert"));
    assert!(output.contains("content.search_dictionary"));
    assert!(output.contains("中継"));
    assert!(!output.contains("tls/web.key"));
    for secret in ["private-", "-----BEGIN", "://", "\x1b"] {
      assert!(!output.contains(secret));
    }

    // The permissions layer can repeat a name in its error context.
    let cert = layout
      .tls()
      .join("-----BEGIN PRIVATE KEY-----private-cert");
    fs::set_permissions(
      cert,
      fs::Permissions::from_mode(0o600),
    )?;
    let mut report = Report::default();
    tls(&mut report, &layout, &policy, &config);
    let output = report.lines().join("\n");
    assert!(output.contains("失敗  content.cert"));
    assert!(!output.contains("private-"));
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn linked_dictionary_and_image_storage_do_not_repeat_hidden_root()
  -> Result<(), TestFailure> {
    use std::os::unix::fs::symlink;
    let dir = tempfile::tempdir()?;
    let root = dir.path().join("private-root\x1B[31m");
    let layout = Layout::new(&root, Role::Authority);
    let policy = Policy::new(false, &[Role::Authority])?;
    fs::create_dir_all(layout.dictionaries())?;
    fs::create_dir_all(layout.images())?;
    symlink("missing", layout.dictionaries().join("archive"))?;
    symlink("missing", layout.images().join(".storages"))?;
    let text = AUTHORITY.replace(
      "[authority]",
      "[authority]\nsearch_dictionary = 'archive'",
    ) + "\n[images.storages.archive]\nkind = 'filesystem'\n";
    let config = sousarc_config::validate(
      Role::Authority,
      &layout.config(),
      &text,
    )?;
    let mut report = Report::default();
    dictionary(&mut report, &layout, &config);
    images(&mut report, &layout, &policy, &config);
    let output = report.lines().join("\n");
    assert_eq!(report.failures, 2);
    assert!(output.contains("authority.search_dictionary"));
    assert!(output.contains("画像追加保存先"));
    assert!(!output.contains("private-root"));
    assert!(!output.contains('\x1B'));
    Ok(())
  }

  #[test]
  fn reports_every_shared_limit_mismatch() {
    let mut report = Report::default();
    limits(
      &mut report,
      Limits {
        max_document_bytes: 1,
        max_relation_hops: 2,
        max_upload_bytes: 3,
      },
      Limits {
        max_document_bytes: 4,
        max_relation_hops: 5,
        max_upload_bytes: 6,
      },
    );
    assert_eq!(report.failures, 3);
    for key in [
      "authority.max_document_bytes",
      "authority.max_relation_hops",
      "images.max_upload_bytes",
    ] {
      assert!(report.lines().iter().any(|line| {
        line.contains(key) && line.contains("不一致")
      }));
    }
  }

  fn connections(
    listen: Option<&str>,
    target: &str,
    content_listen: &str,
  ) -> Result<Report> {
    let mut configs = BTreeMap::new();
    if let Some(listen) = listen {
      configs.insert(
        Role::Authority,
        sousarc_config::validate(
          Role::Authority,
          Path::new("authority.toml"),
          &AUTHORITY.replace("127.0.0.1:9443", listen),
        )?,
      );
    }
    configs.insert(
      Role::Content,
      sousarc_config::validate(
        Role::Content,
        Path::new("content.toml"),
        &CONTENT
          .replace("127.0.0.1:8443", content_listen)
          .replace("localhost:9443", target),
      )?,
    );
    let mut report = Report::default();
    cross_check(&mut report, &configs, &BTreeMap::new());
    Ok(report)
  }

  fn connection_line(report: &Report, key: &str) -> String {
    let mut lines = report
      .lines()
      .into_iter()
      .filter(|line| line.contains(key));
    let line = lines.next().unwrap();
    assert!(lines.next().is_none());
    line
  }

  #[test]
  fn rejects_zero_destination_even_without_a_fixed_listener() {
    for (listen, target) in [
      (Some("127.0.0.1:0"), "localhost:0"),
      (Some("127.0.0.1:9443"), "127.0.0.1:0"),
      (Some("127.0.0.1:9443"), "relay.example.test:0"),
      (Some("192.0.2.1:0"), "192.0.2.1:0"),
      (None, "relay.example.test:0"),
    ] {
      let error = connections(listen, target, "127.0.0.1:8443")
        .expect_err(
          "port zero must fail configuration validation",
        )
        .to_string();
      assert!(
        error.contains("content.authority_url")
          && error.contains("ポートに 0")
      );
      assert!(!error.contains("relay.example.test"));
    }
  }

  #[test]
  fn localhost_checks_ports_without_assuming_name_resolution()
  -> Result<(), TestFailure> {
    for (listen, content, status) in [
      ("127.0.0.2:443", "127.0.0.2:8443", "未確認"),
      ("127.0.0.1:443", "127.0.0.1:8443", "正常"),
      ("[::1]:443", "[::1]:8443", "正常"),
      ("0.0.0.0:443", "[::]:8443", "正常"),
    ] {
      let report =
        connections(Some(listen), "localhost", content)?;
      assert_eq!(report.failures, 0);
      for key in ["content.authority_url", "auth.public_origin"]
      {
        let line = connection_line(&report, key);
        assert!(line.starts_with(status));
        if status == "正常" {
          assert!(line.contains("ポートが一致"));
          assert!(line.contains("名前解決は未確認"));
        }
      }
    }
    Ok(())
  }

  #[test]
  fn loopback_port_mismatch_precedes_address_uncertainty()
  -> Result<(), TestFailure> {
    for (listen, target) in [
      ("127.0.0.2:9443", "localhost:9444"),
      ("[::]:9443", "127.0.0.1:9444"),
    ] {
      let report =
        connections(Some(listen), target, "127.0.0.1:8444")?;
      assert_eq!(report.failures, 1);
      let url =
        connection_line(&report, "content.authority_url");
      assert!(url.starts_with("失敗") && !url.contains("9444"));
      let origin =
        connection_line(&report, "auth.public_origin");
      assert!(
        origin.starts_with("未確認") && origin.contains("中継")
      );
    }
    Ok(())
  }

  #[test]
  fn matches_explicit_ips_and_preserves_relay_uncertainty()
  -> Result<(), TestFailure> {
    for (listen, target, status) in [
      ("127.0.0.1:0", "localhost:9443", "未確認"),
      ("127.0.0.2:9443", "127.0.0.2:9443", "正常"),
      ("127.0.0.2:9443", "127.0.0.1:9443", "失敗"),
      ("0.0.0.0:9443", "127.0.0.2:9443", "正常"),
      ("0.0.0.0:9443", "[::1]:9443", "失敗"),
      ("[::1]:9443", "[::1]:9443", "正常"),
      ("192.0.2.1:9443", "192.0.2.1:9443", "正常"),
      ("127.0.0.1:9443", "relay.example.test:443", "未確認"),
    ] {
      let report =
        connections(Some(listen), target, "127.0.0.1:8443")?;
      assert_eq!(
        report.failures,
        usize::from(status == "失敗")
      );
      let line =
        connection_line(&report, "content.authority_url");
      assert!(line.starts_with(status));
    }
    Ok(())
  }

  #[test]
  fn cross_family_wildcard_can_accept_ipv4_loopback()
  -> Result<(), TestFailure> {
    let report = connections(
      Some("[::]:9443"),
      "127.0.0.1:9443",
      "127.0.0.1:8443",
    )?;
    assert_eq!(report.failures, 0);
    let line =
      connection_line(&report, "content.authority_url");
    assert!(
      line.starts_with("未確認")
        && line.contains("IPv6 ワイルドカード")
    );
    Ok(())
  }
}
