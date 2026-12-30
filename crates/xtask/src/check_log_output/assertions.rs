use super::{
  bindings::{Bindings, Kind},
  imports::{Imports, scalar_type},
  rules::name,
};
use syn::{Expr, Lit, Token, punctuated::Punctuated};

pub fn is_assertion(name: &str) -> bool {
  matches!(
    name,
    "assert"
      | "assert_eq"
      | "assert_ne"
      | "debug_assert"
      | "debug_assert_eq"
      | "debug_assert_ne"
      | "panic"
      | "unreachable"
      | "todo"
      | "unimplemented"
      | "expect"
  )
}

/// 比較マクロは失敗時に両辺を Debug 表示する。式の真偽だけを
/// 検査する assert! ではメッセージの捕捉引数だけが出力対象になる。
pub fn replays(
  name: &str,
  args: &Punctuated<Expr, Token![,]>,
  bindings: &Bindings,
  imports: &Imports,
) -> bool {
  if !is_assertion(name) {
    return false;
  }
  let operands = match name {
    "assert" | "debug_assert" => 1,
    "assert_eq" | "assert_ne" | "debug_assert_eq"
    | "debug_assert_ne" => 2,
    _ => 0,
  };
  if args.len() < operands || args.len() > operands + 1 {
    return true;
  }
  if let Some(message) = args.get(operands)
    && !matches!(message, Expr::Lit(lit) if matches!(&lit.lit, Lit::Str(text)
      if !text.value().contains(['{', '}'])))
  {
    return true;
  }
  operands == 2
    && !comparison(&args[0], &args[1], bindings, imports)
}

fn comparison(
  left: &Expr,
  right: &Expr,
  bindings: &Bindings,
  imports: &Imports,
) -> bool {
  if fixed(left, bindings, imports)
    && fixed(right, bindings, imports)
  {
    return true;
  }
  // ハンドラの状態コードと、検査対象の列挙値を明示する比較を保つ。
  // JSON の添字、文字列、未検証の構造体全体はここに含めない。
  for (actual, expected) in [(left, right), (right, left)] {
    if matches!(actual, Expr::MethodCall(call) if call.method == "status" && call.args.is_empty())
      && matches!(expected, Expr::Lit(lit) if matches!(lit.lit, Lit::Int(_)))
    {
      return true;
    }
    let Expr::Path(path) = expected else { continue };
    let path = imports.resolve(&name(&path.path));
    let Some((ty, variant)) = path.rsplit_once("::") else {
      continue;
    };
    if !variant.starts_with(char::is_uppercase)
      || bindings.get(actual) == Kind::String
    {
      continue;
    }
    if matches!(
      ty,
      "StatusCode"
        | "http::StatusCode"
        | "axum::http::StatusCode"
        | "reqwest::StatusCode"
    ) && (matches!(actual, Expr::MethodCall(call) if call.method == "status" && call.args.is_empty())
      || matches!(actual, Expr::Field(field) if matches!(&field.member, syn::Member::Unnamed(index) if index.index == 0)
          && matches!(field.base.as_ref(), Expr::Await(_))))
    {
      return true;
    }
    if imports.is_unit_enum(ty)
      && matches!(actual, Expr::Field(_))
    {
      return true;
    }
  }
  false
}

fn fixed(
  expr: &Expr,
  bindings: &Bindings,
  imports: &Imports,
) -> bool {
  if bindings.get(expr) == Kind::Scalar {
    return true;
  }
  match expr {
    Expr::Paren(x) => fixed(&x.expr, bindings, imports),
    Expr::Group(x) => fixed(&x.expr, bindings, imports),
    Expr::Reference(x) => fixed(&x.expr, bindings, imports),
    Expr::Unary(x) => fixed(&x.expr, bindings, imports),
    Expr::Cast(x) => scalar_type(&x.ty),
    Expr::Binary(x) => {
      matches!(
        x.op,
        syn::BinOp::Eq(_)
          | syn::BinOp::Ne(_)
          | syn::BinOp::Lt(_)
          | syn::BinOp::Le(_)
          | syn::BinOp::Ge(_)
          | syn::BinOp::Gt(_)
      ) || fixed(&x.left, bindings, imports)
        && fixed(&x.right, bindings, imports)
    }
    Expr::Tuple(x) => {
      x.elems.iter().all(|e| fixed(e, bindings, imports))
    }
    Expr::Array(x) => {
      x.elems.iter().all(|e| fixed(e, bindings, imports))
    }
    Expr::Path(x) => {
      let raw = name(&x.path);
      !bindings.has_binding(&raw)
        && imports.scalar(&imports.resolve(&raw))
    }
    Expr::Call(x)
      if matches!(x.func.as_ref(), Expr::Path(p)
      if matches!(name(&p.path).as_str(), "Some" | "Err" | "Ok")
        && !bindings.has_binding(&name(&p.path))
        && imports.resolve(&name(&p.path)) == name(&p.path)) =>
    {
      x.args.iter().all(|e| fixed(e, bindings, imports))
    }
    Expr::MethodCall(x)
      if x.method == "code" && x.args.is_empty() =>
    {
      matches!(x.receiver.as_ref(), Expr::Field(field) if matches!(&field.member, syn::Member::Named(n) if n == "status"))
    }
    _ => false,
  }
}
