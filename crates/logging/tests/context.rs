use http::{HeaderMap, HeaderValue};
use sousarc_logging::*;
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};
use std::{
  collections::HashSet,
  sync::{Arc, Mutex},
};

#[derive(Default)]
struct Capture(Mutex<Vec<Record>>);

impl Sink for Capture {
  fn try_submit(
    &self,
    item: Prepared,
  ) -> Result<(), EmitFailure> {
    let mut rows = self.0.lock().unwrap();
    rows.push(Record::from_line(item.full()).unwrap());
    if let Some(bytes) = item.summary() {
      rows.push(Record::from_line(bytes).unwrap());
    }
    Ok(())
  }
}
fn capture(service: Service) -> (Logger, Arc<Capture>) {
  let sink = Arc::new(Capture::default());
  (
    Logger::new(
      service,
      LoggingSettings::for_service(service),
      sink.clone(),
    )
    .unwrap(),
    sink,
  )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn async_siblings_share_trace_but_never_a_current_event()
{
  let (logger, capture) = capture(Service::Content);
  let mut tasks = tokio::task::JoinSet::new();
  for _ in 0..512 {
    let ctx = logger.root().unwrap();
    tasks.spawn(ctx.scope(async {
      let request = LogContext::current().unwrap();
      let cause = tokio::spawn(LogContext::bind(async {
        tokio::task::yield_now().await;
        LogContext::current()
          .unwrap()
          .event(Event::UpstreamRequest, Level::Error)
          .code(Code::TlsError)
          .outcome(Outcome::Failure)
          .emit()
          .unwrap()
      }))
      .await
      .unwrap();
      request
        .event(Event::HttpResponse, Level::Error)
        .method(Method::Post)
        .route(Route::Api)
        .status(http::StatusCode::BAD_GATEWAY)
        .duration(std::time::Duration::from_millis(2))
        .code(Code::Http5xx)
        .outcome(Outcome::Failure)
        .reference(Relation::CausedBy, cause)
        .emit()
        .unwrap();
    }));
  }
  while let Some(result) = tasks.join_next().await {
    result.unwrap()
  }
  let rows = capture.0.lock().unwrap();
  assert_eq!(rows.len(), 2048);
  assert_eq!(
    rows
      .iter()
      .map(|r| r.trace_id)
      .collect::<HashSet<_>>()
      .len(),
    512
  );
  assert_eq!(
    rows
      .iter()
      .map(|r| r.span_id)
      .collect::<HashSet<_>>()
      .len(),
    1024
  );
  for row in rows.iter().filter(|r| r.refs.is_some()) {
    let id = row.refs.as_ref().unwrap()[0].log_event_id;
    let child =
      rows.iter().find(|r| r.log_event_id == id).unwrap();
    assert_eq!(child.trace_id, row.trace_id);
    assert_eq!(child.parent_span_id, Some(row.span_id));
  }
  assert!(LogContext::current().is_none());
}

#[tokio::test]
async fn recovery_entry_suppresses_nested_and_spawned_observations()
 {
  for service in Service::ALL {
    let (logger, capture) = capture(*service);
    let root = logger.root().unwrap();
    let ctx =
      logger.recovery(Operation::RecoveryEmail).await.unwrap();
    let mut headers = HeaderMap::new();
    headers.insert(
      REQUEST_HEADER,
      HeaderValue::from_static("untrusted"),
    );
    ctx.inject(&mut headers);
    ctx.inquiry_header(&mut headers);
    assert!(headers.is_empty());
    assert!(ctx.inquiry_id().is_none());
    ctx
      .scope(async {
        assert!(root.inquiry_id().is_none());
        let nested = root.clone();
        let result = nested
          .scope(async {
            tokio::spawn(LogContext::bind(async move {
              LogContext::current().unwrap().recovery_failed();
              root
                .event(Event::JobRun, Level::Error)
                .code(Code::SmtpFailed)
                .emit()
            }))
            .await
            .unwrap()
          })
          .await;
        assert_eq!(result, Err(EmitFailure::Restricted));
      })
      .await;
    assert_eq!(capture.0.lock().unwrap().len(), 1);
    logger.flush_recovery_failures();
    logger.flush_recovery_failures();
    let rows = capture.0.lock().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
      rows[0].operation,
      Some(Operation::RecoveryEmail)
    );
    assert_eq!(
      rows[1].operation,
      Some(Operation::AuthRecoverySummary)
    );
    assert_ne!(rows[0].trace_id, rows[1].trace_id);
    assert!(
      rows
        .iter()
        .all(|r| r.duration_ms.is_none() && r.count.is_none())
    );
  }
}

#[test]
fn discard_invalid_or_ambiguous_propagation_as_a_pair() {
  let (authority, _) = capture(Service::Authority);
  let (content, _) = capture(Service::Content);
  let sender = content.root().unwrap();
  assert_eq!(sender.inquiry_id(), Some(sender.trace_id()));
  let local = authority.root().unwrap();
  assert!(local.inquiry_id().is_none());
  assert!(local.child().unwrap().inquiry_id().is_none());
  let mut h = HeaderMap::new();
  for name in [
    TRACE_HEADER,
    PARENT_HEADER,
    REQUEST_HEADER,
    "traceparent",
  ] {
    for _ in 0..2 {
      h.append(name, HeaderValue::from_static("ignored"));
    }
  }
  sender.inject(&mut h);
  assert_eq!(h.len(), 2);
  let peer = authority.from_verified_peer(&h).unwrap();
  assert_eq!(peer.trace_id(), sender.trace_id());
  assert_eq!(peer.inquiry_id(), sender.inquiry_id());
  assert!(peer.clone().restrict().inquiry_id().is_none());
  assert_eq!(
    peer.child().unwrap().inquiry_id(),
    sender.inquiry_id()
  );
  let mut reply = HeaderMap::new();
  peer.inquiry_header(&mut reply);
  assert!(reply.is_empty());
  assert_eq!(peer.parent_span_id(), Some(sender.span_id()));
  for bad in [
    None,
    Some("AABBCCDDEEFFAAFF"),
    Some("0000000000000000"),
    Some("abc,def"),
    Some("f"),
  ] {
    let mut invalid = h.clone();
    invalid.remove(PARENT_HEADER);
    if let Some(value) = bad {
      invalid
        .insert(PARENT_HEADER, HeaderValue::from_static(value));
    }
    let replacement =
      authority.from_verified_peer(&invalid).unwrap();
    assert_ne!(replacement.trace_id(), sender.trace_id());
    assert!(replacement.parent_span_id().is_none());
    assert!(replacement.inquiry_id().is_none());
  }
  h.append(TRACE_HEADER, h[TRACE_HEADER].clone());
  let replacement = authority.from_verified_peer(&h).unwrap();
  assert!(replacement.parent_span_id().is_none());
  assert!(replacement.inquiry_id().is_none());
}

#[test]
fn only_accepted_events_can_be_referenced_and_priority_is_stable()
 {
  let (logger, capture) = capture(Service::Content);
  let ctx = logger.root().unwrap();
  let mut refs = RefSet::default();
  for _ in 0..12 {
    let event =
      ctx.event(Event::JobRun, Level::Info).emit().unwrap();
    refs.add(Relation::RelatedTo, event);
    refs.add(Relation::RelatedTo, event);
  }
  let cause = ctx
    .event(Event::JobRun, Level::Error)
    .code(Code::JobFailed)
    .emit()
    .unwrap();
  refs.add(Relation::CausedBy, cause);
  assert_eq!(refs.links().len(), 8);
  assert_eq!(refs.links()[0].log_event_id, cause.id());
  assert_eq!(
    ctx.event(Event::ComponentReady, Level::Trace).emit(),
    Err(EmitFailure::Disabled)
  );
  assert_eq!(capture.0.lock().unwrap().len(), 14);
}
