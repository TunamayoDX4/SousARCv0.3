//! In-memory configuration editor. The caller owns validation and publication.
mod document;
mod specs;
mod verifier;
mod warnings;

use super::{
  Field, Form, Kind, Review, Revision, Source, State,
  StorageLabels, Tab,
};
use anyhow::{Result, anyhow, bail, ensure};
use document::{Path, apply_changes};
use sousarc_config::PublicUrl;
use sousarc_layout::Role;
use specs::Spec;
use std::collections::BTreeMap;
use toml_edit::{DocumentMut, Item, Value};

struct FileDraft {
  source: Source,
  initial: Option<DocumentMut>,
  document: DocumentMut,
  labels: StorageLabels,
  logging: Vec<Spec>,
}

pub(crate) struct Draft {
  files: BTreeMap<Role, FileDraft>,
}

struct Entry {
  field: Field,
  action: Action,
}

enum Action {
  Setting { spec: Spec, tab: Tab },
  Verifier(verifier::Edit),
  AddStorage,
  RemoveStorage(String),
}

impl FileDraft {
  fn qualified(&self, path: &Path) -> String {
    format!(
      "{} / {}",
      self.source.role.name(),
      path.display_with(&self.labels)
    )
  }

  // Rejected keys are untrusted, even when their spelling looks ordinary.
  fn deletion_label(
    &self,
    path: &Path,
    index: usize,
  ) -> String {
    let group = path.rejected_group();
    format!(
      "{} / {group} / 非表示の項目 {}",
      self.source.role.name(),
      index + 1
    )
  }

  // Show the proposed public settings, including derived changes and
  // removals. Do not display the old, potentially invalid input.
  fn change_label(
    &self,
    path: &Path,
    doc: &DocumentMut,
  ) -> String {
    let label = self.qualified(path);
    if !matches!(
      path.name().as_str(),
      "auth.public_path" | "content.public_url"
    ) {
      return label;
    }
    match path.text(doc) {
      Some(value) => {
        format!("{label} = {}", crate::display::label(value))
      }
      None => format!("{label} を削除（直下）"),
    }
  }
}

impl StorageLabels {
  fn from_original(doc: &DocumentMut) -> Self {
    // A real storage may itself have a name resembling an alias.
    const PREFIX: &str = "（非表示の保存先 ";
    let aliases = storage_names(doc)
      .into_iter()
      .filter(|name| {
        !crate::display::visible_text(name)
          || name.starts_with(PREFIX)
      })
      .enumerate()
      .map(|(i, name)| (name, format!("{PREFIX}{}）", i + 1)))
      .collect();
    let initial = Path::new("images.active_storage")
      .text(doc)
      .map(str::to_owned);
    Self { aliases, initial }
  }
}

// Serde can read positional arrays as structs. Replacing one with a
// table to edit a single child would silently discard its siblings.
fn check_sections(role: Role, doc: &DocumentMut) -> Result<()> {
  let check = |key: &str, item: &Item| -> Result<()> {
    ensure!(
      !matches!(
        item,
        Item::ArrayOfTables(_) | Item::Value(Value::Array(_))
      ),
      "{} / {key} の配列形式は設定エディタでは非対応です。各項目を TOML の表で指定してください。",
      role.name()
    );
    Ok(())
  };
  let sections: &[&str] = match role {
    Role::Authority => &[
      "logging",
      "logging.authority",
      "logging.rolling",
      "authority",
      "storage",
      "auth",
      "auth.api_verifier",
      "images",
      "images.storages",
    ],
    Role::Content => &[
      "content",
      "authority",
      "images",
      "logging",
      "logging.rolling",
    ],
  };
  for key in sections {
    if let Ok(Some(item)) = Path::new(key).get(doc) {
      check(key, item)?;
    }
  }
  if role == Role::Authority {
    if let Some(storages) =
      Path::new("images.storages").table(doc)
    {
      for (_, storage) in storages.iter() {
        check("images.storages.*", storage)?;
      }
    }
    verifier::check_enabled(doc)?;
  }
  Ok(())
}

impl Tab {
  fn roles(self) -> impl Iterator<Item = Role> {
    Role::ALL.into_iter().filter(move |&role| {
      self == Tab::Common || self == Tab::Role(role)
    })
  }
}

impl Draft {
  #[cfg(test)]
  pub(crate) fn new(sources: Vec<Source>) -> Result<Self> {
    Self::from_sources(sources, false)
  }

  // Creation starts from defaults, but the source still holds the original
  // bytes for conflict checks and retries.
  pub(super) fn from_sources(
    sources: Vec<Source>,
    from_template: bool,
  ) -> Result<Self> {
    ensure!(
      !sources.is_empty(),
      "設定の編集対象がありません。"
    );
    let (authority, content) = crate::config::tables()?;
    let mut files = BTreeMap::new();
    for role in Role::ALL {
      let mut matches =
        sources.iter().filter(|source| source.role == role);
      let Some(source) = matches.next() else {
        continue;
      };
      ensure!(
        matches.next().is_none(),
        "{}の設定が重複しています。",
        Tab::Role(role).label()
      );
      let initial = source
        .original
        .as_ref().filter(|_|!from_template)
        .map(|text| -> Result<_> {
          let doc = text.parse::<DocumentMut>().map_err(|_| {
            let label = Tab::Role(role).label();
            if sousarc_config::validate(role, &source.path, text).is_ok() {
              anyhow!("{label}の設定はサーバーで有効ですが、設定エディタの表現範囲外です。")
            } else {
              anyhow!("{label}の TOML の構文を確認してください。")
            }
          })?;
          check_sections(role, &doc)?;
          Ok(doc)
        })
        .transpose()?;
      let template = match role {
        Role::Authority => &authority,
        Role::Content => &content,
      };
      let defaults = toml::to_string_pretty(template)?
        .parse::<DocumentMut>()?;
      let logging = specs::logging(role, &defaults);
      let document = initial.clone().unwrap_or(defaults);
      files.insert(
        role,
        FileDraft {
          source: source.clone(),
          labels: if role == Role::Authority {
            StorageLabels::from_original(&document)
          } else {
            StorageLabels::default()
          },
          initial,
          document,
          logging,
        },
      );
    }
    Ok(Self { files })
  }

  fn document_mut(&mut self, role: Role) -> &mut DocumentMut {
    // Actions are resolved afresh from the current role's entries in set().
    &mut self
      .files
      .get_mut(&role)
      .expect("active role")
      .document
  }

  fn set_public_url(
    &mut self,
    spec: &Spec,
    value: &str,
  ) -> Result<()> {
    let field =
      spec.field(&self.files[&Role::Content].document);
    if matches!(field.state, State::Stored | State::Defaulted)
      && field.value == value
    {
      return Ok(());
    }
    // Validate before touching either draft. Only an explicit URL edit
    // links the two files, never loading, reviewing or editing other keys.
    let encoded = spec.encode(value)?;
    let public = (!value.is_empty())
      .then(|| PublicUrl::parse(value))
      .transpose()?;
    if let Some(authority) =
      self.files.get_mut(&Role::Authority)
    {
      let path = Path::new("auth.public_path");
      match public.as_ref().map(PublicUrl::path) {
        None | Some("") => path.remove(&mut authority.document),
        Some(mount) => {
          ensure!(
            path.get(&authority.document).is_ok(),
            "権威側の auth の形式を修正してください。"
          );
          path.set(
            &mut authority.document,
            Some(Value::from(mount)),
          );
        }
      }
    }
    spec.path.set(self.document_mut(Role::Content), encoded);
    Ok(())
  }

  fn settings(&self, tab: Tab, specs: Vec<Spec>) -> Vec<Entry> {
    specs
      .into_iter()
      .map(|spec| {
        let primary = match tab {
          Tab::Role(role) => role,
          Tab::Common => Role::Authority,
        };
        let mut field =
          spec.field(&self.files[&primary].document);
        if spec.path.is_active_storage()
          && let Kind::Choice(values) = &mut field.kind
        {
          field.kind = Kind::StorageChoice {
            values: std::mem::take(values),
            labels: self.files[&primary].labels.clone(),
          };
        }
        if let Tab::Common = tab {
          let other =
            spec.field(&self.files[&Role::Content].document);
          if matches!(field.state, State::Invalid)
            || matches!(other.state, State::Invalid)
          {
            if matches!(field.state, State::Invalid) {
              field.value = other.value;
            }
            field.state = State::Invalid;
          } else if field.value != other.value {
            field.state = State::Conflict {
              authority: field.value.clone(),
              content: other.value,
            };
          } else if matches!(other.state, State::Defaulted) {
            field.state = State::Defaulted;
          }
        }
        Entry {
          field,
          action: Action::Setting { spec, tab },
        }
      })
      .collect()
  }

  fn entries(&self, tab: Tab) -> Vec<Entry> {
    let Tab::Role(role) = tab else {
      return self.settings(tab, specs::limits());
    };
    let doc = &self.files[&role].document;
    let mut entries =
      self.settings(tab, specs::connection(role));
    entries.extend(
      self.settings(tab, self.files[&role].logging.clone()),
    );
    if self.files.len() == 1 {
      entries.extend(self.settings(tab, specs::limits()));
    }
    if role == Role::Authority {
      entries.extend(self.settings(tab, specs::authority(doc)));
      entries.extend(verifier::fields(doc).into_iter().map(
        |(field, action)| Entry {
          field,
          action: Action::Verifier(action),
        },
      ));
      let names = storage_names(doc);
      entries.extend(self.settings(tab, specs::images(&names)));
      for name in names {
        let label = self.files[&role].labels.label(&name);
        entries.extend(
          self.settings(tab, specs::storage(doc, &name, label)),
        );
        if can_remove(doc, &name) {
          entries.push(Entry { field: Field {
            group: "画像ストレージ", label: format!("{label} / 設定から削除"), key: Path::new("images.storages").child(&name).name(),
            hint: "この保存先の設定を削除します。登録済み画像がこの名前を参照していないことを確認してください。画像の原本は削除されません。",
            kind: Kind::Remove, state: State::Stored, value: name.clone(),
          }, action: Action::RemoveStorage(name) });
        }
      }
      entries.push(Entry { field: Field {
        group: "画像ストレージ", label: "保存先を追加".into(), key: "images.storages".into(),
        hint: "新しい名前を英小文字・数字・ハイフン・アンダースコアで入力してください。追加後に種類を選べます。",
        kind: Kind::Text, state: State::Stored, value: String::new(),
      }, action: Action::AddStorage });
    }
    entries
  }

  fn add_storage(&mut self, name: &str) -> Result<()> {
    ensure!(
      !name.is_empty()
        && name.bytes().all(|byte| byte.is_ascii_lowercase()
          || byte.is_ascii_digit()
          || matches!(byte, b'-' | b'_')),
      "保存先名は英小文字・数字・ハイフン・アンダースコアで入力してください。"
    );
    let doc = self.document_mut(Role::Authority);
    ensure!(
      !storage_names(doc)
        .iter()
        .any(|existing| existing == name),
      "同じ名前の保存先が存在します。"
    );
    let storages = Path::new("images.storages");
    ensure!(
      matches!(storages.get(doc), Ok(None))
        || storages.table(doc).is_some(),
      "画像ストレージの設定形式を修正してください。"
    );
    storages
      .child(name)
      .child("kind")
      .set(doc, Some(Value::from("filesystem")));
    Ok(())
  }
}

fn storage_names(doc: &DocumentMut) -> Vec<String> {
  let mut names = vec!["local".to_owned()];
  if let Some(table) = Path::new("images.storages").table(doc) {
    names.extend(
      table
        .iter()
        .filter(|(name, _)| *name != "local")
        .map(|(name, _)| name.to_owned()),
    );
  }
  names
}

fn can_remove(doc: &DocumentMut, name: &str) -> bool {
  name != "local"
    && Path::new("images.active_storage").text(doc)
      != Some(name)
}

impl Form for Draft {
  fn tabs(&self) -> Vec<Tab> {
    let mut tabs = Vec::new();
    if Role::ALL
      .iter()
      .all(|role| self.files.contains_key(role))
    {
      tabs.push(Tab::Common);
    }
    tabs.extend(self.files.keys().copied().map(Tab::Role));
    tabs
  }

  fn fields(&self, tab: Tab) -> Vec<Field> {
    if !self.tabs().contains(&tab) {
      return vec![];
    }
    self
      .entries(tab)
      .into_iter()
      .map(|entry| entry.field)
      .collect()
  }

  fn warnings(&self) -> Vec<String> {
    let mut notices = Vec::new();
    for file in self.files.values() {
      let role = file.source.role;
      let warnings = warnings::inspect(
        role,
        &file.document,
        file.initial.as_ref(),
      );
      for (path, hint) in warnings.migration {
        notices.push(format!(
          "{} の旧設定を移行してください。{hint}",
          file.qualified(&path)
        ));
      }
      for (index, path) in
        warnings.confirm.into_iter().enumerate()
      {
        notices.push(format!(
          "{} はサーバーが受け付けないため、保存前に削除の確認が必要です。",
          file.deletion_label(&path, index)
        ));
      }
    }
    notices
  }

  fn set(
    &mut self,
    tab: Tab,
    key: &str,
    value: &str,
  ) -> Result<()> {
    ensure!(
      self.tabs().contains(&tab),
      "設定タブが見つかりません。"
    );
    let entry = self
      .entries(tab)
      .into_iter()
      .find(|entry| entry.field.key == key)
      .ok_or_else(|| anyhow!("設定項目が見つかりません。"))?;
    match entry.action {
      Action::Setting { spec, .. }
        if key == "content.public_url" =>
      {
        self.set_public_url(&spec, value)?;
      }
      Action::Setting { spec, tab } => {
        for role in tab.roles() {
          let doc = self.document_mut(role);
          // Keep a stored value's original representation on an equivalent edit.
          let field = spec.field(doc);
          if matches!(field.state, State::Stored)
            && field.value == value
          {
            continue;
          }
          spec.path.set(doc, spec.encode(value)?);
        }
      }
      Action::Verifier(action) => verifier::set(
        self.document_mut(Role::Authority),
        action,
        value,
      )?,
      Action::AddStorage => self.add_storage(value)?,
      Action::RemoveStorage(name) => {
        ensure!(
          value == "remove",
          "保存先の削除には確認が必要です。"
        );
        let doc = self.document_mut(Role::Authority);
        ensure!(
          can_remove(doc, &name),
          "local または使用中の保存先は削除できません。"
        );
        Path::new("images.storages").child(&name).remove(doc);
      }
    }
    Ok(())
  }

  fn review(&self) -> Result<Review> {
    let mut docs: BTreeMap<_, _> = self
      .files
      .iter()
      .map(|(&role, file)| (role, file.document.clone()))
      .collect();
    for tab in self.tabs() {
      for entry in self.entries(tab) {
        let field = &entry.field;
        match field.state {
          State::Required => bail!(
            "{} の候補を確認し、入力を確定してください。",
            field.display_key()
          ),
          State::Invalid => bail!(
            "{} の型または入力形式を修正してください。",
            field.display_key()
          ),
          State::Conflict { .. } => bail!(
            "{} の両サーバーの設定をそろえてください。",
            field.display_key()
          ),
          _ => {}
        }
        if let Action::Setting { spec, tab } = entry.action {
          for role in tab.roles() {
            let doc = docs.get_mut(&role).expect("active role");
            if !spec.path.is_logging()
              && spec
                .path
                .get(doc)
                .is_ok_and(|item| item.is_none())
              && let Some(value) = spec.default()
            {
              spec.path.set(doc, Some(value));
            }
          }
        }
      }
    }
    let mut review = Review {
      changes: Vec::new(),
      deletions: Vec::new(),
      files: Vec::new(),
    };
    for (role, mut doc) in docs {
      let file = &self.files[&role];
      if role == Role::Authority {
        verifier::complete(&mut doc, file.initial.as_ref());
      }
      let warnings =
        warnings::inspect(role, &doc, file.initial.as_ref());
      for path in &warnings.discard {
        path.remove(&mut doc);
      }
      // Apply only net changes to the original, excluding separately
      // confirmed deletions (including their entire subtrees).
      let mut output = file.initial.clone().unwrap_or_default();
      for path in &warnings.confirm {
        path.remove(&mut output);
      }
      let changes = apply_changes(&mut output, &doc);
      let text = if file.initial.is_some()
        && changes.is_empty()
        && warnings.confirm.is_empty()
        && let Some(original) = &file.source.original
      {
        original.clone()
      } else {
        output.to_string()
      };
      review.changes.extend(
        changes
          .iter()
          .map(|path| file.change_label(path, &doc)),
      );
      review.deletions.extend(
        warnings.confirm.iter().enumerate().map(
          |(index, path)| file.deletion_label(path, index),
        ),
      );
      review.files.push(Revision {
        source: file.source.clone(),
        text,
      });
    }
    Ok(review)
  }
}

#[cfg(test)]
mod tests;
