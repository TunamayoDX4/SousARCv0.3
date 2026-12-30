use super::{
  Error, Fields, ImageService, Metadata, catalog, now, observe,
  validate,
};
use axum::{
  Extension, Json, Router,
  body::Bytes,
  extract::{
    DefaultBodyLimit, Multipart, Path, Query, State,
    multipart::MultipartError,
  },
  http::{Method, StatusCode, header},
  response::{IntoResponse, Response},
  routing::{get, post},
};
use serde::Deserialize;
use serde_json::json;
use sousarc_logging::{LogContext, Operation, Stage};
use sousarc_model::User;
use sousarc_store::Batch;
use std::{collections::BTreeMap, sync::Arc};
use uuid::Uuid;

use sousarc_config::IMAGE_REQUEST_OVERHEAD as OVERHEAD;
type App = State<Arc<ImageService>>;

pub(super) fn routes(service: Arc<ImageService>) -> Router {
  Router::new()
    .route(
      "/images",
      get(list).merge(post(upload).layer(
        DefaultBodyLimit::max(
          service.config.max_upload_bytes + OVERHEAD,
        ),
      )),
    )
    .route("/images/{key}", get(original))
    .route("/images/{key}/metadata", get(metadata).post(update))
    .route("/images/{key}/delete", post(remove))
    .with_state(service)
}

impl IntoResponse for Error {
  fn into_response(self) -> Response {
    let status = match self {
      Self::Invalid => StatusCode::BAD_REQUEST,
      Self::Image => StatusCode::UNSUPPORTED_MEDIA_TYPE,
      Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
      Self::Quota | Self::Duplicate | Self::Conflict => {
        StatusCode::CONFLICT
      }
      Self::NotFound => StatusCode::NOT_FOUND,
      Self::Internal(_) => StatusCode::SERVICE_UNAVAILABLE,
    };
    (status, Json(json!({"error":self.to_string()})))
      .into_response()
  }
}

fn owner(user: &User) -> Result<Uuid, Error> {
  Uuid::parse_str(&user.key).map_err(|_| Error::Invalid)
}

#[derive(Deserialize)]
struct Filter {
  cursor: Option<Uuid>,
  #[serde(default)]
  q: String,
}

async fn list(
  State(s): App,
  Extension(user): Extension<User>,
  Query(filter): Query<Filter>,
) -> Result<impl IntoResponse, Error> {
  let owner = owner(&user)?;
  let mut entries = Vec::new();
  let search = filter.q.to_lowercase();
  let mut cursor = filter.cursor.map(|id| id.to_string());
  let mut next = None;
  const PAGE: usize = 50;
  'pages: loop {
    let rows = s
      .db
      .scan_before(
        &catalog::items(owner),
        cursor.as_deref(),
        PAGE,
      )
      .await?;
    let count = rows.len();
    for (_, raw) in rows {
      let record: catalog::Record =
        serde_json::from_slice(&raw)?;
      let m = record.metadata;
      cursor = Some(m.key.to_string());
      if m.fields.id.to_lowercase().contains(&search)
        || m
          .fields
          .display_name
          .to_lowercase()
          .contains(&search)
      {
        entries.push(m);
        if entries.len() == PAGE {
          next = cursor;
          break 'pages;
        }
      }
    }
    if count < PAGE {
      break;
    }
  }
  let usage = s.usage(owner, &mut Batch::default()).await?;
  observe::resource(
    Operation::ImageFetch,
    Stage::Lookup,
    sousarc_logging::Level::Debug,
    sousarc_logging::Outcome::Success,
    None,
  );
  Ok(Json(json!({
    "images":entries, "used_bytes":usage.used, "reserved_bytes":usage.reserved,
    "quota_bytes":s.quota(owner),"max_upload_bytes":s.config.max_upload_bytes,
    "next_cursor":next,
  })))
}

async fn original(
  State(s): App,
  Extension(user): Extension<User>,
  Path(key): Path<Uuid>,
  method: Method,
) -> Result<Response, Error> {
  let owner = owner(&user)?;
  let record =
    s.read(owner, key).await.inspect_err(|error| {
      observe::rejected(
        Operation::ImageFetch,
        Stage::Lookup,
        error,
      )
    })?;
  let body = s
    .backend(&record.storage)?
    .get(
      owner,
      key,
      Some(record.metadata.size_bytes),
      method == Method::HEAD,
    )
    .await?;
  Ok(
    (
      [
        (header::CONTENT_TYPE, record.metadata.media_type),
        (
          header::CONTENT_LENGTH,
          record.metadata.size_bytes.to_string(),
        ),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
      ],
      body,
    )
      .into_response(),
  )
}

async fn metadata(
  State(s): App,
  Extension(user): Extension<User>,
  Path(key): Path<Uuid>,
) -> Result<Json<Metadata>, Error> {
  let record =
    s.read(owner(&user)?, key).await.inspect_err(|error| {
      observe::rejected(
        Operation::ImageFetch,
        Stage::Lookup,
        error,
      )
    })?;
  observe::resource(
    Operation::ImageFetch,
    Stage::Lookup,
    sousarc_logging::Level::Debug,
    sousarc_logging::Outcome::Success,
    None,
  );
  Ok(Json(record.metadata))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
  revision: Uuid,
  id: String,
  display_name: String,
  description: String,
}

async fn update(
  State(s): App,
  Extension(user): Extension<User>,
  Path(key): Path<Uuid>,
  Json(data): Json<Edit>,
) -> Result<Json<Metadata>, Error> {
  let result = update_metadata(&s, &user, key, data).await;
  result.inspect_err(|error| {
    observe::rejected(
      Operation::ImageUpdate,
      Stage::Verify,
      error,
    )
  })
}

async fn update_metadata(
  s: &ImageService,
  user: &User,
  key: Uuid,
  data: Edit,
) -> Result<Json<Metadata>, Error> {
  let fields = Fields {
    id: data.id,
    display_name: data.display_name,
    description: data.description,
  };
  if !fields.valid() {
    return Err(Error::Invalid);
  }
  Ok(Json(
    s.update(owner(user)?, key, data.revision, fields)
      .await?,
  ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Delete {
  revision: Uuid,
}

async fn remove(
  State(s): App,
  Extension(user): Extension<User>,
  Path(key): Path<Uuid>,
  Json(data): Json<Delete>,
) -> Result<StatusCode, Error> {
  let owner = owner(&user)?;
  s.remove(owner, key, data.revision).await.inspect_err(
    |error| {
      observe::rejected(
        Operation::ImageDelete,
        Stage::Verify,
        error,
      )
    },
  )?;
  Ok(StatusCode::NO_CONTENT)
}

impl From<MultipartError> for Error {
  fn from(error: MultipartError) -> Self {
    if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
      Self::TooLarge
    } else {
      Self::Invalid
    }
  }
}

async fn upload(
  State(s): App,
  Extension(user): Extension<User>,
  form: Multipart,
) -> Result<impl IntoResponse, Error> {
  let (owner, request, metadata, bytes, permit) =
    prepare_upload(&s, &user, form).await.inspect_err(
      |error| {
        observe::rejected(
          Operation::ImageWrite,
          Stage::Prepare,
          error,
        )
      },
    )?;
  // Finish a validated upload even if its HTTP response is lost.
  // The same request_id returns the receipt instead of charging twice.
  let result = tokio::spawn(LogContext::bind(async move {
    let _permit = permit;
    s.register(owner, request, metadata, bytes)
      .await
      .inspect_err(|error| {
        observe::rejected(
          Operation::ImageWrite,
          Stage::Commit,
          error,
        )
      })
  }))
  .await
  .map_err(anyhow::Error::from)??;
  Ok((StatusCode::CREATED, Json(result)))
}

async fn prepare_upload(
  s: &ImageService,
  user: &User,
  mut form: Multipart,
) -> Result<
  (
    Uuid,
    Uuid,
    Metadata,
    Bytes,
    tokio::sync::OwnedSemaphorePermit,
  ),
  Error,
> {
  let owner = owner(user)?;
  let permit = s
    .processing
    .clone()
    .acquire_owned()
    .await
    .map_err(anyhow::Error::from)?;
  let mut file = None;
  let mut fields = BTreeMap::new();
  while let Some(mut part) = form.next_field().await? {
    let name = part.name().ok_or(Error::Invalid)?.to_owned();
    let limit = match name.as_str() {
      "file" if file.is_none() => s.config.max_upload_bytes,
      "request_id" | "id" | "display_name" | "description"
        if !fields.contains_key(&name) =>
      {
        16 * 1024
      }
      _ => return Err(Error::Invalid),
    };
    let mut value = Vec::new();
    while let Some(chunk) = part.chunk().await? {
      if chunk.len() > limit - value.len() {
        return Err(Error::TooLarge);
      }
      value.extend_from_slice(&chunk);
    }
    if name == "file" {
      let mime =
        part.content_type().ok_or(Error::Image)?.to_owned();
      file = Some((mime, Bytes::from(value)));
    } else {
      fields.insert(
        name,
        String::from_utf8(value).map_err(|_| Error::Invalid)?,
      );
    }
  }
  let (media_type, bytes) = file.ok_or(Error::Invalid)?;
  let request = fields
    .get("request_id")
    .ok_or(Error::Invalid)?
    .parse()
    .map_err(|_| Error::Invalid)?;
  let fields = Fields {
    id: fields.remove("id").ok_or(Error::Invalid)?,
    display_name: fields
      .remove("display_name")
      .ok_or(Error::Invalid)?,
    description: fields
      .remove("description")
      .ok_or(Error::Invalid)?,
  };
  if !fields.valid() {
    return Err(Error::Invalid);
  }
  let size_bytes = bytes.len() as u64;
  // A disconnect cannot release the decoder permit while blocking work continues.
  let (bytes, media_type, width, height, permit) =
    crate::observe::spawn_blocking(move || {
      let (width, height) =
        validate::validate(&bytes, &media_type)
          .map_err(|_| Error::Image)?;
      observe::resource(
        Operation::ImageWrite,
        Stage::Verify,
        sousarc_logging::Level::Debug,
        sousarc_logging::Outcome::Success,
        None,
      );
      Ok::<_, Error>((bytes, media_type, width, height, permit))
    })
    .await
    .map_err(anyhow::Error::from)??;
  let metadata = Metadata {
    key: Uuid::now_v7(),
    fields,
    media_type,
    size_bytes,
    width,
    height,
    created_at: now(),
    revision: Uuid::now_v7(),
  };
  Ok((owner, request, metadata, bytes, permit))
}
