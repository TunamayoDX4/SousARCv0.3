use super::*;
use axum::{body::Body, http::Method};
use futures_util::{StreamExt, stream::poll_fn};
use sousarc_logging::Event;
use std::{fmt::Write, io::Seek, task::Poll};
use tokio_util::io::ReaderStream;

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Format {
  Ssdf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Options {
  key: Uuid,
  format: Format,
  #[serde(default)]
  include_workshop_tags: bool,
}

#[derive(Serialize)]
pub(super) struct Ticket {
  id: Uuid,
  filename: String,
  pages: usize,
  tags: usize,
  images: usize,
  warnings: Vec<String>,
}

pub(super) async fn fetch(
  owner: Owner,
  State(state): State<Arc<Service>>,
  Path(id): Path<Uuid>,
  method: Method,
) -> Result<Response> {
  let (disposition, size, file) = state.sessions.download(
    owner.key,
    id,
    method == Method::HEAD,
  )?;
  let body = match file {
    Some(file) => {
      observe::success(
        Operation::DocumentExport,
        Stage::Commit,
      );
      stream_download(file, size)
    }
    None => {
      observe::resource(
        Operation::DocumentRead,
        Stage::Lookup,
        Level::Debug,
        Outcome::Success,
        None,
      );
      Body::empty()
    }
  };
  Ok(
    (
      [
        (
          header::CONTENT_TYPE,
          "application/octet-stream".to_owned(),
        ),
        (header::CONTENT_DISPOSITION, disposition),
        (header::CONTENT_LENGTH, size.to_string()),
      ],
      body,
    )
      .into_response(),
  )
}

struct DownloadBody {
  context: Option<LogContext>,
  remaining: u64,
}

impl DownloadBody {
  fn finish(&mut self, outcome: Outcome, code: Option<Code>) {
    let Some(ctx) = self.context.take() else {
      return;
    };
    let level = if code.is_some() {
      Level::Warn
    } else {
      Level::Debug
    };
    let mut event = ctx
      .event(Event::ResourceOperation, level)
      .operation(Operation::DocumentExport)
      .stage(Stage::Body)
      .outcome(outcome);
    if let Some(code) = code {
      event = event.code(code);
    }
    let _ = event.emit();
  }
}

impl Drop for DownloadBody {
  fn drop(&mut self) {
    if self.remaining == 0 {
      self.finish(Outcome::Success, None);
    } else {
      self
        .finish(Outcome::Unknown, Some(Code::BodyInterrupted));
    }
  }
}

fn stream_download(file: File, size: u64) -> Body {
  let mut reader =
    ReaderStream::new(tokio::fs::File::from_std(file));
  let mut body = DownloadBody {
    context: LogContext::current(),
    remaining: size,
  };
  Body::from_stream(poll_fn(move |cx| {
    let poll = reader.poll_next_unpin(cx);
    match &poll {
      Poll::Ready(Some(Ok(bytes))) => {
        let Some(left) =
          body.remaining.checked_sub(bytes.len() as u64)
        else {
          body.finish(
            Outcome::Failure,
            Some(Code::InvalidResponse),
          );
          return poll;
        };
        body.remaining = left;
      }
      Poll::Ready(Some(Err(_))) => {
        body.finish(Outcome::Failure, Some(Code::StorageFailed))
      }
      Poll::Ready(None) if body.remaining == 0 => {
        body.finish(Outcome::Success, None)
      }
      Poll::Ready(None) => body
        .finish(Outcome::Failure, Some(Code::InvalidResponse)),
      Poll::Pending => {}
    }
    poll
  }))
}

// Format-specific choices stay here. Collection, checking the saved
// revisions and serving an attachment are shared by all download formats.
impl Format {
  fn extension(&self, kind: Kind) -> &'static str {
    match self {
      Self::Ssdf => match kind {
        Kind::Book => "sarcbook",
        Kind::Page => "sarcpage",
        Kind::Tag => "sarctag",
      },
    }
  }

  fn write(
    &self,
    file: &mut File,
    archive: &Archive,
    limit: usize,
  ) -> Result<()> {
    match self {
      Self::Ssdf => {
        codec::write(file, archive, limit).map_err(|e| {
          if e.is::<codec::LimitExceeded>() {
            return LARGE;
          }

          observe::resource(
            Operation::DocumentTransfer,
            Stage::Write,
            Level::Error,
            Outcome::Failure,
            Some(Code::StorageFailed),
          );
          INVALID
        })
      }
    }
  }
}

fn file_name(
  entry: &Entry,
  format: &Format,
) -> (String, String) {
  let ext = format.extension(entry.kind);
  let mut stem = String::new();
  for c in entry.title.chars() {
    if stem.len() + c.len_utf8() > 180 {
      break;
    }
    if !c.is_control() && !"/\\:\"*?<>|".contains(c) {
      stem.push(c);
    }
  }
  let name = stem.trim_matches([' ', '.']);
  let filename = format!(
    "{}.{}",
    if name.is_empty() { "SousARC" } else { name },
    ext
  );
  let mut disposition = format!(
    "attachment; filename=\"SousARC.{ext}\"; filename*=UTF-8''"
  );
  for b in filename.as_bytes() {
    if b.is_ascii_alphanumeric() || b"-._".contains(b) {
      disposition.push(*b as char);
    } else {
      write!(&mut disposition, "%{b:02X}").unwrap();
    }
  }
  (filename, disposition)
}

pub(super) async fn prepare(
  owner: Owner,
  State(state): State<Arc<Service>>,
  Json(options): Json<Options>,
) -> Result<Json<Ticket>> {
  let _job = state.jobs.try_acquire().map_err(|_| BUSY)?;
  let generation =
    Generations::load(&state.store, owner.key).await?;
  let mut batch = checked_batch(owner.key, &generation);
  let (archive, warnings) =
    collect(&state, &owner, &options, &mut batch).await?;
  let (filename, disposition) =
    file_name(&archive.entries[0].entry, &options.format);
  let (pages, tags, images) = counts(&archive);
  let limit = state.max_bytes;
  let download = blocking(move || {
    let mut file =
      tempfile::tempfile().context("create download")?;
    options.format.write(&mut file, &archive, limit)?;
    file.rewind().context("rewind download")?;
    let size = file.metadata().context("download size")?.len();
    Ok(sessions::Download {
      file,
      disposition,
      size,
    })
  })
  .await?;
  let id = state.sessions.put_download(owner.key, download)?;
  let saved = state.store.commit(batch).await;
  if !matches!(saved, Ok(true)) {
    state.sessions.remove(owner.key, id);
    saved?;
    return Err(STALE);
  }
  observe::success(Operation::DocumentTransfer, Stage::Prepare);
  Ok(Json(Ticket {
    id,
    filename,
    pages,
    tags,
    images,
    warnings,
  }))
}

pub(super) fn counts(
  archive: &Archive,
) -> (usize, usize, usize) {
  let count = |kind| {
    archive
      .entries
      .iter()
      .filter(|e| e.entry.kind == kind)
      .count()
  };
  (
    count(Kind::Page),
    count(Kind::Tag),
    archive.images.len(),
  )
}

// Only links that resolve to a unique visible document on this server can
// expand the tag selection. Never request an authored URL over the network.
pub(super) fn reader_links(
  content: &Content,
  owner: &Owner,
  catalog: &Catalog,
  public_base: &str,
) -> BTreeMap<String, Uuid> {
  let mut links = BTreeMap::new();
  let mut visit = |href: &str| {
    if let Some(address) = https_read_path(href, public_base)
      && let Some((id, _)) =
        catalog.at_address(&owner.id, &address)
    {
      links.insert(href.to_owned(), id);
    }
  };
  if let Some(body) = &content.body {
    sousarc_ssdf::visit_body_link_hrefs(body, |href, _| {
      visit(href)
    });
    for link in body.explicit_links() {
      visit(&link.href);
    }
  }
  if let Some(source) = &content.overview_markdown {
    sousarc_ssdf::visit_overview_link_hrefs(source, visit);
  }
  links
}

pub(super) fn canonicalize(
  content: &mut Content,
  urls: &BTreeMap<String, Uuid>,
) -> Result<()> {
  if urls.is_empty() {
    return Ok(());
  }
  let empty = BTreeMap::new();
  if let Some(body) = &mut content.body {
    body.remap_references(&empty, &empty, urls)?;
  }
  if let Some(source) = &mut content.overview_markdown {
    *source =
      sousarc_ssdf::redirect_overview(source, &empty, urls);
  }
  Ok(())
}

async fn collect(
  state: &Service,
  owner: &Owner,
  options: &Options,
  batch: &mut Batch,
) -> Result<(Archive, Vec<String>)> {
  let catalog = Catalog::load(&state.store, owner.key).await?;
  let root = options.key;
  let top = &catalog.entry(root).ok_or(MISSING)?.entry;
  let book = catalog.containing_book(root, top);
  let mut order = catalog.subtree(root, false);
  if order.len() > MAX_ENTRIES {
    return Err(LARGE);
  }
  let mut selected: BTreeSet<_> =
    order.iter().copied().collect();
  let mut assignments = BTreeMap::<Uuid, Vec<Uuid>>::new();
  let mut tags = BTreeSet::new();
  let mut omitted = BTreeSet::new();
  let mut contents = BTreeMap::new();
  let mut assets = BTreeSet::new();
  let mut total = 0usize;
  // Read each assignment once. Reverse lookup through assigned_tags for
  // every page would issue one database request per page per visible tag.
  if top.kind != Kind::Tag {
    let prefix =
      Namespace::Owner(owner.key).assignment_prefix();
    for (path, _) in state.store.scan(&prefix).await? {
      let Some((tag, target)) = path
        .strip_prefix(&prefix)
        .and_then(|s| s.split_once('/'))
      else {
        continue;
      };
      let (Some(tag), Some(target)) =
        (parse_key(tag), parse_key(target))
      else {
        continue;
      };
      if !selected.contains(&target) {
        continue;
      }
      let (Some(t), Some(d)) =
        (catalog.entry(tag), catalog.entry(target))
      else {
        continue;
      };
      if t.entry.kind != Kind::Tag
        || !catalog.can_assign(&t.entry, &d.entry)
      {
        continue;
      }
      if t.entry.scope == Some(Scope::Workshop)
        && !options.include_workshop_tags
      {
        omitted.insert(tag);
        continue;
      }
      assignments.entry(target).or_default().push(tag);
      tags.insert(tag);
    }
  }
  // First gather the selected subtree. Dependencies never recursively
  // pull unrelated documents into a portable file.
  let mut urls = BTreeMap::new();
  let subtree_len = order.len();
  for pass in 0..2 {
    let range = if pass == 0 {
      0..subtree_len
    } else {
      subtree_len..order.len()
    };
    for &id in &order[range] {
      let row = catalog.entry(id).ok_or(MISSING)?;
      let content =
        state.content(owner.key, &catalog, id, row).await?;
      if let Some(body) = &content.body {
        total = total
          .saturating_add(sousarc_ssdf::encode(body)?.len());
        if total > MAX_BYTES {
          return Err(LARGE);
        }
        assets.extend(body.image_keys());
      }
      let readers = reader_links(
        &content,
        owner,
        &catalog,
        &state.public_base,
      );
      if pass == 0 && top.kind != Kind::Tag {
        for dep in link_keys(&content)
          .into_iter()
          .chain(readers.values().copied())
        {
          let Some(tag) = catalog.entry(dep) else {
            continue;
          };
          if tag.entry.kind != Kind::Tag
            || !Catalog::can_assign_in_book(
              &tag.entry, top, book,
            )
          {
            continue;
          }
          if tag.entry.scope == Some(Scope::Workshop)
            && !options.include_workshop_tags
          {
            omitted.insert(dep);
          } else {
            tags.insert(dep);
          }
        }
      }
      urls.extend(readers);
      contents.insert(id, content);
    }
    if pass == 0 {
      for (id, _) in catalog.visible() {
        if tags.contains(&id) && selected.insert(id) {
          order.push(id);
        }
      }
      if order.len() > MAX_ENTRIES {
        return Err(LARGE);
      }
    }
  }
  urls.retain(|_, id| selected.contains(id));
  if order.len() + assets.len() > MAX_ENTRIES {
    return Err(LARGE);
  }
  let mut images = vec![];
  for id in assets {
    let image = state
      .images
      .archive_asset(owner.key, id, batch)
      .await?
      .ok_or(Error(StatusCode::CONFLICT, "missing_image"))?;
    total = total.saturating_add(image.bytes.len());
    if total > MAX_BYTES {
      return Err(LARGE);
    }
    images.push(image);
  }
  let mut entries = Vec::with_capacity(order.len());
  for id in order {
    let mut entry =
      catalog.entry(id).ok_or(MISSING)?.entry.clone();
    let mut content = contents.remove(&id).ok_or(INVALID)?;
    canonicalize(&mut content, &urls)?;
    let mut history =
      History::load(&state.store, owner.key, id, batch).await?;
    let issued = Uuid::now_v7();
    let mut bases = vec![issued];
    bases.extend(history.received.iter().take(7).copied());
    let (base, content) = blocking(move || {
      Ok((merge::baseline(&content)?, content))
    })
    .await?;
    history.remember(issued, base);
    history.save(batch, owner.key, id)?;
    entry.workshop = None;
    if id == root
      || entry
        .parent
        .as_deref()
        .and_then(parse_key)
        .is_some_and(|p| !selected.contains(&p))
    {
      entry.parent = None;
    }
    entries.push(Item {
      entry,
      lineage: history.lineage,
      bases,
      short_summary: content.short_summary,
      overview_markdown: content.overview_markdown,
      body: content.body,
      tags: assignments.remove(&id).unwrap_or_default(),
    });
  }
  let mut warnings = vec![];
  if !omitted.is_empty() {
    warnings.push(format!(
      "Workshop タグ {} 件を除外しました。",
      omitted.len()
    ));
  }
  Ok((Archive { entries, images }, warnings))
}
