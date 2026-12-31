use sousarc_log_schema::{Category, Service};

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
}

/// 画面・検索・位置情報で使う入力元。ルートの実パスを含まない。
#[derive(
  Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash,
)]
pub struct Target {
  /// 配備内の固定番号。Authority は 1、Content は 2。
  pub source: u32,
  pub service: Service,
  pub file: LogFile,
}
