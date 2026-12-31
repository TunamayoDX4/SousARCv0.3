use anyhow::{Context, Result, ensure};
use sousarc_postgres::open;
use sousarc_startup::StartupError;
use sousarc_store::{
  Batch, Record, SharedStore, verify_contract,
  verify_queued_expiry,
};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use sqlx::{
  ConnectOptions, PgPool, postgres::PgConnectOptions,
};

#[tokio::test]
async fn invalid_connection_url_hides_details() {
  for (url, cause) in [
    (
      "https://example.test/private-value",
      "接続 URL のスキーム",
    ),
    (
      "postgres://example.test/sousarc?sslmode=private-value",
      "接続 URL を読み取れません",
    ),
  ] {
    let error = open(url)
      .await
      .err()
      .expect("invalid PostgreSQL connection URL");
    assert!(error.is::<StartupError>());
    assert_eq!(error.chain().count(), 1);
    let diagnostic = format!("{error:#}");
    assert!(diagnostic.contains(cause));
    assert!(!diagnostic.contains("private-value"));
    assert!(!diagnostic.contains(url));
  }
}

#[tokio::test]
#[ignore = "requires a disposable empty database in SOUSARC_TEST_POSTGRES_URL"]
async fn postgres_store_contract() -> Result<()> {
  let url = std::env::var("SOUSARC_TEST_POSTGRES_URL")?;
  let options = url
    .parse::<PgConnectOptions>()?
    .disable_statement_logging();
  let pool = PgPool::connect_with(options).await?;
  let uninitialized: bool = sqlx::query_scalar(
    "SELECT to_regclass('sousarc_store_format') IS NULL
        AND to_regclass('sousarc_store_records') IS NULL",
  )
  .fetch_one(&pool)
  .await?;
  ensure!(
    uninitialized,
    "use an uninitialized PostgreSQL test database"
  );

  let (first, second) =
    tokio::try_join!(open(&url), open(&url))?;
  verify_contract(first.clone()).await?;
  // writer が直列化ロックを取った後でも、テーブルのロック待ちで期限に達し得る。
  let mut blocker = pool.begin().await?;
  sqlx::query("LOCK TABLE sousarc_store_records IN SHARE MODE")
    .execute(&mut *blocker)
    .await?;
  verify_queued_expiry(first.clone(), async move {
    blocker.rollback().await?;
    Ok(())
  })
  .await?;
  verify_prefixes(&first).await?;
  verify_concurrent_commits(&first, &second).await?;

  verify_rollback(&first, &pool).await?;

  drop((first, second));
  let reopened = open(&url).await?;
  assert_eq!(reopened.get("gate").await?, Some(vec![7]));
  storage::verify(&url, &pool).await?;
  verify_format_version(&url, &pool).await?;
  Ok(())
}

#[path = "postgres/storage.rs"]
mod storage;

async fn verify_prefixes(store: &SharedStore) -> Result<()> {
  let mut records: Vec<Record> = [
    "q%_\\'\x02",
    "q%_\\'\0",
    "q%_\\'\x01",
    "q%_\\'\0青",
    "q%_\\'",
    "q%other",
    "é",
    "青",
    "a",
    "A",
    "",
    "\u{e000}",
    "\u{d7ff}",
    "\u{d7ff}\u{10ffff}",
    "\u{10ffff}",
    "\u{10ffff}\u{10ffff}",
  ]
  .map(|key| (key.to_owned(), vec![0x00, 0xff]))
  .into();
  assert!(
    store
      .commit(Batch {
        writes: records
          .iter()
          .map(|(key, value)| (
            key.clone(),
            Some(value.clone())
          ))
          .collect(),
        ..Batch::default()
      })
      .await?
  );
  assert_eq!(
    store.get("q%_\\'\0").await?,
    Some(vec![0x00, 0xff])
  );

  records.sort_unstable();
  for prefix in [
    "",
    "q%_\\'",
    "q%_\\'\0",
    "q%_\\'\x01",
    "\u{d7ff}",
    "\u{d7ff}\u{10ffff}",
    "\u{10ffff}",
    "absent",
  ] {
    let expected: Vec<_> = records
      .iter()
      .filter(|(key, _)| key.starts_with(prefix))
      .cloned()
      .collect();
    assert_eq!(store.scan(prefix).await?, expected);
  }
  Ok(())
}

async fn verify_concurrent_commits(
  first: &SharedStore,
  second: &SharedStore,
) -> Result<()> {
  let claim = |marker: &str| Batch {
    checks: vec![("gate".into(), None)],
    writes: vec![
      ("gate".into(), Some(vec![7])),
      (marker.into(), Some(vec![])),
    ],
  };
  let (left, right) = tokio::try_join!(
    first.commit(claim("marker/left")),
    second.commit(claim("marker/right"))
  )?;
  assert_ne!(left, right);
  let winner =
    if left { "marker/left" } else { "marker/right" };
  assert_eq!(
    second.scan("marker/").await?,
    [(winner.into(), vec![])]
  );
  Ok(())
}

async fn verify_rollback(
  store: &SharedStore,
  pool: &PgPool,
) -> Result<()> {
  sqlx::query(
    "ALTER TABLE sousarc_store_records ADD CHECK (key <> 'rejected')",
  )
  .execute(pool)
  .await?;
  let result = store
    .commit(Batch {
      writes: vec![
        ("gate".into(), None),
        ("rejected".into(), Some(vec![])),
      ],
      ..Batch::default()
    })
    .await;
  let error = result
    .expect_err("the second write violates the constraint");
  let sqlx::Error::Database(error) = error.downcast()? else {
    anyhow::bail!("expected a PostgreSQL constraint violation");
  };
  assert!(error.code().as_deref() == Some("23514"));
  assert_eq!(store.get("gate").await?, Some(vec![7]));
  Ok(())
}

async fn verify_format_version(
  url: &str,
  pool: &PgPool,
) -> Result<()> {
  sqlx::query("UPDATE sousarc_store_format SET version = 99")
    .execute(pool)
    .await?;
  let error = open(url)
    .await
    .err()
    .context("unsupported version opened")?;
  assert!(error.is::<StartupError>());
  assert!(
    error.to_string().contains(
      "対応していない SousARC の保存形式のバージョン"
    )
  );
  assert!(!format!("{error:#}").contains("99"));
  Ok(())
}
