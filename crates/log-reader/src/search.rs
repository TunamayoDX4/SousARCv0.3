use crate::LogFile;
#[cfg(target_os = "linux")]
use crate::{Error, Grant, Target};
#[cfg(target_os = "linux")]
use regex::{Regex, RegexBuilder};
use sousarc_log_schema::{
  Code, Event, Level, Outcome, Record, Service, Timestamp,
};
use std::{collections::BTreeSet, ops::Range};

macro_rules! fields {
  ($($variant:ident => $field:ident),+ $(,)?) => {
    /// 検索・表示に使える v1 の項目。仮名とその鍵世代は対象外。
    #[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
    pub enum Field {
      SchemaVersion, Timestamp, Service, Level, Category, Projection,
      Event, LogEventId, TraceId, SpanId, RefRelation, RefEventId,
      $($variant),+
    }

    impl Field {
      pub const ALL: &'static [Self] = &[
        Self::SchemaVersion, Self::Timestamp, Self::Service,
        Self::Level, Self::Category, Self::Projection, Self::Event,
        Self::LogEventId, Self::TraceId, Self::SpanId, Self::RefRelation,
        Self::RefEventId, $(Self::$variant),+
      ];

      pub const fn name(self) -> &'static str {
        match self {
          Self::SchemaVersion => "schema_version",
          Self::Timestamp => "timestamp",
          Self::Service => "service",
          Self::Level => "level",
          Self::Category => "category",
          Self::Projection => "projection",
          Self::Event => "event",
          Self::LogEventId => "log_event_id",
          Self::TraceId => "trace_id",
          Self::SpanId => "span_id",
          Self::RefRelation => "refs.relation",
          Self::RefEventId => "refs.log_event_id",
          $(Self::$variant => stringify!($field)),+
        }
      }
    }

    pub(crate) fn visible(record: Record, fields: Option<&BTreeSet<Field>>) -> Record {
      let mut record = record.without_actor();
      if let Some(fields) = fields {
        $(if !fields.contains(&Field::$variant) { record.$field = None; })+
        if !fields.contains(&Field::RefRelation) || !fields.contains(&Field::RefEventId) {
          record.refs = None;
        }
      }
      record
    }
  };
}

fields! {
  ParentSpanId => parent_span_id,
  ConnectionId => connection_id,
  Outcome => outcome,
  Operation => operation,
  Stage => stage,
  Code => code,
  Method => method,
  Route => route,
  Status => status,
  Driver => driver,
  DurationMs => duration_ms,
  Count => count,
  Attempt => attempt,
  PreviousKeyId => previous_key_id,
  NextKeyId => next_key_id,
  Reason => reason,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Match {
  Prefix,
  Contains,
  Exact,
  Regex,
  WholeRegex,
}

pub struct Term {
  pub field: Option<Field>,
  pub mode: Match,
  pub text: String,
}

/// 空の選択は許可済みの全対象。同じ欄は OR、異なる欄は AND。
/// 入力元・役割・記録先は開く前、期間は照合・集計の前に絞る。
#[derive(Default)]
pub struct Query {
  pub sources: Vec<u32>,
  pub services: Vec<Service>,
  pub files: Vec<LogFile>,
  pub period: Option<Range<Timestamp>>,
  pub levels: Vec<Level>,
  pub events: Vec<Event>,
  pub codes: Vec<Code>,
  pub outcomes: Vec<Outcome>,
  pub term: Option<Term>,
}

#[cfg(target_os = "linux")]
fn selected<T: PartialEq>(list: &[T], value: T) -> bool {
  list.is_empty() || list.contains(&value)
}

#[cfg(target_os = "linux")]
impl Query {
  pub(crate) fn selects(&self, target: Target) -> bool {
    selected(&self.sources, target.source)
      && selected(&self.services, target.service)
      && selected(&self.files, target.file)
  }

  pub(crate) fn includes(
    &self,
    grant: &Grant,
    record: &Record,
  ) -> bool {
    grant.period.contains(&record.timestamp)
      && self
        .period
        .as_ref()
        .is_none_or(|p| p.contains(&record.timestamp))
  }

  pub(crate) fn validate(
    &self,
    grant: &Grant,
  ) -> Result<(), Error> {
    if self.period.as_ref().is_some_and(Range::is_empty)
      || self.sources.len() > crate::MAX_FILES
      || self.services.len() > Service::ALL.len()
      || self.files.len() > 7
      || self.levels.len() > Level::ALL.len()
      || self.events.len() > Event::ALL.len()
      || self.codes.len() > Code::ALL.len()
      || self.outcomes.len() > Outcome::ALL.len()
    {
      return Err(Error::InvalidQuery);
    }
    if !grant.targets().any(|t| self.selects(t))
      || self
        .sources
        .iter()
        .any(|id| !grant.targets().any(|t| t.source == *id))
      || self
        .services
        .iter()
        .any(|s| !grant.targets().any(|t| t.service == *s))
      || self
        .files
        .iter()
        .any(|f| !grant.targets().any(|t| t.file == *f))
    {
      return Err(Error::Denied);
    }
    Ok(())
  }
}

#[cfg(target_os = "linux")]
pub(crate) struct Filter {
  pub query: Query,
  regex: Option<Regex>,
}

#[cfg(target_os = "linux")]
impl Filter {
  pub fn new(
    mut query: Query,
    grant: &Grant,
  ) -> Result<Self, Error> {
    query.validate(grant)?;
    if query.term.as_ref().is_some_and(|t| t.text.is_empty()) {
      query.term = None;
    }
    let mut regex = None;
    if let Some(term) = &query.term {
      if term.text.len() > 256 || term.text.chars().any(|c| c.is_control() ||
        matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')) {
        return Err(Error::InvalidQuery);
      }
      if matches!(term.mode, Match::Regex | Match::WholeRegex) {
        let pattern = if term.mode == Match::WholeRegex {
          format!(r"\A(?:{})\z", term.text)
        } else {
          term.text.clone()
        };
        regex = Some(
          RegexBuilder::new(&pattern)
            .nest_limit(32)
            .size_limit(1 << 20)
            .dfa_size_limit(1 << 20)
            .build()
            .map_err(|_| Error::InvalidQuery)?,
        );
      }
    }
    Ok(Self { query, regex })
  }

  pub fn matches(&self, row: &Record) -> bool {
    let q = &self.query;
    if !selected(&q.levels, row.level)
      || !selected(&q.events, row.event)
      || (!q.codes.is_empty()
        && !row.code.is_some_and(|c| q.codes.contains(&c)))
      || (!q.outcomes.is_empty()
        && !row
          .outcome
          .is_some_and(|o| q.outcomes.contains(&o)))
    {
      return false;
    }
    let Some(term) = &q.term else { return true };
    let test = |value: &str| match term.mode {
      Match::Prefix => value.starts_with(&term.text),
      Match::Contains => value.contains(&term.text),
      Match::Exact => value == term.text,
      Match::Regex | Match::WholeRegex => {
        self.regex.as_ref().is_some_and(|rx| rx.is_match(value))
      }
    };
    if let Some(field) = term.field {
      matches_field(row, field, test)
    } else {
      Field::ALL.iter().any(|&f| matches_field(row, f, test))
    }
  }
}

#[cfg(target_os = "linux")]
fn matches_field(
  r: &Record,
  field: Field,
  test: impl Fn(&str) -> bool,
) -> bool {
  use Field::*;
  match field {
    SchemaVersion => test(&r.schema_version.to_string()),
    Timestamp => test(&r.timestamp.to_string()),
    Service => test(r.service.as_str()),
    Level => test(r.level.as_str()),
    Category => test(r.category.as_str()),
    Projection => test(r.projection.as_str()),
    Event => test(r.event.as_str()),
    LogEventId => test(r.log_event_id.as_str()),
    TraceId => test(r.trace_id.as_str()),
    SpanId => test(r.span_id.as_str()),
    ParentSpanId => {
      r.parent_span_id.is_some_and(|id| test(id.as_str()))
    }
    ConnectionId => {
      r.connection_id.is_some_and(|id| test(id.as_str()))
    }
    RefRelation => r
      .refs
      .iter()
      .flatten()
      .any(|l| test(l.relation.as_str())),
    RefEventId => r
      .refs
      .iter()
      .flatten()
      .any(|l| test(l.log_event_id.as_str())),
    Outcome => r.outcome.is_some_and(|v| test(v.as_str())),
    Operation => r.operation.is_some_and(|v| test(v.as_str())),
    Stage => r.stage.is_some_and(|v| test(v.as_str())),
    Code => r.code.is_some_and(|v| test(v.as_str())),
    Method => r.method.is_some_and(|v| test(v.as_str())),
    Route => r.route.is_some_and(|v| test(v.as_str())),
    Status => r.status.is_some_and(|v| test(&v.to_string())),
    Driver => r.driver.is_some_and(|v| test(v.as_str())),
    DurationMs => {
      r.duration_ms.is_some_and(|v| test(&v.to_string()))
    }
    Count => r.count.is_some_and(|v| test(&v.to_string())),
    Attempt => r.attempt.is_some_and(|v| test(&v.to_string())),
    PreviousKeyId => {
      r.previous_key_id.is_some_and(|v| test(v.as_str()))
    }
    NextKeyId => {
      r.next_key_id.is_some_and(|v| test(v.as_str()))
    }
    Reason => r.reason.is_some_and(|v| test(v.as_str())),
  }
}
