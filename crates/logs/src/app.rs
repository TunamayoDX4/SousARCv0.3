use crate::{
  cli::Options,
  search::Form,
  terminal::Failure,
  view,
  worker::{Action, Detail, OpenView, Row, Snapshot, Worker},
};
use crossterm::event::{
  Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers,
};
use ratatui::{Frame, widgets::TableState};
use sousarc_log_reader::{
  Error, Mode, Permission, Progress, Publication, Span, Stop,
};
use sousarc_log_schema::{LogEventId, TraceId};
use std::time::{Duration, Instant};

const FOLLOW_INTERVAL: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub enum Page {
  #[default]
  List,
  Detail,
  Trace,
  Files,
  Help,
}

#[derive(Clone, Copy, Default)]
pub struct Location {
  pub scroll: usize,
  pub link: usize,
}

pub struct App {
  permit: Permission,
  worker: Worker,
  pending: Option<Pending>,
  next_poll: Instant,
  pub following: bool,
  pub paused: bool,
  pub color: bool,
  pub page: Page,
  pub table: TableState,
  pub progress: Option<Progress>,
  pub rows: Vec<Row>,
  pub detail: Option<Box<Detail>>,
  pub trace: Vec<Span>,
  pub location: Location,
  pub form: Form,
  pub editor: Option<Form>,
  pub notice: &'static str,
  pub page_size: usize,
  publication: Publication,
  selection: Option<LogEventId>,
  reopen: Option<Page>,
  history: Vec<(LogEventId, Location)>,
  previous: Page,
  trace_id: Option<TraceId>,
  return_location: Location,
}

enum Pending {
  Search(Box<Form>),
  Refresh,
  Select,
  Visit,
  Back,
  Trace(TraceId),
}

fn failure(error: Error) -> Failure {
  match error {
    Error::Denied | Error::Revoked => Failure::Permission,
    _ => Failure::Io,
  }
}

impl App {
  pub fn new(
    permit: Permission,
    args: &Options,
    color: bool,
  ) -> Result<Self, Failure> {
    let grant = permit.current().ok_or(Failure::Permission)?;
    if !grant.targets().any(|t| {
      args.role.is_none_or(|role| role == t.service)
        && args.file().is_none_or(|file| file == t.file)
    }) {
      return Err(Failure::Permission);
    }
    let form = Form::new(&grant, args);
    let mut app = Self {
      worker: Worker::start(permit.clone()).map_err(failure)?,
      permit,
      color,
      form,
      pending: None,
      next_poll: Instant::now(),
      following: false,
      paused: false,
      page: Page::List,
      table: TableState::default(),
      progress: None,
      rows: Vec::new(),
      detail: None,
      trace: Vec::new(),
      location: Location::default(),
      editor: None,
      notice: "",
      page_size: 1,
      publication: Publication::default(),
      selection: None,
      reopen: None,
      history: Vec::new(),
      previous: Page::List,
      trace_id: None,
      return_location: Location::default(),
    };
    app.search(app.form.clone())?;
    Ok(app)
  }

  fn authorize(&self) -> Result<(), Failure> {
    self.permit.checked().ok_or(Failure::Permission)?;
    Ok(())
  }

  // 検索中や休止中も旧表示を即座に外す。再読は読取スレッドで行う。
  pub fn check(&mut self) -> Result<bool, Failure> {
    self.authorize()?;
    if self.publication.current() {
      return Ok(false);
    }
    self.selection =
      self.selected().map(|r| r.id).or(self.selection);
    self.reopen = self.reopen.or(Some(self.page));
    self.page = Page::List;
    self.publication = Publication::default();
    self.rows.clear();
    self.progress = None;
    self.detail = None;
    self.trace.clear();
    if !self.busy() {
      self.submit(Action::Refresh, Pending::Refresh)?;
    }
    Ok(true)
  }

  pub fn busy(&self) -> bool {
    self.pending.is_some()
  }

  fn submit(
    &mut self,
    action: Action,
    pending: Pending,
  ) -> Result<(), Failure> {
    self.authorize()?;
    let page = self.reopen.unwrap_or(self.page);
    let view = OpenView {
      detail: page == Page::Detail
        || (page == Page::Trace
          && self.previous == Page::Detail),
      trace: self.trace_id,
    };
    self.worker.submit(action, view).map_err(failure)?;
    self.pending = Some(pending);
    self.notice = "";
    Ok(())
  }

  fn search(&mut self, form: Form) -> Result<(), Failure> {
    let grant =
      self.permit.current().ok_or(Failure::Permission)?;
    let Some(query) = form.query() else {
      self.notice =
        "期間が不正です。開始と終了を UTC で指定してください";
      return Ok(());
    };
    if !grant.targets().any(|target| {
      (query.services.is_empty()
        || query.services.contains(&target.service))
        && (query.files.is_empty()
          || query.files.contains(&target.file))
    }) {
      self.notice = "対象の組合せが空です。役割とファイルを確認してください";
      return Ok(());
    }
    let mode = if self.following {
      Mode::Follow
    } else {
      Mode::Snapshot
    };
    self.submit(
      Action::Search(Box::new(query), mode),
      Pending::Search(Box::new(form)),
    )
  }

  pub fn tick(&mut self) -> Result<bool, Failure> {
    let redraw = self.check()?;
    if let Some(result) =
      self.worker.receive().map_err(failure)?
    {
      self.authorize()?;
      let pending = self.pending.take().ok_or(Failure::Io)?;
      self.next_poll = Instant::now() + FOLLOW_INTERVAL;
      match result {
        Ok(snapshot) => {
          self.update(*snapshot, pending);
          self.check()?;
        }
        Err(Error::InvalidQuery) => {
          if let Pending::Search(form) = pending {
            self.editor = Some(*form);
          }
          self.notice = "検索条件が不正です。対象と正規表現を確認してください";
        }
        Err(Error::Absent) => {
          self.notice = "閲覧範囲に参照先なし";
        }
        Err(Error::Limit) => {
          self.notice = "参照の循環または上限に到達";
        }
        Err(Error::Cancelled) => {
          self.close_detail();
          if let Some(progress) = &mut self.progress {
            progress.stop = Stop::Cancelled;
          }
          self.paused = true;
          self.notice = "中断しました。n で再開";
        }
        Err(Error::Incomplete) => {
          self.clear();
          self.paused = true;
          self.notice = "欠落の可能性。/ で再検索";
        }
        Err(error) => return Err(failure(error)),
      }
      if self.reopen.is_some()
        && self.progress.is_none()
        && !self.busy()
      {
        self.submit(Action::Refresh, Pending::Refresh)?;
      }
      return Ok(true);
    }
    if self.following
      && !self.paused
      && !self.busy()
      && self.editor.is_none()
      && Instant::now() >= self.next_poll
    {
      self.submit(Action::Poll, Pending::Refresh)?;
    }
    Ok(redraw)
  }

  fn clear(&mut self) {
    self.close_detail();
    self.selection = None;
    self.publication = Publication::default();
    self.table = TableState::default();
    self.rows.clear();
    self.progress = None;
  }

  fn close_detail(&mut self) {
    self.page = Page::List;
    self.reopen = None;
    self.detail = None;
    self.trace.clear();
    self.trace_id = None;
    self.history.clear();
    self.location = Location::default();
  }

  fn update(&mut self, snapshot: Snapshot, pending: Pending) {
    let new = matches!(pending, Pending::Search(_));
    if let Pending::Search(ref form) = pending {
      self.form = (**form).clone();
      self.selection = None;
      self.editor = None;
      self.close_detail();
      self.table = TableState::default();
      self.paused = false;
    }
    let old =
      self.selected().map(|row| row.id).or(self.selection);
    self.publication = snapshot.publication;
    self.rows = snapshot.rows;
    self.selection = if snapshot.detail.is_none()
      && self.rows.is_empty()
      && snapshot.progress.files.iter().any(|f| {
        f.state == sousarc_log_reader::FileState::Missing
      }) {
      old
    } else {
      None
    };
    let selected = old.and_then(|id| {
      self.rows.iter().position(|row| row.id == id)
    });
    self.table.select(
      selected.or_else(|| (!self.rows.is_empty()).then_some(0)),
    );
    if snapshot.changed {
      self.notice =
        "欠落の可能性。実体の変更を検出し再走査しました";
    } else if !new
      && (snapshot.progress.selection_lost
        || old.is_some() && selected.is_none())
    {
      self.notice = "選択した記録は表示範囲外になりました";
    }
    if snapshot.progress.stop == Stop::Cancelled {
      self.paused = true;
      self.notice = "中断しました。n で再開";
    }
    if self.selection.is_none()
      && let Some(page) = self.reopen.take()
    {
      self.page = page;
    }
    match pending {
      Pending::Select | Pending::Visit | Pending::Back => {
        self.location = match pending {
          Pending::Visit => {
            if let Some(&id) = snapshot.history.last() {
              self.history.push((id, self.location));
            }
            Location::default()
          }
          Pending::Back => self
            .history
            .pop()
            .map_or_default(|(_, location)| location),
          _ => Location::default(),
        };
        self.page = Page::Detail;
      }
      Pending::Trace(id) => {
        self.trace_id = Some(id);
        self.overlay(Page::Trace);
      }
      _ => {}
    }
    if self.selection.is_none() {
      self
        .history
        .retain(|(id, _)| snapshot.history.contains(id));
    }
    self.detail = snapshot.detail.map(Box::new);
    self.trace = snapshot.trace;
    if !new
      && self.selection.is_none()
      && ((self.page == Page::Detail && self.detail.is_none())
        || (self.page == Page::Trace && self.trace.is_empty()))
    {
      self.close_detail();
    }
    self.progress = Some(snapshot.progress);
  }

  pub fn selected(&self) -> Option<&Row> {
    self.table.selected().and_then(|i| self.rows.get(i))
  }

  fn overlay(&mut self, page: Page) {
    self.previous = self.page;
    self.return_location = self.location;
    self.page = page;
    self.location = Location::default();
  }

  fn back(&mut self) -> Result<(), Failure> {
    match self.page {
      Page::List => self.close_detail(),
      Page::Detail if self.history.is_empty() => {
        self.close_detail()
      }
      Page::Detail => {
        self.submit(Action::Back, Pending::Back)?
      }
      Page::Trace | Page::Files | Page::Help => {
        self.trace_id = None;
        self.trace.clear();
        self.page = self.previous;
        self.location = self.return_location;
      }
    }
    Ok(())
  }

  fn follow(&mut self) -> Result<(), Failure> {
    if self.following {
      if self
        .progress
        .as_ref()
        .is_some_and(|p| p.stop == Stop::Cancelled)
      {
        return self.resume();
      }
      self.paused = !self.paused;
      self.next_poll = Instant::now();
    } else {
      self.following = true;
      self.paused = false;
      self.submit(Action::Follow, Pending::Refresh)?;
    }
    Ok(())
  }

  fn resume(&mut self) -> Result<(), Failure> {
    if self.progress.as_ref().is_some_and(|p| {
      !matches!(p.stop, Stop::Complete | Stop::Waiting)
    }) {
      self.paused = false;
      self.submit(Action::Resume, Pending::Refresh)?;
    }
    Ok(())
  }

  pub fn input(
    &mut self,
    event: Event,
  ) -> Result<bool, Failure> {
    self.check()?;
    let key = match event {
      Event::Key(key) if key.kind != KeyEventKind::Release => {
        key
      }
      Event::Paste(value) => {
        if let Some(editor) = &mut self.editor {
          self.notice = if editor.paste(&value) {
            ""
          } else {
            "貼付を拒否しました。1行 256 バイト以内で入力してください"
          };
        }
        return Ok(false);
      }
      _ => return Ok(false),
    };
    if key.code == KeyCode::Char('c')
      && key.modifiers.contains(KeyModifiers::CONTROL)
    {
      return Ok(true);
    }
    if self.editor.is_some() {
      if self.busy() {
        if key.code == KeyCode::Esc {
          self.worker.cancel();
          self.notice = "中断中";
        }
      } else {
        self.edit(key)?;
      }
      return Ok(false);
    }
    if key.code == KeyCode::Char('q') {
      return Ok(true);
    }
    if self.busy() {
      if key.code == KeyCode::Esc {
        self.worker.cancel();
        self.paused = true;
        self.notice = "中断中";
      }
      return Ok(false);
    }
    self.notice = "";
    match key.code {
      KeyCode::Esc => self.back()?,
      KeyCode::Char('/') => {
        self.editor = Some(self.form.clone())
      }
      KeyCode::Char('f') => self.follow()?,
      KeyCode::Char('n') => self.resume()?,
      KeyCode::Char('?') if self.page == Page::List => {
        self.overlay(Page::Help)
      }
      KeyCode::Char('i') if self.page == Page::List => {
        self.overlay(Page::Files)
      }
      KeyCode::Char('t')
        if matches!(self.page, Page::List | Page::Detail) =>
      {
        let id = self
          .detail
          .as_ref()
          .map(|d| d.record.trace_id)
          .or_else(|| self.selected().map(|r| r.trace));
        if let Some(id) = id {
          self.submit(Action::Trace(id), Pending::Trace(id))?;
        }
      }
      KeyCode::Enter if self.page == Page::List => {
        if let Some(row) = self.selected() {
          self
            .submit(Action::Select(row.id), Pending::Select)?;
        }
      }
      KeyCode::Enter if self.page == Page::Detail => {
        if let Some(link) = self
          .detail
          .as_ref()
          .and_then(|d| d.links.get(self.location.link))
        {
          if let Some(id) = link.target {
            self.submit(Action::Visit(id), Pending::Visit)?;
          } else {
            self.notice = "閲覧範囲に参照先なし";
          }
        }
      }
      KeyCode::Left | KeyCode::Right | KeyCode::Tab
        if self.page == Page::Detail =>
      {
        let count =
          self.detail.as_ref().map_or(0, |d| d.links.len());
        if count > 0 {
          let step = if key.code == KeyCode::Left {
            count - 1
          } else {
            1
          };
          self.location.link =
            (self.location.link + step) % count;
          self.location.scroll = usize::MAX;
        }
      }
      key => self.move_cursor(key),
    }
    Ok(false)
  }

  fn edit(&mut self, key: KeyEvent) -> Result<(), Failure> {
    self.notice = "";
    match key.code {
      KeyCode::Esc => self.editor = None,
      KeyCode::Enter => {
        if let Some(form) = self.editor.clone() {
          self.search(form)?;
        }
      }
      _ => {
        if let Some(editor) = &mut self.editor
          && !editor.key(key)
        {
          self.notice = "入力は1行 256 バイト以内です";
        }
      }
    }
    Ok(())
  }

  fn move_cursor(&mut self, key: KeyCode) {
    let delta = match key {
      KeyCode::Up => -1,
      KeyCode::Down => 1,
      KeyCode::PageUp => -(self.page_size as isize),
      KeyCode::PageDown => self.page_size as isize,
      KeyCode::Home => isize::MIN,
      KeyCode::End => isize::MAX,
      _ => return,
    };
    if self.page == Page::List {
      if let Some(i) = self.table.selected() {
        self.table.select(Some(
          i.saturating_add_signed(delta)
            .min(self.rows.len().saturating_sub(1)),
        ));
      }
    } else {
      self.location.scroll =
        self.location.scroll.saturating_add_signed(delta);
    }
  }

  pub fn draw(&mut self, frame: &mut Frame) {
    if self.check().is_ok() {
      view::render(frame, self);
    }
  }
}
