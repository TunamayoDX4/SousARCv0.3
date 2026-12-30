use super::rules::{expression_path, leaf, name, type_name};
use std::collections::HashMap;
use syn::{
  Expr, FnArg, Pat, Signature, Type, UseTree,
  visit::{self, Visit},
};

#[derive(Default)]
pub struct Imports {
  names: HashMap<String, String>,
}

impl Imports {
  pub fn resolve(&self, path: &str) -> String {
    let mut path = path.to_owned();
    for _ in 0..self.names.len() {
      let first = path.split("::").next().unwrap_or_default();
      let Some(prefix) = self.names.get(first) else {
        break;
      };
      let next = format!("{prefix}{}", &path[first.len()..]);
      if first == prefix.split("::").next().unwrap_or_default()
      {
        if first == path {
          return next;
        }
        break;
      }
      path = next;
    }
    path
  }

  fn add(&mut self, tree: &UseTree, prefix: &str) {
    match tree {
      UseTree::Path(path) => self
        .add(&path.tree, &format!("{prefix}{}::", path.ident)),
      UseTree::Group(group) => {
        for item in &group.items {
          self.add(item, prefix);
        }
      }
      UseTree::Name(item) => {
        let path = if item.ident == "self" {
          prefix.trim_end_matches("::").to_owned()
        } else {
          format!("{prefix}{}", item.ident)
        };
        self.names.insert(leaf(&path).into(), path);
      }
      UseTree::Rename(item) => {
        let path = if item.ident == "self" {
          prefix.trim_end_matches("::").to_owned()
        } else {
          format!("{prefix}{}", item.ident)
        };
        self.names.insert(item.rename.to_string(), path);
      }
      UseTree::Glob(_) => {}
    }
  }
}

impl<'ast> Visit<'ast> for Imports {
  fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
    self.add(&item.tree, "");
  }

  fn visit_item_extern_crate(
    &mut self,
    item: &'ast syn::ItemExternCrate,
  ) {
    if let Some((_, alias)) = &item.rename {
      self
        .names
        .insert(alias.to_string(), item.ident.to_string());
    }
  }
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Kind {
  String,
  Formatter,
  Wrapper,
  Diagnostic,
  Command,
  Callback,
  Temporary,
  Unknown,
}

#[derive(Default)]
pub struct Bindings {
  names: HashMap<String, Kind>,
}

impl Bindings {
  pub fn new(
    sig: &Signature,
    body: &syn::Block,
    imports: &Imports,
  ) -> Self {
    let mut bindings = Self::default();
    for arg in &sig.inputs {
      if let FnArg::Typed(arg) = arg {
        bindings.bind(&arg.pat, kind(&arg.ty, imports));
      }
    }
    bindings.visit_block(body);
    bindings
  }

  fn bind(&mut self, pat: &Pat, kind: Kind) {
    if let Pat::Ident(id) = pat {
      // シャドーイングで異なる型に置き換わる場合は許可しない。
      self
        .names
        .entry(id.ident.to_string())
        .and_modify(|v| {
          if *v != kind {
            *v = Kind::Unknown;
          }
        })
        .or_insert(kind);
    }
  }

  pub fn get(&self, expr: &Expr) -> Kind {
    match expr {
      Expr::Paren(x) => self.get(&x.expr),
      Expr::Group(x) => self.get(&x.expr),
      Expr::MethodCall(call)
        if call.method == "event" && call.args.len() == 2 =>
      {
        Kind::Wrapper
      }
      Expr::MethodCall(call)
        if matches!(
          call.method.to_string().as_str(),
          "service"
            | "category"
            | "stage"
            | "code"
            | "outcome"
            | "operation"
            | "connection"
            | "driver"
            | "method"
            | "route"
            | "status"
            | "duration"
            | "count"
            | "attempt"
            | "reference"
            | "refs"
        ) =>
      {
        match self.get(&call.receiver) {
          k @ (Kind::Wrapper | Kind::Diagnostic) => k,
          _ => Kind::Unknown,
        }
      }
      Expr::Call(call)
        if expression_path(&call.func).is_some_and(|p| {
          matches!(
            p.as_str(),
            "LogWrapperDiagnostic::new"
              | "sousarc_logging::LogWrapperDiagnostic::new"
              | "crate::LogWrapperDiagnostic::new"
          )
        }) =>
      {
        Kind::Diagnostic
      }
      Expr::Reference(reference) => self.get(&reference.expr),
      Expr::Path(path) => self
        .names
        .get(&name(&path.path))
        .copied()
        .unwrap_or(Kind::Unknown),
      Expr::MethodCall(call)
        if call.method == "path"
          && self.get(&call.receiver) == Kind::Temporary =>
      {
        Kind::Temporary
      }
      Expr::MethodCall(call)
        if call.method == "join"
          && self.get(&call.receiver) == Kind::Temporary
          && matches!(call.args.first(), Some(Expr::Lit(lit)) if matches!(&lit.lit, syn::Lit::Str(s)
          if std::path::Path::new(&s.value()).components().all(|part| matches!(part, std::path::Component::Normal(_))))) =>
      {
        Kind::Temporary
      }
      Expr::MethodCall(call)
        if call.method == "unwrap"
          && self.get(&call.receiver) == Kind::Temporary =>
      {
        Kind::Temporary
      }
      Expr::Call(call)
        if expression_path(&call.func)
          .is_some_and(|p| p == "tempfile::tempdir") =>
      {
        Kind::Temporary
      }
      _ => Kind::Unknown,
    }
  }

  pub fn command(&self, expr: &Expr) -> bool {
    match expr {
      Expr::MethodCall(call) => self.command(&call.receiver),
      Expr::Call(call) => expression_path(&call.func)
        .is_some_and(|path| {
          matches!(
            path.as_str(),
            "Command::new"
              | "std::process::Command::new"
              | "tokio::process::Command::new"
          )
        }),
      _ => self.get(expr) == Kind::Command,
    }
  }
}

fn kind(ty: &Type, imports: &Imports) -> Kind {
  let name =
    imports.resolve(&type_name(ty).unwrap_or_default());
  let base = match ty {
    Type::Reference(reference) => reference.elem.as_ref(),
    _ => ty,
  };
  if let Type::ImplTrait(bounds) = base && bounds.bounds.iter().any(|bound| {
    matches!(bound, syn::TypeParamBound::Trait(t) if t.path.segments.last().is_some_and(|s| s.ident == "FnMut"))
  }) {
    return Kind::Callback;
  }
  match name.as_str() {
    "String" | "std::string::String" => Kind::String,
    "fmt::Formatter"
    | "std::fmt::Formatter"
    | "core::fmt::Formatter" => Kind::Formatter,
    "sousarc_logging::LogWrapper"
      if matches!(ty, Type::Path(_)) =>
    {
      Kind::Wrapper
    }
    "sousarc_logging::LogWrapperDiagnostic"
      if matches!(ty, Type::Path(_)) =>
    {
      Kind::Diagnostic
    }
    "std::process::Command" | "tokio::process::Command" => {
      Kind::Command
    }
    _ => Kind::Unknown,
  }
}

impl<'ast> Visit<'ast> for Bindings {
  fn visit_local(&mut self, local: &'ast syn::Local) {
    if let Pat::Type(typed) = &local.pat {
      self
        .bind(&typed.pat, kind(&typed.ty, &Imports::default()));
    } else {
      let inferred = match local
        .init
        .as_ref()
        .map(|init| init.expr.as_ref())
      {
        Some(Expr::Macro(expr))
          if expr.mac.path.is_ident("format") =>
        {
          Kind::String
        }
        Some(Expr::Closure(_)) => Kind::Callback,
        Some(expr)
          if matches!(
            self.get(expr),
            Kind::Temporary | Kind::Wrapper | Kind::Diagnostic
          ) =>
        {
          self.get(expr)
        }
        Some(expr) if self.command(expr) => Kind::Command,
        Some(Expr::Call(call))
          if expression_path(&call.func).is_some_and(
            |path| {
              matches!(
                path.as_str(),
                "String::new"
                  | "String::from"
                  | "String::with_capacity"
              )
            },
          ) =>
        {
          Kind::String
        }
        _ => Kind::Unknown,
      };
      self.bind(&local.pat, inferred);
    }
    visit::visit_local(self, local);
  }

  fn visit_expr_closure(
    &mut self,
    closure: &'ast syn::ExprClosure,
  ) {
    for pat in &closure.inputs {
      if let Pat::Type(typed) = pat {
        self.bind(
          &typed.pat,
          kind(&typed.ty, &Imports::default()),
        );
      } else {
        self.bind(pat, Kind::Unknown);
      }
    }
    visit::visit_expr_closure(self, closure);
  }

  fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {}
}
