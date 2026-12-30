#[path = "approval.rs"]
mod approval;
#[path = "bindings.rs"]
mod bindings;
#[path = "rules.rs"]
mod rules;

use super::{Violation, at};
use bindings::{Bindings, Imports, Kind};
use proc_macro2::{Span, TokenStream, TokenTree};
use quote::ToTokens;
use rules::*;
use std::path::Path;
use syn::{
  Expr, FnArg, Macro, Meta, Path as SynPath, Signature, Token,
  Type, Visibility,
  parse::Parser,
  punctuated::Punctuated,
  spanned::Spanned,
  visit::{self, Visit},
};

pub fn check(
  root: &Path,
  path: &Path,
  file: &syn::File,
  violations: &mut Vec<Violation>,
) {
  let mut imports = Imports::default();
  imports.visit_file(file);
  let mut guard = Guard {
    root,
    path,
    violations,
    imports,
    bindings: Bindings::default(),
    wrapper_impl: false,
    module: Vec::new(),
    signature: None,
  };
  guard.visit_file(file);
}

struct Guard<'a> {
  root: &'a Path,
  path: &'a Path,
  violations: &'a mut Vec<Violation>,
  imports: Imports,
  bindings: Bindings,
  wrapper_impl: bool,
  module: Vec<String>,
  signature: Option<Signature>,
}

impl Guard<'_> {
  fn reject(&mut self, span: Span, reason: &'static str) {
    self.violations.push(at(self.path, span, reason));
  }

  fn resolve(&self, path: &SynPath) -> String {
    self.imports.resolve(&name(path))
  }

  fn approved(
    &self,
    reason: &str,
    call: &impl ToTokens,
  ) -> bool {
    matches!(reason, OUTPUT | WRITE)
      && self.signature.as_ref().is_some_and(|sig| {
        approval::permits(
          self.path,
          &self.module.join("::"),
          sig,
          call,
        )
      })
  }

  fn function(
    &mut self,
    sig: &Signature,
    block: &syn::Block,
    public: bool,
  ) {
    let previous = self.signature.replace(sig.clone());
    let bindings = std::mem::replace(
      &mut self.bindings,
      Bindings::new(sig, block, &self.imports),
    );
    if sig.ident == "main"
      && matches!(&sig.output, syn::ReturnType::Type(_, ty)
      if type_name(ty).is_some_and(|name| leaf(&name) == "Result"))
    {
      self.reject(sig.ident.span(), CLI);
    }
    if public
      && (self.wrapper_impl
        || sig.ident == "emit"
        || sig.ident == "emit_diagnostic")
    {
      self.signature(sig);
    }
    self.visit_signature(sig);
    self.visit_block(block);
    self.signature = previous;
    self.bindings = bindings;
  }

  fn signature(&mut self, sig: &Signature) {
    let expected = match sig.ident.to_string().as_str() {
      "emit" => Some("LogWrapper"),
      "emit_diagnostic" => Some("LogWrapperDiagnostic"),
      _ => None,
    };
    if let Some(expected) = expected {
      let mut args =
        sig.inputs.iter().filter_map(|arg| match arg {
          FnArg::Typed(arg) => Some(&arg.ty),
          _ => None,
        });
      if !matches!(args.next().map(Box::as_ref), Some(Type::Path(ty)) if leaf(&self.resolve(&ty.path)) == expected)
        || args.next().is_some()
        || !sig.generics.params.is_empty()
      {
        self.reject(sig.ident.span(), API);
      }
      return;
    }
    if !sig.generics.params.is_empty()
      || sig.inputs.iter().any(|arg| {
        let FnArg::Typed(arg) = arg else { return false };
        let Type::Path(ty) = arg.ty.as_ref() else {
          return true;
        };
        let name = self.resolve(&ty.path);
        ty.path
          .segments
          .iter()
          .any(|part| !part.arguments.is_empty())
          || matches!(
            leaf(&name),
            "str"
              | "String"
              | "Value"
              | "Error"
              | "Arguments"
              | "Uuid"
              | "UUID"
              | "Vec"
              | "HashMap"
              | "BTreeMap"
              | "Map"
              | "Serialize"
              | "Display"
              | "Debug"
              | "u8"
              | "u16"
              | "u32"
              | "u64"
              | "u128"
              | "usize"
              | "i8"
              | "i16"
              | "i32"
              | "i64"
              | "i128"
              | "isize"
          )
      })
    {
      self.reject(sig.ident.span(), API);
    }
  }

  fn check_attribute(&mut self, meta: &Meta) {
    let path = if meta.path().is_ident("doc") {
      "doc".to_owned()
    } else {
      self.resolve(meta.path())
    };
    if leaf(&path) == "instrument" {
      if name(meta.path()) != "tracing::instrument"
        || !instrument(meta)
      {
        self.reject(meta.span(), INSTRUMENT);
      }
    } else if path == "path" && !self.module_source(meta) {
      self.reject(meta.span(), GENERATION);
    } else if !attribute(&path) {
      self
        .reject(meta.span(), sink(&path).unwrap_or(ATTRIBUTE));
    } else if let Meta::List(list) = meta {
      match path.as_str() {
        "cfg_attr" => match list.parse_args_with(
          Punctuated::<Meta, Token![,]>::parse_terminated,
        ) {
          Ok(items) => {
            for attr in items.iter().skip(1) {
              self.check_attribute(attr);
            }
          }
          Err(_) => self.reject(list.span(), ATTRIBUTE),
        },
        "derive" => match list.parse_args_with(
          Punctuated::<SynPath, Token![,]>::parse_terminated,
        ) {
          Ok(items) => {
            for item in items {
              if !derive(&self.resolve(&item))
                && !derive(&name(&item))
              {
                self.reject(item.span(), GENERATION);
              }
            }
          }
          Err(_) => self.reject(list.span(), GENERATION),
        },
        "allow" | "expect"
          if list
            .tokens
            .to_string()
            .contains("disallowed_")
            || list
              .tokens
              .to_string()
              .contains("clippy :: all") =>
        {
          self.reject(list.span(), ATTRIBUTE);
        }
        _ => {}
      }
    }
  }

  fn module_source(&self, meta: &Meta) -> bool {
    let Meta::NameValue(nv) = meta else {
      return false;
    };
    let Expr::Lit(literal) = &nv.value else {
      return false;
    };
    let syn::Lit::Str(file) = &literal.lit else {
      return false;
    };
    let path =
      self.root.join(self.path).with_file_name(file.value());
    let Ok(path) = path.canonicalize() else {
      return false;
    };
    let Ok(root) = self.root.canonicalize() else {
      return false;
    };
    let Ok(relative) = path.strip_prefix(root) else {
      return false;
    };
    relative.extension().is_some_and(|ext| ext == "rs")
      && relative
        .components()
        .all(|part| !super::ignored_dir(part.as_os_str()))
  }

  fn check_call(
    &mut self,
    path: &str,
    args: &Punctuated<Expr, Token![,]>,
    span: Span,
    call: &impl ToTokens,
  ) {
    let method = leaf(path);
    if matches!(
      method,
      "emit"
        | "emit_diagnostic"
        | "log_event"
        | "report"
        | "warn"
    ) {
      let expected = match method {
        "emit" | "log_event" => Kind::Wrapper,
        _ => Kind::Diagnostic,
      };
      if args.len() != 1
        || matches!(args[0], Expr::Reference(_))
        || self.bindings.get(&args[0]) != expected
        || (path.contains("::")
          && !path.starts_with("sousarc_logging::"))
      {
        self.reject(span, EMIT);
      }
    } else if method == "parse"
      && args.is_empty()
      && path.contains("::")
    {
      self.reject(span, CLI);
    } else if matches!(path, "fs::write" | "std::fs::write")
      && args.first().is_some_and(rust_destination)
      && self.bindings.get(&args[0]) != Kind::Temporary
    {
      self.reject(span, GENERATION);
    } else if matches!(path, "fs::write" | "std::fs::write")
      && args.first().is_some_and(|arg| {
        self.bindings.get(arg) == Kind::Temporary
      })
    {
      // 試験用の一時ディレクトリ内の固定相対パスだけを認める。
    } else if let Some(reason) = sink(path)
      && !self.approved(reason, call)
    {
      self.reject(span, reason);
    }
  }

  fn check_macro(&mut self, mac: &Macro) {
    let path = self.resolve(&mac.path);
    let parsed =
      Punctuated::<Expr, Token![,]>::parse_terminated
        .parse2(mac.tokens.clone());
    if let Some(reason) = macro_rule(&path) {
      let internal = reason == WRITE
        && parsed.as_ref().is_ok_and(|args| {
          args.first().is_some_and(|arg| {
            matches!(
              self.bindings.get(arg),
              Kind::String | Kind::Formatter
            )
          })
        });
      if !internal && !self.approved(reason, mac) {
        self.reject(mac.path.span(), reason);
      }
    }
    if let Ok(args) = parsed {
      if matches!(
        leaf(&path),
        "assert"
          | "assert_eq"
          | "assert_ne"
          | "panic"
          | "unreachable"
          | "debug_assert"
          | "debug_assert_eq"
          | "debug_assert_ne"
          | "expect"
      ) && args.iter().any(replays_output)
      {
        self.reject(mac.path.span(), ASSERTION);
      }
      for arg in &args {
        self.visit_expr(arg);
      }
    } else {
      // json!、select!、macro_rules! 等は一般の式列としては解析できない。
      self.tokens(mac.tokens.clone());
    }
  }

  fn tokens(&mut self, tokens: TokenStream) {
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
      match token {
        TokenTree::Group(group) => self.tokens(group.stream()),
        TokenTree::Ident(id) => {
          let name = self
            .imports
            .resolve(id.to_string().trim_start_matches("r#"));
          if matches!(tokens.peek(), Some(TokenTree::Punct(p)) if p.as_char() == '!')
          {
            tokens.next();
            if !matches!(
              tokens.peek(),
              Some(TokenTree::Group(_))
            ) {
              continue;
            }
            if let Some(reason) = macro_rule(&name) {
              self.reject(id.span(), reason);
            }
          } else if matches!(tokens.peek(), Some(TokenTree::Group(g)) if g.delimiter() == proc_macro2::Delimiter::Parenthesis)
            && let Some(reason) = sink(&name)
          {
            self.reject(id.span(), reason);
          }
        }
        _ => {}
      }
    }
  }
}

fn instrument(meta: &Meta) -> bool {
  let Meta::List(list) = meta else { return false };
  let Ok(items) = list.parse_args_with(
    Punctuated::<Meta, Token![,]>::parse_terminated,
  ) else {
    return false;
  };
  items.len() == 2 && items.iter().any(|item| matches!(item, Meta::Path(path) if path.is_ident("skip_all")))
    && items.iter().any(|item| matches!(item, Meta::NameValue(nv)
      if nv.path.is_ident("target") && matches!(&nv.value, Expr::Lit(lit)
        if matches!(&lit.lit, syn::Lit::Str(value) if value.value() == "sousarc::scope"))))
}

fn replays_output(expr: &Expr) -> bool {
  expr
    .to_token_stream()
    .into_iter()
    .any(|token| match token {
      TokenTree::Ident(id) => matches!(
        id.to_string().as_str(),
        "stdout"
          | "stderr"
          | "backtrace"
          | "output"
          | "error"
          | "err"
      ),
      TokenTree::Literal(lit) => {
        ["{stdout", "{stderr", "{error", "{err", "{output"]
          .iter()
          .any(|key| lit.to_string().contains(key))
      }
      _ => false,
    })
}

impl<'ast> Visit<'ast> for Guard<'_> {
  fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
    self.module.push(item.ident.to_string());
    visit::visit_item_mod(self, item);
    self.module.pop();
  }

  fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
    for attr in &item.attrs {
      self.visit_attribute(attr);
    }
    self.function(
      &item.sig,
      &item.block,
      matches!(item.vis, Visibility::Public(_)),
    );
  }

  fn visit_impl_item_fn(
    &mut self,
    item: &'ast syn::ImplItemFn,
  ) {
    for attr in &item.attrs {
      self.visit_attribute(attr);
    }
    self.function(
      &item.sig,
      &item.block,
      matches!(item.vis, Visibility::Public(_)),
    );
  }

  fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
    self
      .module
      .push(item.self_ty.to_token_stream().to_string());
    let previous = self.wrapper_impl;
    self.wrapper_impl = type_name(&item.self_ty)
      .is_some_and(|ty| wrapper(leaf(&ty)));
    if self.wrapper_impl
      && let Some((_, trait_path, _)) = &item.trait_
      && matches!(
        leaf(&name(trait_path)),
        "From"
          | "TryFrom"
          | "Deserialize"
          | "Deref"
          | "DerefMut"
      )
    {
      self.reject(trait_path.span(), API);
    }
    visit::visit_item_impl(self, item);
    self.wrapper_impl = previous;
    self.module.pop();
  }

  fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
    if wrapper(&item.ident.to_string())
      && item.fields.iter().any(|field| {
        !matches!(field.vis, Visibility::Inherited)
      })
    {
      self.reject(item.ident.span(), API);
    }
    if wrapper(&item.ident.to_string()) {
      for attr in &item.attrs {
        if attr
          .meta
          .to_token_stream()
          .to_string()
          .contains("Deserialize")
        {
          self.reject(attr.span(), API);
        }
      }
    }
    visit::visit_item_struct(self, item);
  }

  fn visit_attribute(&mut self, attr: &'ast syn::Attribute) {
    self.check_attribute(&attr.meta);
    if let Meta::List(list) = &attr.meta {
      self.tokens(list.tokens.clone());
    }
    visit::visit_attribute(self, attr);
  }

  fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
    if !matches!(item.vis, Visibility::Inherited) {
      self.visit_use_tree(&item.tree);
    }
    for attr in &item.attrs {
      self.visit_attribute(attr);
    }
  }

  fn visit_use_name(&mut self, item: &'ast syn::UseName) {
    let name = self.imports.resolve(&item.ident.to_string());
    if let Some(reason) = sink(&name) {
      self.reject(item.span(), reason);
    }
  }

  fn visit_use_rename(&mut self, item: &'ast syn::UseRename) {
    let name = self.imports.resolve(&item.rename.to_string());
    if let Some(reason) = sink(&name) {
      self.reject(item.span(), reason);
    }
  }

  fn visit_use_glob(&mut self, item: &'ast syn::UseGlob) {
    self.reject(item.span(), GENERATION);
  }

  fn visit_macro(&mut self, mac: &'ast Macro) {
    self.check_macro(mac);
  }

  fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
    if let Some(path) = expression_path(&call.func)
      && self.bindings.get(&call.func) != Kind::Callback
    {
      let path = self.imports.resolve(&path);
      self.check_call(
        &path,
        &call.args,
        call.func.span(),
        call,
      );
    } else {
      self.visit_expr(&call.func);
    }
    for attr in &call.attrs {
      self.visit_attribute(attr);
    }
    for arg in &call.args {
      self.visit_expr(arg);
    }
  }

  fn visit_expr_method_call(
    &mut self,
    call: &'ast syn::ExprMethodCall,
  ) {
    let method = call.method.to_string();
    match method.as_str() {
      "print" => self.reject(call.method.span(), CLI),
      "init" | "record" if call.receiver.to_token_stream().to_string().contains("tracing") => self.reject(call.method.span(), TRACING),
      "stdout" | "stderr" if call.args.len() == 1 && call.args.first().is_some_and(|arg| {
        matches!(arg, Expr::Call(expr) if expression_path(&expr.func).is_some_and(|name| {
          matches!(name.as_str(), "Stdio::null" | "Stdio::piped" | "std::process::Stdio::null" | "std::process::Stdio::piped")
        }))
      }) => {}
      "write" if matches!(call.args.first(), Some(Expr::Lit(lit)) if matches!(lit.lit, syn::Lit::Bool(_))) => {}
      "write_str" | "write_fmt" | "write_char" if matches!(self.bindings.get(&call.receiver), Kind::Formatter | Kind::String) => {}
      "spawn" if call.args.is_empty() && !closed_streams(&call.receiver) => self.reject(call.method.span(), PROCESS),
      "status" if self.bindings.command(&call.receiver) && !closed_streams(&call.receiver) => self.reject(call.method.span(), PROCESS),
      "emit" if call.args.len() > 1 && matches!(call.receiver.as_ref(), Expr::Path(p) if p.path.is_ident("self")) => {}
      "with_default" if call.args.len() == 2 && !matches!(call.args[1], Expr::Closure(_)) => {}
      "warn" | "report" if call.args.len() != 1 => {}
      _ => self.check_call(&method, &call.args, call.method.span(), call),
    }
    visit::visit_expr_method_call(self, call);
  }

  fn visit_expr_path(&mut self, expr: &'ast syn::ExprPath) {
    let path = self.resolve(&expr.path);
    if path.contains("::")
      && let Some(reason) = sink(&path)
    {
      self.reject(expr.span(), reason);
    }
    visit::visit_expr_path(self, expr);
  }

  fn visit_expr_struct(&mut self, expr: &'ast syn::ExprStruct) {
    if wrapper(leaf(&self.resolve(&expr.path))) {
      self.reject(expr.span(), API);
    }
    visit::visit_expr_struct(self, expr);
  }
}

fn rust_destination(expr: &Expr) -> bool {
  match expr {
    Expr::Lit(literal) => {
      matches!(&literal.lit, syn::Lit::Str(value) if value.value().ends_with(".rs"))
    }
    Expr::Reference(reference) => {
      rust_destination(&reference.expr)
    }
    Expr::MethodCall(call) if call.method == "join" => {
      call.args.first().is_some_and(rust_destination)
    }
    _ => false,
  }
}

fn closed_streams(receiver: &Expr) -> bool {
  let mut stdout = false;
  let mut stderr = false;
  let mut expr = receiver;
  while let Expr::MethodCall(call) = expr {
    if matches!(call.args.first(), Some(Expr::Call(arg)) if expression_path(&arg.func)
      .is_some_and(|name| matches!(name.as_str(), "Stdio::null" | "Stdio::piped" | "std::process::Stdio::null" | "std::process::Stdio::piped")))
    {
      stdout |= call.method == "stdout";
      stderr |= call.method == "stderr";
    }
    expr = &call.receiver;
  }
  stdout && stderr
}
