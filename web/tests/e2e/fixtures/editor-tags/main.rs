//! The two tag scopes absent from seed-sprites. Used only in the E2E harness's private store.
use anyhow::{Result, anyhow, ensure};
use serde_json::json;
use sousarc_store::Batch;
use std::{env, path::Path};
use uuid::Uuid;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
  let [backend, owner, workshop, book]: [String; 4] =
    env::args().skip(1).collect::<Vec<_>>().try_into()
      .map_err(|_| anyhow!("expected backend and seeded owner, workshop and book keys"))?;
  let (owner, workshop, book) = (
    Uuid::parse_str(&owner)?,
    Uuid::parse_str(&workshop)?,
    Uuid::parse_str(&book)?,
  );
  // The harness sets cwd to its fresh config directory and supplies its private PG schema.
  let store = match backend.as_str() {
    "fjall" => sousarc_fjall::open(Path::new("data"))?,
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
  for (scope, title, id) in [
    ("workshop", "共有タグ", "workshop-tag"),
    ("global", "公開タグ", "shared"),
  ] {
    let key = Uuid::now_v7();
    let local = scope == "workshop";
    let ns = if local {
      owner.to_string()
    } else {
      "global".into()
    };
    let row = json!({
      "order": 10, "entry": {
        "key": key.to_string(), "id": id, "title": title, "kind": "tag",
        "scope": scope, "parent": null, "workshop": local.then(|| workshop.to_string()),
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
        format!("documents/assignment/{owner}/{key}/{book}"),
        Some(vec![]),
      ),
      (
        format!("documents/revision/{ns}"),
        Some(Uuid::now_v7().as_bytes().to_vec()),
      ),
    ]);
  }
  ensure!(
    store.commit(batch).await?,
    "tag fixture collided with existing data"
  );
  Ok(())
}
