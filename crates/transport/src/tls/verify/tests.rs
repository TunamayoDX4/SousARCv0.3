use super::*;
use std::{path::Path, time::Duration};

// Ed25519 test certificates only. Both leaves have the same intermediate,
// and only the second of the two same-subject roots signed that intermediate.
const ROOTS: &str = "tests/fixtures/roots.pem";
const WRONG_CA: &str = "tests/fixtures/wrong-ca.pem";
const SERVER: &str = "tests/fixtures/server.pem";
const CLIENT: &str = "tests/fixtures/client.pem";
const DNS: &str = "origin.example.test";
const START: u64 = 1_735_689_600; // 2025-01-01 00:00:00 UTC
const END: u64 = 1_767_225_600; // 2026-01-01 00:00:00 UTC

fn file<'a>(
  setting: &'static str,
  path: &'a str,
) -> TlsFile<'a> {
  TlsFile {
    setting,
    path: Path::new(path),
  }
}

fn check(
  peer: Peer<'_>,
  ca: &str,
  cert: &str,
  seconds: u64,
) -> Result<(), StartupError> {
  let (trust, identity) = match peer {
    Peer::Server(_) => {
      ("content.authority_ca", "authority.cert")
    }
    Peer::Client => {
      ("authority.client_ca", "content.client_cert")
    }
  };
  verify_at(
    file(trust, ca),
    file(identity, cert),
    peer,
    UnixTime::since_unix_epoch(Duration::from_secs(seconds)),
  )
}

fn rejects(
  result: Result<(), StartupError>,
  expected: &[&str],
) {
  let error = result.unwrap_err().to_string();
  for text in expected {
    assert!(error.contains(text), "{error}");
  }
  for hidden in [
    DNS,
    "localhost",
    "192.0.2.",
    "2001:db8:",
    "private",
    "fixtures",
    ".pem",
    "BEGIN CERTIFICATE",
    "MAMCAQE=",
    "InvalidCertificate",
  ] {
    assert!(!error.contains(hidden), "{error}");
  }
}

#[test]
fn verifies_dns_and_ip_sans_with_a_chain_and_multiple_roots() {
  for host in [DNS, "192.0.2.1", "2001:db8::1"] {
    check(Peer::Server(host), ROOTS, SERVER, START).unwrap();
  }
  // No SAN on the client certificate.
  check(Peer::Client, ROOTS, CLIENT, START).unwrap();
}

#[test]
fn rejects_wrong_names_without_disclosing_hosts_or_paths() {
  // The server's common name is localhost, but it is absent from the SAN.
  for host in
    ["localhost", "private.test", "192.0.2.2", "2001:db8::2"]
  {
    rejects(
      check(Peer::Server(host), ROOTS, SERVER, START),
      &[
        "content.authority_url",
        "authority.cert",
        "一致しません",
        "SAN",
      ],
    );
  }
  rejects(
    check(
      Peer::Server("private.test:9443"),
      ROOTS,
      SERVER,
      START,
    ),
    &["content.authority_url", "DNS 名"],
  );
}

#[test]
fn rejects_untrusted_chains_in_both_directions() {
  rejects(
    check(Peer::Server(DNS), WRONG_CA, SERVER, START),
    &["content.authority_ca", "authority.cert", "署名"],
  );
  rejects(
    check(Peer::Client, WRONG_CA, CLIENT, START),
    &["authority.client_ca", "content.client_cert", "署名"],
  );
  rejects(
    check(
      Peer::Server(DNS),
      ROOTS,
      "tests/fixtures/server-leaf.pem",
      START,
    ),
    &["content.authority_ca", "authority.cert", "中間証明書"],
  );
}

#[test]
fn checks_validity_boundaries_in_both_directions() {
  for (time, cause) in
    [(START - 1, "開始前"), (END + 1, "期限切れ")]
  {
    rejects(
      check(Peer::Server(DNS), ROOTS, SERVER, time),
      &["authority.cert", cause],
    );
    rejects(
      check(Peer::Client, ROOTS, CLIENT, time),
      &["content.client_cert", cause],
    );
  }
  check(Peer::Server(DNS), ROOTS, SERVER, END).unwrap();
  check(Peer::Client, ROOTS, CLIENT, END).unwrap();
}

#[test]
fn rejects_certificates_for_the_opposite_purpose() {
  rejects(
    check(Peer::Server(DNS), ROOTS, CLIENT, START),
    &["authority.cert", "用途", "サーバー認証"],
  );
  rejects(
    check(Peer::Client, ROOTS, SERVER, START),
    &["content.client_cert", "用途", "クライアント認証"],
  );
}

#[test]
fn malformed_leaf_diagnostics_do_not_expose_file_contents() {
  let invalid = "tests/fixtures/invalid.pem";
  rejects(
    verify_server_certificate(
      file("content.authority_ca", ROOTS),
      file("authority.cert", invalid),
      DNS,
    ),
    &["authority.cert", "証明書の形式"],
  );
  rejects(
    verify_client_certificate(
      file("authority.client_ca", ROOTS),
      file("content.client_cert", invalid),
    ),
    &["content.client_cert", "証明書の形式"],
  );
}
