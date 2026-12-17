# プロセスと設定の接続

`sousarc-authority serve --config FILE` は保存先・認証設定と、配送有効時のSMTP設定を検証して内部の相互TLSリスナーを開く。`sousarc-content --config FILE` はブラウザ向けHTTPSと静的UIを提供する。設定ファイルはプロセスごとに指定できる。ファイルパスは各設定ファイルのあるディレクトリを基準に解決する。

## 開発用の設定ファイルを生成する

保存先と証明書を選んで `authority.toml` と `content.toml` を作るには、リポジトリルートで次を実行する。引数なしの `cargo xtask` からは「管理」→「設定ファイルを作成」を選ぶ。

```sh
cargo xtask gen-config target/local-config --interactive
```

端末では矢印キーで項目を選び、Enterで次へ進む。Escで前の項目に戻ると、入力済みの値を編集できる。Ctrl+Uで入力欄を消去し、Ctrl+Cでウィザードを終了する。最後に「保存内容を確認」でEnterを押すとファイルが作成される。保存に失敗してエラー画面が開いたら、Enterで再試行するか、Escで確認画面に戻って保存先や証明書の指定を編集する。

- **Fjall** を選んだらデータディレクトリを入力する。Enterで `data/` を使う。
- **PostgreSQL** を選んだら、接続URLを格納する環境変数の名前を入力する。既定は `SOUSARC_DATABASE_URL`。権威サーバーを起動する前に、UTF-8 の専用データベースとテーブルを作成できる接続ユーザーを用意し、その環境変数に接続URL（例 `postgresql://sousarc@localhost/sousarc`）を設定する。
- **既存の PEM ファイル**を選んだら、権威のサーバー証明書・秘密鍵とクライアント認証用CAを指定する。コンテンツ側にはブラウザー向けのサーバー証明書・秘密鍵、権威を検証するCA、権威に提示するクライアント証明書・秘密鍵を指定する。入力するのはファイルのパスで、Enterで表示された既定値を使える。
- **開発証明書を新規生成**すると、出力先の `certs/` に localhost 用の証明書・秘密鍵が揃う。ブラウザーの開発用プロファイルで `certs/public-ca.pem` を信頼する。

対話を省略してFjallと開発用証明書で起動する場合は、次を実行する。

```sh
cargo xtask gen-config target/local-config
cargo xtask dev-certs target/local-config/certs
```

`authority.toml` と `content.toml` が出力される。どちらかのファイルが出力先にある場合は生成を中止する。既定ではfjallのデータを設定ディレクトリの `data/` に置き、Webは生成時のworktreeの `web/dist` を参照する。

ビルドと証明書生成が済んだら、次の2コマンドを順に別の端末で実行する。Windowsでは実行ファイル名に `.exe` を付ける。

```sh
./target/debug/sousarc-authority serve --config target/local-config/authority.toml
./target/debug/sousarc-content --config target/local-config/content.toml
```

配備先で使う場合は `content.ui_dir` を配備したWeb成果物のパスに合わせる。文書サイズ上限を変更する場合は、両ファイルの `authority.max_document_bytes` に同じ値を設定する。

## 周辺関係の探索距離を変更する

外部APIとMCPで周辺関係をたどるときに指定できる最大距離は、既定で8ホップです。変更する場合は、`authority.toml` と `content.toml` の両方の `[authority]` 節で `max_relation_hops` に同じ値を設定し、両サーバーを再起動します。設定値は1から4,294,967,295までの整数です。既定より大きい値も小さい値も指定できます。

たとえば上限を12にするには、両ファイルの既存の `[authority]` 節に次の項目を設定します。

```toml
max_relation_hops = 12
```

距離の上限を変更しても、複数ホップの探索1回あたりに処理できる候補とタグ照会の合計は16,384件です。[周辺関係の取得](external-api.md#周辺関係の取得)

## 閲覧セッションの無操作期限を変更する

APIやMCPで開いた文書の位置を保持する期間は、権威サーバーの `authority.toml` の既存の `[authority]` 節で設定します。次の値は既定の24時間と上限の7日間を秒で表したものです。

```toml
session_idle_seconds = 86400
session_max_idle_seconds = 604800
```

どちらも正の整数で、既定値は上限以下にします。権威サーバーを再起動すると、新たに作成するセッションに適用されます。クライアントは作成時に `idle_seconds` で期間を短くしたり、設定上限まで延ばしたりできます。PATの有効期限に達するとセッションへのアクセスも終了します。[閲覧セッションの使い方](browsing.md)

## API検証に表示する方式を選ぶ

利用者が「API設定」から試せる方式を選ぶには、権威サーバーの `authority.toml` に次の節を設定し、権威サーバーを再起動します。「API検証」のプルダウンには記載した順に方式が並びます。

```toml
[auth.api_verifier]
enabled = ["http", "mcp"]
```

HTTPだけを表示するには `["http"]`、MCPだけなら `["mcp"]` を指定します。空配列 `[]` にすると「API検証」と「検証に使う」が非表示になります。この設定を省略した場合はHTTPとMCPの両方を表示します。外部クライアントからの呼び出しには、各トークンに付与された権限が適用されます。[検証画面を使う](account-options.md)

## 画像の保存先と上限を変える

[画像管理](images.md)には画像原本と DB 上の台帳の両方が必要。設定を省略した場合は、権威サーバーの設定ファイルから見た `resources/images` に原本を置く。画像の保存先は Fjall と PostgreSQL のどちらからも選べる。配信側の `ui_dir` や公開ディレクトリには置かない。バックアップでは DB と参照中の保存先を合わせて保管する。

`authority.toml` の生成時の既定値は次のとおり。

```toml
[images]
active_storage = "local"
default_user_quota_bytes = 268435456
max_upload_bytes = 33554432

[images.storages.local]
kind = "filesystem"
root = "resources/images"
```

`default_user_quota_bytes` は1アカウント分、`max_upload_bytes` は1ファイル分。いずれもバイト単位。使用量を下回る値に上限を変更しても既存ファイルは消えない。新しい画像を登録できるのは空き容量に収まる場合のみ。`content.toml` には次の設定だけを置き、1枚の上限を両プロセスでそろえる。

```toml
[images]
max_upload_bytes = 33554432
```

### S3 互換ストレージを追加する

権威サーバーからアクセスできる非公開のバケットを用意する。認証情報は権威の環境変数に設定し、TOML には変数名を書く。次の例を `authority.toml` に追加して接続先を実際の値に置き換え、上の `[images]` にある `active_storage` を `"archive"` に変更する。設定を反映するには対象のプロセスを再起動する。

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

[既定値と保存先の選択](../../crates/images/src/lib.rs#L24) ・ [パスと S3 の設定](../../crates/images/src/storage.rs#L50) ・ [設定ファイルの生成](../../crates/xtask/src/config.rs#L220)

## 設定項目

| 節 | フィールド（開発例） |
| --- | --- |
| authority | listen = "127.0.0.1:9443", cert = "certs/authority.pem", key = "certs/authority.key", client_ca = "certs/client-ca.pem", max_document_bytes = 134217728, max_relation_hops = 8 |
| content | listen = "127.0.0.1:8443", cert = "certs/web.pem", key = "certs/web.key", authority_url = "https://localhost:9443", authority_ca = "certs/authority-ca.pem", client_cert = "certs/client.pem", client_key = "certs/client.key", ui_dir = "../web/dist", handle_store = "content-data/handles" |
| storage | driver = "fjall", path = "data", url_env = "SOUSARC_DATABASE_URL" |
| auth | public_origin = "https://localhost:8443", rp_id = "localhost", email_delivery_enabled = false（省略時も無効） |
| auth のSMTP設定 | 配送有効時は smtp_host、smtp_port、smtp_tls、mail_from を指定する。SMTP認証を使うときは smtp_username_env と smtp_password_env を組で指定する。 |

コンテンツ提供サーバーは `content.handle_store` に文書ハンドルを保存する。省略時は設定ファイルから見て `content-data/handles` を使う。配備時は各コンテンツ提供プロセス専用の永続ディレクトリを指定する。[開発用TOML](../../examples/local.toml)

平文SMTPを使用するローカル試験はループバックを宛先とする。遠隔SMTPはサーバー証明書を検証するTLSを使う。サーバー間では権威専用CAと配信クライアント専用CAを用い、ブラウザ用CAとは別に検証する。

## Rustモジュールの境界

- `sousarc_model::User {key:String,id:String,display_name:String}` を認証済みのactorとする。
- `sousarc_auth::AuthConfig` は上記auth節を Deserialize する。 `Auth::new(store: SharedStore, config: AuthConfig) -> anyhow::Result<Auth>`、`Auth: Clone + Send + Sync`。 `auth.router() -> axum::Router` は `/api/v1/auth` の下にnestする相対パスを持つ。`auth.current_user(&HeaderMap) -> Result<User, StatusCode>` は非同期で通常の認可セッションだけを解決し、`sousarc_auth::lookup_user(&SharedStore, &str) -> anyhow::Result<Option<User>>` は投入CLIが登録済みIDを解決するために使う。
- 権威サーバーは `sousarc_documents::router_with_dictionary` と `editor_router` を `/api/v1` 配下に置く。通常の文書ルートでは権威がセッションを検証して `Extension<User>` を付け、文書層が対象の所有範囲を確認する。[権威ルーター](../../crates/authority/src/main.rs)
- `sousarc_postgres::open(&str)` は非同期、`sousarc_fjall::open(&Path)` は同期で SharedStore を返す。ストア契約のエラーは条件不一致と区別して呼び出し側へ返す。
- ブラウザーのJavaScriptからはWASMの `decode(kind, bytes)` を呼ぶ。文書ツリーは `tree`、本文は `document`、編集画面の読み込みは `editSnapshot` を指定する。秘密鍵を使う認証操作はブラウザーのWebCryptoが担当する。[WASMの入出力](../../crates/ssdf/src/wasm.rs)
