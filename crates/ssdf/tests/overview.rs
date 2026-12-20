use sousarc_ssdf::{
  analyze_overview, analyze_overview_with_links,
  legacy_overview, remap_overview_links, summary_units,
  try_analyze_overview, visit_overview_link_hrefs,
};
use std::collections::BTreeMap;
use uuid::Uuid;

const OLD: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df912f";
const NEW: &str = "01a1cdde-1b0b-7fde-8102-7cfcf0df9130";

#[test]
fn only_rendered_internal_links_are_visited() {
  let source = format!(
    "[inline](sarcdoc:{OLD}#AAAAAAAAAAA) [label][ref] <sarcdoc:{OLD}>\n\n\
     [ref]: sarcdoc:{NEW}\n[unused]: sarcdoc:{NEW}\n\n\
     `[code](sarcdoc:{NEW})` sarcdoc:{NEW}\n\n\
     ![image](sarcdoc:{NEW}) ![[alt](sarcdoc:{NEW})](image.png)\n\n\
     <a href=\"sarcdoc:{NEW}\">raw</a> [bad](sarcdoc:{NEW}#AAAAAAAAAAB)"
  );
  let mut targets = Vec::new();
  let overview = analyze_overview_with_links(&source, |key| {
    targets.push(key)
  });
  assert_eq!(overview, analyze_overview(&source));
  assert_eq!(
    targets,
    [OLD, NEW, OLD].map(|key| key.parse::<Uuid>().unwrap())
  );
  let over_budget =
    format!("{source}{}", " ".repeat(1024 * 1024));
  let fallback =
    analyze_overview_with_links(&over_budget, |_| {
      panic!("literal link")
    });
  assert_eq!(fallback.text, over_budget);
}

#[test]
fn href_visitor_includes_rendered_reader_urls_and_autolinks() {
  let reader = "https://example.test/?read=author%2Fbook";
  let source = format!(
    "[reader][book] <sarcdoc:{OLD}#AAAAAAAAAAA> {reader}\n\n\
     [book]: {reader}\n[unused]: https://example.test/unused\n\n\
     `[code]({reader})` ![[alt]({reader})](image.png)\n\n\
     <a href=\"{reader}\">raw</a> [bad](javascript:alert(1)) [relative](/?read=book)"
  );
  let mut hrefs = Vec::new();
  visit_overview_link_hrefs(&source, |href| {
    hrefs.push(href.to_owned())
  });
  assert_eq!(
    hrefs,
    [
      reader.to_owned(),
      format!("sarcdoc:{OLD}#AAAAAAAAAAA"),
      reader.to_owned()
    ]
  );
}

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
fn long_destinations_count_only_the_label_up_to_the_source_byte_limit()
 {
  let mut source = String::from("[森](https://example.org/");
  source.push_str(&"a".repeat(1024 * 1024 - source.len() - 1));
  source.push(')');
  let o = try_analyze_overview(&source).unwrap();
  assert_eq!(o.text, "森");
  assert_eq!(o.units, 2);
  source.push(' ');
  assert!(
    try_analyze_overview(&source)
      .unwrap_err()
      .to_string()
      .contains("1 MiB")
  );
}

#[test]
fn incomplete_parses_return_an_error_instead_of_a_width() {
  let dense = "*a* ".repeat(125_000);
  assert!(
    try_analyze_overview(&dense)
      .unwrap_err()
      .to_string()
      .contains("処理量")
  );
  let o = analyze_overview(&dense);
  assert_eq!(o.text, dense);
  assert_eq!(o.blocks, [dense.as_str()]);
  assert_eq!(o.units, summary_units(&dense));
}

#[test]
fn stored_oversized_legacy_overview_is_readable_and_searchable_in_full()
 {
  let line = "　**".repeat(210_000);
  let literal =
    format!(" #あ\n\t<b>&#32;</b>\r\n{line}\n最後\\");
  let source = legacy_overview(&literal);
  assert!(source.len() > 1024 * 1024);
  let read = analyze_overview(&source);
  assert_eq!(read.text, literal);
  assert_eq!(
    read.blocks,
    [" #あ", "\t<b>&#32;</b>", &line, "最後\\"]
  );
  assert_eq!(read.units, summary_units(&literal));
  assert!(read.html.contains("&lt;b&gt;&amp;#32;&lt;/b&gt;"));
  assert!(!read.html.contains("<b>"));
}

#[test]
fn archive_links_preserve_markdown_and_literal_urls() {
  let url = "https://localhost:8443/?read=owner%2Fbook%2Fpage";
  let tpl = "##  観測 ##\r\n\r\n[直](<TARGET>  '説明') と [資料][ref]\r\n\r\n[ref]: TARGET\r\n\r\n`[例](VERBATIM)`\r\n";
  let source =
    tpl.replace("TARGET", url).replace("VERBATIM", url);
  let expected = tpl
    .replace("TARGET", &format!("sarcdoc:{NEW}"))
    .replace("VERBATIM", url);
  assert_eq!(
    sousarc_ssdf::redirect_overview(
      &source,
      &BTreeMap::new(),
      &[(url.into(), NEW.parse().unwrap())].into()
    ),
    expected
  );
}
