#![doc = include_str!("audit/README.md")]
//!
//! ```compile_fail
//! fn leak(user: sousarc_logging::audit::VerifiedUser) {
//!   let _ = format!("{user:?}");
//! }
//! ```

mod archive;
mod delivery;
mod keys;
mod lookup;
mod mapping;
mod outbox;
#[cfg(all(
  test,
  any(target_os = "linux", target_os = "macos")
))]
mod tests;

pub use archive::LocalDisclosure;
pub use delivery::Delivery;
pub use keys::{KeySlot, KeyStore, KeyStoreLock};
pub use lookup::{
  Approval, Archive, Authorizer, Lookup, LookupResult, Purpose,
  Subject, Visit,
};
pub use mapping::{Identity, MaintenanceOwner};

use crate::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sousarc_store::{Batch, SharedStore};
use std::{
  collections::HashMap,
  path::Path,
  sync::{Arc, Mutex},
  time::Instant,
};
use tokio::sync::Notify;
use uuid::Uuid;

const PREFIX: &str = "logging/authority/v1/";
const STATE: &str = "logging/authority/v1/state";
const DAY: u64 = 86_400;
const RETRIES: usize = 3;

type Result<T> = std::result::Result<T, Code>;

/// 既存の正本 User.key を検証した認証処理だけが作る。
/// ログイン ID や要求の所有者指定から実行者を推定しない。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct VerifiedUser(Uuid);

impl VerifiedUser {
  pub fn new(key: Uuid) -> Result<Self> {
    if key.is_nil() {
      return Err(Code::AuditIntegrity);
    }
    Ok(Self(key))
  }
}

/// 業務側で確定した操作の分類。PatUpdate は拡大・縮小の
/// 両方に使う。権限追加を含む場合は必ず Grant を使う。
pub enum Change<'a> {
  Grant(Operation, VerifiedUser),
  /// OAuth コード交換・更新。本人帰属は行わない。
  Token(Operation),
  /// 機械的な失効・クライアントによる失効では None。
  Revoke(Operation, Option<VerifiedUser>),
  /// 登録時に割当て区間も保存する場合の入口。
  Register(VerifiedUser, &'a str),
  Rename(Identity<'a>, &'a str),
  Delete(Identity<'a>),
}

impl Change<'_> {
  fn operation(
    &self,
  ) -> Result<(Operation, Option<VerifiedUser>)> {
    use Operation::*;
    match *self {
      Self::Grant(op, user)
        if matches!(
          op,
          AccountCreate
            | AccountProfile
            | LoginFinish
            | ReauthFinish
            | RecoveryVerify
            | CredentialAdd
            | CredentialReplace
            | PatIssue
            | PatReissue
            | PatUpdate
            | OauthConsent
            | DelegationIssue
        ) =>
      {
        Ok((op, Some(user)))
      }
      Self::Token(op @ (OauthExchange | OauthRefresh)) => {
        Ok((op, None))
      }
      Self::Revoke(op, user)
        if matches!(
          op,
          Logout
            | CredentialRemove
            | PatUpdate
            | PatRevoke
            | OauthRevoke
            | IntegrationRevoke
            | DelegationRevoke
            | OauthReuse
        ) && (user.is_none() || op.allows_actor()) =>
      {
        Ok((op, user))
      }
      Self::Rename(identity, _) => {
        Ok((AccountIdChange, Some(identity.user)))
      }
      Self::Register(user, _) => {
        Ok((AccountCreate, Some(user)))
      }
      Self::Delete(identity) => {
        Ok((AccountDelete, Some(identity.user)))
      }
      _ => Err(Code::AuditIntegrity),
    }
  }
}

/// 参照は確定した予約だけから発行する。Unknown の場合は
/// 業務の受領記録で再確認し、同じ更新を再実行しない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Commit {
  Applied(EventRef),
  AppliedWithGap,
  NotApplied,
  Unknown,
}

/// 配備内で永続化するランダムな配送先 ID。
#[derive(
  Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize,
)]
pub struct DestinationId(KeyId);

impl DestinationId {
  pub fn generate() -> Result<Self> {
    Ok(Self(random_id::<8, _>().map_err(|e| e.code())?))
  }
  pub fn as_str(&self) -> &str {
    self.0.as_str()
  }
}

#[derive(Clone, Copy)]
pub struct Limits {
  pub normal_rows: u64,
  pub normal_bytes: u64,
  pub reserve_rows: u64,
  pub reserve_bytes: u64,
}

impl Default for Limits {
  fn default() -> Self {
    Self {
      normal_rows: 100_000,
      normal_bytes: 256 << 20,
      reserve_rows: 10_000,
      reserve_bytes: 32 << 20,
    }
  }
}

#[derive(Clone)]
pub struct AuditHandle(Arc<Inner>);

struct Inner {
  store: SharedStore,
  logger: Logger,
  keys: Arc<dyn KeyStore>,
  policy: AuthorityPolicy,
  retention: u64,
  limits: Limits,
  destination: Option<DestinationId>,
  owner: u64,
  wake: Notify,
  delivery: tokio::sync::Mutex<()>,
  // A site has one usage ledger. Order its local business reservations
  // and receipts so unrelated users do not contend on the same counter.
  // Store comparisons are still required for owner and key changes.
  ledger: tokio::sync::Mutex<()>,
  notices: Mutex<HashMap<Code, Instant>>,
  #[cfg(test)]
  clock: std::sync::atomic::AtomicI64,
}

fn encode(value: &impl Serialize) -> Result<Vec<u8>> {
  serde_json::to_vec(value).map_err(|_| Code::AuditIntegrity)
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T> {
  serde_json::from_slice(bytes)
    .map_err(|_| Code::AuditIntegrity)
}

fn seconds(at: Timestamp) -> Result<u64> {
  u64::try_from(at.millis() / 1000)
    .map_err(|_| Code::AuditIntegrity)
}

fn earlier(a: Option<u64>, b: u64) -> Option<u64> {
  Some(a.map_or(b, |a| a.min(b)))
}

fn compare(batch: &mut Batch, key: &str, raw: &[u8]) {
  batch.checks.push((key.into(), Some(raw.to_vec())));
}

fn insert(batch: &mut Batch, key: String, value: Vec<u8>) {
  batch.checks.push((key.clone(), None));
  batch.writes.push((key, Some(value)));
}

impl AuditHandle {
  /// data は Authority の Layout::data()。初回の鍵生成や
  /// 復旧に失敗しても失効処理を受け付けるハンドルを返す。
  pub async fn open(
    store: SharedStore,
    logger: Logger,
    data: &Path,
  ) -> Result<Self> {
    Self::open_with(
      store,
      logger,
      Arc::new(keys::FileKeys::new(data)),
      None,
      Limits::default(),
    )
    .await
  }

  /// 複数発行元では同一鍵ストアを共有し、保存先ごとの
  /// 永続 ID を渡す。旧担当を停止してから引き継ぐ。
  pub async fn open_with(
    store: SharedStore,
    logger: Logger,
    keys: Arc<dyn KeyStore>,
    destination: Option<DestinationId>,
    limits: Limits,
  ) -> Result<Self> {
    if logger.service() != Service::Authority {
      return Err(Code::ConfigInvalid);
    }
    let settings = logger.settings();
    let inner = Inner {
      policy: settings.authority.ok_or(Code::ConfigInvalid)?,
      retention: u64::from(settings.audit_days) * DAY,
      store,
      logger,
      keys,
      limits,
      destination,
      owner: 0,
      wake: Notify::new(),
      delivery: tokio::sync::Mutex::new(()),
      ledger: tokio::sync::Mutex::new(()),
      notices: Mutex::new(HashMap::new()),
      #[cfg(test)]
      clock: std::sync::atomic::AtomicI64::new(0),
    };
    let mut handle = Self(Arc::new(inner));
    match storage::internal(handle.start()).await {
      Ok((id, owner)) => {
        let inner = Arc::get_mut(&mut handle.0)
          .ok_or(Code::InternalError)?;
        inner.destination = Some(id);
        inner.owner = owner;
        if let Err(code) = handle.maintain().await {
          handle.notice(code);
        }
      }
      Err(code) => handle.notice(code),
    }
    Ok(handle)
  }

  /// Check the actual handles, not database URLs, paths or role labels.
  /// Mixing stores here would apply a business batch to the wrong database.
  pub fn belongs_to(
    &self,
    store: &SharedStore,
    logger: &Logger,
  ) -> bool {
    Arc::ptr_eq(&self.0.store, store)
      && Arc::ptr_eq(&self.0.logger.0, &logger.0)
  }

  pub fn destination(&self) -> Option<DestinationId> {
    self.0.destination
  }

  fn now(&self) -> Result<Timestamp> {
    #[cfg(test)]
    {
      let ms =
        self.0.clock.load(std::sync::atomic::Ordering::Relaxed);
      if ms != 0 {
        return Timestamp::from_millis(ms)
          .map_err(|_| Code::AuditIntegrity);
      }
    }
    Timestamp::now().map_err(|_| Code::AuditIntegrity)
  }

  fn notice(&self, code: Code) {
    let mut notices =
      self.0.notices.lock().unwrap_or_else(|e| e.into_inner());
    if notices
      .get(&code)
      .is_some_and(|t| t.elapsed().as_secs() < 60)
    {
      return;
    }
    notices.insert(code, Instant::now());
    diagnose(
      LogWrapperDiagnostic::new(code)
        .service(Service::Authority),
    );
  }

  fn context(&self, ctx: &LogContext) -> Result<()> {
    if !Arc::ptr_eq(&ctx.logger.0, &self.0.logger.0)
      || ctx.is_restricted()
    {
      return Err(Code::AuditUnavailable);
    }
    Ok(())
  }

  async fn get(&self, key: &str) -> Result<Option<Vec<u8>>> {
    self
      .0
      .store
      .get(key)
      .await
      .map_err(|_| Code::DbUnavailable)
  }

  async fn apply(
    &self,
    batch: Batch,
    deadline: Option<u64>,
  ) -> Result<bool> {
    // Queue acknowledgements and key housekeeping are not business
    // writes. Keep a mixed reservation visible as a single DB commit.
    let private = batch
      .writes
      .iter()
      .all(|(key, _)| key.starts_with(PREFIX));
    let submit = self.0.store.commit_before(batch, deadline);
    let result = if private {
      storage::internal(submit).await
    } else {
      submit.await
    };
    // A rejected transaction is distinguishable from loss of its
    // acknowledgement on observed stores. Legacy stores offer no proof.
    result.map_err(|e| {
      e.downcast_ref::<storage::DbFailure>()
        .map_or(Code::DbResultUnknown, |db| db.code)
    })
  }

  /// 一回限りの発行値・消費済み同意を含む元の Batch を渡す。
  /// 監査側だけの競合は内部で再試行する。
  pub async fn commit(
    &self,
    ctx: &LogContext,
    batch: Batch,
    expires_at: Option<u64>,
    change: Change<'_>,
  ) -> Result<Commit> {
    self
      .commit_with(
        ctx,
        batch,
        expires_at,
        change,
        RefSet::default(),
        None,
      )
      .await
  }

  pub async fn commit_with(
    &self,
    ctx: &LogContext,
    batch: Batch,
    expires_at: Option<u64>,
    change: Change<'_>,
    refs: RefSet,
    count: Option<u32>,
  ) -> Result<Commit> {
    self.context(ctx)?;
    if batch.writes.is_empty()
      || batch
        .checks
        .iter()
        .chain(&batch.writes)
        .any(|(key, _)| key.starts_with("logging/authority/"))
    {
      return Err(Code::AuditIntegrity);
    }
    let (op, actor) = change.operation()?;
    let event = if op.is_account() {
      Event::AccountOperation
    } else {
      Event::SecurityOperation
    };
    let mut wrapper = ctx
      .event(event, Level::Info)
      .operation(op)
      .outcome(Outcome::Success)
      .refs(refs);
    if let Some(count) = count {
      wrapper = wrapper.count(count);
    }
    let revoke = matches!(change, Change::Revoke(..));
    let result = async {
      let row = wrapper.build().map_err(|e| e.code())?;
      self
        .commit_reserved(
          ctx, &batch, expires_at, &change, actor, row,
        )
        .await
    }
    .await;
    let result = match result {
      Err(code) if revoke && code != Code::DbResultUnknown => {
        self.notice(code);
        self.commit_gap(batch, expires_at).await
      }
      other => other,
    };
    if result == Err(Code::DbResultUnknown) {
      let _ = ctx
        .event(event, Level::Error)
        .operation(op)
        .outcome(Outcome::Unknown)
        .code(Code::DbResultUnknown)
        .observe()
        .await;
      return Ok(Commit::Unknown);
    }
    result
  }

  async fn commit_reserved(
    &self,
    ctx: &LogContext,
    original: &Batch,
    expires_at: Option<u64>,
    change: &Change<'_>,
    actor: Option<VerifiedUser>,
    mut row: Record,
  ) -> Result<Commit> {
    let revoke = matches!(change, Change::Revoke(..));
    // Re-read the generation, timestamp and queue after admission.
    // The original business deadline and checks remain in force.
    let _guard = self.0.ledger.lock().await;
    for _ in 0..RETRIES {
      let mut batch = original.clone();
      let mut deadline = expires_at;
      let quiet = ctx.clone().quiet_db();
      let state = quiet.clone().scope(self.active()).await;
      match state {
        Ok((state, raw, key)) => {
          row.timestamp = self.now()?;
          let generation = state.current()?;
          if state.snapshot_until == Some(row.timestamp) {
            tokio::time::sleep(
              std::time::Duration::from_millis(1),
            )
            .await;
            row.timestamp = self.now()?;
          }
          if row.timestamp < generation.start
            || seconds(row.timestamp)? >= generation.expires
            || state
              .snapshot_until
              .is_some_and(|t| row.timestamp <= t)
          {
            return Err(Code::AuditKeyFailed);
          }
          if let Some(actor) = actor {
            row.actor_hash = Some(key.actor(actor)?);
            row.key_id = Some(generation.id);
          }
          deadline = earlier(deadline, generation.expires);
          compare(&mut batch, STATE, &raw);
          quiet
            .clone()
            .scope(self.map_change(
              &mut batch,
              change,
              &state,
              row.timestamp,
            ))
            .await?;
        }
        Err(code) if revoke => {
          self.notice(code);
          row.actor_hash = None;
          row.key_id = None;
          row.timestamp = self.now()?;
          if actor.is_some() {
            self.mark_gap(&mut batch, row.timestamp)?;
          }
        }
        Err(Code::DbResultUnknown) => {
          return Err(Code::AuditUnavailable);
        }
        Err(code) => return Err(code),
      }
      let item = Prepared::from_record(row.clone())
        .map_err(|e| e.code())?;
      quiet
        .scope(self.reserve(&mut batch, &item, revoke))
        .await?;
      if self.apply(batch, deadline).await? {
        self.0.wake.notify_one();
        return Ok(Commit::Applied(item.event_ref()));
      }
      let recheck = Batch {
        checks: original.checks.clone(),
        writes: Vec::new(),
      };
      if !self.apply(recheck, expires_at).await? {
        return Ok(Commit::NotApplied);
      }
      if revoke {
        break;
      }
    }
    Err(Code::AuditUnavailable)
  }

  async fn commit_gap(
    &self,
    mut batch: Batch,
    deadline: Option<u64>,
  ) -> Result<Commit> {
    if self
      .now()
      .and_then(|now| self.mark_gap(&mut batch, now))
      .is_err()
    {
      batch.writes.push((
        format!("{PREFIX}gap/unknown/unbounded"),
        Some(vec![1]),
      ));
      self.notice(Code::AuditIntegrity);
    }
    if !self.apply(batch, deadline).await? {
      return Ok(Commit::NotApplied);
    }
    self.notice(Code::LogDropped);
    Ok(Commit::AppliedWithGap)
  }
}
