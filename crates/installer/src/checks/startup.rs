use super::{Report, environment, validate_source};
use crate::{
  display::{
    self, config_error, path as safe_path, path_error,
  },
  distribution,
  permissions::Policy,
  settings,
};
use anyhow::{Context, Result, ensure};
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
    report.pass(
      "配備済み成果物の署名・ハッシュ・ビルド情報・権限・鍵",
    );
    let roles: Vec<_> = found.roles.keys().copied().collect();
    let policy = Policy::new(root.parent().is_none(), &roles)?;
    let mut configs = BTreeMap::new();
    for role in roles {
      let layout = Layout::new(root, role);
      report.pass(format!(
        "{} の配置・DB ディレクトリ・データ・接続鍵・ログ・キャッシュ{}",
        role.name(),
        if role == Role::Authority { "・画像" } else { "・Web・素材" }
      ));
      // Startup always uses the deployed file, even when the operator
      // keeps draft TOML files at the top of the same directory.
      let Some(source) = report.check(
        &format!("{} の設定読込", role.name()),
        settings::Source::at_root(root, role).map_err(|e| {
          path_error(&layout.config(), e, "設定を読めません。")
        }),
      ) else {
        continue;
      };
      let Some(config) = validate_source(&mut report, &source)
      else {
        report.unchecked(format!("{} の TLS・辞書・追加保存先・必要な環境変数（設定の検査に失敗）", role.name()));
        continue;
      };
      configs.insert(role, config);
    }
    inspect(&mut report, root, &policy, &configs);
    report.unchecked("実際の起動ユーザーでのファイルアクセス・環境、名前解決、待受可否、外部サービスとの通信、接続先との TLS ハンドシェイク、DB の接続・初期化・データの整合性、サービスの稼働状態");
    Ok(report)
  })
}

// Preview already holds the workspace lock and has read both service
// settings. Do not reopen the deployment or take a second distribution lock.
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
    report.pass(format!(
      "{}.listen = {}",
      role.name(),
      config.listen
    ));
    if config.listen.port() == 0 {
      report.unchecked(format!(
        "{}.listen のポートは起動時に割り当てられます。",
        role.name()
      ));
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
    let label = format!("{setting} {}", safe_path(path));
    let result = (|| -> Result<()> {
      let meta = fs::metadata(path)
        .map_err(|error| anyhow::anyhow!(io_cause(&error)))?;
      ensure!(
        meta.is_file(),
        "通常の PEM ファイルが必要です。"
      );
      if path.starts_with(layout.tls())
        && !path
          .components()
          .any(|part| part == Component::ParentDir)
      {
        policy.check(layout.root(), path).map_err(|e| {
          path_error(
            path,
            e,
            "TLS ファイルの権限を確認できません。",
          )
        })?;
      }
      Ok(())
    })();
    if report.check(&label, result).is_some() {
      files.insert(setting, TlsFile { setting, path });
    }
  }
  let file = |setting| -> Result<TlsFile<'_>> {
    files
      .get(setting)
      .copied()
      .context("必要な TLS ファイルの確認に失敗しました。")
  };
  let result = (|| -> Result<()> {
    match layout.role() {
      Role::Authority => {
        server_tls(
          file("authority.cert")?,
          file("authority.key")?,
          Some(file("authority.client_ca")?),
        )?;
      }
      Role::Content => {
        server_tls(
          file("content.cert")?,
          file("content.key")?,
          None,
        )?;
      }
    }
    Ok(())
  })();
  let with_config = |error: anyhow::Error| match error
    .downcast::<StartupError>(
  ) {
    Ok(error) => {
      // Transport diagnostics can embed the escaped paths of both files
      // in a mismatched pair. Replace the whole target before rendering.
      let error = config_error(error, &layout.config());
      if files
        .values()
        .any(|file| safe_path(file.path) == display::HIDDEN)
      {
        error.with_target(display::HIDDEN).into()
      } else {
        error.into()
      }
    }
    Err(error) => error,
  };
  let server = report.check(
    &format!(
      "{} サーバー TLS（証明書・秘密鍵{}の読込と構成）",
      layout.role().name(),
      if layout.role() == Role::Authority {
        "・クライアント CA"
      } else {
        ""
      }
    ),
    result.map_err(with_config),
  );
  let (cert, ca) = if layout.role() == Role::Content {
    let result = (|| -> Result<()> {
      client_tls(
        file("content.authority_ca")?,
        file("content.client_cert")?,
        file("content.client_key")?,
      )?;
      Ok(())
    })();
    report.check("content 権威サーバー向け TLS（CA・クライアント証明書・秘密鍵の読込と構成）", result.map_err(with_config))?;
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
    report.unchecked(
      "内部 TLS 証明書の相互照合（TLS 構成の検査に失敗）",
    );
    return;
  };
  let target = display::label(host);
  for (label, result) in [
    (
      "原典サーバー証明書",
      verify_server_certificate(
        content.ca,
        authority.cert,
        host,
      ),
    ),
    (
      "クライアント証明書",
      verify_client_certificate(authority.ca, content.cert),
    ),
  ] {
    match result {
      Ok(()) => report.pass(format!(
        "{label}（配備済みの内部 TLS、接続先 {target}）"
      )),
      Err(error) => {
        // Never repeat an unchecked path from a transport read error.
        let error = error.with_target(target);
        let message =
          format!("{label}（配備済みの内部 TLS）\n{error}");
        if direct {
          report.fail(message);
        } else {
          report.warn(format!("{message}\n実際の接続先が別ホスト・中継の場合は、そこで使用する証明書を確認してください。"));
        }
      }
    }
  }
}

fn dictionary(
  report: &mut Report,
  layout: &Layout,
  config: &Inspection,
) {
  let role = layout.role().name();
  let Some(name) = config.search_dictionary.as_deref() else {
    report
      .pass(format!("{role}.search_dictionary（指定なし）"));
    return;
  };
  let dir = match layout.dictionary(name) {
    Ok(dir) => dir,
    Err(error) => {
      report.fail(
        config_error(error, &layout.config()).to_string(),
      );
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
  let result = loaded.map_err(|error| {
      let cause = error.chain().find_map(|cause| cause.downcast_ref::<std::io::Error>())
        .map(io_cause)
        .unwrap_or_else(|| "辞書のメタデータ、形式または構成ファイルを読み込めません。".to_owned());
      anyhow::anyhow!("{cause}（{}）", safe_path(&dir))
    });
  if layout.role() == Role::Content
    && let Err(error) = &result
  {
    report.warn(format!(
      "content.search_dictionary の IPADIC ミラーを読み込めません。権威サーバーへ中継します。{error}"
    ));
    return;
  }
  report.check(
    &format!(
      "{role}.search_dictionary（{}）",
      if layout.role() == Role::Authority {
        "Lindera 読込"
      } else {
        "IPADIC ミラー読込"
      }
    ),
    result,
  );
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
  let label = format!("画像追加保存先 {}", safe_path(path));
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
    Ok(true) => report.pass(label),
    Ok(false) => report.unchecked(format!(
      "{label}（未作成。起動時の作成可否は未確認）"
    )),
    Err(error) => {
      let error = path_error(
        path,
        error,
        "保存先の経路と権限を確認してください。",
      );
      report.fail(format!("{label}\n{error:#}"));
      return false;
    }
  }
  true
}

fn limits(report: &mut Report, a: Limits, c: Limits) {
  for (setting, authority, content) in [
    (
      "authority.max_document_bytes",
      a.max_document_bytes as u64,
      c.max_document_bytes as u64,
    ),
    (
      "authority.max_relation_hops",
      u64::from(a.max_relation_hops),
      u64::from(c.max_relation_hops),
    ),
    (
      "images.max_upload_bytes",
      a.max_upload_bytes as u64,
      c.max_upload_bytes as u64,
    ),
  ] {
    if authority == content {
      report.pass(format!(
        "{setting} 両サービスで一致（{authority}）"
      ));
    } else {
      report.fail(format!("{setting} 上限が不一致（authority={authority}, content={content}）"));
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
  // The validated HTTPS origin has a host and a default port. A zero
  // destination port is invalid even without a local authority.
  let target = content.and_then(|c| {
    let url = c.authority_url.as_ref()?;
    let port = url.port_or_known_default()?;
    if port == 0 {
      report.fail("content.authority_url の接続先ポートに 0 は指定できません。ポートを省略するか、1〜65535 を指定してください。");
      return None;
    }
    // URL serialization brackets IPv6 addresses. A TLS server name uses
    // the literal itself, just like our listener comparison.
    let host = url.host_str()?.trim_start_matches('[').trim_end_matches(']');
    Some((host, port))
  });
  let (Some(a), Some(c)) =
    (configs.get(&Role::Authority), content)
  else {
    report.unchecked("配備両サービスの上限・待受・接続先・内部 TLS 証明書の照合（双方の設定が必要）");
    return;
  };
  limits(report, a.limits, c.limits);
  // Same-family wildcard listeners overlap with all addresses of that family.
  // Cross-family wildcard behaviour depends on the OS's dual-stack policy.
  let same_port =
    a.listen.port() != 0 && a.listen.port() == c.listen.port();
  if same_port && overlap(a.listen, c.listen) {
    report.fail(format!("authority.listen と content.listen が同じホスト上で競合します（{} / {}）", a.listen, c.listen));
  } else if same_port
    && a.listen.is_ipv4() != c.listen.is_ipv4()
  {
    report.unchecked("authority.listen と content.listen のポートが共通（IPv4/IPv6 の同時待受可否は OS の設定によります）");
  } else {
    report.pass("authority.listen と content.listen に静的に判定できる競合なし");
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
      report.pass("content.authority_url と authority.listen の IP アドレス・ポートが一致");
      true
    } else {
      report.unchecked(format!("content.authority_url と authority.listen の接続先整合（接続先ポート {port}, 待受 {}。別ホスト・DNS・中継の可能性）", a.listen));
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
      report.pass("auth.public_origin と content.listen のポートが一致（localhost の名前解決は未確認）");
    } else {
      // The browser-facing origin may be served by a reverse proxy, on a
      // different host or via port forwarding. Do not reject such layouts.
      report.unchecked(format!("auth.public_origin と content.listen の直接接続設定（公開ポート {}, 待受 {}。公開側の DNS・中継・ポート転送の確認が必要）", url.port_or_known_default().unwrap_or_default(), c.listen));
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
    report.unchecked("content.authority_url の接続先ポート（authority.listen は起動時割り当て）");
    return false;
  }
  if port == listen.port() {
    if let Some(ip) = ip {
      if ip == listen.ip()
        || (ip.is_ipv4() == listen.is_ipv4()
          && listen.ip().is_unspecified())
      {
        report.pass("content.authority_url と authority.listen のループバック接続設定");
        return true;
      }
      if ip.is_ipv4()
        && listen.is_ipv6()
        && listen.ip().is_unspecified()
      {
        report.unchecked("content.authority_url の IPv4 ループバック接続（authority.listen の IPv6 ワイルドカードが IPv4 を受け付けるかは OS の設定によります）");
        return false;
      }
    } else if listens_on_default_loopback(listen.ip()) {
      report.pass("content.authority_url と authority.listen のポートが一致（localhost の名前解決は未確認）");
      return true;
    } else if listen.ip().is_loopback() {
      report.unchecked(format!("content.authority_url と authority.listen のポートは一致しますが、localhost が {} に解決されるかは環境によります。", listen.ip()));
      return false;
    }
  }
  report.fail(format!("content.authority_url のループバック接続先と authority.listen が直接接続できる設定になっていません（接続先ポート {port}, 待受 {listen}）。中継構成の場合はその設定を確認してください。"));
  false
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::checks::tests::{AUTHORITY, CONTENT};

  #[cfg(unix)]
  #[test]
  fn tls_and_dictionary_errors_hide_configured_paths()
  -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir()?;
    let layout = Layout::new(dir.path(), Role::Content);
    let policy = Policy::new(false, &[Role::Content])?;
    let text = CONTENT
      .replace("[content]", "[content]\nsearch_dictionary = 'https://user:private-dict@example.invalid/path'")
      .replace("tls/web.pem", "tls/-----BEGIN PRIVATE KEY-----private-cert")
      .replace("tls/authority-ca.pem", "tls/private-ca\\u001B[31m")
      .replace("tls/client.key", "tls/https://private-key.invalid");
    let config = sousarc_config::validate(
      Role::Content,
      &layout.config(),
      &text,
    )?;
    for (_, path) in &config.tls {
      fs::create_dir_all(path.parent().unwrap())?;
      fs::write(path, "private-file-content")?;
      policy.apply(dir.path(), path)?;
    }
    // Existing files reach the TLS parser, whose own diagnostic has a target.
    let mut report = Report::default();
    tls(&mut report, &layout, &policy, &config);
    dictionary(&mut report, &layout, &config);
    let output = report.lines.join("\n");
    assert_eq!(report.failures, 2);
    assert!(output.contains("設定項目　content.cert"));
    assert!(output.contains("設定項目　content.authority_ca"));
    assert!(output.contains("対象　（非表示）"));
    assert!(output.contains("content.search_dictionary"));
    assert!(output.contains("中継"));
    assert!(output.contains("tls/web.key"));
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
    let output = report.lines.join("\n");
    assert!(output.contains("失敗  content.cert"));
    assert!(!output.contains("private-"));
    Ok(())
  }

  #[cfg(unix)]
  #[test]
  fn linked_dictionary_and_image_storage_do_not_repeat_hidden_root()
  -> Result<()> {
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
    let output = report.lines.join("\n");
    assert_eq!(report.failures, 2);
    assert!(output.contains("authority.search_dictionary"));
    assert!(output.contains("画像追加保存先"));
    assert!(output.contains(display::HIDDEN));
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
      assert!(report.lines.iter().any(
        |line| line.contains(key) && line.contains("不一致")
      ));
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

  fn connection_line<'a>(
    report: &'a Report,
    key: &str,
  ) -> &'a str {
    let mut lines =
      report.lines.iter().filter(|line| line.contains(key));
    let line = lines.next().unwrap();
    assert!(
      lines.next().is_none(),
      "duplicate result for {key}"
    );
    line
  }

  #[test]
  fn rejects_zero_destination_even_without_a_fixed_listener()
  -> Result<()> {
    for (listen, target) in [
      (Some("127.0.0.1:0"), "localhost:0"),
      (Some("127.0.0.1:9443"), "127.0.0.1:0"),
      (Some("127.0.0.1:9443"), "relay.example.test:0"),
      (Some("192.0.2.1:0"), "192.0.2.1:0"),
      (None, "relay.example.test:0"),
    ] {
      let report =
        connections(listen, target, "127.0.0.1:8443")?;
      assert_eq!(report.failures, 1, "{listen:?} {target}");
      let error =
        connection_line(&report, "content.authority_url");
      assert!(
        error.starts_with("失敗")
          && error.contains("ポートに 0")
      );
      assert!(!error.contains("relay.example.test"));
    }
    Ok(())
  }

  #[test]
  fn localhost_checks_ports_without_assuming_name_resolution()
  -> Result<()> {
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
        assert!(line.starts_with(status), "{listen} {line}");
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
  -> Result<()> {
    for (listen, target) in [
      ("127.0.0.2:9443", "localhost:9444"),
      ("[::]:9443", "127.0.0.1:9444"),
    ] {
      let report =
        connections(Some(listen), target, "127.0.0.1:8444")?;
      assert_eq!(report.failures, 1);
      let url =
        connection_line(&report, "content.authority_url");
      assert!(url.starts_with("失敗") && url.contains("9444"));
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
  -> Result<()> {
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
      assert!(
        line.starts_with(status),
        "{listen} {target} {line}"
      );
    }
    Ok(())
  }

  #[test]
  fn cross_family_wildcard_can_accept_ipv4_loopback()
  -> Result<()> {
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
