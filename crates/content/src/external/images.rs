//! Public image identifiers identify an insertion in a specific document
//! revision. The mTLS authority resolves it to an owner-local catalog record.
#[cfg(test)]
mod tests;

use super::*;
use axum::{body::Bytes, http::header};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use sousarc_model::external::images::{
  IMAGE_NODE_BATCH, ImageNodes, ImageQuery, ImageVariant,
  VISION_MAX_BYTES, valid_revision,
};
use std::collections::HashSet;

fn key(s: &str) -> bool {
  s.len() == 11 && URL_SAFE_NO_PAD.decode(s).is_ok()
}

fn resource_uri(
  h: &str,
  r: &str,
  n: &str,
  v: ImageVariant,
) -> String {
  format!(
    "sousarc://documents/{h}/revisions/{r}/images/{n}/{}",
    v.as_str()
  )
}

// Parse the literal path. URL normalization would accept aliases such as
// dot segments, percent escapes or extra components.
fn resource_parts(
  uri: &str,
) -> Result<(&str, &str, &str, ImageVariant)> {
  let mut parts = uri
    .strip_prefix("sousarc://documents/")
    .ok_or_else(Failure::invalid)?
    .split('/');
  let handle = parts.next().ok_or_else(Failure::invalid)?;
  if parts.next() != Some("revisions") {
    return Err(Failure::invalid());
  }
  let revision = parts.next().ok_or_else(Failure::invalid)?;
  if parts.next() != Some("images") {
    return Err(Failure::invalid());
  }
  let node = parts.next().ok_or_else(Failure::invalid)?;
  let variant = match parts.next() {
    Some("vision") => ImageVariant::Vision,
    Some("stored") => ImageVariant::Stored,
    _ => return Err(Failure::invalid()),
  };
  if parts.next().is_some()
    || !key(handle)
    || !key(node)
    || !valid_revision(revision)
  {
    return Err(Failure::invalid());
  }
  Ok((handle, revision, node, variant))
}

fn image_path(
  doc: &str,
  revision: &str,
  node: &str,
  variant: ImageVariant,
) -> String {
  format!(
    "/documents/{doc}/images/{node}?revision={revision}&variant={}",
    variant.as_str()
  )
}

impl Call {
  fn permits_images(&self) -> bool {
    self.principal.read
      && self.principal.images
      && matches!(self.channel, "rest" | "mcp")
  }

  pub(super) fn image_uri(
    &self,
    handle: &str,
    revision: &str,
    node: &str,
    variant: ImageVariant,
  ) -> String {
    if self.channel == "mcp" {
      resource_uri(handle, revision, node, variant)
    } else {
      format!(
        "{}/api/v1/external{}",
        self.up.public_path,
        image_path(handle, revision, node, variant)
      )
    }
  }

  /// Probe only selected insertion points, without caching availability or
  /// loading originals. The authority checks the grant on each batch.
  pub(super) async fn available_images<'a>(
    &self,
    document: Uuid,
    revision: &str,
    mut nodes: impl Iterator<Item = &'a str> + Send,
  ) -> Result<HashSet<String>> {
    let mut available = HashSet::new();
    if !self.permits_images() {
      return Ok(available);
    }
    if !valid_revision(revision) {
      return Err(Failure::upstream());
    }
    let path = format!("/documents/{document}/image-links");
    loop {
      let batch = ImageNodes {
        revision: revision.to_owned(),
        nodes: nodes
          .by_ref()
          .take(IMAGE_NODE_BATCH)
          .map(str::to_owned)
          .collect(),
      };
      if batch.nodes.is_empty() {
        break;
      }
      let (_, bytes) = self
        .request(
          Method::QUERY,
          &path,
          Some(encode(&batch)?),
          SMALL,
        )
        .await?;
      let reply: ImageNodes = decode(&bytes)?;
      let requested: HashSet<_> =
        batch.nodes.into_iter().collect();
      if reply.revision != revision
        || reply.nodes.len() > requested.len()
      {
        return Err(Failure::upstream());
      }
      for node in reply.nodes {
        if !key(&node)
          || !requested.contains(&node)
          || !available.insert(node)
        {
          return Err(Failure::upstream());
        }
      }
    }
    Ok(available)
  }

  async fn read_image(
    &self,
    h: &str,
    revision: &str,
    node: &str,
    variant: ImageVariant,
  ) -> Result<(&'static str, Bytes)> {
    if !self.permits_images() {
      return Err(Failure::missing().permission());
    }
    if !key(node) {
      return Err(Failure::missing());
    }
    if !valid_revision(revision) {
      return Err(Failure::invalid());
    }
    let handle = self.lookup(h).await?;
    let path = image_path(
      &handle.key.to_string(),
      revision,
      node,
      variant,
    );
    let mut reply = self.image_request(&path).await?;
    if reply.response.status() != StatusCode::OK {
      // Use the same bounded error decoding and bearer challenge as JSON reads.
      authority::receive(reply, 0).await?;
      return Err(Failure::upstream());
    }
    let mime_type = match reply
      .response
      .headers()
      .get(header::CONTENT_TYPE)
      .and_then(|v| v.to_str().ok())
    {
      Some("image/png") => "image/png",
      Some("image/jpeg") => "image/jpeg",
      Some("image/gif") if variant == ImageVariant::Stored => {
        "image/gif"
      }
      Some("image/webp") if variant == ImageVariant::Stored => {
        "image/webp"
      }
      _ => {
        reply.reject(
          sousarc_logging::Stage::Headers,
          sousarc_logging::Code::InvalidResponse,
        );
        return Err(Failure::malformed(
          sousarc_logging::Stage::Headers,
        ));
      }
    };
    let Some(length) =
      reply.response.content_length().filter(|n| *n > 0)
    else {
      reply.reject(
        sousarc_logging::Stage::Headers,
        sousarc_logging::Code::InvalidResponse,
      );
      return Err(Failure::malformed(
        sousarc_logging::Stage::Headers,
      ));
    };
    let limit = if variant == ImageVariant::Vision {
      VISION_MAX_BYTES
    } else {
      self.up.image_request_limit
    };
    // At this size the Base64 alone would fill the entire RPC response.
    // The final JSON including the request id is checked by the transport.
    if self.channel == "mcp"
      && length
        >= (sousarc_mcp::MAX_SEARCH_RESPONSE_BYTES / 4 * 3)
          as u64
    {
      reply.reject(
        sousarc_logging::Stage::Headers,
        sousarc_logging::Code::UpstreamLimit,
      );
      return Err(Failure::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "response_too_large",
      ));
    }
    let (_, bytes) = authority::receive(reply, limit).await?;
    if length != bytes.len() as u64 {
      return Err(Failure::malformed(
        sousarc_logging::Stage::Verify,
      ));
    }
    self
      .refresh(&handle)
      .await?
      .ok_or_else(Failure::missing)?;
    Ok((mime_type, bytes))
  }
}

pub(super) async fn get(
  call: Call,
  Param((handle, node)): Param<(String, String)>,
  uri: Uri,
) -> Result<Response> {
  let Query(query) = Query::<ImageQuery>::try_from_uri(&uri)
    .map_err(|_| Failure::invalid())?;
  let (mime, data) = call
    .read_image(&handle, &query.revision, &node, query.variant)
    .await?;
  Ok(
    (
      [
        (header::CONTENT_TYPE, mime),
        (header::CACHE_CONTROL, "no-store"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
      ],
      data,
    )
      .into_response(),
  )
}

pub(crate) struct McpImage {
  pub uri: String,
  pub variant: ImageVariant,
  pub mime_type: &'static str,
  pub bytes: Bytes,
}

impl McpGrant {
  pub(crate) fn images(&self) -> bool {
    self.0.permits_images()
  }

  /// A resource read follows its exact URI. A tool may select a variant
  /// explicitly, so always return the URI for the representation delivered.
  pub(crate) async fn image(
    &self,
    uri: &str,
    variant: Option<ImageVariant>,
  ) -> Result<McpImage> {
    let (h, r, n, selected) = resource_parts(uri)?;
    let variant = variant.unwrap_or(selected);
    let (mime_type, bytes) =
      self.0.read_image(h, r, n, variant).await?;
    Ok(McpImage {
      uri: resource_uri(h, r, n, variant),
      variant,
      mime_type,
      bytes,
    })
  }
}
