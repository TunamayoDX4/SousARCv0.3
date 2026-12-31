use crate::cli::Options;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use sousarc_log_reader::{
  Deployment, Field, FileState, LogFile, Match, Query, Scope,
  Term,
};
use sousarc_log_schema::{
  Code, Event, Level, Outcome, Service, Timestamp,
};
use std::collections::BTreeSet;
use tui_input::{Input, InputRequest};

const MODES: [(Match, &str); 5] = [
  (Match::Contains, "部分一致"),
  (Match::Prefix, "前方一致"),
  (Match::Exact, "完全一致"),
  (Match::Regex, "正規表現"),
  (Match::WholeRegex, "正規表現（全体）"),
];

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
enum Choice {
  Role(Service),
  File(LogFile),
  Level(Level),
  Outcome(Outcome),
  Event(Event),
  Code(Code),
}

impl Choice {
  fn label(self) -> &'static str {
    match self {
      Self::Role(v) => v.as_str(),
      Self::File(v) => v.name(),
      Self::Level(v) => v.as_str(),
      Self::Outcome(v) => v.as_str(),
      Self::Event(v) => v.as_str(),
      Self::Code(v) => v.as_str(),
    }
  }

  fn add(self, query: &mut Query) {
    match self {
      Self::Role(v) => query.services.push(v),
      Self::File(v) => query.files.push(v),
      Self::Level(v) => query.levels.push(v),
      Self::Outcome(v) => query.outcomes.push(v),
      Self::Event(v) => query.events.push(v),
      Self::Code(v) => query.codes.push(v),
    }
  }
}

#[derive(Clone)]
struct Group {
  name: &'static str,
  choices: Vec<Choice>,
  selected: BTreeSet<Choice>,
  cursor: usize,
}

impl Group {
  fn new(
    name: &'static str,
    values: impl Iterator<Item = Choice>,
  ) -> Self {
    let choices =
      values.collect::<BTreeSet<_>>().into_iter().collect();
    Self {
      name,
      choices,
      selected: BTreeSet::new(),
      cursor: 0,
    }
  }

  fn toggle(&mut self) {
    let value = self.choices[self.cursor];
    if !self.selected.remove(&value) {
      self.selected.insert(value);
    }
  }

  fn summary(&self) -> String {
    if self.selected.is_empty() {
      return "すべて".into();
    }
    self
      .selected
      .iter()
      .map(|v| v.label())
      .collect::<Vec<_>>()
      .join(" ")
  }
}

#[derive(Clone)]
pub struct Form {
  groups: [Group; 6],
  undeployed: Option<Service>,
  scope: Scope,
  field: usize,
  mode: usize,
  term: Input,
  start: Input,
  end: Input,
  pub focus: usize,
}

impl Form {
  pub fn new(deployment: &Deployment, args: &Options) -> Self {
    let mut roles = Group::new(
      "役割",
      deployment.targets().map(|t| Choice::Role(t.service)),
    );
    let mut files = Group::new(
      "ファイル",
      deployment.targets().map(|t| Choice::File(t.file)),
    );
    if let Some(role) = args.role {
      roles.selected.insert(Choice::Role(role));
    }
    if let Some(file) = args.file() {
      files.selected.insert(Choice::File(file));
    }
    Self {
      undeployed: Service::ALL.iter().copied().find(|&role| {
        deployment.role_state(role) == FileState::NotDeployed
      }),
      scope: Scope::Recent,
      groups: [
        roles,
        files,
        Group::new(
          "重大度",
          Level::ALL.iter().copied().map(Choice::Level),
        ),
        Group::new(
          "結果",
          Outcome::ALL.iter().copied().map(Choice::Outcome),
        ),
        Group::new(
          "イベント",
          Event::ALL.iter().copied().map(Choice::Event),
        ),
        Group::new(
          "コード",
          Code::ALL.iter().copied().map(Choice::Code),
        ),
      ],
      field: 0,
      mode: 0,
      term: Input::default(),
      start: Input::default(),
      end: Input::default(),
      focus: 0,
    }
  }

  fn field(&self) -> Option<Field> {
    self.field.checked_sub(1).map(|i| Field::ALL[i])
  }

  pub fn undeployed(&self) -> Option<Service> {
    self
      .undeployed
      .filter(|_| self.groups[0].selected.is_empty())
  }

  fn has_period(&self) -> bool {
    !self.start.value().is_empty()
      || !self.end.value().is_empty()
  }

  fn scope_name(&self) -> &'static str {
    if self.has_period() {
      "全世代（期間指定）"
    } else {
      match self.scope {
        Scope::Recent => "直近",
        Scope::All => "全世代",
      }
    }
  }

  pub fn query(&self) -> Option<Query> {
    let mut query = Query {
      scope: self.scope,
      ..Query::default()
    };
    for &value in
      self.groups.iter().flat_map(|group| &group.selected)
    {
      value.add(&mut query);
    }
    if self.has_period() {
      let start: Timestamp = self.start.value().parse().ok()?;
      let end: Timestamp = self.end.value().parse().ok()?;
      if start >= end {
        return None;
      }
      query.period = Some(start..end);
      query.scope = Scope::All;
    }
    if !self.term.value().is_empty() {
      query.term = Some(Term {
        field: self.field(),
        mode: MODES[self.mode].0,
        text: self.term.value().to_owned(),
      });
    }
    Some(query)
  }

  fn field_name(&self) -> &'static str {
    self.field().map_or("全項目", Field::name)
  }

  pub fn summary(&self) -> String {
    let text = if self.term.value().is_empty() {
      "検索語なし".to_owned()
    } else {
      format!(
        "{} {} {}字",
        self.field_name(),
        MODES[self.mode].1,
        self.term.value().chars().count()
      )
    };
    let mut summary = format!(
      "{} {} {}",
      self.scope_name(),
      text,
      self.groups[0].summary()
    );
    for group in &self.groups[1..] {
      if !group.selected.is_empty() {
        summary.push_str(&format!(
          " {} {}",
          group.name,
          group.summary()
        ));
      }
    }
    summary
  }

  pub fn lines(&self) -> Vec<String> {
    let mut lines = vec![
      format!("検索語 {}", masked(&self.term, self.focus == 0)),
      format!("項目 {}", self.field_name()),
      format!("方式 {}", MODES[self.mode].1),
      format!(
        "開始 UTC {}",
        masked(&self.start, self.focus == 3)
      ),
      format!(
        "終了 UTC {}",
        masked(&self.end, self.focus == 4)
      ),
      format!("走査範囲 {}", self.scope_name()),
    ];
    for group in &self.groups {
      let candidate = group.choices[group.cursor];
      let mark = if group.selected.contains(&candidate) {
        "○"
      } else {
        "・"
      };
      lines.push(format!(
        "{} {}{}  選択 {}",
        group.name,
        mark,
        candidate.label(),
        group.summary()
      ));
    }
    lines
  }

  fn input(&mut self) -> Option<&mut Input> {
    match self.focus {
      0 => Some(&mut self.term),
      3 => Some(&mut self.start),
      4 => Some(&mut self.end),
      _ => None,
    }
  }

  pub fn paste(&mut self, value: &str) -> bool {
    let Some(input) = self.input() else {
      return false;
    };
    if value.len() > 256 - input.value().len()
      || !value.chars().all(valid)
    {
      return false;
    }
    for ch in value.chars() {
      input.handle(InputRequest::InsertChar(ch));
    }
    true
  }

  pub fn key(&mut self, key: KeyEvent) -> bool {
    let count = 6 + self.groups.len();
    match key.code {
      KeyCode::Up | KeyCode::BackTab => {
        self.focus = (self.focus + count - 1) % count
      }
      KeyCode::Down | KeyCode::Tab => {
        self.focus = (self.focus + 1) % count
      }
      _ if self.input().is_some() => {
        let request = match key.code {
          KeyCode::Char(ch)
            if key.modifiers.is_empty()
              || key.modifiers == KeyModifiers::SHIFT =>
          {
            return self.paste(ch.encode_utf8(&mut [0; 4]));
          }
          KeyCode::Left => InputRequest::GoToPrevChar,
          KeyCode::Right => InputRequest::GoToNextChar,
          KeyCode::Home => InputRequest::GoToStart,
          KeyCode::End => InputRequest::GoToEnd,
          KeyCode::Backspace => InputRequest::DeletePrevChar,
          KeyCode::Delete => InputRequest::DeleteNextChar,
          _ => return true,
        };
        if let Some(input) = self.input() {
          input.handle(request);
        }
      }
      _ => match self.focus {
        1 => {
          cycle(&mut self.field, Field::ALL.len() + 1, key.code)
        }
        2 => cycle(&mut self.mode, MODES.len(), key.code),
        5 => match key.code {
          KeyCode::Left | KeyCode::Right => {
            self.scope = match self.scope {
              Scope::Recent => Scope::All,
              Scope::All => Scope::Recent,
            }
          }
          KeyCode::Home => self.scope = Scope::Recent,
          KeyCode::End => self.scope = Scope::All,
          _ => {}
        },
        i => {
          let group = &mut self.groups[i - 6];
          match key.code {
            KeyCode::Char(' ') => group.toggle(),
            KeyCode::Delete => group.selected.clear(),
            _ => cycle(
              &mut group.cursor,
              group.choices.len(),
              key.code,
            ),
          }
        }
      },
    }
    true
  }
}

fn cycle(index: &mut usize, count: usize, key: KeyCode) {
  *index = match key {
    KeyCode::Left => (*index + count - 1) % count,
    KeyCode::Right => (*index + 1) % count,
    KeyCode::PageUp => index.saturating_sub(10),
    KeyCode::PageDown => (*index + 10).min(count - 1),
    KeyCode::Home => 0,
    KeyCode::End => count - 1,
    _ => *index,
  };
}

fn valid(ch: char) -> bool {
  !ch.is_control()
    && !matches!(ch, '\u{fffd}' | '\u{061c}' | '\u{200e}' | '\u{200f}' |
    '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

fn masked(input: &Input, focused: bool) -> String {
  let len = input.value().chars().count();
  if !focused {
    return if len == 0 {
      "未指定".into()
    } else {
      format!("{len}字")
    };
  }
  let cursor = input.cursor();
  format!(
    "{}|{} ({len}字)",
    "*".repeat(cursor.min(10)),
    "*".repeat((len - cursor).min(10))
  )
}
