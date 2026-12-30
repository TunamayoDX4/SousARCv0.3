use super::{
  imports::{Imports, scalar_type},
  rules::{expression_path, name, type_name},
};
use std::collections::{HashMap, HashSet};
use syn::{
  Expr, FnArg, Pat, Signature, Type,
  visit::{self, Visit},
};

#[derive(Clone, Copy, Eq, PartialEq)]
pub enum Kind {
  Scalar,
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
  patterns: HashSet<String>,
  imports: Imports,
}

impl Bindings {
  pub fn new(
    sig: &Signature,
    body: &syn::Block,
    imports: &Imports,
  ) -> Self {
    let mut bindings = Self {
      imports: imports.clone(),
      ..Self::default()
    };
    for arg in &sig.inputs {
      if let FnArg::Typed(arg) = arg {
        bindings.bind(&arg.pat, kind(&arg.ty, imports));
      }
    }
    bindings.visit_block(body);
    // 分解や match では元の数値型が引き継がれるとは限らない。
    for name in &bindings.patterns {
      if let Some(kind @ Kind::Scalar) =
        bindings.names.get_mut(name)
      {
        *kind = Kind::Unknown;
      }
    }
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
    } else {
      // 分解束縛や match の変数が外側の数値を隠している場合もある。
      self.visit_pat(pat);
    }
  }

  pub fn has_binding(&self, name: &str) -> bool {
    self.names.contains_key(name)
      || self.patterns.contains(name)
  }

  pub fn get(&self, expr: &Expr) -> Kind {
    match expr {
      Expr::Paren(x) => self.get(&x.expr),
      Expr::Group(x) => self.get(&x.expr),
      Expr::Lit(x)
        if matches!(
          x.lit,
          syn::Lit::Int(_)
            | syn::Lit::Float(_)
            | syn::Lit::Bool(_)
            | syn::Lit::Byte(_)
        ) =>
      {
        Kind::Scalar
      }
      Expr::MethodCall(call)
        if call.args.is_empty()
          && matches!(
            call.method.to_string().as_str(),
            "len"
              | "is_empty"
              | "count"
              | "success"
              | "is_ok"
              | "is_err"
              | "is_some"
              | "is_none"
              | "as_u16"
          ) =>
      {
        Kind::Scalar
      }
      Expr::MethodCall(call)
        if call.args.len() == 1
          && matches!(
            call.method.to_string().as_str(),
            "contains" | "starts_with" | "ends_with"
          ) =>
      {
        Kind::Scalar
      }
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
      Expr::Path(path) => {
        let raw = name(&path.path);
        if !self.has_binding(&raw)
          && self.imports.scalar(&self.imports.resolve(&raw))
        {
          return Kind::Scalar;
        }
        self.names.get(&raw).copied().unwrap_or(Kind::Unknown)
      }
      Expr::Call(call)
        if expression_path(&call.func).is_some_and(
          |path| {
            !self.has_binding(&path)
              && self.imports.scalar(&path)
          },
        ) =>
      {
        Kind::Scalar
      }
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
    _ if scalar_type(base) => Kind::Scalar,
    _ if imports.is_unit_enum(&name) => Kind::Scalar,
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
  fn visit_block(&mut self, block: &'ast syn::Block) {
    let Some(imports) = self.imports.block(block) else {
      visit::visit_block(self, block);
      return;
    };
    let previous =
      std::mem::replace(&mut self.imports, imports);
    visit::visit_block(self, block);
    self.imports = previous;
  }

  fn visit_local(&mut self, local: &'ast syn::Local) {
    if let Pat::Type(typed) = &local.pat {
      self.bind(&typed.pat, kind(&typed.ty, &self.imports));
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
            Kind::Temporary
              | Kind::Wrapper
              | Kind::Diagnostic
              | Kind::Scalar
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
    if let Some(init) = &local.init {
      visit::visit_local_init(self, init);
    }
  }

  fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
    self.patterns.insert(pat.ident.to_string());
    visit::visit_pat_ident(self, pat);
  }

  fn visit_expr_closure(
    &mut self,
    closure: &'ast syn::ExprClosure,
  ) {
    for pat in &closure.inputs {
      if let Pat::Type(typed) = pat {
        self.bind(&typed.pat, kind(&typed.ty, &self.imports));
      } else {
        self.bind(pat, Kind::Unknown);
      }
    }
    self.visit_expr(&closure.body);
  }

  fn visit_item_fn(&mut self, _: &'ast syn::ItemFn) {}
}
