//! TOML の読み込みと、公開リスナー・サーバー間接続の証明書設定。
pub mod query;

mod runtime;
mod settings;
mod tls;

pub use runtime::startup_runtime;
pub use settings::settings;
pub use tls::{TlsFile, client_tls, server_tls};

use std::path::{Path, PathBuf};

/// 文書本体の展開後上限。既存設定で値を省略した場合に使う。
pub fn default_document_limit() -> usize {
  128 * 1024 * 1024
}

/// 本文、最大1 MiBの概要Markdown、タイトルや要求IDなどのための余裕。
pub fn document_request_limit(
  max_document_bytes: usize,
) -> usize {
  max_document_bytes.saturating_add(1024 * 1024 + 128 * 1024)
}

pub fn relative(file: &Path, value: &Path) -> PathBuf {
  file
    .parent()
    .unwrap_or_else(|| Path::new("."))
    .join(value)
}
