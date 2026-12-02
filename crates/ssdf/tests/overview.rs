use sousarc_ssdf::{
  analyze_overview, legacy_overview, remap_overview_links,
  summary_units,
};
use std::collections::BTreeMap;
use uuid::Uuid;

const OLD: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const NEW: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df9130";

#[test]
fn v2_display_width_and_budget_boundaries() {
  for (s, width) in [
    ("全Ａｶﾞﾟ", 7),
    ("e\u{301}か\u{3099}", 3),
    ("👨‍👩‍👧‍👦👍🏽🇯🇵", 6),
    ("Ω☆", 2),
    ("\t　\r\n \u{2028}\u{2029}", 4),
    ("\u{17d8}“\u{fe01}", 3),
  ] {
    assert_eq!(summary_units(s), width, "{s:?}");
  }
  assert_eq!(summary_units(&"あ".repeat(40)), 80);
  assert_eq!(summary_units(&("あ".repeat(40) + "a")), 81);
  assert_eq!(analyze_overview(&"あ".repeat(300)).units, 600);
  assert_eq!(
    analyze_overview(&("あ".repeat(300) + "a")).units,
    601
  );
}

#[test]
fn markdown_counts_displayed_text_and_keeps_search_blocks() {
  for (md, width) in [
    ("# ああああ", 8),
    ("![森の地図](map.png)", 8),
    ("[精霊](https://example.org)", 4),
    ("e**\u{301}**", 1),
    ("[👨‍](https://example.org)👩‍👧‍👦", 2),
    (" A   \t B　  C   ", 7),
    ("A  \n  B\nC", 3),
    ("A\u{2028}  B", 2),
    ("A `　  x   y \t` B", 15),
  ] {
    assert_eq!(analyze_overview(md).units, width, "{md:?}");
  }
  let overview = analyze_overview(
    "## **森**の精霊\n\n> - [x] 地図\n> - ~~旧道~~\n\n|地名|記録|\n|-|-|\n|森|[精霊][ref]|\n\n[ref]: https://example.org 'title'",
  );
  for tag in [
    "<h2>",
    "<strong>",
    "<blockquote>",
    "<ul>",
    "type=\"checkbox\"",
    "disabled",
    "<del>",
    "<table>",
    "<td>",
    "href=\"https://example.org\"",
  ] {
    assert!(
      overview.html.contains(tag),
      "{tag} in {}",
      overview.html
    );
  }
  assert_eq!(
    overview.blocks,
    ["森の精霊", "地図", "旧道", "地名", "記録", "森", "精霊"]
  );
  assert_eq!(overview.text, overview.blocks.join("\n"));
  assert_eq!(
    analyze_overview("www.example.org").html,
    "<p><a href=\"http://www.example.org\">www.example.org</a></p>\n"
  );
  for level in 1..=6 {
    assert!(
      analyze_overview(&("#".repeat(level) + " 見出し"))
        .html
        .contains(&format!("<h{level}>見出し</h{level}>"))
    );
  }
  let code = analyze_overview("```text\n  A  B \t\n\n  C\n```");
  assert_eq!(code.blocks, ["  A  B \t\n\n  C"]);
  assert_eq!(code.units, 11);
}

#[test]
fn safe_links_raw_html_and_alt_only_images() {
  let doc = format!("sarcdoc:{OLD}#AAAAAAAAAAA");
  for url in [
    "https://example.org/a?a=1&b=2",
    "http://example.org",
    &doc,
  ] {
    let overview =
      analyze_overview(&format!("[**読む**]({url})"));
    assert_eq!(overview.text, "読む");
    assert!(overview.html.contains("<a href=\""));
  }
  for url in [
    "#self",
    "relative",
    "//example.org",
    "javascript:hello",
    "data:text/plain,x",
    "mailto:a@b.co",
    "javascript&#58;hello",
    "sarcdoc:bad",
    &format!("sarcdoc:{OLD}#AAAAAAAAAAB"),
  ] {
    let o = analyze_overview(&format!("[リンク]({url})"));
    assert_eq!(o.text, "リンク");
    assert!(!o.html.contains("<a "), "{url}: {}", o.html);
  }
  let md = "![a **<b>森</b>** [地図](https://hidden.example)](hidden.png)\n\n<script>alert(0)</script>";
  let o = analyze_overview(md);
  assert_eq!(
    o.text,
    "a <b>森</b> 地図\n<script>alert(0)</script>"
  );
  assert!(o.html.contains("a &lt;b&gt;森&lt;/b&gt; 地図"));
  assert!(o.html.contains("&lt;script&gt;"));
  assert!(
    !o.html.contains("<script")
      && !o.html.contains("<img")
      && !o.html.contains("hidden")
      && !o.html.contains("<strong>")
  );
}

#[test]
fn legacy_text_is_readable_and_remains_literal() {
  for raw in [
    "森の精霊",
    "    # 見出し\n* item\n<u> &lt; **太字**",
    "[参照]: https://example.com\n[参照]",
    "www.example.org #1",
    "`code` | \\ | ~~x~~",
  ] {
    let o = analyze_overview(&legacy_overview(raw));
    assert_eq!(o.text, raw.trim_start());
    assert!(
      !o.html.contains("<a ")
        && !o.html.contains("<h1>")
        && !o.html.contains("<code>")
        && !o.html.contains("<strong>"),
      "{}",
      o.html
    );
  }
}

#[test]
fn copy_edits_only_resolved_link_destinations_and_retains_markup()
 {
  let copies = BTreeMap::from([(
    Uuid::parse_str(OLD).unwrap(),
    Uuid::parse_str(NEW).unwrap(),
  )]);
  let template = "##  森 ##\r\n\r\n**[直](<sarcdoc:TARGET#AAAAAAAAAAA>  'sarcdoc:OLD')**\r\n\r\n[参照][Ref] と [Ref] と <sarcdoc:TARGET>\r\n\r\n[Ref]:\r\n  <sarcdoc:TARGET> \"title\"\r\n\r\n`[例](sarcdoc:OLD)` plain sarcdoc:OLD\r\n\r\n![alt](sarcdoc:OLD) [別](https://host/sarcdoc:OLD)\r\n\r\n[unused]: sarcdoc:OLD\r\n";
  let source =
    template.replace("TARGET", OLD).replace("OLD", OLD);
  let expected =
    template.replace("TARGET", NEW).replace("OLD", OLD);
  assert_eq!(remap_overview_links(&source, &copies), expected);
  assert_eq!(
    remap_overview_links(&expected, &copies),
    expected
  );
  let encoded = format!("[リンク](sarcdoc&#58;{OLD})");
  let updated =
    analyze_overview(&remap_overview_links(&encoded, &copies));
  assert!(
    updated
      .html
      .contains(&format!("href=\"sarcdoc:{NEW}\""))
  );
  assert_eq!(updated.text, "リンク");
}

#[test]
fn excessive_invisible_source_is_not_admitted_as_an_empty_overview()
 {
  for md in
    [" ".repeat(1024 * 1024 + 1), "*a* ".repeat(125_000)]
  {
    let o = analyze_overview(&md);
    assert!(
      o.units > 600 && o.html.is_empty() && o.blocks.is_empty()
    );
  }
}
