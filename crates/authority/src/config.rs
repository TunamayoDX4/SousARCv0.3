use anyhow::Result;
use serde::Deserialize;
use sousarc_auth::AuthConfig;
use sousarc_documents::BrowseSessionLimits;
use sousarc_images::{ImageConfig, PreparedImages};
use sousarc_layout::Layout;
use sousarc_lindera::DictionaryAnalyzer;
use sousarc_model::external::default_max_relation_hops;
use sousarc_startup::{StartupError, io_cause};
use sousarc_store::SharedStore;
use sousarc_transport::{default_document_limit, settings};
use std::{
  env, io,
  net::SocketAddr,
  num::{NonZeroU32, NonZeroU64},
  path::{Path, PathBuf},
  sync::Arc,
};

#[derive(Deserialize)]
struct Config {
  authority: Authority,
  storage: Storage,
  auth: AuthConfig,
  #[serde(default)]
  images: ImageConfig,
}
#[derive(Deserialize)]
pub(crate) struct Authority {
  pub(crate) listen: SocketAddr,
  pub(crate) cert: PathBuf,
  pub(crate) key: PathBuf,
  pub(crate) client_ca: PathBuf,
  #[serde(default = "default_document_limit")]
  pub(crate) max_document_bytes: usize,
  #[serde(default = "default_max_relation_hops")]
  pub(crate) max_relation_hops: NonZeroU32,
  session_idle_seconds: Option<NonZeroU64>,
  session_max_idle_seconds: Option<NonZeroU64>,
  search_dictionary: Option<PathBuf>,
}

impl Authority {
  fn session_limits(
    &self,
    file: &Path,
  ) -> Result<BrowseSessionLimits, StartupError> {
    BrowseSessionLimits::from_seconds(
      self.session_idle_seconds,
      self.session_max_idle_seconds,
    )
    .map_err(|_| {
      StartupError::new(
        "閲覧セッション期限の設定",
        "無操作期限が上限を超えています。",
        "無操作期限が上限以下になるように秒単位で指定してください。例 session_idle_seconds = 86400、session_max_idle_seconds = 604800。",
      )
      .with_config(file)
      .with_setting("authority.session_idle_seconds / authority.session_max_idle_seconds")
    })
  }
}

#[derive(Deserialize)]
#[serde(tag = "driver", rename_all = "lowercase")]
enum Storage {
  Postgresql {
    #[serde(default = "database_env")]
    url_env: String,
    path: Option<serde::de::IgnoredAny>,
  },
  Fjall {
    path: Option<serde::de::IgnoredAny>,
  },
}
fn database_env() -> String {
  "SOUSARC_DATABASE_URL".to_owned()
}
impl Storage {
  fn prepare(
    self,
    layout: &Layout,
  ) -> Result<Database, StartupError> {
    let file = layout.config();
    let path = match &self {
      Self::Fjall { path } | Self::Postgresql { path, .. } => {
        path
      }
    };
    if path.is_some() {
      return Err(StartupError::new(
        "ストレージの配置",
        "storage.path は旧配置の設定です。",
        "既存データをバックアップし、Fjall のデータを配備先の var/lib/sousarc/authority/db に移行してから storage.path を削除してください。",
      ).with_config(&file).with_setting("storage.path").with_target(layout.db().display()));
    }
    match self {
      Self::Postgresql { url_env, .. } => {
        Ok(Database::Postgresql(database_url(&file, &url_env)?))
      }
      Self::Fjall { .. } => Ok(Database::Fjall(layout.db())),
    }
  }
}

pub(crate) enum Database {
  Postgresql(String),
  Fjall(PathBuf),
}

impl Database {
  pub(crate) async fn open(
    self,
    file: &Path,
  ) -> Result<SharedStore> {
    match self {
      Self::Postgresql(url) => {
        sousarc_postgres::open(&url)
        .await
        .map_err(|error| {
          error.downcast::<StartupError>().unwrap_or_else(|_| {
            StartupError::new(
              "PostgreSQL の初期化",
              "PostgreSQL の保存先を開けません。",
              "接続先の稼働状態とデータベースの利用権限を確認してください。",
            )
          })
          .with_config(file)
          .with_setting("storage.url_env")
          .into()
        })
      }
      Self::Fjall(path) => {
        sousarc_fjall::open(&path).map_err(|error| {
          error.downcast::<StartupError>().unwrap_or_else(|_| {
            StartupError::new(
              "Fjall の初期化",
              "Fjall の保存先を開けません。",
              "データディレクトリの場所と起動ユーザーの読み書き権限を確認してください。",
            ).with_target(path.display())
          })
          .with_config(file)
          .into()
        })
      }
    }
  }
}

fn database_url(
  file: &Path,
  name: &str,
) -> Result<String, StartupError> {
  let cause = if name.is_empty() || name.contains(['=', '\0']) {
    "接続 URL を格納する環境変数の名前が無効です。"
  } else {
    match env::var(name) {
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
    }
  };
  Err(StartupError::new(
    "PostgreSQL の接続設定",
    cause,
    "storage.url_env に環境変数名を指定し、起動プロセスの環境で有効な接続 URL を設定してください。変数名の例は SOUSARC_DATABASE_URL です。",
  )
  .with_config(file)
  .with_setting("storage.url_env"))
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
  pub(crate) fn load(
    layout: &Layout,
  ) -> Result<Self, StartupError> {
    let file = layout.config();
    let config: Config = settings(&file)?;
    if config.authority.max_document_bytes == 0 {
      return Err(StartupError::new(
        "文書サイズ上限の設定",
        "文書の展開上限がゼロです。",
        "バイト数を正の整数で指定してください。例 max_document_bytes = 134217728。",
      )
      .with_config(&file)
      .with_setting("authority.max_document_bytes"));
    }
    let session_limits =
      config.authority.session_limits(&file)?;
    let storage = config.storage.prepare(layout)?;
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
    let images = config.images.prepare(&layout.images()).map_err(|_| StartupError::new(
        "画像ストレージの設定",
        "画像の保存先または容量の設定を利用できません。",
        "local は kind = \"filesystem\" とし、filesystem の root を省略してください。既存の原本を配備先の var/lib/sousarc/authority/images に移行するか、追加の保存先名ごとの .storages/storage-<名前> に移行してください。保存先の名前、ディレクトリ権限、S3接続用環境変数とアップロード上限も確認してください。",
      ).with_config(&file).with_setting("images"))?;
    Ok(Self {
      authority: config.authority,
      storage,
      auth: config.auth,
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
