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
use sousarc_ssdf::resolution::{Diagnostic, Origin, Resolved};
use ssdf::{AnnotatedOptions, Selection};
use std::collections::{HashMap, HashSet};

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
  if let Projection::Export(q) = projection
    && resolution::purpose(projection).is_some()
    && (!matches!(
      p.format,
      None | Some("markdown" | "annotated")
    ) || !matches!(
      q.part.as_deref(),
      None | Some("document")
    ) || q.node.is_some())
  {
    return Err(Failure::invalid());
  }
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

pub(super) fn check_revision(
  projection: &Projection,
  revision: &str,
) -> Result<()> {
  let p =
    parameters(projection).ok_or_else(Failure::invalid)?;
  if !valid_revision(revision) {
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
  Ok(())
}

pub(super) async fn project(
  call: &Call,
  handle: &Handle,
  snapshot: Arc<Snapshot>,
  projection: Projection,
  expanded: Option<Resolved>,
  versions: &Versions,
) -> Result<Response> {
  let p =
    parameters(&projection).ok_or_else(Failure::invalid)?;
  let revision = snapshot.version.revision.clone();
  let images = p.images.unwrap_or_default();
  let options = AnnotatedOptions {
    expand_collapses: p.expand_collapses.unwrap_or_default(),
    include_images: images != Images::None,
  };
  let key = handle.key;
  let id = handle.id.clone();
  let links = images == Images::Links && call.principal.images;
  let (mut view, groups) = resolution::blocking(move || {
    let view = if let Some(display) = &expanded {
      display.annotated(options).map_err(Failure::internal)?
    } else {
      ssdf::annotated(
        snapshot.body.as_ref(),
        selection(&projection, key)?,
        options,
      )
      .map_err(Failure::internal)?
      .ok_or_else(Failure::missing)?
    };
    // A display key is local to the rendering. Only the real insertion
    // key may reach the image authority, including for repeated imports.
    let mut groups: HashMap<Uuid, Vec<(usize, String)>> =
      HashMap::new();
    let images = view
      .images
      .into_iter()
      .enumerate()
      .map(|(index, image)| {
        if links {
          let origin = match &expanded {
            Some(display) => {
              display.image_origin(&image.node_handle)
            }
            None => Some((key, image.node_handle.clone())),
          };
          if let Some((source, node)) = origin {
            groups
              .entry(source)
              .or_default()
              .push((index, node));
          }
        }
        LinkedImage {
          image,
          uri: None,
          stored_uri: None,
        }
      })
      .collect();
    let provenance =
      resolution::purpose(&projection).map(|_| {
        expanded
          .map(|display| Provenance {
            sources: display.sources,
            diagnostics: display.diagnostics,
          })
          .unwrap_or_default()
      });
    Ok((
      View {
        handle: id,
        revision,
        markdown: view.markdown,
        styles: view.styles,
        collapses: view.collapses,
        images,
        provenance,
      },
      groups,
    ))
  })
  .await?;

  for (source, nodes) in groups {
    let revision = if source == key {
      &view.revision
    } else {
      versions
        .revision(source)
        .ok_or_else(Failure::upstream)?
    };
    let mut seen = HashSet::new();
    let unique = nodes
      .iter()
      .map(|(_, node)| node.as_str())
      .filter(|node| seen.insert(*node));
    let available =
      call.available_images(source, revision, unique).await?;
    if available.is_empty() {
      continue;
    }
    let id = if source == key {
      handle.id.clone()
    } else {
      call.issue(source).await?.id
    };
    for (index, node) in nodes {
      if available.contains(&node) {
        let image = &mut view.images[index];
        image.uri = Some(call.image_uri(
          &id,
          revision,
          &node,
          ImageVariant::Vision,
        ));
        image.stored_uri = Some(call.image_uri(
          &id,
          revision,
          &node,
          ImageVariant::Stored,
        ));
      }
    }
  }
  let bytes =
    resolution::blocking(move || encode(&view)).await?;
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
  #[serde(flatten)]
  provenance: Option<Provenance>,
}

#[derive(Default, Serialize)]
struct Provenance {
  sources: Vec<Origin>,
  diagnostics: Vec<Diagnostic>,
}
