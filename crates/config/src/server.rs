use crate::{
  AuthConfig, IMAGE_REQUEST_OVERHEAD, ImageConfig, Inspection,
  Limits, PublicUrl, default_max_upload_bytes,
  image_request_limit, valid_env_name,
};
use serde::Deserialize;
use sousarc_layout::{Layout, Role};
use sousarc_model::external::default_max_relation_hops;
use sousarc_startup::StartupError;
use sousarc_transport::{
  decode, default_document_limit, relative, settings,
};
use std::{
  collections::{BTreeMap, BTreeSet},
  net::SocketAddr,
  num::{NonZeroU32, NonZeroU64},
  path::{Component, Path, PathBuf},
};

#[derive(Deserialize)]
pub struct AuthorityFile {
  #[serde(
    default = "crate::logging::authority_default",
    deserialize_with = "crate::logging::authority"
  )]
  pub logging: sousarc_log_schema::LoggingSettings,
  pub authority: Authority,
  pub storage: Storage,
  pub auth: AuthConfig,
  #[serde(default)]
  pub images: ImageConfig,
}
#[derive(Deserialize)]
pub struct Authority {
  pub listen: SocketAddr,
  pub cert: PathBuf,
  pub key: PathBuf,
  pub client_ca: PathBuf,
  #[serde(default = "default_document_limit")]
  pub max_document_bytes: usize,
  #[serde(default = "default_max_relation_hops")]
  pub max_relation_hops: NonZeroU32,
  #[serde(default)]
  pub batch_export_enabled: bool,
  pub session_idle_seconds: Option<NonZeroU64>,
  pub session_max_idle_seconds: Option<NonZeroU64>,
  pub search_dictionary: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(tag = "driver", rename_all = "lowercase")]
pub enum Storage {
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
  crate::DEFAULT_DB_ENV.to_owned()
}
#[derive(Deserialize)]
pub struct ContentFile {
  #[serde(
    default = "crate::logging::content_default",
    deserialize_with = "crate::logging::content"
  )]
  pub logging: sousarc_log_schema::LoggingSettings,
  pub content: Content,
  #[serde(default)]
  pub authority: DocumentLimits,
  #[serde(default)]
  pub images: ImageLimits,
}

#[derive(Deserialize)]
#[serde(default)]
pub struct ImageLimits {
  pub max_upload_bytes: usize,
}

impl Default for ImageLimits {
  fn default() -> Self {
    Self {
      max_upload_bytes: default_max_upload_bytes(),
    }
  }
}

impl ImageLimits {
  pub fn request_limit(&self) -> usize {
    self
      .max_upload_bytes
      .saturating_add(IMAGE_REQUEST_OVERHEAD)
  }
}

#[derive(Deserialize)]
pub struct DocumentLimits {
  #[serde(default = "default_document_limit")]
  pub max_document_bytes: usize,
  #[serde(default = "default_max_relation_hops")]
  pub max_relation_hops: NonZeroU32,
}

impl Default for DocumentLimits {
  fn default() -> Self {
    Self {
      max_document_bytes: default_document_limit(),
      max_relation_hops: default_max_relation_hops(),
    }
  }
}
#[derive(Deserialize)]
pub struct Content {
  pub listen: SocketAddr,
  pub public_url: Option<String>,
  pub cert: PathBuf,
  pub key: PathBuf,
  pub authority_url: String,
  pub authority_ca: PathBuf,
  pub client_cert: PathBuf,
  pub client_key: PathBuf,
  // Detect even non-string legacy values so the migration advice is consistent.
  ui_dir: Option<serde::de::IgnoredAny>,
  handle_store: Option<serde::de::IgnoredAny>,
  pub search_dictionary: Option<PathBuf>,
}

impl ContentFile {
  pub fn read(file: &Path) -> Result<Self, StartupError> {
    Self::read_with_inspection(file).map(|(config, _)| config)
  }

  /// Give preflight checks the exact inspection used by the service.
  pub fn read_with_inspection(
    file: &Path,
  ) -> Result<(Self, Inspection), StartupError> {
    let config = settings::<Self>(file)?;
    let inspection = config.inspect(file)?;
    Ok((config, inspection))
  }

  fn inspect(
    &self,
    file: &Path,
  ) -> Result<Inspection, StartupError> {
    let config = self;
    let obsolete = if config.content.ui_dir.is_some() {
      Some((
        "content.ui_dir",
        "ui_dir を削除し、cargo xtask deploy --dest DIR で Web の成果物を usr/share/sousarc/frontend に配置してください。",
      ))
    } else if config.content.handle_store.is_some() {
      Some((
        "content.handle_store",
        "handle_store を削除してください。既存のハンドルストアを引き継ぐ場合はサービスを停止し、DB の内容を var/lib/sousarc/content/db に移行してください。",
      ))
    } else {
      None
    };
    if let Some((setting, repair)) = obsolete {
      return Err(
        StartupError::new(
          "設定項目の確認",
          "旧構成の設定項目が指定されています。",
          repair,
        )
        .with_config(file)
        .with_setting(setting),
      );
    }
    let origin =
      authority_origin(file, &config.content.authority_url)?;
    validate_document_limit(
      file,
      config.authority.max_document_bytes,
    )?;
    image_request_limit(config.images.max_upload_bytes)
      .map_err(|_| StartupError::new(
        "画像サイズ上限の設定",
        "画像のアップロード容量の上限が正しくありません。",
        "バイト数を正の整数で指定してください。例 max_upload_bytes = 33554432。",
      ).with_config(file).with_setting("images.max_upload_bytes"))?;
    let cfg = &config.content;
    let tls = tls_paths(
      file,
      [
        ("content.cert", &cfg.cert),
        ("content.key", &cfg.key),
        ("content.authority_ca", &cfg.authority_ca),
        ("content.client_cert", &cfg.client_cert),
        ("content.client_key", &cfg.client_key),
      ],
    )?;
    validate_dictionary(
      file,
      Role::Content,
      cfg.search_dictionary.as_deref(),
    )?;
    Ok(Inspection {
      logging: self.logging,
      limits: Limits {
        max_document_bytes: config.authority.max_document_bytes,
        max_relation_hops: config
          .authority
          .max_relation_hops
          .get(),
        max_upload_bytes: config.images.max_upload_bytes,
      },
      listen: cfg.listen,
      authority_url: Some(origin),
      public_origin: None,
      public_url: cfg
        .public_url
        .as_deref()
        .map(PublicUrl::parse)
        .transpose()
        .map_err(|error| error.with_config(file))?,
      search_dictionary: cfg.search_dictionary.clone(),
      tls,
      environment: BTreeMap::new(),
      image_directories: vec![],
    })
  }
}
pub fn authority_origin(
  file: &Path,
  authority_url: &str,
) -> Result<url::Url, StartupError> {
  let cause = match crate::public_url::https_endpoint(
    authority_url,
  ) {
    Some((origin, "" | "/")) if origin.port() != Some(0) => {
      return Ok(origin);
    }
    Some((_, "" | "/")) => {
      "HTTPS の接続先ポートに 0 は指定できません。ポートを省略するか、1〜65535 を指定してください。"
    }
    _ => {
      "パス、クエリ、フラグメント、資格情報のない HTTPS オリジンが必要です。"
    }
  };
  Err(
    StartupError::new(
      "権威サーバーの接続先確認",
      cause,
      "HTTPS のホストと必要に応じてポートを指定してください。",
    )
    .with_config(file)
    .with_setting("content.authority_url"),
  )
}

impl Authority {
  pub const DEFAULT_IDLE: NonZeroU64 =
    NonZeroU64::new(86_400).unwrap();
  pub const DEFAULT_MAX_IDLE: NonZeroU64 =
    NonZeroU64::new(604_800).unwrap();

  /// The idle limits including the same defaults used by browsing sessions.
  pub fn session_seconds(
    &self,
    file: &Path,
  ) -> Result<(NonZeroU64, NonZeroU64), StartupError> {
    let idle =
      self.session_idle_seconds.unwrap_or(Self::DEFAULT_IDLE);
    let max = self
      .session_max_idle_seconds
      .unwrap_or(Self::DEFAULT_MAX_IDLE);
    if idle > max {
      return Err(StartupError::new(
        "閲覧セッション期限の設定",
        "無操作期限が上限を超えています。",
        "無操作期限が上限以下になるように秒単位で指定してください。例 session_idle_seconds = 86400、session_max_idle_seconds = 604800。",
      )
      .with_config(file)
      .with_setting("authority.session_idle_seconds / authority.session_max_idle_seconds"));
    }
    Ok((idle, max))
  }
}

impl Storage {
  fn validate(&self, file: &Path) -> Result<(), StartupError> {
    let path = match self {
      Self::Fjall { path } | Self::Postgresql { path, .. } => {
        path
      }
    };
    if path.is_some() {
      let error = StartupError::new(
        "ストレージの配置",
        "storage.path は旧配置の設定です。",
        "既存データをバックアップし、Fjall のデータを配備先の var/lib/sousarc/authority/db に移行してから storage.path を削除してください。",
      ).with_config(file).with_setting("storage.path");
      return Err(error);
    }
    if let Self::Postgresql { url_env, .. } = self
      && !valid_env_name(url_env)
    {
      return Err(database_failure(
        file,
        "接続 URL を格納する環境変数の名前が無効です。",
      ));
    }
    Ok(())
  }

  fn environment_setting(
    &self,
  ) -> Option<(&'static str, &str)> {
    match self {
      Self::Postgresql { url_env, .. } => {
        Some(("storage.url_env", url_env))
      }
      Self::Fjall { .. } => None,
    }
  }
}

pub fn database_failure(
  file: &Path,
  cause: &'static str,
) -> StartupError {
  StartupError::new(
    "PostgreSQL の接続設定",
    cause,
    "storage.url_env に環境変数名を指定し、起動プロセスの環境で有効な接続 URL を設定してください。変数名の例は SOUSARC_DATABASE_URL です。",
  )
  .with_config(file)
  .with_setting("storage.url_env")
}

pub fn image_failure(file: &Path) -> StartupError {
  StartupError::new(
    "画像ストレージの設定",
    "画像の保存先または容量の設定を利用できません。",
    "local は kind = \"filesystem\" とし、filesystem の root を省略してください。既存の原本を配備先の var/lib/sousarc/authority/images に移行するか、追加の保存先名ごとの .storages/storage-<名前> に移行してください。保存先の名前、ディレクトリ権限、S3接続用環境変数とアップロード上限も確認してください。",
  ).with_config(file).with_setting("images")
}

impl AuthorityFile {
  pub fn read(layout: &Layout) -> Result<Self, StartupError> {
    Self::read_with_inspection(layout).map(|(config, _)| config)
  }

  /// Read once, including the layout-dependent database check.
  pub fn read_with_inspection(
    layout: &Layout,
  ) -> Result<(Self, Inspection), StartupError> {
    let config = Self::read_for_maintenance(layout)?;
    let inspection =
      config.inspect_service(&layout.config())?;
    Ok((config, inspection))
  }

  /// Maintenance must still work when the public origin or TLS paths
  /// need repair. It reads the same typed file and uses the same stores.
  pub fn read_for_maintenance(
    layout: &Layout,
  ) -> Result<Self, StartupError> {
    let file = layout.config();
    let config = settings::<Self>(&file)?;
    config.validate_common(&file)?;
    Ok(config)
  }

  fn validate_common(
    &self,
    file: &Path,
  ) -> Result<(), StartupError> {
    let cfg = &self.authority;
    validate_document_limit(file, cfg.max_document_bytes)?;
    cfg.session_seconds(file)?;
    self.storage.validate(file)?;
    validate_dictionary(
      file,
      Role::Authority,
      cfg.search_dictionary.as_deref(),
    )?;
    self.images.validate().map_err(|_| image_failure(file))
  }

  fn inspect_service(
    &self,
    file: &Path,
  ) -> Result<Inspection, StartupError> {
    let cfg = &self.authority;
    let public_origin = self
      .auth
      .validate()
      .map_err(|error| error.with_config(file))?;
    let tls = tls_paths(
      file,
      [
        ("authority.cert", &cfg.cert),
        ("authority.key", &cfg.key),
        ("authority.client_ca", &cfg.client_ca),
      ],
    )?;
    let mut environment = BTreeMap::<_, BTreeSet<_>>::new();
    for (setting, name) in self
      .storage
      .environment_setting()
      .into_iter()
      .chain(
        self
          .auth
          .smtp
          .iter()
          .flat_map(|smtp| smtp.environment_settings()),
      )
      .chain(
        self
          .images
          .storages
          .values()
          .flat_map(|storage| storage.environment_settings()),
      )
    {
      environment
        .entry(name.to_owned())
        .or_default()
        .insert(setting);
    }
    Ok(Inspection {
      logging: self.logging,
      limits: Limits {
        max_document_bytes: cfg.max_document_bytes,
        max_relation_hops: cfg.max_relation_hops.get(),
        max_upload_bytes: self.images.max_upload_bytes,
      },
      listen: cfg.listen,
      authority_url: None,
      public_url: Some(PublicUrl::new(
        public_origin.clone(),
        self.auth.public_path.as_deref().unwrap_or_default(),
      )),
      public_origin: Some(public_origin),
      search_dictionary: cfg.search_dictionary.clone(),
      tls,
      environment,
      image_directories: self
        .images
        .image_directories()
        .map(str::to_owned)
        .collect(),
    })
  }
}

fn validate_document_limit(
  file: &Path,
  max_document_bytes: usize,
) -> Result<(), StartupError> {
  if max_document_bytes == 0 {
    return Err(StartupError::new(
      "文書サイズ上限の設定",
      "文書の展開上限がゼロです。",
      "バイト数を正の整数で指定してください。例 max_document_bytes = 134217728。",
    )
    .with_config(file)
    .with_setting("authority.max_document_bytes"));
  }
  Ok(())
}

fn validate_dictionary(
  file: &Path,
  role: Role,
  name: Option<&Path>,
) -> Result<(), StartupError> {
  // The layout subsequently checks the directory and its ancestors on disk.
  if let Some(name) = name
    && (name.as_os_str().is_empty()
      || !name
        .components()
        .all(|c| matches!(c, Component::Normal(_)))
      || name.to_string_lossy().contains('\0'))
  {
    return Err(StartupError::new(
      "検索辞書の配置",
      "辞書の指定が不正です。",
      "usr/share/sousarc/dictionaries 配下のディレクトリ名を指定してください。",
    ).with_config(file).with_setting(format!("{}.search_dictionary", role.name())));
  }
  Ok(())
}

fn tls_paths<const N: usize>(
  file: &Path,
  paths: [(&'static str, &Path); N],
) -> Result<Vec<(&'static str, PathBuf)>, StartupError> {
  paths.into_iter().map(|(setting, path)| {
    if path.as_os_str().is_empty() || path.to_string_lossy().contains('\0') {
      return Err(StartupError::new(
        "TLS の構成",
        "PEM ファイルのパスが無効です。",
        "対応する PEM ファイルのパスを文字列で指定してください。相対パスは設定ファイルのディレクトリが基準です。",
      ).with_config(file).with_setting(setting));
    }
    Ok((setting, relative(file, path)))
  }).collect()
}

/// Inspect the actual role-specific TOML using the service's own settings.
pub fn validate(
  role: Role,
  file: &Path,
  text: &str,
) -> Result<Inspection, StartupError> {
  match role {
    Role::Authority => {
      let config = decode::<AuthorityFile>(file, text)?;
      config.validate_common(file)?;
      config.inspect_service(file)
    }
    Role::Content => {
      decode::<ContentFile>(file, text)?.inspect(file)
    }
  }
}
