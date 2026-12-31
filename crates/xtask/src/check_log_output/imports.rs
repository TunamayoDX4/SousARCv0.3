use super::rules::{leaf, name};
use std::collections::{HashMap, HashSet};
use syn::{Item, ReturnType, Stmt, Type, UseTree};

/// 項目の宣言順に依存せず、同じスコープの import だけを先に集める。
/// ブロックは外側の名前を継承するが、モジュールは明示的に import する。
#[derive(Clone, Default)]
pub struct Imports {
  names: HashMap<String, String>,
  aliases: HashMap<String, Type>,
  unit_enums: HashSet<String>,
  scalars: HashSet<String>,
}

impl Imports {
  pub fn module(items: &[Item], parent: Option<&Self>) -> Self {
    Self::collect(items.iter(), parent)
  }

  pub fn block(&self, block: &syn::Block) -> Option<Self> {
    let items =
      block.stmts.iter().filter_map(|stmt| match stmt {
        Stmt::Item(item) => Some(item),
        _ => None,
      });
    items.clone().next()?;
    let mut local = Self::collect(items, None);
    local.include_outer(self);
    Some(local)
  }

  fn include_outer(&mut self, parent: &Self) {
    for (key, value) in &parent.names {
      self
        .names
        .entry(key.clone())
        .or_insert_with(|| value.clone());
    }
    for (key, value) in &parent.aliases {
      self
        .aliases
        .entry(key.clone())
        .or_insert_with(|| value.clone());
    }
    self
      .unit_enums
      .extend(parent.unit_enums.iter().cloned());
    self.scalars.extend(parent.scalars.iter().cloned());
  }

  fn collect<'a>(
    items: impl Iterator<Item = &'a Item> + Clone,
    parent: Option<&Self>,
  ) -> Self {
    let mut scope = Self::default();
    let mut parent_glob = false;
    for item in items.clone() {
      match item {
        Item::Use(item) => {
          let conditional = item.attrs.iter().any(|attr| {
            attr.path().is_ident("cfg")
              || attr.path().is_ident("cfg_attr")
          });
          parent_glob |=
            scope.add(&item.tree, "", parent, conditional);
        }
        Item::ExternCrate(item) => {
          if let Some((_, alias)) = &item.rename {
            scope.insert(
              &alias.to_string(),
              item.ident.to_string(),
            );
          }
        }
        Item::Mod(item)
          if item
            .ident
            .to_string()
            .trim_start_matches("r#")
            == "std" =>
        {
          scope.insert("std", "self::std".into());
        }
        Item::Enum(item)
          if item.variants.iter().all(|variant| {
            matches!(variant.fields, syn::Fields::Unit)
          }) =>
        {
          scope.unit_enums.insert(item.ident.to_string());
        }
        Item::Type(item) if item.generics.params.is_empty() => {
          let key = item
            .ident
            .to_string()
            .trim_start_matches("r#")
            .to_owned();
          if scope
            .aliases
            .insert(key.clone(), (*item.ty).clone())
            .is_some()
          {
            scope.insert(&key, "<ambiguous>".into());
          }
        }
        _ => {}
      }
    }
    if parent_glob && let Some(parent) = parent {
      scope.include_outer(parent);
    }
    for item in items {
      let (key, ty) = match item {
        Item::Const(item) => (&item.ident, &item.ty),
        Item::Fn(item) => {
          let ReturnType::Type(_, ty) = &item.sig.output else {
            continue;
          };
          (&item.sig.ident, ty)
        }
        _ => continue,
      };
      if scalar_type(ty)
        || matches!(ty.as_ref(), Type::Path(p) if scope.is_unit_enum(&scope.resolve(&name(&p.path))))
      {
        scope.scalars.insert(key.to_string());
      }
    }
    scope
  }

  fn insert(&mut self, key: &str, path: String) {
    // cfg で分かれた同名の import を最後の宣言で上書きしない。
    self
      .names
      .entry(key.trim_start_matches("r#").into())
      .and_modify(|previous| {
        if *previous != path {
          *previous = "<ambiguous>".into();
        }
      })
      .or_insert(path);
  }

  fn add(
    &mut self,
    tree: &UseTree,
    prefix: &str,
    parent: Option<&Self>,
    conditional: bool,
  ) -> bool {
    let (ident, alias) = match tree {
      UseTree::Path(path) => {
        let ident = path.ident.to_string();
        return self.add(
          &path.tree,
          &format!(
            "{prefix}{}::",
            ident.trim_start_matches("r#")
          ),
          parent,
          conditional,
        );
      }
      UseTree::Group(group) => {
        let mut parent_glob = false;
        for item in &group.items {
          parent_glob |=
            self.add(item, prefix, parent, conditional);
        }
        return parent_glob;
      }
      UseTree::Name(item) => (&item.ident, None),
      UseTree::Rename(item) => {
        (&item.ident, Some(item.rename.to_string()))
      }
      UseTree::Glob(_) => return prefix == "super::",
    };
    let ident = ident.to_string();
    let path = if ident == "self" {
      prefix.trim_end_matches("::").to_owned()
    } else {
      format!("{prefix}{}", ident.trim_start_matches("r#"))
    };
    let key = alias.as_deref().unwrap_or_else(|| leaf(&path));
    let resolved = match (parent, path.strip_prefix("super::"))
    {
      (Some(parent), Some(rest)) => parent.resolve(rest),
      _ => path.clone(),
    };
    // A conditional import can leave the prelude macro in scope.
    // Keep both possibilities, even when no second use is present.
    if conditional
      && (super::assertions::is_assertion(key)
        || super::rules::sink(key)
          == Some(super::rules::OUTPUT))
    {
      self.insert(key, key.to_owned());
    }
    self.insert(key, resolved);
    false
  }

  pub fn is_unit_enum(&self, name: &str) -> bool {
    self.unit_enums.contains(name)
  }

  pub fn scalar(&self, name: &str) -> bool {
    self.scalars.contains(name)
      || name
        .rsplit_once("::")
        .is_some_and(|(ty, _)| self.is_unit_enum(ty))
  }

  pub fn resolve(&self, path: &str) -> String {
    let mut path = path.to_owned();
    for _ in 0..self.names.len() {
      let first = path.split("::").next().unwrap_or_default();
      let Some(prefix) = self.names.get(first) else {
        break;
      };
      if first == prefix.split("::").next().unwrap_or_default()
      {
        if first == path {
          return prefix.clone();
        }
        break;
      }
      path = format!("{prefix}{}", &path[first.len()..]);
    }
    path
  }

  pub fn valid_main(&self, output: &ReturnType) -> bool {
    let ReturnType::Type(_, ty) = output else {
      return true;
    };
    let mut ty = ty.as_ref();
    let mut remaining = self.aliases.len();
    loop {
      match ty {
        Type::Paren(inner) => ty = &inner.elem,
        Type::Group(inner) => ty = &inner.elem,
        Type::Tuple(tuple) => return tuple.elems.is_empty(),
        Type::Path(path)
          if path.qself.is_none()
            && path
              .path
              .segments
              .iter()
              .all(|s| s.arguments.is_empty()) =>
        {
          let raw = name(&path.path);
          if path.path.leading_colon.is_some() {
            return raw == "std::process::ExitCode";
          }
          if self.aliases.contains_key(&raw)
            && self.names.contains_key(&raw)
          {
            return false;
          }
          let resolved = self.resolve(&raw);
          if resolved == "std::process::ExitCode" {
            return true;
          }
          let Some(alias) = self.aliases.get(&resolved) else {
            return false;
          };
          if remaining == 0 {
            return false;
          }
          remaining -= 1;
          ty = alias;
        }
        _ => return false,
      }
    }
  }
}

pub fn scalar_type(ty: &Type) -> bool {
  matches!(ty, Type::Path(path) if path.qself.is_none() &&
    matches!(name(&path.path).as_str(),
      "bool" | "usize" | "isize" | "u8" | "i8" | "u16" | "i16" | "u32" | "i32"
        | "u64" | "i64" | "u128" | "i128" | "f32" | "f64"))
}
