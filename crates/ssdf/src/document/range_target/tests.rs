use super::*;
use crate::document::reference::Endpoint;
use serde_json::{Value, json};
use sousarc_test_assertions::{
  assert_eq_redacted as assert_eq,
  assert_ne_redacted as assert_ne,
};

const DOC: Uuid =
  Uuid::from_u128(0x01900123_4567_7000_8000_000000000001);

fn key(n: u64) -> String {
  NodeKey(n.to_be_bytes()).into()
}

fn root(children: Value) -> Block {
  serde_json::from_value(json!({
    "type":"section","anchor":key(0),"heading":{"title":"本","level":1},
    "children":children
  })).unwrap()
}

fn paragraph(children: Value) -> Block {
  root(
    json!([{"type":"paragraph","key":key(1),"children":children}]),
  )
}

fn range(a: u64, start: u32, b: u64, end: u32) -> Target {
  Target::Range {
    parent: key(1),
    start: Endpoint {
      key: key(a),
      offset: start,
    },
    end: Endpoint {
      key: key(b),
      offset: end,
    },
  }
}

fn reject(root: &Block, target: &Target) {
  assert!(select(root, target).is_none());
  assert!(basis(DOC, root, target).is_none());
}

#[test]
fn retains_nested_marks_and_counts_graphemes_and_breaks() {
  let source = paragraph(json!([
    {"type":"strong","key":key(2),"children":[
      {"type":"text","key":key(3),"text":"外👩🏽‍🚀は\n"},
      {"type":"link","key":key(4),"href":"https://example.org","children":[
        {"type":"code","key":key(5),"text":"か\u{3099}外"}
      ]}
    ]},
    {"type":"text","key":key(6),"text":"右端"}
  ]));
  let (inlines, anchor) =
    select(&source, &range(3, 1, 5, 1)).unwrap();
  assert_eq!(String::from(anchor), key(0));
  assert_eq!(
    serde_json::to_value(inlines).unwrap(),
    json!([
      {"type":"strong","key":key(2),"children":[
        {"type":"text","key":key(3),"text":"👩🏽‍🚀は\n"},
        {"type":"link","key":key(4),"href":"https://example.org","children":[
          {"type":"code","key":key(5),"text":"か\u{3099}"}
        ]}
      ]}
    ])
  );
  assert_eq!(
    serde_json::to_value(
      select(&source, &range(3, 3, 3, 4)).unwrap().0
    )
    .unwrap(),
    json!([
      {"type":"strong","key":key(2),"children":[{"type":"text","key":key(3),"text":"\n"}]}
    ])
  );
  for target in [
    range(2, 0, 3, 1),
    range(3, 0, 3, 5),
    range(3, 0, 3, u32::MAX),
    range(3, 1, 3, 1),
    range(3, 3, 3, 2),
    range(6, 0, 5, 1),
    range(3, 4, 5, 1),
    range(3, 0, 5, 0),
    range(3, 1, 99, 1),
    Target::Heading { key: key(0) },
  ] {
    reject(&source, &target);
  }
}

#[test]
fn requires_grapheme_boundaries_even_across_formatting() {
  for (left, right) in [
    ("か", "\u{3099}"),
    ("👩🏽\u{200d}", "🚀"),
    ("🇯", "🇵"),
    ("\r", "\n"),
  ] {
    let source = paragraph(json!([
      {"type":"text","key":key(2),"text":format!("前{left}")},
      {"type":"italic","key":key(3),"children":[
        {"type":"code","key":key(4),"text":format!("{right}後")}
      ]}
    ]));
    reject(&source, &range(2, 1, 2, 2));
    reject(&source, &range(4, 0, 4, 1));
    let (selected, _) =
      select(&source, &range(2, 1, 4, 1)).unwrap();
    assert_eq!(
      serde_json::to_value(selected).unwrap(),
      json!([
        {"type":"text","key":key(2),"text":left},
        {"type":"italic","key":key(3),"children":[
          {"type":"code","key":key(4),"text":right}
        ]}
      ])
    );
  }
}

#[test]
fn ruby_image_and_reference_are_indivisible_source_leaves() {
  let atoms = json!([
    {"type":"ruby","key":key(2),"reading":"あおば","children":[
      {"type":"text","key":key(3),"text":"青葉"}
    ]},
    {"type":"inline_image","key":key(4),"image_key":DOC,
      "alt":"画像","viewer_enabled":true,"element_description":""},
    {"type":"inline_reference","key":key(5),"ref":{
      "kind":"import","document":DOC,"export_id":"01900123-4567-7000-8000-000000000002"
    }}
  ]);
  let source = paragraph(atoms.clone());
  let target = range(2, 0, 5, 1);
  assert_eq!(
    serde_json::to_value(select(&source, &target).unwrap().0)
      .unwrap(),
    atoms
  );
  reject(&source, &range(3, 0, 3, 1));
  for n in [2, 4, 5] {
    reject(&source, &range(n, 0, n, 2));
    assert!(select(&source, &range(n, 0, n, 1)).is_some());
  }
  let mut edited = atoms;
  edited[0]["reading"] = json!("せいよう");
  edited[1]["alt"] = json!("新しい説明");
  assert_eq!(
    basis(DOC, &source, &target),
    basis(DOC, &paragraph(edited), &target)
  );
}

#[test]
fn regular_cell_in_nested_section() {
  let table = json!(
    {"type":"table","header":{"metadata":{"key":key(8)},"settings":{}},
     "body":{"rows":[{"type":"table_row","key":key(9),"cols":[
       {"type":"table_cell","key":key(1),"colspan":2,"children":[
         {"type":"text","key":key(10),"text":"一行\n二行"}
       ]},
       {"type":"dummy","count":1},
       {"type":"function_cell","key":key(11),"formula":{"language_version":1,"source":"1"}}
     ]}]}}
  );
  let source = root(json!([
    {"type":"paragraph","key":key(2),"children":[{"type":"text","key":key(3),"text":"別段落"}]},
    {"type":"section","anchor":key(4),"heading":{"title":"節","level":2},"children":[
      {"type":"list","key":key(5),"ordered":false,"children":[
        {"type":"list_item","key":key(6),"children":[
          {"type":"quote","key":key(7),"children":[
            table
          ]}
        ]}
      ]}
    ]}
  ]));
  let (selected, anchor) =
    select(&source, &range(10, 3, 10, 5)).unwrap();
  assert_eq!(String::from(anchor), key(4));
  assert_eq!(
    serde_json::to_value(selected).unwrap(),
    json!([
      {"type":"text","key":key(10),"text":"二行"}
    ])
  );
  reject(&source, &range(3, 0, 10, 1));
  for n in [2, 4, 8, 9, 11] {
    let mut wrong = range(10, 0, 10, 1);
    if let Target::Range { parent, .. } = &mut wrong {
      *parent = key(n);
    }
    reject(&source, &wrong);
  }
}

#[test]
fn basis_tracks_keys_and_only_partial_text() {
  let children = json!([
    {"type":"text","key":key(2),"text":"前左"},
    {"type":"code","key":key(3),"text":"中"},
    {"type":"text","key":key(4),"text":"間"},
    {"type":"text","key":key(5),"text":"右後"}
  ]);
  let source = paragraph(children.clone());
  let target = range(2, 1, 5, 1);
  let expected = basis(DOC, &source, &target).unwrap();
  assert_eq!(expected.len(), 64);
  assert!(expected.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
  assert_ne!(
    basis(Uuid::from_u128(DOC.as_u128() + 1), &source, &target)
      .unwrap(),
    expected
  );
  assert_ne!(
    basis(DOC, &source, &range(2, 0, 5, 1)).unwrap(),
    expected
  );
  for (index, value) in [(0, "改左"), (3, "右改"), (3, "右")]
  {
    let mut next = children.clone();
    next[index]["text"] = json!(value);
    assert_ne!(
      basis(DOC, &paragraph(next), &target).unwrap(),
      expected
    );
  }
  let mut next = children;
  next[1]["text"] = json!("更新された内容");
  let values = next.as_array_mut().unwrap();
  values.insert(
    0,
    json!({"type":"text","key":key(6),"text":"追加"}),
  );
  values
    .push(json!({"type":"text","key":key(7),"text":"追加"}));
  assert_eq!(
    basis(DOC, &paragraph(next.clone()), &target).unwrap(),
    expected
  );
  next.as_array_mut().unwrap().swap(2, 3);
  assert_ne!(
    basis(DOC, &paragraph(next), &target).unwrap(),
    expected
  );
}

#[test]
fn persisted_basis_for_a_cut_within_one_leaf() {
  let source = |parent, text| {
    root(json!([{
      "type":"paragraph","key":key(parent),"children":[
        {"type":"text","key":key(2),"text":text}
      ]
    }]))
  };
  let original = source(1, "前👩🏽‍🚀は後");
  let mut target = range(2, 1, 2, 3);
  let expected = basis(DOC, &original, &target).unwrap();
  // A wire-format change must not silently invalidate saved retrievals.
  assert_eq!(
    expected,
    "8a30dbd93751e96d00b3c6ea822f76c439a823ef48ccd4f7d7722ec63083e6ac"
  );
  for changed in ["別👩🏽‍🚀は後", "前👩🏽‍🚀は別", "前👩🏽‍🚀も後"]
  {
    assert_ne!(
      basis(DOC, &source(1, changed), &target).unwrap(),
      expected
    );
  }
  let moved = source(3, "前👩🏽‍🚀は後");
  reject(&moved, &target);
  if let Target::Range { parent, .. } = &mut target {
    *parent = key(3);
  }
  assert_ne!(basis(DOC, &moved, &target).unwrap(), expected);
}
