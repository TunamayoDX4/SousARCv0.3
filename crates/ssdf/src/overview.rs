//! 一言要約とGFM概要の表示、計測、検索用テキストを共有する。

use crate::document::validate_link;
use comrak::{
  Arena, Node, Options,
  html::{self, ChildRendering},
  nodes::NodeValue as V,
  try_parse_document,
};
use serde::Serialize;
use std::{cell::Cell, fmt};
use unicode_width::UnicodeWidthStr;

mod copy;
pub use copy::remap_overview_links;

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

// ブラウザーとサーバーで同じ打ち切り条件を使う。comrak は256ステップごとに確認する。
fn parse<'a>(
  arena: &'a Arena<'a>,
  source: &str,
  options: &Options,
) -> Option<Node<'a>> {
  if source.len() > 1024 * 1024 {
    return None;
  }
  let checks = Cell::new(0);
  try_parse_document(arena, source, options, &|| {
    checks.set(checks.get() + 1);
    checks.get() > 1024
  })
  .ok()
}

/// 安全なHTMLと、同じ構文木から得た表示文字・表示ブロック・使用量。
/// 資源上限を超えた原文は投影せず、600の保存上限を超える値を返す。
pub fn analyze_overview(source: &str) -> Overview {
  let arena = Arena::new();
  let options = options();
  let Some(root) = parse(&arena, source, &options) else {
    return Overview {
      units: 601,
      ..Default::default()
    };
  };
  let mut html = String::new();
  let displayed = html::format_document_with_formatter(
    root,
    &options,
    &mut html,
    &Default::default(),
    render,
    DisplayText::default(),
  )
  .expect("writing to a String");
  let text = displayed.blocks.join("\n");
  Overview {
    units: summary_units(&text),
    text,
    blocks: displayed.blocks,
    html,
  }
}

#[derive(Default)]
struct DisplayText {
  blocks: Vec<String>,
  block: String,
  pending_space: bool,
}

impl DisplayText {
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
  ctx: &mut html::Context<DisplayText>,
  node: Node<'a>,
  entering: bool,
) -> Result<ChildRendering, fmt::Error> {
  let data = node.data();
  match &data.value {
    V::Link(link) if validate_link(&link.url).is_err() => {
      return Ok(ChildRendering::HTML);
    }
    V::Image(_) => {
      if entering {
        // GFMのaltは、入れ子の装飾やリンクを取り除いたラベル。
        let mut alt = String::new();
        for child in node.descendants() {
          match &child.data().value {
            V::Text(s) => alt.push_str(s),
            V::Code(code) => alt.push_str(&code.literal),
            V::HtmlInline(s) => alt.push_str(s),
            V::SoftBreak | V::LineBreak => alt.push(' '),
            _ => {}
          }
        }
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
