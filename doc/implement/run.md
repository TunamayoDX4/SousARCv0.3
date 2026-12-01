# Web版を起動して「スプライト設定」を読む

リポジトリルートから操作する。RustとCargo、wasm32-unknown-unknownターゲット、wasm-pack、Node.js 24、npm、OpenSSLの開発ファイル・CLI、C/C++ツールチェーンとCMakeが必要。ブラウザはPasskeyに対応するものを使う。鍵ファイルを使う認証にはML-DSA-87対応のWebCryptoも必要になる。

## ビルドとローカル設定

Cargo の中間生成物は `/work/rust/targets/sousarc/` 配下でWorktreeごとに分ける。この場所を使わない環境では、ビルド前に `export CARGO_BUILD_BUILD_DIR="$PWD/target/intermediates"` を設定する。[Cargoのビルド設定](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir)

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --workspace
npm --prefix web ci
npm --prefix web run build
scripts/dev-certs.sh examples/certs
```

最後のコマンドは開発用証明書を初回に作る。以後は同じ証明書を使う。ブラウザの開発用プロファイルで `examples/certs/public-ca.pem` を信頼する。内部接続の証明書は両サーバーが設定から読む。

[開発用TOML](../../examples/local.toml) の既定はfjall。データは設定から見て `data/` に置かれる。Unixでは新規DBディレクトリを所有者専用で作成する。既存DBを開くときに権限エラーが出たら、保存先が利用者専用であることを確認して、そのディレクトリの権限を0700にする。PostgreSQLに接続する場合はこのファイルを同じディレクトリにコピーし、storage.driverを `postgresql` に変えて、専用DBの接続URLを環境変数 `SOUSARC_DATABASE_URL` に設定する。各コマンドの `--config` にコピーしたファイルを指定する。新しい保存先を開くとテーブルまたはキースペースが初期化される。

## 起動と登録

既定ではメール配送は無効。次の2プロセスを別々のターミナルで起動する。

```sh
target/debug/sousarc-authority serve --config examples/local.toml
target/debug/sousarc-content --config examples/local.toml
```

ブラウザで `https://localhost:8443/` を開き、「新規登録」に利用者 ID と表示名を入力する。パスキーまたはML-DSA鍵を登録する。ML-DSAでは暗号化した鍵ファイルを保存して選び直し、ログイン時にファイル用パスフレーズと認証用PINを入力する。登録時に表示される復旧コード8個を安全な場所に保管する。メールなしで登録した利用者は、認証器を紛失しても、未使用のコード1個で新しい認証器を登録できる。

### メール配送も試す場合

TOMLの既存の `[auth]` 節で `email_delivery_enabled` を `true` に変更し、次のSMTP設定を加える。下記は同じマシンで試す例。

```toml
email_delivery_enabled = true
smtp_host = "127.0.0.1"
smtp_port = 1025
smtp_tls = false
mail_from = "sousarc@localhost.test"
```

開発用受信箱を起動し、権威サーバーを再起動する。

```sh
python3 scripts/test-smtp.py --port 1025 --out "${XDG_RUNTIME_DIR:-/tmp}/sousarc-mail-$USER"
```

登録画面でメールアドレスも入力し、受信箱に届いた `.eml` をメール閲覧ソフトで開く。手続きを開始したブラウザで確認リンクを開くか、メールの確認値を入力してから認証器を登録する。外部SMTPサービスを使う場合は `smtp_tls = true` とし、サービスのホスト・ポート・送信元を指定する。認証が必要なら `smtp_username_env` と `smtp_password_env` に資格情報の環境変数名を指定する。

**既存環境を更新するとき**は、配送を継続する設置先で `email_delivery_enabled = true` を明示する。設定を省略すると、以前にSMTPの接続先を書いてあっても配送は停止する。メール確認済みの利用者は引き続きログインでき、新しく復旧手続きを始めるには配送の再開が必要になる。メールなしで登録した利用者は、配送を有効にした後も「メールなしで登録した方」からコードで復旧できる。

## 所有者にサンプルを投入する

`mio` を実際に登録したIDに置き換える。fjallの使用中は権威プロセスをCtrl+Cで停止し、投入後に同じ設定で再起動する。PostgreSQLではサーバーを起動したまま投入できる。入力にはこのリポジトリのモックを使う。

```sh
target/debug/sousarc-authority seed-sprites --owner mio --config examples/local.toml
```

画面を再読込し、WorkShop「SousARC」から「スプライト設定」を開く。「スプライトの文化」の下に教育・技術・通貨がある。検索語「受け取る」からは、通貨のページにある表のセクションへ移動できる。同じ所有者への再投入は二重登録を防ぐ。索引だけを作り直すときは同じ条件で `reindex --owner mio` を実行する。

## 試験

```sh
cargo test --locked --workspace
npm --prefix web test
(cd web && npx playwright install chromium)
npm --prefix web run test:e2e
```

ブラウザ試験の前に上記のRustバイナリとWebアセットをビルドし、`SOUSARC_TEST_DATABASE_URL` にスキーマ作成権限のある試験用PostgreSQLデータベースを指定する。試験は独立した一時ディレクトリとポートを確保し、配送を試すケースでSMTP受信箱を使う。保存先には、PostgreSQLでは試験専用スキーマ、fjallでは一時DBを使う。片方だけの実行は `npm --prefix web run test:e2e -- --project=fjall` または `--project=postgresql`。

Rust の PostgreSQL 保存契約試験は新規の空スキーマまたは空の試験DBの URL を `SOUSARC_TEST_POSTGRES_URL` に設定し、`cargo test --locked -p sousarc-postgres -- --ignored` で実行する。この試験は格納形式の版や制約を変更する。共通SSDFのWASM往復は `crates/ssdf/tests/wasm.sh` で検証できる。
