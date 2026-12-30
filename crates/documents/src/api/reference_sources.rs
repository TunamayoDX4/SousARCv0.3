//! Original, keyed SSDF for the browser's reference resolver.
use super::{ApiError, ApiResult, DocumentState, Owner};
use crate::{
  catalog::Catalog,
  external::{
    AuthorityAccess, Generations, canonical_key, stable_read,
    unpack_body,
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
use sousarc_ssdf::resolution;
use std::{collections::HashSet, fmt, io};
use uuid::Uuid;

#[cfg(test)]
mod tests;

const MAX_KEYS: usize = resolution::MAX_DOCUMENTS;
const MAX_REQUEST: usize = 8 * 1024;
const MAX_RESPONSE: usize = resolution::MAX_BYTES;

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
  bytes: Option<usize>,
}

fn budget<'de, D: Deserializer<'de>>(
  input: D,
) -> Result<Option<usize>, D::Error> {
  let n = usize::deserialize(input)?;
  if n > MAX_RESPONSE {
    return Err(D::Error::custom("invalid reference budget"));
  }
  Ok(Some(n))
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
      #[serde(default, deserialize_with = "budget")]
      bytes: Option<usize>,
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
        let Fields { keys, check, bytes } =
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
          bytes,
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

  // Legacy requests cap the entire response. Budget-aware readers charge
  // just the JSON title and body, like Resolver::provide. Allow space for
  // the fixed UUID, version and delimiters of each row.
  let mut remaining = request.bytes;
  let limit =
    remaining.map_or(MAX_RESPONSE, |n| n + 256 * MAX_KEYS);
  let mut out = Output {
    bytes: br#"{"sources":["#.to_vec(),
    limit,
    incomplete: false,
  };
  for (index, &key) in request.keys.iter().enumerate() {
    if index != 0 {
      out.append(b",")?;
    }
    let Some(row) = catalog.entry(key) else {
      out.json(&serde_json::json!({"key": key}))?;
      continue;
    };
    let title = serde_json::to_vec(&row.entry.title)
      .context("encode source title")?;
    if remaining.is_some_and(|left| title.len() > left) {
      out.limited(key)?;
      continue;
    }
    let version = version(key)?;
    let path =
      catalog.body_key(row.namespace(access.owner), key);
    let stored = state.store.get(&path).await?;
    let max = state.max_bytes;
    (out, remaining) =
      crate::observe::spawn_blocking(move || {
        let start = out.bytes.len();
        let available = remaining
          .map_or(limit - start, |left| left - title.len());
        let written = out.source(
          key,
          &version,
          &title,
          stored.as_deref(),
          available,
          max,
        );
        match (written, remaining) {
          (Ok(size), Some(_)) => {
            remaining = Some(available - size)
          }
          (Ok(_), None) => {}
          (
            Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE)),
            Some(_),
          ) => {
            out.bytes.truncate(start);
            out.limited(key)?;
          }
          (Err(error), _) => return Err(error),
        }
        Ok::<_, ApiError>((out, remaining))
      })
      .await
      .context("encode reference source")??;
  }
  out.append(b"]}")?;
  let mut response =
    ([(header::CONTENT_TYPE, "application/json")], out.bytes)
      .into_response();
  if out.incomplete {
    response
      .extensions_mut()
      .insert(crate::observe::Partial);
  }
  Ok(response)
}

struct Output {
  bytes: Vec<u8>,
  limit: usize,
  incomplete: bool,
}

impl Output {
  fn limited(&mut self, key: Uuid) -> Result<(), ApiError> {
    self.incomplete = true;
    self.json(&serde_json::json!({"key":key,"limited":true}))
  }

  // Stream the body directly into the response so an oversized JSON
  // representation can be discarded without allocating a second one.
  fn source(
    &mut self,
    key: Uuid,
    version: &str,
    title: &[u8],
    stored: Option<&[u8]>,
    available: usize,
    max: usize,
  ) -> Result<usize, ApiError> {
    self.append(br#"{"key":"#)?;
    self.json(&key)?;
    self.append(br#","title":"#)?;
    self.append(title)?;
    self.append(br#","version":"#)?;
    self.json(&version)?;
    self.append(br#","body":"#)?;
    let size = if let Some(stored) = stored {
      let body = unpack_body(stored, max.min(available))?;
      let start = self.bytes.len();
      let limit = self.limit;
      self.limit = limit.min(start + available);
      let result = self.json(&body);
      self.limit = limit;
      result?;
      self.bytes.len() - start
    } else {
      self.append(b"null")?;
      0
    };
    self.append(b"}")?;
    Ok(size)
  }

  fn append(&mut self, bytes: &[u8]) -> Result<(), ApiError> {
    if bytes.len() > self.limit - self.bytes.len() {
      return Err(ApiError(StatusCode::PAYLOAD_TOO_LARGE));
    }
    self.bytes.extend_from_slice(bytes);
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
