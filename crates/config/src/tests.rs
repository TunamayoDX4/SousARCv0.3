use super::*;
use sousarc_layout::Role;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::path::Path;

const AUTHORITY: &str = r#"
[authority]
listen = "127.0.0.1:9443"
cert = "tls/authority.pem"
key = "tls/authority.key"
client_ca = "tls/client-ca.pem"

[storage]
driver = "fjall"

[auth]
public_origin = "https://localhost:8443"
rp_id = "localhost"
"#;

const CONTENT: &str = r#"
[content]
listen = "[::1]:8443"
cert = "tls/web.pem"
key = "tls/web.key"
authority_url = "https://localhost:9443"
authority_ca = "tls/authority-ca.pem"
client_cert = "tls/client.pem"
client_key = "tls/client.key"
"#;

const FILE: &str = "no-config-dir/settings.toml";

#[test]
fn logging_defaults_and_partial_tables_follow_the_role() {
  use sousarc_log_schema::{Level, LoggingSettings, Service};
  for (role, service, input) in [
    (Role::Authority, Service::Authority, AUTHORITY),
    (Role::Content, Service::Content, CONTENT),
  ] {
    let defaults = LoggingSettings::for_service(service);
    assert_eq!(inspect(role, input).logging, defaults);
    let input = format!(
      "{input}\n[logging]\nlevel = 'TRACE'\ndb_level = 'WARN'\nconnection_level = 'ERROR'\nslow_db_ms = 1\n"
    );
    let settings = inspect(role, &input).logging;
    assert_eq!(
      settings,
      LoggingSettings {
        level: Level::Trace,
        db_level: Level::Warn,
        connection_level: Level::Error,
        slow_db_ms: 1,
        ..defaults
      }
    );
    let input = format!(
      "{input}\n[logging.authority]\nkey_rotation_days = 7"
    );
    if role == Role::Authority {
      let policy =
        inspect(role, &input).logging.authority.unwrap();
      assert_eq!(policy.key_rotation_days, 7);
      assert_eq!(policy.deleted_lookup_days, 180);
      assert_eq!(policy.pre_delete_history_days, 30);
    } else {
      invalid(role, &input, "logging.authority", "Content");
    }
  }
}

#[test]
fn rolling_is_optional_and_local_to_each_service() {
  for (role, base) in
    [(Role::Authority, AUTHORITY), (Role::Content, CONTENT)]
  {
    let read = |fields: &str| {
      inspect(
        role,
        &format!("{base}\n[logging.rolling]\n{fields}"),
      )
      .logging
    };
    assert_eq!(read(""), inspect(role, base).logging);
    let parsed =
      read("interval_seconds = 3600\nmax_files = 24");
    assert_eq!(parsed.rolling.interval_seconds, 3600);
    assert_eq!(parsed.rolling.max_files, 24);
    assert_eq!(
      read("max_files = 1").rolling.interval_seconds,
      86_400
    );
    assert_eq!(
      read("interval_seconds = 1").rolling.max_files,
      0
    );
    let upper = read(
      "interval_seconds = 4294967295\nmax_files = 4294967295",
    );
    assert_eq!(upper.rolling.interval_seconds, u32::MAX);
    assert_eq!(upper.rolling.max_files, u32::MAX);
    invalid(
      role,
      &format!(
        "{base}\n[logging.rolling]\ninterval_seconds = 0"
      ),
      "logging.rolling.interval_seconds",
      "秒",
    );
  }
}

#[test]
fn logging_rejects_unknown_keys_duplicates_and_invalid_ranges()
{
  for (role, base) in
    [(Role::Authority, AUTHORITY), (Role::Content, CONTENT)]
  {
    for value in ["[]", "['TRACE']", "['INFO','DEBUG','TRACE']"]
    {
      let text = format!("logging = {value}\n{base}");
      assert!(validate(role, Path::new(FILE), &text).is_err());
    }
    for suffix in [
      "authority = []",
      "authority = [7, 1, 1]",
      "private-key = 'private-value'",
      "path = '/private-value'",
      "filter = 'private-value'",
      "level = 'private-value'",
      "level = 'trace'",
      "db_level = 'OFF'",
      "connection_level = 'INFO'\nconnection_level = 'WARN'",
      "slow_db_ms = -1",
      "slow_db_ms = 0",
      "slow_db_ms = 600001",
      "segment_mib = 0",
      "segment_mib = 1025",
      "segment_mib = 4294967295",
      "operational_cap_mib = 255",
      "audit_cap_mib = 127",
      "audit_cap_mib = 1048577",
      "db_days = 0",
      "error_days = 3651",
      "application_days = 1.5",
      "audit_days = 9223372036854775807",
      "rolling = [3600, 1]",
      "rolling = 'private-value'",
      "[logging.rolling]\nprivate-key = 'private-value'",
      "[logging.rolling]\ninterval_seconds = -1",
      "[logging.rolling]\ninterval_seconds = 1.5",
      "[logging.rolling]\ninterval_seconds = 4294967296",
      "[logging.rolling]\nmax_files = 'private-value'",
      "[logging.rolling]\nmax_files = -1",
      "[logging.rolling]\nmax_files = 4294967296",
      "[logging.rolling]\nmax_files = 1\nmax_files = 2",
      "[logging.authority]\nprivate-key = 'private-value'",
      "[logging.authority]\nkey_rotation_days = 0",
      "[logging.authority]\npre_delete_history_days = 4294967295",
    ] {
      let text = format!("{base}\n[logging]\n{suffix}");
      let error =
        validate(role, Path::new(FILE), &text).unwrap_err();
      assert_eq!(
        error.code(),
        sousarc_log_schema::Code::StartupConfig
      );
      let message = error.to_string();
      assert!(message.contains("修正　"));
      assert!(!message.contains("private-"));
      assert!(!message.contains(FILE));
    }
    let text = format!(
      "{base}\n[logging]\nsegment_mib = 1024\noperational_cap_mib = 4096\naudit_cap_mib = 2048\nslow_db_ms = 600000\nerror_days = 3650"
    );
    assert_eq!(inspect(role, &text).logging.segment_mib, 1024);
  }
  for suffix in [
    "audit_days = 209",
    "[logging.authority]\ndeleted_lookup_days = 181",
    "[logging.authority]\npre_delete_history_days = 31",
  ] {
    let text = format!("{AUTHORITY}\n[logging]\n{suffix}");
    invalid(Role::Authority, &text, "logging", "合計以上");
  }
  for input in [
    format!("{CONTENT}\n[logging.authority]"),
    format!("logging.authority = {{}}\n{CONTENT}"),
  ] {
    invalid(
      Role::Content,
      &input,
      "logging.authority",
      "Content",
    );
  }
}

#[test]
fn inspection_debug_omits_paths_urls_and_environment_names() {
  let text = CONTENT
    .replace("tls/web.pem", "private-key.pem")
    .replace(
      "https://localhost:9443",
      "https://private.test:9443",
    );
  let inspected = inspect(Role::Content, &text);
  assert!(!format!("{inspected:?}").contains("private"));
  let public =
    PublicUrl::parse("https://private.test").unwrap();
  assert!(!format!("{public:?}").contains("private"));
  let storage = StorageConfig::Filesystem {
    root: Some("private-dir".into()),
  };
  assert!(!format!("{storage:?}").contains("private"));
}

#[test]
fn public_urls_keep_the_origin_and_internal_destination_separate()
 {
  let authority = inspect(Role::Authority, AUTHORITY);
  let root = authority.public_url.unwrap();
  assert_eq!(root.path(), "");
  assert_eq!(root.base(), "https://localhost:8443");
  assert!(root.matches_content(
    inspect(Role::Content, CONTENT).public_url.as_ref()
  ));
  for suffix in ["", "/"] {
    let url =
      PublicUrl::parse(&format!("{}{suffix}", root.base()))
        .unwrap();
    assert!(root.matches_content(Some(&url)));
    assert_eq!(
      PublicUrl::parse(&format!(
        "https://EXAMPLE.test:443{suffix}"
      ))
      .unwrap()
      .base(),
      "https://example.test"
    );
  }
  let path = "/App-1/a_2.~";
  let authority = inspect(
    Role::Authority,
    &format!("{AUTHORITY}public_path = \"{path}\"\n"),
  );
  let public = authority.public_url.unwrap();
  let content = inspect(
    Role::Content,
    &format!(
      "{CONTENT}public_url = \"https://LOCALHOST:8443{path}/\"\n"
    ),
  );
  assert_eq!(public.origin(), root.base());
  assert_eq!(
    public.origin_url(),
    &authority.public_origin.unwrap()
  );
  assert_eq!(public.path(), path);
  assert_eq!(public.base(), format!("{}{path}", root.base()));
  assert_eq!(
    content.authority_url.unwrap().as_str(),
    "https://localhost:9443/"
  );
  assert!(public.matches_content(content.public_url.as_ref()));
  assert!(!root.matches_content(content.public_url.as_ref()));
  assert!(!public.matches_content(None));
  for other in [
    "https://localhost:8443",
    "https://localhost:8443/app-1/a_2.~",
    "https://localhost/App-1/a_2.~",
    "https://other.test:8443/App-1/a_2.~",
  ] {
    assert!(!public.matches_content(Some(
      &PublicUrl::parse(other).unwrap()
    )));
  }
}

#[test]
fn public_hosts_and_rp_ids_require_valid_dns_labels() {
  let long = "a".repeat(64);
  let too_long = format!("{}example.test", "abc.".repeat(61));
  for host in [
    "a..example.test",
    "*.example.test",
    "_app.example.test",
    "-app.example.test",
    "app-.example.test",
    ".example.test",
    &format!("{long}.example.test"),
    &too_long,
  ] {
    let config = AUTHORITY
      .replace(
        "https://localhost:8443",
        &format!("https://{host}"),
      )
      .replace("\"localhost\"", "\"example.test\"");
    invalid(
      Role::Authority,
      &config,
      "auth.public_origin",
      "正規形式",
    );
    let public =
      format!("https://{host}/apps/Arc-1.2_~/sousarcv3");
    invalid(
      Role::Content,
      &format!("{CONTENT}public_url = {public:?}"),
      "content.public_url",
      "公開 URL",
    );
  }
  for rp in ["-bad", "app..test", "Example.test", &long] {
    invalid(
      Role::Authority,
      &AUTHORITY.replace("\"localhost\"", &format!("{rp:?}")),
      "auth.rp_id",
      "RP ID の形式",
    );
  }
  let host = format!("{}.example.test", "a".repeat(63));
  let config = AUTHORITY
    .replace(
      "https://localhost:8443",
      &format!("https://{host}"),
    )
    .replace("\"localhost\"", "\"example.test\"");
  let a = inspect(Role::Authority, &config).public_url.unwrap();
  let c =
    PublicUrl::parse(&format!("https://{host}:443/")).unwrap();
  assert!(a.matches_content(Some(&c)));
}

#[test]
fn malformed_public_mounts_are_rejected_before_normalization() {
  for path in [
    "//",
    "/a//b",
    "/a//",
    "/.",
    "/a/./b",
    "/a/../b",
    "/..",
    "/%2e%2e",
    "/%61",
    "/a%2Fb",
    "/a\\b",
    "/a b",
    "/a\tb",
    "/a\nb",
    "/.well-known",
    "/.well-known/arc",
    "/配下",
    "/a?",
    "/a#b",
    "/x:y",
  ] {
    invalid(
      Role::Authority,
      &format!("{AUTHORITY}public_path = {path:?}"),
      "auth.public_path",
      "配置パス",
    );
    let url = format!("https://private-host{path}");
    invalid(
      Role::Content,
      &format!("{CONTENT}public_url = {url:?}"),
      "content.public_url",
      "公開 URL",
    );
  }
  for path in ["", "/", "arc", "/arc/"] {
    invalid(
      Role::Authority,
      &format!("{AUTHORITY}public_path = {path:?}"),
      "auth.public_path",
      "配置パス",
    );
  }
  for url in [
    "",
    "/arc",
    "http://private-host",
    "https:///arc",
    "https://@private-host",
    "https://private-value:private-secret@private-host/arc",
    " https://private-host",
    "https://private-host?x",
    "https://private-host#",
    "https://private-host:",
    "https://private-host:0",
    "https://private-host:99999",
    "https://127.0.0.1",
    "https://private-host\\arc",
    "https://private%2Dhost",
  ] {
    invalid(
      Role::Content,
      &format!("{CONTENT}public_url = {url:?}"),
      "content.public_url",
      "公開 URL",
    );
  }
  invalid(
    Role::Content,
    &format!("{CONTENT}public_url = 1"),
    "content.public_url",
    "公開先",
  );
  invalid(
    Role::Authority,
    &format!("{AUTHORITY}public_path = false"),
    "auth.public_path",
    "配置パス",
  );
}

fn inspect(role: Role, input: &str) -> Inspection {
  validate(role, Path::new(FILE), input).unwrap()
}

fn invalid(
  role: Role,
  input: &str,
  setting: &str,
  cause: &str,
) {
  let error = validate(role, Path::new(FILE), input)
    .unwrap_err()
    .to_string();
  assert!(error.contains("工程　"));
  assert!(error.contains("修正　"));
  assert!(!error.contains(FILE));
  assert!(error.contains(setting));
  assert!(error.contains(cause));
  for secret in [
    "private-value",
    "private-secret",
    "private-host",
    "private-key",
  ] {
    assert!(!error.contains(secret));
  }
}

#[test]
fn both_roles_use_defaults_and_resolve_every_tls_path_without_io()
 {
  let defaults = Limits {
    max_document_bytes: 134_217_728,
    max_relation_hops: 8,
    max_upload_bytes: 33_554_432,
  };
  let authority = inspect(Role::Authority, AUTHORITY);
  let content = inspect(Role::Content, CONTENT);
  assert_eq!(authority.limits, defaults);
  assert_eq!(content.limits, defaults);
  assert_eq!(authority.listen.port(), 9443);
  assert_eq!(content.listen.port(), 8443);
  assert_eq!(
    authority
      .public_origin
      .unwrap()
      .origin()
      .ascii_serialization(),
    "https://localhost:8443"
  );
  assert!(authority.authority_url.is_none());
  assert_eq!(
    content
      .authority_url
      .unwrap()
      .origin()
      .ascii_serialization(),
    "https://localhost:9443"
  );
  assert!(content.public_origin.is_none());
  assert!(authority.environment.is_empty());
  assert!(content.environment.is_empty());
  assert!(authority.image_directories.is_empty());
  assert!(content.image_directories.is_empty());

  let tls: BTreeMap<_, _> =
    authority.tls.into_iter().chain(content.tls).collect();
  assert_eq!(
    tls.keys().copied().collect::<BTreeSet<_>>(),
    TLS_KEYS.into()
  );
  for (setting, filename) in [
    ("authority.cert", "authority.pem"),
    ("authority.key", "authority.key"),
    ("authority.client_ca", "client-ca.pem"),
    ("content.cert", "web.pem"),
    ("content.key", "web.key"),
    ("content.authority_ca", "authority-ca.pem"),
    ("content.client_cert", "client.pem"),
    ("content.client_key", "client.key"),
  ] {
    assert_eq!(
      tls[setting],
      Path::new("no-config-dir/tls").join(filename)
    );
  }
  let example = include_str!("../../../examples/local.toml");
  for role in Role::ALL {
    assert_eq!(inspect(role, example).limits, defaults);
  }
}

#[test]
fn only_used_environment_names_and_nonlocal_filesystem_names_are_listed()
 {
  let input = AUTHORITY
    .replace("driver = \"fjall\"", "driver = \"postgresql\"");
  let input = format!(
    r#"{input}
email_delivery_enabled = true
smtp_host = "localhost"
smtp_port = 1025
smtp_tls = false
mail_from = "sender@example.test"
smtp_username_env = "TEST_CONFIG_SMTP_USER"
smtp_password_env = "TEST_CONFIG_SMTP_PASSWORD"

[images]
active_storage = "archive"
max_upload_bytes = 1024
[images.storages.archive]
kind = "filesystem"
[images.storages.backup]
kind = "s3"
endpoint = "http://[::1]:9000/bucket"
region = "local"
bucket = "images"
prefix = "/originals/"
access_key_env = "TEST_CONFIG_S3_ACCESS"
secret_key_env = "TEST_CONFIG_S3_SECRET"
"#
  );
  let authority = inspect(Role::Authority, &input);
  assert_eq!(authority.limits.max_upload_bytes, 1024);
  assert_eq!(authority.image_directories, ["archive"]);
  assert_eq!(
    authority.environment.keys().collect::<Vec<_>>(),
    [
      "SOUSARC_DATABASE_URL",
      "TEST_CONFIG_S3_ACCESS",
      "TEST_CONFIG_S3_SECRET",
      "TEST_CONFIG_SMTP_PASSWORD",
      "TEST_CONFIG_SMTP_USER",
    ]
  );
  let shared = input
    .replace("TEST_CONFIG_SMTP_PASSWORD", DEFAULT_DB_ENV)
    .replace("TEST_CONFIG_S3_SECRET", DEFAULT_DB_ENV);
  let shared = inspect(Role::Authority, &shared);
  assert_eq!(shared.environment.len(), 3);
  assert_eq!(
    shared.environment[DEFAULT_DB_ENV],
    [
      "storage.url_env",
      "auth.smtp_password_env",
      "images.storages.*.secret_key_env",
    ]
    .into()
  );
  let input = input
    .replace(
      "email_delivery_enabled = true",
      "email_delivery_enabled = false",
    )
    .replace(
      "smtp_port = 1025",
      "smtp_port = \"private-value\"",
    )
    .replace("smtp_host = \"localhost\"", "smtp_host = 123");
  let authority = inspect(Role::Authority, &input);
  assert_eq!(
    authority.environment.keys().collect::<Vec<_>>(),
    [
      "SOUSARC_DATABASE_URL",
      "TEST_CONFIG_S3_ACCESS",
      "TEST_CONFIG_S3_SECRET",
    ]
  );
}

#[test]
fn invalid_required_fields_and_common_limits_are_safe() {
  for (role, input) in
    [(Role::Authority, AUTHORITY), (Role::Content, CONTENT)]
  {
    let section = role.name();
    for (setting, replacement, cause) in [
      ("listen", "\"private-value\"", "形式"),
      ("cert", "123", "型"),
      ("key", "\"\"", "パスが無効"),
    ] {
      let edited = input
        .lines()
        .map(|line| {
          if line.starts_with(&format!("{setting} = ")) {
            format!("{setting} = {replacement}")
          } else {
            line.to_owned()
          }
        })
        .collect::<Vec<_>>()
        .join("\n");
      invalid(
        role,
        &edited,
        &format!("{section}.{setting}"),
        cause,
      );
    }
    let missing_key = input
      .lines()
      .filter(|line| !line.starts_with("key = "))
      .collect::<Vec<_>>()
      .join("\n");
    invalid(
      role,
      &missing_key,
      &format!("{section}.key"),
      "必須",
    );
    invalid(
      role,
      &format!("{input}\n[images]\nmax_upload_bytes = 0"),
      "images",
      "容量",
    );
    let limits = if role == Role::Authority {
      input.replace(
        "[authority]",
        "[authority]\nmax_document_bytes = 0",
      )
    } else {
      format!("{input}\n[authority]\nmax_document_bytes = 0")
    };
    invalid(
      role,
      &limits,
      "authority.max_document_bytes",
      "上限がゼロ",
    );
    invalid(
      role,
      &limits.replace(
        "max_document_bytes = 0",
        "max_relation_hops = 0",
      ),
      "authority.max_relation_hops",
      "範囲",
    );
  }
}

#[test]
fn authority_batch_export_requires_an_explicit_boolean() {
  let enabled = |input: &str| {
    sousarc_transport::decode::<AuthorityFile>(
      Path::new(FILE),
      input,
    )
    .unwrap()
    .authority
    .batch_export_enabled
  };
  let with = |value: &str| {
    AUTHORITY.replace(
      "[authority]",
      &format!("[authority]\nbatch_export_enabled = {value}"),
    )
  };
  assert!(!enabled(AUTHORITY));
  assert!(!enabled(&with("false")));
  assert!(enabled(&with("true")));
  invalid(
    Role::Authority,
    &with("'private-value'"),
    "authority.batch_export_enabled",
    "真偽値",
  );
}

#[test]
fn authority_rejects_invalid_auth_and_legacy_storage() {
  for (original, replacement, key, cause) in [
    (
      "rp_id = \"localhost\"",
      "rp_id = \"private-host\"",
      "auth.rp_id / auth.public_origin",
      "対応していません",
    ),
    (
      "https://localhost:8443",
      "https://private-value:private-secret@localhost",
      "auth.public_origin",
      "正規形式",
    ),
    (
      "driver = \"fjall\"",
      "driver = \"fjall\"\npath = \"private-value\"",
      "storage.path",
      "移行",
    ),
    (
      "driver = \"fjall\"",
      "driver = \"postgresql\"\nurl_env = \"private-value=private-secret\"",
      "storage.url_env",
      "名前が無効",
    ),
    (
      "[authority]",
      "[authority]\nsession_max_idle_seconds = 1",
      "authority.session_idle_seconds",
      "上限を超え",
    ),
    (
      "[authority]",
      "[authority]\nsearch_dictionary = \"../private-value\"",
      "authority.search_dictionary",
      "辞書の指定が不正",
    ),
  ] {
    invalid(
      Role::Authority,
      &AUTHORITY.replace(original, replacement),
      key,
      cause,
    );
  }

  for (suffix, key, cause) in [
    (
      "email_delivery_enabled = true",
      "auth.smtp_host",
      "必須",
    ),
    (
      "email_delivery_enabled = true\nsmtp_host = \"localhost\"\nsmtp_port = \"private-value\"",
      "auth.smtp_port",
      "型",
    ),
    (
      "[auth.api_verifier]\nprivate-key = \"private-value\"",
      "auth.api_verifier",
      "指定できない",
    ),
    (
      "[images]\nprivate-key = \"private-value\"",
      "images",
      "指定できない",
    ),
    (
      "[images.storages.local]\nkind = \"filesystem\"\nprivate-key = \"private-value\"",
      "images",
      "指定できない",
    ),
  ] {
    invalid(
      Role::Authority,
      &format!("{AUTHORITY}\n{suffix}"),
      key,
      cause,
    );
  }
}

#[test]
fn content_rejects_invalid_upstream_and_obsolete_settings() {
  for origin in [
    "https://localhost/",
    "https://127.0.0.1:9443",
    "https://[::1]:9443/",
  ] {
    inspect(
      Role::Content,
      &CONTENT.replace("https://localhost:9443", origin),
    );
  }
  for origin in [
    "http://localhost",
    "https://localhost/path",
    "https://localhost/apps/..",
    "https://localhost/%2E",
    "https://localhost:0",
    "https://localhost:",
    "https://@localhost",
    "https://private-value:private-secret@localhost",
    "https://localhost?private-value",
    "https://localhost#private-value",
  ] {
    invalid(
      Role::Content,
      &CONTENT.replace("https://localhost:9443", origin),
      "content.authority_url",
      "HTTPS",
    );
  }
  for setting in ["ui_dir", "handle_store"] {
    invalid(
      Role::Content,
      &format!(
        "{CONTENT}\n{setting} = {{ old = \"private-value\" }}"
      ),
      &format!("content.{setting}"),
      "旧構成",
    );
  }
  invalid(
    Role::Content,
    &format!(
      "{CONTENT}\nsearch_dictionary = \"../private-value\""
    ),
    "content.search_dictionary",
    "辞書の指定が不正",
  );
}

#[test]
fn invalid_image_storages_fail_without_reading_credentials_or_creating_directories()
 {
  let s3 = r#"[images.storages.archive]
kind = "s3"
endpoint = "https://s3.example.test"
region = "local"
bucket = "images"
prefix = "originals"
access_key_env = "TEST_CONFIG_S3_ACCESS"
secret_key_env = "TEST_CONFIG_S3_SECRET""#;
  for (from, to) in [
    ("https://s3.example.test", "http://private-host"),
    (
      "https://s3.example.test",
      "https://private-value:private-secret@s3.example.test",
    ),
    ("region = \"local\"", "region = \"\""),
    ("bucket = \"images\"", "bucket = \"private-value/evil\""),
    (
      "prefix = \"originals\"",
      "prefix = \"../private-value\"",
    ),
    ("TEST_CONFIG_S3_ACCESS", "private-value=private-secret"),
  ] {
    invalid(
      Role::Authority,
      &format!("{AUTHORITY}\n{}", s3.replace(from, to)),
      "images",
      "画像の保存先",
    );
  }
  for suffix in [
    "[images]\nactive_storage = \"private-value\"",
    "[images.storages.local]\nkind = \"filesystem\"\nroot = \"private-value\"",
    "[images.storages.Archive]\nkind = \"filesystem\"",
    "[images.storages.archive]\nkind = \"filesystem\"\nroot = \"private-value\"",
  ] {
    invalid(
      Role::Authority,
      &format!("{AUTHORITY}\n{suffix}"),
      "images",
      "画像の保存先",
    );
  }
}

#[test]
fn syntax_errors_and_unknown_keys_never_echo_input() {
  invalid(
    Role::Authority,
    &format!("{AUTHORITY}\nprivate-key = \"private-value"),
    "TOML の解析",
    "文字列",
  );
  // Arbitrary additional TOML is accepted where the server has always ignored it.
  for (role, input) in
    [(Role::Authority, AUTHORITY), (Role::Content, CONTENT)]
  {
    let input = format!(
      "{input}\n[operator_metadata]\nprivate-key = \"private-value\""
    );
    assert!(validate(role, Path::new(FILE), &input).is_ok());
  }
}

#[test]
fn enabled_smtp_validation_rejects_invalid_values_and_credential_pairs()
 {
  let input = format!(
    r#"{AUTHORITY}
email_delivery_enabled = true
smtp_host = "localhost"
smtp_port = 1025
smtp_tls = false
mail_from = "sender@example.test"
"#
  );
  for (from, to, setting, cause) in [
    (
      "smtp_port = 1025",
      "smtp_port = 0",
      "auth.smtp_port",
      "ポートがゼロ",
    ),
    (
      "smtp_host = \"localhost\"",
      "smtp_host = \"private-host\"",
      "auth.smtp_tls / auth.smtp_host",
      "ループバック",
    ),
    (
      "smtp_host = \"localhost\"",
      "smtp_host = \"smtp://private-host\"",
      "auth.smtp_host",
      "ホストの形式",
    ),
    (
      "sender@example.test",
      "private-value",
      "auth.mail_from",
      "メールアドレスの形式",
    ),
    (
      "smtp_tls = false",
      "smtp_tls = false\nsmtp_username_env = \"private-key\"",
      "auth.smtp_username_env / auth.smtp_password_env",
      "片方だけ指定",
    ),
    (
      "smtp_tls = false",
      "smtp_tls = false\nsmtp_username_env = \"private-key=\"\nsmtp_password_env = \"TEST_CONFIG_PASSWORD\"",
      "auth.smtp_username_env",
      "名前が無効",
    ),
  ] {
    invalid(
      Role::Authority,
      &input.replace(from, to),
      setting,
      cause,
    );
  }
  // The same malformed SMTP fields are unused if delivery is disabled.
  inspect(
    Role::Authority,
    &input
      .replace(
        "email_delivery_enabled = true",
        "email_delivery_enabled = false",
      )
      .replace("sender@example.test", "private-value"),
  );
}

#[test]
fn nondefault_limits_and_dictionary_names_are_kept_for_each_role()
 {
  let authority = AUTHORITY.replace("[authority]", "[authority]\nmax_document_bytes = 800\nmax_relation_hops = 3\nsearch_dictionary = \"ipadic\"");
  let authority =
    format!("{authority}\n[images]\nmax_upload_bytes = 2048");
  let content = format!(
    "{CONTENT}\nsearch_dictionary = \"ipadic\"\n[authority]\nmax_document_bytes = 800\nmax_relation_hops = 3\n[images]\nmax_upload_bytes = 2048\nignored = \"retained\""
  );
  for (role, input) in
    [(Role::Authority, authority), (Role::Content, content)]
  {
    let inspected = inspect(role, &input);
    assert_eq!(
      inspected.limits,
      Limits {
        max_document_bytes: 800,
        max_relation_hops: 3,
        max_upload_bytes: 2048,
      }
    );
    assert_eq!(
      inspected.search_dictionary,
      Some(PathBuf::from("ipadic"))
    );
  }
}
