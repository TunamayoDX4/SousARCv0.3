use super::*;
use axum::body::{Body, Bytes};
use http_body::{Body as HttpBody, Frame, SizeHint};
use std::{
  pin::Pin,
  task::{Context, Poll},
};

pub(super) fn watch(
  body: Body,
  info: RequestInfo,
  direction: Stage,
  parent: Option<EventRef>,
) -> Body {
  if body.is_end_stream() || info.method == Method::Head {
    return body;
  }
  Body::new(Observed {
    body,
    info,
    direction,
    parent,
    done: false,
    started: false,
  })
}

/// Pass frames, trailers, size hints and errors through
/// unchanged. No buffering or extraction of the payload.
struct Observed {
  body: Body,
  info: RequestInfo,
  direction: Stage,
  parent: Option<EventRef>,
  done: bool,
  started: bool,
}

impl Observed {
  fn finish(&mut self, result: Outcome) {
    if self.done || self.info.ctx.is_restricted() {
      return;
    }
    self.done = true;
    let (level, code) = match result {
      Outcome::Success => (Level::Trace, None),
      Outcome::Failure => {
        (Level::Warn, Some(Code::BodyInterrupted))
      }
      _ => (Level::Debug, Some(Code::BodyInterrupted)),
    };
    let mut row = self
      .info
      .event(Event::HttpBody, level)
      .stage(self.direction)
      .outcome(result);
    if let Some(c) = code {
      row = row.code(c)
    }
    if let Some(parent) = self.parent {
      row = row.reference(Relation::RelatedTo, parent)
    }
    let _ = row.emit();
  }
}

impl HttpBody for Observed {
  type Data = Bytes;
  type Error = axum::Error;

  fn poll_frame(
    self: Pin<&mut Self>,
    cx: &mut Context<'_>,
  ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
    let this = self.get_mut();
    this.started = true;
    let frame = this
      .info
      .ctx
      .sync_scope(|| Pin::new(&mut this.body).poll_frame(cx));
    match &frame {
      Poll::Ready(Some(Err(_))) => {
        this.finish(Outcome::Failure)
      }
      Poll::Ready(None) => this.finish(Outcome::Success),
      Poll::Ready(Some(Ok(_))) if this.body.is_end_stream() => {
        this.finish(Outcome::Success)
      }
      _ => {}
    }
    frame
  }

  fn size_hint(&self) -> SizeHint {
    self.body.size_hint()
  }
  fn is_end_stream(&self) -> bool {
    self.body.is_end_stream()
  }
}

impl Drop for Observed {
  fn drop(&mut self) {
    if !self.done
      && (self.started || self.direction == Stage::Send)
    {
      // A rejected request may not consume its body; neither
      // party's success can be inferred from a dropped stream.
      self.finish(Outcome::Unknown)
    }
  }
}
