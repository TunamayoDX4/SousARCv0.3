use crate::{Entry, Error, Field, Reader};
use sousarc_log_schema::{
  LogEventId, Relation, SpanId, TraceId,
};
use std::collections::{BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Parent {
  Root,
  Present(SpanId),
  Missing,
  Withheld,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Span {
  pub event: LogEventId,
  pub span: SpanId,
  pub parent: Parent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
  Outgoing,
  Incoming,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Reference {
  pub relation: Relation,
  pub direction: Direction,
  /// 権限外・欠落・衝突のいずれも None。
  pub target: Option<LogEventId>,
}

pub struct Walk {
  pub events: Vec<LogEventId>,
  pub truncated: bool,
}

impl Reader {
  /// 検索結果から選択する。移動しても絞り込みは保持する。
  pub fn select(
    &mut self,
    id: LogEventId,
  ) -> Result<(), Error> {
    self.check()?;
    if self.window().get(id).is_none() {
      return Err(Error::Absent);
    }
    let window = self.window_mut();
    window.selected = Some(id);
    window.history.clear();
    window.lost = false;
    Ok(())
  }

  pub fn selected(&mut self) -> Result<&Entry, Error> {
    self.check()?;
    self
      .window()
      .selected
      .and_then(|id| self.window().get(id))
      .ok_or(Error::Absent)
  }

  /// 現在の表示範囲に残っている参照元だけを返す。
  pub fn history(&mut self) -> Result<Vec<LogEventId>, Error> {
    self.check()?;
    Ok(self.window().history.clone())
  }

  /// 読取範囲内の前方・逆引き。参照先のために追加のファイルを開かない。
  pub fn references(
    &mut self,
    id: LogEventId,
  ) -> Result<Vec<Reference>, Error> {
    self.check()?;
    self.checkpoint()?;
    let window = self.window();
    let entry = window.get(id).ok_or(Error::Absent)?;
    let mut result = Vec::new();
    for link in entry.record.refs.iter().flatten() {
      result.push(Reference {
        relation: link.relation,
        direction: Direction::Outgoing,
        target: window
          .get(link.log_event_id)
          .map(|_| link.log_event_id),
      });
    }
    for source in window.entries() {
      self.interrupt().check()?;
      for link in source
        .record
        .refs
        .iter()
        .flatten()
        .filter(|l| l.log_event_id == id)
      {
        if result.len() == 256 {
          return Err(Error::Limit);
        }
        result.push(Reference {
          relation: link.relation,
          direction: Direction::Incoming,
          target: Some(source.record.log_event_id),
        });
      }
    }
    self.checkpoint()?;
    Ok(result)
  }

  pub fn visit(
    &mut self,
    target: LogEventId,
  ) -> Result<(), Error> {
    self.check()?;
    self.checkpoint()?;
    let current =
      self.window().selected.ok_or(Error::Absent)?;
    if !self
      .references(current)?
      .iter()
      .any(|r| r.target == Some(target))
    {
      return Err(Error::Absent);
    }
    let window = self.window_mut();
    if window.history.len() >= 8
      || window.history.contains(&target)
      || current == target
    {
      return Err(Error::Limit);
    }
    window.history.push(current);
    window.selected = Some(target);
    Ok(())
  }

  pub fn back(&mut self) -> Result<(), Error> {
    self.check()?;
    self.checkpoint()?;
    let window = self.window_mut();
    window.selected =
      Some(window.history.pop().ok_or(Error::Absent)?);
    Ok(())
  }

  /// 前方参照を幅優先でたどる。開始点を含めて最大256件、深さ8まで。
  pub fn walk(
    &mut self,
    root: LogEventId,
  ) -> Result<Walk, Error> {
    self.check()?;
    self.checkpoint()?;
    let mut visited = BTreeSet::from([root]);
    let mut queue = VecDeque::from([(root, 0)]);
    let mut events = Vec::new();
    let mut truncated = false;
    while let Some((id, depth)) = queue.pop_front() {
      self.checkpoint()?;
      let window = self.window();
      let entry = window.get(id).ok_or(Error::Absent)?;
      events.push(id);
      for link in entry.record.refs.iter().flatten() {
        self.interrupt().check()?;
        let next = link.log_event_id;
        if window.get(next).is_none() || visited.contains(&next)
        {
          continue;
        }
        if depth >= 8 || visited.len() >= 256 {
          truncated = true;
          continue;
        }
        visited.insert(next);
        queue.push_back((next, depth + 1));
      }
    }
    self.checkpoint()?;
    Ok(Walk { events, truncated })
  }

  /// 同一 trace 内の明示された親だけを結ぶ。同一接続・時刻から推測しない。
  pub fn trace(
    &mut self,
    trace: TraceId,
  ) -> Result<Vec<Span>, Error> {
    self.check()?;
    self.checkpoint()?;
    let can_read_parent =
      self.grant()?.fields.as_ref().is_none_or(|fields| {
        fields.contains(&Field::ParentSpanId)
      });
    let mut rows = Vec::new();
    let mut spans = BTreeSet::new();
    for entry in self.window().entries() {
      self.interrupt().check()?;
      let row = &entry.record;
      if row.trace_id == trace {
        spans.insert(row.span_id);
        rows.push(row);
      }
    }
    rows.sort_by_key(|r| {
      (r.timestamp, r.service, r.log_event_id)
    });
    let result = rows
      .into_iter()
      .map(|r| Span {
        event: r.log_event_id,
        span: r.span_id,
        parent: match r.parent_span_id {
          None if !can_read_parent => Parent::Withheld,
          None => Parent::Root,
          Some(id) if spans.contains(&id) => {
            Parent::Present(id)
          }
          Some(_) => Parent::Missing,
        },
      })
      .collect();
    self.checkpoint()?;
    Ok(result)
  }
}
