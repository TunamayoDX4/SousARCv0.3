//! Compile a single closed expression to a small, typed, postfix program.
//! Only formula dependencies recurse at run time. A long chain of arithmetic
//! operations uses the operand stack, not the native or WebAssembly stack.
use super::{Issue, Kind, NodeKey};

mod tables;

const MAX_SOURCE: usize = 4096;
const MAX_NODES: usize = 256;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Axis {
  Row,
  Column,
}

impl Axis {
  pub fn other(self) -> Self {
    match self {
      Self::Row => Self::Column,
      Self::Column => Self::Row,
    }
  }
}

/// The syntax does not grant access to a table. The snapshot resolves it.
#[derive(Clone, Copy)]
pub(super) enum TableRef {
  Current,
  Local(NodeKey),
}

#[derive(Clone, Copy)]
pub(super) enum Area {
  Line(Axis),
  Rectangle,
}

#[derive(Clone, Copy)]
pub(super) enum Stat {
  Sum,
  Average,
  Min,
  Max,
  Count,
  CountA,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum MatchMode {
  Exact,
  Prefix,
  Regex,
}

#[derive(Clone, Copy)]
pub(super) struct Lookup {
  pub axis: Axis,
  pub relative: bool,
  pub mode: MatchMode,
  pub unique: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Placement {
  Cell,
  Inline,
  Block,
}

impl Placement {
  pub fn body(inline: bool) -> Self {
    if inline { Self::Inline } else { Self::Block }
  }
}

#[derive(Clone, Copy)]
pub(super) enum Reference {
  Absolute(TableRef),
  Offset,
  Header(TableRef, Axis),
}

pub(super) enum Op {
  Number(f64),
  Text(String),
  Index(Axis),
  Count(TableRef, Axis),
  Read(Reference, Kind),
  RowName(TableRef),
  Lookup {
    table: TableRef,
    spec: Lookup,
    kind: Kind,
    // On success skip this many instructions. Zero means no fallback.
    fallback: usize,
  },
  Aggregate(TableRef, Area, Stat),
  Selected(Kind),
  Result(NodeKey, NodeKey, Kind),
  List(TableRef),
  Sign(bool),
  Binary(char),
}

pub(super) struct Instruction {
  pub op: Op,
  pub start: usize,
  pub end: usize,
}

pub(super) struct Program {
  pub instructions: Vec<Instruction>,
  pub tokens: usize,
  pub kind: Kind,
}

impl Program {
  pub fn language_version(&self) -> u8 {
    self
      .instructions
      .iter()
      .map(|i| match i.op {
        Op::Selected(_) => 4,
        Op::Result(..) | Op::List(_) => 3,
        Op::RowName(_) => 4,
        Op::Lookup { spec, .. }
          if spec.mode == MatchMode::Regex =>
        {
          4
        }
        Op::Lookup { .. } | Op::Aggregate(..) => 2,
        _ => 1,
      })
      .max()
      .unwrap_or(1)
  }
}

type Result<T> = std::result::Result<T, Issue>;

pub(super) fn parse(
  source: &str,
  placement: Placement,
) -> Result<Program> {
  if source.len() > MAX_SOURCE {
    return Err(Issue::new(
      0,
      source.len(),
      "式は UTF-8 で 4 KiB 以内にしてください",
    ));
  }
  let mut p = Parser {
    placement,
    source,
    pos: 0,
    depth: 0,
    instructions: Vec::new(),
    tokens: 0,
  };
  if p.peek() == Some('=') {
    return Err(p.issue("先頭の = は不要です"));
  }
  let kind = p.expression(0)?;
  if p.peek().is_some() {
    return Err(p.issue("式の末尾に余分な文字があります"));
  }
  if kind == Kind::Blocks && placement != Placement::Block {
    return Err(Issue::new(
      0,
      source.len(),
      "ブロック列はブロック関数でのみ使えます",
    ));
  }
  Ok(Program {
    kind,
    instructions: p.instructions,
    tokens: p.tokens,
  })
}

/// A decimal in the expression language is deliberately narrower than Rust's
/// float parser. In particular, exponent notation, NaN and infinities are not literals.
pub(super) fn decimal(text: &str) -> Option<f64> {
  let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
  let digits = |s: &str| {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
  };
  let valid = match unsigned.split_once('.') {
    Some((a, b)) => digits(a) && digits(b),
    None => digits(unsigned),
  };
  if !valid {
    return None;
  }
  text.parse::<f64>().ok().filter(|n| n.is_finite())
}

struct Parser<'s> {
  placement: Placement,
  source: &'s str,
  pos: usize,
  depth: usize,
  instructions: Vec<Instruction>,
  tokens: usize,
}

impl<'s> Parser<'s> {
  fn rest(&self) -> &'s str {
    &self.source[self.pos..]
  }

  fn peek(&mut self) -> Option<char> {
    self.pos =
      self.source.len() - self.rest().trim_start().len();
    self.rest().chars().next()
  }

  fn issue(&self, message: &'static str) -> Issue {
    Issue::new(
      self.pos,
      self.pos
        + self.rest().chars().next().map_or(0, char::len_utf8),
      message,
    )
  }

  fn take(&mut self, ch: char) -> bool {
    if self.peek() != Some(ch) {
      return false;
    }
    self.pos += ch.len_utf8();
    self.tokens += 1;
    true
  }

  fn expect(&mut self, ch: char) -> Result<()> {
    if self.take(ch) {
      return Ok(());
    }
    Err(self.issue(match ch {
      '(' => "関数名の後に ( が必要です",
      ')' => "引数の数または閉じ括弧を確認してください",
      ',' => "引数をコンマで区切ってください",
      '.' => "セル参照に .inner()、.text()、.number() のいずれかを付けてください",
      _ => "文字列を二重引用符で囲んでください",
    }))
  }

  fn name(&mut self) -> Result<&'s str> {
    self.peek();
    let start = self.pos;
    while matches!(
      self.source.as_bytes().get(self.pos),
      Some(b'a'..=b'z' | b'_')
    ) {
      self.pos += 1;
    }
    if self.pos == start {
      return Err(
        self.issue("数値・文字列・関数名を入力してください"),
      );
    }
    self.tokens += 1;
    Ok(&self.source[start..self.pos])
  }

  fn string(&mut self) -> Result<String> {
    self.expect('"')?;
    let mut value = String::new();
    while let Some(ch) = self.rest().chars().next() {
      let at = self.pos;
      self.pos += ch.len_utf8();
      match ch {
        '"' => return Ok(value),
        '\\' => {
          let next = match self.rest().as_bytes().first() {
            Some(b'n') => '\n',
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            _ => {
              return Err(
                self.issue("文字列のエスケープが不正です"),
              );
            }
          };
          self.pos += 1;
          value.push(next);
        }
        c if c.is_control() => {
          return Err(Issue::new(
            at,
            self.pos,
            "文字列の改行には \\n を使ってください",
          ));
        }
        _ => value.push(ch),
      }
    }
    Err(self.issue("文字列を閉じてください"))
  }

  fn emit_op(&mut self, start: usize, op: Op) -> Result<()> {
    if self.instructions.len() >= MAX_NODES {
      return Err(Issue::new(
        start,
        self.pos,
        "式が複雑すぎます（上限 256 ノード）",
      ));
    }
    self.instructions.push(Instruction {
      op,
      start,
      end: self.pos,
    });
    Ok(())
  }

  fn nested(&mut self, min: u8) -> Result<Kind> {
    self.nested_call(|p| p.expression(min))
  }

  fn nested_call<T>(
    &mut self,
    f: impl FnOnce(&mut Self) -> Result<T>,
  ) -> Result<T> {
    if self.depth >= MAX_DEPTH {
      return Err(self.issue("式の入れ子は 16 段までです"));
    }
    self.depth += 1;
    let kind = f(self)?;
    self.depth -= 1;
    Ok(kind)
  }

  fn expression(&mut self, min: u8) -> Result<Kind> {
    let ch = self.peek();
    let start = self.pos;
    let kind = match ch {
      Some('(') => {
        self.take('(');
        let kind = self.nested(0)?;
        self.expect(')')?;
        kind
      }
      Some(c @ ('+' | '-')) => {
        self.take(c);
        if self.nested(3)? != Kind::Number {
          return Err(Issue::new(
            start,
            self.pos,
            "符号は数値にだけ付けられます",
          ));
        }
        self.emit_op(start, Op::Sign(c == '-'))?;
        Kind::Number
      }
      Some('"') => {
        let value = self.string()?;
        self.emit_op(start, Op::Text(value))?;
        Kind::Text
      }
      Some('0'..='9') => {
        while matches!(
          self.source.as_bytes().get(self.pos),
          Some(b'0'..=b'9' | b'.')
        ) {
          self.pos += 1;
        }
        self.tokens += 1;
        let n = decimal(&self.source[start..self.pos])
          .ok_or_else(|| {
            Issue::new(
              start,
              self.pos,
              "有限の十進数を入力してください",
            )
          })?;
        self.emit_op(start, Op::Number(n))?;
        Kind::Number
      }
      _ => self.call(start)?,
    };
    loop {
      let (op, prec) = match self.peek() {
        Some(c @ ('+' | '-')) => (c, 1),
        Some(c @ ('*' | '/' | '%')) => (c, 2),
        _ => break,
      };
      if prec < min {
        break;
      }
      let at = self.pos;
      self.take(op);
      let rhs = self.expression(prec + 1)?;
      if kind != Kind::Number || rhs != Kind::Number {
        return Err(Issue::new(
          at,
          at + 1,
          "計算には数値が必要です。セルの数値は .number() で取得してください",
        ));
      }
      self.emit_op(at, Op::Binary(op))?;
    }
    Ok(kind)
  }

  fn require_cell(&self, start: usize) -> Result<()> {
    if self.placement != Placement::Cell {
      return Err(Issue::new(
        start,
        self.pos,
        "本文関数では基準セルを使えません",
      ));
    }
    Ok(())
  }

  fn table(&mut self) -> Result<TableRef> {
    self.peek();
    let start = self.pos;
    match self.name()? {
      "self" => {
        self.require_cell(start)?;
        Ok(TableRef::Current)
      }
      "table" => {
        self.expect('(')?;
        let text = self.string()?;
        self.expect(')')?;
        let key = NodeKey::try_from(text).map_err(|_| {
          Issue::new(
            start,
            self.pos,
            "表キーが不正です。表を選び直してください",
          )
        })?;
        Ok(TableRef::Local(key))
      }
      _ => Err(Issue::new(
        start,
        self.pos,
        "self または table(\"表キー\") で表を指定してください",
      )),
    }
  }

  fn coordinate(&mut self, names: bool) -> Result<()> {
    self.peek();
    let start = self.pos;
    match self.nested(0)? {
      Kind::Number => Ok(()),
      Kind::Text if names => Ok(()),
      _ => Err(Issue::new(
        start,
        self.pos,
        if names {
          "座標には番号または見出し名が必要です"
        } else {
          "座標には数値が必要です"
        },
      )),
    }
  }

  fn call(&mut self, start: usize) -> Result<Kind> {
    let name = self.name()?;
    let axis = if name.starts_with("row_") {
      Axis::Row
    } else {
      Axis::Column
    };
    let reference = match name {
      "selected" => {
        self.expect('(')?;
        let kind = self.access(true)?;
        self.emit_op(start, Op::Selected(kind))?;
        return Ok(kind);
      }
      "result" => return self.result(start),
      "list_of" => return self.list_of(start),
      "lookup_row" | "lookup_column" => {
        return self.lookup(start, name);
      }
      "if_missing" => return self.if_missing(),
      "sum" | "average" | "min" | "max" | "count"
      | "counta" => {
        return self.aggregate(start, name);
      }
      "row_index" | "column_index" => {
        self.require_cell(start)?;
        self.expect('(')?;
        self.expect(')')?;
        self.emit_op(start, Op::Index(axis))?;
        return Ok(Kind::Number);
      }
      "row_count" | "column_count" => {
        self.expect('(')?;
        let table = self.table()?;
        self.expect(')')?;
        self.emit_op(start, Op::Count(table, axis))?;
        return Ok(Kind::Number);
      }
      "row_header" | "column_header" => {
        self.expect('(')?;
        let table = self.table()?;
        self.expect(',')?;
        self.coordinate(false)?;
        Reference::Header(table, axis)
      }
      "cell_ref" => {
        self.expect('(')?;
        let table = self.table()?;
        self.expect(',')?;
        self.coordinate(true)?;
        self.expect(',')?;
        self.coordinate(true)?;
        Reference::Absolute(table)
      }
      "cell_offset" => {
        self.require_cell(start)?;
        self.expect('(')?;
        self.coordinate(false)?;
        self.expect(',')?;
        self.coordinate(false)?;
        Reference::Offset
      }
      "self" | "table" => {
        return Err(Issue::new(
          start,
          self.pos,
          "表は関数の引数に指定してください",
        ));
      }
      _ => {
        return Err(Issue::new(
          start,
          self.pos,
          "未対応の関数です",
        ));
      }
    };
    let kind = self.extraction()?;
    self.emit_op(start, Op::Read(reference, kind))?;
    Ok(kind)
  }

  fn result_key(&mut self) -> Result<NodeKey> {
    self.peek();
    let start = self.pos;
    NodeKey::try_from(self.string()?).map_err(|_| {
      Issue::new(
        start,
        self.pos,
        "領域または出力のキーが不正です",
      )
    })
  }

  fn result(&mut self, start: usize) -> Result<Kind> {
    self.expect('(')?;
    let region = self.result_key()?;
    self.expect(',')?;
    let output = self.result_key()?;
    self.expect(',')?;
    self.peek();
    let at = self.pos;
    let kind = Kind::try_from(self.string()?)
      .map_err(|message| Issue::new(at, self.pos, message))?;
    self.expect(')')?;
    self.emit_op(start, Op::Result(region, output, kind))?;
    Ok(kind)
  }

  fn extraction(&mut self) -> Result<Kind> {
    self.access(false)
  }

  fn access(&mut self, selected: bool) -> Result<Kind> {
    self.expect(')')?;
    self.expect('.')?;
    let method = self.pos;
    let kind = match self.name()? {
      "number" => Kind::Number,
      "text" => Kind::Text,
      "inner" => Kind::Inline,
      "blocks" if selected => Kind::Blocks,
      _ => {
        return Err(Issue::new(
          method,
          self.pos,
          if selected {
            "入力には inner、text、number、blocks を指定してください"
          } else {
            "取り出し方は inner、text、number から選んでください"
          },
        ));
      }
    };
    self.expect('(')?;
    self.expect(')')?;
    Ok(kind)
  }
}
