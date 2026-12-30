use anyhow::Result;
use sousarc_auth::AuthConfig;
use sousarc_config::{
  Authority, AuthorityFile, Storage, database_failure,
  image_failure,
};
use sousarc_documents::BrowseSessionLimits;
use sousarc_images::{ImageConfig, PreparedImages};
use sousarc_layout::Layout;
use sousarc_lindera::DictionaryAnalyzer;
use sousarc_logging::{Logger, storage::Opened};
use sousarc_startup::{StartupError, io_cause};
use sousarc_store::SharedStore;
use std::{
  env, io,
  path::{Path, PathBuf},
  sync::Arc,
};

pub(crate) fn prepare_storage(
  storage: Storage,
  layout: &Layout,
) -> Result<Database, StartupError> {
  match storage {
    Storage::Postgresql { url_env, .. } => {
      Ok(Database::Postgresql(database_url(
        &layout.config(),
        &url_env,
      )?))
    }
    Storage::Fjall { .. } => Ok(Database::Fjall(layout.db())),
  }
}

pub(crate) enum Database {
  Postgresql(String),
  Fjall(PathBuf),
}

impl Database {
  pub(crate) async fn open_observed(
    self,
    file: &Path,
    logger: &Logger,
  ) -> Result<Opened, StartupError> {
    let result = match &self {
      Self::Postgresql(url) => {
        sousarc_postgres::open_observed(url, logger).await
      }
      Self::Fjall(path) => {
        sousarc_fjall::open_observed(path, logger).await
      }
    };
    result.map_err(|error| self.failure(file, error))
  }

  // A maintenance job may still run if the log handoff itself failed.
  pub(crate) async fn open_unlogged(
    self,
    file: &Path,
  ) -> Result<SharedStore, StartupError> {
    let result = match &self {
      Self::Postgresql(url) => {
        sousarc_postgres::open(url).await
      }
      Self::Fjall(path) => sousarc_fjall::open(path),
    };
    result.map_err(|error| self.failure(file, error))
  }

  fn failure(
    &self,
    file: &Path,
    error: anyhow::Error,
  ) -> StartupError {
    let error = error.downcast::<StartupError>().unwrap_or_else(|_| {
      match self {
        Self::Postgresql(_) =>
            StartupError::new(
              "PostgreSQL の初期化",
              "PostgreSQL の保存先を開けません。",
              "接続先の稼働状態とデータベースの利用権限を確認してください。",
            ),
        Self::Fjall(path) =>
            StartupError::new(
              "Fjall の初期化",
              "Fjall の保存先を開けません。",
              "データディレクトリの場所と起動ユーザーの読み書き権限を確認してください。",
            ).with_target(path.display()),
      }
    }).with_config(file);
    match self {
      Self::Postgresql(_) => {
        error.with_setting("storage.url_env")
      }
      Self::Fjall(_) => error,
    }
  }
}

fn database_url(
  file: &Path,
  name: &str,
) -> Result<String, StartupError> {
  let cause = match env::var(name) {
    Ok(url) if url.trim().is_empty() => {
      "接続 URL を格納する環境変数が空です。"
    }
    Ok(url) => return Ok(url),
    Err(env::VarError::NotPresent) => {
      "接続 URL を格納する環境変数が設定されていません。"
    }
    Err(env::VarError::NotUnicode(_)) => {
      "接続 URL を格納する環境変数の値が有効な Unicode 文字列ではありません。"
    }
  };
  Err(database_failure(file, cause))
}

pub(crate) struct PreparedConfig {
  pub(crate) authority: Authority,
  pub(crate) storage: Database,
  pub(crate) auth: AuthConfig,
  pub(crate) images: PreparedImages,
  pub(crate) dictionary: Option<Arc<DictionaryAnalyzer>>,
  pub(crate) session_limits: BrowseSessionLimits,
}

impl PreparedConfig {
  pub(crate) fn prepare(
    layout: &Layout,
    config: AuthorityFile,
  ) -> Result<Self, StartupError> {
    let file = layout.config();
    let (idle, max) =
      config.authority.session_seconds(&file)?;
    let session_limits =
      BrowseSessionLimits::from_seconds(Some(idle), Some(max))
        .expect("validated session limits");
    let storage = prepare_storage(config.storage, layout)?;
    let dictionary = config
      .authority
      .search_dictionary
      .as_deref()
      .map(|name| {
        let path = layout.dictionary(name)?;
        DictionaryAnalyzer::load(&path).map_err(|error| {
          dictionary_failure(&file, &path, &error)
        })
      })
      .transpose()?
      .map(Arc::new);
    let images = ImageConfig::from(config.images)
      .prepare(&layout.images())
      .map_err(|_| image_failure(&file))?;
    Ok(Self {
      authority: config.authority,
      storage,
      auth: config.auth.into(),
      images,
      dictionary,
      session_limits,
    })
  }
}

fn dictionary_failure(
  file: &Path,
  path: &Path,
  error: &anyhow::Error,
) -> StartupError {
  let cause = match error
    .chain()
    .find_map(|cause| cause.downcast_ref::<io::Error>())
  {
    Some(error) => {
      format!("辞書を読めません。{}", io_cause(error))
    }
    None
      if error
        .chain()
        .any(|cause| cause.is::<serde_json::Error>()) =>
    {
      "辞書の metadata.json を読み取れません。".to_owned()
    }
    None => {
      "辞書のメタデータまたは構成ファイルを読み込めません。"
        .to_owned()
    }
  };
  StartupError::new(
    "Lindera 辞書の初期化",
    cause,
    "usr/share/sousarc/dictionaries 配下に対応する Lindera の IPADIC または IPADIC-NEologd の展開済みディレクトリを配置し、ディレクトリ名、メタデータと必要なファイルを確認してください。",
  )
  .with_config(file)
  .with_setting("authority.search_dictionary")
  .with_target(path.display())
}
