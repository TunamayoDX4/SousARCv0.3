//! K00 がレビューする物理出力の許可表。移行中は空のまま検査する。
//! 実行対象はリポジトリ内のファイル、モジュールはその中のインライン mod と impl。
//! 同じ関数内で書き込みを増やしても、承認済みの呼び出し以外は拒否する。

use quote::ToTokens;
use std::path::Path;
use syn::{FnArg, Signature, Type};

struct Approval {
  source: &'static str,
  module: &'static str,
  function: &'static str,
  purpose: &'static str,
  input: &'static str,
  call: &'static str,
}

const APPROVED: &[Approval] = &[];

pub fn permits(
  source: &Path,
  module: &str,
  signature: &Signature,
  call: &impl ToTokens,
) -> bool {
  APPROVED
    .iter()
    .any(|entry| entry.matches(source, module, signature, call))
}

impl Approval {
  fn matches(
    &self,
    source: &Path,
    module: &str,
    signature: &Signature,
    call: &impl ToTokens,
  ) -> bool {
    let entry = self;
    source == Path::new(entry.source)
      && module == entry.module
      && signature.ident == entry.function
      && !entry.purpose.is_empty()
      && signature.generics.params.is_empty()
      && signature.inputs.iter().any(|arg| {
        matches!(arg, FnArg::Typed(arg) if matches!(&*arg.ty, Type::Path(ty)
          if ty.qself.is_none() && super::rules::name(&ty.path) == entry.input))
      })
      && call.to_token_stream().to_string() == entry.call
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn approval_is_specific_to_the_call_and_typed_function() {
    let entry = Approval {
      source: "writer.rs",
      module: "inner",
      function: "write_row",
      purpose: "jsonl",
      input: "ValidatedRow",
      call: "file . write_all (row . bytes ())",
    };
    let source = Path::new("writer.rs");
    let sig: Signature =
      syn::parse_quote!(fn write_row(row: ValidatedRow));
    let call: syn::Expr =
      syn::parse_str("file.write_all(row.bytes())").unwrap();
    assert!(entry.matches(source, "inner", &sig, &call));
    assert!(!entry.matches(
      Path::new("test.rs"),
      "inner",
      &sig,
      &call
    ));
    assert!(!entry.matches(source, "other", &sig, &call));
    let other: Signature =
      syn::parse_quote!(fn other(row: ValidatedRow));
    assert!(!entry.matches(source, "inner", &other, &call));
    let raw: Signature =
      syn::parse_quote!(fn write_row(row: String));
    assert!(!entry.matches(source, "inner", &raw, &call));
    let extra: syn::Expr =
      syn::parse_str("file.write_all(raw)").unwrap();
    assert!(!entry.matches(source, "inner", &sig, &extra));
  }
}
