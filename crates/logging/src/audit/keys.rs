use super::*;
use std::collections::HashSet;
use zeroize::Zeroizing;

#[derive(Clone, Copy, Eq, PartialEq, Hash)]
pub enum KeySlot {
  Actor(KeyId),
  Mapping(KeyId),
}

/// 配備内で共通の排他。落ちた発行元のロックは自動解放する。
pub trait KeyStoreLock: Send + Sync {}

/// 保護領域の差替え境界。実装はキーのバイト列を出力せず、
/// 新規作成・隔離・削除を永続化してから成功を返す。
#[async_trait::async_trait]
pub trait KeyStore: Send + Sync {
  async fn lock(&self) -> Result<Box<dyn KeyStoreLock>>;
  async fn slots(&self) -> Result<Vec<KeySlot>>;
  async fn load(
    &self,
    slot: KeySlot,
    out: &mut [u8; 32],
  ) -> Result<()>;
  async fn create(
    &self,
    slot: KeySlot,
    key: &[u8; 32],
  ) -> Result<()>;
  async fn quarantine(&self, slot: KeySlot) -> Result<()>;
  async fn discard(&self, slot: KeySlot) -> Result<()>;
}

pub(super) struct Secret(pub(super) Zeroizing<[u8; 32]>);

impl Secret {
  fn generate() -> Result<Self> {
    let mut key = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *key).map_err(|_| Code::RngFailure)?;
    Ok(Self(key))
  }

  pub(super) fn actor(
    &self,
    user: VerifiedUser,
  ) -> Result<ActorHash> {
    blake3::keyed_hash(&self.0, user.0.as_bytes())
      .to_hex()
      .parse()
      .map_err(|_| Code::AuditIntegrity)
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
pub(super) struct FileKeys {
  data: std::path::PathBuf,
  // Preserve identity (including across rename/replacement) after
  // acquisition. Re-open separately for each short-lived exclusive lock.
  pinned: std::sync::OnceLock<crate::writer::fs::Directory>,
}

#[cfg(not(any(
  target_os = "linux",
  target_os = "macos",
  windows
)))]
pub(super) struct FileKeys;

impl FileKeys {
  pub(super) fn new(data: &Path) -> Self {
    #[cfg(any(
      target_os = "linux",
      target_os = "macos",
      windows
    ))]
    return Self {
      data: data.to_owned(),
      pinned: std::sync::OnceLock::new(),
    };
    #[cfg(not(any(
      target_os = "linux",
      target_os = "macos",
      windows
    )))]
    {
      let _ = data;
      Self
    }
  }
}

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod file {
  use super::*;
  use crate::writer::{Failure, fs::Directory};
  use std::io::{Read, Write};

  impl KeyStoreLock for Directory {}

  fn unavailable(_: Failure) -> Code {
    Code::AuditKeyFailed
  }

  fn name(slot: KeySlot) -> String {
    match slot {
      KeySlot::Actor(id) => format!("actor-{}", id.as_str()),
      KeySlot::Mapping(id) => {
        format!("mapping-{}", id.as_str())
      }
    }
  }

  fn checksum(slot: KeySlot, bytes: &[u8; 32]) -> blake3::Hash {
    blake3::keyed_hash(bytes, name(slot).as_bytes())
  }

  impl FileKeys {
    fn directory(&self) -> Result<&Directory> {
      let pinned =
        self.pinned.get().ok_or(Code::AuditKeyFailed)?;
      let current = Directory::open(&self.data)
        .and_then(|data| data.existing("log-keys"))
        .map_err(unavailable)?;
      if current.id().map_err(unavailable)?
        != pinned.id().map_err(unavailable)?
      {
        return Err(Code::AuditKeyFailed);
      }
      Ok(pinned)
    }
  }

  #[async_trait::async_trait]
  impl KeyStore for FileKeys {
    async fn lock(&self) -> Result<Box<dyn KeyStoreLock>> {
      let data =
        Directory::open(&self.data).map_err(unavailable)?;
      if self.pinned.get().is_none() {
        let dir =
          data.child("log-keys").map_err(unavailable)?;
        let _ = self.pinned.set(dir);
      }
      let mut lock =
        data.existing("log-keys").map_err(unavailable)?;
      if !lock.try_lock().map_err(unavailable)? {
        return Err(Code::AuditUnavailable);
      }
      if lock.id().map_err(unavailable)?
        != self.directory()?.id().map_err(unavailable)?
      {
        return Err(Code::AuditKeyFailed);
      }
      Ok(Box::new(lock))
    }

    async fn slots(&self) -> Result<Vec<KeySlot>> {
      let dir = self.directory()?;
      let mut slots = Vec::new();
      for filename in dir.names().map_err(unavailable)? {
        // Reject links and unexpected modes, including abandoned keys.
        dir
          .entry(&filename)
          .map_err(unavailable)?
          .ok_or(Code::AuditKeyFailed)?;
        if filename.starts_with("isolated-") {
          continue;
        }
        let (kind, id) = filename
          .split_once('-')
          .ok_or(Code::AuditKeyFailed)?;
        let id =
          id.parse().map_err(|_| Code::AuditKeyFailed)?;
        slots.push(match kind {
          "actor" => KeySlot::Actor(id),
          "mapping" => KeySlot::Mapping(id),
          _ => return Err(Code::AuditKeyFailed),
        });
      }
      Ok(slots)
    }

    async fn load(
      &self,
      slot: KeySlot,
      out: &mut [u8; 32],
    ) -> Result<()> {
      let mut f = self
        .directory()?
        .read(&name(slot))
        .map_err(unavailable)?;
      if f.metadata().map_err(|_| Code::AuditKeyFailed)?.len()
        != 64
      {
        return Err(Code::AuditKeyFailed);
      }
      let mut digest = [0u8; 32];
      f.read_exact(out)
        .and_then(|_| f.read_exact(&mut digest))
        .map_err(|_| Code::AuditKeyFailed)?;
      if checksum(slot, out) != digest {
        return Err(Code::AuditKeyFailed);
      }
      Ok(())
    }

    async fn create(
      &self,
      slot: KeySlot,
      key: &[u8; 32],
    ) -> Result<()> {
      let dir = self.directory()?;
      let mut file =
        dir.create(&name(slot)).map_err(unavailable)?;
      file
        .write_all(key)
        .and_then(|_| {
          file.write_all(checksum(slot, key).as_bytes())
        })
        .and_then(|_| file.sync_all())
        .map_err(|_| Code::AuditKeyFailed)?;
      dir.sync().map_err(unavailable)
    }

    async fn quarantine(&self, slot: KeySlot) -> Result<()> {
      let dir = self.directory()?;
      let name = name(slot);
      dir.read(&name).map_err(unavailable)?;
      dir
        .rename(&name, &format!("isolated-{name}"))
        .map_err(unavailable)
    }

    async fn discard(&self, slot: KeySlot) -> Result<()> {
      let dir = self.directory()?;
      let name = name(slot);
      dir.read(&name).map_err(unavailable)?;
      dir.remove(&name).map_err(unavailable)
    }
  }
}

#[cfg(not(any(
  target_os = "linux",
  target_os = "macos",
  windows
)))]
#[async_trait::async_trait]
impl KeyStore for FileKeys {
  async fn lock(&self) -> Result<Box<dyn KeyStoreLock>> {
    Err(Code::AuditKeyFailed)
  }
  async fn slots(&self) -> Result<Vec<KeySlot>> {
    Err(Code::AuditKeyFailed)
  }
  async fn load(
    &self,
    _: KeySlot,
    _: &mut [u8; 32],
  ) -> Result<()> {
    Err(Code::AuditKeyFailed)
  }
  async fn create(
    &self,
    _: KeySlot,
    _: &[u8; 32],
  ) -> Result<()> {
    Err(Code::AuditKeyFailed)
  }
  async fn quarantine(&self, _: KeySlot) -> Result<()> {
    Err(Code::AuditKeyFailed)
  }
  async fn discard(&self, _: KeySlot) -> Result<()> {
    Err(Code::AuditKeyFailed)
  }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Generation {
  pub id: KeyId,
  pub start: Timestamp,
  pub expires: u64,
  pub end: Option<Timestamp>,
  pub discard_after: u64,
  pub revoked: bool,
  pub discarded: bool,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct State {
  pub version: u8,
  pub mapping: KeyId,
  pub generations: Vec<Generation>,
  pub sites: HashMap<DestinationId, u64>,
  pub local: Option<DestinationId>,
  // The high-water mark protects key disposal, not query coverage.
  pub retention: u64,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  periods: Vec<Period>,
  pub stamp: Timestamp,
  pub snapshot_until: Option<Timestamp>,
  pub mapping_revision: u64,
  pub mapping_count: u64,
}

// The start is inclusive. A constant policy needs no additional state.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Period {
  from: Timestamp,
  seconds: u64,
}

impl State {
  pub(super) fn retention_at(&self, at: Timestamp) -> u64 {
    self
      .periods
      .iter()
      .rev()
      .find(|p| p.from <= at)
      .map_or(self.retention, |p| p.seconds)
  }

  // A shorter policy can expire in the middle of a query that starts
  // in a longer-lived period. Check the first instant of every overlap.
  pub(super) fn check_coverage(
    &self,
    from: Timestamp,
    to: Timestamp,
    now: Timestamp,
  ) -> Result<()> {
    let expired = |at: Timestamp, seconds: u64| {
      now.millis() - at.millis() >= seconds as i64 * 1000
    };
    if expired(from, self.retention_at(from))
      || self.periods.iter().any(|p| {
        from < p.from
          && p.from <= to
          && expired(p.from, p.seconds)
      })
    {
      return Err(Code::AuditExpired);
    }
    Ok(())
  }

  pub(super) fn change_retention(
    &mut self,
    at: Timestamp,
    seconds: u64,
  ) -> Result<()> {
    if self.retention_at(at) == seconds {
      return Ok(());
    }
    if self.periods.is_empty() {
      self.periods.push(Period {
        from: self
          .generations
          .first()
          .ok_or(Code::AuditIntegrity)?
          .start,
        seconds: self.retention,
      });
    }
    let previous = std::mem::take(&mut self.periods);
    let mut push = |from, seconds| {
      if self
        .periods
        .last()
        .is_none_or(|p| p.seconds != seconds)
      {
        self.periods.push(Period { from, seconds });
      }
    };
    for (i, p) in previous.iter().enumerate() {
      let end =
        previous.get(i + 1).map_or(at, |next| next.from);
      if p.from >= end {
        continue;
      }
      // Keep old promises. On extension, only records still covered
      // at this restart can benefit. Expired history stays expired.
      let live = at.millis() - p.seconds as i64 * 1000 + 1;
      // A different destination may still be pruning on its old
      // schedule. It cannot promise a retroactive extension here.
      if self.sites.len() > 1
        || seconds <= p.seconds
        || live >= end.millis()
      {
        push(p.from, p.seconds);
      } else {
        if live > p.from.millis() {
          push(p.from, p.seconds);
        }
        let start =
          Timestamp::from_millis(live.max(p.from.millis()))
            .map_err(|_| Code::AuditIntegrity)?;
        push(start, seconds);
      }
    }
    push(at, seconds);
    self.retention = self.retention.max(seconds);
    if self.periods.len() == 1
      && self.periods[0].seconds == self.retention
    {
      self.periods.clear();
    }
    Ok(())
  }

  pub fn current(&self) -> Result<&Generation> {
    self.generations.last().ok_or(Code::AuditIntegrity)
  }

  pub fn validate(&self) -> Result<()> {
    if self.version != 1
      || self.sites.is_empty()
      || self.retention < DAY
      || self.retention > DAY * 3650
      || !self.retention.is_multiple_of(DAY)
      || self
        .local
        .is_some_and(|id| !self.sites.contains_key(&id))
      || self.current()?.end.is_some()
      || self.current()?.discarded
      || self.current()?.start > self.stamp
    {
      return Err(Code::AuditIntegrity);
    }
    let mut previous = None;
    for p in &self.periods {
      if !(DAY..=self.retention).contains(&p.seconds)
        || !p.seconds.is_multiple_of(DAY)
        || p.from > self.stamp
        || previous
          .map_or(p.from != self.generations[0].start, |t| {
            t >= p.from
          })
      {
        return Err(Code::AuditIntegrity);
      }
      previous = Some(p.from);
    }
    let mut used = HashSet::new();
    for (i, g) in self.generations.iter().enumerate() {
      if !used.insert(g.id)
        || g.id == self.mapping
        || g.end != self.generations.get(i + 1).map(|n| n.start)
        || g.end.is_some_and(|end| end < g.start)
        || g.expires <= seconds(g.start)?
        || g.discard_after < g.expires
      {
        return Err(Code::AuditIntegrity);
      }
    }
    Ok(())
  }
}

impl AuditHandle {
  pub(super) async fn key(
    &self,
    slot: KeySlot,
  ) -> Result<Secret> {
    let mut key = Secret(Zeroizing::new([0; 32]));
    self.0.keys.load(slot, &mut key.0).await?;
    Ok(key)
  }

  pub(super) async fn state(&self) -> Result<(State, Vec<u8>)> {
    let raw =
      self.get(STATE).await?.ok_or(Code::AuditUnavailable)?;
    let state: State = decode(&raw)?;
    state.validate()?;
    if state
      .sites
      .get(&self.0.destination.ok_or(Code::AuditUnavailable)?)
      != Some(&self.0.owner)
      || state.retention_at(state.stamp) != self.0.retention
      || state.stamp > self.now()?
    {
      return Err(Code::AuditUnavailable);
    }
    Ok((state, raw))
  }

  fn generation(
    &self,
    id: KeyId,
    start: Timestamp,
    retention: u64,
  ) -> Result<Generation> {
    let expires = seconds(start)?
      + u64::from(self.0.policy.key_rotation_days) * DAY;
    Ok(Generation {
      id,
      start,
      expires,
      end: None,
      discard_after: expires + retention,
      revoked: false,
      discarded: false,
    })
  }

  async fn prepare_key(&self, state: &State) -> Result<KeyId> {
    for _ in 0..RETRIES {
      let id: KeyId =
        random_id::<8, _>().map_err(|e| e.code())?;
      if id != state.mapping
        && !state.generations.iter().any(|g| g.id == id)
      {
        self
          .0
          .keys
          .create(KeySlot::Actor(id), &Secret::generate()?.0)
          .await?;
        return Ok(id);
      }
    }
    Err(Code::RngFailure)
  }

  // Compare all issuer queues in the transaction that changes the
  // policy or key. The new period must start after every reservation.
  async fn next_period(
    &self,
    state: &State,
    batch: &mut Batch,
  ) -> Result<Timestamp> {
    let mut latest = state.current()?.start;
    for (site, owner) in &state.sites {
      latest = latest
        .max(self.check_queue(batch, *site, *owner).await?);
    }
    let mut at = self.now()?;
    if at == latest {
      tokio::time::sleep(std::time::Duration::from_millis(1))
        .await;
      at = self.now()?;
    }
    if at <= latest || at < state.stamp {
      return Err(Code::AuditIntegrity);
    }
    Ok(at)
  }

  pub(super) async fn start(
    &self,
  ) -> Result<(DestinationId, u64)> {
    let _lock = self.0.keys.lock().await?;
    let raw = self.get(STATE).await?;
    let slots = self.0.keys.slots().await?;
    let mut at = self.now()?;
    let mut batch = Batch::default();
    let mut state = if let Some(raw) = raw {
      let state: State = decode(&raw)?;
      state.validate()?;
      if at < state.stamp {
        return Err(Code::AuditIntegrity);
      }
      compare(&mut batch, STATE, &raw);
      self.key(KeySlot::Mapping(state.mapping)).await?;
      for slot in slots {
        match slot {
          KeySlot::Mapping(id) if id == state.mapping => {}
          KeySlot::Actor(id)
            if state
              .generations
              .iter()
              .any(|g| g.id == id && !g.discarded) => {}
          _ => self.0.keys.quarantine(slot).await?,
        }
      }
      state
    } else {
      if !slots.is_empty()
        || !self
          .0
          .store
          .scan_limited(PREFIX, 1)
          .await
          .map_err(|_| Code::DbUnavailable)?
          .is_empty()
      {
        return Err(Code::AuditKeyFailed);
      }
      let mapping =
        random_id::<8, _>().map_err(|e| e.code())?;
      self
        .0
        .keys
        .create(
          KeySlot::Mapping(mapping),
          &Secret::generate()?.0,
        )
        .await?;
      let mut state = State {
        version: 1,
        mapping,
        generations: Vec::new(),
        sites: HashMap::new(),
        local: None,
        retention: self.0.retention,
        periods: Vec::new(),
        stamp: at,
        snapshot_until: None,
        mapping_revision: 0,
        mapping_count: 0,
      };
      let id = self.prepare_key(&state).await?;
      state.generations.push(self.generation(
        id,
        at,
        state.retention,
      )?);
      batch.checks.push((STATE.into(), None));
      state
    };
    let site = match self.0.destination.or(state.local) {
      Some(site) => site,
      None => {
        let site = DestinationId::generate()?;
        state.local = Some(site);
        site
      }
    };
    if state.retention_at(at) != self.0.retention {
      at = self.next_period(&state, &mut batch).await?;
    }
    let owner = state
      .sites
      .get(&site)
      .copied()
      .unwrap_or(0)
      .checked_add(1)
      .ok_or(Code::AuditIntegrity)?;
    state.sites.insert(site, owner);
    state.change_retention(at, self.0.retention)?;
    for g in &mut state.generations {
      if !g.discarded {
        g.discard_after =
          g.discard_after.max(g.expires + state.retention);
      }
    }
    state.stamp = at;
    self.claim(&mut batch, site, owner, at).await?;
    if batch
      .checks
      .iter()
      .any(|(k, v)| k == STATE && v.is_none())
    {
      let item = self.rotation_record(
        Reason::Initial,
        None,
        Some(state.current()?.id),
        at,
      )?;
      self
        .reserve_for(
          &mut batch,
          &item,
          false,
          site,
          owner,
          state.retention,
        )
        .await?;
    }
    batch.writes.push((STATE.into(), Some(encode(&state)?)));
    if !self.apply(batch, None).await? {
      return Err(Code::AuditUnavailable);
    }
    Ok((site, owner))
  }

  fn rotation_record(
    &self,
    reason: Reason,
    old: Option<KeyId>,
    new: Option<KeyId>,
    at: Timestamp,
  ) -> Result<Prepared> {
    let ctx = self.0.logger.root().map_err(|e| e.code())?;
    let mut wrapper = ctx.event(
      Event::KeyRotation,
      if new.is_some() {
        Level::Info
      } else {
        Level::Error
      },
    );
    wrapper = if new.is_some() {
      wrapper.outcome(Outcome::Success)
    } else {
      wrapper
        .outcome(Outcome::Failure)
        .code(Code::AuditKeyFailed)
    };
    let mut row = wrapper.build().map_err(|e| e.code())?;
    row.timestamp = at;
    row.reason = Some(reason);
    row.previous_key_id = old;
    row.next_key_id = new;
    Prepared::from_record(row).map_err(|e| e.code())
  }

  pub(super) async fn active(
    &self,
  ) -> Result<(State, Vec<u8>, Secret)> {
    let (mut state, mut raw) = self.state().await?;
    let g = state.current()?;
    if g.revoked {
      return Err(Code::AuditKeyFailed);
    }
    let now = seconds(self.now()?)?;
    if now >= g.expires
      || now
        >= seconds(g.start)?
          + u64::from(self.0.policy.key_rotation_days) * DAY
    {
      self.rotate(Reason::Scheduled).await?;
      (state, raw) = self.state().await?;
    }
    let g = state.current()?;
    if g.revoked || seconds(self.now()?)? >= g.expires {
      return Err(Code::AuditKeyFailed);
    }
    self.key(KeySlot::Mapping(state.mapping)).await?;
    let key = self.key(KeySlot::Actor(g.id)).await?;
    Ok((state, raw, key))
  }

  /// 管理側が鍵管理権限を確認してから呼ぶ。緊急交代では
  /// 新鍵の準備前に旧世代を停止し、失敗しても再開しない。
  pub async fn rotate(&self, reason: Reason) -> Result<KeyId> {
    if reason == Reason::Initial {
      return Err(Code::AuditIntegrity);
    }
    let (state, _) = self.state().await?;
    let old = state.current()?.id;
    let result = async {
      if reason == Reason::Emergency {
        self.suspend(old).await?;
      }
      self.rotate_inner(reason, old).await
    }
    .await;
    if let Err(code) = result {
      self.notice(code);
      if code != Code::DbResultUnknown
        && let Ok(at) = self.now()
        && let Ok(item) =
          self.rotation_record(reason, Some(old), None, at)
        && self.store_event(&item).await.is_err()
      {
        self.notice(Code::AuditKeyFailed);
      }
    }
    result
  }

  async fn suspend(&self, old: KeyId) -> Result<()> {
    for _ in 0..RETRIES {
      let (mut state, raw) = self.state().await?;
      if state.current()?.id != old {
        return Err(Code::AuditUnavailable);
      }
      if state.current()?.revoked {
        return Ok(());
      }
      state
        .generations
        .last_mut()
        .ok_or(Code::AuditIntegrity)?
        .revoked = true;
      state.stamp = self.now()?;
      let mut batch = Batch::default();
      compare(&mut batch, STATE, &raw);
      batch.writes.push((STATE.into(), Some(encode(&state)?)));
      if self.apply(batch, None).await? {
        return Ok(());
      }
    }
    Err(Code::AuditUnavailable)
  }

  async fn rotate_inner(
    &self,
    reason: Reason,
    old: KeyId,
  ) -> Result<KeyId> {
    let _lock = self.0.keys.lock().await?;
    let (mut state, raw) = self.state().await?;
    let at = self.now()?;
    let current = state.current()?;
    if current.id != old {
      return if reason == Reason::Scheduled {
        Ok(current.id)
      } else {
        Err(Code::AuditUnavailable)
      };
    }
    if reason == Reason::Scheduled
      && seconds(at)? < current.expires
      && seconds(at)?
        < seconds(current.start)?
          + u64::from(self.0.policy.key_rotation_days) * DAY
    {
      return Ok(old);
    }
    if reason != Reason::Emergency {
      if current.revoked {
        return Err(Code::AuditKeyFailed);
      }
      self.key(KeySlot::Actor(old)).await?;
    }
    self.key(KeySlot::Mapping(state.mapping)).await?;
    let id = self.prepare_key(&state).await?;
    let mut batch = Batch::default();
    compare(&mut batch, STATE, &raw);
    let at = self.next_period(&state, &mut batch).await?;
    state
      .generations
      .last_mut()
      .ok_or(Code::AuditIntegrity)?
      .end = Some(at);
    state.generations.push(self.generation(
      id,
      at,
      state.retention,
    )?);
    state.stamp = at;
    let item =
      self.rotation_record(reason, Some(old), Some(id), at)?;
    self.reserve(&mut batch, &item, false).await?;
    batch.writes.push((STATE.into(), Some(encode(&state)?)));
    if !self
      .apply(batch, Some(state.current()?.expires))
      .await?
    {
      return Err(Code::AuditUnavailable);
    }
    self.0.wake.notify_one();
    Ok(id)
  }

  /// バックアップの復元可能期間を照合した管理側だけが呼ぶ。
  /// restore_before は復元対象から除外済みの上限。
  pub async fn discard_retired(
    &self,
    restore_before: Timestamp,
  ) -> Result<usize> {
    let _lock = self.0.keys.lock().await?;
    let (mut state, raw) = self.state().await?;
    let now = self.now()?;
    let mut remove = Vec::new();
    for g in &mut state.generations {
      if !g.discarded
        && g.end.is_some_and(|end| end <= restore_before)
        && seconds(now)? >= g.discard_after
      {
        remove.push(g.id);
        g.discarded = true;
      }
    }
    if remove.is_empty() {
      return Ok(0);
    }
    let mut batch = Batch::default();
    compare(&mut batch, STATE, &raw);
    for site in state.sites.keys() {
      let rows = self.snapshot(*site, &mut batch).await?;
      if rows.iter().any(|r| {
        r.record().key_id.is_some_and(|id| remove.contains(&id))
      }) {
        return Err(Code::AuditBacklog);
      }
    }
    state.stamp = now;
    batch.writes.push((STATE.into(), Some(encode(&state)?)));
    if !self.apply(batch, None).await? {
      return Err(Code::AuditUnavailable);
    }
    for id in &remove {
      self.0.keys.discard(KeySlot::Actor(*id)).await?;
    }
    Ok(remove.len())
  }
}
