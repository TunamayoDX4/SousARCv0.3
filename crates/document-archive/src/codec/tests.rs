use super::*;
use serde_json::json;
use sousarc_model::external::DocumentLink;
use tempfile::tempfile;

fn item(kind: Kind, parent: Option<&Item>) -> Item {
  let key = Uuid::now_v7();
  Item {
    entry: Entry {
      key: key.to_string(),
      kind,
      id: None,
      title: "霧の森".into(),
      parent: parent.map(|p| p.entry.key.clone()),
      workshop: None,
      scope: (kind == Kind::Tag).then_some(Scope::Book),
    },
    lineage: key,
    bases: vec![Uuid::now_v7()],
    short_summary: None,
    overview_markdown: None,
    tags: vec![],
    body: None,
  }
}

fn sample(kind: Kind) -> Archive {
  let mut root = item(kind, None);
  root.entry.id = Some("mist-forest".into());
  root.short_summary = Some("島の北部".into());
  root.lineage = Uuid::now_v7();
  root.bases.push(Uuid::now_v7());
  let image = Asset {
    key: Uuid::now_v7(),
    id: "forest".into(),
    display_name: "風景".into(),
    description: "夜明け".into(),
    bytes: b"\x00original\xff".as_slice().into(),
  };
  let mut body =
    json!(Document::empty_with_title("森").unwrap());
  body["doc-root"]["children"][0] = json!({
    "type":"image","image_key":image.key,"key":"AAAAAAAAAAA",
    "alt":"森","element_description":"","viewer_enabled":true
  });
  root.body = Some(serde_json::from_value(body).unwrap());
  let mut entries = vec![root];
  if kind != Kind::Tag {
    let child = item(Kind::Page, Some(&entries[0]));
    let mut grandchild = item(Kind::Page, Some(&child));
    grandchild.body =
      Some(Document::empty_with_title("道").unwrap());
    let sibling = item(Kind::Page, Some(&entries[0]));
    let book_tag = item(
      Kind::Tag,
      (kind == Kind::Book).then_some(&entries[0]),
    );
    let mut workshop = item(Kind::Tag, None);
    workshop.entry.scope = Some(Scope::Workshop);
    let mut global = item(Kind::Tag, None);
    global.entry.scope = Some(Scope::Global);
    grandchild.tags.push(book_tag.lineage);
    grandchild.overview_markdown =
      Some(format!("[空](sarcdoc:{})", workshop.entry.key));
    grandchild
      .body
      .as_mut()
      .unwrap()
      .set_explicit_links(vec![
        DocumentLink {
          href: format!("sarcdoc:{}", global.entry.key),
          label: None,
        },
        DocumentLink {
          href: format!("sarcdoc:{}", Uuid::now_v7()),
          label: None,
        },
      ])
      .unwrap();
    entries.extend([
      child, grandchild, sibling, book_tag, workshop, global,
    ]);
  }
  Archive {
    entries,
    images: vec![image],
  }
}

fn encode(archive: &Archive) -> Vec<u8> {
  let mut file = tempfile().unwrap();
  file.set_len(64 * 1024).unwrap();
  file.write_all(b"old").unwrap();
  write(&mut file, archive, MAX_BYTES).unwrap();
  file.rewind().unwrap();
  let mut bytes = vec![];
  file.read_to_end(&mut bytes).unwrap();
  bytes
}

fn decode(bytes: &[u8]) -> Result<Archive> {
  let mut file = tempfile()?;
  file.write_all(bytes)?;
  read(&mut file, MAX_BYTES, MAX_BYTES)
}

fn split(bytes: &[u8]) -> (&[u8], &[u8]) {
  bytes[HEADER..].split_at(u32::from_be_bytes(
    bytes[10..14].try_into().unwrap(),
  ) as usize)
}

// Update checksums so malformed content reaches the format validators.
fn join(kind: u8, manifest: &[u8], payload: &[u8]) -> Vec<u8> {
  [
    MAGIC.as_slice(),
    &[VERSION, kind],
    &(manifest.len() as u32).to_be_bytes(),
    &Sha256::digest(manifest),
    manifest,
    payload,
  ]
  .concat()
}

fn edit(
  bytes: &[u8],
  change: impl FnOnce(&mut Manifest),
) -> Vec<u8> {
  let (encoded, payload) = split(bytes);
  let mut manifest = rmp_serde::from_slice(encoded).unwrap();
  change(&mut manifest);
  join(
    bytes[9],
    &rmp_serde::to_vec_named(&manifest).unwrap(),
    payload,
  )
}

#[test]
fn round_trip_book_page_and_standalone_tag() {
  for (kind, code) in
    [(Kind::Book, 1), (Kind::Page, 2), (Kind::Tag, 3)]
  {
    let archive = sample(kind);
    let bytes = encode(&archive);
    assert_eq!(&bytes[..9], b"SARCDOC\0\x01");
    assert_eq!(bytes[9], code);
    let (manifest, payload) = split(&bytes);
    assert!(manifest.starts_with(b"\x82\xa7entries"));
    assert!(
      payload.starts_with(
        &ssdf::pack(archive.entries[0].body.as_ref().unwrap())
          .unwrap()
      )
    );
    assert!(payload.ends_with(&archive.images[0].bytes));
    assert_eq!(decode(&bytes).unwrap(), archive);
    assert_eq!(bytes, encode(&archive));
    let empty = Archive {
      entries: vec![item(kind, None)],
      images: vec![],
    };
    assert_eq!(decode(&encode(&empty)).unwrap(), empty);
  }
}

#[test]
fn header_hashes_truncation_and_trailing_bytes() {
  let bytes = encode(&sample(Kind::Book));
  let payload = HEADER + split(&bytes).0.len();
  for index in
    [0, 8, 9, 10, 14, HEADER, payload, bytes.len() - 1]
  {
    let mut damaged = bytes.clone();
    damaged[index] ^= 3;
    assert!(decode(&damaged).is_err(), "byte {index}");
  }
  for end in [
    0,
    HEADER - 1,
    HEADER,
    payload - 1,
    payload,
    bytes.len() - 1,
  ] {
    assert!(decode(&bytes[..end]).is_err());
  }
  assert!(decode(&[bytes, vec![0]].concat()).is_err());
}

#[test]
fn manifest_must_be_one_named_map_with_exact_fields() {
  let bytes = encode(&sample(Kind::Tag));
  let (encoded, payload) = split(&bytes);
  let manifest: Manifest =
    rmp_serde::from_slice(encoded).unwrap();
  let compact = rmp_serde::to_vec(&manifest).unwrap();
  let mut extra = encoded.to_vec();
  extra.push(0xc0);
  // Entry normally ignores unknown fields. Add a key at this nested level.
  let mut unknown = encoded.to_vec();
  let at =
    unknown.windows(5).position(|w| w == b"entry").unwrap() + 5;
  assert_eq!(unknown[at], 0x87);
  unknown[at] += 1;
  unknown.splice(at + 1..at + 1, [0xa1, b'x', 0xc0]);
  for bad in [compact, extra, unknown] {
    assert!(decode(&join(3, &bad, payload)).is_err());
  }
}

#[test]
fn rejects_overlapping_gapped_reordered_or_overflowing_parts() {
  let bytes = encode(&sample(Kind::Page));
  for change in [
    (|m: &mut Manifest| m.images[0].data.offset -= 1)
      as fn(&mut Manifest),
    |m| m.entries[0].body.as_mut().unwrap().offset += 1,
    |m| m.entries.swap(0, 2),
    |m| m.images[0].data.expanded += 1,
    |m| m.entries[0].body.as_mut().unwrap().expanded += 1,
    |m| m.entries[0].body.as_mut().unwrap().length = usize::MAX,
    |m| {
      m.entries[0].body.as_mut().unwrap().expanded = MAX_BYTES
    },
    |m| m.entries[0].body.as_mut().unwrap().length = 0,
  ] {
    assert!(decode(&edit(&bytes, change)).is_err());
  }
}

#[test]
fn invalid_ssdf_and_extra_frames_with_correct_hashes() {
  let archive = sample(Kind::Tag);
  let bytes = encode(&archive);
  let (encoded, _) = split(&bytes);
  let mut manifest: Manifest =
    rmp_serde::from_slice(encoded).unwrap();
  let doc = archive.entries[0].body.as_ref().unwrap();
  let mut wrong_version = json!(doc);
  wrong_version["schema_version"] = json!(0);
  let mut trailing = ssdf::encode(doc).unwrap();
  trailing.push(0xc0);
  let frame =
    |raw: &[u8]| zstd::bulk::compress(raw, 3).unwrap();
  for body in [
    frame(&rmp_serde::to_vec_named(&wrong_version).unwrap()),
    frame(&trailing),
    [ssdf::pack(doc).unwrap(), frame(&[])].concat(),
  ] {
    let mut layout = Layout::default();
    manifest.entries[0].body = Some(
      layout
        .append(&body, frame_size(&body).unwrap())
        .unwrap(),
    );
    let image = &archive.images[0].bytes;
    manifest.images[0].data =
      layout.append(image, image.len()).unwrap();
    let invalid = join(
      3,
      &rmp_serde::to_vec_named(&manifest).unwrap(),
      &[body.as_slice(), image.as_ref()].concat(),
    );
    assert!(decode(&invalid).is_err());
  }
}

#[test]
fn decoded_parents_scopes_and_tag_assignments() {
  let bytes = encode(&sample(Kind::Book));
  let cases: &[fn(&mut [Record])] = &[
    |e| e[0].entry.parent = Some(e[1].entry.key.clone()),
    |e| e[1].entry.key = e[0].entry.key.clone(),
    |e| e[1].entry.workshop = Some(Uuid::now_v7().to_string()),
    |e| e[1].entry.parent = Some(e[2].entry.key.clone()),
    |e| e[1].entry.kind = Kind::Book,
    |e| e[2].entry.parent = None,
    |e| e[3].entry.scope = Some(Scope::Book),
    |e| e[4].entry.parent = None,
    |e| e[4].entry.scope = None,
    |e| e[5].entry.parent = Some(e[0].entry.key.clone()),
    |e| e[2].tags.push(e[4].lineage),
    |e| e[2].tags.push(e[1].lineage),
    |e| e[2].tags.push(Uuid::now_v7()),
    |e| e[4].tags.push(e[5].lineage),
    |e| e[2].overview_markdown = None,
    |e| e[2].lineage = Uuid::nil(),
    |e| {
      e[3].entry.key =
        "019b2a41-72c4-4000-8000-123456789abc".into()
    },
    |e| {
      e[3].entry.key =
        "019b2a41-72c4-7000-0000-123456789abc".into()
    },
    |e| {
      e[3].entry.key =
        "019B2A41-72C4-7000-8000-123456789ABC".into()
    },
    |e| e[3].bases = vec![e[3].lineage; 2],
    |e| e[3].short_summary = Some("文".repeat(41)),
    |e| e[3].overview_markdown = Some("文".repeat(301)),
  ];
  for (i, change) in cases.iter().enumerate() {
    assert!(
      decode(&edit(&bytes, |m| change(&mut m.entries)))
        .is_err(),
      "case {i}"
    );
  }
}

#[test]
fn write_rejects_inconsistent_dependencies() {
  let original = sample(Kind::Page);
  let cases: &[fn(&mut Archive)] = &[
    |a| a.entries.clear(),
    |a| {
      a.entries[4].entry.parent =
        Some(a.entries[0].entry.key.clone())
    },
    |a| a.entries[2].tags.clear(),
    |a| a.entries[0].entry.kind = Kind::Tag,
    |a| a.images.clear(),
    |a| a.images.push(a.images[0].clone()),
    |a| a.images[0].key = Uuid::now_v7(),
    |a| a.images[0].bytes = Default::default(),
    |a| a.entries[0].body = None,
    |a| a.entries[0].bases.clear(),
    |a| {
      a.entries[0].bases =
        (0..9).map(|_| Uuid::now_v7()).collect()
    },
  ];
  for (i, change) in cases.iter().enumerate() {
    let mut archive = original.clone();
    change(&mut archive);
    assert!(
      write(&mut tempfile().unwrap(), &archive, MAX_BYTES)
        .is_err(),
      "case {i}"
    );
  }
}

#[test]
fn limits_are_inclusive_and_measured_after_expansion() {
  let archive = sample(Kind::Tag);
  let body =
    ssdf::encode(archive.entries[0].body.as_ref().unwrap())
      .unwrap()
      .len();
  let image = archive.images[0].bytes.len();
  let mut file = tempfile().unwrap();
  assert!(write(&mut file, &archive, body - 1).is_err());
  write(&mut file, &archive, body).unwrap();
  assert_eq!(read(&mut file, body, image).unwrap(), archive);
  assert!(read(&mut file, body - 1, image).is_err());
  assert!(read(&mut file, body, image - 1).is_err());
  file.set_len(MAX_BYTES as u64 + 1).unwrap();
  assert!(read(&mut file, MAX_BYTES, MAX_BYTES).is_err());

  let mut layout = Layout::default();
  layout.append(&[1], MAX_BYTES - HEADER - 2).unwrap();
  layout.append(&[2], 1).unwrap();
  assert!(layout.total(1).is_ok());
  assert!(layout.total(2).is_err());
  assert!(layout.append(&[3], usize::MAX).is_err());
}

#[test]
fn oversized_counts_are_rejected() {
  let entry = item(Kind::Page, None);
  let archive = Archive {
    entries: vec![entry; MAX_ENTRIES + 1],
    images: vec![],
  };
  let error =
    write(&mut tempfile().unwrap(), &archive, MAX_BYTES)
      .unwrap_err();
  assert!(error.to_string().contains("count limit"));
  // Array32 with a forged count, no actual elements.
  let bad = b"\x82\xa7entries\xdd\xff\xff\xff\xff";
  let error = decode(&join(2, bad, &[])).unwrap_err();
  assert!(error.to_string().contains("count limit"));
}

#[test]
fn linked_page_tag_and_unused_book_tag_are_valid() {
  let mut archive = sample(Kind::Page);
  let page = &mut archive.entries[2];
  let target = page.tags.pop().unwrap();
  let mut body = json!(page.body);
  body["doc-root"]["children"][0]["children"] = json!([{
    "type":"link","key":"AAAAAAAAAAA",
    "href":format!("sarcdoc:{target}#AAAAAAAAAAA"),
    "children":[]
  }]);
  page.body = Some(serde_json::from_value(body).unwrap());
  assert_eq!(decode(&encode(&archive)).unwrap(), archive);

  let mut book = sample(Kind::Book);
  book.entries[2].tags.clear();
  assert_eq!(decode(&encode(&book)).unwrap(), book);
}

#[test]
fn repeated_image_reference_uses_one_original() {
  let mut archive = sample(Kind::Book);
  archive.entries[1].body = archive.entries[0].body.clone();
  let bytes = encode(&archive);
  assert_eq!(decode(&bytes).unwrap(), archive);
  for key in [Uuid::nil(), Uuid::now_v7()] {
    let wrong = edit(&bytes, |m| m.images[0].key = key);
    assert!(decode(&wrong).is_err());
  }
}
