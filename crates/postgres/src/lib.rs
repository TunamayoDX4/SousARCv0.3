//! PostgreSQL で権威 DB の保存契約を実装する。
use anyhow::{Result, bail, ensure};
use async_trait::async_trait;
use sousarc_logging::{
  Code, Driver, Logger, Operation, Service, Stage,
  storage::{Open, Opened, Progress},
};
use sousarc_startup::{StartupError, io_cause};
use sousarc_store::{
  Batch, Record, SharedStore, Store, deadline_expired,
};
use sqlx::{
  ConnectOptions, Connection, PgPool, Postgres, Transaction,
  pool::PoolConnection,
  postgres::{PgConnectOptions, PgPoolOptions},
};
use std::{borrow::Cow, io, sync::Arc, time::Instant};

const FORMAT_VERSION: i32 = 1;
const CONNECT: &str = "PostgreSQL への接続";
const INITIALIZE: &str = "PostgreSQL の初期化";
const CHECK_CONNECTION: &str = "接続 URL の接続先、ネットワーク、PostgreSQL の稼働状態を確認してください。";
const URL_FORMAT: &str = "接続 URL の書式と接続オプションを確認してください。形式の例は postgres://db.example.test:5432/sousarc です。";
const STORE_LOCK: i64 = i64::from_be_bytes(*b"sousarc\0");
const GET: &str =
  "SELECT value FROM sousarc_store_records WHERE key = $1";

#[derive(Clone)]
struct PgStore {
  pool: PgPool,
}

/// UTF-8 の専用 DB を開き、保存テーブルの初期化と形式の版の確認を行う。
pub async fn open(url: &str) -> Result<SharedStore> {
  Ok(Arc::new(open_store(url).await?))
}

/// Authority's explicit logging entry point. The returned
/// handle closes the pool after all admitted work completes.
pub async fn open_observed(
  url: &str,
  logger: &Logger,
) -> Result<Opened> {
  ensure!(
    logger.service() == Service::Authority,
    "PostgreSQL requires Authority"
  );
  let open = Open::new(logger, Driver::Postgresql);
  let result = open.scope(open_store(url)).await;
  open.finish(result, |store| async move {
    Progress::current().stage(Stage::Close);
    store.pool.close().await;
    Ok(())
  })
}

async fn open_store(url: &str) -> Result<PgStore> {
  let pool = connect(url).await?;
  let store = PgStore { pool };
  if let Err(error) = initialize(&store).await {
    let error = initialization_failure(error);
    store.pool.close().await;
    return Err(error.into());
  }
  Ok(store)
}

/// 移行前の検査用。接続先が違っても未初期化の DB を変更しない。
pub async fn open_existing(url: &str) -> Result<SharedStore> {
  let pool = connect(url).await?;
  let version: i32 = sqlx::query_scalar(
    "SELECT version FROM sousarc_store_format WHERE singleton",
  )
  .fetch_one(&pool)
  .await
  .map_err(|error| sql_failure(INITIALIZE, &error))?;
  ensure!(
    version == FORMAT_VERSION,
    "unsupported store format"
  );
  Ok(Arc::new(PgStore { pool }))
}

async fn connect(url: &str) -> Result<PgPool> {
  let progress = Progress::current();
  // SQLx の PostgreSQL ドライバーは URL のスキームを検査しない。
  let scheme = url
    .trim_start()
    .split_once(':')
    .map(|(scheme, _)| scheme);
  if !scheme.is_some_and(|scheme| {
    scheme.eq_ignore_ascii_case("postgresql")
      || scheme.eq_ignore_ascii_case("postgres")
  }) {
    progress.failure(Code::ConfigInvalid);
    return Err(
      StartupError::new(
        CONNECT,
        "PostgreSQL の接続 URL のスキームが無効です。",
        URL_FORMAT,
      )
      .into(),
    );
  }
  let options = url
    .parse::<PgConnectOptions>()
    .map_err(|error| sql_failure(CONNECT, &error))?
    .disable_statement_logging();
  progress.stage(Stage::Open);
  PgPoolOptions::new()
    .after_connect(|_, _| {
      Box::pin(async {
        Progress::current().pool(Operation::Pool, None, None);
        Ok(())
      })
    })
    .connect_with(options)
    .await
    .map_err(|error| sql_failure(CONNECT, &error).into())
}

fn failure_code(error: &sqlx::Error) -> Code {
  match error {
    sqlx::Error::Configuration(_) => Code::ConfigInvalid,
    sqlx::Error::PoolTimedOut => Code::ConnectTimeout,
    sqlx::Error::Io(error) => match error.kind() {
      io::ErrorKind::TimedOut => Code::ConnectTimeout,
      io::ErrorKind::ConnectionRefused => Code::ConnectRefused,
      _ => Code::DbUnavailable,
    },
    sqlx::Error::Tls(_) => Code::TlsError,
    sqlx::Error::Database(error) => {
      match error.code().as_deref() {
        Some(code)
          if code.starts_with("28") || code == "42501" =>
        {
          Code::AuthRejected
        }
        Some("3D000" | "3F000") => Code::ConfigInvalid,
        Some("54000" | "54001" | "54011" | "54023") => {
          Code::DbLimit
        }
        _ => Code::DbUnavailable,
      }
    }
    _ => Code::DbUnavailable,
  }
}

fn record_failure(error: &sqlx::Error) {
  let progress = Progress::current();
  let code = failure_code(error);
  progress.failure(code);
  if code == Code::TlsError {
    progress.stage(Stage::Tls);
  }
}

fn sql_failure(
  stage: &'static str,
  error: &sqlx::Error,
) -> StartupError {
  record_failure(error);
  let (cause, repair) = match error {
    sqlx::Error::Configuration(_) => {
      ("PostgreSQL の接続 URL を読み取れません。", URL_FORMAT)
    }
    sqlx::Error::PoolTimedOut => (
      "制限時間内に PostgreSQL の接続を確保できません。",
      CHECK_CONNECTION,
    ),
    sqlx::Error::Io(error) => {
      let cause = match error.kind() {
        io::ErrorKind::TimedOut => {
          "PostgreSQL との通信がタイムアウトしました。"
        }
        io::ErrorKind::ConnectionRefused => {
          "PostgreSQL への接続が拒否されました。"
        }
        _ => "PostgreSQL との通信に失敗しました。",
      };
      return StartupError::new(
        stage,
        format!("{cause}{}", io_cause(error)),
        CHECK_CONNECTION,
      );
    }
    sqlx::Error::Tls(_) => (
      "PostgreSQL との TLS 接続を確立できません。",
      "サーバーの TLS 設定、接続先のホスト名、信頼済み証明書を確認してください。",
    ),
    sqlx::Error::Database(error) => {
      match error.code().as_deref() {
        Some("28P01") => (
          "PostgreSQL のパスワード認証に失敗しました。",
          "起動環境の接続 URL に指定したユーザーとパスワードを確認してください。",
        ),
        Some(code) if code.starts_with("28") => (
          "PostgreSQL が接続の認証を拒否しました。",
          "接続ユーザーと PostgreSQL 側のクライアント認証設定を確認してください。",
        ),
        Some("3D000") => (
          "PostgreSQL のデータベース名が無効です。",
          "接続 URL のデータベース名を確認し、利用するデータベースを作成してください。",
        ),
        Some("42501") => (
          "PostgreSQL の操作に必要な権限がありません。",
          "接続ユーザーに対象データベースへの接続と、SousARC のスキーマおよびテーブルの操作に必要な権限を付けてください。",
        ),
        Some("3F000") if stage == INITIALIZE => (
          "PostgreSQL の初期化に使用するスキーマが無効です。",
          "接続ユーザーの検索パスと、SousARC のテーブルを配置するスキーマを確認してください。",
        ),
        Some(
          "42P01" | "42703" | "42P07" | "42804" | "42809",
        ) if stage == INITIALIZE => {
          return format_failure(
            "SousARC の保存テーブルの構成を確認できません。",
          );
        }
        Some("53300" | "57P03") => (
          "PostgreSQL が現在の接続要求を受け付けられません。",
          "PostgreSQL の起動状態と接続数の上限を確認してください。",
        ),
        Some(code) if code.starts_with("08") => (
          "PostgreSQL との接続でエラーが発生しました。",
          CHECK_CONNECTION,
        ),
        _ => return unknown_sql_failure(stage),
      }
    }
    _ => return unknown_sql_failure(stage),
  };
  StartupError::new(stage, cause, repair)
}

fn unknown_sql_failure(stage: &'static str) -> StartupError {
  if stage == CONNECT {
    StartupError::new(
      stage,
      "PostgreSQL に接続できません。",
      CHECK_CONNECTION,
    )
  } else {
    StartupError::new(
      stage,
      "PostgreSQL の保存先を初期化できません。",
      "データベースの稼働状態、対象スキーマ、接続ユーザーの権限を確認してください。",
    )
  }
}

fn initialization_failure(
  error: anyhow::Error,
) -> StartupError {
  match error.downcast::<StartupError>() {
    Ok(error) => error,
    Err(error) => match error.downcast_ref::<sqlx::Error>() {
      Some(error) => sql_failure(INITIALIZE, error),
      None => unknown_sql_failure(INITIALIZE),
    },
  }
}

fn format_failure(cause: &'static str) -> StartupError {
  StartupError::new(
    "PostgreSQL の保存形式の確認",
    cause,
    "接続先が SousARC 用のデータベースとスキーマであることを確認し、保存形式に対応する SousARC のバージョンで開いてください。",
  )
}

async fn initialize(store: &PgStore) -> Result<()> {
  let progress = Progress::current();
  let mut lease = store.acquire().await?;
  let mut tx = write_transaction(&mut lease).await?;
  progress.stage(Stage::Verify);
  let encoding: String =
    sqlx::query_scalar("SHOW server_encoding")
      .fetch_one(&mut *tx)
      .await?;
  ensure!(
    encoding == "UTF8",
    StartupError::new(
      "PostgreSQL の文字コードの確認",
      "接続先のデータベースの文字コードが UTF-8 ではありません。",
      "UTF8 で作成した SousARC 専用データベースを使用してください。",
    )
  );

  progress.stage(Stage::Prepare);
  sqlx::query(
    "CREATE TABLE IF NOT EXISTS sousarc_store_format (
       singleton boolean PRIMARY KEY CHECK (singleton),
       version integer NOT NULL
     )",
  )
  .execute(&mut *tx)
  .await?;
  progress.stage(Stage::Verify);
  let version: Option<i32> = sqlx::query_scalar(
    "SELECT version FROM sousarc_store_format WHERE singleton",
  )
  .fetch_optional(&mut *tx)
  .await
  .map_err(|error| match error {
    sqlx::Error::ColumnDecode { .. } => format_failure(
      "SousARC の保存形式のバージョンを読み取れません。",
    ),
    _ => sql_failure(INITIALIZE, &error),
  })?;

  match version {
    Some(version) => {
      ensure!(
        version == FORMAT_VERSION,
        format_failure(
          "対応していない SousARC の保存形式のバージョンです。"
        )
      );
      sqlx::query(
        "SELECT key, value FROM sousarc_store_records LIMIT 0",
      )
      .execute(&mut *tx)
      .await?;
    }
    None => {
      progress.stage(Stage::Prepare);
      // 無条件のテーブル作成で、形式の版が欠落した既存テーブルも検出する。
      sqlx::query(
        "CREATE TABLE sousarc_store_records (
           key text COLLATE pg_catalog.\"C\" PRIMARY KEY,
           value bytea NOT NULL
         )",
      )
      .execute(&mut *tx)
      .await?;
      sqlx::query(
        "INSERT INTO sousarc_store_format (singleton, version) VALUES (true, $1)",
      )
      .bind(FORMAT_VERSION)
      .execute(&mut *tx)
      .await?;
    }
  }
  progress.stage(Stage::Commit);
  tx.commit().await?;
  Ok(())
}

struct Lease {
  conn: PoolConnection<Postgres>,
  progress: Progress,
  start: Instant,
}

impl Drop for Lease {
  fn drop(&mut self) {
    // SQLx checks the connection after the handoff. The
    // eventual physical disconnect is not observable here.
    self.progress.pool(
      Operation::Release,
      Some(self.start.elapsed()),
      None,
    );
  }
}

async fn write_transaction(
  lease: &mut Lease,
) -> Result<Transaction<'_, Postgres>> {
  // Read Committed ではロック取得後の最初の検査が最新の確定済みデータを読む。
  lease.progress.stage(Stage::Start);
  let mut tx = lease
    .conn
    .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED")
    .await
    .inspect_err(record_failure)?;
  lease.progress.stage(Stage::Acquire);
  sqlx::query("SELECT pg_advisory_xact_lock($1)")
    .bind(STORE_LOCK)
    .execute(&mut *tx)
    .await
    .inspect_err(record_failure)?;
  Ok(tx)
}

impl PgStore {
  async fn acquire(&self) -> Result<Lease> {
    let progress = Progress::current();
    progress.stage(Stage::Acquire);
    let start = Instant::now();
    let result = self.pool.acquire().await;
    let failure = result.as_ref().err().map(failure_code);
    progress.pool(
      Operation::Acquire,
      Some(start.elapsed()),
      failure,
    );
    Ok(Lease {
      conn: result.inspect_err(record_failure)?,
      progress,
      start: Instant::now(),
    })
  }

  async fn scan_range(
    &self,
    prefix: &str,
    before: Option<&str>,
    descending: bool,
    limit: usize,
  ) -> Result<Vec<Record>> {
    let end = before.map(|suffix| {
      encode_key(&format!("{prefix}{suffix}")).into_owned()
    });
    let prefix = encode_key(prefix);
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let direction = if descending { "DESC" } else { "ASC" };
    let mut lease = self.acquire().await?;
    lease.progress.stage(Stage::Read);
    let rows: Vec<Record> = if let Some(end) =
      end.or_else(|| prefix_end(&prefix))
    {
      sqlx::query_as(&format!(
          "SELECT key, value FROM sousarc_store_records
           WHERE key >= $1 AND key < $2 ORDER BY key {direction} LIMIT $3",
        ))
        .bind(prefix.as_ref())
        .bind(end)
        .bind(limit)
        .fetch_all(&mut *lease.conn)
        .await.inspect_err(record_failure)?
    } else {
      sqlx::query_as(&format!(
        "SELECT key, value FROM sousarc_store_records
           WHERE key >= $1 ORDER BY key {direction} LIMIT $2",
      ))
      .bind(prefix.as_ref())
      .bind(limit)
      .fetch_all(&mut *lease.conn)
      .await
      .inspect_err(record_failure)?
    };
    lease.progress.stage(Stage::Decode);
    rows
      .into_iter()
      .map(|(key, value)| Ok((decode_key(key)?, value)))
      .collect()
  }
}

#[async_trait]
impl Store for PgStore {
  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    let mut lease = self.acquire().await?;
    lease.progress.stage(Stage::Read);
    Ok(
      sqlx::query_scalar(GET)
        .bind(encode_key(key).as_ref())
        .fetch_optional(&mut *lease.conn)
        .await
        .inspect_err(record_failure)?,
    )
  }

  async fn scan(&self, prefix: &str) -> Result<Vec<Record>> {
    self.scan_limited(prefix, usize::MAX).await
  }

  async fn scan_limited(
    &self,
    prefix: &str,
    limit: usize,
  ) -> Result<Vec<Record>> {
    self.scan_range(prefix, None, false, limit).await
  }

  async fn scan_before(
    &self,
    prefix: &str,
    before: Option<&str>,
    limit: usize,
  ) -> Result<Vec<Record>> {
    self.scan_range(prefix, before, true, limit).await
  }

  async fn commit_before(
    &self,
    batch: Batch,
    expires_at: Option<u64>,
  ) -> Result<bool> {
    let progress = Progress::current();
    let mut lease = self.acquire().await?;
    let mut tx = write_transaction(&mut lease).await?;
    if deadline_expired(expires_at) {
      progress.stage(Stage::Expired);
      tx.rollback().await?;
      return Ok(false);
    }
    progress.stage(Stage::Verify);
    for (key, expected) in batch.checks {
      let current: Option<Vec<u8>> = sqlx::query_scalar(GET)
        .bind(encode_key(&key).as_ref())
        .fetch_optional(&mut *tx)
        .await
        .inspect_err(record_failure)?;
      if current != expected {
        progress.stage(Stage::Unchanged);
        tx.rollback().await?;
        return Ok(false);
      }
    }

    progress.stage(Stage::Write);
    for (key, value) in batch.writes {
      let key = encode_key(&key);
      match value {
        Some(value) => {
          sqlx::query(
            "INSERT INTO sousarc_store_records (key, value) VALUES ($1, $2)
             ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value",
          )
          .bind(key.as_ref())
          .bind(value)
          .execute(&mut *tx)
          .await.inspect_err(record_failure)?;
        }
        None => {
          sqlx::query(
            "DELETE FROM sousarc_store_records WHERE key = $1",
          )
          .bind(key.as_ref())
          .execute(&mut *tx)
          .await
          .inspect_err(record_failure)?;
        }
      }
    }
    if deadline_expired(expires_at) {
      progress.stage(Stage::Expired);
      tx.rollback().await?;
      return Ok(false);
    }
    progress.stage(Stage::Commit);
    tx.commit().await.inspect_err(|error| {
      // A definite server rejection differs from losing the
      // response after sending COMMIT.
      let rejected = error
        .as_database_error()
        .and_then(|e| e.code())
        .is_some_and(|code| {
          code.starts_with("23")
            || matches!(code.as_ref(), "40001" | "40P01")
        });
      progress.failure(if rejected {
        failure_code(error)
      } else {
        Code::DbResultUnknown
      });
    })?;
    Ok(true)
  }
}

// PostgreSQL の text は NUL を格納できない。先頭の2符号位置をエスケープし、文字列の一意性・順序・接頭辞を保つ。
fn encode_key(key: &str) -> Cow<'_, str> {
  if !key.contains(['\0', '\x01']) {
    return Cow::Borrowed(key);
  }
  let mut encoded = String::with_capacity(key.len());
  for c in key.chars() {
    match c {
      '\0' => encoded.push_str("\x01\x01"),
      '\x01' => encoded.push_str("\x01\x02"),
      _ => encoded.push(c),
    }
  }
  Cow::Owned(encoded)
}

fn decode_key(key: String) -> Result<String> {
  if !key.contains('\x01') {
    return Ok(key);
  }
  let mut decoded = String::with_capacity(key.len());
  let mut chars = key.chars();
  while let Some(c) = chars.next() {
    if c == '\x01' {
      match chars.next() {
        Some('\x01') => decoded.push('\0'),
        Some('\x02') => decoded.push('\x01'),
        _ => bail!("invalid key encoding in PostgreSQL store"),
      }
    } else {
      decoded.push(c);
    }
  }
  Ok(decoded)
}

// 末尾の最大値を除き、繰り上げられる最後の符号位置を1つ進める。UTF-8 のバイト順は符号位置の順序と一致する。
fn prefix_end(prefix: &str) -> Option<String> {
  for (index, c) in prefix.char_indices().rev() {
    let next = if c == '\u{d7ff}' {
      Some('\u{e000}')
    } else {
      char::from_u32(u32::from(c) + 1)
    };
    if let Some(next) = next {
      let mut end = prefix[..index].to_owned();
      end.push(next);
      return Some(end);
    }
  }
  None
}
