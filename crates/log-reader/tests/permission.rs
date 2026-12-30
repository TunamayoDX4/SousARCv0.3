#![cfg(target_os = "linux")]

use sousarc_log_reader::*;
use std::{
  fs,
  os::unix::fs::{PermissionsExt, symlink},
  path::{Path, PathBuf},
};

const POLICY: &str = r#"{
 "version":1, "revision":1, "audit":false,
 "expires":"2099-03-01T00:00:00.000Z",
 "start":"2026-01-01T00:00:00.000Z", "end":"2099-02-01T00:00:00.000Z",
 "inputs":[{"service":"content","files":["application.log"]}],
 "fields":"all"
}"#;
const EXAMPLES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);

fn install(root: &Path, name: &str, data: &str) -> PathBuf {
  let path = root.join(name);
  fs::write(&path, data).unwrap();
  fs::set_permissions(&path, fs::Permissions::from_mode(0o440))
    .unwrap();
  path
}
fn tree(root: &Path, role: &str) -> PathBuf {
  let mut parent = root.to_owned();
  for dir in ["var", "log", "sousarc", role] {
    parent.push(dir);
    fs::create_dir(&parent).unwrap();
    fs::set_permissions(
      &parent,
      fs::Permissions::from_mode(0o750),
    )
    .unwrap();
  }
  parent
}
fn view() -> tempfile::TempDir {
  let dir = tempfile::tempdir().unwrap();
  fs::set_permissions(
    dir.path(),
    fs::Permissions::from_mode(0o750),
  )
  .unwrap();
  dir
}

#[test]
fn administrative_policy_has_no_unchecked_audit_override() {
  let dir = view();
  let root = dir.path();
  let expect_denied =
    || assert!(Permission::open(root).is_err());
  expect_denied();
  for fixture in [
    POLICY.replace("application.log", "user_security_ops.log"),
    POLICY
      .replace("application.log", "error.log")
      .replace("content", "authority"),
    POLICY.replace("application.log", "../application.log"),
    POLICY.replace("application.log", "conn_content.log"),
    POLICY.replace("\"all\"", "[\"actor_hash\"]"),
    POLICY.replace("\"all\"", "null"),
    POLICY.replace("\"all\"", "[\"level\",\"level\"]"),
    POLICY.replace("2099-03", "2025-01"),
    POLICY
      .replace("\"version\":1", "\"version\":1,\"audit\":true"),
    POLICY.replace("\"revision\":1", "\"revision\":0"),
    POLICY.replace(
      "\"revision\":1",
      "\"revision\":1,\"filename\":\"app\"",
    ),
    format!("{POLICY}{}", " ".repeat(8192)),
  ] {
    let path = install(root, "grant.json", &fixture);
    expect_denied();
    fs::remove_file(path).unwrap();
  }
  let source = install(root, "policy", POLICY);
  let path = root.join("grant.json");
  symlink("policy", &path).unwrap();
  expect_denied();
  fs::remove_file(&path).unwrap();
  fs::hard_link(&source, &path).unwrap();
  expect_denied();
  fs::remove_file(&source).unwrap();
  assert!(Permission::open(root).is_ok());
  fs::set_permissions(&path, fs::Permissions::from_mode(0o640))
    .unwrap();
  expect_denied();
}

#[test]
fn search_only_ancestors_and_view_permissions() {
  let parent = tempfile::tempdir().unwrap();
  let path = parent.path();
  let root = path.join("view");
  fs::create_dir(&root).unwrap();
  let mode = |path: &Path, bits| {
    fs::set_permissions(path, fs::Permissions::from_mode(bits))
      .unwrap();
  };
  mode(&root, 0o750);
  install(&root, "grant.json", POLICY);
  let alias = path.join("alias");
  symlink(&root, &alias).unwrap();
  mode(path, 0o100);
  let opened = Permission::open(&root);
  let denied = Permission::open(&alias).is_err();
  mode(path, 0o700);
  assert!(denied);
  let permit = opened.unwrap();
  assert!(permit.checked().is_some());
  mode(&root, 0o700);
  assert!(permit.checked().is_none());
  assert!(Permission::open(&root).is_ok());
  for bits in [0o710, 0o740, 0o755, 0o2750] {
    mode(&root, bits);
    assert!(Permission::open(&root).is_err());
  }
}

#[test]
fn same_revision_replacement_purges_results() {
  let dir = view();
  let root = dir.path();
  let policy = install(root, "grant.json", POLICY);
  let path = tree(root, "content");
  let line = EXAMPLES
    .lines()
    .find(|s| {
      s.starts_with('{') && s.contains("\"application\"")
    })
    .unwrap();
  install(&path, "application.log", &format!("{line}\n"));
  let permit = Permission::open(root).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Follow,
  )
  .unwrap();
  assert_eq!(reader.scan().unwrap().matches, 1);
  fs::rename(install(root, "next", POLICY), policy).unwrap();
  assert!(matches!(reader.page(0, 1), Err(Error::Revoked)));
  assert!(matches!(reader.scan(), Err(Error::Revoked)));
}

#[test]
fn published_rows_with_pseudonyms_revoke_the_session() {
  let dir = view();
  let root = dir.path();
  let line = EXAMPLES
    .lines()
    .find(|s| {
      s.starts_with('{') && s.contains("\"actor_hash\"")
    })
    .unwrap();
  let row = sousarc_log_schema::Record::from_line(
    format!("{line}\n").as_bytes(),
  )
  .unwrap();
  let name = row.category.file_name();
  let grant = POLICY
    .replace("content", "authority")
    .replace("application.log", name)
    .replace("false", "true");
  install(root, "grant.json", &grant);
  install(&tree(root, "authority"), name, &format!("{line}\n"));
  let permit = Permission::open(root).unwrap();
  let mut reader = Reader::open(
    move || permit.current(),
    Query::default(),
    Mode::Snapshot,
  )
  .unwrap();
  assert!(matches!(reader.scan(), Err(Error::Revoked)));
  assert!(matches!(reader.page(0, 1), Err(Error::Revoked)));
}
