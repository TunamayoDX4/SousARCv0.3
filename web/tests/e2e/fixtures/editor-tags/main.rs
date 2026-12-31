//! E2E専用のストアにサンプルで不足するTagと並べ替え用の兄弟を追加する。
use anyhow::{Result, anyhow, ensure};
use serde_json::json;
use sousarc_store::Batch;
use std::{env, path::Path, process::ExitCode};
use uuid::Uuid;

fn main() -> ExitCode {
  // The harness reports the failed stage and does not forward this child's diagnostics.
  std::panic::set_hook(Box::new(|_| {}));
  let result = tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .map_err(anyhow::Error::from)
    .and_then(|runtime| runtime.block_on(seed()));
  if result.is_ok() {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}

async fn seed() -> Result<()> {
  let mut args: Vec<_> = env::args().skip(1).collect();
  let tree_order =
    args.last().is_some_and(|arg| arg == "--tree-order");
  if tree_order {
    args.pop();
  }
  let [backend, owner, workshop, book]: [String; 4] =
    args.try_into()
      .map_err(|_| anyhow!("expected backend and seeded owner, workshop and book keys"))?;
  let (owner, workshop, book) = (
    Uuid::parse_str(&owner)?,
    Uuid::parse_str(&workshop)?,
    Uuid::parse_str(&book)?,
  );
  // The harness sets cwd to its isolated deployment root and supplies its private PG schema.
  let store = match backend.as_str() {
    "fjall" => sousarc_fjall::open(Path::new(
      "var/lib/sousarc/authority/db",
    ))?,
    "postgresql" => {
      sousarc_postgres::open(&env::var("SOUSARC_QA_URL")?)
        .await?
    }
    _ => anyhow::bail!("unexpected E2E backend"),
  };
  let mut batch = Batch::default();
  for (kind, key) in [("workshop", workshop), ("entry", book)] {
    let path =
      format!("documents/catalog/{owner}/{kind}/{key}");
    let bytes = store
      .get(&path)
      .await?
      .ok_or_else(|| anyhow!("missing seeded {kind}"))?;
    batch.checks.push((path, Some(bytes)));
  }
  let mut entries = vec![
    ("tag", Some("workshop"), "共有タグ", "workshop-tag"),
    ("tag", Some("global"), "公開タグ", "shared"),
  ];
  if tree_order {
    entries.extend([
      ("book", None, "資料集", "reference"),
      ("tag", Some("book"), "資料タグ", "reference-tag"),
      ("tag", Some("workshop"), "索引タグ", "index-tag"),
    ]);
  }
  for (index, (kind, scope, title, id)) in
    entries.into_iter().enumerate()
  {
    let key = Uuid::now_v7();
    let local = scope != Some("global");
    let ns = if local {
      owner.to_string()
    } else {
      "global".into()
    };
    let row = json!({
      "order": 10 + index, "entry": {
        "key": key.to_string(), "id": id, "title": title, "kind": kind,
        "scope": scope, "parent": (scope == Some("book")).then_some(book), "workshop": local.then(|| workshop.to_string()),
      }
    });
    let entry = format!("documents/catalog/{ns}/entry/{key}");
    let claim = format!("documents/key/{key}");
    batch
      .checks
      .extend([(entry.clone(), None), (claim.clone(), None)]);
    batch.writes.extend([
      (entry, Some(rmp_serde::to_vec_named(&row)?)),
      (
        claim,
        Some(if local {
          owner.as_bytes().to_vec()
        } else {
          b"global".to_vec()
        }),
      ),
      (
        format!("documents/revision/{ns}"),
        Some(Uuid::now_v7().as_bytes().to_vec()),
      ),
    ]);
    if kind == "tag" {
      batch.writes.push((
        format!("documents/assignment/{owner}/{key}/{book}"),
        Some(vec![]),
      ));
    }
    if tree_order {
      // 文化の枝を移すと、根と子のBook Local Tagだけが範囲外になる。
      let life = "01a1cdde-1b0b-7b0c-a925-b85f03a58d77";
      let culture = "01a1cdde-1b0b-7178-8bcc-2d8234bf97f2";
      let money = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
      let pages: &[&str] = match id {
        "workshop-tag" => &[life, culture],
        "reference-tag" => &[culture, money],
        "shared" => &[money],
        _ => &[],
      };
      for page in pages {
        batch.writes.push((
          format!("documents/assignment/{owner}/{key}/{page}"),
          Some(vec![]),
        ));
      }
    }
  }
  ensure!(
    store.commit(batch).await?,
    "tag fixture collided with existing data"
  );
  Ok(())
}
