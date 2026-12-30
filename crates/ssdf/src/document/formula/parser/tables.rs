//! Version 2 adds two kinds of scans. Table and region expressions are
//! syntax for these operations, never unbounded values on the operand stack.
use super::{
  Area, Axis, Issue, Kind, Lookup, MatchMode, Op, Parser,
  Result, Stat, TableRef,
};

impl Parser<'_> {
  pub(super) fn aggregate(
    &mut self,
    start: usize,
    name: &str,
  ) -> Result<Kind> {
    let stat = match name {
      "sum" => Stat::Sum,
      "average" => Stat::Average,
      "min" => Stat::Min,
      "max" => Stat::Max,
      "count" => Stat::Count,
      "counta" => Stat::CountA,
      _ => unreachable!("aggregate name"),
    };
    self.expect('(')?;
    let (table, area) = self.nested_call(|p| {
      p.peek();
      let at = p.pos;
      let area = match p.name()? {
        "row" => Area::Line(Axis::Row),
        "column" => Area::Line(Axis::Column),
        "range" => Area::Rectangle,
        _ => {
          return Err(Issue::new(
            at,
            p.pos,
            "集計範囲は row、column、range で指定してください",
          ));
        }
      };
      p.expect('(')?;
      let table = p.table()?;
      for _ in 0..if matches!(area, Area::Rectangle) {
        4
      } else {
        1
      } {
        p.expect(',')?;
        p.coordinate(true)?;
      }
      p.expect(')')?;
      Ok((table, area))
    })?;
    self.expect(')')?;
    self.emit_op(start, Op::Aggregate(table, area, stat))?;
    Ok(Kind::Number)
  }

  pub(super) fn list_of(
    &mut self,
    start: usize,
  ) -> Result<Kind> {
    self.expect('(')?;
    let table = self.nested_call(|p| {
      p.peek();
      let at = p.pos;
      if p.name()? != "column" {
        return Err(Issue::new(
          at,
          p.pos,
          "箇条書きには column で列を指定してください",
        ));
      }
      p.expect('(')?;
      let table = p.table()?;
      p.expect(',')?;
      p.coordinate(true)?;
      p.expect(')')?;
      Ok(table)
    })?;
    self.expect(')')?;
    self.emit_op(start, Op::List(table))?;
    Ok(Kind::Blocks)
  }

  // Resolve to an ordinary numeric coordinate, but only inside a column
  // lookup. Plain text coordinates keep their existing header semantics.
  fn lookup_position(
    &mut self,
    table: TableRef,
    axis: Axis,
  ) -> Result<()> {
    self.peek();
    if axis != Axis::Column
      || !self.rest().starts_with("row_name")
    {
      return self.coordinate(true);
    }
    self.nested_call(|p| {
      let start = p.pos;
      if p.name()? != "row_name" {
        return Err(Issue::new(
          start,
          p.pos,
          "行名は row_name で指定してください",
        ));
      }
      p.expect('(')?;
      if p.nested(0)? != Kind::Text {
        return Err(Issue::new(
          start,
          p.pos,
          "行名には文字列が必要です",
        ));
      }
      p.expect(')')?;
      p.emit_op(start, Op::RowName(table))
    })
  }

  pub(super) fn lookup(
    &mut self,
    start: usize,
    name: &str,
  ) -> Result<Kind> {
    let axis = match name {
      "lookup_row" => Axis::Row,
      "lookup_column" => Axis::Column,
      _ => {
        return Err(Issue::new(
          start,
          self.pos,
          "if_missing の最初の引数に行検索か列検索を指定してください",
        ));
      }
    };
    self.expect('(')?;
    let table = self.table()?;
    self.expect(',')?;
    self.lookup_position(table, axis)?;
    self.expect(',')?;
    self.peek();
    let at = self.pos;
    if self.nested(0)? != Kind::Text {
      return Err(Issue::new(
        at,
        self.pos,
        "検索語には文字列が必要です。セルの値には .text() を付けてください",
      ));
    }
    self.expect(',')?;
    self.peek();
    let relative = self.rest().starts_with("offset");
    if relative {
      self.nested_call(|p| {
        let at = p.pos;
        if p.name()? != "offset" {
          return Err(Issue::new(
            at,
            p.pos,
            "差分は offset で指定してください",
          ));
        }
        p.expect('(')?;
        p.coordinate(false)?;
        p.expect(')')
      })?;
    } else {
      self.lookup_position(table, axis)?;
    }
    let mode = self.option(
      &[
        ("exact", MatchMode::Exact),
        ("prefix", MatchMode::Prefix),
        ("regex", MatchMode::Regex),
      ],
      r#"照合方法は "exact"、"prefix" または "regex" です"#,
    )?;
    let unique = self.option(
      &[("first", false), ("unique", true)],
      r#"重複時の扱いは "first" または "unique" です"#,
    )?;
    let kind = self.extraction()?;
    let spec = Lookup {
      axis,
      relative,
      mode,
      unique,
    };
    self.emit_op(
      start,
      Op::Lookup {
        table,
        spec,
        kind,
        fallback: 0,
      },
    )?;
    Ok(kind)
  }

  fn option<T: Copy>(
    &mut self,
    choices: &[(&str, T)],
    message: &'static str,
  ) -> Result<T> {
    if !self.take(',') {
      return Ok(choices[0].1);
    }
    self.peek();
    let start = self.pos;
    let value = self.string()?;
    choices
      .iter()
      .find(|(name, _)| value == *name)
      .map(|(_, mode)| *mode)
      .ok_or_else(|| Issue::new(start, self.pos, message))
  }

  // Only this one lookup can take the miss branch. An error in an
  // operand, a candidate cell or the selected cell must propagate.
  pub(super) fn if_missing(&mut self) -> Result<Kind> {
    self.expect('(')?;
    let kind = self.nested_call(|p| {
      p.peek();
      let start = p.pos;
      let name = p.name()?;
      p.lookup(start, name)
    })?;
    let next = self.instructions.len();
    self.expect(',')?;
    self.peek();
    let start = self.pos;
    if self.nested(0)? != kind {
      return Err(Issue::new(
        start,
        self.pos,
        "未一致の場合の式は検索結果と同じ型にしてください",
      ));
    }
    self.expect(')')?;
    let count = self.instructions.len() - next;
    let Op::Lookup { fallback, .. } =
      &mut self.instructions[next - 1].op
    else {
      unreachable!("last instruction is the lookup")
    };
    *fallback = count;
    Ok(kind)
  }
}
