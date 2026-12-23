use super::{
  super::{Node, select},
  Renderer, View, render_options,
};
use crate::{
  Document,
  document::{Block, ImageElement, Inline, NodeKey},
  external::{
    Annotated, AnnotatedOptions, Collapse, Image, ImageKind,
    Selection, Style, StyleKind,
  },
};
use anyhow::Result;
use comrak::{Arena, format_commonmark, nodes::NodeValue as V};

pub(crate) fn annotated(
  body: &Document,
  selection: Selection<'_>,
  options: AnnotatedOptions,
) -> Result<Option<Annotated>> {
  let mut ancestors = Vec::new();
  let Some(node) = select(body, selection, &mut ancestors)
  else {
    return Ok(None);
  };

  present(View::Subtree(node, ancestors), options).map(Some)
}

pub(super) fn present(
  view: View<'_>,
  options: AnnotatedOptions,
) -> Result<Annotated> {
  let mut annotations = Annotations {
    options,
    open: match &view {
      View::Subtree(
        Node::Block(Block::Collapse { key, .. }),
        _,
      ) => *key,
      _ => None,
    },
    active: Vec::new(),
    output: Annotated::default(),
  };
  if let View::Subtree(_, ancestors) = &view {
    for ancestor in ancestors {
      if let Node::Inline(inline) = ancestor {
        annotations.enter_style(inline);
      }
    }
  }
  let arena = Arena::new();
  let root = arena.alloc(V::Document.into());
  view.write(
    &mut Renderer {
      arena: &arena,
      markdown: true,
      annotations: Some(&mut annotations),
    },
    root,
  )?;

  let mut output = annotations.output;
  output.styles.retain(|style| !style.targets.is_empty());
  format_commonmark(
    root,
    &render_options(),
    &mut output.markdown,
  )?;
  Ok(output)
}

// Shared across the main renderer and nested HTML renderers. Only nodes
// actually rendered can contribute entries, including inside boxes and tables.
pub(super) struct Annotations {
  options: AnnotatedOptions,
  open: Option<NodeKey>,
  active: Vec<usize>,
  output: Annotated,
}

impl Annotations {
  pub(super) fn in_style(&self) -> bool {
    !self.active.is_empty()
  }

  pub(super) fn enter_style(
    &mut self,
    inline: &Inline,
  ) -> bool {
    let (kind, color) = match inline {
      Inline::TextColor { color, .. } => {
        (StyleKind::TextColor, color)
      }
      Inline::BackgroundColor { color, .. } => {
        (StyleKind::BackgroundColor, color)
      }
      _ => return false,
    };
    self.active.push(self.output.styles.len());
    self.output.styles.push(Style {
      node_handle: Node::Inline(inline).descriptor().0.into(),
      kind,
      color: color.clone(),
      targets: Vec::new(),
    });
    true
  }

  pub(super) fn leave_style(&mut self) {
    self.active.pop();
  }

  pub(super) fn target(
    &mut self,
    inline: &Inline,
  ) -> Option<String> {
    if self.active.is_empty()
      || !matches!(
        inline,
        Inline::Text { .. } | Inline::Code { .. }
      )
    {
      return None;
    }
    let key = String::from(Node::Inline(inline).descriptor().0);
    for &index in &self.active {
      self.output.styles[index].targets.push(key.clone());
    }
    Some(format!("〔文字 {key}〕"))
  }

  pub(super) fn image(
    &mut self,
    image: &ImageElement,
    kind: ImageKind,
  ) -> Option<String> {
    if !self.options.include_images {
      return None;
    }
    let key = image.key.expect("validated image has a key");
    let node_handle = String::from(key);
    let marker = format!("〔画像 {node_handle}〕");
    self.output.images.push(Image {
      node_handle,
      kind,
      image_key: image.image_key,
      alt: image.alt.clone(),
      element_description: image.element_description.clone(),
    });
    Some(marker)
  }

  pub(super) fn collapse(
    &mut self,
    key: NodeKey,
    title: &str,
    default_close: bool,
  ) -> (String, bool) {
    let omitted =
      !self.options.expand_collapses && self.open != Some(key);
    let node_handle = String::from(key);
    let marker = format!("〔折りたたみ {node_handle}〕");
    self.output.collapses.push(Collapse {
      node_handle,
      title: title.to_owned(),
      default_close,
      omitted,
    });
    (marker, omitted)
  }
}
