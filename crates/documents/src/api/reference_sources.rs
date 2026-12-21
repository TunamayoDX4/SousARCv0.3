//! Original, keyed SSDF for the browser's reference resolver.
use super::{ApiError, ApiResult, DocumentState, Owner};
use crate::{
  catalog::Catalog,
  external::{
    AuthorityAccess, Generations, canonical_key, stable_read,
  },
};
use anyhow::Context;
use axum::{
  Json, Router,
  extract::{
    DefaultBodyLimit, State, rejection::JsonRejection,
  },
  http::{StatusCode, header},
  response::IntoResponse,
};
use serde::{
  Deserialize, Deserializer, Serialize,
  de::{
    Error, MapAccess, Visitor, value::MapAccessDeserializer,
  },
};
use sha2::{Digest, Sha256};
use sousarc_ssdf::Document;
use std::{collections::HashSet, fmt, io};
use uuid::Uuid;

#[cfg(test)]
mod tests;

const MAX_KEYS: usize = 32;
const MAX_REQUEST: usize = 8 * 1024;
const MAX_RESPONSE: usize = 16 * 1024 * 1024;

pub(super) fn routes() -> Router<DocumentState> {
  Router::new().route(
    "/reference-sources",
    sousarc_transport::query::json_query(query)
      .layer(DefaultBodyLimit::max(MAX_REQUEST)),
  )
}

struct Request {
  keys: Vec<Uuid>,
  check: Vec<(Uuid, String)>,
}

impl<'de> Deserialize<'de> for Request {
  fn deserialize<D: Deserializer<'de>>(
    input: D,
  ) -> Result<Self, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Fields {
      keys: Vec<String>,
      #[serde(default, deserialize_with = "checks")]
      check: Vec<(String, String)>,
    }

    // Require a named JSON object, excluding positional struct arrays.
    struct Object;
    impl<'de> Visitor<'de> for Object {
      type Value = Request;

      fn expecting(
        &self,
        f: &mut fmt::Formatter,
      ) -> fmt::Result {
        f.write_str("reference request object")
      }

      fn visit_map<M: MapAccess<'de>>(
        self,
        map: M,
      ) -> Result<Request, M::Error> {
        let Fields { keys, check } =
          Fields::deserialize(MapAccessDeserializer::new(map))?;
        if keys.len() + check.len() > MAX_KEYS {
          return Err(M::Error::custom("too many references"));
        }
        let mut seen = HashSet::new();
        let mut parse = |text: String| {
          canonical_key(&text)
            .filter(|key| seen.insert(*key))
            .ok_or_else(|| {
              M::Error::custom("invalid or duplicate key")
            })
        };
        Ok(Request {
          keys: keys
            .into_iter()
            .map(&mut parse)
            .collect::<Result<_, _>>()?,
          check: check
            .into_iter()
            .map(|(key, version)| Ok((parse(key)?, version)))
            .collect::<Result<_, M::Error>>()?,
        })
      }
    }
    input.deserialize_map(Object)
  }
}

// Preserve repeated properties for the single duplicate check across both lists.
fn checks<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Vec<(String, String)>, D::Error> {
  struct Checks;
  impl<'de> Visitor<'de> for Checks {
    type Value = Vec<(String, String)>;

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
      f.write_str("document versions object")
    }

    fn visit_map<M: MapAccess<'de>>(
      self,
      mut map: M,
    ) -> Result<Self::Value, M::Error> {
      let mut checks = Vec::new();
      while let Some(pair) = map.next_entry()? {
        checks.push(pair);
      }
      Ok(checks)
    }
  }
  input.deserialize_map(Checks)
}

async fn query(
  owner: Owner,
  access: AuthorityAccess,
  State(state): State<DocumentState>,
  request: Result<Json<Request>, JsonRejection>,
) -> ApiResult {
  let session = &access.grant;
  if !session.read
    || session.target.is_some()
    || session.checks.is_empty()
    || access.owner != owner.key
    || session.user.id != owner.id
  {
    return Err(ApiError(StatusCode::FORBIDDEN));
  }
  let Json(request) =
    request.map_err(|error| match error.status() {
      status @ (StatusCode::PAYLOAD_TOO_LARGE
      | StatusCode::UNSUPPORTED_MEDIA_TYPE) => ApiError(status),
      _ => ApiError(StatusCode::BAD_REQUEST),
    })?;
  let state = &state;
  let request = &request;
  let access = &access;
  stable_read(
    state,
    owner.key,
    Some(session),
    |catalog, generations| async move {
      read(state, access, &catalog, generations, request).await
    },
  )
  .await
}

async fn read(
  state: &DocumentState,
  access: &AuthorityAccess,
  catalog: &Catalog,
  generations: Generations,
  request: &Request,
) -> ApiResult {
  // The same namespace generations cover body writes, renames, movements
  // and visibility changes. A version never substitutes for catalog.entry.
  let version = |key| -> anyhow::Result<String> {
    let mut hash = Sha256::new();
    hash.update(b"sousarc-reference-source-v1");
    hash.update(serde_json::to_vec(&(
      access.owner,
      &access.grant.grant_id,
      key,
      catalog.version(key).revision,
      &generations.owner,
      &generations.global,
      state.max_bytes,
    ))?);
    Ok(format!("{:x}", hash.finalize()))
  };
  for &(key, ref expected) in &request.check {
    if catalog.entry(key).is_none()
      || version(key)? != *expected
    {
      return Err(ApiError(StatusCode::CONFLICT));
    }
  }

  // Encode one document at a time, including the envelope in the limit.
  let mut out = Output(br#"{"sources":["#.to_vec());
  for (index, &key) in request.keys.iter().enumerate() {
    if index != 0 {
      out.append(b",")?;
    }
    let Some(row) = catalog.entry(key) else {
      out.json(&serde_json::json!({"key": key}))?;
      continue;
    };
    let path =
      catalog.body_key(row.namespace(access.owner), key);
    let stored = state.store.get(&path).await?;
    let title = row.entry.title.clone();
    let version = version(key)?;
    let limit = state.max_bytes.min(MAX_RESPONSE - out.0.len());
    out = tokio::task::spawn_blocking(move || {
      let body = stored
        .as_deref()
        .map(|bytes| unpack(bytes, limit))
        .transpose()?;
      out.json(&Source {
        key,
        title,
        version,
        body,
      })?;
      Ok::<_, ApiError>(out)
    })
    .await
    .context("encode reference source")??;
  }
  out.append(b"]}")?;
  Ok(
    ([(header::CONTENT_TYPE, "application/json")], out.0)
      .into_response(),
  )
}

fn unpack(
  bytes: &[u8],
  limit: usize,
) -> Result<Document, ApiError> {
  // Bound compressed input too, allowing for Zstd frame overhead.
  if bytes.len() > limit + limit / 128 + 256 {
    return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
  }
  sousarc_ssdf::unpack(bytes, limit).map_err(|error| {
    if error.to_string() == "SSDF expanded byte limit exceeded"
    {
      ApiError(StatusCode::PAYLOAD_TOO_LARGE)
    } else {
      error.into()
    }
  })
}

#[derive(Serialize)]
struct Source {
  key: Uuid,
  title: String,
  version: String,
  body: Option<Document>,
}

struct Output(Vec<u8>);

impl Output {
  fn append(&mut self, bytes: &[u8]) -> Result<(), ApiError> {
    if bytes.len() > MAX_RESPONSE - self.0.len() {
      return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
    }
    self.0.extend_from_slice(bytes);
    Ok(())
  }

  fn json(
    &mut self,
    value: &impl Serialize,
  ) -> Result<(), ApiError> {
    serde_json::to_writer(self, value).map_err(|error| {
      if error.is_io() {
        ApiError(StatusCode::PAYLOAD_TOO_LARGE)
      } else {
        anyhow::Error::from(error).into()
      }
    })
  }
}

impl io::Write for Output {
  fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
    self.append(bytes).map_err(|_| {
      io::Error::other("reference response too large")
    })?;
    Ok(bytes.len())
  }

  fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }
}
