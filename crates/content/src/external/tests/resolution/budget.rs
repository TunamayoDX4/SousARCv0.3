use super::*;
use sousarc_logging::{
  Code, Event, Level, Operation, Outcome, Record, Stage,
};
use sousarc_ssdf::resolution::{Issue, MAX_BYTES};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const MIB: usize = 1024 * 1024;

fn key(id: usize) -> String {
  format!("01900123-4567-7000-8001-{id:012}")
}

impl Dependencies {
  pub(in super::super) fn large(
    &self,
    resource: &str,
    uri: &Uri,
  ) -> Response {
    let mut path = resource.split('/');
    let document = path.nth(1).unwrap();
    let id = document
      .rsplit_once('-')
      .unwrap()
      .1
      .parse::<usize>()
      .unwrap();
    let version =
      json!({"key":document,"version":"one","revision":"7"});
    let kind = path.next().unwrap();
    if kind == "version" {
      return Json(version).into_response();
    }
    assert_eq!(kind, "dependency");
    #[derive(Deserialize)]
    struct Budget {
      bytes: usize,
      version: String,
    }
    let Query(q) = Query::<Budget>::try_from_uri(uri).unwrap();
    assert_eq!(q.version, "one");
    let limit = q.bytes;
    let size = match id {
      1..=4 => 9 * MIB,
      5 => 7 * MIB,
      6 => 1,
      // A broken authority ignores the requested size.
      7 => return vec![b'x'; limit + 8].into_response(),
      8 => {
        return StatusCode::INTERNAL_SERVER_ERROR
          .into_response();
      }
      _ => panic!("unexpected dependency"),
    };
    let mut body = example()["sources"][0]["body"].take();
    body["doc-root"]["children"][0]["children"][0]["children"]
      [0]["text"] = Value::String("x".repeat(size));
    let bytes = serde_json::to_vec(&("title", body)).unwrap();
    if bytes.len() - 3 > limit {
      self.reads.lock().unwrap().push((id, limit, 0));
      return (
        StatusCode::PAYLOAD_TOO_LARGE,
        Json(json!({"error":"payload_too_large"})),
      )
        .into_response();
    }
    self
      .reads
      .lock()
      .unwrap()
      .push((id, limit, bytes.len()));
    bytes.into_response()
  }
}

fn root(ids: &[usize]) -> Value {
  let mut root = example()["body"].take();
  let references = ids.iter().enumerate().map(|(n, id)| {
    json!({
      "type": "block_reference", "key": annotation_key(n as u64 + 1),
      "ref": {
        "kind": "retrieve", "document": key(*id),
        "target": {"kind": "heading", "key": "Q000000011A"}
      }
    })
  });
  root["doc-root"]["children"] =
    Value::Array(references.collect());
  root
}

fn check_partial(rows: &[Record], op: Operation) {
  let mut partial = rows
    .iter()
    .filter(|r| r.code == Some(Code::PartialResult));
  let row = partial.next().unwrap();
  assert!(partial.next().is_none());
  assert_eq!(row.event, Event::ResourceOperation);
  assert_eq!(row.operation, Some(op));
  assert_eq!(row.level, Level::Warn);
  assert_eq!(row.stage, Some(Stage::Incomplete));
  assert_eq!(row.outcome, Some(Outcome::Success));
}

async fn observed_export(
  f: &Fixture,
  path: &str,
  limited: bool,
) -> Value {
  let (logger, sink) = crate::logging_tests::capture();
  let reply = logger
    .root()
    .unwrap()
    .scope(f.get("grant1", path))
    .await;
  assert_eq!(reply.status(), StatusCode::OK);
  let rows = sink.rows();
  let mut exports = rows.iter().filter(|r| {
    r.event == Event::ResourceOperation
      && r.operation == Some(Operation::DocumentExport)
  });
  let export = exports.next().unwrap();
  assert!(exports.next().is_none());
  if limited {
    check_partial(&rows, Operation::DocumentExport);
  } else {
    assert_eq!(export.level, Level::Debug);
    assert_eq!(export.stage, Some(Stage::Confirmed));
    assert_eq!(export.outcome, Some(Outcome::Success));
    assert_eq!(export.code, None);
    assert!(
      rows.iter().all(|r| r.code != Some(Code::PartialResult))
    );
  }
  success(reply).await
}

#[tokio::test]
async fn dependency_transfers_within_budget_and_skips_repeated_oversized_bodies()
 {
  let (f, id) = fixture().await;
  let path = format!(
    "/documents/{id}/export?resolution=resolved&format=annotated"
  );
  let mut cold = None;
  for warm in [false, true] {
    if warm {
      // Save the 7 MiB dependency by itself, then ask for it after
      // the 9 MiB dependency has reduced the remaining budget.
      *f.a.annotated_body.lock().unwrap() = Some(root(&[5]));
      f.a.generation.fetch_add(1, SeqCst);
      let view = observed_export(&f, &path, false).await;
      assert_eq!(view["diagnostics"], json!([]));
      f.a.references.reads.lock().unwrap().clear();
    }
    *f.a.annotated_body.lock().unwrap() =
      Some(root(&[1, 2, 3, 4, 4, 5, 6]));
    f.a.generation.fetch_add(1, SeqCst);
    let view = observed_export(&f, &path, true).await;
    let reads = std::mem::take(
      &mut *f.a.references.reads.lock().unwrap(),
    );
    let sent = reads.iter().map(|r| r.2).sum::<usize>();
    assert!(sent <= MAX_BYTES);
    let ids: Vec<_> = reads.iter().map(|r| r.0).collect();
    assert_eq!(
      ids,
      if warm {
        // Save the 7 MiB dependency by itself, then ask for it after
        // the 9 MiB dependency has reduced the remaining budget.
        vec![1, 2, 3, 4]
      } else {
        vec![1, 2, 3, 4, 5, 6]
      }
    );
    assert_eq!(reads[0].1, MAX_BYTES);
    assert!(reads[0].2 > 9 * MIB);
    for &(id, limit, bytes) in &reads[1..] {
      assert_eq!(limit, MAX_BYTES - (reads[0].2 - 3));
      assert_eq!(bytes > 0, id == 6);
    }
    assert_eq!(view["sources"].as_array().unwrap().len(), 2);
    assert_eq!(view["sources"][1]["document"], key(6));
    let issues = view["diagnostics"].as_array().unwrap();
    assert_eq!(issues.len(), 5);
    assert!(issues.iter().all(|d| d["issue"] == "limit"));
    let display = json!([
      view["markdown"],
      view["sources"],
      view["diagnostics"]
    ]);
    if let Some(previous) = cold {
      assert_eq!(display, previous);
    }
    cold = Some(display);
  }
}

#[tokio::test]
async fn receiver_bounds_successful_replies_and_propagates_authority_errors()
 {
  let (f, id) = fixture().await;
  let path = format!(
    "/documents/{id}/export?resolution=resolved&format=annotated"
  );
  *f.a.annotated_body.lock().unwrap() = Some(root(&[1, 7]));
  let view = observed_export(&f, &path, true).await;
  assert_eq!(view["diagnostics"][0]["issue"], "limit");
  let (logger, sink) = crate::logging_tests::capture();
  let rpc = logger
    .root()
    .unwrap()
    .scope(f.tool(
      "get_document",
      json!({"handle":id,"format":"markdown"}),
    ))
    .await;
  assert!(
    rpc["result"]["content"][0]["text"]
      .as_str()
      .unwrap()
      .contains(Issue::Limit.message())
  );
  check_partial(&sink.rows(), Operation::DocumentRead);
  *f.a.annotated_body.lock().unwrap() = Some(root(&[8]));
  f.a.generation.fetch_add(1, SeqCst);
  assert_eq!(
    f.get("grant1", &path).await.status(),
    StatusCode::INTERNAL_SERVER_ERROR
  );
}
