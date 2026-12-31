use super::{
  AuthorityAccess, Catalog, EMPTY, INVALID, ReadError,
  SessionState,
  storage::{Location, Session},
};
use crate::external::{Address, canonical_key, permits};
use anyhow::Context;
use sousarc_model::{
  Kind,
  external::{
    Locator,
    browsing::{
      BrowsePosition, BrowseSnippet, CursorAction, MoveCursor,
    },
  },
};
use uuid::Uuid;

fn destination(
  request: &MoveCursor,
  catalog: &Catalog,
  access: &AuthorityAccess,
) -> Result<Location, ReadError> {
  if request.handle.is_some()
    || request.key.is_some() == request.url.is_some()
  {
    return Err(INVALID);
  }
  let (url, anchor) = match request.url.as_deref() {
    Some(url) if url.starts_with("sarcdoc:") => {
      let (url, anchor) = url
        .split_once('#')
        .map_or((url, None), |(url, a)| (url, Some(a)));
      (Some(url.to_owned()), anchor)
    }
    url => (url.map(str::to_owned), None),
  };
  let address = Address::parse(
    Locator {
      key: request.key.map(|key| key.to_string()),
      url,
      ..Locator::default()
    },
    &access.grant.public_base(),
  )?;
  let key = address
    .find(catalog, &access.grant)
    .ok_or(ReadError::NOT_FOUND)?;
  let anchor_id = anchor
    .map(|a| {
      sousarc_ssdf::external::heading_id(key, a)
        .map_err(|_| INVALID)
    })
    .transpose()?;
  if let (Some(a), Some(b)) = (anchor_id, request.heading_id)
    && a != b
  {
    return Err(INVALID);
  }
  Ok(Location {
    key,
    heading_id: anchor_id.or(request.heading_id),
  })
}

pub(super) fn last_visible(
  history: &[Location],
  catalog: &Catalog,
  access: &AuthorityAccess,
) -> Option<usize> {
  history
    .iter()
    .rposition(|p| permits(catalog, &access.grant, p.key))
}

fn relative(
  current: Option<Location>,
  first_child: bool,
  catalog: &Catalog,
  access: &AuthorityAccess,
) -> Result<Location, ReadError> {
  let current = current.ok_or(EMPTY)?.key;
  let row = catalog
    .entry(current)
    .filter(|_| permits(catalog, &access.grant, current))
    .ok_or(ReadError::NOT_FOUND)?;
  let key = if first_child {
    row
      .entry
      .workshop
      .as_deref()
      .and_then(canonical_key)
      .and_then(|workshop| {
        catalog
          .projection
          .children(workshop, current, Kind::Page)
          .iter()
          .copied()
          .find(|&key| permits(catalog, &access.grant, key))
      })
  } else {
    row
      .entry
      .parent
      .as_deref()
      .and_then(canonical_key)
      .filter(|&key| permits(catalog, &access.grant, key))
  }
  .ok_or(ReadError::NOT_FOUND)?;
  Ok(Location {
    key,
    heading_id: None,
  })
}

pub(super) fn move_cursor(
  session: &mut Session,
  request: &MoveCursor,
  catalog: &Catalog,
  access: &AuthorityAccess,
) -> Result<(), ReadError> {
  use CursorAction::*;
  if request.action != Open
    && (request.key.is_some()
      || request.url.is_some()
      || request.handle.is_some()
      || request.heading_id.is_some())
  {
    return Err(INVALID);
  }
  let previous = session.current;
  let next = match request.action {
    Open | Parent | FirstChild => {
      let next = if request.action == Open {
        destination(request, catalog, access)?
      } else {
        relative(
          previous,
          request.action == FirstChild,
          catalog,
          access,
        )?
      };
      Session::push(&mut session.back, previous);
      session.forward.clear();
      next
    }
    Back | Forward => {
      previous.ok_or(EMPTY)?;
      let (from, to) = if request.action == Back {
        (&mut session.back, &mut session.forward)
      } else {
        (&mut session.forward, &mut session.back)
      };
      let i = last_visible(from, catalog, access)
        .ok_or(ReadError::NOT_FOUND)?;
      let next = from[i];
      from.truncate(i);
      Session::push(to, previous);
      next
    }
  };
  session.current = Some(next);
  session.revision = session
    .revision
    .checked_add(1)
    .context("browsing revision exhausted")?;
  Ok(())
}

/// Resolve keys against today's catalog and SSDF. Only keys are persisted, so
/// titles, snippets and section handles cannot outlive the authority view.
pub(super) async fn position(
  state: &SessionState,
  access: &AuthorityAccess,
  catalog: &Catalog,
  location: Location,
  require_heading: bool,
) -> Result<Option<BrowsePosition>, ReadError> {
  let key = location.key;
  let Some(row) = catalog
    .entry(key)
    .filter(|_| permits(catalog, &access.grant, key))
  else {
    return Ok(None);
  };
  let body = state
    .store
    .get(&catalog.body_key(row.namespace(access.owner), key))
    .await?;
  let mut snippet = None;
  let mut handle = None;
  if let Some(bytes) = body {
    let limit = state.max_bytes;
    (snippet, handle) =
      crate::observe::spawn_blocking(move || {
        snapshot_position(
          &bytes,
          limit,
          key,
          location.heading_id,
        )
      })
      .await
      .context("join browsing snapshot read")??;
  }
  if require_heading
    && location.heading_id.is_some()
    && handle.is_none()
  {
    return Err(ReadError::NOT_FOUND);
  }
  Ok(Some(BrowsePosition {
    key,
    kind: row.entry.kind,
    title: row.entry.title.clone(),
    heading_id: handle.as_ref().and(location.heading_id),
    node_handle: handle,
    snippet,
    handle: None,
  }))
}

fn snapshot_position(
  bytes: &[u8],
  limit: usize,
  key: Uuid,
  heading: Option<Uuid>,
) -> Result<(Option<BrowseSnippet>, Option<String>), ReadError>
{
  let document = crate::external::unpack_body(bytes, limit)?;
  let mut snippet = None;
  let mut handle = None;
  sousarc_ssdf::search_node_fields(
    &document,
    |field, anchor, _, text| {
      if field == "body" && snippet.is_none() {
        snippet = Some(BrowseSnippet {
          kind: "body_lead".into(),
          text: text.trim().chars().take(160).collect(),
        });
      }
      if field == "heading"
        && heading.is_some_and(|id| {
          sousarc_ssdf::external::heading_id(key, anchor)
            .is_ok_and(|current| current == id)
        })
      {
        handle = Some(anchor.to_owned());
      }
    },
  );
  Ok((snippet, handle))
}
