use crate::{
  Error, Grant, MAX_BYTES, MAX_EVENTS, MAX_LINES, MAX_MEMORY,
  Target, group::Group, search::visible,
};
use sousarc_log_schema::{
  Invalid, LogEventId, MAX_LINE, Record,
};
use std::collections::{BTreeMap, BTreeSet};

/// 管理側だけが渡す原本の1行。末尾 LF を含む。
/// 同じ配備の選択済みスナップショットに属する原本を使う。
pub struct Original<'a> {
  pub target: Target,
  pub line: &'a [u8],
}

/// 原本の再読検査用。空白、LF、未完の末尾もそのまま照合する。
/// 複写間の照合には復号した全項目を使う。
pub fn original_fingerprint(bytes: &[u8]) -> [u8; 32] {
  *blake3::hash(bytes).as_bytes()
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
  reconcile(rows, authorized, MAX_EVENTS)
}

fn reconcile(
  rows: &[Original<'_>],
  authorized: impl Fn() -> bool,
  event_limit: usize,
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
    if groups.len() > event_limit {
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

/// 公開候補の全コピーに対する作業量の見積り。
/// 原本を確保する前と、抽出を開始する前に同じ制限を使う。
#[derive(Default)]
pub struct ExportBudget {
  memory: usize,
  lines: u64,
}

impl ExportBudget {
  pub fn reserve(&mut self, len: usize) -> Result<(), Error> {
    if len > MAX_LINE {
      return Err(Error::Invalid(Invalid::Size));
    }
    // 原本、再エンコードした出力、行と ID の索引を見積もる。
    let memory = self.memory + 2 * len + 256;
    if memory > MAX_MEMORY || self.lines >= MAX_LINES {
      return Err(Error::Limit);
    }
    self.memory = memory;
    self.lines += 1;
    Ok(())
  }
}

/// 受渡し用 JSONL をメモリに作る。管理者が取得済みの原本を
/// 表示許可より先に全項目で照合し、受渡先の許可を各段階で再確認する。
/// 公開候補の全コピーに [ExportBudget] を適用する。閲覧時の
/// 保持件数 [MAX_EVENTS] を超えても、公開単位全体で照合する。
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
  // Only inspect lengths here. Reconciliation checks permission
  // before decoding each line, including the first.
  let mut budget = ExportBudget::default();
  for input in rows {
    budget.reserve(input.line.len())?;
  }
  let verified =
    reconcile(rows, || check().is_ok(), MAX_LINES as usize)?;
  let allowed: BTreeSet<_> = grant.targets().collect();
  let mut integrity = Integrity::default();
  let mut visible_ids = BTreeSet::new();
  let mut retained = Vec::new();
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
