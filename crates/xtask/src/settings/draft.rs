//! In-memory configuration editor. The caller owns validation and publication.
mod document;
mod specs;
mod verifier;
mod warnings;

use super::{
  Field, Form, Kind, Review, Revision, Source, State, Tab,
};
use anyhow::{Result, anyhow, bail, ensure};
use document::{Path, changed_paths};
use sousarc_layout::Role;
use specs::Spec;
use std::collections::BTreeMap;
use toml_edit::{DocumentMut, Value};

struct FileDraft {
  source: Source,
  initial: Option<DocumentMut>,
  document: DocumentMut,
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

fn qualified(role: Role, path: &Path) -> String {
  format!("{} / {}", role.name(), path.display_name())
}

impl Tab {
  fn roles(self) -> impl Iterator<Item = Role> {
    Role::ALL.into_iter().filter(move |&role| {
      self == Tab::Common || self == Tab::Role(role)
    })
  }
}

impl Draft {
  pub(crate) fn new(sources: Vec<Source>) -> Result<Self> {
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
        .as_ref()
        .map(|text| {
          text.parse::<DocumentMut>().map_err(|_| {
            anyhow!(
              "{}の TOML の構文を確認してください。",
              Tab::Role(role).label()
            )
          })
        })
        .transpose()?;
      let document = match &initial {
        Some(doc) => doc.clone(),
        None => {
          let template = match role {
            Role::Authority => &authority,
            Role::Content => &content,
          };
          toml::to_string_pretty(template)?
            .parse::<DocumentMut>()?
        }
      };
      files.insert(
        role,
        FileDraft {
          source: source.clone(),
          initial,
          document,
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
        entries.extend(
          self.settings(tab, specs::storage(doc, &name)),
        );
        if can_remove(doc, &name) {
          entries.push(Entry { field: Field {
            group: "画像ストレージ", label: format!("{} / 設定から削除", crate::display::label(&name)), key: Path::new("images.storages").child(&name).name(),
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
    self.files.values().flat_map(|file| {
      let role = file.source.role;
      let migration = warnings::obsolete(role, &file.document, file.initial.as_ref());
      let rejected = warnings::rejected(role, &file.document, &migration);
      migration.into_iter().map(move |(path, hint)| format!("{} の旧設定を移行してください。{hint}", qualified(role, &path)))
        .chain(rejected.into_iter().map(move |path| format!("{} はサーバーが受け付けないため、保存前に削除の確認が必要です。", qualified(role, &path))))
    }).collect()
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
      Action::Setting { spec, tab } => {
        let encoded = spec.encode(value)?;
        for role in tab.roles() {
          let doc = self.document_mut(role);
          // Keep a stored value's original representation on an equivalent edit.
          let field = spec.field(doc);
          if matches!(field.state, State::Stored)
            && field.value == value
          {
            continue;
          }
          spec.path.set(doc, encoded.clone());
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
            if spec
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
        verifier::complete(&mut doc);
      }
      let changes = changed_paths(file.initial.as_ref(), &doc);
      let obsolete =
        warnings::obsolete(role, &doc, file.initial.as_ref());
      let mut deletions =
        warnings::rejected(role, &doc, &obsolete);
      if let Some(before) = &file.initial {
        // Still report rejected keys removed as part of an explicit storage
        // removal. Keys that became valid after a kind change are retained.
        let old_obsolete =
          warnings::obsolete(role, before, None);
        for path in
          warnings::rejected(role, before, &old_obsolete)
        {
          if path.get(&doc).is_ok_and(|item| item.is_none()) {
            deletions.push(path);
          }
        }
      }
      for path in &deletions {
        path.remove(&mut doc);
      }
      let text = if changes.is_empty() && deletions.is_empty() {
        file
          .source
          .original
          .clone()
          .unwrap_or_else(|| doc.to_string())
      } else {
        doc.to_string()
      };
      review.changes.extend(
        changes.iter().map(|path| qualified(role, path)),
      );
      review.deletions.extend(
        deletions.iter().map(|path| qualified(role, path)),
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
