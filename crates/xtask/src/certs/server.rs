use super::{
  HTTPS, INTERNAL, Profile, issue, openssl, stage_tls,
};
use anyhow::{Result, ensure};
use sousarc_transport::{TlsFile, client_tls, server_tls};
use std::{net::IpAddr, path::Path};

pub(crate) fn stage_internal(
  stage: &Path,
  host: &str,
) -> Result<()> {
  let host = Host::parse(host)?;
  stage_tls(stage, &INTERNAL, |dir| {
    issue(dir, Profile::Internal { san: &host.san })?;
    verify(dir, &host)
  })?;
  Ok(())
}

pub(crate) fn validate_public_host(host: &str) -> Result<()> {
  ensure!(
    Host::parse(host).is_ok()
      && host.parse::<IpAddr>().is_err(),
    "公開オリジンの DNS ホスト名を指定してください。例 app.example.test"
  );
  Ok(())
}

pub(crate) fn stage_https(
  stage: &Path,
  host: &str,
) -> Result<()> {
  validate_public_host(host)?;
  let host = Host::parse(host)?;
  stage_tls(stage, &[HTTPS], |dir| {
    issue(dir, Profile::Https { san: &host.san })?;
    verify_server(dir, &host, "public-ca.pem", "web.pem")?;
    server_tls(
      TlsFile {
        setting: "content.cert",
        path: &dir.join("web.pem"),
      },
      TlsFile {
        setting: "content.key",
        path: &dir.join("web.key"),
      },
      None,
    )?;
    Ok(())
  })?;
  Ok(())
}

struct Host<'a> {
  name: &'a str,
  san: String,
  verify_option: &'static str,
}

impl<'a> Host<'a> {
  fn parse(host: &'a str) -> Result<Self> {
    if let Ok(ip) = host.parse::<IpAddr>() {
      return Ok(Self {
        name: host,
        san: format!("IP:{ip}"),
        verify_option: "-verify_ip",
      });
    }

    // This value becomes part of an OpenSSL extension file. Accept
    // only DNS labels, including ASCII IDNs normalized by the URL parser.
    let name = host.strip_suffix('.').unwrap_or(host);
    ensure!(
      name.len() <= 253
        && name.split('.').all(|label| {
          (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
              .bytes()
              .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && name.rsplit('.').next().is_some_and(|last| {
          last.bytes().any(|b| !b.is_ascii_digit())
        }),
      "content.authority_url のホストには DNS 名または IP アドレスが必要です。"
    );
    Ok(Self {
      name,
      san: format!("DNS:{name}"),
      verify_option: "-verify_hostname",
    })
  }
}

fn verify_server(
  dir: &Path,
  host: &Host<'_>,
  ca: &str,
  leaf: &str,
) -> Result<()> {
  openssl(
    dir,
    "Verify TLS server certificate and host",
    &[
      "verify",
      "-trusted",
      ca,
      "-purpose",
      "sslserver",
      host.verify_option,
      host.name,
      leaf,
    ],
  )?;
  Ok(())
}

fn verify(dir: &Path, host: &Host<'_>) -> Result<()> {
  verify_server(
    dir,
    host,
    "authority-ca.pem",
    "authority.pem",
  )?;
  openssl(
    dir,
    "Verify client certificate",
    &[
      "verify",
      "-trusted",
      "client-ca.pem",
      "-purpose",
      "sslclient",
      "client.pem",
    ],
  )?;

  // Load the exact files that will be linked into the two TLS
  // directories, including the opposite side's trust anchor.
  server_tls(
    TlsFile {
      setting: "authority.cert",
      path: &dir.join("authority.pem"),
    },
    TlsFile {
      setting: "authority.key",
      path: &dir.join("authority.key"),
    },
    Some(TlsFile {
      setting: "authority.client_ca",
      path: &dir.join("client-ca.pem"),
    }),
  )?;
  client_tls(
    TlsFile {
      setting: "content.authority_ca",
      path: &dir.join("authority-ca.pem"),
    },
    TlsFile {
      setting: "content.client_cert",
      path: &dir.join("client.pem"),
    },
    TlsFile {
      setting: "content.client_key",
      path: &dir.join("client.key"),
    },
  )?;
  Ok(())
}

#[cfg(test)]
#[test]
fn verification_rejects_wrong_host_usage_roots_and_keys()
-> Result<()> {
  use std::fs;
  let scratch = tempfile::tempdir()?;
  let dir = scratch.path();
  let host = Host::parse("a.example")?;
  issue(dir, Profile::Internal { san: &host.san })?;
  verify(dir, &host)?;
  assert!(verify(dir, &Host::parse("b.example")?).is_err());
  for (leaf, other, purpose) in [
    ("authority", "client", "sslclient"),
    ("client", "authority", "sslserver"),
  ] {
    let ca = format!("{leaf}-ca.pem");
    let cert = format!("{leaf}.pem");
    assert!(!dir.join(format!("{leaf}-ca.key")).exists());
    assert!(
      openssl(
        dir,
        "Wrong EKU",
        &[
          "verify", "-trusted", &ca, "-purpose", purpose, &cert
        ]
      )
      .is_err()
    );
    let root = dir.join(ca);
    let original = fs::read(&root)?;
    fs::copy(dir.join(format!("{other}-ca.pem")), &root)?;
    assert!(verify(dir, &host).is_err());
    fs::write(root, original)?;

    let key = dir.join(format!("{leaf}.key"));
    let backup = dir.join("original.key");
    fs::rename(&key, &backup)?;
    fs::copy(dir.join(format!("{other}.key")), &key)?;
    assert!(verify(dir, &host).is_err());
    fs::remove_file(&key)?;
    fs::rename(backup, key)?;
  }
  Ok(())
}
