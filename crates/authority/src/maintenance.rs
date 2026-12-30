use super::{
  Failure, WRITER_BUDGET,
  cli::{Command, Notice},
  config::PreparedConfig,
  notify,
};
use sousarc_config::AuthorityFile;
use sousarc_layout::Layout;
use sousarc_logging::{
  Code, Event, Level, LogContext, Operation, Outcome, Stage,
  audit::MaintenanceOwner, storage::DbFailure, writer::Writer,
};
use sousarc_store::SharedStore;
use std::time::Instant;

pub(crate) async fn run(
  command: Command,
  layout: &Layout,
  config: AuthorityFile,
) -> Result<(), Failure> {
  let op = match command {
    Command::SeedSprites { .. } => Operation::AdminSeed,
    Command::Reindex { .. } => Operation::AdminReindex,
    _ => unreachable!(),
  };
  let writer = match Writer::maintenance(
    config.logging,
    &layout.log(),
    &layout.data(),
  ) {
    Ok(writer) => writer,
    Err(error) => {
      notify(error.code());
      return perform(command, layout, config, None)
        .await?
        .publish()
        .map_err(|_| Code::LogIo.into());
    }
  };
  let logger = writer.logger();
  #[cfg(not(test))]
  if let Err(error) = logger.install() {
    notify(error.code());
  }
  let ctx = logger
    .root()
    .inspect_err(|error| notify(error.code()))
    .ok();
  let work = perform(command, layout, config, ctx.as_ref());
  let result = if let Some(ctx) = &ctx {
    let start = Instant::now();
    let _ = ctx
      .event(Event::JobRun, Level::Info)
      .operation(op)
      .stage(Stage::Start)
      .emit();
    let result = work.await;
    let mut row = ctx
      .event(
        Event::JobRun,
        if result.is_ok() {
          Level::Info
        } else {
          Level::Error
        },
      )
      .operation(op)
      .stage(Stage::Stop)
      .duration(start.elapsed());
    row = match &result {
      Ok(_) => row.outcome(Outcome::Success),
      Err(error) => {
        let code = error.code();
        row
          .outcome(match code {
            Code::DbResultUnknown => Outcome::Unknown,
            Code::AuthDenied | Code::ResourceConflict => {
              Outcome::Denied
            }
            _ => Outcome::Failure,
          })
          .code(code)
      }
    };
    let _ = row.emit();
    result
  } else {
    work.await
  };
  if let Err(error) = writer.shutdown(WRITER_BUDGET).await
    && error.code() != Code::StopTimeout
  {
    notify(error.code());
  }
  result?.publish().map_err(|_| Code::LogIo.into())
}

async fn perform(
  command: Command,
  layout: &Layout,
  config: AuthorityFile,
  ctx: Option<&LogContext>,
) -> Result<Notice, Failure> {
  let prepared = PreparedConfig::prepare(layout, config)?;
  let file = layout.config();
  let (store, shutdown) = if let Some(ctx) = ctx {
    let opened = ctx
      .clone()
      .scope(
        prepared.storage.open_observed(&file, ctx.logger()),
      )
      .await?;
    (opened.store, Some(opened.shutdown))
  } else {
    (prepared.storage.open_unlogged(&file).await?, None)
  };
  // SearchReindex resource events are outside the maintenance handoff
  // contract. Observed storage still records the actual DB operations.
  let result = apply(
    command,
    layout,
    &store,
    prepared.authority.max_document_bytes,
    ctx,
  )
  .await;
  drop(store);
  if let Some(shutdown) = shutdown
    && let Err(error) = shutdown.close(WRITER_BUDGET).await
  {
    notify(db_code(&error));
  }
  result
}

fn db_code(error: &anyhow::Error) -> Code {
  error
    .downcast_ref::<DbFailure>()
    .map_or(Code::DbUnavailable, |db| db.code)
}

async fn apply(
  command: Command,
  layout: &Layout,
  store: &SharedStore,
  max_bytes: usize,
  ctx: Option<&LogContext>,
) -> Result<Notice, Failure> {
  let (owner, fresh_keys) = match command {
    Command::SeedSprites {
      owner, fresh_keys, ..
    } => (owner, Some(fresh_keys)),
    Command::Reindex { owner, .. } => (owner, None),
    _ => unreachable!(),
  };
  let protected;
  let owner = match owner.as_deref() {
    Some(value) => value,
    None => {
      protected = MaintenanceOwner::read(&layout.data())?;
      protected.as_str()
    }
  };
  let lookup = sousarc_auth::lookup_user(store, owner);
  let user = match ctx {
    Some(ctx) => ctx.clone().quiet_db().scope(lookup).await,
    None => lookup.await,
  }
  .map_err(|error| db_code(&error))?
  .ok_or(Code::AuthDenied)?;
  let result = if let Some(fresh) = fresh_keys {
    let seed = sousarc_documents::seed_sprites_with_fresh_keys(
      store, &user, max_bytes, fresh,
    );
    match ctx {
      Some(ctx) => ctx.clone().scope(seed).await,
      None => seed.await,
    }
    .map(|_| Notice::Seeded)
  } else {
    sousarc_documents::reindex(store, &user, max_bytes)
      .await
      .map(|_| Notice::Indexed)
  };
  result.map_err(|error| {
    if let Some(db) = error.downcast_ref::<DbFailure>() {
      db.code.into()
    } else {
      Code::JobFailed.into()
    }
  })
}
