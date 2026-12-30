use sousarc_logging::*;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub(crate) struct Capture(Mutex<Vec<Record>>);

impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    let mut records = self.0.lock().unwrap();
    for bytes in [Some(item.full()), item.summary()]
      .into_iter()
      .flatten()
    {
      assert!(
        !bytes
          .windows(11)
          .any(|window| window == b"K09_PRIVATE")
      );
      let record = Record::from_line(bytes).unwrap();
      assert!(
        record.actor_hash.is_none() && record.key_id.is_none()
      );
      records.push(record);
    }
    Ok(())
  }
}

pub(crate) fn capture() -> (LogContext, Arc<Capture>) {
  let sink = Arc::new(Capture::default());
  let mut settings =
    LoggingSettings::for_service(Service::Authority);
  settings.level = Level::Trace;
  let logger =
    Logger::new(Service::Authority, settings, sink.clone())
      .unwrap();
  (logger.root().unwrap(), sink)
}

impl Capture {
  pub(crate) fn rows(
    &self,
    operation: Operation,
  ) -> Vec<Record> {
    self
      .0
      .lock()
      .unwrap()
      .iter()
      .filter(|row| {
        row.projection == Projection::Full
          && row.operation == Some(operation)
      })
      .cloned()
      .collect()
  }
}

#[tokio::test]
async fn blocking_worker_has_its_own_span_and_inherits_restrictions()
 {
  let (ctx, sink) = capture();
  ctx
    .clone()
    .scope(async {
      super::spawn_blocking(|| {
        super::success(
          Operation::DocumentTransfer,
          Stage::Prepare,
        )
      })
      .await
      .unwrap();
    })
    .await;
  ctx
    .clone()
    .restrict()
    .scope(async {
      super::spawn_blocking(|| {
        super::success(
          Operation::DocumentTransfer,
          Stage::Prepare,
        )
      })
      .await
      .unwrap();
    })
    .await;
  let rows = sink.rows(Operation::DocumentTransfer);
  assert_eq!(rows.len(), 1);
  assert_eq!(rows[0].trace_id, ctx.trace_id());
  assert_eq!(rows[0].parent_span_id, Some(ctx.span_id()));
}

#[tokio::test]
async fn protected_scope_suppresses_children() {
  let (ctx, sink) = capture();
  ctx
    .restrict()
    .scope(async {
      tokio::spawn(LogContext::bind(async {
        super::success(Operation::DocumentWrite, Stage::Commit);
        super::access(Outcome::Denied).await;
      }))
      .await
      .unwrap();
    })
    .await;
  assert!(sink.0.lock().unwrap().is_empty());
}
