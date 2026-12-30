//! The handoff is deliberately narrower than a Record.
//! No caller can submit a decoded record or arbitrary JSON.
use super::{
  Failure, Result,
  fs::{Directory, Identity},
};
use crate::*;
use serde::{Deserialize, Serialize};
use std::io::Write;

const LIMIT: usize = 1024;
const BYTES: u64 = 8 * 1024 * 1024;

pub(super) fn allowed(row: &Record) -> bool {
  use Event::*;
  use Operation::*;
  if row.service != Service::Authority
    || row.projection != Projection::Full
    || row.refs.is_some()
    || row.connection_id.is_some()
    || row.actor_hash.is_some()
    || row.key_id.is_some()
    || row.reason.is_some()
    || row.previous_key_id.is_some()
    || row.next_key_id.is_some()
    || row.method.is_some()
    || row.route.is_some()
    || row.status.is_some()
  {
    return false;
  }
  match row.event {
    JobRun => {
      matches!(row.operation, Some(AdminSeed | AdminReindex))
        && matches!(row.stage, Some(Stage::Start | Stage::Stop))
    }
    ServiceStart | ServiceStop | ComponentReady => matches!(
      row.operation,
      None
        | Some(
          Startup
            | Config
            | Runtime
            | Db
            | Migration
            | Search
            | Dictionary
            | AdminSeed
            | AdminReindex
        )
    ),
    Event::DbOpen | DbPool | DbOperation | Event::DbClose => {
      row.operation.is_none_or(Operation::is_db)
    }
    _ => false,
  }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Handoff {
  version: u8,
  service: Service,
  event: Event,
  level: Level,
  timestamp: Timestamp,
  id: LogEventId,
  trace: TraceId,
  span: SpanId,
  parent: Option<SpanId>,
  operation: Option<Operation>,
  stage: Option<Stage>,
  code: Option<Code>,
  outcome: Option<Outcome>,
  driver: Option<Driver>,
  duration_ms: Option<u64>,
  count: Option<u32>,
  attempt: Option<u16>,
}

impl Handoff {
  fn encode(row: &Record) -> Result<Vec<u8>> {
    if !allowed(row) {
      return Err(Failure::Invalid);
    }
    let fields = Self {
      version: 1,
      service: row.service,
      event: row.event,
      level: row.level,
      timestamp: row.timestamp,
      id: row.log_event_id,
      trace: row.trace_id,
      span: row.span_id,
      parent: row.parent_span_id,
      operation: row.operation,
      stage: row.stage,
      code: row.code,
      outcome: row.outcome,
      driver: row.driver,
      duration_ms: row.duration_ms,
      count: row.count,
      attempt: row.attempt,
    };
    serde_json::to_vec(&fields).map_err(|_| Failure::Invalid)
  }

  fn decode(bytes: &[u8], id: LogEventId) -> Result<Prepared> {
    let fields: Self = serde_json::from_slice(bytes)
      .map_err(|_| Failure::Invalid)?;
    if fields.version != 1
      || fields.id != id
      || fields.service != Service::Authority
    {
      return Err(Failure::Invalid);
    }
    let mut row = Record::new(
      fields.timestamp,
      fields.service,
      fields.level,
      fields.event,
      fields.id,
      fields.trace,
      fields.span,
    );
    row.parent_span_id = fields.parent;
    row.operation = fields.operation;
    row.stage = fields.stage;
    row.code = fields.code;
    row.outcome = fields.outcome;
    row.driver = fields.driver;
    row.duration_ms = fields.duration_ms;
    row.count = fields.count;
    row.attempt = fields.attempt;
    if Self::encode(&row)? != bytes {
      return Err(Failure::Invalid);
    }
    Prepared::from_record(row).map_err(|_| Failure::Invalid)
  }
}

pub(super) struct Spool {
  pub dir: Directory,
  pub log: Directory,
  pub capacity: u64,
}

pub(super) struct Pending {
  pub name: String,
  pub id: Identity,
  pub len: u64,
}

pub(super) struct Usage {
  pub bytes: u64,
  pub count: usize,
  pub ready: Vec<Pending>,
  pub damaged: u32,
}

impl Usage {
  fn account(&mut self, bytes: u64) -> Result<()> {
    self.bytes =
      self.bytes.checked_add(bytes).ok_or(Failure::Capacity)?;
    self.count += 1;
    Ok(())
  }
}

// An unexpected empty directory can be accounted for, but is
// never a handoff. Check only for emptiness on a pinned handle.
// Never follow a link, descend into the tree or open its files.
#[cfg(unix)]
fn empty_child_bytes(
  dir: &Directory,
  name: &str,
) -> Result<u64> {
  use nix::{
    dir::Dir,
    fcntl::{self, AtFlags, OFlag},
    sys::stat::{self, SFlag},
    unistd,
  };
  let parent = stat::fstat(&dir.file)?;
  let before = stat::fstatat(
    &dir.file,
    name,
    AtFlags::AT_SYMLINK_NOFOLLOW,
  )?;
  if SFlag::from_bits_truncate(before.st_mode) != SFlag::S_IFDIR
    || before.st_uid != unistd::geteuid().as_raw()
    || before.st_dev != parent.st_dev
    || before.st_mode & 0o7022 != 0
  {
    return Err(Failure::Io);
  }
  let flags = OFlag::O_DIRECTORY
    | OFlag::O_RDONLY
    | OFlag::O_NOFOLLOW
    | OFlag::O_CLOEXEC;
  #[cfg(target_os = "linux")]
  let fd = {
    use fcntl::{OpenHow, ResolveFlag};
    let how = OpenHow::new().flags(flags).resolve(
      ResolveFlag::RESOLVE_BENEATH
        | ResolveFlag::RESOLVE_NO_SYMLINKS
        | ResolveFlag::RESOLVE_NO_XDEV,
    );
    fcntl::openat2(&dir.file, name, how)?
  };
  #[cfg(target_os = "macos")]
  let fd =
    fcntl::openat(&dir.file, name, flags, stat::Mode::empty())?;
  let actual = stat::fstat(&fd)?;
  if actual.st_dev != before.st_dev
    || actual.st_ino != before.st_ino
    || actual.st_uid != before.st_uid
    || actual.st_mode != before.st_mode
    || actual.st_size != before.st_size
  {
    return Err(Failure::Io);
  }
  for entry in Dir::from_fd(fd)?.iter() {
    if !matches!(entry?.file_name().to_bytes(), b"." | b"..") {
      return Err(Failure::Io);
    }
  }
  actual.st_size.try_into().map_err(|_| Failure::Io)
}

// Writers and competing CLIs serialize reservations on
// the directory. Incomplete and quarantined files also
// consume both limits.
pub(super) fn usage(
  dir: &Directory,
  recover: bool,
) -> Result<Usage> {
  let mut usage = Usage {
    bytes: 0,
    count: 0,
    ready: Vec::new(),
    damaged: 0,
  };
  for name in dir.names()? {
    let entry = match dir.entry(&name) {
      Ok(Some(entry)) => entry,
      #[cfg(unix)]
      Err(Failure::Io) => {
        usage.account(empty_child_bytes(dir, &name)?)?;
        usage.damaged = usage.damaged.saturating_add(1);
        continue;
      }
      Ok(None) => return Err(Failure::Io),
      Err(error) => return Err(error),
    };
    usage.account(entry.len)?;
    if recover {
      if let Some(id) = name.strip_suffix(".tmp") {
        if id.parse::<LogEventId>().is_ok() {
          dir.rename(&name, &format!("{id}.invalid"))?;
        }
        usage.damaged = usage.damaged.saturating_add(1);
      } else if let Some(id) = name.strip_suffix(".ready") {
        if id.parse::<LogEventId>().is_err() {
          usage.damaged = usage.damaged.saturating_add(1);
          continue;
        }
        usage.ready.push(Pending {
          name,
          id: entry.id,
          len: entry.len,
        });
      }
    }
  }
  Ok(usage)
}

impl Pending {
  pub fn read(&self, dir: &Directory) -> Result<Prepared> {
    let id = self
      .name
      .strip_suffix(".ready")
      .ok_or(Failure::Invalid)?
      .parse::<LogEventId>()
      .map_err(|_| Failure::Invalid)?;
    dir.verify(&self.name, self.id, self.len)?;
    let bytes = dir.read_bytes(&self.name, MAX_LINE as u64)?;
    Handoff::decode(&bytes, id)
  }

  pub fn finish(
    &self,
    dir: &Directory,
    valid: bool,
  ) -> Result<()> {
    dir.verify(&self.name, self.id, self.len)?;
    if valid {
      dir.remove(&self.name)
    } else {
      dir.rename(&self.name, &format!("{}.invalid", self.name))
    }
  }
}

impl Spool {
  pub fn stage(&self, item: &Prepared) -> Result<()> {
    let bytes = Handoff::encode(item.record())?;
    let dir = self.dir.locked()?;
    let used = usage(&dir, false)?;
    // A writer may drain existing records, but a CLI must not
    // add to a handoff directory with unexpected structure.
    if used.damaged != 0 {
      return Err(Failure::Io);
    }
    let total = used
      .bytes
      .checked_add(bytes.len() as u64)
      .ok_or(Failure::Capacity)?;
    if used.count >= LIMIT
      || total > BYTES
      || bytes.len() > MAX_LINE
    {
      return Err(Failure::Capacity);
    }
    // Stat only: the CLI must not open the server's logs.
    let mut operational = total;
    for name in self.log.names()? {
      if let Some(dest) =
        super::storage::recognize(Service::Authority, &name)
        && !dest.audit()
      {
        let entry =
          self.log.entry(&name)?.ok_or(Failure::Io)?;
        operational = operational
          .checked_add(entry.len)
          .ok_or(Failure::Capacity)?;
      }
    }
    if operational > self.capacity {
      return Err(Failure::Capacity);
    }
    let id = item.record().log_event_id.as_str();
    let tmp = format!("{id}.tmp");
    let mut file = dir.create(&tmp)?;
    file.write_all(&bytes)?;
    file.flush()?;
    file.sync_all()?;
    drop(file);
    dir.rename(&tmp, &format!("{id}.ready"))
  }
}

#[cfg(all(test, unix))]
mod tests {
  use super::*;
  use std::{fs, os::unix::fs::PermissionsExt, sync::Arc};

  #[test]
  fn handoff_cannot_expand_the_vocabulary_or_replace_an_existing_file()
   {
    let root = tempfile::tempdir().unwrap();
    fs::set_permissions(
      root.path(),
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let log = Directory::open(root.path()).unwrap();
    let dir = log.child("maintenance").unwrap();
    let spool = Spool {
      dir,
      log,
      capacity: BYTES,
    };
    let queue = Arc::new(super::super::queue::Queue::new(
      Service::Authority,
      true,
    ));
    let logger = Logger::new(
      Service::Authority,
      LoggingSettings::for_service(Service::Authority),
      queue,
    )
    .unwrap();
    let row = logger
      .root()
      .unwrap()
      .event(Event::JobRun, Level::Info)
      .operation(Operation::AdminReindex)
      .stage(Stage::Start)
      .build()
      .unwrap();
    let bytes = Handoff::encode(&row).unwrap();
    let id = row.log_event_id;
    assert!(Handoff::decode(&bytes, id).is_ok());
    assert!(
      Handoff::decode(&bytes, "f".repeat(32).parse().unwrap())
        .is_err()
    );
    let mut malformed: Handoff =
      serde_json::from_slice(&bytes).unwrap();
    malformed.version = 2;
    assert!(
      Handoff::decode(
        &serde_json::to_vec(&malformed).unwrap(),
        id
      )
      .is_err()
    );
    malformed.version = 1;
    malformed.event = Event::SecurityOperation;
    malformed.operation = Some(Operation::LoginFinish);
    malformed.outcome = Some(Outcome::Success);
    assert!(
      Handoff::decode(
        &serde_json::to_vec(&malformed).unwrap(),
        id
      )
      .is_err()
    );
    let item = Prepared::from_record(row).unwrap();
    spool.stage(&item).unwrap();
    assert!(spool.stage(&item).is_err());
    assert_eq!(
      spool
        .dir
        .read_bytes(
          &format!("{}.ready", id.as_str()),
          MAX_LINE as u64
        )
        .unwrap(),
      bytes
    );
    let child = spool.dir.child("unexpected.ready").unwrap();
    let child_bytes = child.file.metadata().unwrap().len();
    for recover in [false, true] {
      let used = usage(&spool.dir, recover).unwrap();
      // The rejected duplicate leaves a second copy in .tmp.
      assert_eq!(used.count, 3);
      assert_eq!(
        used.bytes,
        2 * bytes.len() as u64 + child_bytes
      );
      assert_eq!(used.damaged, 1 + u32::from(recover));
      assert_eq!(used.ready.len(), usize::from(recover));
    }
    assert_eq!(spool.stage(&item), Err(Failure::Io));
  }

  #[test]
  fn spool_limits_count_quarantine_and_operational_bytes() {
    let root = tempfile::tempdir().unwrap();
    fs::set_permissions(
      root.path(),
      fs::Permissions::from_mode(0o700),
    )
    .unwrap();
    let log = Directory::open(root.path()).unwrap();
    let dir = log.child("maintenance").unwrap();
    let spool = Spool {
      dir,
      log,
      capacity: BYTES,
    };
    let queue = Arc::new(super::super::queue::Queue::new(
      Service::Authority,
      true,
    ));
    let logger = Logger::new(
      Service::Authority,
      LoggingSettings::for_service(Service::Authority),
      queue,
    )
    .unwrap();
    let row = logger
      .root()
      .unwrap()
      .event(Event::JobRun, Level::Info)
      .operation(Operation::AdminSeed)
      .stage(Stage::Start)
      .build()
      .unwrap();
    let item = Prepared::from_record(row).unwrap();
    let full = spool.log.create("db.log").unwrap();
    full.set_len(BYTES).unwrap();
    assert_eq!(spool.stage(&item), Err(Failure::Capacity));
    full.set_len(0).unwrap();
    let bad = spool.dir.create("orphan.invalid").unwrap();
    bad.set_len(BYTES).unwrap();
    assert_eq!(spool.stage(&item), Err(Failure::Capacity));
    bad.set_len(0).unwrap();
    for i in 1..LIMIT {
      spool.dir.create(&format!("{i:032x}.invalid")).unwrap();
    }
    assert_eq!(spool.stage(&item), Err(Failure::Capacity));
  }
}
