# プロセスと設定の接続

`sousarc-authority serve --config FILE` は保存先・認証設定と、配送有効時のSMTP設定を検証して内部の相互TLSリスナーを開く。`sousarc-content --config FILE` はブラウザ向けHTTPSと静的UIを提供する。両者は同じ形式のTOMLのうち担当する接続情報を使う。ファイルパスは設定ファイルのあるディレクトリを基準に解決する。

| 節 | フィールド（開発例） |
| --- | --- |
| authority | listen = "127.0.0.1:9443", cert = "certs/authority.pem", key = "certs/authority.key", client_ca = "certs/client-ca.pem", max_document_bytes = 134217728 |
| content | listen = "127.0.0.1:8443", cert = "certs/web.pem", key = "certs/web.key", authority_url = "https://localhost:9443", authority_ca = "certs/authority-ca.pem", client_cert = "certs/client.pem", client_key = "certs/client.key", ui_dir = "../web/dist" |
| storage | driver = "fjall", path = "data", url_env = "SOUSARC_DATABASE_URL" |
| auth | public_origin = "https://localhost:8443", rp_id = "localhost", email_delivery_enabled = false（省略時も無効） |
| auth のSMTP設定 | 配送有効時は smtp_host、smtp_port、smtp_tls、mail_from を指定する。SMTP認証を使うときは smtp_username_env と smtp_password_env を組で指定する。 |

平文SMTPを使用するローカル試験はループバックを宛先とする。遠隔SMTPはサーバー証明書を検証するTLSを使う。サーバー間では権威専用CAと配信クライアント専用CAを用い、ブラウザ用CAとは別に検証する。

## Rustモジュールの境界

- `sousarc_model::User {key:String,id:String,display_name:String}` を認証済みのactorとする。
- `sousarc_auth::AuthConfig` は上記auth節を Deserialize する。 `Auth::new(store: SharedStore, config: AuthConfig) -> anyhow::Result<Auth>`、`Auth: Clone + Send + Sync`。 `auth.router() -> axum::Router` は `/api/v1/auth` の下にnestする相対パスを持つ。`auth.current_user(&HeaderMap) -> Result<User, StatusCode>` は非同期で通常の認可セッションだけを解決し、`sousarc_auth::lookup_user(&SharedStore, &str) -> anyhow::Result<Option<User>>` は投入CLIが登録済みIDを解決するために使う。
- `sousarc_documents::router(SharedStore, usize) -> axum::Router` は `/api/v1` の下にnestする。権威が全ルートへセッション検証middlewareを適用し `Extension<User>` を付ける。文書層は対象の所有範囲を確認する。
- `sousarc_postgres::open(&str)` は非同期、`sousarc_fjall::open(&Path)` は同期で SharedStore を返す。ストア契約のエラーは条件不一致と区別して呼び出し側へ返す。
- ブラウザのJSからはWASMの `decode(kind, bytes)` を呼ぶ。kindは workshops、tree、document、hits、entries。秘密鍵を使う認証操作はブラウザのWebCryptoが担当する。
