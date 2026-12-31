use crate::{Category, Code, Level, Service};
use serde::{Deserialize, Serialize};

/// Authority alone holds the material used to resolve an actor.
#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(default, deny_unknown_fields)]
pub struct AuthorityPolicy {
  pub key_rotation_days: u32,
  pub deleted_lookup_days: u32,
  pub pre_delete_history_days: u32,
}

impl Default for AuthorityPolicy {
  fn default() -> Self {
    Self {
      key_rotation_days: 30,
      deleted_lookup_days: 180,
      pre_delete_history_days: 30,
    }
  }
}

/// UTC time windows apply to all destinations. Only operational
/// archives can be removed before their retention deadline.
#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(default, deny_unknown_fields)]
pub struct RollingPolicy {
  pub interval_seconds: u32,
  /// Per destination, excluding the active file. Zero disables
  /// the count limit for compatibility with existing deployments.
  pub max_files: u32,
}

impl Default for RollingPolicy {
  fn default() -> Self {
    Self {
      interval_seconds: 86_400,
      max_files: 0,
    }
  }
}

/// Validated at the role boundary. An omitted TOML field
/// inherits the role default, including audit retention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct LoggingSettings {
  pub level: Level,
  pub db_level: Level,
  pub connection_level: Level,
  pub slow_db_ms: u64,
  pub segment_mib: u32,
  pub operational_cap_mib: u32,
  pub audit_cap_mib: u32,
  pub application_days: u32,
  pub db_days: u32,
  pub connection_days: u32,
  pub error_days: u32,
  pub audit_days: u32,
  pub rolling: RollingPolicy,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub authority: Option<AuthorityPolicy>,
}

impl LoggingSettings {
  pub fn for_service(service: Service) -> Self {
    let authority = service == Service::Authority;
    Self {
      level: Level::Info,
      db_level: Level::Info,
      connection_level: Level::Info,
      slow_db_ms: 500,
      segment_mib: 64,
      operational_cap_mib: 2048,
      audit_cap_mib: 4096,
      application_days: 30,
      db_days: 14,
      connection_days: 14,
      error_days: 90,
      audit_days: if authority { 210 } else { 30 },
      rolling: RollingPolicy::default(),
      authority: authority.then(AuthorityPolicy::default),
    }
  }

  pub fn validate(&self, service: Service) -> Result<(), Code> {
    let days = |n| (1..=3650).contains(&n);
    if self.authority.is_some()
      != (service == Service::Authority)
      || !(1..=600_000).contains(&self.slow_db_ms)
      || self.rolling.interval_seconds == 0
      || !(1..=1024).contains(&self.segment_mib)
      || !(self.segment_mib * 4..=1_048_576)
        .contains(&self.operational_cap_mib)
      || !(self.segment_mib * 2..=1_048_576)
        .contains(&self.audit_cap_mib)
      || ![
        self.application_days,
        self.db_days,
        self.connection_days,
        self.error_days,
        self.audit_days,
      ]
      .into_iter()
      .all(days)
    {
      return Err(Code::ConfigInvalid);
    }
    if let Some(a) = self.authority
      && (!days(a.key_rotation_days)
        || !days(a.deleted_lookup_days)
        || !days(a.pre_delete_history_days)
        || self.audit_days
          < a.deleted_lookup_days + a.pre_delete_history_days)
    {
      return Err(Code::ConfigInvalid);
    }
    Ok(())
  }

  pub fn enabled(
    &self,
    category: Category,
    level: Level,
  ) -> bool {
    // Level is ordered by severity, ERROR first.
    let filter = match category {
      Category::Db => self.db_level,
      Category::ConnContent | Category::ConnAuthority => {
        self.connection_level
      }
      Category::Application => self.level,
      Category::UserImportantOps
      | Category::UserSecurityOps => return true,
    };
    level <= filter
  }
}
