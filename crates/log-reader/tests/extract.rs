use sousarc_log_reader::*;
use sousarc_log_schema::*;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use std::cell::Cell;

const EXAMPLES: &str = include_str!(
  "../../../doc/research/server-logging/spec/fixtures.md"
);

fn examples() -> Vec<Record> {
  EXAMPLES
    .split("```jsonl\n")
    .skip(1)
    .flat_map(|s| {
      s.split("```").next().unwrap().split_inclusive('\n')
    })
    .map(|s| Record::from_line(s.as_bytes()).unwrap())
    .collect()
}

fn original<'a>(row: &Record, bytes: &'a [u8]) -> Original<'a> {
  let file = match row.projection {
    Projection::Full => LogFile::Category(row.category),
    Projection::Error => LogFile::Error,
  };
  Original {
    target: Target {
      source: 1,
      service: row.service,
      file,
    },
    line: bytes,
  }
}

fn grant(
  service: Service,
  files: impl IntoIterator<Item = LogFile>,
) -> Grant {
  let source =
    Source::new(1, std::env::temp_dir(), service, 1000)
      .with_files(files);
  let end = "2099-01-01T00:00:00.000Z".parse().unwrap();
  Grant::audit(
    1,
    end,
    Timestamp::from_millis(0).unwrap()..end,
    vec![source],
  )
}

#[test]
fn compare_before_removing_actor_and_key() {
  let rows = examples();
  let first = &rows[11];
  let summary = &rows[12];
  let policy = grant(Service::Authority, [LogFile::Error]);
  for change in [true, false] {
    let mut different = first.clone();
    if change {
      different.actor_hash =
        Some("0".repeat(64).parse().unwrap());
    } else {
      different.key_id = Some("b".repeat(16).parse().unwrap());
    }
    let bytes = [
      first.to_line().unwrap(),
      different.to_line().unwrap(),
      summary.to_line().unwrap(),
    ];
    let input = [
      original(first, &bytes[0]),
      original(&different, &bytes[1]),
      original(summary, &bytes[2]),
    ];
    let integrity =
      reconcile_originals(&input, || true).unwrap();
    assert!(integrity.conflicts.contains(&first.log_event_id));
    let result =
      extract(&input, || Some(policy.clone())).unwrap();
    assert!(result.lines.is_empty());
    assert_eq!(result.integrity.conflicts, integrity.conflicts);
  }
  let mut changed = summary.clone();
  changed.code = Some(Code::InternalError);
  let bytes =
    [first.to_line().unwrap(), changed.to_line().unwrap()];
  let input = [
    original(first, &bytes[0]),
    original(&changed, &bytes[1]),
  ];
  assert!(
    extract(&input, || Some(policy.clone()))
      .unwrap()
      .lines
      .is_empty()
  );
}

#[test]
fn management_export_preserves_projection_and_drops_inaccessible_links()
 {
  let rows = examples();
  let bytes: Vec<_> =
    rows.iter().map(|row| row.to_line().unwrap()).collect();
  let input: Vec<_> = rows
    .iter()
    .zip(&bytes)
    .map(|(r, b)| original(r, b))
    .collect();
  let policy =
    grant(Service::Authority, LogFile::all(Service::Authority));
  let result =
    extract(&input, || Some(policy.clone())).unwrap();
  assert_eq!(result.lines.len(), 5);
  assert!(result.integrity.conflicts.is_empty());
  for line in &result.lines {
    let row = Record::from_line(&line.line).unwrap();
    row
      .check_source(
        line.target.service,
        line.target.file.name(),
      )
      .unwrap();
    assert!(row.actor_hash.is_none() && row.key_id.is_none());
    let expected = rows
      .iter()
      .find(|r| {
        r.log_event_id == row.log_event_id
          && r.projection == row.projection
      })
      .unwrap();
    assert_eq!(row, expected.clone().without_actor());
    assert!(!line.line.windows(10).any(|w| w == b"actor_hash"));
  }
  let policy = grant(
    Service::Content,
    [LogFile::Category(Category::Application)],
  );
  let result =
    extract(&input, || Some(policy.clone())).unwrap();
  assert_eq!(result.lines.len(), 2);
  for line in result.lines {
    let row = Record::from_line(&line.line).unwrap();
    assert!(row.refs.is_none());
    assert_eq!(row.projection, Projection::Full);
  }
  let single = extract(&input[1..2], || {
    Some(grant(Service::Content, [LogFile::Error]))
  })
  .unwrap();
  assert!(
    single
      .integrity
      .incomplete
      .contains(&rows[1].log_event_id)
  );
  assert_eq!(single.lines[0].line, bytes[1]);
}

#[test]
fn export_checks_links_and_collisions_across_reader_windows() {
  let mut row = examples()[2].clone();
  let mut bytes = Vec::new();
  for n in 1..=MAX_EVENTS + 1 {
    row.log_event_id = format!("{n:032x}").parse().unwrap();
    bytes.push(row.to_line().unwrap());
  }
  let mut first = Record::from_line(&bytes[0]).unwrap();
  first.refs.as_mut().unwrap()[0].log_event_id =
    row.log_event_id;
  bytes[0] = first.to_line().unwrap();
  let mut wrong = row.summary().unwrap();
  wrong.code = Some(Code::InternalError);
  let summary = wrong.to_line().unwrap();
  let mut input: Vec<_> =
    bytes.iter().map(|line| original(&row, line)).collect();
  let policy = grant(
    Service::Content,
    [LogFile::Category(Category::Application)],
  );
  let export =
    extract(&input, || Some(policy.clone())).unwrap();
  assert_eq!(export.lines.len(), MAX_EVENTS + 1);
  assert!(export.lines[0].line == bytes[0]);
  input.push(original(&wrong, &summary));
  let export =
    extract(&input, || Some(policy.clone())).unwrap();
  assert_eq!(export.lines.len(), MAX_EVENTS);
  assert!(
    export.integrity.conflicts.contains(&row.log_event_id)
  );
  first.refs = None;
  assert!(export.lines[0].line == first.to_line().unwrap());
}

#[test]
fn rejects_bad_originals_restricted_headers_and_midway_revocation()
 {
  let rows = examples();
  let bytes = rows[0].to_line().unwrap();
  let mut input = [original(&rows[0], &bytes)];
  let policy =
    grant(Service::Content, LogFile::all(Service::Content));
  let stripped = policy.clone().with_fields([Field::Status]);
  assert!(matches!(
    extract(&input, || Some(stripped.clone())),
    Err(Error::Denied)
  ));
  let calls = Cell::new(0);
  assert!(matches!(
    extract(&input, || {
      calls.set(calls.get() + 1);
      (calls.get() < 5).then(|| policy.clone())
    }),
    Err(Error::Revoked)
  ));
  input[0].target.file = LogFile::Error;
  assert!(matches!(
    extract(&input, || Some(policy.clone())),
    Err(Error::Invalid(Invalid::Source))
  ));
  let line =
    b"{\"schema_version\":2,\"message\":\"SENSITIVE\"}\n";
  let bad = [original(&rows[0], line)];
  assert!(matches!(
    extract(&bad, || Some(policy.clone())),
    Err(Error::Invalid(Invalid::Version))
  ));
  assert!(matches!(
    reconcile_originals(&input, || false),
    Err(Error::Revoked)
  ));
}
