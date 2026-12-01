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

別の所有者が既にサンプルを使っている場合は、`seed-sprites` に `--fresh-keys` を付けると、Book と Page の UUID を新しく発行して投入できる。既に投入済みの所有者には再投入しない。

## 文書をタブで読み比べる

今の文書を開いたまま別の文書を読むには、本文上部の「＋」で空のタブを追加し、ナビゲーションから次の文書を選ぶ。ツリー、Tagの関連文書、検索結果のどこから選んでも、操作中のタブに開く。同じ文書の別の節も、それぞれのタブで読み位置を保てる。

- **検索に戻る**　検索結果を選ぶと、本文の該当節が開く。「検索結果へ戻る」で、同じ語・範囲の結果をもう一度表示できる。
- **タブを切り替える・閉じる**　タブ名を選ぶか、タブにフォーカスして左右矢印で切り替える。Home・Endで先頭・末尾へ移動する。「×」またはDeleteで現在のタブを閉じると右隣、右端なら左隣が開く。最後の1枚を閉じると空のタブが残る。
- **本文を広く読む**　画面左下の🧭でナビを開閉する。デスクトップでは境界をドラッグするか、境界にフォーカスして左右矢印で幅を調整する。ダブルクリックすると初期幅に戻る。狭い画面は本文から始まり、ナビで文書を選ぶと全幅の本文に戻る。

### 本文を左右・上下に並べる

2つの文書を同時に読むには、同じペインに2枚のタブを開き、片方のタブ名を本文の右端へドラッグする。分割位置の表示を確認して離すと、その文書が右側に開く。左端なら左側、上端・下端なら上下に並ぶ。分割後も、たとえば右側の本文だけを上下に分けられる。ペインに1枚だけあるタブをそのペイン自身の端へ落とすと、現在の配置を保つ。

| したいこと | 操作 |
| --- | --- |
| タブの順番を変える | タブ名をドラッグして、別のタブの左半分で離すとその前、右半分で離すとその後ろに入る。キーボードではタブにフォーカスしてAlt＋左右矢印を押す。 |
| 分割をまとめる | 別のペインのタブバーや本文中央へドラッグする。バーの余白と本文中央では末尾に入る。最後の1枚が移動したペインは閉じる。ドラッグ途中で取り消すにはEscapeを押す。 |
| ペインの幅や高さを変える | 本文どうしの境界をドラッグするか、境界にフォーカスして対応する向きの矢印キーを押す。境界をダブルクリックすると両側が等分される。 |
| 読みたい側で検索する | 対象の本文またはタブを選んでから、ヘッダーで検索する。左ナビで選んだ文書も、そのペインに開く。 |

分割には、タブバーと余白に加えて各ペインの本文に全角約12字の幅と3行分の高さが必要になる。入れ子の分割で等分するとこの寸法を割る場合、境界は等分に最も近い位置で止まる。狭い画面や、分割が収まらない領域では、選択中のペインを全幅で読める。「表示ペイン」で切り替え、画面を広げると元の並びと分割比率に戻る。

同じブラウザタブを再読み込みすると、ログイン中の利用者を確認してタブの並び、ペインの配置と読み位置を復元する。選んだタブの本文は取得し直す。検索結果のタブを開くと、保存した検索語と範囲でもう一度検索する。ログアウト、セッション失効、利用者切替で閲覧タブの復元情報を削除する。削除済みの文書や閲覧権限を失った文書のタブは空になる。通信に失敗した場合は「再試行」で読み直せる。

## 試験

```sh
cargo test --locked --workspace
npm --prefix web test
(cd web && npx playwright install chromium)
npm --prefix web run test:e2e
```

ブラウザ試験の前に上記のRustバイナリとWebアセットをビルドし、`SOUSARC_TEST_DATABASE_URL` にスキーマ作成権限のある試験用PostgreSQLデータベースを指定する。試験は独立した一時ディレクトリとポートを確保し、配送を試すケースでSMTP受信箱を使う。PostgreSQLでは試験専用スキーマに、fjallでは一時DBに保存する。片方だけの実行は `npm --prefix web run test:e2e -- --project=fjall` または `--project=postgresql`。

Rust の PostgreSQL 保存契約試験は新規の空スキーマまたは空の試験DBの URL を `SOUSARC_TEST_POSTGRES_URL` に設定し、`cargo test --locked -p sousarc-postgres -- --ignored` で実行する。この試験は格納形式の版や制約を変更する。共通SSDFのWASM往復は `crates/ssdf/tests/wasm.sh` で検証できる。
