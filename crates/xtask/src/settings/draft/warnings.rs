//! Only three authority sections reject unknown fields. Other sections
//! deliberately retain extensions, including disabled backend settings.
use super::document::Path;
use sousarc_layout::Role;
use toml_edit::DocumentMut;

pub(super) fn obsolete(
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

pub(super) fn rejected(
  role: Role,
  doc: &DocumentMut,
  obsolete: &[(Path, &'static str)],
) -> Vec<Path> {
  let mut result = Vec::new();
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
      let known: &[&str] = match storage.child("kind").text(doc)
      {
        Some("filesystem") => &["kind", "root"],
        Some("s3") => &[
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
