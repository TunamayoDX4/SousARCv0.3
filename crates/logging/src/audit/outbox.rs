use super::*;
use std::collections::HashSet;

pub(super) fn prefix(site: DestinationId) -> String {
  format!("{PREFIX}pending/{}/", site.as_str())
}

fn ledger(site: DestinationId) -> String {
  format!("{PREFIX}queue/{}", site.as_str())
}

fn expiry(site: DestinationId) -> String {
  format!("{PREFIX}expiry/{}/", site.as_str())
}

fn gap(site: Option<DestinationId>, day: u64) -> String {
  let name =
    site.as_ref().map_or("unknown", DestinationId::as_str);
  format!("{PREFIX}gap/{name}/{day:010}")
}

#[derive(Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usage {
  rows: u64,
  bytes: u64,
}

impl Usage {
  fn add(&mut self, bytes: u64) -> Result<()> {
    self.rows =
      self.rows.checked_add(1).ok_or(Code::AuditIntegrity)?;
    self.bytes = self
      .bytes
      .checked_add(bytes)
      .ok_or(Code::AuditIntegrity)?;
    Ok(())
  }

  fn remove(&mut self, bytes: u64) -> Result<()> {
    self.rows =
      self.rows.checked_sub(1).ok_or(Code::AuditIntegrity)?;
    self.bytes = self
      .bytes
      .checked_sub(bytes)
      .ok_or(Code::AuditIntegrity)?;
    Ok(())
  }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Queue {
  owner: u64,
  revision: u64,
  stamp: Timestamp,
  normal: Usage,
  reserve: Usage,
}

impl Queue {
  fn bump(&mut self) -> Result<()> {
    self.revision = self
      .revision
      .checked_add(1)
      .ok_or(Code::AuditIntegrity)?;
    Ok(())
  }

  fn usage(&mut self, reserve: bool) -> &mut Usage {
    if reserve {
      &mut self.reserve
    } else {
      &mut self.normal
    }
  }
}

pub(super) struct Pending {
  pub item: Prepared,
  pub deadline: u64,
  reserve: bool,
}

impl Pending {
  fn expiry_key(&self, site: DestinationId) -> String {
    format!(
      "{}{:020}/{}",
      expiry(site),
      self.deadline,
      self.item.event_ref().id().as_str()
    )
  }

  fn encode(&self, key: &str) -> Vec<u8> {
    let mut bytes =
      Vec::with_capacity(42 + self.item.full().len());
    bytes.extend_from_slice(&[1, u8::from(self.reserve)]);
    bytes.extend_from_slice(&self.deadline.to_be_bytes());
    bytes.extend_from_slice(self.item.full());
    bytes
      .extend_from_slice(Self::digest(key, &bytes).as_bytes());
    bytes
  }

  fn digest(key: &str, bytes: &[u8]) -> blake3::Hash {
    blake3::Hasher::new()
      .update(key.as_bytes())
      .update(bytes)
      .finalize()
  }

  pub fn decode(
    site: DestinationId,
    key: &str,
    raw: &[u8],
  ) -> Result<Self> {
    let invalid = Code::AuditIntegrity;
    if raw.len() < 43
      || raw.len() > MAX_LINE + 42
      || raw[0] != 1
      || raw[1] > 1
    {
      return Err(invalid);
    }
    let (bytes, digest) = raw.split_at(raw.len() - 32);
    if Self::digest(key, bytes).as_bytes() != digest {
      return Err(invalid);
    }
    let deadline = u64::from_be_bytes(
      bytes[2..10].try_into().map_err(|_| invalid)?,
    );
    let row =
      Record::from_line(&bytes[10..]).map_err(|_| invalid)?;
    let start = seconds(row.timestamp)?;
    if row.service != Service::Authority
      || !row.category.is_audit()
      || key
        != format!(
          "{}{}",
          prefix(site),
          row.log_event_id.as_str()
        )
      || !(start + DAY..=start + DAY * 3650 + 1)
        .contains(&deadline)
      || (raw[1] == 1
        && !matches!(
          row.operation,
          Some(
            Operation::Logout
              | Operation::PatUpdate
              | Operation::PatRevoke
              | Operation::CredentialRemove
              | Operation::OauthRevoke
              | Operation::OauthReuse
              | Operation::IntegrationRevoke
              | Operation::DelegationRevoke
          )
        ))
    {
      return Err(invalid);
    }
    let item =
      Prepared::from_record(row).map_err(|_| invalid)?;
    if item.full() != &bytes[10..] {
      return Err(invalid);
    }
    Ok(Self {
      item,
      deadline,
      reserve: raw[1] == 1,
    })
  }
}

impl AuditHandle {
  pub(super) fn mark_gap(
    &self,
    batch: &mut Batch,
    at: Timestamp,
  ) -> Result<()> {
    batch.writes.push((
      gap(self.0.destination, seconds(at)? / DAY),
      Some(vec![1]),
    ));
    Ok(())
  }

  pub(super) async fn check_gaps(
    &self,
    from: Timestamp,
    to: Timestamp,
  ) -> Result<()> {
    let prefix = format!("{PREFIX}gap/");
    let rows = self
      .0
      .store
      .scan_limited(&prefix, 20_001)
      .await
      .map_err(|_| Code::DbUnavailable)?;
    if rows.len() > 20_000 {
      return Err(Code::AuditIntegrity);
    }
    for (key, value) in rows {
      let (_, day) =
        key.rsplit_once('/').ok_or(Code::AuditIntegrity)?;
      let day =
        day.parse::<u64>().map_err(|_| Code::AuditIntegrity)?;
      if value != [1]
        || (seconds(from)? / DAY..=seconds(to)? / DAY)
          .contains(&day)
      {
        return Err(Code::AuditIntegrity);
      }
    }
    Ok(())
  }

  async fn queue(
    &self,
    site: DestinationId,
  ) -> Result<(Queue, Vec<u8>)> {
    let raw = self
      .get(&ledger(site))
      .await?
      .ok_or(Code::AuditIntegrity)?;
    let queue: Queue = decode(&raw)?;
    if queue.stamp > self.now()? {
      return Err(Code::AuditIntegrity);
    }
    Ok((queue, raw))
  }

  pub(super) async fn check_queue(
    &self,
    batch: &mut Batch,
    site: DestinationId,
    owner: u64,
  ) -> Result<Timestamp> {
    let (queue, raw) = self.queue(site).await?;
    if queue.owner != owner {
      return Err(Code::AuditUnavailable);
    }
    compare(batch, &ledger(site), &raw);
    Ok(queue.stamp)
  }

  pub(super) async fn claim(
    &self,
    batch: &mut Batch,
    site: DestinationId,
    owner: u64,
    at: Timestamp,
  ) -> Result<()> {
    if owner == 1 {
      if self.get(&ledger(site)).await?.is_some()
        || !self
          .0
          .store
          .scan_limited(&prefix(site), 1)
          .await
          .map_err(|_| Code::DbUnavailable)?
          .is_empty()
      {
        return Err(Code::AuditIntegrity);
      }
      let queue = Queue {
        owner,
        stamp: at,
        revision: 0,
        normal: Usage::default(),
        reserve: Usage::default(),
      };
      insert(batch, ledger(site), encode(&queue)?);
    } else {
      let key = ledger(site);
      // A policy change already compared every destination's queue.
      let mut queue = if let Some((_, Some(raw))) =
        batch.checks.iter().find(|(k, _)| *k == key)
      {
        decode(raw)?
      } else {
        let (queue, raw) = self.queue(site).await?;
        compare(batch, &key, &raw);
        queue
      };
      if queue.owner != owner - 1 || queue.stamp > at {
        return Err(Code::AuditIntegrity);
      }
      queue.owner = owner;
      queue.stamp = at;
      batch.writes.push((key, Some(encode(&queue)?)));
    }
    Ok(())
  }

  pub(super) async fn reserve(
    &self,
    batch: &mut Batch,
    item: &Prepared,
    revoke: bool,
  ) -> Result<()> {
    let site =
      self.0.destination.ok_or(Code::AuditUnavailable)?;
    self
      .reserve_for(
        batch,
        item,
        revoke,
        site,
        self.0.owner,
        self.0.retention,
      )
      .await
  }

  pub(super) async fn reserve_for(
    &self,
    batch: &mut Batch,
    item: &Prepared,
    revoke: bool,
    site: DestinationId,
    owner: u64,
    retention: u64,
  ) -> Result<()> {
    let key = ledger(site);
    let mut queue = if let Some(pos) =
      batch.writes.iter().position(|(k, _)| *k == key)
    {
      let (_, value) = batch.writes.remove(pos);
      decode(&value.ok_or(Code::AuditIntegrity)?)?
    } else {
      let (queue, raw) = self.queue(site).await?;
      compare(batch, &key, &raw);
      queue
    };
    let row = item.record();
    if queue.owner != owner || row.timestamp < queue.stamp {
      return Err(Code::AuditUnavailable);
    }
    let now = seconds(row.timestamp)?;
    let prefix = expiry(site);
    if let Some((first, _)) = self
      .0
      .store
      .scan_limited(&prefix, 1)
      .await
      .map_err(|_| Code::DbUnavailable)?
      .first()
    {
      let deadline = first
        .strip_prefix(&prefix)
        .and_then(|s| s.split_once('/'))
        .and_then(|(s, _)| s.parse::<u64>().ok())
        .ok_or(Code::AuditIntegrity)?;
      if deadline <= now {
        return Err(Code::AuditExpired);
      }
      if deadline <= now + DAY {
        self.notice(Code::AuditBacklog);
      }
    } else if queue.normal.rows != 0 || queue.reserve.rows != 0
    {
      // 走査までの間に受領済みなら commit_before の比較で再試行する。
      if let Some((_, Some(expected))) =
        batch.checks.iter().find(|(k, _)| k == &key)
        && self.get(&key).await?.as_ref() == Some(expected)
      {
        return Err(Code::AuditIntegrity);
      }
    }
    let limits = self.0.limits;
    let mut pending = Pending {
      item: item.clone(),
      deadline: now
        + retention
        + u64::from(row.timestamp.millis() % 1000 != 0),
      reserve: false,
    };
    let path = format!(
      "{}{}",
      self::prefix(site),
      row.log_event_id.as_str()
    );
    let size = (42 + item.full().len()) as u64;
    let fits = |usage: &Usage, rows: u64, bytes: u64| {
      usage.rows < rows
        && usage
          .bytes
          .checked_add(size)
          .is_some_and(|n| n <= bytes)
    };
    if !fits(
      &queue.normal,
      limits.normal_rows,
      limits.normal_bytes,
    ) {
      if !revoke
        || !fits(
          &queue.reserve,
          limits.reserve_rows,
          limits.reserve_bytes,
        )
      {
        return Err(Code::AuditBacklog);
      }
      pending.reserve = true;
    }
    let (rows, bytes) = if pending.reserve {
      (limits.reserve_rows, limits.reserve_bytes)
    } else {
      (limits.normal_rows, limits.normal_bytes)
    };
    let usage = queue.usage(pending.reserve);
    usage.add(size)?;
    if usage.rows >= rows - rows / 5
      || usage.bytes >= bytes - bytes / 5
    {
      self.notice(Code::AuditBacklog);
    }
    queue.bump()?;
    queue.stamp = row.timestamp;
    batch.writes.push((key, Some(encode(&queue)?)));
    insert(batch, pending.expiry_key(site), vec![1]);
    let bytes = pending.encode(&path);
    insert(batch, path, bytes);
    Ok(())
  }

  pub(super) async fn store_event(
    &self,
    item: &Prepared,
  ) -> Result<()> {
    let mut batch = Batch::default();
    self.reserve(&mut batch, item, false).await?;
    if !self.apply(batch, None).await? {
      return Err(Code::AuditUnavailable);
    }
    self.0.wake.notify_one();
    Ok(())
  }

  // 予約の一貫したスナップショットと、同じ時点の件数・容量を照合。
  // 配送中の削除が重なったときは先に得た予約を捨てずに再照合する。
  pub(super) async fn snapshot(
    &self,
    site: DestinationId,
    batch: &mut Batch,
  ) -> Result<Vec<Prepared>> {
    let mut captured = HashMap::new();
    for _ in 0..RETRIES {
      let (queue, raw) = self.queue(site).await?;
      let rows = self
        .0
        .store
        .scan_limited(&prefix(site), 110_001)
        .await
        .map_err(|_| Code::DbUnavailable)?;
      if rows.len() > 110_000 {
        return Err(Code::AuditBacklog);
      }
      let mut normal = Usage::default();
      let mut reserve = Usage::default();
      let mut bytes = 0usize;
      for (path, value) in rows {
        let record = Pending::decode(site, &path, &value)?;
        bytes += value.len();
        if bytes > 288 << 20 {
          return Err(Code::AuditBacklog);
        }
        let usage = if record.reserve {
          &mut reserve
        } else {
          &mut normal
        };
        usage.add(value.len() as u64)?;
        let id = record.item.event_ref().id();
        if let Some(previous) =
          captured.insert(id, record.item.clone())
          && previous.full() != record.item.full()
        {
          return Err(Code::AuditIntegrity);
        }
      }
      if normal == queue.normal && reserve == queue.reserve {
        compare(batch, &ledger(site), &raw);
        return Ok(captured.into_values().collect());
      }
      if self.get(&ledger(site)).await? == Some(raw) {
        return Err(Code::AuditIntegrity);
      }
    }
    Err(Code::AuditUnavailable)
  }

  pub(super) async fn acknowledge(
    &self,
    path: &str,
    raw: &[u8],
    pending: &Pending,
    expired: bool,
  ) -> Result<()> {
    // The file write and sync have completed before we acquire this.
    let _guard = self.0.ledger.lock().await;
    let site =
      self.0.destination.ok_or(Code::AuditUnavailable)?;
    // 同期済みの原本は書き直さず、新しい予約との件数競合だけを
    // ここで再試行する。毎回、所有世代・予約内容・期限索引を照合し、
    // DB の結果が不明な場合は通常の再配送に委ねる。
    for _ in 0..RETRIES {
      let (mut queue, current) = self.queue(site).await?;
      if queue.owner != self.0.owner {
        return Err(Code::AuditUnavailable);
      }
      let mut batch = Batch::default();
      compare(&mut batch, &ledger(site), &current);
      compare(&mut batch, path, raw);
      let expiry = pending.expiry_key(site);
      compare(&mut batch, &expiry, &[1]);
      batch.writes.push((expiry, None));
      batch.writes.push((path.into(), None));
      queue.usage(pending.reserve).remove(raw.len() as u64)?;
      queue.bump()?;
      batch.writes.push((ledger(site), Some(encode(&queue)?)));
      if expired {
        let at = pending.item.record().timestamp;
        self.mark_gap(&mut batch, at)?;
        let key = format!(
          "{PREFIX}expired/{}/{}",
          site.as_str(),
          pending.item.event_ref().id().as_str()
        );
        insert(
          &mut batch,
          key,
          encode(&(at, 1u32, Code::AuditExpired))?,
        );
      }
      if self.apply(batch, None).await? {
        return Ok(());
      }
      if self.get(path).await?.as_deref() != Some(raw) {
        return Err(Code::AuditIntegrity);
      }
    }
    Err(Code::AuditUnavailable)
  }

  pub(super) async fn quarantine(
    &self,
    path: &str,
    raw: &[u8],
    max_retention: u64,
  ) -> Result<()> {
    let site =
      self.0.destination.ok_or(Code::AuditUnavailable)?;
    let (mut queue, current) = self.queue(site).await?;
    if queue.owner != self.0.owner {
      return Err(Code::AuditUnavailable);
    }
    let mut batch = Batch::default();
    compare(&mut batch, &ledger(site), &current);
    compare(&mut batch, path, raw);
    let id =
      random_id::<16, LogEventId>().map_err(|e| e.code())?;
    insert(
      &mut batch,
      format!(
        "{PREFIX}isolated/{}/{}",
        site.as_str(),
        id.as_str()
      ),
      raw.to_vec(),
    );
    batch.writes.push((path.into(), None));
    // 内容を信頼できないので残りの正本から容量と期限索引を再計算する。
    let rows = self
      .0
      .store
      .scan_limited(&prefix(site), 110_001)
      .await
      .map_err(|_| Code::DbUnavailable)?;
    if rows.len() > 110_000 {
      return Err(Code::AuditIntegrity);
    }
    let mut index = HashSet::new();
    queue.normal = Usage::default();
    queue.reserve = Usage::default();
    for (key, bytes) in rows {
      if key == path {
        continue;
      }
      if let Ok(pending) = Pending::decode(site, &key, &bytes) {
        queue.usage(pending.reserve).add(bytes.len() as u64)?;
        index.insert(pending.expiry_key(site));
      }
    }
    let expiries = self
      .0
      .store
      .scan_limited(&expiry(site), 110_001)
      .await
      .map_err(|_| Code::DbUnavailable)?;
    if expiries.len() > 110_000 {
      return Err(Code::AuditIntegrity);
    }
    for (key, value) in expiries {
      if !index.remove(&key) {
        compare(&mut batch, &key, &value);
        batch.writes.push((key, None));
      }
    }
    if !index.is_empty() {
      return Err(Code::AuditIntegrity);
    }
    queue.bump()?;
    batch.writes.push((ledger(site), Some(encode(&queue)?)));
    let at = self.now()?;
    // A corrupt reservation has no trustworthy date. Include guarantees
    // made before the current retention period was shortened.
    let first =
      seconds(at)?.saturating_sub(max_retention) / DAY;
    for day in first..=seconds(at)? / DAY {
      batch.writes.push((gap(Some(site), day), Some(vec![1])));
    }
    if !self.apply(batch, None).await? {
      return Err(Code::AuditUnavailable);
    }
    Ok(())
  }
}
