use super::*;
use crate::{Code, Event, Logger, Operation, Outcome};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

fn item(event: Event, level: Level) -> Prepared {
  let logger = Logger::new(
    Service::Authority,
    crate::LoggingSettings::for_service(Service::Authority),
    Arc::new(Queue::new(Service::Authority, false)),
  )
  .unwrap();
  let root = logger.root().unwrap();
  let mut wrapper = root.event(event, level);
  if level == Level::Error {
    wrapper = wrapper.code(Code::UnknownFailure);
  }
  if event == Event::SecurityOperation {
    wrapper = wrapper
      .operation(Operation::LoginFinish)
      .outcome(Outcome::Unknown);
  }
  Prepared::from_record(wrapper.build().unwrap()).unwrap()
}

#[test]
fn limits_charge_both_lines_and_reserve_the_error_lane() {
  let queue = Queue::new(Service::Authority, false);
  let normal = item(Event::JobRun, Level::Info);
  let error = item(Event::JobRun, Level::Error);
  for _ in 0..MAX_OPS - ERROR_SLOTS {
    queue.try_submit(normal.clone()).unwrap();
  }
  assert_eq!(
    queue.try_submit(normal.clone()),
    Err(EmitFailure::Full)
  );
  for _ in 0..ERROR_SLOTS {
    queue.try_submit(error.clone()).unwrap();
  }
  assert!(
    queue.try_submit(error.clone()) == Err(EmitFailure::Full)
  );
  let mut health = super::super::health::Health::new(
    Service::Authority,
    queue.status.clone(),
  );
  let mut reported = Rejections::default();
  queue.notify_rejections(&mut health, &mut reported);
  let notices = health.take_notices();
  assert_eq!(notices.len(), 2);
  assert_eq!(notices[&(Level::Warn, Code::LogQueueFull)], 2);
  // One ordinary record plus an ERROR with its projection.
  assert_eq!(notices[&(Level::Error, Code::LogDropped)], 3);
  assert_eq!(queue.status().overflow_lines, 3);
  assert!(
    queue.status().operational_queue_bytes
      == (MAX_OPS - ERROR_SLOTS) * normal.encoded_len()
        + ERROR_SLOTS * error.encoded_len()
  );

  let mut lane = Lane {
    bytes: MAX_OP_BYTES - ERROR_BYTES - normal.encoded_len(),
    ..Default::default()
  };
  lane
    .push(Item {
      data: normal.clone(),
      receipt: None,
    })
    .unwrap();
  assert_eq!(
    lane.push(Item {
      data: normal,
      receipt: None
    }),
    Err(EmitFailure::Full)
  );
  lane.bytes = MAX_OP_BYTES - error.encoded_len() + 1;
  assert!(
    lane.push(Item {
      data: error,
      receipt: None
    }) == Err(EmitFailure::Full)
  );
  let audit = item(Event::SecurityOperation, Level::Error);
  lane.bytes = MAX_AUDIT_BYTES - audit.encoded_len();
  lane
    .push(Item {
      data: audit.clone(),
      receipt: None,
    })
    .unwrap();
  assert_eq!(
    lane.push(Item {
      data: audit,
      receipt: None
    }),
    Err(EmitFailure::Full)
  );
}

#[tokio::test]
async fn audit_waits_only_for_observations_and_yields_to_operations()
 {
  let queue = Queue::new(Service::Authority, false);
  let audit = item(Event::SecurityOperation, Level::Error);
  for _ in 0..MAX_AUDIT {
    queue.submit_audit(audit.clone()).await.unwrap();
  }
  assert_eq!(
    queue.deliver(audit.clone()).await,
    Err(EmitFailure::Full)
  );
  assert_eq!(queue.status().overflow_lines, 0);
  let started = Instant::now();
  assert_eq!(
    queue.submit_audit(audit.clone()).await,
    Err(EmitFailure::Timeout)
  );
  assert!(started.elapsed() >= OBSERVE_WAIT);
  assert_eq!(queue.status().observation_timeouts, 1);
  assert_eq!(queue.status().overflow_lines, 2);
  queue
    .try_submit(item(Event::JobRun, Level::Info))
    .unwrap();
  let deadline = Instant::now() + Duration::from_secs(1);
  for _ in 0..AUDIT_BURST {
    assert!(
      matches!(queue.next(deadline), Work::Item(item) if item.data.record().category.is_audit())
    );
  }
  assert!(
    matches!(queue.next(deadline), Work::Item(item) if !item.data.record().category.is_audit())
  );
  queue.close();
  assert_eq!(
    queue.submit_audit(audit).await,
    Err(EmitFailure::Closed)
  );
}

#[tokio::test]
async fn close_wakes_a_waiting_observer() {
  let queue = Arc::new(Queue::new(Service::Authority, false));
  let audit = item(Event::SecurityOperation, Level::Info);
  for _ in 0..MAX_AUDIT {
    queue.submit_audit(audit.clone()).await.unwrap();
  }
  let observer = queue.clone();
  let waiting =
    tokio::spawn(
      async move { observer.submit_audit(audit).await },
    );
  tokio::task::yield_now().await;
  queue.close();
  assert_eq!(waiting.await.unwrap(), Err(EmitFailure::Closed));
}
