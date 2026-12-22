use serde_json::{Value, json};
use sousarc_ssdf::{Document, WriteDocument, decode_named};

fn fixture() -> Value {
  serde_json::from_str(include_str!(
    "fixtures/body-functions.json"
  ))
  .unwrap()
}

#[test]
fn output_kind_requires_a_string_in_json_and_messagepack() {
  for kind in [json!(0), json!({"number":null})] {
    let mut wire = fixture();
    wire["doc-root"]["children"][1]["outputs"][0]["kind"] =
      kind.clone();
    let json_ok =
      serde_json::from_value::<Document>(wire.clone()).is_ok();
    let packed = rmp_serde::to_vec_named(&wire).unwrap();
    let msgpack_ok =
      decode_named::<WriteDocument>(&packed).is_ok();
    assert!(
      !json_ok && !msgpack_ok,
      "accepted {kind}: JSON={json_ok}, MessagePack={msgpack_ok}"
    );
  }
}
