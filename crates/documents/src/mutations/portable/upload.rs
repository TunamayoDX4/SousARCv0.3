use super::*;
use http_body_util::BodyExt;
use std::io::{Read, Seek};
use tokio::io::AsyncWriteExt;

#[derive(Serialize)]
pub(super) struct Received {
  id: Uuid,
  root: Entry,
  pages: usize,
  tags: usize,
  images: usize,
  workshop_tags: usize,
  warnings: Vec<String>,
}

pub(super) async fn read(
  state: &Service,
  file: sessions::UploadFile,
) -> Result<Archive> {
  let (document, image) =
    (state.max_bytes, state.images.max_image_bytes());
  blocking(move || {
    let mut file = file.lock().map_err(|_| INVALID)?;
    file.rewind().context("rewind upload")?;
    let mut prefix = [0u8; 2];
    file.read_exact(&mut prefix).map_err(|_| INVALID)?;
    if &prefix == b"PK" {
      return Err(LEGACY);
    }
    codec::read(&mut file, document, image).map_err(|e| {
      if e.is::<codec::LimitExceeded>() {
        LARGE
      } else {
        observe::resource(
          Operation::DocumentTransfer,
          Stage::Decode,
          Level::Debug,
          Outcome::Denied,
          Some(Code::InvalidResponse),
        );
        INVALID
      }
    })
  })
  .await
}

pub(super) async fn receive(
  owner: Owner,
  State(state): State<Arc<Service>>,
  request: Request,
) -> Result<Json<Received>> {
  if request
    .headers()
    .get(header::CONTENT_TYPE)
    .is_none_or(|h| h != "application/octet-stream")
  {
    return Err(Error(
      StatusCode::UNSUPPORTED_MEDIA_TYPE,
      "expected_binary",
    ));
  }
  let _job = state.jobs.try_acquire().map_err(|_| BUSY)?;
  let mut file = tokio::fs::File::from_std(
    tempfile::tempfile().context("create upload")?,
  );
  let mut body = request.into_body();
  let mut remaining = MAX_BYTES;
  while let Some(frame) = body.frame().await {
    if let Ok(bytes) = frame.map_err(|_| INVALID)?.into_data() {
      remaining =
        remaining.checked_sub(bytes.len()).ok_or(LARGE)?;
      file
        .write_all(&bytes)
        .await
        .context("save document upload")?;
    }
  }
  file.flush().await.context("flush document upload")?;
  let file =
    Arc::new(std::sync::Mutex::new(file.into_std().await));
  let archive = read(&state, file.clone()).await?;
  let (pages, tags, images) = download::counts(&archive);
  let workshop_tags = archive
    .entries
    .iter()
    .skip(1)
    .filter(|e| e.entry.scope == Some(Scope::Workshop))
    .count();
  let root = archive.entries[0].entry.clone();
  let id = state.sessions.put_upload(owner.key, file)?;
  observe::success(
    Operation::DocumentTransfer,
    Stage::Accepted,
  );
  Ok(Json(Received {
    id,
    root,
    pages,
    tags,
    images,
    workshop_tags,
    warnings: vec![],
  }))
}

pub(super) async fn cancel(
  owner: Owner,
  State(state): State<Arc<Service>>,
  Path(id): Path<Uuid>,
) -> Result<StatusCode> {
  let handle = state.sessions.upload(owner.key, id)?;
  let mut slot = handle.lock().await;
  slot.closed = true;
  slot.plan = None;
  if state.sessions.remove(owner.key, id) {
    observe::success(
      Operation::DocumentTransfer,
      Stage::Cancelled,
    );
  } else {
    observe::success(
      Operation::DocumentTransfer,
      Stage::Unchanged,
    );
  }
  Ok(StatusCode::NO_CONTENT)
}
