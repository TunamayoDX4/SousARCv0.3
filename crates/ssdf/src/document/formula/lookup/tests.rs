//! v0.2 lookup examples 6, 7 and 9 in all three formula placements.
use super::super::Document;
use serde_json::{Value, json};
use sousarc_test_assertions::assert_eq_redacted as assert_eq;

const NAMES: &str = r#"lookup_row(table("people0000A"), 0, "^(Beryl|Mica)$", offset(1), "regex").text()"#;
const TEENS: &str = r#"lookup_row(table("people0000A"), 1, "^1\\d$", offset(-1), "regex").text()"#;
const ROWS: &str = r#"lookup_column(table("people0000A"), row_name("Beryl"), "24", row_name("Mica")).text()"#;
const TABLE: &str = "/doc-root/children/2";
const CELL: &str =
  "/doc-root/children/3/body/rows/0/cols/0/formula";

fn fixture(source: &str) -> Value {
  let mut body: Value = serde_json::from_str(include_str!(
    "../../../../tests/fixtures/body-functions.json"
  ))
  .unwrap();
  let tables: Value = serde_json::from_str(include_str!(
    "../../../../tests/fixtures/table-functions.json"
  ))
  .unwrap();
  body["schema_version"] = json!(15);
  *body.pointer_mut(TABLE).unwrap() =
    tables["doc-root"]["children"][0].clone();
  *body.pointer_mut(CELL).unwrap() =
    json!({"language_version":4,"source":source});
  body
}

fn rows(body: &mut Value) -> &mut Value {
  &mut body.pointer_mut(TABLE).unwrap()["body"]["rows"]
}

fn result(body: Value) -> Value {
  let doc: Document = serde_json::from_value(body).unwrap();
  let read = |direct| {
    serde_json::to_value(doc.measure_functions(direct).0)
      .unwrap()
  };
  let output = read(false);
  assert!(output == read(true));
  output["totalCell0A"].clone()
}

#[test]
fn old_examples_survive_storage_in_every_placement() {
  for (source, expected) in
    [(NAMES, "24"), (TEENS, "Mica"), (ROWS, "18")]
  {
    let mut body = fixture(source);
    let formula = body.pointer(CELL).unwrap().clone();
    for path in [
      "/doc-root/children/0/children/1/outputs/0",
      "/doc-root/children/1/outputs/0",
    ] {
      let output = body.pointer_mut(path).unwrap();
      output["kind"] = json!("text");
      output["formula"] = formula.clone();
    }
    let doc: Document =
      serde_json::from_value(body.clone()).unwrap();
    let stored =
      crate::unpack(&crate::pack(&doc).unwrap(), 1 << 20)
        .unwrap();
    assert_eq!(serde_json::to_value(&stored).unwrap(), body);
    for key in ["totalCell0A", "output0000A", "output0001A"] {
      let trial = stored.0.preview(key.into(), source).unwrap();
      assert_eq!(trial.language_version, Some(4));
      assert_eq!(
        serde_json::to_value(trial.results).unwrap()[key],
        json!({"kind":"text","text":expected})
      );
    }
    assert_eq!(result(body.clone())["text"], expected);
    body.pointer_mut(CELL).unwrap()["language_version"] =
      json!(3);
    assert!(serde_json::from_value::<Document>(body).is_err());
  }
}

#[test]
fn names_follow_rows_without_removing_the_name_column() {
  let mut body = fixture(ROWS);
  rows(&mut body).as_array_mut().unwrap().swap(1, 3);
  assert_eq!(result(body.clone())["text"], "18");
  for (source, expected) in [
    (ROWS.replace("\"24\"", "\"Beryl\""), "Mica"),
    (ROWS.replace("row_name(\"Mica\")", "offset(-1)"), "18"),
    (ROWS.replace("row_name(\"Beryl\")", "2"), "18"),
    (ROWS.replace("row_name(\"Beryl\")", r#"row_name(cell_ref(table("people0000A"),2,0).text())"#), "18"),
    (ROWS.replace("\"24\"", "\"2[0-9]\"").replace(").text()", ", \"regex\").text()"), "18"),
  ] {
    body.pointer_mut(CELL).unwrap()["source"] = json!(source);
    assert_eq!(result(body.clone())["text"], expected);
  }
  let mut original = fixture(ROWS);
  let first = &mut rows(&mut original)[1]["cols"];
  first[0]["colspan"] = json!(2);
  first[1] = json!({"type":"dummy","count":1});
  original.pointer_mut(CELL).unwrap()["source"] =
    json!(ROWS.replace("\"24\"", "\"Beryl\""));
  assert_eq!(result(original)["text"], "Mica");
}

#[test]
fn current_table_keeps_plain_names_and_aggregates_unchanged() {
  let mut body = fixture(ROWS);
  let source = ROWS.replace(r#"table("people0000A")"#, "self");
  rows(&mut body)[3]["cols"][2] = json!({
    "type":"function_cell", "key":"Cell000027A",
    "formula":{"language_version":4,"source":source}
  });
  let doc: Document = serde_json::from_value(body).unwrap();
  let values =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  assert_eq!(values["Cell000027A"]["text"], "18");
  assert_eq!(values["output0000A"]["text"], "72");
  let plain = r#"lookup_column(table("people0000A"), "Beryl", "24", "Mica").text()"#;
  assert_eq!(
    result(fixture(plain))["message"],
    "この方向に見出しがありません"
  );
}

#[test]
fn invalid_names_are_never_misses_even_when_the_term_is_absent()
{
  let source = format!(
    "if_missing({}, \"fallback\")",
    ROWS.replace("\"24\"", "\"none\"")
  );
  let body = fixture(&source);
  assert_eq!(result(body.clone())["text"], "fallback");
  let check = |input, part: &str| {
    let value = result(input);
    assert!(
      value["message"]
        .as_str()
        .is_some_and(|s| s.contains(part))
    );
  };
  for name in ["Beryl", "Mica"] {
    let mut duplicate = body.clone();
    rows(&mut duplicate)[3]["cols"][0]["children"][0]["text"] =
      json!(name);
    check(duplicate, "複数");
    check(
      fixture(&source.replace(name, "lost")),
      "一致する行名",
    );
    check(fixture(&source.replace(name, "")), "空の行名");
  }
  let mut merged = body.clone();
  rows(&mut merged)[1]["cols"][0]["rowspan"] = json!(2);
  rows(&mut merged)[2]["cols"][0] =
    json!({"type":"dummy","count":1});
  check(merged, "複数");
  let mut wrong_axis = body.clone();
  wrong_axis.pointer_mut(TABLE).unwrap()["header"]["settings"]
    ["header_position"] = json!("first_column");
  check(wrong_axis, "先頭行");
  for (formula, diagnostic) in [
    ("1 / 0", "0 で"),
    (r#"cell_ref(table("report0000A"), 0, 0).text()"#, "循環"),
  ] {
    let mut invalid = body.clone();
    rows(&mut invalid)[3]["cols"][0] = json!({"type":"function_cell","key":"Cell000023A",
      "formula":{"language_version":1,"source":formula}});
    check(invalid, diagnostic);
    invalid = fixture(NAMES);
    rows(&mut invalid)[3]["cols"][0] = json!({"type":"function_cell","key":"Cell000023A",
      "formula":{"language_version":1,"source":formula}});
    assert_eq!(result(invalid)["text"], "24");
  }
  for bad in [
    r#"row_name("Beryl")"#,
    r#"lookup_row(self,row_name("Beryl"),"x",1).text()"#,
    r#"lookup_column(self,row_name(0),"x",1).text()"#,
    r#"lookup_column(self,0,"x",row_name(1)).text()"#,
  ] {
    assert!(
      serde_json::from_value::<Document>(fixture(bad)).is_err()
    );
  }
}

#[test]
fn only_regex_misses_use_the_fallback() {
  let query = |pattern: &str| {
    format!(
      "if_missing({}, \"no\")",
      NAMES.replace("^(Beryl|Mica)$", pattern)
    )
  };
  for (pattern, expected) in
    [("", "24"), ("^$", "no"), ("ic", "18"), ("^not$", "no")]
  {
    assert_eq!(
      result(fixture(&query(pattern)))["text"],
      expected
    );
  }
  for pattern in [
    "[",
    "(?=a)",
    "a{10000000}",
    &format!("{}a{}", "(".repeat(33), ")".repeat(33)),
    &"あ".repeat(1025),
  ] {
    let failure = result(fixture(&query(pattern)));
    assert!(
      failure["message"]
        .as_str()
        .unwrap()
        .contains("正規表現")
    );
  }
  let unique =
    query("Ber").replace("\"regex\"", "\"regex\", \"unique\"");
  assert_eq!(
    result(fixture(&unique))["message"],
    "検索に一致する位置が複数あります"
  );
  let dynamic = NAMES.replace(
    r#""^(Beryl|Mica)$""#,
    r#"cell_ref(table("people0000A"),1,0).text()"#,
  );
  assert_eq!(result(fixture(&dynamic))["text"], "18");
  let mut long = fixture(&query("z$"));
  for i in 1..=3 {
    rows(&mut long)[i]["cols"][0]["children"][0]["text"] =
      json!("a".repeat(360_000));
  }
  assert_eq!(
    result(long)["message"],
    "正規表現の走査量が上限を超えました"
  );
}

#[test]
fn regex_limits_are_shared_even_after_failures_and_cached_reads()
 {
  use super::{
    Budget, MAX_REGEX_BUILDS, MAX_REGEX_BYTES, MatchMode,
    Matcher,
  };
  let mut budget = Budget::default();
  let mut compile = |pattern: &str| {
    Matcher::new(MatchMode::Regex, pattern.into(), &mut budget)
  };
  for _ in 1..MAX_REGEX_BUILDS {
    assert!(compile("[").is_err());
  }
  let regex = compile(&"a".repeat(1024)).unwrap();
  assert!(
    compile("x").err().map(|e| e.message())
      == Some("正規表現のコンパイル回数が上限を超えました")
  );
  let text = "a".repeat(MAX_REGEX_BYTES / 2);
  for _ in 0..2 {
    assert!(regex.matches(&text, &mut budget).unwrap());
  }
  assert!(regex.matches("a", &mut budget).is_err());
}
