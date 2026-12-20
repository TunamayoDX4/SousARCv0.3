use super::{options, parse};
use crate::document::redirect;
use comrak::{Arena, Node, Options, nodes::NodeValue as V};
use std::{collections::BTreeMap, fmt::Write};
use uuid::Uuid;

/// 本文のリンクだけを複製先に向ける。参照形式のリンクは定義の宛先を更新する。
pub fn remap_overview_links(
  source: &str,
  copies: &BTreeMap<Uuid, Uuid>,
) -> String {
  redirect_overview(source, copies, &BTreeMap::new())
}

pub fn redirect_overview(
  source: &str,
  copies: &BTreeMap<Uuid, Uuid>,
  reader_urls: &BTreeMap<String, Uuid>,
) -> String {
  if copies.is_empty() && reader_urls.is_empty() {
    return source.into();
  }
  let arena = Arena::new();
  let options = options();
  let Ok(root) = parse(&arena, source, &options) else {
    return source.into();
  };
  let changes: Vec<_> = root
    .descendants()
    .filter_map(|node| {
      let data = node.data();
      let V::Link(link) = &data.value else {
        return None;
      };
      Some((node, redirect(&link.url, copies, reader_urls)?))
    })
    .collect();
  if changes.is_empty() {
    return source.into();
  }
  if let Some(patched) =
    patch_destinations(source, &changes, &options)
  {
    return patched;
  }

  // 宛先自体が文字参照等で書かれている場合は、解決済みASTからGFMを書き戻す。
  for (node, url) in changes {
    if let V::Link(link) = &mut node.data_mut().value {
      link.url = url;
    }
  }
  let mut result = String::new();
  comrak::format_commonmark(root, &options, &mut result)
    .expect("writing to a String");
  result
}

// comrakは参照定義をASTに残さない。各スキームを同じ長さの位置マーカーにした
// 原文をパーサーで解決し、ラベル、コード、画像、未使用の参照定義を区別する。
fn patch_destinations<'a>(
  source: &str,
  changes: &[(Node<'a>, String)],
  options: &Options,
) -> Option<String> {
  let mut marked = String::with_capacity(source.len());
  let mut end = 0;
  for (colon, _) in source.match_indices(':') {
    let scheme = &source[end..colon];
    let width = if scheme.ends_with("sarcdoc") {
      7
    } else if scheme.ends_with("https") {
      5
    } else {
      continue;
    };
    let start = colon - width;
    let digits = width - 1;
    if start >= 1usize << (digits * 4) {
      return None;
    }
    marked.push_str(&source[end..start]);
    write!(marked, "x{start:0digits$x}:").unwrap();
    end = colon + 1;
  }
  marked.push_str(&source[end..]);
  let arena = Arena::new();
  let root = parse(&arena, &marked, options).ok()?;
  let mut links = root
    .descendants()
    .filter(|node| matches!(node.data().value, V::Link(_)));
  let mut patches = BTreeMap::new();
  for (node, new_url) in changes {
    let data = node.data();
    let V::Link(link) = &data.value else {
      return None;
    };
    let marked_node = links
      .find(|other| other.data().sourcepos == data.sourcepos)?;
    let marked_data = marked_node.data();
    let V::Link(marked_link) = &marked_data.value else {
      return None;
    };
    let (marker, address) = marked_link.url.split_once(':')?;
    let offset =
      usize::from_str_radix(marker.strip_prefix('x')?, 16)
        .ok()?;
    if link.url.split_once(':')?.1 != address
      || !source.get(offset..)?.starts_with(&link.url)
    {
      return None;
    }
    patches.insert(offset, (link.url.len(), new_url));
  }
  let mut result = String::with_capacity(source.len());
  let mut end = 0;
  for (start, (len, replacement)) in patches {
    result.push_str(source.get(end..start)?);
    result.push_str(replacement);
    end = start + len;
  }
  result.push_str(&source[end..]);
  Some(result)
}
