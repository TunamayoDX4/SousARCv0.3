use super::*;
use aws_lc_rs::aead::{
  AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey,
};
use keys::{Secret, State};
use zeroize::Zeroizing;

const MAPPINGS: &str = "logging/authority/v1/mapping/";
const MAX_MAPPINGS: usize = 100_000;

/// 正本のログイン ID と、その割当てを開始した UTC 時刻。
/// 旧アカウントの開始が不明な場合は確定済みの有効区間だけを使う。
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Identity<'a> {
  pub user: VerifiedUser,
  pub login: &'a str,
  pub since: Timestamp,
}

fn valid_id(login: &str) -> bool {
  (1..=32).contains(&login.len())
    && login.bytes().all(|b| {
      b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')
    })
}

/// 保守対象をプロセス引数から分離する。表示・診断用の型には変換しない。
pub struct MaintenanceOwner(Zeroizing<String>);

impl MaintenanceOwner {
  #[cfg(any(
    target_os = "linux",
    target_os = "macos",
    windows
  ))]
  pub fn read(data: &Path) -> Result<Self> {
    use crate::writer::fs::Directory;
    const DENIED: Code = Code::AuditLookupDenied;
    let dir = Directory::open(data)
      .and_then(|dir| dir.existing("log-admin"))
      .map_err(|_| DENIED)?;
    let entry =
      dir.entry("owner").map_err(|_| DENIED)?.ok_or(DENIED)?;
    let bytes = Zeroizing::new(
      dir.read_bytes("owner", 33).map_err(|_| DENIED)?,
    );
    dir
      .verify("owner", entry.id, entry.len)
      .map_err(|_| DENIED)?;
    let value =
      std::str::from_utf8(&bytes).map_err(|_| DENIED)?;
    let id = value.strip_suffix('\n').unwrap_or(value);
    if entry.len != bytes.len() as u64 || !valid_id(id) {
      return Err(DENIED);
    }
    Ok(Self(Zeroizing::new(id.to_owned())))
  }

  #[cfg(not(any(
    target_os = "linux",
    target_os = "macos",
    windows
  )))]
  pub fn read(_: &Path) -> Result<Self> {
    Err(Code::AuthDenied)
  }

  pub fn as_str(&self) -> &str {
    &self.0
  }
}

struct Binding {
  user: VerifiedUser,
  login: Zeroizing<String>,
  since: Timestamp,
  until: Option<Timestamp>,
  deleted: Option<Timestamp>,
  history: Option<Timestamp>,
  expires: Option<u64>,
}

impl Binding {
  fn new(identity: Identity<'_>) -> Result<Self> {
    if !valid_id(identity.login) {
      return Err(Code::AuditIntegrity);
    }
    Ok(Self {
      user: identity.user,
      login: Zeroizing::new(identity.login.to_owned()),
      since: identity.since,
      until: None,
      deleted: None,
      history: None,
      expires: None,
    })
  }

  fn matches(&self, identity: Identity<'_>) -> bool {
    self.user == identity.user
      && self.login.as_str() == identity.login
      && self.since == identity.since
  }

  fn encode(&self) -> Zeroizing<Vec<u8>> {
    let mut buf = Zeroizing::new(Vec::with_capacity(88));
    buf.extend_from_slice(self.user.0.as_bytes());
    for at in
      [Some(self.since), self.until, self.deleted, self.history]
    {
      buf.extend_from_slice(
        &at.map_or(i64::MIN, Timestamp::millis).to_be_bytes(),
      );
    }
    buf.extend_from_slice(self.login.as_bytes());
    buf
  }

  fn decode(raw: &[u8], expires: Option<u64>) -> Result<Self> {
    let invalid = Code::AuditIntegrity;
    if !(49..=80).contains(&raw.len()) {
      return Err(invalid);
    }
    let at = |pos: usize| {
      let ms = i64::from_be_bytes(
        raw[pos..pos + 8].try_into().map_err(|_| invalid)?,
      );
      if ms == i64::MIN {
        Ok(None)
      } else {
        Timestamp::from_millis(ms)
          .map(Some)
          .map_err(|_| invalid)
      }
    };
    let login =
      std::str::from_utf8(&raw[48..]).map_err(|_| invalid)?;
    let mut binding = Self::new(Identity {
      user: VerifiedUser::new(
        Uuid::from_slice(&raw[..16]).map_err(|_| invalid)?,
      )?,
      login,
      since: at(16)?.ok_or(invalid)?,
    })?;
    binding.until = at(24)?;
    binding.deleted = at(32)?;
    binding.history = at(40)?;
    binding.expires = expires;
    if binding.until.is_some() != expires.is_some()
      || binding.until.is_some_and(|t| t <= binding.since)
      || binding.deleted.is_some() != binding.history.is_some()
      || binding.deleted.is_some_and(|t| {
        binding.until.is_none_or(|end| end > t)
      })
    {
      return Err(invalid);
    }
    Ok(binding)
  }
}

fn cipher(secret: &Secret) -> Result<LessSafeKey> {
  UnboundKey::new(&AES_256_GCM, &*secret.0)
    .map(LessSafeKey::new)
    .map_err(|_| Code::AuditKeyFailed)
}

fn aad(path: &str, header: &[u8]) -> Vec<u8> {
  let mut bytes = path.as_bytes().to_vec();
  bytes.extend_from_slice(header);
  bytes
}

fn decrypt(
  key: &LessSafeKey,
  id: KeyId,
  path: &str,
  raw: &[u8],
) -> Result<Binding> {
  let invalid = Code::AuditIntegrity;
  if !(102..=133).contains(&raw.len())
    || raw[0] != 1
    || &raw[1..17] != id.as_str().as_bytes()
    || path
      .strip_prefix(MAPPINGS)
      .and_then(|id| id.parse::<LogEventId>().ok())
      .is_none()
  {
    return Err(invalid);
  }
  let deadline = u64::from_be_bytes(
    raw[17..25].try_into().map_err(|_| invalid)?,
  );
  let nonce = Nonce::assume_unique_for_key(
    raw[25..37].try_into().map_err(|_| invalid)?,
  );
  let mut bytes = Zeroizing::new(raw[37..].to_vec());
  let decoded = key
    .open_in_place(
      nonce,
      Aad::from(aad(path, &raw[..37])),
      &mut bytes,
    )
    .map_err(|_| invalid)?;
  Binding::decode(decoded, (deadline != 0).then_some(deadline))
}

impl AuditHandle {
  /// AEAD を呼ぶ前に nonce を永続確保する。業務の比較不成立でも
  /// 同じ nonce を再使用しない。
  async fn nonce(&self, id: KeyId) -> Result<[u8; 12]> {
    for _ in 0..RETRIES {
      let mut bytes = [0; 12];
      getrandom::fill(&mut bytes)
        .map_err(|_| Code::RngFailure)?;
      let mut batch = Batch::default();
      let name = blake3::hash(&bytes).to_hex();
      insert(
        &mut batch,
        format!("{PREFIX}nonce/{}/{name}", id.as_str()),
        vec![1],
      );
      if self
        .apply(batch, None)
        .await
        .map_err(|_| Code::AuditUnavailable)?
      {
        return Ok(bytes);
      }
    }
    Err(Code::RngFailure)
  }

  async fn seal(
    &self,
    key: &LessSafeKey,
    id: KeyId,
    binding: &Binding,
  ) -> Result<(String, Vec<u8>)> {
    let record =
      random_id::<16, LogEventId>().map_err(|e| e.code())?;
    let path = format!("{MAPPINGS}{}", record.as_str());
    let nonce = self.nonce(id).await?;
    let mut header = vec![1];
    header.extend_from_slice(id.as_str().as_bytes());
    header.extend_from_slice(
      &binding.expires.unwrap_or(0).to_be_bytes(),
    );
    header.extend_from_slice(&nonce);
    let mut bytes = binding.encode();
    key
      .seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::from(aad(&path, &header)),
        &mut *bytes,
      )
      .map_err(|_| Code::AuditKeyFailed)?;
    header.extend_from_slice(&bytes);
    Ok((path, header))
  }

  async fn bindings(
    &self,
    state: &State,
    key: &LessSafeKey,
  ) -> Result<Vec<(String, Vec<u8>, Binding)>> {
    let rows = self
      .0
      .store
      .scan_limited(MAPPINGS, MAX_MAPPINGS + 1)
      .await
      .map_err(|_| Code::DbUnavailable)?;
    if rows.len() > MAX_MAPPINGS
      || rows.len() as u64 != state.mapping_count
    {
      return Err(Code::AuditIntegrity);
    }
    rows
      .into_iter()
      .map(|(path, raw)| {
        let binding = decrypt(key, state.mapping, &path, &raw)?;
        Ok((path, raw, binding))
      })
      .collect()
  }

  pub(super) async fn map_change(
    &self,
    batch: &mut Batch,
    change: &Change<'_>,
    state: &State,
    at: Timestamp,
  ) -> Result<()> {
    if let Change::Register(user, login) = *change {
      let key = cipher(
        &self.key(KeySlot::Mapping(state.mapping)).await?,
      )?;
      for (_, _, binding) in self.bindings(state, &key).await? {
        if binding.user == user
          || (binding.login.as_str() == login
            && binding.until.is_none_or(|end| end > at))
        {
          return Err(Code::AuditIntegrity);
        }
      }
      let identity = Identity {
        user,
        login,
        since: at,
      };
      let (path, raw) = self
        .seal(&key, state.mapping, &Binding::new(identity)?)
        .await?;
      insert(batch, path, raw);
      return Self::update_count(
        batch,
        state,
        state.mapping_count + 1,
      );
    }
    let (old, next) = match *change {
      Change::Rename(old, new)
        if valid_id(new) && old.login != new =>
      {
        (old, Some(new))
      }
      Change::Delete(old) => (old, None),
      Change::Rename(..) => return Err(Code::AuditIntegrity),
      _ => return Ok(()),
    };
    if old.since >= at {
      return Err(Code::AuditIntegrity);
    }
    let key = cipher(
      &self.key(KeySlot::Mapping(state.mapping)).await?,
    )?;
    let rows = self.bindings(state, &key).await?;
    let now = u64::try_from(at.millis())
      .map_err(|_| Code::AuditIntegrity)?;
    let history = Timestamp::from_millis(
      at.millis()
        - i64::from(self.0.policy.pre_delete_history_days)
          * 86_400_000,
    )
    .map_err(|_| Code::AuditIntegrity)?;
    let mut current = Binding::new(old)?;
    let mut count = state.mapping_count;
    let mut found = false;
    let deadline = now
      + u64::from(self.0.policy.deleted_lookup_days)
        * DAY
        * 1000;
    for (path, raw, mut binding) in rows {
      if binding.until.is_none()
        && (binding.user == old.user
          || binding.login.as_str() == old.login)
      {
        if !binding.matches(old) || found {
          return Err(Code::AuditIntegrity);
        }
        found = true;
      } else if binding.until.is_none()
        && next == Some(binding.login.as_str())
      {
        return Err(Code::AuditIntegrity);
      } else if binding.user != old.user
        || next.is_some()
        || binding.expires.is_some_and(|t| t <= now)
        || binding.until.is_none_or(|end| end <= history)
      {
        continue;
      } else {
        binding.deleted = Some(at);
        binding.history = Some(history);
        binding.expires = Some(deadline);
        let (path, bytes) =
          self.seal(&key, state.mapping, &binding).await?;
        insert(batch, path, bytes);
        count += 1;
      }
      compare(batch, &path, &raw);
      batch.writes.push((path, None));
      count -= 1;
    }
    current.until = Some(at);
    if let Some(login) = next {
      current.expires = Some(
        now
          + u64::from(self.0.policy.pre_delete_history_days)
            * DAY
            * 1000,
      );
      let new = Binding::new(Identity {
        login,
        user: old.user,
        since: at,
      })?;
      let (path, bytes) =
        self.seal(&key, state.mapping, &new).await?;
      insert(batch, path, bytes);
      count += 1;
    } else {
      current.deleted = Some(at);
      current.history = Some(history);
      current.expires = Some(deadline);
    }
    let (path, bytes) =
      self.seal(&key, state.mapping, &current).await?;
    insert(batch, path, bytes);
    Self::update_count(batch, state, count + 1)
  }

  fn update_count(
    batch: &mut Batch,
    state: &State,
    count: u64,
  ) -> Result<()> {
    let mut updated = state.clone();
    updated.mapping_revision = updated
      .mapping_revision
      .checked_add(1)
      .ok_or(Code::AuditIntegrity)?;
    updated.mapping_count = count;
    if updated.mapping_count > MAX_MAPPINGS as u64 {
      return Err(Code::AuditUnavailable);
    }
    batch
      .writes
      .push((STATE.into(), Some(encode(&updated)?)));
    Ok(())
  }

  pub(super) async fn cleanup_mappings(&self) -> Result<()> {
    let (mut state, raw) = self.state().await?;
    let key = cipher(
      &self.key(KeySlot::Mapping(state.mapping)).await?,
    )?;
    let now = u64::try_from(self.now()?.millis())
      .map_err(|_| Code::AuditIntegrity)?;
    let mut batch = Batch::default();
    for (path, raw, binding) in
      self.bindings(&state, &key).await?
    {
      if binding.expires.is_some_and(|end| now >= end) {
        compare(&mut batch, &path, &raw);
        batch.writes.push((path, None));
        state.mapping_count -= 1;
      }
    }
    if !batch.writes.is_empty() {
      compare(&mut batch, STATE, &raw);
      state.mapping_revision = state
        .mapping_revision
        .checked_add(1)
        .ok_or(Code::AuditIntegrity)?;
      batch.writes.push((STATE.into(), Some(encode(&state)?)));
      if !self.apply(batch, None).await? {
        return Err(Code::AuditUnavailable);
      }
    }
    Ok(())
  }

  pub(super) async fn validate_identity(
    &self,
    state: &State,
    query: &Lookup<'_>,
  ) -> Result<Option<u64>> {
    let subject = query.subject;
    let id = subject.identity;
    if !valid_id(id.login)
      || id.since > subject.at
      || subject.at > self.now()?
      || (subject.until.is_none() && query.from < id.since)
      || subject.until.is_some_and(|end| subject.at >= end)
    {
      return Err(Code::AuditLookupDenied);
    }
    let key = cipher(
      &self.key(KeySlot::Mapping(state.mapping)).await?,
    )?;
    let now = u64::try_from(self.now()?.millis())
      .map_err(|_| Code::AuditIntegrity)?;
    let mut match_found = None;
    let mut known = false;
    for (_, _, binding) in self.bindings(state, &key).await? {
      if binding.expires.is_some_and(|end| end <= now) {
        continue;
      }
      if binding.user == id.user
        && binding.deleted.is_some()
        && subject.until.is_none()
      {
        return Err(Code::AuditLookupDenied);
      }
      known |= binding.user == id.user
        || binding.login.as_str() == id.login;
      if binding.login.as_str() == id.login
        && binding.since <= subject.at
        && binding.until.is_none_or(|end| subject.at < end)
      {
        // A live account can prove a shorter interval than the
        // encrypted assignment. Closed assignments and mutations
        // still require both original boundaries.
        let live_subset = subject.until.is_none()
          && binding.user == id.user
          && binding.since <= id.since;
        if !(binding.matches(id) || live_subset)
          || binding.until != subject.until
          || match_found.is_some()
        {
          return Err(Code::AuditLookupDenied);
        }
        match_found = Some(binding);
      }
    }
    match match_found {
      Some(binding) => {
        if let Some(deleted) = binding.deleted
          && (query.from
            < binding.history.ok_or(Code::AuditIntegrity)?
            || query.to > deleted)
        {
          return Err(Code::AuditExpired);
        }
        Ok(binding.expires)
      }
      // Only unmapped legacy accounts may rely solely on repeated
      // authorizer checks against the live account and approval.
      None if subject.until.is_none() && !known => Ok(None),
      None if subject.until.is_none() => {
        Err(Code::AuditLookupDenied)
      }
      None => Err(Code::AuditExpired),
    }
  }
}
