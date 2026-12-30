use super::document::Path;
use crate::display::InputPolicy;
use crate::settings::{Field, Kind, State};
use anyhow::{Result, ensure};
use sousarc_config::{Authority, ImageConfig, Limits};
use sousarc_layout::Role;
use std::{net::SocketAddr, ops::RangeInclusive};
use toml_edit::{DocumentMut, Item, Value};

#[derive(Clone)]
pub(super) enum Rule {
  Text,
  Url,
  PublicPath,
  FilePath,
  Environment,
  Number(&'static str, RangeInclusive<i64>),
  Boolean,
  Choice(Vec<String>),
  Socket,
}

impl Rule {
  fn choice(options: &[&str]) -> Self {
    Self::Choice(
      options.iter().map(|value| (*value).into()).collect(),
    )
  }

  fn kind(&self, presence: &Presence) -> Kind {
    match self {
      Self::Text | Self::FilePath | Self::PublicPath => {
        Kind::Text
      }
      Self::Url => Kind::Url {
        optional: matches!(presence, Optional),
      },
      Self::Environment => Kind::Environment,
      Self::Number(unit, _) => Kind::Number(unit),
      Self::Boolean => Kind::Boolean,
      Self::Choice(options) => Kind::Choice(options.clone()),
      Self::Socket => Kind::Socket,
    }
  }

  fn decode(&self, item: &Item) -> Option<String> {
    match self {
      Self::Text
      | Self::Url
      | Self::PublicPath
      | Self::FilePath
      | Self::Environment
      | Self::Choice(_) => item.as_str().map(str::to_owned),
      Self::Socket => item
        .as_str()?
        .parse::<SocketAddr>()
        .ok()
        .map(|addr| addr.to_string()),
      Self::Number(_, _) => {
        item.as_integer().map(|value| value.to_string())
      }
      Self::Boolean => {
        item.as_bool().map(|value| value.to_string())
      }
    }
  }

  fn parse(
    &self,
    input: &str,
    allow_empty: bool,
  ) -> Option<Value> {
    match self {
      Self::Text if allow_empty || !input.trim().is_empty() => {
        Some(Value::from(input))
      }
      Self::Url if InputPolicy::Url.confirmable(input) => {
        Some(Value::from(input))
      }
      Self::PublicPath
        if sousarc_model::valid_public_path(input) =>
      {
        Some(Value::from(input))
      }
      Self::FilePath
        if !input.trim().is_empty()
          && !input.contains('\0') =>
      {
        Some(Value::from(input))
      }
      Self::Environment
        if sousarc_config::valid_env_name(input) =>
      {
        Some(Value::from(input))
      }
      Self::Number(_, range) => input
        .parse::<i64>()
        .ok()
        .filter(|n| range.contains(n))
        .map(Value::from),
      Self::Boolean => {
        input.parse::<bool>().ok().map(Value::from)
      }
      Self::Choice(options)
        if options.iter().any(|option| option == input) =>
      {
        Some(Value::from(input))
      }
      Self::Socket => input
        .parse::<SocketAddr>()
        .ok()
        .map(|addr| Value::from(addr.to_string())),
      _ => None,
    }
  }
}

#[derive(Clone)]
pub(super) enum Presence {
  Required(&'static str),
  Default(String),
  Optional,
}
use Presence::{Default, Optional, Required};

fn default_value(value: impl ToString) -> Presence {
  Default(value.to_string())
}
use Rule::{Boolean, Environment, Number, Socket, Text};

#[derive(Clone)]
pub(super) struct Spec {
  pub(super) path: Path,
  group: &'static str,
  label: String,
  hint: &'static str,
  rule: Rule,
  presence: Presence,
}

impl Spec {
  fn new(
    group: &'static str,
    label: &str,
    key: &str,
    rule: Rule,
    presence: Presence,
    hint: &'static str,
  ) -> Self {
    Self {
      path: Path::new(key),
      group,
      label: label.into(),
      hint,
      rule,
      presence,
    }
  }

  fn candidate(&self) -> &str {
    match &self.presence {
      Required(value) => value,
      Default(value) => value,
      Optional => "",
    }
  }

  pub(super) fn field(&self, doc: &DocumentMut) -> Field {
    let candidate = self.candidate();
    let (state, value) = match self.path.get(doc) {
      Ok(Some(item)) => {
        match self
          .rule
          .decode(item)
          .filter(|value| self.valid(value))
        {
          Some(value) => (State::Stored, value),
          None => (State::Invalid, candidate.into()),
        }
      }
      Ok(None) => (
        match self.presence {
          Required(_) => State::Required,
          Default(_) | Optional => State::Defaulted,
        },
        candidate.into(),
      ),
      Err(()) => (State::Invalid, candidate.into()),
    };
    Field {
      group: self.group,
      label: self.label.clone(),
      key: self.path.name(),
      hint: self.hint,
      kind: self.rule.kind(&self.presence),
      state,
      value,
    }
  }

  fn valid(&self, value: &str) -> bool {
    // Keep unsafe originals behind the editor's retained-value
    // placeholder. Only replacements go through the input policy.
    if matches!(self.rule, Rule::Url) {
      return !value.is_empty();
    }
    // Whitespace can be a valid existing file name. Keep the stricter
    // blank-input check for newly entered paths.
    if matches!(self.rule, Rule::FilePath) {
      return !value.is_empty() && !value.contains('\0');
    }
    // An explicitly stored empty optional path or environment variable is invalid.
    self
      .rule
      .parse(value, matches!(&self.presence, Default(value) if value.is_empty()))
      .is_some()
  }

  pub(super) fn encode(
    &self,
    input: &str,
  ) -> Result<Option<Value>> {
    if matches!(self.presence, Optional) && input.is_empty() {
      return Ok(None);
    }
    let value = self
      .rule
      .parse(input, matches!(&self.presence, Default(value) if value.is_empty()));
    ensure!(
      value.is_some(),
      "{} の入力形式または範囲が正しくありません。",
      self.path.display_name()
    );
    Ok(value)
  }

  pub(super) fn default(&self) -> Option<Value> {
    match &self.presence {
      Default(value) => {
        self.rule.parse(value, value.is_empty())
      }
      _ => None,
    }
  }
}

const USIZE_MAX: i64 = if usize::BITS >= 64 {
  i64::MAX
} else {
  usize::MAX as i64
};
const MAX_UPLOAD: i64 = if usize::BITS >= 64 {
  i64::MAX
} else {
  (usize::MAX - sousarc_config::IMAGE_REQUEST_OVERHEAD) as i64
};

// Logging is role-local. Missing fields stay implicit in old or partial
// configurations. New files receive the shared defaults in config::tables.
pub(super) fn logging(
  role: Role,
  defaults: &DocumentMut,
) -> Vec<Spec> {
  let mut fields = Vec::new();
  let mut field = |key: &str, label: &str, rule: Rule| {
    let path = Path::new(key);
    let item = path
      .get(defaults)
      .ok()
      .flatten()
      .expect("logging default");
    let value = rule.decode(item).expect("logging field type");
    let hint = sousarc_startup::setting_hint(key)
      .expect("logging hint")
      .1;
    fields.push(Spec::new(
      "ログ",
      label,
      key,
      rule,
      Default(value),
      hint,
    ));
  };
  for (key, label) in [
    ("logging.level", "アプリケーション"),
    ("logging.db_level", "DB"),
    ("logging.connection_level", "内部接続"),
  ] {
    field(
      key,
      label,
      Rule::choice(&[
        "ERROR", "WARN", "INFO", "DEBUG", "TRACE",
      ]),
    );
  }
  field(
    "logging.slow_db_ms",
    "低速 DB 操作",
    Number("ms", 1..=600_000),
  );
  field(
    "logging.segment_mib",
    "区画サイズ",
    Number("MiB", 1..=1024),
  );
  field(
    "logging.operational_cap_mib",
    "運用上限",
    Number("MiB", 4..=1_048_576),
  );
  field(
    "logging.audit_cap_mib",
    "監査上限",
    Number("MiB", 2..=1_048_576),
  );
  for (key, label) in [
    ("logging.application_days", "アプリケーション保持"),
    ("logging.db_days", "DB 保持"),
    ("logging.connection_days", "内部接続保持"),
    ("logging.error_days", "エラー保持"),
    ("logging.audit_days", "監査保持"),
  ] {
    field(key, label, Number("日", 1..=3650));
  }
  field(
    "logging.rolling.interval_seconds",
    "ローリング間隔",
    Number("秒", 1..=i64::from(u32::MAX)),
  );
  field(
    "logging.rolling.max_files",
    "運用ログの保持数",
    Number("本", 0..=i64::from(u32::MAX)),
  );
  if role == Role::Authority {
    for (key, label) in [
      ("logging.authority.key_rotation_days", "鍵の交代"),
      ("logging.authority.deleted_lookup_days", "削除後の照会"),
      (
        "logging.authority.pre_delete_history_days",
        "削除前の履歴",
      ),
    ] {
      field(key, label, Number("日", 1..=3650));
    }
  }
  fields
}

pub(super) fn limits() -> Vec<Spec> {
  let limits = Limits::default();
  vec![
    Spec::new(
      "容量と探索",
      "文書の展開上限",
      "authority.max_document_bytes",
      Number("バイト", 1..=USIZE_MAX),
      default_value(limits.max_document_bytes),
      "展開後の文書本体の最大バイト数です。両サーバーで同じ値を使います。",
    ),
    Spec::new(
      "容量と探索",
      "周辺関係の探索上限",
      "authority.max_relation_hops",
      Number("ホップ", 1..=u32::MAX as i64),
      default_value(limits.max_relation_hops),
      "外部 API と MCP で探索できる最大距離です。両サーバーで同じ値を使います。",
    ),
    Spec::new(
      "容量と探索",
      "画像のアップロード上限",
      "images.max_upload_bytes",
      Number("バイト", 1..=MAX_UPLOAD),
      default_value(limits.max_upload_bytes),
      "画像 1 ファイルの最大バイト数です。両サーバーで同じ値を使います。",
    ),
  ]
}

pub(super) fn connection(role: Role) -> Vec<Spec> {
  let mut specs = match role {
    Role::Authority => vec![Spec::new(
      "待受",
      "待受アドレス",
      "authority.listen",
      Socket,
      Required("127.0.0.1:9443"),
      "権威サーバーの IP アドレスとポートです。",
    )],
    Role::Content => vec![
      Spec::new(
        "待受",
        "待受アドレス",
        "content.listen",
        Socket,
        Required("127.0.0.1:8443"),
        "コンテンツ提供サーバーの IP アドレスとポートです。",
      ),
      Spec::new(
        "接続先",
        "権威サーバーの URL",
        "content.authority_url",
        Rule::Url,
        Required("https://localhost:9443"),
        "内部接続用の HTTPS オリジンです。公開用の配置パスは付けません。",
      ),
      Spec::new(
        "公開",
        "公開 URL",
        "content.public_url",
        Rule::Url,
        Optional,
        "例 https://example.test/apps/arc/。空欄は直下です。両方を編集中に変更すると、権威側の auth.public_path も更新します。",
      ),
    ],
  };
  add_tls(&mut specs, role, &crate::config::TLS_FIELDS);
  specs.push(Spec::new("検索", "辞書ディレクトリ名", &format!("{}.search_dictionary", role.name()), Rule::FilePath, Optional, "usr/share/sousarc/dictionaries 内の版別ディレクトリ名を指定します。空欄は辞書を使わない設定です。"));
  specs
}

fn add_tls(
  specs: &mut Vec<Spec>,
  role: Role,
  fields: &[crate::config::TlsField],
) {
  for field in fields {
    let spec = field.spec();
    if spec.role == role {
      specs.push(Spec::new(
        "TLS",
        spec.label,
        &format!("{}.{}", role.name(), spec.key),
        Rule::FilePath,
        Required(spec.default),
        "PEM ファイルのパスです。相対パスはこの設定ファイルを基準とします。",
      ));
    }
  }
}

pub(super) fn authority(doc: &DocumentMut) -> Vec<Spec> {
  let mut specs = vec![
    Spec::new(
      "文書",
      "文書の一括取得",
      "authority.batch_export_enabled",
      Boolean,
      default_value(false),
      "Web と外部 API で一括取得を許可します。外部 API では読取り権限と一括取得の許可も必要です。",
    ),
    Spec::new(
      "閲覧セッション",
      "無操作期限の既定値",
      "authority.session_idle_seconds",
      Number("秒", 1..=i64::MAX),
      default_value(Authority::DEFAULT_IDLE),
      "閲覧セッションの既定の無操作期限です。上限以下にしてください。",
    ),
    Spec::new(
      "閲覧セッション",
      "無操作期限の上限",
      "authority.session_max_idle_seconds",
      Number("秒", 1..=i64::MAX),
      default_value(Authority::DEFAULT_MAX_IDLE),
      "閲覧セッションの最大の無操作期限です。",
    ),
    Spec::new(
      "データベース",
      "DB の種類",
      "storage.driver",
      Rule::choice(&["fjall", "postgresql"]),
      Required("fjall"),
      "Fjall は配備先の DB 領域を使います。PostgreSQL を使う場合は接続 URL の環境変数名を指定します。",
    ),
  ];
  if Path::new("storage.driver").text(doc) == Some("postgresql")
  {
    specs.push(Spec::new(
      "データベース",
      "接続 URL の環境変数名",
      "storage.url_env",
      Environment,
      default_value(crate::config::DEFAULT_DB_ENV),
      "実際の接続 URL を格納する環境変数の名前です。",
    ));
  }
  specs.extend([
    Spec::new("認証", "公開オリジン", "auth.public_origin", Rule::Url, Required("https://localhost:8443"), "ブラウザーからアクセスする HTTPS オリジンです。既定ポートの :443、配置パス、末尾の / は省略します。"),
    Spec::new("認証", "配置パス", "auth.public_path", Rule::PublicPath, Optional, "配信側の content.public_url のパスに合わせます。例 /apps/arc。末尾の / は付けず、直下では空欄にしてください。"),
    Spec::new("認証", "RP ID", "auth.rp_id", Text, Required("localhost"), "公開オリジンのホスト名または対応する親ドメインを指定します。"),
    Spec::new("メール配送", "メール配送", "auth.email_delivery_enabled", Boolean, default_value(bool::default()), "メール確認を使用する場合に有効にします。"),
  ]);
  if Path::new("auth.email_delivery_enabled")
    .get(doc)
    .ok()
    .flatten()
    .and_then(Item::as_bool)
    == Some(true)
  {
    specs.extend([
      Spec::new("メール配送", "SMTP ホスト", "auth.smtp_host", Text, Required("localhost"), "SMTP サーバーのホスト名または IP アドレスです。"),
      Spec::new("メール配送", "SMTP ポート", "auth.smtp_port", Number("", 1..=u16::MAX as i64), Required("587"), "1〜65535 のポートを指定します。"),
      Spec::new("メール配送", "SMTP の TLS", "auth.smtp_tls", Boolean, Required("true"), "465 番では TLS、それ以外は STARTTLS を使います。無効化はループバックのみ可能です。"),
      Spec::new("メール配送", "送信元メールアドレス", "auth.mail_from", Text, Required("sousarc@example.test"), "配送に使用する送信元メールアドレスです。"),
      Spec::new("メール配送", "ユーザー名の環境変数名", "auth.smtp_username_env", Environment, Optional, "SMTP 認証を使う場合はパスワードの環境変数名と組で指定します。空欄なら省略します。"),
      Spec::new("メール配送", "パスワードの環境変数名", "auth.smtp_password_env", Environment, Optional, "SMTP 認証情報を格納する環境変数の名前です。空欄なら省略します。"),
    ]);
  }
  specs
}

pub(super) fn images(names: &[String]) -> Vec<Spec> {
  let images = ImageConfig::default();
  vec![
    Spec::new(
      "画像ストレージ",
      "新規画像の保存先",
      "images.active_storage",
      Rule::Choice(names.to_vec()),
      Default(images.active_storage),
      "新規登録時に使用する保存先です。旧画像の保存先は登録時の名前を使います。",
    ),
    Spec::new(
      "画像ストレージ",
      "アカウントの画像容量上限",
      "images.default_user_quota_bytes",
      Number("バイト", 0..=i64::MAX),
      default_value(images.default_user_quota_bytes),
      "1 アカウント分の画像容量です。既存の画像は削除されません。",
    ),
  ]
}

pub(super) fn storage(
  doc: &DocumentMut,
  name: &str,
  display_name: &str,
) -> Vec<Spec> {
  let path = Path::new("images.storages").child(name);
  let mut specs = Vec::new();
  let mut add = |label, key, rule, presence, hint| {
    let mut spec = Spec::new(
      "画像ストレージ",
      &format!("{display_name} / {label}"),
      key,
      rule,
      presence,
      hint,
    );
    spec.path = path.child(key);
    specs.push(spec);
  };
  let presence = if name == "local"
    && path.get(doc).is_ok_and(|item| item.is_none())
  {
    default_value("filesystem")
  } else {
    Required("filesystem")
  };
  add(
    "種類",
    "kind",
    if name == "local" {
      Rule::choice(&["filesystem"])
    } else {
      Rule::choice(&["filesystem", "s3"])
    },
    presence,
    "local は filesystem 固定です。追加保存先は filesystem または S3 を選べます。既存の原本を移行する場合は別の保存先名を設けてください。",
  );
  if name != "local"
    && path.child("kind").text(doc) == Some("s3")
  {
    add(
      "接続先",
      "endpoint",
      Rule::Url,
      Required("https://s3.example.org"),
      "S3 サービスの HTTPS 接続先です。開発試験ではループバックへの HTTP も使えます。",
    );
    add(
      "リージョン",
      "region",
      Text,
      Required("us-east-1"),
      "バケットのリージョンです。",
    );
    add(
      "バケット",
      "bucket",
      Text,
      Required("sousarc-private"),
      "非公開のバケット名です。",
    );
    add(
      "プレフィックス",
      "prefix",
      Text,
      Default(String::new()),
      "バケット内の保存先プレフィックスです。空欄なら省略時と同じです。",
    );
    add(
      "アクセスキーの環境変数名",
      "access_key_env",
      Environment,
      Required("SOUSARC_IMAGES_ACCESS_KEY"),
      "アクセスキーを格納する環境変数の名前です。",
    );
    add(
      "シークレットキーの環境変数名",
      "secret_key_env",
      Environment,
      Required("SOUSARC_IMAGES_SECRET_KEY"),
      "シークレットキーを格納する環境変数の名前です。",
    );
  }
  specs
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn required_tls_paths_match_the_template_by_role_and_key() {
    let (authority, content) = crate::config::tables().unwrap();
    let mut fields = crate::config::TLS_FIELDS;
    fields.reverse();
    let mut keys = std::collections::BTreeSet::new();
    for (role, table) in
      [(Role::Content, content), (Role::Authority, authority)]
    {
      let mut specs = Vec::new();
      add_tls(&mut specs, role, &fields);
      for spec in specs {
        let field = spec.field(&DocumentMut::new());
        assert!(matches!(field.state, State::Required));
        let (section, key) = field.key.split_once('.').unwrap();
        assert!(section == role.name());
        assert!(
          table[section][key].as_str()
            == Some(field.value.as_str())
        );
        assert!(keys.insert(field.key));
      }
    }
    assert_eq!(keys.len(), fields.len());
  }
}
