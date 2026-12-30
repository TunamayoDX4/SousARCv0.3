use super::*;
use serde_json::json;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::path::Path;

fn args(mode: Mode) -> Args {
  Args {
    mode,
    max_bytes: 1024 * 1024,
    converter: Path::new(env!("CARGO_MANIFEST_DIR"))
      .join("../../scripts/upgrade-ssdf-v9.ts"),
  }
}

fn legacy(version: u8) -> Result<Vec<u8>> {
  let body = json!({
    "schema_version":version,
    "doc-root":{
      "type":"section", "anchor":"AAAAAAAAAAA",
      "heading":{"level":1,"title":"記録"},
      "children":[{
        "type":"table","anchor":"AAAAAAAAAAE","header_position":"none",
        "caption":"表題","children":[{
          "type":"table_row","key":"AAAAAAAAAAI",
          "children":[{
            "type":"table_cell","key":"AAAAAAAAAAM","colspan":2,
            "children":[{"type":"text","key":"AAAAAAAAAAQ","text":"内容"}]
          }]
        }]
      }]
    }
  });
  compressed(&body)
}

fn compressed(body: &Value) -> Result<Vec<u8>> {
  let bytes = rmp_serde::to_vec_named(body)?;
  Ok(zstd::bulk::compress(&bytes, 3)?)
}

const SAVED: &str = "documents/body/test/doc";
const DRAFT: &str = "documents/working-body/test/doc";

async fn write(
  db: &SharedStore,
  key: &str,
  value: Vec<u8>,
) -> Result<()> {
  assert!(
    db.commit(Batch {
      writes: vec![(key.into(), Some(value))],
      ..Batch::default()
    })
    .await?
  );
  Ok(())
}

#[tokio::test]
async fn convert_both_copies_once_and_keep_unrelated_records()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let db = sousarc_fjall::open(&dir.path().join("test-db"))?;
  write(&db, SAVED, legacy(4)?).await?;
  write(&db, DRAFT, legacy(8)?).await?;
  write(&db, "documents/receipt/test/id", vec![1, 2]).await?;
  let before = db.scan("documents/").await?;
  run(&db, args(Mode::Check)).await?;
  assert!(run(&db, args(Mode::Verify)).await.is_err());
  assert_eq!(db.scan("documents/").await?, before);
  run(&db, args(Mode::Apply)).await?;
  let after = db.scan("documents/").await?;
  assert_eq!(
    db.get("documents/receipt/test/id").await?,
    Some(vec![1, 2])
  );
  let saved = db.get(SAVED).await?.unwrap();
  assert_eq!(db.get(DRAFT).await?.unwrap(), saved);
  let doc = decode(&saved, 1024 * 1024)?;
  let table = &doc["doc-root"]["children"][0];
  assert_eq!(
    table["header"]["metadata"],
    json!({"key":"AAAAAAAAAAE","display_name":"表題"})
  );
  let cols = &table["body"]["rows"][0]["cols"];
  assert_eq!(cols[1], json!({"type":"dummy","count":1}));
  assert_eq!(cols[0]["children"][0]["key"], "AAAAAAAAAAQ");
  run(&db, args(Mode::Verify)).await?;
  run(&db, args(Mode::Apply)).await?;
  assert_eq!(db.scan("documents/").await?, after);
  Ok(())
}

#[tokio::test]
async fn preview_and_v9_through_v15_in_the_same_store()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let db = sousarc_fjall::open(&dir.path().join("test-db"))?;
  let cfg = args(Mode::Check);
  let original = decode(&legacy(8)?, cfg.max_bytes)?;
  let current =
    convert(&original, &cfg.converter, cfg.max_bytes).await?;
  let expected = pack_with_limit(&current, cfg.max_bytes)?;
  let mut preview = decode(&expected, cfg.max_bytes)?;
  let path = "/doc-root/children/0/body/rows/0/cols/0/children";
  let children = preview.pointer_mut(path).unwrap();
  assert_eq!(children[0]["type"], "text");
  *children = json!([{
    "type":"paragraph", "key":"AAAAAAAAAAU",
    "children":children.take()
  }]);
  let old = compressed(&preview)?;
  let functions = "documents/body/test/with-functions";
  let v10 = compressed(&serde_json::from_str(include_str!(
    "../../ssdf/tests/fixtures/functions.json"
  ))?)?;
  let references = "documents/body/test/with-references";
  let mut body = decode(&v10, cfg.max_bytes)?;
  body["schema_version"] = json!(11);
  body["doc-root"]["children"].as_array_mut().unwrap().push(json!({
    "type":"block_reference","key":"index00000A","ref":{"kind":"index"}
  }));
  let v11 = compressed(&body)?;
  let report = "documents/working-body/test/with-report";
  body["schema_version"] = json!(12);
  body["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
    [1]["formula"] =
    json!({"language_version":2,"source":"1 + 2"});
  let v12 = compressed(&body)?;
  let partial = "documents/body/test/with-inline";
  body["schema_version"] = json!(13);
  body["doc-root"]["children"].as_array_mut().unwrap().push(json!({
    "type":"paragraph","key":"partial000A","children":[{
      "type":"inline_reference","key":"partial001A","ref":{
        "kind":"import","document":"01900123-4567-7000-8000-000000000001",
        "export_id":"01900123-4567-7000-8000-000000000002"
      }
    }]
  }));
  let v13 = compressed(&body)?;
  let named = "documents/body/test/with-body-functions";
  body["schema_version"] = json!(14);
  body["doc-root"]["children"]
    .as_array_mut()
    .unwrap()
    .push(json!({
      "type":"block_function","key":"region0000A","outputs":[{
        "key":"output0000A","kind":"number","name":"得点",
        "formula":{"language_version":1,"source":"1+2"}
      }]
    }));
  let v14 = compressed(&body)?;
  let selected = "documents/body/test/with-formula-inputs";
  let v15 = compressed(&serde_json::from_str(include_str!(
    "../../ssdf/tests/fixtures/direct-inputs.json"
  ))?)?;
  write(&db, selected, v15.clone()).await?;
  write(&db, named, v14.clone()).await?;
  write(&db, partial, v13.clone()).await?;
  write(&db, report, v12.clone()).await?;
  write(&db, references, v11.clone()).await?;
  write(&db, functions, v10.clone()).await?;
  write(&db, SAVED, old.clone()).await?;
  write(&db, DRAFT, expected.clone()).await?;
  assert!(run(&db, args(Mode::Verify)).await.is_err());
  let plan = inspect(&db, &cfg).await?;
  assert_eq!(plan.versions.get(&9), Some(&2));
  assert_eq!(plan.versions.get(&10), Some(&1));
  assert_eq!(plan.versions.get(&11), Some(&1));
  assert_eq!(plan.versions.get(&12), Some(&1));
  assert_eq!(plan.versions.get(&13), Some(&1));
  assert_eq!(plan.versions.get(&14), Some(&1));
  assert_eq!(plan.versions.get(&15), Some(&1));
  assert_eq!(
    plan.batch.writes,
    [(SAVED.into(), Some(expected.clone()))]
  );
  assert_eq!(db.get(SAVED).await?, Some(old));
  run(&db, args(Mode::Apply)).await?;
  assert_eq!(db.get(functions).await?, Some(v10));
  assert_eq!(db.get(references).await?, Some(v11));
  assert_eq!(db.get(report).await?, Some(v12.clone()));
  assert_eq!(db.get(partial).await?, Some(v13));
  assert_eq!(db.get(named).await?, Some(v14));
  assert_eq!(db.get(selected).await?, Some(v15));
  for key in [SAVED, DRAFT] {
    assert_eq!(db.get(key).await?, Some(expected.clone()));
  }
  run(&db, args(Mode::Verify)).await?;
  assert!(inspect(&db, &cfg).await?.batch.writes.is_empty());

  body["schema_version"] = json!(16);
  write(&db, report, compressed(&body)?).await?;
  assert!(inspect(&db, &cfg).await.is_err());
  write(&db, report, v12).await?;

  // Don't treat an arbitrary failure to parse v9 as a preview document.
  let mut broken = decode(&expected, cfg.max_bytes)?;
  broken.pointer_mut(path).unwrap()[0]["type"] =
    json!("future");
  write(&db, DRAFT, compressed(&broken)?).await?;
  write(&db, SAVED, compressed(&preview)?).await?;
  let before = db.scan("documents/").await?;
  assert!(run(&db, args(Mode::Apply)).await.is_err());
  assert_eq!(db.scan("documents/").await?, before);
  Ok(())
}

#[tokio::test]
async fn errors_and_concurrent_changes_do_not_partially_upgrade()
-> Result<()> {
  let dir = tempfile::tempdir()?;
  let db = sousarc_fjall::open(&dir.path().join("test-db"))?;
  write(&db, SAVED, legacy(4)?).await?;
  write(&db, DRAFT, legacy(10)?).await?;
  let before = db.scan("documents/").await?;
  assert!(run(&db, args(Mode::Apply)).await.is_err());
  assert_eq!(db.scan("documents/").await?, before);
  assert!(decode(&legacy(4)?, 16).is_err());
  assert!(decode(&[0, 1], 1024).is_err());
  write(&db, DRAFT, legacy(8)?).await?;
  let plan = inspect(&db, &args(Mode::Apply)).await?;
  write(&db, DRAFT, legacy(7)?).await?;
  assert!(!db.commit(plan.batch).await?);
  assert_eq!(db.get(SAVED).await?, Some(legacy(4)?));
  assert_eq!(db.get(DRAFT).await?, Some(legacy(7)?));
  Ok(())
}

#[tokio::test]
async fn converter_rejects_noise_missing_modules_and_excess_output()
-> Result<()> {
  use std::fs;
  let dir = tempfile::tempdir()?;
  let script = dir.path().join("private-path.cjs");
  assert!(matches!(
    convert(&json!({}), &script, 512).await,
    Err(Failure::Converter)
  ));
  fs::write(
    &script,
    r#"process.stderr.write("PRIVATE");process.stdout.write("invalid")"#,
  )?;
  assert!(matches!(
    convert(&json!({}), &script, 512).await,
    Err(Failure::InvalidBody)
  ));
  // Write beyond the output bound without reading the input.
  fs::write(
    &script,
    r#"process.stdout.write("x".repeat(1024*1024));setInterval(()=>{},1000)"#,
  )?;
  let result = tokio::time::timeout(
    std::time::Duration::from_secs(10),
    convert(&json!({}), &script, 512),
  )
  .await?;
  assert!(matches!(result, Err(Failure::Converter)));
  assert!(matches!(
    convert(&json!("x".repeat(8000)), &script, 512).await,
    Err(Failure::Converter)
  ));
  Ok(())
}
