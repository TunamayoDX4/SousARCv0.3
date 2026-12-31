use crate::Error;
use sousarc_log_schema::{Projection, Record};

/// 1 ID の原本・再配送・要約の突合。衝突は後続の再配送でも解除しない。
/// 指紋は厳密に復号した全項目を正規の JSONL に戻してから計算する。
/// 閲覧索引に原本の仮名や許可外の項目を保持しない。
#[derive(Default)]
pub(crate) struct Group {
  full: Option<blake3::Hash>,
  expected: Option<blake3::Hash>,
  summary: Option<blake3::Hash>,
  pub conflict: bool,
}

fn digest(row: &Record) -> Result<blake3::Hash, Error> {
  Ok(blake3::hash(&row.to_line()?))
}

impl Group {
  pub fn add(&mut self, record: &Record) -> Result<(), Error> {
    let hash = digest(record)?;
    match record.projection {
      Projection::Full => {
        self.conflict |=
          self.full.replace(hash).is_some_and(|h| h != hash);
        self.expected =
          record.summary().as_ref().map(digest).transpose()?;
      }
      Projection::Error => {
        self.conflict |=
          self.summary.replace(hash).is_some_and(|h| h != hash);
      }
    }
    self.conflict |= self.full.is_some()
      && self.summary.is_some()
      && self.expected != self.summary;
    Ok(())
  }

  pub fn incomplete(&self) -> bool {
    self.full.is_none()
      || self.expected.is_some() && self.summary.is_none()
  }
}
