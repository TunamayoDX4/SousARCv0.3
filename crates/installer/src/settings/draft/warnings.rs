//! Logging and strict Authority sections reject unknown fields. Other sections
//! deliberately retain extensions, including disabled backend settings.
use super::document::Path;
use sousarc_layout::Role;
use std::collections::BTreeSet;
use toml_edit::DocumentMut;

fn obsolete(
  role: Role,
  doc: &DocumentMut,
  initial: Option<&DocumentMut>,
) -> Vec<(Path, &'static str)> {
  let mut result = Vec::new();
  match role {
    Role::Content => {
      for (key, hint) in [
        (
          "content.ui_dir",
          "Web の成果物を usr/share/sousarc/frontend に配置してから旧キーを削除してください。",
        ),
        (
          "content.handle_store",
          "既存の DB を var/lib/sousarc/content/db に移行してから旧キーを削除してください。",
        ),
      ] {
        let path = Path::new(key);
        if path.get(doc).is_ok_and(|item| item.is_some()) {
          result.push((path, hint));
        }
      }
    }
    Role::Authority => {
      let path = Path::new("storage.path");
      if path.get(doc).is_ok_and(|item| item.is_some()) {
        result.push((path, "既存の DB を var/lib/sousarc/authority/db に移行してから旧キーを削除してください。"));
      }
      let storages = Path::new("images.storages");
      if let Some(table) = storages.table(doc) {
        for (name, _) in table.iter() {
          let storage = storages.child(name);
          let root = storage.child("root");
          let kind = storage.child("kind");
          // Preserve legacy roots even when the operator experiments with a
          // different kind. A root on an explicitly S3 storage is unknown.
          if root.get(doc).is_ok_and(|item| item.is_some())
            && (kind.text(doc) != Some("s3")
              || initial.is_some_and(|before| {
                root
                  .get(before)
                  .is_ok_and(|item| item.is_some())
                  && kind.text(before) != Some("s3")
              }))
          {
            result.push((root, "画像原本を var/lib/sousarc/authority/images の local または追加保存先の専用領域に移行してから旧キーを削除してください。"));
          }
        }
      }
    }
  }
  result
}

fn unknown(
  doc: &DocumentMut,
  parent: &Path,
  known: &[&str],
  result: &mut Vec<Path>,
) {
  if let Some(table) = parent.table(doc) {
    result.extend(
      table
        .iter()
        .filter(|(key, _)| !known.contains(key))
        .map(|(key, _)| parent.child(key)),
    );
  }
}

pub(super) struct Warnings {
  pub(super) migration: Vec<(Path, &'static str)>,
  /// Rejected keys in the draft, including unsaved experiments.
  pub(super) discard: BTreeSet<Path>,
  /// Rejected keys removed from the original, in their original order.
  pub(super) confirm: Vec<Path>,
}

pub(super) fn inspect(
  role: Role,
  doc: &DocumentMut,
  initial: Option<&DocumentMut>,
) -> Warnings {
  let migration = obsolete(role, doc, initial);
  let discard: BTreeSet<_> =
    rejected(role, doc, &migration, doc)
      .into_iter()
      .collect();
  let mut confirm = Vec::new();
  if let Some(before) = initial {
    // Only original keys that actually disappear need consent. Inspect
    // the original too, in case a whole storage was removed or re-added.
    let old_legacy = obsolete(role, before, None);
    for path in rejected(role, before, &old_legacy, doc) {
      if discard.contains(&path)
        || path.get(doc).is_ok_and(|item| item.is_none())
      {
        confirm.push(path);
      }
    }
  }
  Warnings {
    migration,
    discard,
    confirm,
  }
}

fn rejected(
  role: Role,
  doc: &DocumentMut,
  obsolete: &[(Path, &'static str)],
  final_doc: &DocumentMut,
) -> Vec<Path> {
  let mut result = Vec::new();
  let logging = Path::new("logging");
  let mut known = vec![
    "level",
    "db_level",
    "connection_level",
    "slow_db_ms",
    "segment_mib",
    "operational_cap_mib",
    "audit_cap_mib",
    "application_days",
    "db_days",
    "connection_days",
    "error_days",
    "audit_days",
    "rolling",
  ];
  unknown(
    doc,
    &logging.child("rolling"),
    &["interval_seconds", "max_files"],
    &mut result,
  );
  if role == Role::Authority {
    known.push("authority");
    unknown(
      doc,
      &logging.child("authority"),
      &[
        "key_rotation_days",
        "deleted_lookup_days",
        "pre_delete_history_days",
      ],
      &mut result,
    );
  }
  unknown(doc, &logging, &known, &mut result);
  if role != Role::Authority {
    return result;
  }
  unknown(
    doc,
    &Path::new("auth.api_verifier"),
    &["enabled"],
    &mut result,
  );
  unknown(
    doc,
    &Path::new("images"),
    &[
      "active_storage",
      "storages",
      "default_user_quota_bytes",
      "max_upload_bytes",
    ],
    &mut result,
  );
  let storages = Path::new("images.storages");
  if let Some(table) = storages.table(doc) {
    for (name, _) in table.iter() {
      let storage = storages.child(name);
      let kind = storage.child("kind");
      let original = kind.text(doc);
      let effective = kind.text(final_doc).or(original);
      let known: &[&str] = match (original, effective) {
        // Only kind is accepted in both variants. When checking
        // original keys, inspect() excludes any that survive.
        (Some("filesystem"), Some("s3"))
        | (Some("s3"), Some("filesystem")) => &["kind"],
        (_, Some("filesystem")) => &["kind", "root"],
        (_, Some("s3")) => &[
          "kind",
          "endpoint",
          "region",
          "bucket",
          "prefix",
          "access_key_env",
          "secret_key_env",
        ],
        // The kind itself still needs repair. Fields valid for either
        // variant become checkable as soon as the operator chooses it.
        _ => &[
          "kind",
          "root",
          "endpoint",
          "region",
          "bucket",
          "prefix",
          "access_key_env",
          "secret_key_env",
        ],
      };
      unknown(doc, &storage, known, &mut result);
    }
  }
  result.retain(|path| {
    !obsolete.iter().any(|(legacy, _)| path == legacy)
  });
  result
}
