use super::*;
use sousarc_log_reader::{Field, Match, Term};
use sousarc_logging::audit::{
  Approval, AuditHandle, Authorizer, Change, Commit, Identity,
  Lookup, LookupResult, Purpose, Subject, VerifiedUser,
};
use sousarc_store::Batch;
use sousarc_test_assertions::assert_eq_redacted as assert_eq;
use uuid::Uuid;

const AUTH: Service = Service::Authority;
const PENDING: &str = "logging/authority/v1/pending/";

fn value<'a>(input: &'a Canaries, field: &str) -> &'a str {
  let (_, bytes) =
    input.values().find(|(name, _)| *name == field).unwrap();
  std::str::from_utf8(bytes).unwrap()
}

fn uuid(input: &Canaries) -> Uuid {
  Uuid::parse_str(value(input, "uuid")).unwrap()
}

fn business(input: &Canaries, suffix: &str) -> Batch {
  let key = format!("auth/{}/{suffix}", value(input, "db_key"));
  let bytes: Vec<_> = input
    .values()
    .flat_map(|(_, value)| value.iter().copied())
    .collect();
  Batch {
    checks: vec![(key.clone(), None)],
    writes: vec![(key, Some(bytes))],
  }
}

struct Approved<'a>(&'a Lookup<'a>);

#[async_trait::async_trait]
impl Authorizer for Approved<'_> {
  async fn permits(&self, req: &Lookup<'_>) -> bool {
    std::ptr::eq(self.0, req)
  }
}

fn original(path: &Path, id: EventRef) -> Record {
  fs::read(path)
    .unwrap()
    .split_inclusive(|b| *b == b'\n')
    .map(|line| Record::from_line(line).unwrap())
    .find(|row| row.log_event_id == id.id())
    .unwrap()
}

async fn open_store(
  paths: &Paths,
  logger: &Logger,
  backend: Driver,
) -> storage::Opened {
  let opened = match backend {
    Driver::Fjall => {
      sousarc_fjall::open_observed(
        &paths.data.join("db"),
        logger,
      )
      .await
    }
    Driver::Postgresql => {
      let url = std::env::var("SOUSARC_TEST_POSTGRES_URL")
        .expect("dedicated empty test database required");
      sousarc_postgres::open_observed(&url, logger).await
    }
  };
  let Ok(opened) = opened else {
    panic!("fixture database unavailable")
  };
  opened
}

async fn close(opened: storage::Opened, writer: Writer) {
  drop(opened.store);
  assert!(opened.shutdown.close(STOP).await.is_ok());
  writer.shutdown(STOP).await.unwrap();
}

async fn audit_cycle(backend: Driver) {
  let root = tempfile::tempdir().unwrap();
  let paths = Paths::new(root.path(), AUTH);
  let writer = paths.writer();
  let logger = writer.logger();
  let ctx = logger.root().unwrap();
  let opened = ctx
    .clone()
    .scope(open_store(&paths, &logger, backend))
    .await;
  let audit = AuditHandle::open(
    opened.store.clone(),
    logger.clone(),
    &paths.data,
  )
  .await
  .unwrap();
  let input = Canaries::new(73);
  let user = VerifiedUser::new(uuid(&input)).unwrap();
  let login = value(&input, "login");
  let applied = ctx
    .clone()
    .scope(audit.commit(
      &ctx,
      business(&input, "create"),
      None,
      Change::Register(user, login),
    ))
    .await
    .unwrap();
  let Commit::Applied(create) = applied else {
    panic!("registration not reserved")
  };
  assert_eq!(audit.deliver_once().await.unwrap().delivered, 2);
  let first =
    original(&paths.log.join("user_important_ops.log"), create);
  let next = audit.rotate(Reason::Manual).await.unwrap();
  assert!(first.key_id.is_some_and(|id| id != next));
  let applied = ctx
    .clone()
    .scope(audit.commit(
      &ctx,
      business(&input, "session"),
      None,
      Change::Grant(Operation::LoginFinish, user),
    ))
    .await
    .unwrap();
  let Commit::Applied(session) = applied else {
    panic!("login not reserved")
  };
  let duplicate = audit
    .commit(
      &ctx,
      business(&input, "session"),
      None,
      Change::Grant(Operation::LoginFinish, user),
    )
    .await;
  assert_eq!(duplicate, Ok(Commit::NotApplied));
  // Same owner, two generations. The first fact is on disk, the second
  // is still waiting in the same transaction store as its business data.
  assert!(
    opened
      .store
      .scan(PENDING)
      .await
      .is_ok_and(|pending| pending.len() == 2)
  );
  let now = Timestamp::now().unwrap();
  let request = Lookup {
    approval: Approval {
      id: Uuid::now_v7(),
      operator: Uuid::from_u128(42),
      expires_at: now.millis() as u64 / 1000 + 120,
      purpose: Purpose::AccessRequest,
    },
    subject: Subject {
      identity: Identity {
        user,
        login,
        since: first.timestamp,
      },
      at: now,
      until: None,
    },
    from: first.timestamp,
    to: now,
    operations: &[
      Operation::AccountCreate,
      Operation::LoginFinish,
    ],
  };
  let auth = Approved(&request);
  let mut found = Vec::new();
  let result = audit
    .lookup_local(&ctx, &request, &auth, &writer, |page| {
      assert!(page.iter().all(|r| r.actor_hash.is_none()
        && r.key_id.is_none()
        && r.refs.is_none()));
      found.extend(page.iter().map(|r| r.log_event_id));
      Ok(())
    })
    .await;
  assert_eq!(result, Ok(LookupResult::Found));
  assert!(found == [create.id(), session.id()]);
  assert_eq!(
    audit
      .lookup_local(&ctx, &request, &auth, &writer, |_| panic!(
        "approval reused"
      ))
      .await,
    Err(Code::AuditLookupDenied)
  );
  audit
    .drain_until(tokio::time::Instant::now() + STOP)
    .await
    .unwrap();
  assert!(
    opened
      .store
      .scan(PENDING)
      .await
      .is_ok_and(|rows| rows.is_empty())
  );
  drop(audit);
  close(opened, writer).await;

  let captured = paths.capture(input.secrets());
  let rows = paths.records(&captured, input.secrets());
  let actor_rows: Vec<_> = rows
    .iter()
    .filter(|row| row.actor_hash.is_some())
    .collect();
  assert_eq!(actor_rows.len(), 2);
  assert!(actor_rows.contains(&&first));
  assert!(actor_rows[0].actor_hash != actor_rows[1].actor_hash);
  assert!(
    actor_rows.iter().any(|row| row.key_id == Some(next)
      && row.log_event_id == session.id())
  );
  for row in &actor_rows {
    let key = paths
      .data
      .join("log-keys")
      .join(format!("actor-{}", row.key_id.unwrap().as_str()));
    let bytes = fs::read(&key).unwrap();
    assert_eq!(
      fs::metadata(key).unwrap().mode() & 0o7777,
      0o600
    );
    let expected = blake3::keyed_hash(
      bytes[..32].try_into().unwrap(),
      uuid(&input).as_bytes(),
    )
    .to_hex();
    assert!(
      row.actor_hash.unwrap().as_str() == expected.as_str()
    );
  }
  for event in [
    Event::DbOpen,
    Event::DbClose,
    Event::AccountOperation,
    Event::SecurityOperation,
  ] {
    assert_eq!(
      rows
        .iter()
        .filter(|r| r.event == event
          && r.outcome == Some(Outcome::Success))
        .count(),
      1
    );
  }
  assert_eq!(
    rows
      .iter()
      .filter(|r| r.event == Event::KeyRotation)
      .count(),
    2
  );
  let mut viewer = reader(root.path(), Query::default());
  let progress = viewer.scan().unwrap();
  assert_eq!(progress.issue_count, 0);
  let page = viewer.page(0, 100).unwrap();
  for &original in &actor_rows {
    let row = &page
      .rows
      .iter()
      .find(|e| e.record.log_event_id == original.log_event_id)
      .unwrap()
      .record;
    assert!(row.actor_hash.is_none() && row.key_id.is_none());
    assert_eq!(*row, original.clone().without_actor());
  }
  for original in actor_rows {
    let search = |field, text: &str| Query {
      events: vec![original.event],
      term: Some(Term {
        field,
        mode: Match::Exact,
        text: text.into(),
      }),
      ..Query::default()
    };
    let operation = original.operation.unwrap();
    let result = viewer
      .search(search(
        Some(Field::Operation),
        operation.as_str(),
      ))
      .unwrap();
    assert_eq!(result.matches, 1);
    assert_eq!(
      viewer.page(0, 1).unwrap().rows[0].record.log_event_id,
      original.log_event_id
    );
    for hidden in [
      original.actor_hash.unwrap().as_str(),
      original.key_id.unwrap().as_str(),
    ] {
      let result = viewer.search(search(None, hidden)).unwrap();
      assert!(result.no_matches());
    }
  }
}

#[tokio::test]
async fn fjall_rotation_and_pending_lookup() {
  audit_cycle(Driver::Fjall).await
}

#[tokio::test]
#[ignore = "requires an isolated empty PostgreSQL test database"]
async fn postgres_rotation_and_pending_lookup() {
  audit_cycle(Driver::Postgresql).await
}

#[path = "restart.rs"]
mod restart;

#[path = "concurrent.rs"]
mod concurrent;
