use serde_json::{Value, json};
use sousarc_log_schema::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::collections::BTreeSet;

const FIXTURES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);
const SCHEMA: &str = include_str!(
  "../../../doc/research/server-logging/spec/schema.md"
);
const DICTIONARY: &str = include_str!(
  "../../../doc/research/server-logging/spec/diagnostics.md"
);

fn example_lines() -> impl Iterator<Item = &'static str> {
  FIXTURES.split("```jsonl\n").skip(1).flat_map(|s| {
    s.split("```").next().unwrap().split_inclusive('\n')
  })
}

#[test]
fn published_examples_round_trip_and_project() {
  let rows: Vec<_> = example_lines()
    .map(|s| {
      let r = Record::from_line(s.as_bytes()).unwrap();
      assert_eq!(
        Record::from_line(&r.to_line().unwrap()).unwrap(),
        r
      );
      r
    })
    .collect();
  assert_eq!(rows.len(), 15);
  let summaries: Vec<_> =
    rows.iter().filter_map(Record::summary).collect();
  assert_eq!(summaries.len(), 5);
  assert!(summaries.iter().all(|r| rows.contains(r)
    && r.refs.is_none()
    && r.actor_hash.is_none()
    && r.key_id.is_none()
    && r.operation.is_none()
    && r.summary().is_none()));
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.projection == Projection::Error)
      .count(),
    5
  );
}

#[test]
fn labels_and_diagnostics_agree_with_published_tables() {
  let schema: Value = serde_json::from_str(
    SCHEMA
      .split("```json\n")
      .nth(1)
      .unwrap()
      .split("```")
      .next()
      .unwrap(),
  )
  .unwrap();
  let properties = &schema["properties"];
  macro_rules! compare {
    ($ty:ident,$name:literal) => {
      assert_eq!(json!($ty::ALL), properties[$name]["enum"]);
    };
  }
  compare!(Service, "service");
  compare!(Category, "category");
  compare!(Driver, "driver");
  compare!(Level, "level");
  compare!(Code, "code");
  compare!(Outcome, "outcome");
  compare!(Stage, "stage");
  compare!(Route, "route");
  compare!(Reason, "reason");
  compare!(Method, "method");
  compare!(Projection, "projection");
  assert_eq!(
    json!(Relation::ALL),
    schema["$defs"]["link"]["properties"]["relation"]["enum"]
  );
  let mut events = BTreeSet::new();
  let mut operations = BTreeSet::new();
  for branch in schema["oneOf"].as_array().unwrap() {
    let props = &branch["properties"];
    for (name, values) in
      [("event", &mut events), ("operation", &mut operations)]
    {
      if let Some(s) = props[name]["const"].as_str() {
        values.insert(s);
      }
      if let Some(items) = props[name]["enum"].as_array() {
        values
          .extend(items.iter().map(|v| v.as_str().unwrap()));
      }
    }
  }
  operations.extend(
    schema["$defs"]["commonOperation"]["enum"]
      .as_array()
      .unwrap()
      .iter()
      .map(|v| v.as_str().unwrap()),
  );
  assert_eq!(
    events,
    Event::ALL.iter().map(|n| n.as_str()).collect()
  );
  assert_eq!(
    operations,
    Operation::ALL.iter().map(|n| n.as_str()).collect()
  );
  let resource = schema["allOf"]
    .as_array()
    .unwrap()
    .iter()
    .find(|rule| {
      rule["if"]["properties"]["event"]["enum"]
        == json!(["resource.operation"])
    })
    .unwrap();
  let allowed =
    resource["then"]["properties"]["operation"]["enum"]
      .as_array()
      .unwrap();
  for op in Operation::ALL {
    assert_eq!(op.is_resource(), allowed.contains(&json!(op)));
  }
  assert_eq!(Code::ALL.len(), 73);
  for c in Code::ALL {
    assert!(DICTIONARY.contains(&format!(
      "| `{c}` | {} | {} |",
      c.meaning(),
      c.remedy()
    )));
  }
}

#[test]
fn reject_malformed_rows_and_hidden_fields() {
  let s = example_lines().next().unwrap();
  let head = &s[..s.len() - 2];
  for invalid in [
    format!("{head},\"extra\":true}}\n"),
    format!("{head},\"status\":null}}\n"),
    format!("{head},\"level\":\"INFO\"}}\n"),
    format!(
      "{head},\"refs\":[[\"retry_of\",\"{}\"]]}}\n",
      "1".repeat(32)
    ),
    s.replace("\"ERROR\"", "{\"ERROR\":null}"),
    s.replace("2026-12-30", "2026-02-29"),
    s.replace("00.007Z", "00.00700Z"),
    s.replace("00.007Z", "00.007z"),
    s.replace("TLS_SERVER_NAME_MISMATCH", "PRIVATE"),
    s.replace("duration_ms\":3", "duration_ms\":3.0"),
    s.replace("duration_ms\":3", "duration_ms\":-0"),
    s.replace("2222222222222222", "0000000000000000"),
    s.replace("2222222222222222", "1111111111111111"),
    format!("{}{}", " ".repeat(MAX_LINE), s),
    format!("\u{feff}{s}"),
    s.trim_end().to_owned(),
    s.replace('\n', "\r\n"),
    format!("{s}{s}"),
  ] {
    assert!(Record::from_line(invalid.as_bytes()).is_err());
  }
  assert_eq!(
    Record::from_line(
      s.replace("version\":1", "version\":2").as_bytes()
    ),
    Err(Invalid::Version)
  );
  assert!(
    Record::from_line(&[b'{', 0xff, b'}', b'\n']).is_err()
  );
  let boundary =
    format!("{}{}", " ".repeat(MAX_LINE - s.len()), s);
  assert!(Record::from_line(boundary.as_bytes()).is_ok());
}

#[test]
fn validate_roles_caps_and_filters() {
  for role in Service::ALL {
    let mut cfg = LoggingSettings::for_service(*role);
    assert_eq!(cfg.validate(*role), Ok(()));
    for category in role.categories() {
      assert!(cfg.enabled(category, Level::Info));
      assert_eq!(
        cfg.enabled(category, Level::Trace),
        category.is_audit()
      );
    }
    cfg.rolling.interval_seconds = 0;
    assert_eq!(cfg.validate(*role), Err(Code::ConfigInvalid));
    cfg.rolling.interval_seconds = 1;
    cfg.rolling.max_files = 1;
    assert_eq!(cfg.validate(*role), Ok(()));
    cfg.segment_mib = u32::MAX;
    assert_eq!(cfg.validate(*role), Err(Code::ConfigInvalid));
  }
  let mut cfg =
    LoggingSettings::for_service(Service::Authority);
  cfg.audit_days = 209;
  assert!(cfg.validate(Service::Authority).is_err());
  cfg.authority.as_mut().unwrap().pre_delete_history_days =
    u32::MAX;
  assert!(cfg.validate(Service::Authority).is_err());
}
