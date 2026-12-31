use crate::{Error, Field, MAX_FILES};
use sousarc_log_schema::{Category, Service, Timestamp};
use std::{
  collections::BTreeSet,
  ops::Range,
  path::{Component, PathBuf},
};

/// 実際の記録先。要約行の category は元の分類。
#[derive(
  Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub enum LogFile {
  Category(Category),
  Error,
}

impl LogFile {
  pub fn all(service: Service) -> [Self; 6] {
    let [a, b, c, d, e] =
      service.categories().map(Self::Category);
    [a, b, c, d, e, Self::Error]
  }

  pub fn name(self) -> &'static str {
    match self {
      Self::Category(c) => c.file_name(),
      Self::Error => "error.log",
    }
  }

  pub fn requires_audit(self, service: Service) -> bool {
    match self {
      Self::Category(c) => c.is_audit(),
      Self::Error => service == Service::Authority,
    }
  }
}

/// 画面・検索・位置情報で使う入力元。ルートの実パスを含まない。
#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash,
)]
pub struct Target {
  pub source: u32,
  pub service: Service,
  pub file: LogFile,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Source {
  pub(crate) id: u32,
  pub(crate) root: PathBuf,
  pub(crate) service: Service,
  pub(crate) owner: u32,
  pub(crate) publication: Option<[u8; 32]>,
  pub(crate) files: Vec<LogFile>,
}

impl Source {
  /// 既定は運用の3分類と Content の要約。owner は受渡先の所有 UID。
  pub fn new(
    id: u32,
    root: impl Into<PathBuf>,
    service: Service,
    owner: u32,
  ) -> Self {
    let files = LogFile::all(service)
      .into_iter()
      .filter(|f| !f.requires_audit(service))
      .collect();
    Self {
      id,
      root: root.into(),
      service,
      owner,
      publication: None,
      files,
    }
  }

  pub fn with_files(
    mut self,
    files: impl IntoIterator<Item = LogFile>,
  ) -> Self {
    self.files = files.into_iter().collect();
    self
  }

  pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
    self.files.iter().map(|&file| Target {
      source: self.id,
      service: self.service,
      file,
    })
  }
}

/// 管理者が認可した範囲。1つの値は同じ配備内の入力だけを表す。
/// 版、期限、対象、項目を含む値全体を毎回照合する。
#[derive(Clone, Eq, PartialEq)]
pub struct Grant {
  revision: u64,
  expires: Timestamp,
  pub(crate) period: Range<Timestamp>,
  pub(crate) sources: Vec<Source>,
  audit: bool,
  pub(crate) fields: Option<BTreeSet<Field>>,
}

impl Grant {
  pub fn operational(
    revision: u64,
    expires: Timestamp,
    period: Range<Timestamp>,
    sources: Vec<Source>,
  ) -> Self {
    Self {
      revision,
      expires,
      period,
      sources,
      audit: false,
      fields: None,
    }
  }

  /// 管理者が監査閲覧を明示許可したときだけ使用する。
  /// 閲覧者から受け取った引数でこの権限を設定しない。
  pub fn audit(
    revision: u64,
    expires: Timestamp,
    period: Range<Timestamp>,
    sources: Vec<Source>,
  ) -> Self {
    Self {
      audit: true,
      ..Self::operational(revision, expires, period, sources)
    }
  }

  /// 必須のイベント見出し（時刻、役割、分類、ID 等）に加えて
  /// 許可する任意項目の列挙。refs は関係と参照先の両方を要する。
  pub fn with_fields(
    mut self,
    fields: impl IntoIterator<Item = Field>,
  ) -> Self {
    self.fields = Some(fields.into_iter().collect());
    self
  }

  pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
    self.sources.iter().flat_map(Source::targets)
  }

  /// 受渡しで原本の照合候補を選ぶ期間。開始を含み、終了は含まない。
  pub fn period(&self) -> &Range<Timestamp> {
    &self.period
  }

  /// 許可が失効する最初の時刻。
  pub fn expires(&self) -> Timestamp {
    self.expires
  }

  pub(crate) fn validate(&self) -> Result<(), Error> {
    if self.period.is_empty() || self.sources.is_empty() {
      return Err(Error::Denied);
    }
    let mut seen = BTreeSet::new();
    for source in &self.sources {
      if !source.root.is_absolute()
        || source.files.is_empty()
        || source
          .root
          .components()
          .any(|p| matches!(p, Component::ParentDir))
        || source.root.as_os_str().len() > 4096
      {
        return Err(Error::Denied);
      }
      for target in source.targets() {
        if !LogFile::all(target.service).contains(&target.file)
          || (!self.audit
            && target.file.requires_audit(target.service))
          || !seen.insert(target)
          || seen.len() > MAX_FILES
        {
          return Err(Error::Denied);
        }
      }
    }
    self.verify(Some(self))
  }

  pub(crate) fn verify(
    &self,
    current: Option<&Self>,
  ) -> Result<(), Error> {
    if current != Some(self)
      || Timestamp::now().map_err(|_| Error::Revoked)?
        >= self.expires
    {
      return Err(Error::Revoked);
    }
    Ok(())
  }
}
