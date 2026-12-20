//! 一言要約とGFM概要の表示、計測、検索用テキストを共有する。

use crate::document::validate_link;
use anyhow::{Context, Result, ensure};
use comrak::{
  Arena, Node, Options,
  html::{self, ChildRendering},
  nodes::NodeValue as V,
  try_parse_document,
};
use serde::Serialize;
use std::{cell::Cell, fmt};
use unicode_width::UnicodeWidthStr;
use uuid::Uuid;

mod copy;
pub use copy::{redirect_overview, remap_overview_links};

/// v2と同じ幅を使う。結合列を分割せず、改行をまたぐ結合は許さない。
pub fn summary_units(source: &str) -> usize {
  source
    .split(['\r', '\n', '\u{2028}', '\u{2029}'])
    .map(|line| {
      let marks = line.matches(['ﾞ', 'ﾟ']).count();
      // unicode-width の3桁幅と、引用符の異体字列を製品仕様に合わせる。
      let capped = line.matches('\u{17d8}').count()
        + ["‘\u{fe01}", "’\u{fe01}", "“\u{fe01}", "”\u{fe01}"]
          .iter()
          .map(|pair| line.matches(pair).count())
          .sum::<usize>();
      line.width() + marks - capped
    })
    .sum()
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Overview {
  pub html: String,
  pub text: String,
  pub blocks: Vec<String>,
  pub units: usize,
}

fn options() -> Options<'static> {
  let mut options = Options::default();
  options.extension.strikethrough = true;
  options.extension.table = true;
  options.extension.autolink = true;
  options.extension.tasklist = true;
  options.render.gfm_quirks = true;
  options.render.escape = true;
  options.render.hardbreaks = true;
  options
}

// Markdown原文は1 MiBまで。構文木は原文の長さに比例しないため、
// comrakの行・インライン・ノード処理にも独立した上限を設ける。
// リンク先のバイト数は表示幅にも構文木のノード数にも加算しない。
const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_PARSE_CHECKS: usize = 1024; // comrak は256ステップごとに確認する。

fn parse<'a>(
  arena: &'a Arena<'a>,
  source: &str,
  options: &Options,
) -> Result<Node<'a>> {
  ensure!(
    source.len() <= MAX_SOURCE_BYTES,
    "概要のMarkdown原文が1 MiBを超えています。"
  );
  let checks = Cell::new(0);
  try_parse_document(arena, source, options, &|| {
    checks.set(checks.get() + 1);
    checks.get() > MAX_PARSE_CHECKS
  })
  .context("概要のMarkdownの解析が処理量の上限に達しました。")
}

/// 安全なHTMLと、同じ構文木から得た表示文字・表示ブロック・使用量。
/// 解析が完了したときだけ表示幅を返す。編集・保存の検証はこの関数を使う。
pub fn try_analyze_overview(source: &str) -> Result<Overview> {
  try_analyze(source, None)
}

fn try_analyze(
  source: &str,
  visit_link: Option<&mut dyn FnMut(&str)>,
) -> Result<Overview> {
  let arena = Arena::new();
  let options = options();
  let root = parse(&arena, source, &options)?;
  let mut html = String::new();
  let displayed = html::format_document_with_formatter(
    root,
    &options,
    &mut html,
    &Default::default(),
    render,
    DisplayText {
      visit_link,
      ..DisplayText::default()
    },
  )
  .expect("writing to a String");
  let text = displayed.blocks.join("\n");
  Ok(Overview {
    units: summary_units(&text),
    text,
    blocks: displayed.blocks,
    html,
  })
}

/// 保存済みデータは、現在の解析上限を超えていても全文を閲覧・索引化できる。
pub fn analyze_overview(source: &str) -> Overview {
  try_analyze_overview(source)
    .unwrap_or_else(|_| literal_overview(source))
}

/// Analyze the displayed overview and visit its internal link targets in the same pass.
pub fn analyze_overview_with_links(
  source: &str,
  mut visit: impl FnMut(Uuid),
) -> Overview {
  try_analyze(
    source,
    Some(&mut |href| {
      if let Some(key) = crate::document::internal_link(href) {
        visit(key);
      }
    }),
  )
  .unwrap_or_else(|_| literal_overview(source))
}

/// Visit the destinations of valid links in the rendered Markdown overview.
pub fn visit_overview_link_hrefs(
  source: &str,
  mut visit: impl FnMut(&str),
) {
  let _ = try_analyze(source, Some(&mut visit));
}

fn literal_overview(source: &str) -> Overview {
  let text =
    legacy_literal(source).unwrap_or_else(|| source.to_owned());
  let mut html = String::from("<pre>");
  html::escape(&mut html, &text).expect("writing to a String");
  html.push_str("</pre>");
  Overview {
    units: summary_units(&text),
    blocks: text
      .split(['\r', '\n', '\u{2028}', '\u{2029}'])
      .filter(|line| !line.is_empty())
      .map(str::to_owned)
      .collect(),
    text,
    html,
  }
}

/// Append an overview to an exported Markdown document using the same link
/// and image policy as the HTML renderer.
pub(crate) fn export_overview<'a>(
  arena: &'a Arena<'a>,
  output: Node<'a>,
  source: &str,
) {
  use crate::document::external::{
    code_language, code_requires_html, markdown_code_html,
    preserve_markdown_link,
  };
  use comrak::nodes::NodeCodeBlock;

  let Ok(root) = parse(arena, source, &options()) else {
    output.append(
      arena.alloc(
        V::CodeBlock(Box::new(NodeCodeBlock::fenced(
          "",
          literal_overview(source).text,
        )))
        .into(),
      ),
    );
    return;
  };

  for node in root.descendants().collect::<Vec<_>>() {
    let mut data = node.data_mut();
    match &mut data.value {
      V::Link(link) if validate_link(&link.url).is_err() => {
        while let Some(child) = node.first_child() {
          node.insert_before(child);
        }
        node.detach();
      }
      V::Link(link) => {
        link.title = link.title.replace(['\r', '\n'], " ");
        drop(data);
        preserve_markdown_link(arena, node);
      }
      V::Image(_) => {
        // Reading descendant data includes the image node itself.
        drop(data);
        let alt = image_alt(node);
        while let Some(child) = node.first_child() {
          child.detach();
        }
        node.data_mut().value = V::Text(alt.into());
      }
      V::HtmlInline(raw) => {
        data.value = V::Text(std::mem::take(raw).into());
      }
      V::HtmlBlock(raw) => {
        data.value =
          V::CodeBlock(Box::new(NodeCodeBlock::fenced(
            "",
            std::mem::take(&mut raw.literal),
          )));
      }
      V::CodeBlock(code) => {
        let language = code
          .info
          .split_ascii_whitespace()
          .next()
          .unwrap_or("");
        code.info = code_language(language).into();
      }
      V::Code(code) if code_requires_html(&code.literal) => {
        data.value = V::Raw(markdown_code_html(&code.literal));
      }
      _ => {}
    }
  }

  while let Some(node) = root.first_child() {
    output.append(node);
  }
}

#[derive(Default)]
struct DisplayText<'a> {
  blocks: Vec<String>,
  block: String,
  pending_space: bool,
  visit_link: Option<&'a mut dyn FnMut(&str)>,
}

impl DisplayText<'_> {
  fn push(&mut self, value: &str, literal: bool) {
    for c in value.chars() {
      match c {
        '\r' | '\n' | '\u{2028}' | '\u{2029}' => {
          self.pending_space = false;
          self.block.push(c);
        }
        ' ' | '\t' | '\x0c' if !literal => {
          self.pending_space = !self.block.is_empty()
            && !self
              .block
              .ends_with(['\r', '\n', '\u{2028}', '\u{2029}']);
        }
        _ => {
          if self.pending_space {
            self.block.push(' ');
            self.pending_space = false;
          }
          self.block.push(c);
        }
      }
    }
  }

  fn finish_block(&mut self) {
    self.pending_space = false;
    if !self.block.is_empty() {
      self.blocks.push(std::mem::take(&mut self.block));
    }
  }
}

fn render<'a>(
  ctx: &mut html::Context<DisplayText<'_>>,
  node: Node<'a>,
  entering: bool,
) -> Result<ChildRendering, fmt::Error> {
  let data = node.data();
  match &data.value {
    V::Link(link) => {
      if validate_link(&link.url).is_err() {
        return Ok(ChildRendering::HTML);
      }
      if entering
        && let Some(visit) = ctx.user.visit_link.as_mut()
      {
        visit(&link.url);
      }
    }
    V::Image(_) => {
      if entering {
        let alt = image_alt(node);
        ctx.escape(&alt)?;
        ctx.user.push(&alt, false);
      }
      return Ok(ChildRendering::Skip);
    }
    V::Text(s) if entering => ctx.user.push(s, false),
    V::HtmlInline(s) if entering => ctx.user.push(s, false),
    V::Code(code) if entering => {
      ctx.user.push(&code.literal, true)
    }
    V::SoftBreak | V::LineBreak if entering => {
      ctx.user.push("\n", false)
    }
    V::CodeBlock(code) if entering => {
      ctx.user.push(
        code
          .literal
          .strip_suffix('\n')
          .unwrap_or(&code.literal),
        true,
      );
      ctx.user.finish_block();
    }
    V::HtmlBlock(raw) if entering => {
      ctx.user.push(raw.literal.trim_end_matches('\n'), false);
      ctx.user.finish_block();
    }
    V::Paragraph | V::Heading(_) | V::TableCell
      if !entering =>
    {
      ctx.user.finish_block()
    }
    _ => {}
  }
  html::format_node_default(ctx, node, entering)
}

fn image_alt(node: Node<'_>) -> String {
  // GFMのaltは、入れ子の装飾やリンクを取り除いたラベル。
  let mut alt = String::new();
  for child in node.descendants() {
    match &child.data().value {
      V::Text(s) => alt.push_str(s),
      V::HtmlInline(s) => alt.push_str(s),
      V::Code(code) => alt.push_str(&code.literal),
      V::SoftBreak | V::LineBreak => alt.push(' '),
      _ => {}
    }
  }
  alt
}

/// 旧形式の平文を、記号やインデントがGFM構文にならない形で引き継ぐ。
pub fn legacy_overview(text: &str) -> String {
  let mut result = String::new();
  let mut line_start = true;
  for c in text.chars() {
    if line_start && matches!(c, ' ' | '\t') {
      result.push_str(if c == ' ' { "&#32;" } else { "&#9;" });
    } else {
      if c.is_ascii_punctuation() {
        result.push('\\');
      }
      result.push(c);
    }
    line_start = matches!(c, '\r' | '\n');
  }
  result
}

// legacy_overview の出力だけを元の平文に戻す。通常のMarkdownが混在すれば
// 原文全体をそのまま表示し、その一部だけをアンエスケープしない。
fn legacy_literal(source: &str) -> Option<String> {
  let mut text = String::with_capacity(source.len());
  for line in source.split_inclusive(['\r', '\n']) {
    let rest = if let Some(rest) = line.strip_prefix("&#32;") {
      text.push(' ');
      rest
    } else if let Some(rest) = line.strip_prefix("&#9;") {
      text.push('\t');
      rest
    } else if line.starts_with([' ', '\t']) {
      return None;
    } else {
      line
    };
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
      if c == '\\' {
        text.push(
          chars.next().filter(char::is_ascii_punctuation)?,
        );
      } else if c.is_ascii_punctuation() {
        return None;
      } else {
        text.push(c);
      }
    }
  }
  Some(text)
}
