#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Job {
  Compile,
  Installer,
  Deploy,
  Update,
  Create,
  Edit,
  Ed25519,
  Mtls,
  DevCerts,
  Config,
  Startup,
  Ssdf,
  Systemd,
  Signatures,
}

impl Job {
  pub(super) fn title(self) -> &'static str {
    match self {
      Self::Compile => "SousARCのコンパイル",
      Self::Installer => "インストーラの作成",
      Self::Deploy => "新規展開",
      Self::Update => "アップデート",
      Self::Create => "設定の作成",
      Self::Edit => "設定の編集",
      Self::Ed25519 => "Ed25519 鍵ペアの生成",
      Self::Mtls => "サーバー間の相互 TLS 証明書の生成",
      Self::DevCerts => "開発用証明書の生成",
      Self::Config => "コンフィグ起動チェック",
      Self::Startup => "起動構成のチェック",
      Self::Ssdf => "SSDFチェック",
      Self::Systemd => "systemd起動状況のチェック",
      Self::Signatures => "配備物の署名検証",
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Field {
  Path(Job),
  Bundle(Job),
  Digest(Job),
  AuthorityUnit,
  ContentUnit,
}

impl Field {
  pub(super) fn optional(self) -> bool {
    matches!(
      self,
      Self::Path(Job::Compile)
        | Self::Digest(_)
        | Self::AuthorityUnit
        | Self::ContentUnit
    )
  }

  fn job(self) -> Job {
    match self {
      Self::Path(job)
      | Self::Bundle(job)
      | Self::Digest(job) => job,
      _ => Job::Systemd,
    }
  }

  fn hint(self) -> &'static str {
    use Job::*;
    match self {
      Self::Path(Installer) => {
        "新しい tar.gz ファイルの出力先を入力してください。"
      }
      Self::Path(Deploy | Signatures) => {
        "配備ルートを入力します。"
      }
      Self::Path(Update) => {
        "配備ルートを入力します。サービスは再起動しません。"
      }
      Self::Path(Create) => {
        "作成先のディレクトリを入力します。既存の設定は置換前に確認します。"
      }
      Self::Path(Ed25519 | DevCerts) => {
        "出力先を指定してください。新規または所有者専用のディレクトリを使用します。"
      }
      Self::Path(Mtls) => {
        "Authority と Content を展開した配備ルートを指定してください。"
      }
      Self::Path(Edit | Config) => {
        "配備ルート、設定ディレクトリ、または TOML ファイルのパスを入力します。"
      }
      Self::Path(Startup) => {
        "配備ルートを入力します。実際の起動や DB の変更は行いません。"
      }
      Self::Path(Ssdf) => {
        "配備ルートを入力します。署名済みのサーバー・Web の対応版を比較します。"
      }
      Self::Bundle(_) => {
        "準備物のディレクトリを入力します。インストーラの場合は payload/ を指定してください。"
      }
      Self::Digest(_) => {
        "索引の SHA-256 を入力します。空欄で省略できます。"
      }
      Self::AuthorityUnit => {
        "Authority ユニット名（空欄なら sousarc-authority.service）"
      }
      Self::ContentUnit => {
        "Content ユニット名（空欄なら sousarc-content.service）"
      }
      Self::Path(Compile | Systemd) => "",
    }
  }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Page {
  Home,
  Delivery,
  Manage,
  Keys,
  KeyReview(Job),
  Settings,
  Verify,
  StartupChecks,
  Resources,
  InstallerMode,
  InstallerReview,
  Source(Job),
  Targets(Job),
  Profile(Job),
  Roles(Job),
  Location,
  Scope,
  Input(Field),
  Review,
  Complete(Job),
  Help,
}

impl Page {
  pub(super) fn title(self, standalone: bool) -> &'static str {
    match self {
      Self::Home => "作業を選んでください",
      Self::Delivery if standalone => "展開",
      Self::Delivery => "ビルド・展開",
      Self::Manage => "管理",
      Self::Keys => "鍵・証明書",
      Self::KeyReview(job) => job.title(),
      Self::Settings => "設定",
      Self::Verify => "検証",
      Self::StartupChecks => "起動チェック",
      Self::Resources => Job::Compile.title(),
      Self::InstallerMode => Job::Installer.title(),
      Self::InstallerReview => "インストーラの作成内容の確認",
      Self::Profile(job)
      | Self::Roles(job)
      | Self::Source(job)
      | Self::Targets(job) => job.title(),
      Self::Location => Job::Create.title(),
      Self::Scope => Job::Systemd.title(),
      Self::Input(field) => field.job().title(),
      Self::Review => "コンパイル内容の確認",
      Self::Complete(_) => "■正常終了■",
      Self::Help => "引数一覧",
    }
  }

  pub(super) fn hint(self) -> &'static str {
    match self {
      Self::Resources => {
        "対象を複数選択できます。実行環境の展開は行いません。"
      }
      Self::Profile(_) => {
        "ビルドプロファイルを選んでください。"
      }
      Self::InstallerMode => "配備先の種類を選んでください。",
      Self::Roles(Job::Installer) => {
        "同梱するサービスを選んでください。"
      }
      Self::Source(_) => "配備に使う成果物を選んでください。",
      Self::Targets(Job::Deploy) => {
        "自動判定では同梱されたすべてのサービスを展開します。"
      }
      Self::Targets(Job::Update) => {
        "自動判定では同梱済みかつ配備済みのサービスを更新します。"
      }
      Self::Roles(Job::Deploy) => {
        "対象を選択してビルドします。完了後に配備先を指定してください。"
      }
      Self::Roles(Job::Create) => {
        "対象を選択します。両方を作成する場合は content.public_url の編集で auth.public_path も設定できます。"
      }
      Self::Roles(Job::Edit | Job::Config) => {
        "必要ならファイルの種類や対象を指定します。両方を開くと content.public_url と権威側の公開オリジン・配置パスを照合します。"
      }
      Self::Roles(_) => "照会するサービスを選んでください。",
      Self::Location => {
        "作成するファイルの配置方法を選んでください。"
      }
      Self::Scope => "サービスの状態のみを照会します。",
      Self::Input(field) => field.hint(),
      _ => "",
    }
  }
}
