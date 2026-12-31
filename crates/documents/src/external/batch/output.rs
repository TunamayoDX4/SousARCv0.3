use super::{ReadError, Resolution, Uuid};
use crate::external::JsonBuffer;
use anyhow::Context;
use axum::{
  http::header,
  response::{IntoResponse, Response},
};
use serde::Serialize;
use serde_json::{Value, json};
use sousarc_model::external::batch::MAX_BYTES;
use sousarc_ssdf::resolution::{Diagnostic, Resolved, Source};
use std::io::{Cursor, Write};
use zip::{
  CompressionMethod, ZipWriter, write::SimpleFileOptions,
};

#[derive(Serialize)]
struct Row {
  key: Uuid,
  title: String,
  revision: String,
  markdown: String,
  diagnostics: Vec<Diagnostic>,
  #[serde(skip_serializing_if = "Option::is_none")]
  source: Option<Value>,
}

// The same ordered index is the whole internal reply or the ZIP manifest.
// Encode each row immediately so only one source tree is retained.
pub(super) struct Output {
  resolution: Resolution,
  index: JsonBuffer,
  files: Option<Vec<(String, Vec<u8>)>>,
  count: usize,
  diagnostics: usize,
}

impl Output {
  pub(super) fn new(
    resolution: Resolution,
    stamp: Option<String>,
  ) -> Result<Self, ReadError> {
    let mut index = JsonBuffer::new(MAX_BYTES);
    index.bytes.extend_from_slice(br#"{"resolution":"#);
    index.encode(&resolution)?;
    if let Some(stamp) = &stamp {
      index.bytes.extend_from_slice(br#","stamp":"#);
      index.encode(stamp)?;
    }
    index.bytes.extend_from_slice(br#","documents":["#);
    Ok(Self {
      resolution,
      index,
      files: stamp.is_none().then(Vec::new),
      count: 0,
      diagnostics: 0,
    })
  }

  pub(super) fn push(
    &mut self,
    key: Uuid,
    revision: String,
    source: Source,
    resolved: Option<Resolved>,
  ) -> Result<(), ReadError> {
    let metadata = json!({"title": source.title});
    let (markdown, diagnostics, raw) =
      if let Some(doc) = resolved {
        (doc.markdown(&metadata)?, doc.diagnostics, None)
      } else {
        let body = source
          .body
          .as_deref()
          .map(serde_json::to_value)
          .transpose()
          .context("encode SSDF source")?;
        let markdown = sousarc_ssdf::external::render(
          &metadata,
          body.as_ref(),
          "document",
          "markdown",
        )?;
        let raw = (self.resolution == Resolution::Source)
          .then_some(body.unwrap_or(Value::Null));
        (markdown, Vec::new(), raw)
      };
    let mut row = Row {
      key,
      revision,
      title: source.title,
      markdown,
      diagnostics,
      source: raw,
    };
    self.diagnostics += row.diagnostics.len();
    if self.count > 0 {
      self.index.bytes.push(b',');
    }
    self.count += 1;
    if let Some(files) = &mut self.files {
      let stem = filename(self.count, &row.title);
      self.index.limit = self
        .index
        .limit
        .checked_sub(row.markdown.len())
        .ok_or(ReadError::TOO_LARGE)?;
      files.push((
        format!("{stem}.md"),
        row.markdown.into_bytes(),
      ));
      row.markdown = format!("{stem}.md");
      if let Some(source) = &row.source {
        let mut bytes = JsonBuffer::new(
          self
            .index
            .limit
            .saturating_sub(self.index.bytes.len()),
        );
        bytes.encode(source)?;
        self.index.limit -= bytes.bytes.len();
        let path = format!("{stem}.json");
        files.push((path.clone(), bytes.bytes));
        row.source = Some(Value::String(path));
      }
    }
    self.index.encode(&row)
  }

  pub(super) fn finish(
    mut self,
  ) -> Result<Response, ReadError> {
    self.index.bytes.extend_from_slice(b"]}");
    if self.index.bytes.len() > self.index.limit {
      return Err(ReadError::TOO_LARGE);
    }
    let Some(mut files) = self.files else {
      let mut response = (
        [(header::CONTENT_TYPE, "application/json")],
        self.index.bytes,
      )
        .into_response();
      if self.diagnostics > 0 {
        response
          .extensions_mut()
          .insert(crate::observe::Partial);
      }
      return Ok(response);
    };
    files.push(("manifest.json".into(), self.index.bytes));
    // zip 4.6.1 writes a finalization error to stderr from Drop. Keep
    // the writer on an infallible in-memory cursor with stored entries,
    // unique generated names and bounded data even on early return.
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
      .compression_method(CompressionMethod::Stored);
    for (name, contents) in files {
      archive
        .start_file(name, options)
        .context("start ZIP entry")?;
      archive
        .write_all(&contents)
        .context("write ZIP entry")?;
    }
    let bytes =
      archive.finish().context("finish ZIP")?.into_inner();
    // Include local headers and the central directory in the output cap.
    if bytes.len() > MAX_BYTES {
      return Err(ReadError::TOO_LARGE);
    }
    let mut response = (
      [
        (header::CONTENT_TYPE.as_str(), "application/zip"),
        (
          header::CONTENT_DISPOSITION.as_str(),
          "attachment; filename=\"documents.zip\"",
        ),
        (
          "x-sousarc-diagnostics",
          &self.diagnostics.to_string(),
        ),
      ],
      bytes,
    )
      .into_response();
    if self.diagnostics > 0 {
      response
        .extensions_mut()
        .insert(crate::observe::Partial);
    }
    Ok(response)
  }
}

fn filename(index: usize, title: &str) -> String {
  // A numeric prefix prevents collisions and reserved device names.
  // The allowlist also excludes path separators, dots and bidi controls.
  let mut stem = format!("{index:03}-");
  for c in title.chars().take(48) {
    stem.push(if c.is_alphanumeric() || c == '-' {
      c
    } else {
      '_'
    });
  }
  stem
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn accumulated_output_includes_escaped_json_and_zip_payloads()
  {
    for stamp in [Some("stamp".to_owned()), None] {
      let mut output =
        Output::new(Resolution::Source, stamp).unwrap();
      let append = |out: &mut Output| {
        out.push(
          Uuid::now_v7(),
          "0".into(),
          Source {
            title: "quoted \"title\"".into(),
            body: None,
          },
          None,
        )
      };
      append(&mut output).unwrap();
      // Allow the first document and just eight more bytes.
      output.index.limit = output.index.bytes.len() + 8;
      assert!(
        append(&mut output).unwrap_err().0
          == axum::http::StatusCode::PAYLOAD_TOO_LARGE
      );
    }
  }
}
