use crate::compile::Resource;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Job {
  Compile,
  Deploy,
  Update,
  Create,
  Edit,
  Config,
  Startup,
  Ssdf,
  Systemd,
}

impl Job {
  pub(super) fn title(self) -> &'static str {
    match self {
      Self::Compile => "SousARCのコンパイル",
      Self::Deploy => "新規展開",
      Self::Update => "アップデート",
      Self::Create => "設定の作成",
      Self::Edit => "設定の編集",
      Self::Config => "コンフィグ起動チェック",
      Self::Startup => "起動構成のチェック",
      Self::Ssdf => "SSDFチェック",
      Self::Systemd => "systemd起動状況のチェック",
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
      Self::Path(Deploy) => {
        "配備ルートを入力します。次にプロファイル・対象と設定を選びます。/ には準備物が必要です。"
      }
      Self::Path(Update) => {
        "配備ルートを入力します。対象とプロファイルを読み取り、設定を開きます。サービスは再起動しません。"
      }
      Self::Path(Create) => {
        "作成先のディレクトリを入力します。既存の設定は上書きしません。"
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
        "prepare で作成した準備物のディレクトリを入力します。"
      }
      Self::Digest(_) => {
        "prepare が表示した SHA-256 を入力します。空欄で省略できます。"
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
  Settings,
  Verify,
  StartupChecks,
  Resources,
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
  pub(super) fn title(self) -> &'static str {
    match self {
      Self::Home => "作業を選んでください",
      Self::Delivery => "ビルド・展開",
      Self::Manage => "管理",
      Self::Settings => "設定",
      Self::Verify => "検証",
      Self::StartupChecks => "起動チェック",
      Self::Resources => Job::Compile.title(),
      Self::Profile(job) | Self::Roles(job) => job.title(),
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
      Self::Roles(Job::Deploy | Job::Create) => {
        "対象を選択し、設定エディタで内容を確認します。"
      }
      Self::Roles(Job::Edit | Job::Config) => {
        "必要ならファイルの種類、またはディレクトリ内の対象を指定してください。"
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

  pub(super) fn options(self) -> &'static [&'static str] {
    match self {
      Self::Home => {
        &["ビルド・展開", "管理", "検証", "引数一覧", "終了"]
      }
      Self::Delivery => {
        &["SousARCのコンパイル", "新規展開", "アップデート"]
      }
      Self::Manage => &["設定"],
      Self::Settings => &["作成", "編集"],
      Self::Verify => &[
        "起動チェック",
        "SSDFチェック",
        "systemd起動状況のチェック",
      ],
      Self::StartupChecks => {
        &["コンフィグ起動チェック", "起動構成のチェック"]
      }
      Self::Profile(Job::Deploy) => &[
        "Release  実展開（TLS は運用者が用意）",
        "Debug    開発用（開発用 TLS を生成）",
      ],
      Self::Profile(_) => {
        &["Release  最適化あり", "Debug    デバッグ用"]
      }
      Self::Roles(Job::Edit | Job::Config) => &[
        "自動判定（ディレクトリ内の設定をまとめて開く）",
        "Authority",
        "Content",
      ],
      Self::Roles(_) => {
        &["両方", "Authority のみ", "Content のみ"]
      }
      Self::Scope => &[
        "開発プレビュー（systemd --user）",
        "実展開（systemd システム）",
      ],
      Self::Location => &[
        "配備ルートの etc/sousarc/<役割>/ に作成",
        "指定ディレクトリ直下に作成",
      ],
      Self::Resources
      | Self::Input(_)
      | Self::Review
      | Self::Complete(_)
      | Self::Help => &[],
    }
  }

  pub(super) fn len(self) -> usize {
    if self == Self::Resources {
      Resource::INDIVIDUAL.len()
    } else {
      self.options().len()
    }
  }
}
