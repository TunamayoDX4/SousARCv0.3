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
use sousarc_transport::{TlsFile, client_tls, server_tls};
use std::{
  collections::BTreeMap,
  fs,
  io::ErrorKind,
  net::{IpAddr, SocketAddr},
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
      inspect(&mut report, &layout, &policy, &config);
      configs.insert(role, config);
    }
    cross_check(&mut report, &configs);
    report.unchecked("実際の起動ユーザーでのファイルアクセス・環境、待受可否、外部サービスとの通信、TLS ハンドシェイク（信頼関係・証明書の期限・ホスト名）、DB の接続・初期化・データの整合性、サービスの稼働状態");
    Ok(report)
  })
}

fn inspect(
  report: &mut Report,
  layout: &Layout,
  policy: &Policy,
  config: &Inspection,
) {
  let role = layout.role().name();
  report.pass(format!("{role}.listen = {}", config.listen));
  if config.listen.port() == 0 {
    report.unchecked(format!(
      "{role}.listen のポートは起動時に割り当てられます。"
    ));
  }
  tls(report, layout, policy, config);
  dictionary(report, layout, config);
  if layout.role() == Role::Authority {
    images(report, layout, policy, config);
  }
  environment(report, layout.role(), config, true);
}

fn tls(
  report: &mut Report,
  layout: &Layout,
  policy: &Policy,
  config: &Inspection,
) {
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
  report.check(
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
  if layout.role() == Role::Content {
    let result = (|| -> Result<()> {
      client_tls(
        file("content.authority_ca")?,
        file("content.client_cert")?,
        file("content.client_key")?,
      )?;
      Ok(())
    })();
    report.check("content 権威サーバー向け TLS（CA・クライアント証明書・秘密鍵の読込と構成）", result.map_err(with_config));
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
) {
  let (Some(a), Some(c)) = (
    configs.get(&Role::Authority),
    configs.get(&Role::Content),
  ) else {
    report.unchecked("配備両サービスの上限・待受・接続先・公開オリジンの照合（双方の設定が必要）");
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
  if let Some(url) = &c.authority_url {
    let host = url.host_str().unwrap_or_default();
    let port = url.port_or_known_default();
    if loopback_host(host) {
      if a.listen.port() == 0 {
        report.unchecked("content.authority_url の接続先ポート（authority.listen は起動時割り当て）");
      } else if port == Some(a.listen.port())
        && host_ip(host).is_some_and(|ip| ip.is_ipv4())
        && a.listen.is_ipv6()
        && a.listen.ip().is_unspecified()
      {
        report.unchecked("content.authority_url の IPv4 ループバック接続（authority.listen の IPv6 ワイルドカードが IPv4 を受け付けるかは OS の設定によります）");
      } else if port != Some(a.listen.port())
        || !reaches_loopback(host, a.listen.ip())
      {
        report.fail(format!("content.authority_url のループバック接続先と authority.listen が直接接続できる設定になっていません（接続先ポート {}, 待受 {}）。中継構成の場合はその設定を確認してください。", port.unwrap_or_default(), a.listen));
      } else {
        report.pass("content.authority_url と authority.listen のループバック接続設定");
      }
    } else if host_ip(host) == Some(a.listen.ip())
      && !a.listen.ip().is_unspecified()
      && port == Some(a.listen.port())
    {
      report.pass("content.authority_url と authority.listen の IP アドレス・ポートが一致");
    } else {
      report.unchecked(format!("content.authority_url と authority.listen の接続先整合（接続先ポート {}, 待受 {}。別ホスト・DNS・中継の可能性）", port.unwrap_or_default(), a.listen));
    }
  }
  if let Some(url) = &a.public_origin {
    let host = url.host_str().unwrap_or_default();
    if loopback_host(host)
      && url.port_or_known_default() == Some(c.listen.port())
      && reaches_loopback(host, c.listen.ip())
    {
      report.pass("auth.public_origin と content.listen のループバック接続設定");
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

fn loopback_host(host: &str) -> bool {
  host.eq_ignore_ascii_case("localhost")
    || host_ip(host).is_some_and(|ip| ip.is_loopback())
}

fn host_ip(host: &str) -> Option<IpAddr> {
  host
    .trim_start_matches('[')
    .trim_end_matches(']')
    .parse()
    .ok()
}

fn reaches_loopback(host: &str, listen: IpAddr) -> bool {
  if host.eq_ignore_ascii_case("localhost") {
    listen.is_loopback() || listen.is_unspecified()
  } else {
    host_ip(host).is_some_and(|ip| {
      ip == listen
        || (ip.is_ipv4() == listen.is_ipv4()
          && listen.is_unspecified())
    })
  }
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

  #[test]
  fn cross_family_wildcard_can_accept_ipv4_loopback()
  -> Result<()> {
    let authority = sousarc_config::validate(
      Role::Authority,
      Path::new("authority.toml"),
      &AUTHORITY.replace("127.0.0.1:9443", "[::]:9443"),
    )?;
    let content = sousarc_config::validate(
      Role::Content,
      Path::new("content.toml"),
      &CONTENT.replace("localhost:9443", "127.0.0.1:9443"),
    )?;
    let configs =
      [(Role::Authority, authority), (Role::Content, content)]
        .into();
    let mut report = Report::default();
    cross_check(&mut report, &configs);
    assert_eq!(report.failures, 0);
    assert!(
      report
        .lines
        .iter()
        .any(|line| line.starts_with("未確認")
          && line.contains("IPv6 ワイルドカード"))
    );
    Ok(())
  }
}
