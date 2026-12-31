use super::*;
use crate::{WRITER_BUDGET, config::prepare_storage};
use nix::{
  fcntl::{
    Flock, FlockArg, OFlag, RenameFlags, open, openat,
    renameat2,
  },
  sys::stat::Mode,
  unistd::{UnlinkatFlags, geteuid, unlinkat},
};
use serde::{Deserialize, Serialize};
use sousarc_logging::{
  Code, Operation, Reason, Record, Stage, Timestamp,
  audit::{
    Approval, AuditHandle, Authorizer, Identity,
    LocalDisclosure, Lookup, Purpose, Subject, VerifiedUser,
  },
};
use sousarc_store::SharedStore;
use std::{
  fs::File,
  io::{Read, Write},
  os::unix::fs::MetadataExt,
  path::{Component, Path, PathBuf},
};
use uuid::Uuid;

const DENIED: Code = Code::AuditLookupDenied;
const MAX_INPUT: u64 = 8192;
const DIR: OFlag = OFlag::O_DIRECTORY
  .union(OFlag::O_NOFOLLOW)
  .union(OFlag::O_CLOEXEC);
const FILE: OFlag = OFlag::O_NOFOLLOW
  .union(OFlag::O_CLOEXEC)
  .union(OFlag::O_NONBLOCK)
  .union(OFlag::O_NOCTTY);

// All components are opened relative to pinned directories. A ledger
// under a writable ancestor could otherwise be replaced by its reader.
fn directory(path: &Path, trusted: bool) -> Result<File, Code> {
  if !path.is_absolute() {
    return Err(DENIED);
  }
  let search = DIR | OFlag::O_PATH;
  let mut dir = File::from(
    open("/", search, Mode::empty()).map_err(|_| DENIED)?,
  );
  for part in path.components() {
    match part {
      Component::RootDir => continue,
      Component::Normal(name) => {
        dir = File::from(
          openat(&dir, name, search, Mode::empty())
            .map_err(|_| DENIED)?,
        );
      }
      _ => return Err(DENIED),
    }
    if trusted {
      let meta = dir.metadata().map_err(|_| DENIED)?;
      if meta.uid() != 0 || meta.mode() & 0o022 != 0 {
        return Err(DENIED);
      }
    }
  }
  openat(&dir, ".", DIR, Mode::empty())
    .map(File::from)
    .map_err(|_| DENIED)
}

fn private(dir: &File) -> Result<(), Code> {
  let meta = dir.metadata().map_err(|_| DENIED)?;
  if meta.uid() != geteuid().as_raw()
    || meta.mode() & 0o7777 != 0o700
  {
    return Err(DENIED);
  }
  Ok(())
}

fn input(
  dir: &File,
  name: &str,
  uid: u32,
  mode: u32,
) -> Result<Vec<u8>, Code> {
  let file = File::from(
    openat(dir, name, FILE, Mode::empty())
      .map_err(|_| DENIED)?,
  );
  let meta = file.metadata().map_err(|_| DENIED)?;
  if !meta.is_file()
    || meta.nlink() != 1
    || meta.uid() != uid
    || meta.mode() & 0o7777 != mode
    || meta.len() > MAX_INPUT
  {
    return Err(DENIED);
  }
  let mut bytes = Vec::new();
  file
    .take(MAX_INPUT + 1)
    .read_to_end(&mut bytes)
    .map_err(|_| DENIED)?;
  if bytes.len() as u64 != meta.len() {
    return Err(DENIED);
  }
  Ok(bytes)
}

fn workspace(layout: &Layout) -> Result<File, Code> {
  let data = directory(&layout.data(), false)?;
  private(&data)?;
  let dir = File::from(
    openat(&data, "log-admin", DIR, Mode::empty())
      .map_err(|_| DENIED)?,
  );
  private(&dir)?;
  Ok(dir)
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Request {
  id: Uuid,
  operator: Uuid,
  expires: u64,
  action: Action,
}

#[derive(Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct ClosedAssignment {
  since: Timestamp,
  until: Timestamp,
}

#[derive(Deserialize, PartialEq)]
#[serde(
  tag = "type",
  rename_all = "snake_case",
  deny_unknown_fields
)]
enum Action {
  Lookup {
    subject: Uuid,
    login: String,
    from: Timestamp,
    to: Timestamp,
    at: Timestamp,
    assignment: Option<ClosedAssignment>,
    operations: Vec<Operation>,
    purpose: Justification,
  },
  Rotate {
    reason: Reason,
  },
  Discard {
    restore_before: Timestamp,
  },
}

#[derive(Deserialize, PartialEq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Justification {
  AccessRequest,
  Incident,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Grant {
  version: u8,
  operator_uid: u32,
  operator_verified: bool,
  allow_lookup: bool,
  #[serde(default)]
  allow_history: bool,
  allow_keys: bool,
  subject_verified: bool,
  consent: bool,
  request: Request,
}

impl Request {
  fn valid(&self) -> bool {
    let Ok(now) = Timestamp::now() else {
      return false;
    };
    if self.id.is_nil()
      || self.operator.is_nil()
      || self.expires <= (now.millis() / 1000) as u64
    {
      return false;
    }
    match &self.action {
      Action::Lookup {
        subject,
        from,
        to,
        at,
        assignment,
        operations,
        ..
      } => {
        !subject.is_nil()
          && from <= to
          && *to <= now
          && match assignment {
            Some(closed) => {
              closed.since <= *at
                && *at < closed.until
                && closed.until <= now
            }
            None => from <= at && at <= to,
          }
          && !operations.is_empty()
          && operations.len() <= Operation::ALL.len()
          && operations.iter().enumerate().all(|(i, op)| {
            op.allows_actor() && !operations[..i].contains(op)
          })
      }
      Action::Rotate { reason } => {
        matches!(reason, Reason::Manual | Reason::Emergency)
      }
      Action::Discard { restore_before } => {
        *restore_before <= now
      }
    }
  }

  fn lookup(&self) -> Result<Lookup<'_>, Code> {
    let Action::Lookup {
      subject,
      login,
      from,
      to,
      at,
      assignment,
      operations,
      purpose,
    } = &self.action
    else {
      return Err(DENIED);
    };
    Ok(Lookup {
      approval: Approval {
        id: self.id,
        operator: self.operator,
        expires_at: self.expires,
        purpose: match purpose {
          Justification::AccessRequest => {
            Purpose::AccessRequest
          }
          Justification::Incident => Purpose::Incident,
        },
      },
      subject: Subject {
        identity: Identity {
          user: VerifiedUser::new(*subject)?,
          login,
          since: assignment.as_ref().map_or(*from, |a| a.since),
        },
        at: *at,
        until: assignment.as_ref().map(|a| a.until),
      },
      from: *from,
      to: *to,
      operations,
    })
  }
}

struct Ledger {
  dir: Flock<File>,
  path: PathBuf,
  request: Request,
  #[cfg(test)]
  test_owner: Option<u32>,
}

impl Ledger {
  fn open(
    layout: &Layout,
    command: &Command,
  ) -> Result<Self, Code> {
    let path = layout
      .root()
      .join("etc/sousarc/log-approvals/authority");
    let ledger = Self::read(workspace(layout)?, path)?;
    if !matches!(
      (command, &ledger.request.action),
      (Command::AuditLookup, Action::Lookup { .. })
        | (
          Command::AuditKeys,
          Action::Rotate { .. } | Action::Discard { .. }
        )
    ) {
      return Err(DENIED);
    }
    ledger.check()?;
    Ok(ledger)
  }

  fn read(dir: File, path: PathBuf) -> Result<Self, Code> {
    let dir = Flock::lock(dir, FlockArg::LockExclusiveNonblock)
      .map_err(|_| DENIED)?;
    let bytes =
      input(&dir, "request.json", geteuid().as_raw(), 0o600)?;
    let request =
      serde_json::from_slice(&bytes).map_err(|_| DENIED)?;
    Ok(Self {
      dir,
      path,
      request,
      #[cfg(test)]
      test_owner: None,
    })
  }

  // The approval can be revoked or replaced while the query is running.
  // Reopen it by name, check the independent permission and compare every
  // binding, including the operator, reason and exact operation list.
  fn check(&self) -> Result<(), Code> {
    let uid = geteuid().as_raw();
    let owner = 0;
    #[cfg(test)]
    let owner = self.test_owner.unwrap_or(owner);
    if !self.request.valid() || (owner == 0 && uid == 0) {
      return Err(DENIED);
    }
    let dir = directory(&self.path, owner == 0)?;
    let metadata = dir.metadata().map_err(|_| DENIED)?;
    if metadata.uid() != owner
      || metadata.mode() & 0o7777 != 0o750
    {
      return Err(DENIED);
    }
    let bytes = input(&dir, "grant.json", owner, 0o440)?;
    let grant: Grant =
      serde_json::from_slice(&bytes).map_err(|_| DENIED)?;
    let allowed = match &self.request.action {
      Action::Lookup { assignment, .. } => {
        grant.allow_lookup
          && (assignment.is_none() || grant.allow_history)
          && grant.subject_verified
          && grant.consent
      }
      _ => grant.allow_keys,
    };
    if grant.version != 1
      || !allowed
      || !grant.operator_verified
      || grant.operator_uid != uid
      || grant.request != self.request
      || !self.request.valid()
    {
      return Err(DENIED);
    }
    Ok(())
  }

  async fn verify_subject(
    &self,
    store: &SharedStore,
  ) -> Result<(), Code> {
    self.check()?;
    let Action::Lookup {
      subject,
      login,
      assignment,
      ..
    } = &self.request.action
    else {
      return Err(DENIED);
    };
    // Closed assignments are verified against the encrypted binding by
    // AuditHandle on every check, including release. The current owner of
    // this login may be a different account and cannot attest to the past.
    if assignment.is_some() {
      return Ok(());
    }
    let user = sousarc_auth::lookup_user(store, login)
      .await
      .map_err(|_| Code::AuditUnavailable)?
      .ok_or(DENIED)?;
    if user.id != *login
      || Uuid::parse_str(&user.key).ok() != Some(*subject)
    {
      return Err(DENIED);
    }
    self.check()
  }
}

struct Authority<'a> {
  ledger: &'a Ledger,
  store: &'a SharedStore,
}

#[async_trait::async_trait]
impl Authorizer for Authority<'_> {
  async fn permits(&self, query: &Lookup<'_>) -> bool {
    self.check_permission(query).await.is_ok()
  }

  async fn check_permission(
    &self,
    query: &Lookup<'_>,
  ) -> Result<(), Code> {
    let expected = self.ledger.request.lookup()?;
    let a = &query.approval;
    let b = &expected.approval;
    if a.id != b.id
      || a.operator != b.operator
      || a.expires_at != b.expires_at
      || a.purpose != b.purpose
      || query.subject != expected.subject
      || query.from != expected.from
      || query.to != expected.to
      || query.operations != expected.operations
    {
      return Err(DENIED);
    }
    self.ledger.verify_subject(self.store).await
  }
}

#[derive(Serialize)]
struct Fact {
  timestamp: Timestamp,
  operation: Operation,
  outcome: sousarc_logging::Outcome,
  code: Option<Code>,
}

fn fact(row: &Record) -> Result<Fact, Code> {
  if row.actor_hash.is_some()
    || row.key_id.is_some()
    || row.refs.is_some()
    || row.count.is_some()
  {
    return Err(Code::AuditIntegrity);
  }
  Ok(Fact {
    timestamp: row.timestamp,
    operation: row.operation.ok_or(Code::AuditIntegrity)?,
    outcome: row.outcome.ok_or(Code::AuditIntegrity)?,
    code: row.code,
  })
}

fn create(dir: &File, name: &str) -> Result<File, Code> {
  let flags =
    FILE | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_WRONLY;
  let file = File::from(
    openat(dir, name, flags, Mode::from_bits_truncate(0o600))
      .map_err(|_| DENIED)?,
  );
  let meta = file.metadata().map_err(|_| Code::LogIo)?;
  if meta.uid() != geteuid().as_raw()
    || meta.nlink() != 1
    || meta.mode() & 0o7777 != 0o600
  {
    return Err(DENIED);
  }
  Ok(file)
}

fn write_facts(
  output: &mut File,
  facts: &[Fact],
) -> Result<(), Code> {
  let bytes = serde_json::to_vec(facts)
    .map_err(|_| Code::AuditIntegrity)?;
  output.write_all(&bytes).map_err(|_| Code::LogIo)?;
  output.sync_all().map_err(|_| Code::LogIo)
}

async fn publish(
  ledger: &Ledger,
  proof: LocalDisclosure<'_>,
  facts: &[Fact],
) -> Result<(), Code> {
  let dir = &*ledger.dir;
  let mut output = create(dir, ".result")?;
  let mut published = false;
  let result = async {
    write_facts(&mut output, facts)?;
    proof
      .release(|| {
        ledger.check()?;
        renameat2(
          dir,
          ".result",
          dir,
          "result.json",
          RenameFlags::RENAME_NOREPLACE,
        )
        .map_err(|_| Code::LogIo)
      })
      .await?;
    published = true;
    dir.sync_all().map_err(|_| Code::LogIo)
  }
  .await;
  if result.is_err() {
    let name =
      if published { "result.json" } else { ".result" };
    let _ = unlinkat(dir, name, UnlinkatFlags::NoRemoveDir);
  }
  result
}

async fn lookup(
  ledger: &Ledger,
  store: &SharedStore,
  audit: &AuditHandle,
  ctx: &LogContext,
  writer: &Writer,
) -> Result<(), Code> {
  let query = match ledger.request.lookup() {
    Ok(query) => query,
    Err(code) => {
      ctx.observe_lookup_failure(code).await;
      return Err(code);
    }
  };
  let authorizer = Authority { ledger, store };
  let mut facts = Vec::new();
  let result = audit
    .lookup_for_release(
      ctx,
      &query,
      &authorizer,
      writer,
      |page| {
        ledger.check()?;
        for record in page {
          facts.push(fact(record)?);
        }
        Ok(())
      },
    )
    .await;
  let drained = audit
    .drain_until(tokio::time::Instant::now() + WRITER_BUDGET)
    .await;
  let proof = result?;
  // The lookup has already recorded its stop. Only failures
  // after obtaining the proof belong to this caller.
  if let Err(code) = drained {
    ctx.observe_access_failure(Stage::Drain, code).await;
    return Err(code);
  }
  let result = publish(ledger, proof, &facts).await;
  if let Err(code) = result {
    ctx.observe_access_failure(Stage::Release, code).await;
  }
  result
}

fn consume_key_approval(ledger: &Ledger) -> Result<(), Code> {
  ledger.check()?;
  let used = File::from(
    openat(&*ledger.dir, "used", DIR, Mode::empty())
      .map_err(|_| DENIED)?,
  );
  private(&used)?;
  // The marker survives an interrupted or indeterminate key change.
  let marker = create(&used, &ledger.request.id.to_string())?;
  marker.sync_all().map_err(|_| Code::LogIo)?;
  used.sync_all().map_err(|_| Code::LogIo)?;
  ledger.check()
}

async fn keys(
  ledger: &Ledger,
  audit: &AuditHandle,
  ctx: &LogContext,
) -> Result<(), Code> {
  if let Err(code) = consume_key_approval(ledger) {
    ctx.observe_access_failure(Stage::Verify, code).await;
    return Err(code);
  }
  match ledger.request.action {
    Action::Rotate { reason } => {
      audit.rotate(reason).await.map(|_| ())
    }
    Action::Discard { restore_before } => {
      audit.discard_retired(restore_before).await.map(|_| ())
    }
    Action::Lookup { .. } => Err(DENIED),
  }
}

pub(crate) async fn run(
  command: Command,
  layout: &Layout,
  config: AuthorityFile,
  ctx: &LogContext,
  writer: &Writer,
) -> Result<(), Failure> {
  let ledger = match Ledger::open(layout, &command) {
    Ok(ledger) => ledger,
    Err(code) => {
      denied(ctx, &command, code).await;
      return Err(code.into());
    }
  };
  execute(command, layout, config, ctx, writer, &ledger).await
}

// Record failures before the lookup or key approval check starts.
async fn denied(
  ctx: &LogContext,
  command: &Command,
  code: Code,
) {
  if matches!(command, Command::AuditLookup) {
    ctx.observe_lookup_failure(code).await;
  } else {
    ctx.observe_access_failure(Stage::Verify, code).await;
  }
}

async fn execute(
  command: Command,
  layout: &Layout,
  config: AuthorityFile,
  ctx: &LogContext,
  writer: &Writer,
  ledger: &Ledger,
) -> Result<(), Failure> {
  let open = async {
    prepare_storage(config.storage, layout)?
      .open_observed(&layout.config(), ctx.logger())
      .await
  };
  let opened = match open.await {
    Ok(opened) => opened,
    Err(error) => {
      denied(ctx, &command, error.code()).await;
      return Err(error.into());
    }
  };
  let result = ctx
    .clone()
    .quiet_db()
    .scope(async {
      let store = &opened.store;
      let prepare = async {
        if matches!(command, Command::AuditLookup) {
          ledger.verify_subject(store).await?;
        }
        ledger.check()?;
        let audit = AuditHandle::open(
          store.clone(),
          ctx.logger().clone(),
          &layout.data(),
        )
        .await?;
        if audit.destination().is_none() {
          return Err(Code::AuditUnavailable);
        }
        Ok(audit)
      };
      let audit = match prepare.await {
        Ok(audit) => audit,
        Err(code) => {
          denied(ctx, &command, code).await;
          return Err(code);
        }
      };
      match command {
        Command::AuditLookup => {
          lookup(ledger, store, &audit, ctx, writer).await
        }
        Command::AuditKeys => {
          let result = keys(ledger, &audit, ctx).await;
          let drained = audit
            .drain_until(
              tokio::time::Instant::now() + WRITER_BUDGET,
            )
            .await;
          result.and(drained)
        }
        _ => Err(DENIED),
      }
    })
    .await;
  drop(opened.store);
  let closed = opened
    .shutdown
    .close(WRITER_BUDGET)
    .await
    .map_err(|_| Code::DbUnavailable);
  result.and(closed.map(|_| ())).map_err(Failure::from)
}

#[cfg(test)]
mod tests;
