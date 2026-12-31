//! Reader の所有権は読取スレッドに限定する。画面へ渡すのは型付きの表示項目だけ。
use sousarc_log_reader::{
  Entry, Error, Interrupt, LogFile, Mode, Permission, Progress,
  Publication, Query, Reader, Reference, Span, Stop,
};
use sousarc_log_schema::{
  Code, Event, Level, LogEventId, Outcome, Record, Service,
  Timestamp, TraceId,
};
use std::{
  sync::{
    Arc, Mutex,
    mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
  },
  thread::{self, JoinHandle},
};

pub struct Row {
  pub copies: usize,
  pub time: Timestamp,
  pub service: Service,
  pub level: Level,
  pub file: LogFile,
  pub event: Event,
  pub outcome: Option<Outcome>,
  pub code: Option<Code>,
  pub id: LogEventId,
  pub trace: TraceId,
}

impl Row {
  fn from_entry(entry: &Entry) -> Self {
    let r = &entry.record;
    Self {
      copies: entry.locations.len(),
      time: r.timestamp,
      service: r.service,
      level: r.level,
      file: if entry
        .locations
        .iter()
        .any(|p| p.target.file != LogFile::Error)
      {
        LogFile::Category(r.category)
      } else {
        LogFile::Error
      },
      event: r.event,
      outcome: r.outcome,
      code: r.code,
      id: r.log_event_id,
      trace: r.trace_id,
    }
  }
}

pub struct Detail {
  pub record: Record,
  pub originals: usize,
  pub summaries: usize,
  pub incomplete: bool,
  pub links: Vec<Reference>,
  pub limited: bool,
}

pub struct Snapshot {
  pub progress: Progress,
  pub publication: Publication,
  pub history: Vec<LogEventId>,
  pub rows: Vec<Row>,
  pub detail: Option<Detail>,
  pub trace: Vec<Span>,
  pub changed: bool,
}

#[derive(Clone, Copy, Default)]
pub struct OpenView {
  pub detail: bool,
  pub trace: Option<TraceId>,
}

pub enum Action {
  Search(Box<Query>, Mode),
  Follow,
  Poll,
  Refresh,
  Resume,
  Select(LogEventId),
  Visit(LogEventId),
  Back,
  Trace(TraceId),
}

#[derive(Default)]
struct Cancel {
  state: Mutex<(bool, Option<Interrupt>)>,
}

impl Cancel {
  fn bind(&self, reader: &Reader) -> Result<(), Error> {
    let mut state =
      self.state.lock().map_err(|_| Error::Revoked)?;
    let interrupt = reader.interrupt();
    if state.0 {
      interrupt.cancel();
    }
    state.1 = Some(interrupt);
    Ok(())
  }

  fn request(&self) {
    if let Ok(mut state) = self.state.lock() {
      state.0 = true;
      if let Some(interrupt) = &state.1 {
        interrupt.cancel();
      }
    }
  }
}

struct Job {
  generation: u64,
  action: Action,
  view: OpenView,
  cancel: Arc<Cancel>,
}

type ResultMessage = (u64, Result<Box<Snapshot>, Error>);

pub struct Worker {
  sender: Option<SyncSender<Job>>,
  receiver: Option<Receiver<ResultMessage>>,
  thread: Option<JoinHandle<()>>,
  active: Option<Arc<Cancel>>,
  generation: u64,
}

impl Worker {
  pub fn start(permit: Permission) -> Result<Self, Error> {
    let (sender, jobs) = sync_channel::<Job>(8);
    let (results, receiver) = sync_channel(8);
    let thread = thread::Builder::new()
      .name("logs-reader".into())
      .spawn(move || {
        let mut reader = None;
        while let Ok(job) = jobs.recv() {
          let result = process(
            &permit,
            &mut reader,
            &job.cancel,
            job.action,
            job.view,
          );
          let revoked = matches!(
            result,
            Err(Error::Denied | Error::Revoked)
          );
          if results.send((job.generation, result)).is_err()
            || revoked
          {
            break;
          }
        }
      })
      .map_err(|_| Error::Incomplete)?;
    Ok(Self {
      sender: Some(sender),
      receiver: Some(receiver),
      thread: Some(thread),
      active: None,
      generation: 0,
    })
  }

  pub fn submit(
    &mut self,
    action: Action,
    view: OpenView,
  ) -> Result<(), Error> {
    let generation =
      self.generation.checked_add(1).ok_or(Error::Limit)?;
    let cancel = Arc::new(Cancel::default());
    let job = Job {
      generation,
      action,
      view,
      cancel: cancel.clone(),
    };
    self
      .sender
      .as_ref()
      .ok_or(Error::Incomplete)?
      .try_send(job)
      .map_err(|_| Error::Incomplete)?;
    self.cancel();
    self.active = Some(cancel);
    self.generation = generation;
    Ok(())
  }

  pub fn cancel(&self) {
    if let Some(cancel) = &self.active {
      cancel.request();
    }
  }

  pub fn receive(
    &mut self,
  ) -> Result<Option<Result<Box<Snapshot>, Error>>, Error> {
    loop {
      match self
        .receiver
        .as_ref()
        .ok_or(Error::Incomplete)?
        .try_recv()
      {
        Ok((
          _,
          Err(error @ (Error::Revoked | Error::Denied)),
        )) => return Err(error),
        Ok((generation, result))
          if generation == self.generation =>
        {
          self.active = None;
          return Ok(Some(result));
        }
        Ok(_) => continue,
        Err(TryRecvError::Empty) => return Ok(None),
        Err(TryRecvError::Disconnected) => {
          return Err(Error::Incomplete);
        }
      }
    }
  }
}

impl Drop for Worker {
  fn drop(&mut self) {
    self.cancel();
    // 送受信の両端を先に閉じ、満杯の通知キューでも停止できるようにする。
    self.receiver.take();
    self.sender.take();
    if let Some(thread) = self.thread.take() {
      let _ = thread.join();
    }
  }
}

fn process(
  permit: &Permission,
  current: &mut Option<Reader>,
  cancel: &Cancel,
  action: Action,
  mut view: OpenView,
) -> Result<Box<Snapshot>, Error> {
  if permit.current().is_none() {
    return Err(Error::Revoked);
  }
  let action = match action {
    Action::Search(query, mode) => {
      let permission = permit.clone();
      // 正規表現を含む条件が有効な場合だけ前回の Reader を置き換える。
      let reader = Reader::open(
        move || permission.current(),
        *query,
        mode,
      )?;
      *current = Some(reader);
      None
    }
    other => Some(other),
  };
  let reader = current.as_mut().ok_or(Error::InvalidQuery)?;
  cancel.bind(reader)?;
  let result = match action {
    None => reader.scan(),
    Some(Action::Follow) => reader.set_mode(Mode::Follow),
    Some(Action::Poll) => reader.poll(),
    Some(Action::Resume) => reader.resume(),
    Some(Action::Refresh) => reader.progress(),
    Some(Action::Select(id)) => {
      reader.select(id)?;
      view.detail = true;
      reader.progress()
    }
    Some(Action::Visit(id)) => {
      reader.visit(id)?;
      reader.progress()
    }
    Some(Action::Back) => {
      reader.back()?;
      reader.progress()
    }
    Some(Action::Trace(id)) => {
      view.trace = Some(id);
      reader.progress()
    }
    Some(Action::Search(..)) => {
      return Err(Error::InvalidQuery);
    }
  };
  let changed = matches!(result, Err(Error::Incomplete));
  let progress =
    if changed { reader.resume()? } else { result? };
  let publication = reader.publication();
  let history = reader.history()?;
  let page = reader.page(0, progress.matches)?;
  let rows =
    page.rows.into_iter().map(Row::from_entry).collect();
  let interrupted = progress.stop == Stop::Cancelled;
  let detail =
    if view.detail && page.selected.is_some() && !interrupted {
      Some(detail(reader)?)
    } else {
      None
    };
  let trace = match view.trace {
    Some(id) if !interrupted => reader.trace(id)?,
    _ => Vec::new(),
  };
  reader.check()?;
  if !publication.current() {
    return Err(Error::Incomplete);
  }
  Ok(Box::new(Snapshot {
    publication,
    history,
    progress,
    rows,
    detail,
    trace,
    changed,
  }))
}

fn detail(reader: &mut Reader) -> Result<Detail, Error> {
  let entry = reader.selected()?;
  let summaries = entry
    .locations
    .iter()
    .filter(|p| p.target.file == LogFile::Error)
    .count();
  let originals = entry.locations.len() - summaries;
  let record = entry.record.clone();
  let incomplete = entry.incomplete;
  let (links, limited) =
    match reader.references(record.log_event_id) {
      Ok(links) => (links, false),
      Err(Error::Limit) => (Vec::new(), true),
      Err(error) => return Err(error),
    };
  Ok(Detail {
    record,
    originals,
    summaries,
    incomplete,
    links,
    limited,
  })
}
