use crate::{
  Error, Grant, MAX_BYTES, MAX_EVENTS, MAX_LINES, MAX_MEMORY,
  Target, group::Group, search::visible,
};
use sousarc_log_schema::{LogEventId, Record};
use std::collections::{BTreeMap, BTreeSet};

/// 管理側だけが渡す原本の1行。末尾 LF を含む。
/// 同じ配備の選択済みスナップショットに属する原本を使う。
pub struct Original<'a> {
  pub target: Target,
  pub line: &'a [u8],
}

impl Original<'_> {
  fn decode(&self) -> Result<Record, Error> {
    let row = Record::from_line(self.line)?;
    row.check_source(
      self.target.service,
      self.target.file.name(),
    )?;
    Ok(row)
  }
}

/// 原本照合の結果。衝突した ID は全行を隔離する。
/// 片方しか残っていない場合は正当な行を保持して未照合を通知する。
#[derive(Default)]
pub struct Integrity {
  pub conflicts: BTreeSet<LogEventId>,
  pub incomplete: BTreeSet<LogEventId>,
}

/// 管理者の原本照合専用。入力を先に権限確認したうえで、
/// 1配備分の原本だけを渡す。開示先の絞り込みは [extract] を使う。
pub fn reconcile_originals(
  rows: &[Original<'_>],
  authorized: impl Fn() -> bool,
) -> Result<Integrity, Error> {
  let mut groups = BTreeMap::<LogEventId, Group>::new();
  let mut bytes = 0;
  if rows.len() as u64 > MAX_LINES {
    return Err(Error::Limit);
  }
  for input in rows {
    if !authorized() {
      return Err(Error::Revoked);
    }
    bytes += input.line.len() as u64;
    if bytes > MAX_BYTES {
      return Err(Error::Limit);
    }
    let row = input.decode()?;
    groups.entry(row.log_event_id).or_default().add(&row)?;
    if groups.len() > MAX_EVENTS {
      return Err(Error::Limit);
    }
  }
  let mut result = Integrity::default();
  for (id, group) in groups {
    if group.conflict {
      result.conflicts.insert(id);
    } else if group.incomplete() {
      result.incomplete.insert(id);
    }
  }
  if !authorized() {
    return Err(Error::Revoked);
  }
  Ok(result)
}

pub struct Extracted {
  pub target: Target,
  pub line: Vec<u8>,
}

pub struct Export {
  pub integrity: Integrity,
  pub lines: Vec<Extracted>,
}

/// 受渡し用 JSONL をメモリに作る。管理者が取得済みの原本を
/// 表示許可より先に全項目で照合し、受渡先の許可を各段階で再確認する。
/// 権限外・衝突・欠落の参照は除去する。許可項目だけで v1 を
/// 構成できない場合は全体を拒否する。書込と公開は呼出側の責任。
///
/// ```no_run
/// use sousarc_log_reader::*;
/// fn prepare(rows: &[Original<'_>], policy: impl Fn() -> Option<Grant>) -> Result<Export, Error> {
///     let export = extract(rows, policy)?;
///     // 公開前に許可を再確認し、失効時は一時領域ごと破棄する。
///     Ok(export)
/// }
/// ```
pub fn extract(
  rows: &[Original<'_>],
  authorize: impl Fn() -> Option<Grant>,
) -> Result<Export, Error> {
  let grant = authorize().ok_or(Error::Denied)?;
  grant.validate()?;
  let check = || grant.verify(authorize().as_ref());
  let verified = reconcile_originals(rows, || check().is_ok())?;
  let allowed: BTreeSet<_> = grant.targets().collect();
  let mut integrity = Integrity::default();
  let mut visible_ids = BTreeSet::new();
  let mut retained = Vec::new();
  let mut memory = 0;
  for input in rows {
    check()?;
    if !allowed.contains(&input.target) {
      continue;
    }
    let row = input.decode()?;
    if !grant.period.contains(&row.timestamp) {
      continue;
    }
    let id = row.log_event_id;
    if verified.conflicts.contains(&id) {
      integrity.conflicts.insert(id);
      continue;
    }
    if verified.incomplete.contains(&id) {
      integrity.incomplete.insert(id);
    }
    visible_ids.insert(id);
    memory +=
      input.line.len() + 2 * size_of::<Extracted>() + 64;
    if memory > MAX_MEMORY {
      return Err(Error::Limit);
    }
    retained.push(input);
  }
  let mut lines = Vec::with_capacity(retained.len());
  for input in retained {
    check()?;
    let mut row =
      visible(input.decode()?, grant.fields.as_ref());
    if let Some(refs) = &mut row.refs {
      refs.retain(|link| {
        visible_ids.contains(&link.log_event_id)
      });
      if refs.is_empty() {
        row.refs = None;
      }
    }
    let line = row.to_line().map_err(|_| Error::Denied)?;
    lines.push(Extracted {
      target: input.target,
      line,
    });
  }
  check()?;
  Ok(Export { integrity, lines })
}
