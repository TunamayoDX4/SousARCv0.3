use super::*;
use archive::Source;
use keys::State;
use std::collections::HashSet;
use subtle::ConstantTimeEq;
use tokio::time;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
  AccessRequest,
  Incident,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Subject<'a> {
  pub identity: Identity<'a>,
  /// 本人確認した割当て区間の基準時点。終了は排他的。
  pub at: Timestamp,
  pub until: Option<Timestamp>,
}

/// 管理側の独立した承認台帳と照合する入力。全欄を認可対象にする。
pub struct Approval {
  pub id: Uuid,
  pub operator: Uuid,
  pub expires_at: u64,
  pub purpose: Purpose,
}

pub struct Lookup<'a> {
  pub approval: Approval,
  pub subject: Subject<'a>,
  /// 発生時刻の両端を含む。削除操作は削除時点の本人に属する。
  pub from: Timestamp,
  pub to: Timestamp,
  pub operations: &'a [Operation],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookupResult {
  Found,
  Empty,
  Outside,
  Incomplete,
}

// A search outside its retention window is not a storage failure.
fn lookup_failure(code: Code) -> (Level, Outcome) {
  match code {
    Code::AuditLookupDenied | Code::RateLimited => {
      (Level::Warn, Outcome::Denied)
    }
    Code::AuditExpired => (Level::Info, Outcome::Denied),
    Code::DbResultUnknown => (Level::Error, Outcome::Unknown),
    _ => (Level::Error, Outcome::Failure),
  }
}

impl LogContext {
  /// Report a failure before a durable lookup can start. Once started,
  /// its terminal event is reserved directly by the lookup.
  pub async fn observe_lookup_failure(&self, code: Code) {
    let (level, outcome) = lookup_failure(code);
    let _ = self
      .event(Event::AuditLookup, level)
      .stage(Stage::Stop)
      .outcome(outcome)
      .code(code)
      .observe()
      .await;
  }

  /// A failed access check outside the durable lookup, such as
  /// key approval or release of a completed search.
  pub async fn observe_access_failure(
    &self,
    stage: Stage,
    code: Code,
  ) {
    let (level, outcome) = lookup_failure(code);
    let _ = self
      .event(Event::SecurityOperation, level)
      .operation(Operation::AccessCheck)
      .stage(stage)
      .outcome(outcome)
      .code(code)
      .observe()
      .await;
  }
}

/// Only a complete search may proceed to an external release.
pub(super) enum Checked {
  Ready {
    found: bool,
    frozen: Vec<u8>,
    expiry: Option<u64>,
  },
  Outside,
  Incomplete,
}

impl Checked {
  pub(super) fn result(self) -> LookupResult {
    match self {
      Self::Ready { found: true, .. } => LookupResult::Found,
      Self::Ready { found: false, .. } => LookupResult::Empty,
      Self::Outside => LookupResult::Outside,
      Self::Incomplete => LookupResult::Incomplete,
    }
  }
}

/// 本人確認、担当者、承認、対象の同一性・現行区間、理由、
/// 許可する操作と期間を毎回台帳と正本で照合する。
#[async_trait::async_trait]
pub trait Authorizer: Send + Sync {
  async fn permits(&self, request: &Lookup<'_>) -> bool;

  /// 正本を確認できない障害は拒否と区別する。真偽値だけを
  /// 返す既存の実装では従来どおり false を拒否とする。
  async fn check_permission(
    &self,
    request: &Lookup<'_>,
  ) -> Result<()> {
    if self.permits(request).await {
      Ok(())
    } else {
      Err(Code::AuditLookupDenied)
    }
  }
}

pub type Visit<'a> =
  dyn FnMut(&'static str, &[u8]) -> Result<()> + Send + 'a;

/// Authority の正本専用。配送先の所有世代を検査し、関連する
/// 全区画の実体と終端を固定する。保留不能・欠落・未完・未検査・
/// 失効なら必ず Err を返す。通常行を LF 込みで一行ずつ渡す。
/// 保存先ごとに1回の読取りで、照会期間外も含めた同一 ID の
/// 全コピーを照合できるようにする。
#[async_trait::async_trait]
pub trait Archive: Send + Sync {
  /// Recheck any physical holds after approval and before every page.
  /// An immutable, fully owned in-memory archive has no expiring holds.
  fn check_lease(&self) -> Result<()>;
  async fn read(
    &self,
    site: DestinationId,
    owner: u64,
    from: Timestamp,
    to: Timestamp,
    visit: &mut Visit<'_>,
  ) -> Result<()>;
}

struct Selection {
  from: Timestamp,
  to: Timestamp,
  operations: HashSet<Operation>,
  actors: HashMap<KeyId, ActorHash>,
}

impl Selection {
  fn includes(&self, row: &Record) -> bool {
    if !(self.from..=self.to).contains(&row.timestamp)
      || !row
        .operation
        .is_some_and(|op| self.operations.contains(&op))
    {
      return false;
    }
    let Some(expected) =
      row.key_id.and_then(|id| self.actors.get(&id))
    else {
      return false;
    };
    row.actor_hash.is_some_and(|actor| {
      bool::from(
        expected
          .as_str()
          .as_bytes()
          .ct_eq(actor.as_str().as_bytes()),
      )
    })
  }
}

pub(super) fn original(
  file: &'static str,
  line: &[u8],
) -> Result<Record> {
  let row = Record::from_line(line)
    .map_err(|_| Code::AuditIntegrity)?;
  row
    .check_source(Service::Authority, file)
    .map_err(|_| Code::AuditIntegrity)?;
  if !row.category.is_audit()
    || row.projection != Projection::Full
  {
    return Err(Code::AuditIntegrity);
  }
  Ok(row)
}

pub(super) struct Search {
  selection: Selection,
  seen: HashMap<LogEventId, Record>,
  bytes: usize,
}

impl Search {
  // Reservations and custom archives are one-shot sources.
  // Keep them through the last comparison, even if an ID
  // only becomes a candidate in a later source.
  fn add(&mut self, row: Record, bytes: usize) -> Result<()> {
    if row.service != Service::Authority
      || !row.category.is_audit()
      || row.projection != Projection::Full
    {
      return Err(Code::AuditIntegrity);
    }
    if let Some(previous) = self.seen.get(&row.log_event_id) {
      return if previous == &row {
        Ok(())
      } else {
        Err(Code::AuditIntegrity)
      };
    }
    if bytes > (64 << 20) - self.bytes
      || self.seen.len() >= 200_000
    {
      return Err(Code::AuditBacklog);
    }
    self.bytes += bytes;
    self.seen.insert(row.log_event_id, row);
    Ok(())
  }

  pub(super) fn candidate(
    &mut self,
    row: Record,
    bytes: usize,
  ) -> Result<()> {
    if self.selection.includes(&row) {
      self.add(row, bytes)?;
    }
    Ok(())
  }

  // Only used on the second, digest-checked pass. Every line,
  // including non-matches, was fully validated on the first.
  pub(super) fn verify_copy(
    &self,
    file: &'static str,
    line: &[u8],
  ) -> Result<()> {
    let id = crate::record::reread_event_id(line)
      .map_err(|_| Code::AuditIntegrity)?;
    if let Some(previous) = self.seen.get(&id)
      && previous != &original(file, line)?
    {
      return Err(Code::AuditIntegrity);
    }
    Ok(())
  }

  fn results(self) -> Vec<Record> {
    let mut rows = Vec::new();
    for (_, row) in self.seen {
      if !self.selection.includes(&row) {
        continue;
      }
      let mut row = row.without_actor();
      row.refs = None;
      row.count = None;
      rows.push(row);
    }
    rows.sort_by_key(|row| (row.timestamp, row.log_event_id));
    rows
  }
}

#[test]
fn recheck_uses_the_top_level_id_after_a_nested_ref() {
  let at = Timestamp::now().unwrap();
  let mut row = Record::new(
    at,
    Service::Authority,
    Level::Info,
    Event::SecurityOperation,
    "1".repeat(32).parse().unwrap(),
    "2".repeat(32).parse().unwrap(),
    "3".repeat(16).parse().unwrap(),
  );
  row.operation = Some(Operation::LoginFinish);
  row.outcome = Some(Outcome::Success);
  let search = Search {
    selection: Selection {
      from: at,
      to: at,
      actors: HashMap::new(),
      operations: HashSet::new(),
    },
    seen: HashMap::from([(row.log_event_id, row.clone())]),
    bytes: 0,
  };
  let file = row.file_name();
  let canonical = row.to_line().unwrap();
  search.verify_copy(file, &canonical).unwrap();
  // The first pass accepts reordered keys and JSON escapes. A
  // conflicting copy cannot hide its own ID behind a link's ID.
  let mut encoded = String::from_utf8(canonical)
    .unwrap()
    .replace("log_event_id", "log_event_\\u0069d");
  let link = Link {
    relation: Relation::RelatedTo,
    log_event_id: "4".repeat(32).parse().unwrap(),
  };
  let refs = serde_json::to_string(&[link]).unwrap();
  encoded.insert_str(1, &format!("\"refs\":{refs},"));
  let line = encoded.as_bytes();
  assert!(
    original(file, line).unwrap().log_event_id
      == row.log_event_id
  );
  assert!(
    search.verify_copy(file, line) == Err(Code::AuditIntegrity)
  );
}

impl AuditHandle {
  async fn permission(
    &self,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
  ) -> Result<()> {
    if request.approval.operator.is_nil()
      || request.approval.id.is_nil()
      || request.from > request.to
      || request.operations.is_empty()
      || request.operations.iter().any(|op| !op.allows_actor())
      || request.to > self.now()?
    {
      return Err(Code::AuditLookupDenied);
    }
    auth.check_permission(request).await?;
    if seconds(self.now()?)? >= request.approval.expires_at {
      return Err(Code::AuditLookupDenied);
    }
    Ok(())
  }

  async fn begin_lookup(
    &self,
    ctx: &LogContext,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
  ) -> Result<(State, Vec<u8>, EventRef)> {
    self.permission(request, auth).await?;
    let (mut state, raw) = self.state().await?;
    let key = self.key(KeySlot::Mapping(state.mapping)).await?;
    let token = blake3::keyed_hash(
      &key.0,
      request.approval.id.as_bytes(),
    );
    let operator = blake3::keyed_hash(
      &key.0,
      request.approval.operator.as_bytes(),
    );
    let used = format!("{PREFIX}approval/{token}");
    let rate = format!("{PREFIX}rate/{operator}");
    let mut batch = Batch::default();
    insert(
      &mut batch,
      used,
      request.approval.expires_at.to_be_bytes().to_vec(),
    );
    let now = seconds(self.now()?)?;
    let mut previous = Vec::<u64>::new();
    if let Some(raw) = self.get(&rate).await? {
      previous = decode(&raw)?;
      if previous.len() > 5 || previous.iter().any(|t| *t > now)
      {
        return Err(Code::AuditIntegrity);
      }
      compare(&mut batch, &rate, &raw);
    } else {
      batch.checks.push((rate.clone(), None));
    }
    previous.retain(|t| *t > now.saturating_sub(60));
    if previous.len() >= 5 {
      return Err(Code::RateLimited);
    }
    previous.push(now);
    batch.writes.push((rate, Some(encode(&previous)?)));
    let mut row = ctx
      .event(Event::AuditLookup, Level::Info)
      .stage(Stage::Start)
      .outcome(Outcome::Unknown)
      .build()
      .map_err(|e| e.code())?;
    row.timestamp = self.now()?;
    let item =
      Prepared::from_record(row).map_err(|e| e.code())?;
    compare(&mut batch, STATE, &raw);
    // 取得前に予約側の比較条件を進める。旧時点のバッチが
    // スナップショットの後で確定することを防ぐ。
    state.snapshot_until = Some(
      state
        .snapshot_until
        .map_or(request.to, |t| t.max(request.to)),
    );
    state.stamp = item.record().timestamp;
    let frozen = encode(&state)?;
    batch.writes.push((STATE.into(), Some(frozen.clone())));
    self.reserve(&mut batch, &item, false).await?;
    if !self
      .apply(batch, Some(request.approval.expires_at))
      .await?
    {
      return Err(Code::AuditLookupDenied);
    }
    self.0.wake.notify_one();
    Ok((state, frozen, item.event_ref()))
  }

  async fn search(
    &self,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
    archive: Source<'_>,
    state: &State,
  ) -> Result<(Vec<Record>, Option<u64>)> {
    let now = self.now()?;
    state.check_coverage(request.from, request.to, now)?;
    let deadline =
      self.validate_identity(state, request).await?;
    let mut actors = HashMap::new();
    for g in &state.generations {
      if g.start > request.to
        || g.end.is_some_and(|end| end <= request.from)
      {
        continue;
      }
      if g.revoked || g.discarded {
        return Err(Code::AuditKeyFailed);
      }
      let key = self.key(KeySlot::Actor(g.id)).await?;
      actors.insert(
        g.id,
        key.actor(request.subject.identity.user)?,
      );
    }
    if state
      .generations
      .first()
      .is_none_or(|g| g.start > request.from)
    {
      return Err(Code::AuditIntegrity);
    }
    // At most one entry per operation, even for a request
    // containing repeated permissions.
    let mut operations = HashSet::new();
    for op in request.operations {
      operations.insert(*op);
    }
    let mut search = Search {
      selection: Selection {
        from: request.from,
        to: request.to,
        operations,
        actors,
      },
      seen: HashMap::new(),
      bytes: 0,
    };
    for site in state.sites.keys() {
      self.permission(request, auth).await?;
      let mut batch = Batch::default();
      self
        .check_queue(&mut batch, *site, state.sites[site])
        .await?;
      for pending in self.snapshot(*site, &mut batch).await? {
        search.add(
          pending.record().clone(),
          pending.full().len(),
        )?;
      }
    }
    for (site, owner) in &state.sites {
      self.permission(request, auth).await?;
      let archive = match archive {
        Source::Local(local) => {
          search = local.read(*site, *owner, search).await?;
          continue;
        }
        Source::Custom(archive) => archive,
      };
      let mut failed = false;
      let mut visitor = |file: &'static str, line: &[u8]| {
        let result = original(file, line)
          .and_then(|row| search.add(row, line.len()));
        failed |= result.is_err();
        result
      };
      archive
        .read(
          *site,
          *owner,
          request.from,
          request.to,
          &mut visitor,
        )
        .await?;
      if failed {
        return Err(Code::AuditIntegrity);
      }
    }
    self.check_gaps(request.from, request.to).await?;
    Ok((search.results(), deadline))
  }

  pub(super) async fn recheck(
    &self,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
    archive: Source<'_>,
    frozen: &[u8],
    deadline: Option<u64>,
  ) -> Result<()> {
    self.permission(request, auth).await?;
    let (state, raw) = self.state().await?;
    if raw != frozen
      || self.validate_identity(&state, request).await?
        != deadline
    {
      return Err(Code::AuditIntegrity);
    }
    for g in &state.generations {
      if g.start <= request.to
        && g.end.is_none_or(|end| end > request.from)
      {
        self.key(KeySlot::Actor(g.id)).await?;
      }
    }
    self.check_gaps(request.from, request.to).await?;
    let at = self.now()?;
    state.check_coverage(request.from, request.to, at)?;
    let now = seconds(at)?;
    let ms = u64::try_from(at.millis())
      .map_err(|_| Code::AuditIntegrity)?;
    if deadline.is_some_and(|end| ms >= end)
      || now >= request.approval.expires_at
    {
      return Err(Code::AuditLookupDenied);
    }
    archive.check_lease()
  }

  /// 申請ごとに一回、全配送先を予約から先に照合する。
  /// 開示先は保護された管理経路に限定する。ページごとに
  /// 承認を再確認し、対応・仮名・他の行への参照を渡さない。
  pub async fn lookup(
    &self,
    ctx: &LogContext,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
    archive: &dyn Archive,
    page: impl FnMut(&[Record]) -> Result<()> + Send,
  ) -> Result<LookupResult> {
    self
      .lookup_checked(
        ctx,
        request,
        auth,
        Source::Custom(archive),
        page,
      )
      .await
      .map(Checked::result)
  }

  pub(super) async fn lookup_checked(
    &self,
    ctx: &LogContext,
    request: &Lookup<'_>,
    auth: &dyn Authorizer,
    archive: Source<'_>,
    mut page: impl FnMut(&[Record]) -> Result<()> + Send,
  ) -> Result<Checked> {
    self.context(ctx)?;
    ctx
      .clone()
      .quiet_db()
      .scope(async {
        let (state, frozen, start) =
          match self.begin_lookup(ctx, request, auth).await {
            Ok(start) => start,
            Err(code) => {
              ctx.observe_lookup_failure(code).await;
              return Err(code);
            }
          };
        let source = time::timeout(
          archive.search_limit(),
          self.search(request, auth, archive, &state),
        )
        .await
        .unwrap_or(Err(Code::AuditUnavailable));
        let checked = match source {
          Ok((rows, deadline)) => self
            .recheck(request, auth, archive, &frozen, deadline)
            .await
            .map(|_| (rows, deadline)),
          Err(code) => Err(code),
        };
        let stop = match &checked {
          Ok((rows, _)) => ctx
            .event(Event::AuditLookup, Level::Info)
            .stage(Stage::Stop)
            .outcome(Outcome::Success)
            .count(rows.len() as u32),
          Err(code) => {
            let (level, outcome) = lookup_failure(*code);
            ctx
              .event(Event::AuditLookup, level)
              .stage(Stage::Stop)
              .outcome(outcome)
              .code(*code)
          }
        }
        .reference(Relation::RelatedTo, start);
        let mut row = stop.build().map_err(|e| e.code())?;
        row.timestamp = self.now()?;
        let item =
          Prepared::from_record(row).map_err(|e| e.code())?;
        let mut batch = Batch::default();
        let deadline = match &checked {
          Ok((_, expiry)) => {
            compare(&mut batch, STATE, &frozen);
            Some(expiry.map_or(
              request.approval.expires_at,
              |t| {
                t.div_ceil(1000)
                  .min(request.approval.expires_at)
              },
            ))
          }
          Err(_) => None,
        };
        self.reserve(&mut batch, &item, false).await?;
        if !self.apply(batch, deadline).await? {
          return Err(Code::AuditUnavailable);
        }
        self.0.wake.notify_one();
        let (rows, expiry) = match checked {
          Ok(result) => result,
          Err(Code::AuditLookupDenied) => {
            return Err(Code::AuditLookupDenied);
          }
          Err(Code::AuditExpired) => {
            return Ok(Checked::Outside);
          }
          Err(_) => return Ok(Checked::Incomplete),
        };
        // The search stop is already durable. A later failure
        // belongs to release, even for an empty result.
        let release = async {
          if rows.is_empty() {
            self
              .recheck(request, auth, archive, &frozen, expiry)
              .await?;
          }
          for chunk in rows.chunks(100) {
            self
              .recheck(request, auth, archive, &frozen, expiry)
              .await?;
            page(chunk)?;
          }
          Ok(Checked::Ready {
            found: !rows.is_empty(),
            frozen,
            expiry,
          })
        }
        .await;
        if let Err(code) = release {
          ctx
            .observe_access_failure(Stage::Release, code)
            .await;
        }
        release
      })
      .await
  }
}
