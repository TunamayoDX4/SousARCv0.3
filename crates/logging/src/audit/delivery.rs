use super::*;
use outbox::Pending;
use std::time::Duration;
use tokio::{sync::watch, time};

const CHUNK: usize = 32;

#[derive(Debug, Default)]
pub struct Delivery {
  pub delivered: usize,
  pub expired: usize,
  pub isolated: usize,
  pub more: bool,
}

impl AuditHandle {
  /// 初回・毎時の鍵と期限の再検査。期限切れの対応は
  /// 鍵障害中でも論理的に除外する。
  pub async fn maintain(&self) -> Result<()> {
    let ctx = self.0.logger.root().map_err(|e| e.code())?;
    ctx
      .quiet_db()
      .scope(async {
        let active = self.active().await;
        self.cleanup_mappings().await?;
        active.map(|_| ())
      })
      .await
  }

  /// 同期受領に成功した分だけ比較削除する。中断時は
  /// 元の通常行を次の実行で再送する。
  pub async fn deliver_once(&self) -> Result<Delivery> {
    let _guard = self.0.delivery.lock().await;
    let ctx = self.0.logger.root().map_err(|e| e.code())?;
    ctx.scope(storage::internal(self.deliver_chunk())).await
  }

  async fn deliver_chunk(&self) -> Result<Delivery> {
    let site =
      self.0.destination.ok_or(Code::AuditUnavailable)?;
    let rows = self
      .0
      .store
      .scan_limited(&outbox::prefix(site), CHUNK + 1)
      .await
      .map_err(|_| Code::DbUnavailable)?;
    let (state, _) = self.state().await?;
    let mut report = Delivery {
      more: rows.len() > CHUNK,
      ..Delivery::default()
    };
    for (path, bytes) in rows.into_iter().take(CHUNK) {
      let pending = Pending::decode(site, &path, &bytes)
        .and_then(|item| {
          let row = item.item.record();
          if let Some(id) = row.key_id
            && !state.generations.iter().any(|g| {
              g.id == id
                && !g.discarded
                && g.start <= row.timestamp
                && g.end.is_none_or(|end| row.timestamp < end)
                && seconds(row.timestamp)
                  .is_ok_and(|s| s < g.expires)
            })
          {
            return Err(Code::AuditIntegrity);
          }
          Ok(item)
        });
      let Ok(pending) = pending else {
        self.notice(Code::AuditIntegrity);
        self.quarantine(&path, &bytes).await?;
        report.isolated += 1;
        continue;
      };
      let now = seconds(self.now()?)?;
      let stamp = pending.item.record().timestamp;
      let retention = state.retention_at(stamp);
      let deadline = pending.deadline.max(
        seconds(stamp)?
          + retention
          + u64::from(stamp.millis() % 1000 != 0),
      );
      if now >= deadline {
        self.notice(Code::AuditExpired);
        self.acknowledge(&path, &bytes, &pending, true).await?;
        report.expired += 1;
        continue;
      }
      if now + DAY >= deadline {
        self.notice(Code::AuditBacklog);
      }
      let mut item = pending.item.clone();
      if deadline > seconds(stamp)? + self.0.retention + 1 {
        let until =
          Timestamp::from_millis(deadline as i64 * 1000)
            .map_err(|_| Code::AuditIntegrity)?;
        item = item.retain_until(until);
      }
      self
        .0
        .logger
        .deliver(item)
        .await
        .map_err(|e| e.code())?;
      self.acknowledge(&path, &bytes, &pending, false).await?;
      report.delivered += 1;
    }
    Ok(report)
  }

  /// K12 が単一のタスクで実行する。停止通知後は
  /// 現在の小バッチを終えて復帰する。
  pub async fn run(&self, mut stop: watch::Receiver<bool>) {
    let mut maintenance =
      time::Instant::now() + Duration::from_secs(3600);
    let mut backoff = 1;
    let mut failed = false;
    while !*stop.borrow() {
      if time::Instant::now() >= maintenance {
        if let Err(code) = self.maintain().await {
          self.notice(code);
        }
        maintenance =
          time::Instant::now() + Duration::from_secs(3600);
      }
      let wait = match self.deliver_once().await {
        Ok(report) => {
          if failed {
            self.notice(Code::LogRecovered);
            failed = false;
          }
          backoff = 1;
          if report.more {
            tokio::task::yield_now().await;
            continue;
          }
          tokio::select! {
            _ = self.0.wake.notified() => continue,
            _ = time::sleep(Duration::from_secs(60)) => continue,
            _ = stop.changed() => break,
          }
        }
        Err(code) => {
          failed = true;
          self.notice(code);
          let wait = backoff;
          backoff = (backoff * 2).min(60);
          wait
        }
      };
      tokio::select! {
        _ = time::sleep(Duration::from_secs(wait)) => {}
        _ = stop.changed() => break,
      }
    }
  }

  /// 新規の業務更新を止め、run の終了を待った後に呼ぶ。
  pub async fn drain_until(
    &self,
    deadline: time::Instant,
  ) -> Result<()> {
    let result = time::timeout_at(deadline, async {
      loop {
        if !self.deliver_once().await?.more {
          return Ok(());
        }
      }
    })
    .await;
    match result {
      Ok(result) => result,
      Err(_) => {
        self.notice(Code::StopTimeout);
        Err(Code::StopTimeout)
      }
    }
  }
}
