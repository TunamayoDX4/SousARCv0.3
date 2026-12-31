//! Reviewed operations, including non-diagnostic I/O. The key contains the
//! relative path, inline module/impl, full function signature, and the exact
//! call (or declaration). A different target, signature or expression needs
//! a separate review. No call is approved by substring or source line.
use quote::ToTokens;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, path::Path, sync::OnceLock};
use syn::Signature;

const APPROVED: &str = include_str!("approved.tsv");

fn expression(tokens: &impl ToTokens) -> String {
  let text = tokens.to_token_stream().to_string();
  if text.len() > 150 || text.contains(['\n', '\t', '\r']) {
    format!("sha256:{:x}", Sha256::digest(text.as_bytes()))
  } else {
    text
  }
}

fn key(
  source: &Path,
  module: &str,
  signature: Option<&Signature>,
  call: &impl ToTokens,
) -> Option<String> {
  let source = source.to_str()?;
  if source.contains(['\n', '\t', '\r'])
    || module.contains(['\n', '\t', '\r'])
  {
    return None;
  }
  let function =
    signature.map_or_else(|| "-".into(), expression);
  Some(format!(
    "{}\t{}\t{}\t{}",
    source.replace('\\', "/"),
    module,
    function,
    expression(call)
  ))
}

fn entries() -> &'static HashSet<&'static str> {
  static ENTRIES: OnceLock<HashSet<&str>> = OnceLock::new();
  ENTRIES.get_or_init(|| {
    APPROVED
      .lines()
      .filter_map(|line| {
        if line.starts_with('#') {
          return None;
        }
        let (purpose, entry) = line.split_once('\t')?;
        (!purpose.is_empty()).then_some(entry)
      })
      .collect()
  })
}

pub fn permits(
  source: &Path,
  module: &str,
  signature: Option<&Signature>,
  call: &impl ToTokens,
) -> bool {
  key(source, module, signature, call)
    .is_some_and(|k| entries().contains(k.as_str()))
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn approval_is_specific_to_the_call_and_typed_function() {
    let source = Path::new("writer.rs");
    let sig: Signature =
      syn::parse_quote!(fn write_row(row: ValidatedRow));
    let call: syn::Expr =
      syn::parse_quote!(file.write_all(row.bytes()));
    let entry = key(source, "inner", Some(&sig), &call);
    assert!(entry.is_some());
    assert!(
      key(Path::new("test.rs"), "inner", Some(&sig), &call)
        != entry
    );
    assert!(key(source, "other", Some(&sig), &call) != entry);
    let other: Signature =
      syn::parse_quote!(fn other(row: ValidatedRow));
    assert!(key(source, "inner", Some(&other), &call) != entry);
    let raw: Signature =
      syn::parse_quote!(fn write_row(row: String));
    assert!(key(source, "inner", Some(&raw), &call) != entry);
    let extra: syn::Expr =
      syn::parse_quote!(file.write_all(raw));
    assert!(key(source, "inner", Some(&sig), &extra) != entry);
  }

  #[test]
  fn table_has_no_duplicates_or_empty_purposes() {
    let rows = APPROVED.lines().filter(|l| !l.starts_with('#'));
    for line in rows.clone() {
      let parts: Vec<_> = line.split('\t').collect();
      assert_eq!(parts.len(), 5);
      assert!(
        !parts[0].is_empty()
          && parts[1].ends_with(".rs")
          && !parts[4].is_empty()
      );
    }
    assert_eq!(entries().len(), rows.count());
  }
}
