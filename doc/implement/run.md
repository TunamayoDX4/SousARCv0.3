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

次の3コマンドをそれぞれ別のターミナルで起動する。1つ目は開発専用のSMTP受信箱で、メールは指定ディレクトリに.emlとして届く。別ホストのメールサーバーを使う場合は auth 節の smtp_host、smtp_port、smtp_tls、mail_from と認証情報の参照先を設定する。

```sh
python3 scripts/test-smtp.py --port 1025 --out "${XDG_RUNTIME_DIR:-/tmp}/sousarc-mail-$USER"
target/debug/sousarc-authority serve --config examples/local.toml
target/debug/sousarc-content --config examples/local.toml
```

ブラウザで `https://localhost:8443/` を開いて「新規登録」を選び、利用者 ID・表示名・メールアドレスを入力する。開発用SMTPの場合は指定した受信箱の最新の `.eml` をメール閲覧ソフトで開く。手続きを開始したブラウザで確認リンクを開くか、登録画面にメールの確認値を入力する。続いてパスキーかML-DSA鍵を登録する。ML-DSAの場合は端末用の暗号化鍵ファイルを保存し、そのファイルを選び直して登録を確定する。ログイン時にはファイル用パスフレーズと認証用PINを使う。初回に表示される復旧コード8個は利用者が保管する。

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

ブラウザ試験の前に上記のRustバイナリとWebアセットをビルドし、`SOUSARC_TEST_DATABASE_URL` にスキーマ作成権限のある試験用PostgreSQLデータベースを指定する。試験は独立した一時ディレクトリ・ポート・SMTP受信箱を使い、PostgreSQLでは試験専用スキーマ、fjallでは一時DBを使う。片方だけの実行は `npm --prefix web run test:e2e -- --project=fjall` または `--project=postgresql`。

Rust の PostgreSQL 保存契約試験は新規の空スキーマまたは空の試験DBの URL を `SOUSARC_TEST_POSTGRES_URL` に設定し、`cargo test --locked -p sousarc-postgres -- --ignored` で実行する。この試験は格納形式の版や制約を変更する。共通SSDFのWASM往復は `crates/ssdf/tests/wasm.sh` で検証できる。
