use serde_json::{Value, json};
use sousarc_ssdf::{Document, pack, unpack};

fn fixture() -> Value {
  serde_json::from_str(include_str!(
    "fixtures/table-functions.json"
  ))
  .unwrap()
}

#[test]
fn language_two_is_opt_in_and_mixes_with_old_expressions() {
  let input = fixture();
  assert_eq!(sousarc_ssdf::SCHEMA_VERSION, 15);
  let mut doc: Document =
    serde_json::from_value(input.clone()).unwrap();
  let recovered =
    unpack(&pack(&doc).unwrap(), 1 << 20).unwrap();
  assert_eq!(serde_json::to_value(&recovered).unwrap(), input);
  let actual =
    serde_json::to_value(doc.evaluate_functions()).unwrap();
  for (key, text) in [
    ("lookupRow0A", "24"),
    ("lookupCol0A", "18"),
    ("alternate0A", "未登録"),
    ("emptyText0A", ""),
    ("legacyRef0A", "25"),
    ("totalCell0A", "72"),
    ("meanValue0A", "21"),
    ("highValue0A", "30"),
    ("lowValue00A", "18"),
    ("numCount00A", "3"),
    ("allCount00A", "8"),
  ] {
    assert_eq!(
      actual[key]["text"], text,
      "{key}: {}",
      actual[key]
    );
  }
  assert_eq!(
    actual["lookupOne0A"]["children"],
    input["doc-root"]["children"][0]["body"]["rows"][1]["cols"]
      [1]["children"]
  );
  doc.set_exports(vec![]).unwrap();
  assert_eq!(doc.schema_version(), 12);
  let mut old = input.clone();
  old["schema_version"] = json!(11);
  assert!(serde_json::from_value::<Document>(old).is_err());
  for version in [0, 1, 3] {
    let mut bad = input.clone();
    bad["doc-root"]["children"][1]["body"]["rows"][0]["cols"]
      [0]["formula"]["language_version"] = json!(version);
    assert!(serde_json::from_value::<Document>(bad).is_err());
  }
}

const SOURCE: &str =
  "/doc-root/children/1/body/rows/0/cols/0/formula/source";

fn formula(source: &str) -> Value {
  let mut value = fixture();
  *value.pointer_mut(SOURCE).unwrap() = json!(source);
  value
}

fn run(value: Value) -> Value {
  let doc: Document = serde_json::from_value(value).unwrap();
  serde_json::to_value(doc.evaluate_functions()).unwrap()["lookupRow0A"].take()
}

#[test]
fn lookup_uses_authored_order_and_can_require_a_unique_first_data_column()
 {
  let mut value = fixture();
  let children = &mut value["doc-root"]["children"];
  let report = &mut children[1]["body"]["rows"][0]["cols"];
  report[1]["formula"]["source"] = json!(
    r#"lookup_row(table("people0000A"),0,"Beryl",column_index(),"exact","unique").number()"#
  );
  let read = |body: &Value| {
    let doc: Document =
      serde_json::from_value(body.clone()).unwrap();
    let out =
      serde_json::to_value(doc.evaluate_functions()).unwrap();
    (out["lookupRow0A"].clone(), out["lookupCol0A"].clone())
  };
  let (prefix, unique) = read(&value);
  assert_eq!(prefix["text"], "24");
  assert_eq!(unique["text"], "24");
  const ROWS: &str = "/doc-root/children/0/body/rows";
  value
    .pointer_mut(ROWS)
    .unwrap()
    .as_array_mut()
    .unwrap()
    .swap(1, 3);
  let (prefix, unique) = read(&value);
  assert_eq!(prefix["text"], "30");
  assert_eq!(unique["text"], "24");
  value.pointer_mut(ROWS).unwrap()[1]["cols"][0]["children"]
    [0]["text"] = json!("Beryl");
  let (prefix, unique) = read(&value);
  assert_eq!(prefix["text"], "30");
  assert_eq!(
    unique["message"],
    "検索に一致する位置が複数あります"
  );
}

#[test]
fn first_column_names_work_on_both_axes_and_with_a_signed_result_offset()
 {
  for (source, expected) in [
    (
      r#"lookup_column(table("people0000A"),"Mica","18",offset(-1)).number()"#,
      "24",
    ),
    (
      r#"lookup_column(table("people0000A"),"Beryl","Leader","Beryllium").text()"#,
      "Other",
    ),
    (r#"sum(row(table("people0000A"),"Mica"))"#, "18"),
    (
      r#"average(range(table("people0000A"),"Beryl",0,"Mica",0))"#,
      "21",
    ),
    (
      r#"counta(range(table("people0000A"),"Beryl",0,"Beryllium",1))"#,
      "5",
    ),
  ] {
    let mut body = formula(source);
    body["doc-root"]["children"][0]["header"]["settings"]["header_position"] =
      json!("first_column");
    assert_eq!(run(body)["text"], expected, "{source}");
  }
}

#[test]
fn table_syntax_checks_even_branches_that_will_not_be_taken() {
  for bad in [
    r#"lookup_row(self, 1, 24, 0).text()"#,
    r#"lookup_column(self, 0, "x", 1)"#,
    r#"lookup_row(self, 0, "x", 1, "regexp").number()"#,
    r#"lookup_row(self, 0, "x", 1, "exact", "last").inner()"#,
    r#"lookup_row(self, offset(1), "x", 1).number()"#,
    r#"lookup_row(self, 1, "x", offset("年齢")).text()"#,
    r#"lookup_column(self, 0, "x", 1, cell_ref(self, 0, 0).text()).text()"#,
    r#"lookup_row(table("other", "people0000A"), 0, "x", 1).text()"#,
    r#"lookup_row(export("x","y"), 0, "x", 1).text()"#,
    r#"if_missing(cell_ref(self, 0, 1).number(), 4)"#,
    r#"if_missing(lookup_row(self, 0, "x", 1).number() + 3, 4)"#,
    r#"if_missing(lookup_row(self, 0, "x", 1).inner(), "空")"#,
    r#"if_missing(lookup_row(self, 0, "x", 1).number(), "0")"#,
    r#"if_missing(lookup_row(self, 0, "x", 1).number(), unknown())"#,
    "column(self, 1)",
    "sum(1)",
    "min(row(self, 1), row(self, 2))",
    "average(range(self, 1, 2, 3))",
    "max(column(self, cell_offset(-1, 0).inner()))",
    "counta(range(self, 1, 2, 3, 4)).text()",
    &format!(
      "{}1{}",
      "sum(column(self,".repeat(9),
      "))".repeat(9)
    ),
  ] {
    assert!(
      serde_json::from_value::<Document>(formula(bad)).is_err(),
      "{bad}"
    );
  }
  for body in [
    r#""lookup_row()""#,
    r#"cell_ref(self, 1, "sum(").text()"#,
  ] {
    let mut value = formula(body);
    value
      .pointer_mut(SOURCE.trim_end_matches("/source"))
      .unwrap()["language_version"] = json!(1);
    assert!(serde_json::from_value::<Document>(value).is_ok());
  }
}

#[test]
fn typed_fallback_is_lazy_and_keeps_the_surrounding_operand_stack()
 {
  let hit = r#"lookup_row(table("people0000A"), 0, "Beryl", 1).number()"#;
  let miss =
    r#"lookup_row(table("people0000A"), 0, "Kai", 1).number()"#;
  for (expr, expected) in [
    (format!("1 + if_missing({hit}, 1 / 0) * 2"), "49"),
    (format!("1 + if_missing({miss}, 2 + 3) * 4"), "21"),
    (
      format!("if_missing({hit}, cell_offset(0, 0).number())"),
      "24",
    ),
    (
      format!(
        "if_missing({miss}, if_missing({hit}, 1 / 0) + 3) / 3"
      ),
      "9",
    ),
    (
      format!(
        "if_missing({hit}, if_missing({miss}, 1 / 0)) + if_missing({miss}, 3)"
      ),
      "27",
    ),
    (
      format!(
        "sum(range(table(\"people0000A\"),0,1,if_missing({miss},1),1))"
      ),
      "42",
    ),
  ] {
    assert_eq!(
      run(formula(&expr)),
      json!({"kind":"number","text":expected}),
      "{expr}"
    );
  }
  let rich = run(formula(
    r#"if_missing(lookup_row(table("people0000A"),0,"Kai",1).inner(), cell_ref(table("people0000A"),0,1).inner())"#,
  ));
  assert_eq!(rich["children"][0]["type"], "strong");
  let blank = run(formula(
    r#"if_missing(lookup_row(table("people0000A"),0,"Kai",1).text(), "")"#,
  ));
  assert_eq!(blank, json!({"kind":"text","text":""}));
}

#[test]
fn missing_is_not_a_generic_error_handler() {
  let missing =
    r#"lookup_row(table("people0000A"), 0, "Kai", 1).text()"#;
  for (expr, fragment) in [
    (r#"if_missing(lookup_row(table("people0000A"), 0, "Beryl", 2).number(), 9)"#.to_owned(), "数値"),
    (r#"if_missing(lookup_row(table("people0000A"), 0, "Ber", 1, "prefix", "unique").text(), "?")"#.to_owned(), "複数"),
    (r#"if_missing(lookup_row(table("people0000A"), 0, "Kai", offset(-1)).text(), "?")"#.to_owned(), "範囲外"),
    (r#"if_missing(lookup_row(table("people0000A"), 0, "Kai", "不明").text(), "?")"#.to_owned(), "見出し"),
    (r#"if_missing(lookup_column(self, 0, "Kai", 1).text(), "?")"#.to_owned(), "循環"),
    (format!(r#"if_missing(lookup_row(table("people0000A"), 0, {missing}, 1).text(), "?")"#), "一致するセルがありません"),
  ] {
    let error = run(formula(&expr));
    assert_eq!(error["kind"], "error", "{expr}");
    assert!(error["message"].as_str().unwrap().contains(fragment), "{expr}: {error}");
    let (start, end) = (error["start"].as_u64().unwrap() as usize, error["end"].as_u64().unwrap() as usize);
    assert!(expr[start..end].starts_with("lookup_"));
  }
  // Both a candidate and the selected value can fail with their own no-match.
  for col in [0, 1] {
    let mut data = formula(
      r#"if_missing(lookup_row(table("people0000A"), 0, "Beryl", 1).text(), "?")"#,
    );
    let cell = &mut data["doc-root"]["children"][0]["body"]["rows"]
      [1]["cols"][col];
    *cell = json!({"type":"function_cell","key":cell["key"],"formula":{"language_version":2,"source":missing.replace(", 0,", ", 2,")}});
    let error = run(data);
    assert_eq!(
      error["message"], "検索に一致するセルがありません",
      "{col}: {error}"
    );
  }
}
