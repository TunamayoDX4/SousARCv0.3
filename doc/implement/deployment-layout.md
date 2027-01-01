# SousARC の配備ルートと更新単位

配備先は一つのルートと、そこに含まれるサービス種別の組で識別する。開発用は既定で worktree の `.sousarc/dev`。専用の本番用ディレクトリと OS の `/` を同じ配置規則で扱う。後者に書き込むのは、準備済み成果物を適用する管理者だけとする。

## 両サービスを配置したときの構成

両サービスの配備物は同じルートにまとめられる。次の図の `<role>` は `authority` または `content` で、実際には別々のディレクトリやファイルがある。

```text
<root>/
├── usr/
│   ├── bin/
│   │   ├── sousarc-authority-server
│   │   ├── sousarc-content-server
│   │   └── sousarc-logs                         Linux の閲覧ツール
│   └── share/sousarc/
│       ├── info/
│       │   ├── build-info-<role>.json
│       │   ├── build-info-web.json
│       │   ├── build-info-logs.json             閲覧ツールがある場合
│       │   ├── manifest-logs.json{,.sig}        同上
│       │   ├── manifest-<role>.json
│       │   └── manifest-<role>.json.sig
│       ├── keys/
│       │   ├── {private,public}/                共通署名鍵
│       │   └── <role>/{private,public}/        サービス別の署名鍵と証明
│       ├── assets/{images,fonts,sounds}/
│       ├── dictionaries/
│       └── frontend/                           Web の公開ファイル
├── etc/sousarc/<role>/
│   ├── <role>-server.toml
│   └── tls/
└── var/
    ├── lib/sousarc/<role>/
    │   ├── db/
    │   ├── connect-keys/{private,public}/
    │   ├── log-state/maintenance/             区画管理と保守ログの引渡し
    │   ├── log-keys/                          Authority のみ
    │   ├── log-admin/used/                    Authority のみ
    │   └── images/                            Authority のみ
    ├── log/sousarc/<role>/                    JSONL 原本とエラー抜粋
    └── cache/sousarc/<role>/
```

`assets`、`frontend`、`build-info-web.json` は Content 用。共通鍵は一つの配備ルートごとに生成する。別々のルートへ配備した場合、サービス間通信には TLS の証明書と信頼設定を使う。

## ビルド情報を読む

ビルドで埋め込んだ JSON は `--build-info` で確認できる。起動時は、指定ルートの JSON と実行ファイル内の値をバイト単位で照合する。[スキーマの定義](../../crates/layout/src/info.rs)・[情報の収集](../../crates/xtask/src/compile/provenance.rs)・[起動時の確認](../../crates/layout/src/runtime.rs)

| JSON の項目 | 記録する内容 |
| --- | --- |
| `schema_version`・`component`・`version` | 形式の版（現行は 2）、対象サービス、SousARC の版 |
| `ssdf_schema_version` | 各サービスと Web が扱う文書スキーマの版。形式 v1 はこの項目を持たず、署名を検証できても文書の対応版は不明 |
| `log_schema_version` | 新しい両サーバーでは 1。旧配備で省略された場合はログの対応版が不明。Web のビルド情報には含めない |
| `git` | `commit`、`branch`、作業ツリーに変更があるかを表す `dirty`。新規生成時はブランチ名を取得せず `branch` を `null` に固定 |
| `environment`・`built_at` | OS、CPU、rustc、Cargo、ターゲットトリプルと、ビルド開始時の UTC 日時（RFC 3339） |
| `build` | `command`、`mode`（`development`・`deployment`・`system`）、`target`、`release`、論理ルート `destination`（通常は `.`、システム用は `/`。旧配備では作成時のパス） |
| `paths` | 実行ファイル、設定、鍵、データ、ログ、キャッシュなどの論理絶対パス。例えば Authority の `db` は `/var/lib/sousarc/authority/db` |

環境変数の一覧や接続 URL、鍵の内容は記録しない。`--build-info` で出力できるのは、ホストのビルド対象・OS・CPU と一致し、版・時刻・配置先を検証した正規の JSON に限る。コンパイラーと Cargo の版は製品名と版番号、配置先は `.` または `/`。旧版の署名済みファイルは更新用に読み込める。JSON は 64 KiB まで、署名対象の一覧は 16 MiB まで。実行ファイルと Web のファイルは分割して SHA-256 を計算する。

## 実装の分担

- 引数は既存の `clap` の `derive` と `env` を使う。[共通の ServerArgs](../../crates/layout/src/lib.rs) を両サービスに組み込み、Authority のサブコマンドの前後で同じ指定を受け付ける。
- [コンパイル処理](../../crates/xtask/src/compile.rs) は、選んだサービスをプロファイルごとにまとめて Cargo に渡す。実行ファイルの位置は Cargo が出力した `compiler-artifact` から取得する。Web は Content と独立して更新できる。
- [配備処理](../../crates/installer/src/distribution/plan.rs) が初回のみ作成する項目と差し替える項目を分ける。[署名処理](../../crates/layout/src/signature.rs) は署名の検証を両サービスと共有する。[権限処理](../../crates/installer/src/permissions.rs) は配置先と役割から所有者とモードを決める。

## 共有契約

- 配置の正本は [sousarc-layout](../../crates/layout/src/paths.rs) の `Paths::for_role`。JSON のパスは指定ルート内の論理絶対パスで、ホスト上のパスを組み立てるのは `Layout`。不明な版・役割の取り違え・配置パスの上書きは拒否する。
- Cargo パッケージ名は `sousarc-authority` と `sousarc-content`。ターゲット名は末尾に `-server` を付ける。各バイナリは該当する `SOUSARC_BUILD_INFO_AUTHORITY` または `SOUSARC_BUILD_INFO_CONTENT` をコンパイル時の `option_env!` から直接取り込む。値は配置する UTF-8 JSON とバイト単位で同一。通常の Cargo テストを可能にするため、値のないバイナリもコンパイルはできるが配備用として起動しない。
- 起動時の優先順は `--sousarc-root-dir`、`SOUSARC_ROOT_DIR`、`/`。管理操作も同じ規則に従う。`--build-info` は配置や実行時設定がなくても埋め込み情報を出力する。旧 `--config` は廃止。
- `usr/share/sousarc/info/build-info-<role>.json` はサーバーに対する情報。`build-info-web.json` は Content のフロントエンドの情報で、component は content、build.target は web。開発時の Web 単独更新でサーバーの情報を書き換えない。
- `usr/share/sousarc/info/manifest-<role>.json` に実行ファイルとその JSON、Content ではフロントエンド一式と Web の JSON も含める。一覧に対する署名は `.json.sig`。未知のファイルを含むフロントエンド、リンク、余分な特殊ファイルは拒否する。開発中は Content のサーバー組と Web 組の片方だけでも構築可能とし、起動と完全検査は両方を要求する。
- 共通鍵は `usr/share/sousarc/keys/{private/signature-priv.pem,public/signature.pem}`。同ディレクトリ直下の `authority` と `content` にそれぞれ `private/as_product-priv.pem`・`public/as_product.pem` と `private/cs_product-priv.pem`・`public/cs_product.pem` を置く。公開鍵と役割の組に共通鍵で署名し、公開鍵の隣の `.pem.sig` に格納する。初版は Ed25519。信頼の起点は管理者が保護する配備先の共通公開鍵。配布元そのものの身元を証明する仕組みではない。
- 既存鍵は再利用する。鍵の欠損や不一致、旧形式のディレクトリへの誤更新は変更前に失敗させる。鍵、DB、原本、運用者の辞書・共通アセット、ログとキャッシュは更新で置換しない。設定の変更はエディタで確認した場合だけ適用する。

Linux の閲覧ツールは `sousarc-logs` パッケージ。実行ファイルと専用のビルド情報 v1 を `manifest-logs.json` で束ね、共通署名鍵で独立して署名する。`verify` は4点がすべて欠けた場合にツールなしを許容する。`verify --with-logs` は4点を必須にして対応版を検査する。部分欠落はどちらでも失敗する。[配置と署名の定義](../../crates/layout/src/logs.rs)

対話端末では `sousarc-logs --root ROOT` で同じ配備ルートの `var/log/sousarc/{authority,content}` を直接読む。閲覧時に必要なのは対象パスの検索権と原本の読取権。署名・設定・DB・秘密鍵・区画管理情報の読取は不要。[閲覧の条件](logging.md#view)

## データと設定の分担

[公開 URL の設定](public-url.md)で配置パスを指定しても、ファイルの配置は同じ。配信側は `usr/share/sousarc/frontend/` を公開入口に対応させる。たとえば `/apps/arc/assets/` の配信元は `usr/share/sousarc/frontend/assets/` になる。

各役割の `etc/sousarc/<role>/<role>-server.toml` に動作設定を置く。Fjall の `storage.path`、`content.handle_store`、`content.ui_dir` は省略し、明示された場合は旧構成として修正方法を案内する。PostgreSQL は `storage.url_env` を維持する。ローカル画像は `var/lib/sousarc/authority/images` を基準とし、組み込み local の root は省略する。別の保存先を併用する場合にも S3 の設定を維持する。

TLS は各 TOML に対して相対指定する。既定は `tls/` 配下で、Authority は authority.pem・authority.key・client-ca.pem、Content は web.pem・web.key・authority-ca.pem・client.pem・client.key と、公開 HTTPS を自動生成した場合の public-ca.pem を使う。実展開では[相互 TLS と公開 HTTPS](deploy.md#鍵と証明書を生成する) の持ち込みと自動生成を別々に選べる。相互 TLS の6ファイルと公開 HTTPS の3ファイルのうち、選択したグループを展開処理でまとめて配置する。公開 HTTPS、内部サーバー、内部クライアントはそれぞれ専用の CA を使う。辞書を使う場合は `search_dictionary` に `usr/share/sousarc/dictionaries` 内の版別ディレクトリ名を指定する。

実行ユーザー用の `var/lib/sousarc/<role>` に db と connect-keys/{private,public} を作成する。Authority の画像原本もこの領域に保存する。配信用ハンドルの DB は Content の db を直接使用する。JSONL は `var/log/sousarc/<role>/` に出力する。`log-state` と `log-keys`、保守・本人照会用の `log-admin` は DB と同じ役割別データ領域に置き、更新による差し替えから除く。承認台帳は管理者が独立して用意する。[原本・閲覧・照会の分離](logging.md)

## 権限と適用

通常のディレクトリと実行ファイルは 0755、通常ファイルは 0644、秘密鍵ディレクトリは 0500、署名秘密鍵は 0400、サービスが検証に使う公開鍵は 0644 とする。設定のディレクトリは 0750、設定ファイルは 0640。実行時領域は 0700、内部の通常ファイルは 0600 とする。OS 直下では配布物を root が所有し、設定は root と対象サービスのグループ、実行時領域は対象サービスのユーザーとグループが所有する。Content の設定の所有者とグループは `root:sousarc-content`、Authority は `root:sousarc-authority`。専用ルートは実行ユーザーの所有とする。

Linux では [役割別のログディレクトリだけを委任](logging.md#delegation) できる。所有 UID は実行ユーザーのまま、ディレクトリを専用の非ゼロ GID と 2750 にし、同じ GID の 0640 の原本を許す。既存の 0600 も有効。拡張アクセス ACL とデフォルト ACL は使わない。配備検査・更新は既存の所有権やモードを変更しない。

管理パスは固定の項目に限定し、既存の共有ディレクトリの権限を変更しない。準備物から指定された任意の配置パスやコマンドは受け付けない。更新時は変更単位を配置先と同じファイルシステム内で退避し、配置または検証に失敗した場合は逆順に復元する。

## コマンドと選択単位

| cargo xtask の引数 | 対象 |
| --- | --- |
| `build [authority\|content\|logs\|wasm\|tests\|all]... [--out DIR] [--debug\|--release]` | コンパイル専用。既定は両サーバーと WASM、Linux では閲覧ツールも含む Release。`all` はテストと補助プログラムも含む。 |
| `dev-build [all\|authority\|content\|servers\|web] [--dest DIR] [--release]` | 既定は開発用の両サービスと Web。content は Web を含み、servers は Web を除く。Linux では web 単独を除き、閲覧ツールも追加・更新する。 |
| `deploy [all\|authority\|content] --dest DIR [--debug\|--release] [--interactive] [--internal-tls existing\|generate] [--public-https existing\|generate] [--public-host NAME]` | 既定は本番用の Release、--debug は開発用。別サービスを後から追加できる。 |
| `keys mtls --dest DIR` | 両サーバーの配備先で、内部 TLS 一式を生成する。再発行時は[置換方法を選択する](deploy.md#conflicts)。 |
| `keys ed25519 --dir DIR` | 単独の Ed25519 鍵ペアを PEM 形式で生成する。 |
| `dev-certs DIR` | localhost 開発用の公開 HTTPS と相互 TLS 一式を生成する。 |
| `update [all\|authority\|content] --dest DIR [--release] [--interactive] [--with-logs]` | 配置済みサービスとプロファイルを引き継ぐ。Linux では対応版が揃うと同梱の閲覧ツールも追加・更新する。`--with-logs` はツールを必須にする。稼働中サービスは再起動しない。 |
| `installer [all\|authority\|content] --out FILE [--debug\|--system]` | [単体ツールと配布物](installer.md)を tar.gz にまとめる。 |
| `prepare [all\|authority\|content] --out DIR [--release]` | 一般ユーザーが OS 直下への配置に使う成果物を準備する。 |
| `deploy` または `update` に `--dest DIR --from PAYLOAD [--sha256 HEX]` | ビルドせずに適用する。Linux の `/` にはシステム用が必要。v2・v3 は配布物の一部のサービスも選べる。閲覧ツールを含む Linux 配布物は v3。 |
| `verify --dest DIR [--with-logs]` | 配備された全サービスの鍵、署名、配置、権限を検証する。`--with-logs` は閲覧ツールを必須にする。 |

メニューの新規展開・アップデートと `--interactive` は、承認した設定変更を成果物と同じ手順で適用・復元する。設定は署名対象から除く。対話なしの更新では設定の原文を保持する。[設定だけを作成・編集する](config.md) ・ [起動前に検査する](deploy.md#起動前に検査する)

Linux の `preview` は `SOUSARC_ROOT_DIR` または開発用の既定ルートを使う。PostgreSQL 用の環境ファイルは `etc/sousarc/authority/database.env`。両サービスを更新するときは旧成果物を退避し、停止と差し替えの後で起動・HTTPS 応答確認を行う。失敗時には成果物を復元し、元の起動状態に戻す。
