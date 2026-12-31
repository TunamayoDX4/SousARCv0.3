//! Apply partial TOML tables to the defaults for the receiving service.
use serde::{
  Deserialize, Deserializer,
  de::{
    Error, MapAccess, Visitor, value::MapAccessDeserializer,
  },
};
use sousarc_log_schema::{
  AuthorityPolicy, Level, LoggingSettings, RollingPolicy,
  Service,
};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Overrides {
  level: Option<Level>,
  db_level: Option<Level>,
  connection_level: Option<Level>,
  slow_db_ms: Option<u64>,
  segment_mib: Option<u32>,
  operational_cap_mib: Option<u32>,
  audit_cap_mib: Option<u32>,
  application_days: Option<u32>,
  db_days: Option<u32>,
  connection_days: Option<u32>,
  error_days: Option<u32>,
  audit_days: Option<u32>,
  #[serde(deserialize_with = "authority_table")]
  authority: Option<AuthorityPolicy>,
  #[serde(deserialize_with = "table")]
  rolling: RollingPolicy,
}

// Derived structs also accept positional arrays. Require explicit
// field names for every level and retention setting, as the editor does.
fn table<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
  input: D,
) -> Result<T, D::Error> {
  struct Table<T>(std::marker::PhantomData<T>);
  impl<'de, T: Deserialize<'de>> Visitor<'de> for Table<T> {
    type Value = T;
    fn expecting(
      &self,
      f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
      f.write_str("logging settings table")
    }
    fn visit_map<A: MapAccess<'de>>(
      self,
      map: A,
    ) -> Result<Self::Value, A::Error> {
      T::deserialize(MapAccessDeserializer::new(map))
    }
  }
  input.deserialize_map(Table(std::marker::PhantomData))
}

fn authority_table<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<AuthorityPolicy>, D::Error> {
  table(input).map(Some)
}

pub fn authority_default() -> LoggingSettings {
  LoggingSettings::for_service(Service::Authority)
}

pub fn content_default() -> LoggingSettings {
  LoggingSettings::for_service(Service::Content)
}

pub fn authority<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<LoggingSettings, D::Error> {
  read(input, Service::Authority)
}

pub fn content<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<LoggingSettings, D::Error> {
  read(input, Service::Content)
}

fn read<'de, D: Deserializer<'de>>(
  input: D,
  service: Service,
) -> Result<LoggingSettings, D::Error> {
  let table: Overrides = table(input)?;
  let defaults = LoggingSettings::for_service(service);
  let settings = LoggingSettings {
    level: table.level.unwrap_or(defaults.level),
    db_level: table.db_level.unwrap_or(defaults.db_level),
    connection_level: table
      .connection_level
      .unwrap_or(defaults.connection_level),
    slow_db_ms: table.slow_db_ms.unwrap_or(defaults.slow_db_ms),
    segment_mib: table
      .segment_mib
      .unwrap_or(defaults.segment_mib),
    operational_cap_mib: table
      .operational_cap_mib
      .unwrap_or(defaults.operational_cap_mib),
    audit_cap_mib: table
      .audit_cap_mib
      .unwrap_or(defaults.audit_cap_mib),
    application_days: table
      .application_days
      .unwrap_or(defaults.application_days),
    db_days: table.db_days.unwrap_or(defaults.db_days),
    connection_days: table
      .connection_days
      .unwrap_or(defaults.connection_days),
    error_days: table.error_days.unwrap_or(defaults.error_days),
    audit_days: table.audit_days.unwrap_or(defaults.audit_days),
    rolling: table.rolling,
    authority: table.authority.or(defaults.authority),
  };
  settings.validate(service).map_err(|_| {
    if service == Service::Content
      && settings.authority.is_some()
    {
      D::Error::custom("invalid setting logging.authority")
    } else if settings.rolling.interval_seconds == 0 {
      D::Error::custom(
        "invalid setting logging.rolling.interval_seconds",
      )
    } else {
      D::Error::custom("invalid setting logging")
    }
  })?;
  Ok(settings)
}
