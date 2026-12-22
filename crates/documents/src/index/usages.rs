//! Each (referenced document, consumer) pair has one posting in authored
//! order. A rename or removal of an export never changes its consumers.
use super::{
  Catalog, Document, Namespace, decode, encode, visit_index,
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use sousarc_ssdf::reference::{Reference, Target};
use sousarc_store::{Record, SharedStore};
use std::collections::BTreeMap;
use uuid::Uuid;

#[derive(Serialize, Deserialize)]
pub(crate) struct Occurrence {
  pub anchor: String,
  pub key: String,
  #[serde(default, skip_serializing_if = "std::ops::Not::not")]
  pub formula: bool,
  #[serde(flatten)]
  pub usage: Usage,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Usage {
  Import {
    export_id: String,
  },
  Retrieve {
    target_kind: String,
    target_key: String,
  },
}

// A compact locator for display. Keep the full selection (potentially
// 65,536 owners) and the range basis only in the original SSDF.
fn locator(target: &Target) -> (&'static str, &str) {
  match target {
    Target::Heading { key } => ("heading", key),
    Target::Section { key } => ("section", key),
    Target::Table { key } => ("table", key),
    Target::Cell { key, .. } => ("cell", key),
    Target::Blocks { keys, .. } => ("blocks", &keys[0]),
    Target::Row { keys, .. } => ("row", &keys[0]),
    Target::Rect { owners, .. } => ("rect", &owners[0].key),
    Target::Range { start, .. } => ("range", &start.key),
    Target::Result { output, .. } => ("result", output),
  }
}

pub(super) fn append_records(
  out: &mut Vec<Record>,
  namespace: Namespace,
  consumer: Uuid,
  body: &Document,
) -> Result<()> {
  let mut postings = BTreeMap::<String, Vec<Occurrence>>::new();
  let mut formulas = std::collections::HashSet::new();
  if body.schema_version() >= 15 {
    body.visit_formulas(|_, key| {
      formulas.insert(key);
    });
  }
  body.visit_references(|anchor, key, spec| {
    let (document, usage) = match spec {
      Reference::Import {
        document,
        export_id,
      } => (
        document,
        Usage::Import {
          export_id: export_id.clone(),
        },
      ),
      Reference::Retrieve {
        document, target, ..
      } => {
        let (kind, key) = locator(target);
        (
          document,
          Usage::Retrieve {
            target_kind: kind.into(),
            target_key: key.into(),
          },
        )
      }
      Reference::Index { .. } | Reference::Snippet(_) => return,
    };
    postings.entry(document.clone()).or_default().push(
      Occurrence {
        anchor,
        formula: formulas.contains(&key),
        key,
        usage,
      },
    );
  });
  for (document, occurrences) in postings {
    out.push((
      format!(
        "{}!usage/{document}/{consumer}",
        namespace.index()
      ),
      encode(&occurrences)?,
    ));
  }
  Ok(())
}

/// Stream in stable namespace and descending UUID order. Check the current
/// catalog before decoding or counting a posting, even on a warm index.
pub(crate) async fn visit(
  store: &SharedStore,
  owner: Uuid,
  catalog: &Catalog,
  document: Uuid,
  mut consume: impl FnMut(Uuid, &str, Vec<Occurrence>),
) -> Result<()> {
  for ns in [Namespace::Owner(owner), Namespace::Global] {
    let prefix = format!("{}!usage/{document}/", ns.index());
    visit_index(
      store,
      &prefix,
      |suffix, bytes| -> Result<()> {
        let key = Uuid::parse_str(suffix)
          .context("invalid usage posting")?;
        if let Some(row) = catalog.entry(key)
          && row.entry.key == suffix
          && row.namespace(owner) == ns
        {
          consume(key, &row.entry.title, decode(bytes)?);
        }
        Ok(())
      },
    )
    .await?;
  }
  Ok(())
}
