# プロセスと設定の接続

両サーバーに同じ配備ルートを指定すると、それぞれが自分の設定ファイルを読み込む。別々に配置した場合は各ホストで対応するルートを指定する。

| 役割 | ルートから見た設定ファイル | 主な設定 |
| --- | --- | --- |
| 権威 | `etc/sousarc/authority/authority-server.toml` | 待受先、認証、DBの種類、画像保存先、文書の上限 |
| コンテンツ提供 | `etc/sousarc/content/content-server.toml` | 公開HTTPSの待受先、権威への接続、文書と画像の上限 |

## 公開 URL を設定する

直下で運用する場合は従来の設定をそのまま使えます。[指定パスでの公開](public-url.md)では、配信側の `content.public_url` に `https://www.tmdx4-lab.jp/sousarcv3` のような外部から見える URL を設定します。権威側は `auth.public_origin = "https://www.tmdx4-lab.jp"` と `auth.public_path = "/sousarcv3"` に分けます。内部通信の `content.authority_url` は変更しません。

両サービスを設定エディタで開き、配信側の公開 URL を編集すると、配置パスが権威側に反映されます。直下に戻すときは、公開 URL 欄で Ctrl+U、Enter の順に押して空欄を確定します。両方を開いていれば `content.public_url` と `auth.public_path` の両方を省略する設定になります。保存前の変更一覧で両側の変更を確認してください。公開オリジンや RP ID は別の設定です。既存の不一致や片側だけのサブパス指定がある場合は、両側の値を照合してから保存します。

## 開発用の設定ファイルを生成する

[単体インストーラ](installer.md)でも「管理 → 設定」を使えます。以下の `config`、`check`、`verify` は `cargo xtask` を `./sousarc-installer/sousarc-installer` に置き換えて実行できます。設定の作成・編集に配布物の `payload/` は不要です。

設定を先に作成すると、展開前にサーバーごとの内容を確認できます。端末で `cargo xtask` を実行し、「管理」→「設定」→「作成」または「編集」を選びます。「ビルド・展開」から新規展開やアップデートを選んでも、同じエディタで設定を確認できます。

```sh
cargo xtask config create --dest .sousarc/local
cargo xtask check config .sousarc/local
cargo xtask deploy --debug --dest .sousarc/local
cargo xtask verify --dest .sousarc/local
```

`config create` は既定で両方の設定を作ります。対象を `authority` または `content` に絞ることもできます。`--dest` は配備ルート、`--dir` はTOMLを直接保存するディレクトリを指定します。対象ファイルが既にある場合は、テンプレートから作り直す前に[置換方法を選びます](deploy.md#conflicts)。元の内容を編集するには `config edit` を使います。端末ではエディタが開き、`--defaults` または非対話実行では既定のファイルを作成します。`--interactive` を指定すると、対話できない場合に作成を中止します。

```sh
cargo xtask config create authority --dir ./settings --defaults
cargo xtask config edit ./settings/authority-server.toml
cargo xtask config create --dir ./pair --defaults
cargo xtask config edit ./pair
cargo xtask check config ./pair
cargo xtask config edit .sousarc/local
cargo xtask config edit .sousarc/local --role content
```

`config edit` には対話端末が必要です。`config edit` と `check config` は、TOMLファイル、配備ルート、または `--dir` で作成した設定ディレクトリを開けます。ディレクトリを指定すると、そこにある両方の設定が対象になります。配備用とディレクトリ直下の両方に設定があれば、ファイル名まで指定してください。独自のファイル名で種類を判定できない場合は `--role authority` または `--role content` を指定します。

### エディタで確認して保存する

各項目を編集し、変更するキーと保存先を確認してからファイルに反映できます。

1. TabとShift+Tabで画面を切り替えます。両方を開いた場合は、文書サイズ、関係探索、画像サイズの上限を共通の画面で設定します。値に差があるときは採用する値を確定してください。
2. ↑↓で項目を選び、Enterで編集します。文字列はカーソル移動や追記、Ctrl+Uでの消去ができます。選択肢は↑↓で変更します。待ち受け先はIPv4またはIPv6アドレスとポートをTabで切り替えて入力します。Enterで確定し、Escで項目の編集を取り消します。操作に迷った場合は一覧でF1を押してください。
3. Ctrl+Sで検証します。既定値のある不足項目は補完されます。既定値のない必須項目は、候補を使う場合も項目を開いて確定してください。
4. 「変更と保存先の確認」でEnterを押すと保存します。展開や更新から開いた場合は、設定とビルド成果物を一緒に適用します。確認画面のEscで編集に戻り、Ctrl+Cで作業を中止できます。両サーバーの実展開では続いて「サーバー間の相互 TLS」と「公開 HTTPS の証明書」の順に、それぞれ持ち込みか自動生成かを選びます。公開 HTTPS の設問でEscを押すと相互 TLS の選択に戻れます。

**（元の値を保持）**　元の設定値は下書きに残っています。そのままEnterで戻れば、保存しても元の値が残ります。文字入力や貼り付けで置換を始め、Escで取り消せます。入力した文字をBackspaceやDeleteで全て消すと元の値の保持に戻ります。値を空にする場合はCtrl+Uを押してEnterで確定してください。任意項目は省略され、必須項目には入力を求められます。

**未知の設定がある場合**　権威サーバーが拒否する `auth.api_verifier`、`images`、`images.storages.<名前>` 内の未知キーは読み込み時に警告します。保存時に削除対象を一覧で確認し、同意した後に最終確認へ進みます。取り消した場合は元のファイルが残ります。それ以外の未知キーは保持します。データの移行が必要な旧設定は自動削除しません。

**エディタで開けない形式**　設定の節を項目の順番だけで表す配列や、エディタが扱える範囲を超えた整数を読み込むと、元のファイルを変更せずに編集を中止します。配列で表した節は、各項目の名前を指定するTOMLの表に直してください。`auth.api_verifier.enabled = ["http", "mcp"]` のように値そのものが配列の項目はそのまま編集できます。

**URLの編集**　公開 URL（`content.public_url`）、公開オリジン（`auth.public_origin`）、権威サーバーのURL（`content.authority_url`）、S3の接続先（`images.storages.<名前>.endpoint`）はURL全体を1行で表示します。←→で移動してホストやポートだけを修正できます。S3のループバック接続ではHTTPも使えます。

**入力中の表示に注意**　URL欄では `@`、クエリ、フラグメント、秘密鍵本文を拒否します。認証情報を含むURLを貼り付けても入力欄は変わりません。手入力したユーザー名や数字はホストやポートと区別できず表示されるので、認証情報を入力しないでください。一般の文字列欄では引き続き `://` を含む入力を一時的に伏せます。非表示の画像保存先が複数ある場合は、編集を終えるまで同じ番号で識別できます。

DB・SMTP・S3の認証情報は環境変数に設定し、エディタには環境変数の名前だけを入力します。文字、数字、下線、ハイフン、ピリオドを使用できます。既存の名前にそれ以外の文字が含まれる場合は、エディタでは「（元の値を保持）」と表示します。接続URLを誤って設定した場合は、正しい変数名に置き換えてください。

「API 検証」のHTTP・MCPと表示順は、利用者向けの検証画面に表示する方式を指定します。サーバーのAPIやMCPの提供自体は停止しません。

### DBと証明書を選ぶ

初回の展開前にDBとTLSの設定を確認すると、起動時に必要な環境変数やファイルを準備できます。

- 権威側でFjallを選ぶと `var/lib/sousarc/authority/db` を使う。PostgreSQLを選ぶ場合は、接続URLを保持する環境変数の名前を入力する。既定は `SOUSARC_DATABASE_URL`。起動前に権威側で値を設定する。
- 既存の証明書を選ぶ場合は、下表のTLS設定にPEMファイルのパスを指定する。相対パスの起点は各TOMLの所在。開発用証明書を生成した場合は両者の `tls/` に必要なファイルが入り、ブラウザーの開発用プロファイルではコンテンツ側の `tls/public-ca.pem` を信頼する。
- `gen-config` は既存の設定や生成対象の証明書がある場合に[置換方法を確認する](deploy.md#conflicts)。対話を省くとFjallと既定のTLSパスで設定ファイルだけを生成する。開発用ビルドは既定パスに証明書一式がなければ初回に発行する。既定パスに一部だけ残っている場合は置換を承認して一式を再生成できる。実展開での[相互TLSと公開HTTPSの自動生成](deploy.md#鍵と証明書を生成する)は別々に指定できる。
- `gen-config DIR --interactive` で localhost 向けの設定を作る場合も、相互TLSと公開HTTPSの準備方法を順に選ぶ。ファイルパスを入力するのは持ち込みにしたグループだけ。標準入力から回答を渡す場合は、従来のTLSの回答の直後に、公開HTTPSの回答を1行追加する（1は持ち込み、2は自動生成）。

設定を変えたら対象のサーバーを再起動する。文書の上限 `authority.max_document_bytes` と画像1枚の上限 `images.max_upload_bytes` は、どちらも1以上の値を両ファイルでそろえる。旧版でコンテンツ側だけ0にしていた場合は更新前に修正する。アカウントごとの画像容量 `images.default_user_quota_bytes` には0も指定できる。

DBやWebの保存先は [配備ルート](deployment-layout.md) から決まる。旧 `storage.path`、`content.ui_dir`、`content.handle_store` とファイルシステム保存先の `root` は、[既存データを移行](deploy.md#旧構成から移行する)してから削除する。

## 周辺関係の探索距離を変更する

外部APIとMCPで周辺関係をたどるときに指定できる最大距離は、既定で8ホップです。変更する場合は、`authority-server.toml` と `content-server.toml` の両方の `[authority]` 節で `max_relation_hops` に同じ値を設定し、両サーバーを再起動します。設定値は1から4,294,967,295までの整数です。既定より大きい値も小さい値も指定できます。

たとえば上限を12にするには、両ファイルの既存の `[authority]` 節に次の項目を設定します。

```toml
max_relation_hops = 12
```

距離の上限を変更しても、複数ホップの探索1回あたりに処理できる候補とタグ照会の合計は16,384件です。[周辺関係の取得](external-api.md#周辺関係の取得)

## 文書の一括出力を許可する

権威サーバーの `authority-server.toml` の既存の `[authority]` 節に次の項目を追加し、権威サーバーを再起動します。複数台で運用する場合は全台を同じ設定にします。

```toml
batch_export_enabled = true
```

既定は `false` です。無効にすると Web の一括 ZIP、REST の `QUERY /document-exports`、MCP の `get_documents` を止めます。既存の単独読取り、検索、復元用ファイルの転送は使えます。負荷を制限するため、指定件数が1件でも一括取得には同じ制限がかかります。外部アプリには [PAT または OAuth での個別許可](document-export.md#利用を許可する)も必要です。サーバー設定を変更しても個別の許可はそのまま残ります。

## 閲覧セッションの無操作期限を変更する

APIやMCPで開いた文書の位置を保持する期間は、権威サーバーの `authority-server.toml` の既存の `[authority]` 節で設定します。次の値は既定の24時間と上限の7日間を秒で表したものです。

```toml
session_idle_seconds = 86400
session_max_idle_seconds = 604800
```

どちらも正の整数で、既定値は上限以下にします。権威サーバーを再起動すると、新たに作成するセッションに適用されます。クライアントは作成時に `idle_seconds` で期間を短くしたり、設定上限まで延ばしたりできます。PATの有効期限に達するとセッションへのアクセスも終了します。[閲覧セッションの使い方](browsing.md)

## API検証に表示する方式を選ぶ

利用者が「API設定」から試せる方式を選ぶには、権威サーバーの `authority-server.toml` に次の節を設定し、権威サーバーを再起動します。「API検証」のプルダウンには記載した順に方式が並びます。

```toml
[auth.api_verifier]
enabled = ["http", "mcp"]
```

HTTPだけを表示するには `["http"]`、MCPだけなら `["mcp"]` を指定します。空配列 `[]` にすると「API検証」と「検証に使う」が非表示になります。この設定を省略した場合はHTTPとMCPの両方を表示します。外部クライアントからの呼び出しには、各トークンに付与された権限が適用されます。[検証画面を使う](account-options.md)

## 画像の保存先と上限を変える

[画像管理](images.md)の保存先を変更する場合は、DB上の台帳と画像原本を一緒に保全する。既定の `local` は `var/lib/sousarc/authority/images` を使う。FjallとPostgreSQLのどちらでも同じ配置になる。

`authority-server.toml` の生成時の既定値は次のとおり。

```toml
[images]
active_storage = "local"
default_user_quota_bytes = 268435456
max_upload_bytes = 33554432

[images.storages.local]
kind = "filesystem"
```

`default_user_quota_bytes` は1アカウント分、`max_upload_bytes` は1ファイル分。いずれもバイト単位。使用量を下回る値に上限を変更しても既存ファイルは消えない。新しい画像を登録できるのは空き容量に収まる場合のみ。`content-server.toml` には次の設定だけを置き、1枚の上限を両プロセスでそろえる。

```toml
[images]
max_upload_bytes = 33554432
```

ファイルシステム上の保存先を追加する場合は、英小文字・数字・ハイフン・アンダースコアで名前を付ける。例えば `[images.storages.archive]` に `kind = "filesystem"` を指定すると、`var/lib/sousarc/authority/images/.storages/storage-archive` を使う。どの保存先にも `root` は書かない。

### S3 互換ストレージを追加する

権威サーバーからアクセスできる非公開のバケットを用意する。認証情報は権威の環境変数に設定し、TOML には変数名を書く。次の例を `authority-server.toml` に追加して接続先を実際の値に置き換え、上の `[images]` にある `active_storage` を `"archive"` に変更する。設定を反映するには対象のプロセスを再起動する。

```toml
[images.storages.archive]
kind = "s3"
endpoint = "https://s3.example.org"
region = "us-east-1"
bucket = "sousarc-private"
prefix = "images"
access_key_env = "SOUSARC_IMAGES_ACCESS_KEY"
secret_key_env = "SOUSARC_IMAGES_SECRET_KEY"
```

- HTTPS を使う。ローカルの接続試験に限りループバック宛ての HTTP も使える。クライアントはオブジェクトの新規作成・取得・削除を行う。既存キーの上書きを防ぐ条件付き PUT に対応するサービスを使用する。
- **切り替わるのは新規登録分だけ。** 旧画像の読み出しと削除には、登録時に記録した保存先名を使う。`local` の設定も残す。`active_storage` を戻す際も `archive` の設定と認証情報を維持する。
- 既存の保存先名を別のディレクトリやバケットに割り当てると過去の画像を読めなくなる。場所を変える場合は保存先名を新設する。原本の自動移行は行わない。

[既定値と保存先の選択](../../crates/images/src/lib.rs#L24) ・ [パスと S3 の設定](../../crates/images/src/storage.rs#L50) ・ [設定ファイルの生成](../../crates/installer/src/config.rs#L575)

## ログの設定

サーバーごとに `[logging]` を編集します。旧設定では省略できます。運用ログの出力段階を変更しても、ユーザーの重要操作と認証操作は引き続き記録されます。鍵の交代周期と削除後の照会期間は Authority の `[logging.authority]` で管理します。秘密鍵の値を TOML に書き込まないでください。[設定例、既定値、保存容量と保持期間](logging.md#設定)

ログの切替間隔と保持数は両サーバーの `[logging.rolling]` で個別に指定できます。設定を反映すると、保持数を超える既存の運用ログも自動削除されます。[切替条件と監査原本の保護](logging.md#rolling) を確認してください。

## 設定項目

| 節 | フィールド（開発例） |
| --- | --- |
| logging | `level = "INFO"`、`db_level = "INFO"`、`connection_level = "INFO"`、`slow_db_ms = 500`。`audit_days` は Authority が210、Content が30 |
| logging.rolling | `interval_seconds = 86400`、`max_files = 0`。既定では UTC の日付変更時に切り替え、ファイル数による削除は無効 |
| logging.authority | `key_rotation_days = 30`、`deleted_lookup_days = 180`、`pre_delete_history_days = 30`。Authority のみ |
| authority | listen = "127.0.0.1:9443", cert = "tls/authority.pem", key = "tls/authority.key", client_ca = "tls/client-ca.pem", max_document_bytes = 134217728, max_relation_hops = 8 |
| content | listen = "127.0.0.1:8443", cert = "tls/web.pem", key = "tls/web.key", authority_url = "https://localhost:9443", authority_ca = "tls/authority-ca.pem", client_cert = "tls/client.pem", client_key = "tls/client.key" |
| content の公開先 | public_url = "https://localhost:8443/sousarcv3"（任意。省略時は直下） |
| storage | driver = "fjall" または driver = "postgresql"。後者の場合は url_env = "SOUSARC_DATABASE_URL" |
| auth | public_origin = "https://localhost:8443", rp_id = "localhost", email_delivery_enabled = false（省略時も無効） |
| auth の配置パス | public_path = "/sousarcv3"（直下なら省略） |
| auth のSMTP設定 | 配送有効時は smtp_host、smtp_port、smtp_tls、mail_from を指定する。SMTP認証を使うときは smtp_username_env と smtp_password_env を組で指定する。 |

コンテンツ提供サーバーは `var/lib/sousarc/content/db` に文書ハンドルを保存する。複数のプロセスで同じFjallを開かないよう配備ルートを分ける。[設定のひな型](../../examples/local.toml)

平文SMTPを使用するローカル試験はループバックを宛先とする。遠隔SMTPはサーバー証明書を検証するTLSを使う。サーバー間では権威専用CAと配信クライアント専用CAを用い、ブラウザ用CAとは別に検証する。

## Rustモジュールの境界

- `sousarc_model::User {key:String,id:String,display_name:String}` を認証済みのactorとする。
- `sousarc_auth::AuthConfig` は上記auth節を Deserialize する。 `Auth::new(store: SharedStore, config: AuthConfig) -> anyhow::Result<Auth>`、`Auth: Clone + Send + Sync`。 `auth.router() -> axum::Router` は `/api/v1/auth` の下にnestする相対パスを持つ。`auth.current_user(&HeaderMap) -> Result<User, StatusCode>` は非同期で通常の認可セッションだけを解決し、`sousarc_auth::lookup_user(&SharedStore, &str) -> anyhow::Result<Option<User>>` は投入CLIが登録済みIDを解決するために使う。
- 権威サーバーは `sousarc_documents::router_with_dictionary` と `editor_router` を `/api/v1` 配下に置く。通常の文書ルートでは権威がセッションを検証して `Extension<User>` を付け、文書層が対象の所有範囲を確認する。[権威ルーター](../../crates/authority/src/main.rs)
- `sousarc_postgres::open(&str)` は非同期、`sousarc_fjall::open(&Path)` は同期で SharedStore を返す。ストア契約のエラーは条件不一致と区別して呼び出し側へ返す。
- ブラウザーのJavaScriptからはWASMの `decode(kind, bytes)` を呼ぶ。文書ツリーは `tree`、本文は `document`、編集画面の読み込みは `editSnapshot` を指定する。秘密鍵を使う認証操作はブラウザーのWebCryptoが担当する。[WASMの入出力](../../crates/ssdf/src/wasm.rs)
