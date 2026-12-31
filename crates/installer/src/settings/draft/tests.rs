use super::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::path::PathBuf;

fn source(role: Role, original: Option<String>) -> Source {
  Source {
    role,
    path: PathBuf::from(format!("{}.toml", role.name())),
    original,
  }
}

fn template(role: Role) -> String {
  let (authority, content) = crate::config::tables().unwrap();
  toml::to_string_pretty(match role {
    Role::Authority => &authority,
    Role::Content => &content,
  })
  .unwrap()
}

fn existing(role: Role, text: String) -> Draft {
  Draft::new(vec![source(role, Some(text))]).unwrap()
}

fn validated(role: Role, text: String) -> Source {
  let input = source(role, Some(text));
  sousarc_config::validate(
    role,
    &input.path,
    input.original.as_deref().unwrap(),
  )
  .unwrap();
  input
}

fn locate(draft: &Draft, key: &str) -> (Tab, Field) {
  for tab in draft.tabs() {
    for field in draft.fields(tab) {
      if field.key == key {
        return (tab, field);
      }
    }
  }
  panic!("missing expected field");
}

fn field(draft: &Draft, key: &str) -> Field {
  locate(draft, key).1
}

fn has_field(draft: &Draft, key: &str) -> bool {
  draft.tabs().into_iter().any(|tab| {
    draft.fields(tab).iter().any(|field| field.key == key)
  })
}

fn set(
  draft: &mut Draft,
  key: &str,
  value: &str,
) -> Result<()> {
  let (tab, _) = locate(draft, key);
  draft.set(tab, key, value)
}

fn confirm(draft: &mut Draft, key: &str) {
  let (tab, field) = locate(draft, key);
  assert!(matches!(field.state, State::Required));
  draft.set(tab, key, &field.value).unwrap();
}

fn review_doc(draft: &Draft) -> DocumentMut {
  draft.review().unwrap().files[0].text.parse().unwrap()
}

#[test]
fn creates_single_roles_and_pair_using_template() {
  for roles in [
    vec![Role::Authority],
    vec![Role::Content],
    vec![Role::Content, Role::Authority],
  ] {
    let draft = Draft::new(
      roles.iter().map(|&role| source(role, None)).collect(),
    )
    .unwrap();
    let review = draft.review().unwrap();
    assert_eq!(review.files.len(), roles.len());
    assert_eq!(
      draft.tabs().contains(&Tab::Common),
      roles.len() == 2
    );
    for key in [
      "authority.max_document_bytes",
      "authority.max_relation_hops",
      "images.max_upload_bytes",
    ] {
      assert_eq!(
        draft
          .tabs()
          .into_iter()
          .flat_map(|tab| draft.fields(tab))
          .filter(|field| field.key == key)
          .count(),
        1
      );
    }
    for file in review.files {
      assert!(file.changed());
      assert_eq!(
        file.text.parse::<toml::Table>().unwrap(),
        template(file.source.role)
          .parse::<toml::Table>()
          .unwrap()
      );
    }
  }
  assert!(Draft::new(Vec::new()).is_err());
  assert!(
    Draft::new(vec![
      source(Role::Authority, None),
      source(Role::Authority, None)
    ])
    .is_err()
  );
}

#[test]
fn only_a_changed_public_url_derives_the_authority_path()
-> Result<()> {
  let authority = template(Role::Authority).replace(
    "[auth]",
    "[auth]\npublic_path = '/before' # preserve",
  );
  let content = template(Role::Content)
    .replace("[content]", "[content]\npublic_url = 'https://localhost:8443/before/' # preserve");
  let mut draft = Draft::new(vec![
    validated(Role::Authority, authority.clone()),
    validated(Role::Content, content.clone()),
  ])?;
  let url = "content.public_url";
  let path = "auth.public_path";
  let original = field(&draft, url).value;
  for invalid in [
    "https://localhost:8443/a//b",
    "http://localhost",
    "https://localhost:8443/#bad",
  ] {
    assert!(set(&mut draft, url, invalid).is_err());
    assert!(draft.review()?.changes.is_empty());
  }
  for invalid in ["/", "/before/", "/../bad"] {
    assert!(set(&mut draft, path, invalid).is_err());
  }
  set(&mut draft, url, "https://new.test:443/apps/arc/")?;
  assert_eq!(field(&draft, path).value, "/apps/arc");
  let review = draft.review()?;
  assert_eq!(review.changes.len(), 2);
  assert_eq!(
    review.files[0].text,
    authority.replace("'/before'", "\"/apps/arc\"")
  );
  assert_eq!(
    review.files[1].text,
    content.replace(
      &format!("'{original}'"),
      "\"https://new.test:443/apps/arc/\""
    )
  );
  for root in ["https://localhost:8443/", ""] {
    set(&mut draft, url, root)?;
    let review = draft.review()?;
    assert!(!review.files[0].text.contains("public_path"));
    assert_eq!(
      review.files[1].text.contains("public_url"),
      !root.is_empty()
    );
    assert!(review.changes.iter().any(|change| {
      change.contains("auth.public_path を削除")
    }));
    set(&mut draft, url, &original)?;
    assert!(
      draft.review()?.files.iter().all(|file| !file.changed())
    );
  }
  // A path mismatch is never repaired by simply confirming the URL.
  set(&mut draft, path, "/manual")?;
  set(&mut draft, url, &original)?;
  assert_eq!(field(&draft, path).value, "/manual");
  assert!(!draft.review()?.files[1].changed());
  Ok(())
}

#[test]
fn keeps_original_bytes_and_ignored_settings() {
  let text = template(Role::Authority)
    .replace("listen = \"127.0.0.1:9443\"", "# listen comment\r\nlisten  = '127.0.0.1:9443' # keep \r")
    .replace("driver = \"fjall\"", "driver = 'fjall'\nurl_env = 123 # disabled DB field\nfuture_storage = 'kept'")
    .replace("email_delivery_enabled = false", "email_delivery_enabled = false\nsmtp_host = 987 # disabled SMTP field\nsmtp_password_env = 'ENV_NAME'\nfuture_auth = true")
    + "\n[extension]\nsecret = 'example value' # ignored key\n";
  let mut draft = existing(Role::Authority, text.clone());
  assert!(!has_field(&draft, "storage.url_env"));
  assert!(!has_field(&draft, "auth.smtp_host"));
  assert!(draft.warnings().is_empty());
  set(&mut draft, "authority.listen", "127.0.0.1:9443")
    .unwrap();
  let review = draft.review().unwrap();
  assert!(review.changes.is_empty());
  assert!(review.deletions.is_empty());
  assert_eq!(review.files[0].text, text);
  assert!(!review.files[0].changed());
  set(&mut draft, "authority.max_document_bytes", "12345")
    .unwrap();
  let result = draft.review().unwrap();
  assert_eq!(
    result.changes,
    ["authority / authority.max_document_bytes"]
  );
  for comment in [
    "# listen comment",
    "listen  = '127.0.0.1:9443' # keep",
    "url_env = 123 # disabled DB field",
    "smtp_host = 987 # disabled SMTP field",
    "secret = 'example value' # ignored key",
  ] {
    assert!(result.files[0].text.contains(comment));
  }
}

#[test]
fn batch_export_is_editable_only_on_the_authority() {
  let key = "authority.batch_export_enabled";
  let content =
    existing(Role::Content, template(Role::Content));
  assert!(!has_field(&content, key));
  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  Path::new(key).remove(&mut doc);
  let mut draft = existing(Role::Authority, doc.to_string());
  assert!(matches!(field(&draft, key).state, State::Defaulted));
  assert_eq!(
    review_doc(&draft)["authority"]["batch_export_enabled"]
      .as_bool(),
    Some(false)
  );
  set(&mut draft, key, "true").unwrap();
  assert_eq!(
    review_doc(&draft)["authority"]["batch_export_enabled"]
      .as_bool(),
    Some(true)
  );
}

#[test]
fn completes_defaults_but_requires_explicit_missing_inputs() {
  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  for key in [
    "authority.listen",
    "authority.max_document_bytes",
    "authority.max_relation_hops",
    "authority.session_idle_seconds",
    "storage.driver",
    "auth.email_delivery_enabled",
    "auth.api_verifier",
    "images",
  ] {
    Path::new(key).remove(&mut doc);
  }
  let mut draft = existing(Role::Authority, doc.to_string());
  assert!(matches!(
    field(&draft, "authority.listen").state,
    State::Required
  ));
  assert!(matches!(
    field(&draft, "authority.session_idle_seconds").state,
    State::Defaulted
  ));
  assert!(draft.review().is_err());
  confirm(&mut draft, "authority.listen");
  assert!(draft.review().is_err());
  confirm(&mut draft, "storage.driver");
  let output = review_doc(&draft);
  assert!(
    output["authority"]["max_document_bytes"].as_integer()
      == Some(
        sousarc_transport::default_document_limit() as i64
      )
  );
  assert!(
    output["authority"]["max_relation_hops"].as_integer()
      == Some(
        sousarc_model::external::default_max_relation_hops()
          .get() as i64
      )
  );
  assert!(
    output["authority"]["session_idle_seconds"].as_integer()
      == Some(86400)
  );
  assert!(
    output["images"]["active_storage"].as_str()
      == Some("local")
  );
  assert!(
    output["images"]["storages"]["local"]["kind"].as_str()
      == Some("filesystem")
  );
  assert!(
    output["images"]["max_upload_bytes"].as_integer()
      == Some(33554432)
  );
  assert!(
    output["auth"]["email_delivery_enabled"].as_bool()
      == Some(false)
  );
  assert_eq!(
    output["auth"]["api_verifier"]["enabled"]
      .as_array()
      .unwrap()
      .len(),
    2
  );
  // The review never mutates the editable draft.
  assert!(matches!(
    field(&draft, "authority.session_idle_seconds").state,
    State::Defaulted
  ));
}

#[test]
fn mixed_creation_and_update_requires_resolution_of_common_limits()
 {
  let content = template(Role::Content)
    .replace("max_relation_hops = 8", "max_relation_hops = 12");
  let mut draft = Draft::new(vec![
    source(Role::Content, Some(content.clone())),
    source(Role::Authority, None),
  ])
  .unwrap();
  let (tab, limit) =
    locate(&draft, "authority.max_relation_hops");
  assert_eq!(tab, Tab::Common);
  assert!(
    matches!(limit.state, State::Conflict {authority, content} if authority == "8" && content == "12")
  );
  assert!(draft.review().is_err());
  set(&mut draft, "authority.max_relation_hops", "12").unwrap();
  let review = draft.review().unwrap();
  assert_eq!(review.files[1].text, content);
  assert!(!review.files[1].changed());
  assert_eq!(review.files[0].text.parse::<DocumentMut>().unwrap()["authority"]["max_relation_hops"].as_integer(), Some(12));
}

#[test]
fn type_and_range_errors_require_repair_without_exposing_raw_input()
 {
  let input = template(Role::Authority)
    .replace(
      "max_relation_hops = 8",
      "max_relation_hops = 'private value'",
    )
    .replace("listen = \"127.0.0.1:9443\"", "listen = false");
  let mut draft = existing(Role::Authority, input);
  assert!(matches!(
    field(&draft, "authority.max_relation_hops").state,
    State::Invalid
  ));
  assert!(matches!(
    field(&draft, "authority.listen").state,
    State::Invalid
  ));
  let error = draft.review().err().unwrap().to_string();
  assert!(!error.contains("private value"));
  for invalid in ["0", "-1", "4294967296", "private value"] {
    assert!(
      !set(&mut draft, "authority.max_relation_hops", invalid)
        .unwrap_err()
        .to_string()
        .contains("private value")
    );
  }
  for invalid in ["localhost:80", "127.0.0.1:65536"] {
    assert!(
      set(&mut draft, "authority.listen", invalid).is_err()
    );
  }
  set(&mut draft, "authority.listen", "[::1]:9443").unwrap();
  set(&mut draft, "authority.max_relation_hops", "4294967295")
    .unwrap();
  assert_eq!(
    review_doc(&draft)["authority"]["max_relation_hops"]
      .as_integer(),
    Some(4294967295)
  );
  assert!(
    !Draft::new(vec![source(
      Role::Content,
      Some("listen = \"private value".into())
    )])
    .err()
    .unwrap()
    .to_string()
    .contains("private value")
  );
}

#[test]
fn unsupported_sections_stop_before_edits_or_default_insertion()
{
  let role = Role::Authority;
  let mut doc: DocumentMut = template(role).parse().unwrap();
  doc.remove("images");
  let images = format!(
    "images = ['archive', {{ archive = {{ kind = 'filesystem' }} }}, 0, 65536]\n{doc}"
  );
  let mut content: DocumentMut =
    template(Role::Content).parse().unwrap();
  content.remove("authority");
  let limits =
    format!("authority = [134217728, 17]\n{content}");
  let mut auth: DocumentMut = template(role).parse().unwrap();
  Path::new("auth.api_verifier").remove(&mut auth);
  let verifier = |value: &str| {
    auth.to_string().replace(
      "[auth]",
      &format!("[auth]\napi_verifier = {value}"),
    )
  };
  for (sources, key) in [
    (vec![validated(role, images)], "authority / images"),
    (
      vec![
        validated(role, template(role)),
        validated(Role::Content, limits),
      ],
      "content / authority",
    ),
    (
      vec![validated(role, verifier("[['mcp']]"))],
      "authority / auth.api_verifier",
    ),
    (
      vec![validated(
        role,
        verifier("{ enabled = [{ mcp = {} }] }"),
      )],
      "authority / auth.api_verifier.enabled",
    ),
    (
      vec![source(
        role,
        Some(
          template(role)
            + "\n[[images.storages.archive]]\nkind = 'filesystem'\n",
        ),
      )],
      "authority / images.storages.*",
    ),
  ] {
    let error = Draft::new(sources).err().unwrap();
    let message = format!("{error:#}");
    assert!(
      message.contains(key) && message.contains("非対応")
    );
    for value in [
      "archive",
      "65536",
      "134217728",
      "17",
      "mcp",
      "filesystem",
    ] {
      assert!(!message.contains(value));
    }
  }
}

#[test]
fn inline_sections_and_unrelated_arrays_remain_editable() {
  let role = Role::Authority;
  let mut doc: DocumentMut = template(role).parse().unwrap();
  Path::new("auth.api_verifier").remove(&mut doc);
  doc.remove("images");
  let text = format!(
    "images = {{ active_storage = 'local', storages = {{ local = {{ kind = 'filesystem' }} }}, max_upload_bytes = 65536, default_user_quota_bytes = 0 }} # keep\n{doc}"
  ).replace("[auth]", "[auth]\napi_verifier.enabled = ['mcp'] # order\nextra = [{ fake = true }]")
    + "\n[[extension]]\nexample = 'keep'\n";
  let mut draft =
    Draft::new(vec![validated(role, text.clone())]).unwrap();
  assert_eq!(
    field(&draft, "auth.api_verifier.enabled.http").value,
    "false"
  );
  set(&mut draft, "images.max_upload_bytes", "65537").unwrap();
  let review = draft.review().unwrap();
  assert_eq!(
    review.changes,
    ["authority / images.max_upload_bytes"]
  );
  assert!(review.deletions.is_empty());
  assert_eq!(
    review.files[0].text,
    text.replace("65536", "65537")
  );
  validated(role, review.files[0].text.clone());
}

#[test]
fn repairs_wrong_parent_type_without_defaulting_it_silently() {
  let mut doc: DocumentMut =
    template(Role::Content).parse().unwrap();
  doc["authority"] = toml_edit::value(1);
  doc["images"] = toml_edit::value(false);
  let mut draft = existing(Role::Content, doc.to_string());
  for key in [
    "authority.max_document_bytes",
    "authority.max_relation_hops",
    "images.max_upload_bytes",
  ] {
    assert!(matches!(field(&draft, key).state, State::Invalid));
  }
  assert!(draft.review().is_err());
  set(&mut draft, "authority.max_document_bytes", "100")
    .unwrap();
  assert!(matches!(
    field(&draft, "authority.max_relation_hops").state,
    State::Defaulted
  ));
  assert!(draft.review().is_err());
  set(&mut draft, "images.max_upload_bytes", "200").unwrap();
  assert_eq!(
    review_doc(&draft)["images"]["max_upload_bytes"]
      .as_integer(),
    Some(200)
  );
}

#[test]
fn valid_large_integers_are_distinguished_from_invalid_toml() {
  let role = Role::Authority;
  let text = template(role);
  let quota = |value| text.replace("268435456", value);
  let max = quota("9223372036854775807");
  let draft =
    Draft::new(vec![validated(role, max.clone())]).unwrap();
  assert_eq!(draft.review().unwrap().files[0].text, max);
  for input in [
    quota("9223372036854775808"),
    quota("18446744073709551615"),
    text.replace("604800", "18446744073709551615"),
    format!(
      "{text}\n[extension]\noperator_id = 0xffffffffffffffff\n"
    ),
  ] {
    let error =
      Draft::new(vec![validated(role, input)]).err().unwrap();
    let message = format!("{error:#}");
    assert!(message.contains("表現範囲外"));
    assert!(!message.contains("構文"));
    for value in ["922337", "184467", "0xffff"] {
      assert!(!message.contains(value));
    }
  }
  let broken = source(role, Some("[authority".into()));
  assert!(
    Draft::new(vec![broken])
      .err()
      .unwrap()
      .to_string()
      .contains("構文")
  );
}

#[test]
fn existing_whitespace_paths_survive_unrelated_changes() {
  for role in Role::ALL {
    let text = template(role)
      .replace(
        &format!("[{}]", role.name()),
        &format!(
          "[{}]\nsearch_dictionary = '  ' # keep",
          role.name()
        ),
      )
      .replace("tls/authority.key", " ")
      .replace("tls/web.key", " ");
    let mut draft =
      Draft::new(vec![validated(role, text.clone())]).unwrap();
    for name in ["key", "search_dictionary"] {
      let key = format!("{}.{name}", role.name());
      let stored = field(&draft, &key);
      assert!(matches!(stored.state, State::Stored));
      assert!(
        !stored.value.is_empty()
          && stored.value.trim().is_empty()
      );
      set(&mut draft, &key, &stored.value).unwrap();
      assert!(set(&mut draft, &key, "   ").is_err());
    }
    set(&mut draft, "authority.max_relation_hops", "18")
      .unwrap();
    let review = draft.review().unwrap();
    assert_eq!(
      review.files[0].text,
      text.replace("hops = 8", "hops = 18")
    );
    validated(role, review.files[0].text.clone());
  }
}

#[test]
fn existing_os_environment_names_survive_unrelated_edits() {
  for name in ["DB.Url-prod", "  "] {
    let input = template(Role::Authority).replace(
      "driver = \"fjall\"",
      &format!("driver = 'postgresql'\nurl_env = '{name}'"),
    );
    let mut draft = existing(Role::Authority, input);
    let env = field(&draft, "storage.url_env");
    assert!(matches!(env.kind, Kind::Environment));
    assert!(matches!(env.state, State::Stored));
    set(&mut draft, "authority.listen", "127.0.0.1:0").unwrap();
    assert_eq!(
      review_doc(&draft)["storage"]["url_env"].as_str(),
      Some(name)
    );
    assert!(
      set(&mut draft, "storage.url_env", "DB=secret").is_err()
    );
  }
}

#[test]
fn database_mail_and_dictionary_optional_fields() {
  let input = template(Role::Authority).replace("email_delivery_enabled = false", "email_delivery_enabled = false\nsmtp_host = 1 # retained while disabled");
  let mut draft = existing(Role::Authority, input);
  set(&mut draft, "storage.driver", "postgresql").unwrap();
  assert!(matches!(
    field(&draft, "storage.url_env").state,
    State::Defaulted
  ));
  assert_eq!(
    review_doc(&draft)["storage"]["url_env"].as_str(),
    Some(crate::config::DEFAULT_DB_ENV)
  );
  set(&mut draft, "storage.url_env", "DB_URL").unwrap();
  set(&mut draft, "storage.driver", "fjall").unwrap();
  assert_eq!(
    review_doc(&draft)["storage"]["url_env"].as_str(),
    Some("DB_URL")
  );
  set(&mut draft, "auth.email_delivery_enabled", "true")
    .unwrap();
  assert!(matches!(
    field(&draft, "auth.smtp_host").state,
    State::Invalid
  ));
  set(&mut draft, "auth.smtp_host", "localhost").unwrap();
  for key in
    ["auth.smtp_port", "auth.smtp_tls", "auth.mail_from"]
  {
    confirm(&mut draft, key);
  }
  assert!(set(&mut draft, "auth.smtp_port", "65536").is_err());
  set(&mut draft, "auth.smtp_username_env", "SMTP_USER")
    .unwrap();
  set(&mut draft, "auth.smtp_password_env", "SMTP_PASSWORD")
    .unwrap();
  set(
    &mut draft,
    "authority.search_dictionary",
    "lindera-ipadic",
  )
  .unwrap();
  assert_eq!(
    review_doc(&draft)["authority"]["search_dictionary"]
      .as_str(),
    Some("lindera-ipadic")
  );
  set(&mut draft, "authority.search_dictionary", "").unwrap();
  assert!(
    review_doc(&draft)["authority"]
      .get("search_dictionary")
      .is_none()
  );
  set(&mut draft, "auth.smtp_password_env", "").unwrap();
  set(&mut draft, "auth.smtp_username_env", "").unwrap();
  set(&mut draft, "auth.email_delivery_enabled", "false")
    .unwrap();
  let output = review_doc(&draft);
  assert!(
    output["auth"]["smtp_host"].as_str() == Some("localhost")
  );
  assert!(output["auth"].get("smtp_password_env").is_none());
}

#[test]
fn api_verifier_toggles_and_order_repair() {
  let mut draft =
    existing(Role::Authority, template(Role::Authority));
  set(
    &mut draft,
    "auth.api_verifier.enabled.order",
    "mcp,http",
  )
  .unwrap();
  set(&mut draft, "auth.api_verifier.enabled.http", "false")
    .unwrap();
  assert!(!has_field(
    &draft,
    "auth.api_verifier.enabled.order"
  ));
  set(&mut draft, "auth.api_verifier.enabled.mcp", "false")
    .unwrap();
  let doc = review_doc(&draft);
  assert!(
    doc["auth"]["api_verifier"]["enabled"]
      .as_array()
      .unwrap()
      .is_empty()
  );
  set(&mut draft, "auth.api_verifier.enabled.mcp", "true")
    .unwrap();
  set(&mut draft, "auth.api_verifier.enabled.http", "true")
    .unwrap();
  assert_eq!(
    field(&draft, "auth.api_verifier.enabled.order").value,
    "mcp,http"
  );
  let doc = review_doc(&draft);
  let values: Vec<_> = doc["auth"]["api_verifier"]["enabled"]
    .as_array()
    .unwrap()
    .iter()
    .map(|value| value.as_str().unwrap())
    .collect();
  assert_eq!(values, ["mcp", "http"]);

  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  doc["auth"]["api_verifier"]["enabled"] =
    toml_edit::value("private value");
  let mut draft = existing(Role::Authority, doc.to_string());
  assert!(matches!(
    field(&draft, "auth.api_verifier.enabled.http").state,
    State::Invalid
  ));
  assert!(draft.review().is_err());
  set(&mut draft, "auth.api_verifier.enabled.http", "true")
    .unwrap();
  assert!(draft.review().is_ok());
}

#[test]
fn add_and_remove_named_storage_with_active_and_local_protection()
 {
  let mut draft =
    existing(Role::Authority, template(Role::Authority));
  for invalid in ["local", "", "bad.name", "UPPER"] {
    assert!(
      set(&mut draft, "images.storages", invalid).is_err()
    );
  }
  assert!(!has_field(&draft, "images.storages.local"));
  assert!(
    set(&mut draft, "images.storages.local.kind", "s3")
      .is_err()
  );
  set(&mut draft, "images.storages", "archive").unwrap();
  assert!(
    set(&mut draft, "images.storages", "archive").is_err()
  );
  set(&mut draft, "images.storages.archive.kind", "s3")
    .unwrap();
  assert!(draft.review().is_err());
  for key in [
    "endpoint",
    "region",
    "bucket",
    "access_key_env",
    "secret_key_env",
  ] {
    confirm(
      &mut draft,
      &format!("images.storages.archive.{key}"),
    );
  }
  assert_eq!(review_doc(&draft)["images"]["storages"]["archive"]["prefix"].as_str(), Some(""));
  set(&mut draft, "images.active_storage", "archive").unwrap();
  assert!(!has_field(&draft, "images.storages.archive"));
  assert!(
    set(&mut draft, "images.active_storage", "missing")
      .is_err()
  );
  set(&mut draft, "images.active_storage", "local").unwrap();
  assert!(matches!(
    field(&draft, "images.storages.archive").kind,
    Kind::Remove
  ));
  assert!(
    set(&mut draft, "images.storages.archive", "").is_err()
  );
  set(&mut draft, "images.storages.archive", "remove").unwrap();
  assert!(
    review_doc(&draft)["images"]["storages"]
      .get("archive")
      .is_none()
  );
}

#[test]
fn unknown_keys_are_deleted_only_in_strict_sections() {
  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  for key in [
    "authority.future",
    "auth.future",
    "auth.api_verifier.future",
    "images.future",
    "images.storages.local.future",
    "images.storages.local.region",
    "storage.future",
  ] {
    Path::new(key)
      .set(&mut doc, Some(Value::from("private value")));
  }
  let text = doc.to_string();
  let draft = existing(Role::Authority, text.clone());
  let warnings = draft.warnings();
  assert_eq!(warnings.len(), 4);
  assert!(
    warnings
      .iter()
      .all(|warning| !warning.contains("private value"))
  );
  let review = draft.review().unwrap();
  assert_eq!(review.deletions.len(), 4);
  assert!(review.changes.is_empty());
  assert!(
    review
      .deletions
      .iter()
      .any(|key| key.contains("images.storages / 非表示"))
  );
  let output: DocumentMut =
    review.files[0].text.parse().unwrap();
  for key in
    ["authority.future", "auth.future", "storage.future"]
  {
    assert!(
      Path::new(key).text(&output) == Some("private value")
    );
  }
  for key in [
    "auth.api_verifier.future",
    "images.future",
    "images.storages.local.future",
    "images.storages.local.region",
  ] {
    assert!(Path::new(key).get(&output).unwrap().is_none());
  }
  assert_eq!(
    review.files[0].source.original.as_deref(),
    Some(text.as_str())
  );
}

#[test]
fn legacy_paths_are_preserved_with_migration_guidance() {
  for (role, keys) in [
    (
      Role::Authority,
      vec!["storage.path", "images.storages.local.root"],
    ),
    (
      Role::Content,
      vec!["content.ui_dir", "content.handle_store"],
    ),
  ] {
    let mut doc: DocumentMut = template(role).parse().unwrap();
    for key in &keys {
      Path::new(key)
        .set(&mut doc, Some(Value::from("old path")));
    }
    let draft = existing(role, doc.to_string());
    assert_eq!(draft.warnings().len(), keys.len());
    assert!(
      draft
        .warnings()
        .iter()
        .all(|warning| warning.contains("移行")
          && !warning.contains("old path"))
    );
    let review = draft.review().unwrap();
    assert!(review.deletions.is_empty());
    for key in keys {
      assert_eq!(
        Path::new(key).text(&review_doc(&draft)),
        Some("old path")
      );
    }
  }
}

#[test]
fn edits_inline_tables_and_quoted_storage_names_without_flattening()
 {
  let text = template(Role::Authority)
    .replace("[images.storages.local]\nkind = \"filesystem\"", "[images.storages]\nlocal = { kind = 'filesystem' } # preserve local\n\"archive.v1\" = { kind = 's3', endpoint = 'https://example.test', region = 'x', bucket = 'b', access_key_env = 'KEY', secret_key_env = 'SECRET', root = 'unknown' } # preserve archive");
  assert!(text.contains("archive.v1"));
  let mut draft = existing(Role::Authority, text);
  let storage =
    Path::new("images.storages").child("archive.v1");
  set(
    &mut draft,
    &storage.child("region").name(),
    "new-region",
  )
  .unwrap();
  assert_eq!(draft.warnings().len(), 1);
  let review = draft.review().unwrap();
  assert_eq!(
    review.deletions,
    ["authority / images.storages / 非表示の項目 1"]
  );
  let text = &review.files[0].text;
  assert!(text.contains("# preserve local"));
  assert!(text.contains("# preserve archive"));
  let output = review_doc(&draft);
  assert!(
    storage.child("region").text(&output) == Some("new-region")
  );
  assert!(storage.child("prefix").text(&output) == Some(""));
  assert!(
    storage.child("root").get(&output).unwrap().is_none()
  );
}

#[test]
fn verifier_order_preserves_comments_and_duplicate_protocols_if_untouched()
 {
  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  let array: DocumentMut = "enabled = [\n  'http', # first protocol\n  'mcp', # second protocol\n  'http',\n] # array comment\n".parse().unwrap();
  doc["auth"]["api_verifier"]["enabled"] =
    array["enabled"].clone();
  let original = doc.to_string();
  let mut draft = existing(Role::Authority, original.clone());
  set(&mut draft, "auth.api_verifier.enabled.http", "true")
    .unwrap();
  assert_eq!(draft.review().unwrap().files[0].text, original);
  set(
    &mut draft,
    "auth.api_verifier.enabled.order",
    "mcp,http",
  )
  .unwrap();
  let output = draft.review().unwrap().files[0].text.clone();
  assert!(output.contains("# first protocol"));
  assert!(output.contains("# second protocol"));
  assert!(output.contains("# array comment"));
  let doc = review_doc(&draft);
  let array = doc["auth"]["api_verifier"]["enabled"]
    .as_array()
    .unwrap();
  assert_eq!(
    array
      .iter()
      .map(|v| v.as_str().unwrap())
      .collect::<Vec<_>>(),
    ["mcp", "http", "http"]
  );
}

#[test]
fn reverted_kind_discards_only_transient_keys_at_review() {
  let text = template(Role::Authority)
    + "\n[images.storages.archive]\nkind = 'filesystem' # keep\n";
  let mut draft = existing(Role::Authority, text.clone());
  let kind = "images.storages.archive.kind";
  let endpoint = "images.storages.archive.endpoint";
  set(&mut draft, kind, "s3").unwrap();
  set(&mut draft, endpoint, "https://fake.example.test")
    .unwrap();
  set(&mut draft, kind, "filesystem").unwrap();
  let review = draft.review().unwrap();
  assert!(review.deletions.is_empty());
  assert!(review.changes.is_empty());
  assert_eq!(review.files[0].text, text);
  assert!(draft.warnings().is_empty());
  // Going back from the review must leave the draft intact.
  set(&mut draft, kind, "s3").unwrap();
  assert_eq!(
    field(&draft, endpoint).value,
    "https://fake.example.test"
  );
  set(&mut draft, kind, "filesystem").unwrap();
  set(&mut draft, "authority.max_relation_hops", "18").unwrap();
  let review = draft.review().unwrap();
  assert!(review.deletions.is_empty());
  assert_eq!(
    review.changes,
    ["authority / authority.max_relation_hops"]
  );
  assert_eq!(
    review.files[0].text,
    text.replace("hops = 8", "hops = 18")
  );
}

#[test]
fn restoring_values_preserves_comments_spelling_and_order() {
  let mut doc: DocumentMut =
    template(Role::Authority).parse().unwrap();
  let array: DocumentMut = "enabled = [\n  'http', # HTTP\n  'mcp', # MCP\n  'http',\n] # keep\n".parse().unwrap();
  doc["auth"]["api_verifier"]["enabled"] =
    array["enabled"].clone();
  let text = doc.to_string().replace(
    "max_document_bytes = 134217728",
    "max_document_bytes = 0x8000000 # keep",
  ) + "\n[images.storages.'archive'] # first\nkind = 'filesystem' # keep\n\n[images.storages.spare]\nkind = 'filesystem'\n";
  let mut draft = existing(Role::Authority, text.clone());
  let protocol = "auth.api_verifier.enabled.mcp";
  set(&mut draft, protocol, "false").unwrap();
  set(&mut draft, protocol, "true").unwrap();
  set(&mut draft, "images.storages.archive", "remove").unwrap();
  set(&mut draft, "images.storages", "archive").unwrap();
  set(&mut draft, "authority.max_document_bytes", "123")
    .unwrap();
  set(&mut draft, "authority.max_document_bytes", "134217728")
    .unwrap();
  set(&mut draft, "authority.max_relation_hops", "18").unwrap();
  let review = draft.review().unwrap();
  assert!(review.deletions.is_empty());
  assert_eq!(
    review.changes,
    ["authority / authority.max_relation_hops"]
  );
  assert_eq!(
    review.files[0].text,
    text.replace("hops = 8", "hops = 18")
  );
}

#[test]
fn storage_kind_switch_keeps_draft_fields_until_review() {
  let text = template(Role::Authority)
    + "\n[images.storages.archive]\nkind = 's3'\nendpoint = 'https://example.test'\nregion = 'x'\nbucket = 'private'\nprefix = 'images'\naccess_key_env = 'KEY'\nsecret_key_env = 'SECRET'\n";
  let mut draft = existing(Role::Authority, text.clone());
  assert!(draft.warnings().is_empty());
  set(&mut draft, "images.storages.archive.kind", "filesystem")
    .unwrap();
  assert!(!has_field(
    &draft,
    "images.storages.archive.endpoint"
  ));
  let review = draft.review().unwrap();
  assert_eq!(review.deletions.len(), 6);
  assert_eq!(
    review.changes,
    ["authority / images.storages.archive.kind"]
  );
  assert!(
    review_doc(&draft)["images"]["storages"]["archive"]
      .get("endpoint")
      .is_none()
  );
  set(&mut draft, "images.storages.archive.kind", "s3")
    .unwrap();
  assert_eq!(
    field(&draft, "images.storages.archive.endpoint").value,
    "https://example.test"
  );
  assert_eq!(draft.review().unwrap().files[0].text, text);
}

#[test]
fn unknown_storage_keys_removed_with_explicit_storage_removal_are_listed()
 {
  let text = template(Role::Authority)
    + "\n[images.storages.archive]\nkind = 'filesystem'\nunknown = 'private value'\n";
  let mut draft = existing(Role::Authority, text);
  assert_eq!(draft.warnings().len(), 1);
  set(&mut draft, "images.storages.archive", "remove").unwrap();
  let review = draft.review().unwrap();
  assert_eq!(
    review.deletions,
    ["authority / images.storages / 非表示の項目 1"]
  );
  assert_eq!(
    review.changes,
    ["authority / images.storages.archive.kind"]
  );
  assert!(
    review_doc(&draft)["images"]["storages"]
      .get("archive")
      .is_none()
  );
}

#[test]
fn readding_storage_still_requires_consent_for_rejected_original_keys()
 {
  let text = template(Role::Authority)
    + "\n[images.storages.archive]\nkind = 's3'\nendpoint = 'https://fake.example.test'\nroot = 'fake'\nunknown = { nested = 'fake' }\n";
  let mut draft = existing(Role::Authority, text);
  set(&mut draft, "images.storages.archive", "remove").unwrap();
  set(&mut draft, "images.storages", "archive").unwrap();
  let review = draft.review().unwrap();
  assert_eq!(
    review.deletions,
    [
      "authority / images.storages / 非表示の項目 1",
      "authority / images.storages / 非表示の項目 2",
      "authority / images.storages / 非表示の項目 3",
    ]
  );
  assert_eq!(
    review.changes,
    ["authority / images.storages.archive.kind"]
  );
}

#[test]
fn existing_ephemeral_port_and_zero_user_quota_round_trip() {
  let text = template(Role::Authority)
    .replace("127.0.0.1:9443", "127.0.0.1:0")
    .replace(
      "default_user_quota_bytes = 268435456",
      "default_user_quota_bytes = 0",
    );
  let draft = existing(Role::Authority, text.clone());
  let review = draft.review().unwrap();
  let file = &review.files[0];
  sousarc_config::validate(
    Role::Authority,
    &file.source.path,
    &file.text,
  )
  .unwrap();
  assert_eq!(file.text, text);
}

#[test]
fn hidden_segments_do_not_leak_or_merge_in_deletion_warnings() {
  let text = template(Role::Authority).replace(
    "[auth.api_verifier]",
    r#"[auth.api_verifier]
"-----BEGIN SENTINEL-----" = true
"line\nSENTINEL" = "example"
"postgresql://demo:SENTINEL@db.invalid" = false"#,
  );
  let draft = existing(Role::Authority, text);
  let warnings = draft.warnings();
  let review = draft.review().unwrap();
  for notices in [&warnings, &review.deletions] {
    assert_eq!(notices.len(), 3);
    assert!(notices.iter().all(|s| {
      s.contains("auth.api_verifier")
        && s.contains("非表示")
        && !s.contains("SENTINEL")
    }));
  }
  assert!(!review.files[0].text.contains("SENTINEL"));
}

#[test]
fn logging_defaults_are_role_local_and_legacy_files_keep_their_bytes()
-> Result<()> {
  let old = Role::ALL.map(|role| {
    let mut doc: DocumentMut = template(role).parse().unwrap();
    doc.remove("logging");
    doc.to_string()
  });
  let mut draft = Draft::new(
    Role::ALL
      .map(|role| {
        source(
          role,
          Some(old[usize::from(role == Role::Content)].clone()),
        )
      })
      .into(),
  )?;
  let a = Tab::Role(Role::Authority);
  let c = Tab::Role(Role::Content);
  for (tab, days) in [(a, "210"), (c, "30")] {
    let fields = draft.fields(tab);
    assert!(fields.iter().any(|f| f.key
      == "logging.audit_days"
      && f.value == days));
    assert_eq!(
      fields
        .iter()
        .filter(|f| f.key.starts_with("logging."))
        .count(),
      if tab == a { 17 } else { 14 }
    );
  }
  assert!(
    draft
      .fields(Tab::Common)
      .iter()
      .all(|f| !f.key.starts_with("logging."))
  );
  assert!(draft.review()?.files.iter().all(|f| !f.changed()));
  draft.set(a, "logging.level", "TRACE")?;
  draft.set(c, "logging.db_level", "WARN")?;
  assert!(
    draft
      .set(c, "logging.authority.key_rotation_days", "1")
      .is_err()
  );
  assert!(draft.set(a, "logging.level", "trace").is_err());
  assert!(draft.set(c, "logging.slow_db_ms", "0").is_err());
  assert!(
    draft
      .set(a, "logging.rolling.interval_seconds", "0")
      .is_err()
  );
  assert!(
    draft.set(c, "logging.rolling.max_files", "-1").is_err()
  );
  draft.set(a, "logging.rolling.interval_seconds", "3600")?;
  draft.set(a, "logging.rolling.max_files", "24")?;
  draft.set(c, "logging.rolling.max_files", "7")?;
  draft.set(a, "logging.audit_days", "209")?;
  assert!(
    crate::settings::operations::validate(
      &draft.review()?.files
    )
    .is_err()
  );
  draft.set(
    a,
    "logging.authority.deleted_lookup_days",
    "179",
  )?;
  draft.set(c, "logging.segment_mib", "1024")?;
  assert!(
    crate::settings::operations::validate(
      &draft.review()?.files
    )
    .is_err()
  );
  draft.set(c, "logging.operational_cap_mib", "4096")?;
  let review = draft.review()?;
  crate::settings::operations::validate(&review.files)?;
  assert!(review.deletions.is_empty());
  for (file, interval, count) in [
    (&review.files[0], 3600, 24),
    (&review.files[1], 86400, 7),
  ] {
    let parsed = sousarc_config::validate(
      file.source.role,
      &file.source.path,
      &file.text,
    )?;
    assert_eq!(
      parsed.logging.rolling.interval_seconds,
      interval
    );
    assert_eq!(parsed.logging.rolling.max_files, count);
  }
  let authority = &review.files[0].text;
  let content = &review.files[1].text;
  assert!(
    authority.contains("TRACE") && !authority.contains("WARN")
  );
  assert!(
    content.contains("WARN") && !content.contains("TRACE")
  );
  assert!(!content.contains("logging.authority"));
  Ok(())
}

#[test]
fn logging_unknown_keys_require_consent_without_repeating_the_key()
-> Result<()> {
  let mut doc: DocumentMut = template(Role::Content).parse()?;
  Path::new("logging.PrivateValue")
    .set(&mut doc, Some(Value::from("SecretValue")));
  Path::new("logging.rolling.PrivateValue")
    .set(&mut doc, Some(Value::from("SecretValue")));
  Path::new("logging.authority.key_rotation_days")
    .set(&mut doc, Some(Value::from(2)));
  let draft = existing(Role::Content, doc.to_string());
  let review = draft.review()?;
  assert_eq!(review.deletions.len(), 3);
  for line in draft.warnings().iter().chain(&review.deletions) {
    assert!(
      line.contains("logging")
        && !line.contains("PrivateValue")
        && !line.contains("SecretValue")
    );
  }
  crate::settings::operations::validate(&review.files)?;
  Ok(())
}
