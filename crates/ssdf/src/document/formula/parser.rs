//! Compile a single closed expression to a small, typed, postfix program.
//! Only cell dependencies recurse at run time. A long chain of arithmetic
//! operations uses the operand stack, not the native or WebAssembly stack.
use super::{Issue, NodeKey};

const MAX_SOURCE: usize = 4096;
const MAX_NODES: usize = 256;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Copy)]
pub(super) enum Axis {
  Row,
  Column,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Kind {
  Number,
  Text,
  Inline,
}

#[derive(Clone, Copy)]
pub(super) enum Reference {
  Absolute(Option<NodeKey>),
  Offset,
  Header(Option<NodeKey>, Axis),
}

pub(super) enum Op {
  Number(f64),
  Text(String),
  Index(Axis),
  Count(Option<NodeKey>, Axis),
  Read(Reference, Kind),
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
}

type Result<T> = std::result::Result<T, Issue>;

pub(super) fn parse(source: &str) -> Result<Program> {
  if source.len() > MAX_SOURCE {
    return Err(Issue::new(
      0,
      source.len(),
      "式は UTF-8 で 4 KiB 以内にしてください",
    ));
  }
  let mut p = Parser {
    source,
    pos: 0,
    depth: 0,
    instructions: Vec::new(),
    tokens: 0,
  };
  if p.peek() == Some('=') {
    return Err(p.issue("先頭の = は不要です"));
  }
  p.expression(0)?;
  if p.peek().is_some() {
    return Err(p.issue("式の末尾に余分な文字があります"));
  }
  Ok(Program {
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

  fn emit(&mut self, start: usize, op: Op) -> Result<()> {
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
    if self.depth >= MAX_DEPTH {
      return Err(self.issue("式の入れ子は 16 段までです"));
    }
    self.depth += 1;
    let kind = self.expression(min)?;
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
        self.emit(start, Op::Sign(c == '-'))?;
        Kind::Number
      }
      Some('"') => {
        let value = self.string()?;
        self.emit(start, Op::Text(value))?;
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
        self.emit(start, Op::Number(n))?;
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
      self.emit(at, Op::Binary(op))?;
    }
    Ok(kind)
  }

  fn table(&mut self) -> Result<Option<NodeKey>> {
    self.peek();
    let start = self.pos;
    match self.name()? {
      "self" => Ok(None),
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
        Ok(Some(key))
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
      "row_index" | "column_index" => {
        self.expect('(')?;
        self.expect(')')?;
        self.emit(start, Op::Index(axis))?;
        return Ok(Kind::Number);
      }
      "row_count" | "column_count" => {
        self.expect('(')?;
        let table = self.table()?;
        self.expect(')')?;
        self.emit(start, Op::Count(table, axis))?;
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
    self.expect(')')?;
    self.expect('.')?;
    let method = self.pos;
    let kind = match self.name()? {
      "number" => Kind::Number,
      "text" => Kind::Text,
      "inner" => Kind::Inline,
      _ => {
        return Err(Issue::new(
          method,
          self.pos,
          "取り出し方は inner、text、number から選んでください",
        ));
      }
    };
    self.expect('(')?;
    self.expect(')')?;
    self.emit(start, Op::Read(reference, kind))?;
    Ok(kind)
  }
}
