//! Shared annotated projection for REST and document MCP. The SSDF renderer
//! selects visible content, while the authority decides which links can be used.
use super::*;
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::Serialize;
use sousarc_model::external::images::{
  ImageVariant, valid_revision,
};
use ssdf::{AnnotatedOptions, Selection};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Images {
  None,
  #[default]
  Metadata,
  Links,
}

struct Parameters<'a> {
  format: Option<&'a str>,
  expand_collapses: Option<bool>,
  images: Option<Images>,
  expected_revision: Option<&'a str>,
}

fn parameters(
  projection: &Projection,
) -> Option<Parameters<'_>> {
  Some(match projection {
    Projection::Section(q) => Parameters {
      format: q.format.as_deref(),
      expand_collapses: q.expand_collapses,
      images: q.images,
      expected_revision: q.expected_revision.as_deref(),
    },
    Projection::Export(q) => Parameters {
      format: q.format.as_deref(),
      expand_collapses: q.expand_collapses,
      images: q.images,
      expected_revision: q.expected_revision.as_deref(),
    },
    _ => return None,
  })
}

/// Validate arguments before reading the document, including the distinction
/// between omitted annotation options and explicitly supplied default values.
pub(super) fn validate(
  projection: &Projection,
  allow_focus: bool,
) -> Result<bool> {
  let Some(p) = parameters(projection) else {
    return Ok(false);
  };
  if p.format != Some("annotated") {
    if p.expand_collapses.is_some()
      || p.images.is_some()
      || p.expected_revision.is_some()
    {
      return Err(Failure::invalid());
    }
    return Ok(false);
  }
  if p.expected_revision.is_some_and(|r| !valid_revision(r)) {
    return Err(Failure::invalid());
  }
  let valid = match projection {
    Projection::Export(q) => match (
      q.part.as_deref().unwrap_or("document"),
      q.node.as_deref(),
    ) {
      ("document", None) => true,
      ("node", Some(node)) => {
        node.len() == 11 && URL_SAFE_NO_PAD.decode(node).is_ok()
      }
      _ => false,
    },
    Projection::Section(q) => {
      match (q.heading_id, q.heading.as_deref(), q.occurrence) {
        (Some(_), None, None) => true,
        (None, Some(heading), _) => {
          !heading.trim().is_empty()
            && !heading.chars().any(char::is_control)
        }
        (None, None, None) => allow_focus,
        _ => false,
      }
    }
    _ => false,
  };
  if !valid {
    return Err(Failure::invalid());
  }
  Ok(true)
}

fn selection(
  projection: &Projection,
  key: Uuid,
) -> Result<Selection<'_>> {
  match projection {
    Projection::Export(q) => Ok(match q.node.as_deref() {
      Some(node) => Selection::Node(node),
      None => Selection::Document,
    }),
    Projection::Section(q) => {
      if let Some(heading_id) = q.heading_id {
        Ok(Selection::SectionById {
          document_key: key,
          heading_id,
        })
      } else {
        Ok(Selection::Section {
          heading: q
            .heading
            .as_deref()
            .ok_or_else(Failure::invalid)?,
          occurrence: q
            .occurrence
            .unwrap_or(std::num::NonZeroUsize::MIN),
        })
      }
    }
    _ => Err(Failure::invalid()),
  }
}

pub(super) async fn project(
  call: &Call,
  handle: &Handle,
  snapshot: Arc<Snapshot>,
  projection: Projection,
) -> Result<Response> {
  let p =
    parameters(&projection).ok_or_else(Failure::invalid)?;
  let revision = snapshot.version.revision.clone();
  if !valid_revision(&revision) {
    return Err(Failure::upstream());
  }
  if p
    .expected_revision
    .is_some_and(|expected| expected != revision)
  {
    return Err(Failure::new(
      StatusCode::CONFLICT,
      "revision_conflict",
    ));
  }
  let images = p.images.unwrap_or_default();
  let options = AnnotatedOptions {
    expand_collapses: p.expand_collapses.unwrap_or_default(),
    include_images: images != Images::None,
  };
  let key = handle.key;
  let view = tokio::task::spawn_blocking(move || {
    ssdf::annotated(
      snapshot.body.as_ref(),
      selection(&projection, key)?,
      options,
    )
    .map_err(Failure::internal)?
    .ok_or_else(Failure::missing)
  })
  .await
  .map_err(|_| Failure::upstream())??;

  let available = if images == Images::Links {
    call
      .available_images(
        handle,
        &revision,
        view.images.iter().map(|i| i.node_handle.as_str()),
      )
      .await?
  } else {
    Default::default()
  };
  let images = view
    .images
    .into_iter()
    .map(|image| {
      let (uri, stored_uri) =
        if available.contains(&image.node_handle) {
          (
            Some(call.image_uri(
              &handle.id,
              &revision,
              &image.node_handle,
              ImageVariant::Vision,
            )),
            Some(call.image_uri(
              &handle.id,
              &revision,
              &image.node_handle,
              ImageVariant::Stored,
            )),
          )
        } else {
          (None, None)
        };
      LinkedImage {
        image,
        uri,
        stored_uri,
      }
    })
    .collect();
  let view = View {
    handle: handle.id.clone(),
    revision,
    markdown: view.markdown,
    styles: view.styles,
    collapses: view.collapses,
    images,
  };
  let bytes =
    tokio::task::spawn_blocking(move || encode(&view))
      .await
      .map_err(|_| Failure::upstream())??;
  Ok(response(
    StatusCode::OK,
    JSON,
    bytes,
    snapshot::transfer_limit(call.up.document_limit),
  ))
}

#[derive(Serialize)]
struct LinkedImage {
  #[serde(flatten)]
  image: ssdf::Image,
  #[serde(skip_serializing_if = "Option::is_none")]
  uri: Option<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  stored_uri: Option<String>,
}

#[derive(Serialize)]
struct View {
  handle: String,
  revision: String,
  markdown: String,
  styles: Vec<ssdf::Style>,
  collapses: Vec<ssdf::Collapse>,
  images: Vec<LinkedImage>,
}
