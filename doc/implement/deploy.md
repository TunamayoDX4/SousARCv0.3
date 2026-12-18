# SousARC v0.3をビルド・配備・再起動する

SousARC v0.3を更新するときは、権威サーバー・コンテンツ提供サーバー・Webクライアントを同じソースの版からビルドし、配備後にHTTPSで応答を確認する。この手順では、初めて起動する場合と、稼働中の環境を更新・停止・再起動する場合を扱う。コマンドはリポジトリルートで実行する。開発ツールの準備とサンプル投入は[初回起動ガイド](run.md)を参照。

| 対象 | ビルド成果物 | 配備先での役割 |
| --- | --- | --- |
| 権威サーバー | `target/debug/sousarc-authority` | データベースを開き、認証と文書APIを提供する |
| コンテンツ提供サーバー | `target/debug/sousarc-content` | HTTPSで画面と外部REST・MCPを提供し、通常の認証・文書APIを相互TLSで権威サーバーに中継する |
| Webクライアント | `web/dist/index.html` と `web/dist/assets/` | ブラウザーで動くHTML・CSS・JavaScript・WASM。コンテンツ提供サーバーの `content.ui_dir` から配信する |

ブラウザーでクライアントを起動するには、コンテンツ提供サーバーのURLを開く。クライアントだけを閉じる場合はブラウザーのタブを閉じ、配備済みの画面を読み直す場合はタブを再読み込みする。

既存の PostgreSQL に SSDF v1〜v8 またはセルに段落・ブロック画像を持つ試験版 v9 が残る環境では、更新した v9 の配備時に [バックアップと起動前の移行](run.md#ssdf-v9-への移行)を行う。プレビューの通常の更新コマンドは本文変換を行わない。旧バイナリに戻すときは対応する旧DBも復元する。

## ビルドする

サーバー2本とWebクライアントを手元で動かすには、リポジトリルートで次を実行する。

```sh
cargo xtask build
```

端末で `cargo xtask` を引数なしで実行すると、次のメニューから作業を選べる。

| メニュー | 操作 |
| --- | --- |
| ビルド・デプロイ | ビルド、新規インストール、アップデートから選ぶ。アップデートではバイナリとWebの出力先を個別に指定できる |
| 検証 | Rust・WASM・Node.js間でSSDFの往復試験を実行する |
| 管理 | 設定ファイルや開発用証明書を作成する。Linuxではsystemdプレビューの状態確認・起動・停止・再起動・更新も選べる |

↑・↓で選び、Enterで次へ進む。Escで前の画面に戻ると、入力値や選択を変更できる。入力中はCtrl+Uで欄を空にできる。確認画面でEnterを押すと端末に実行ログが表示され、成功するとシェルに戻る。実行前に作業全体を取り消すにはCtrl+Cを押す。

実行に失敗してエラー画面が開いたら、Enterで同じ内容を再試行するか、Escで確認画面に戻って入力を編集する。Lを押すと端末で実行ログを確認でき、Enterでエラー画面に戻れる。成果物やプレビューの状態の復元に失敗した場合は、端末に原因を表示して終了する。

スクリプトで使うコマンドの一覧は `cargo xtask help`、個別の引数は `cargo xtask help build` や `cargo xtask help update` で確認できる。

| 目的 | コマンド | 出力先と動作 |
| --- | --- | --- |
| 開発用にビルドする | `cargo xtask build` | サーバーとWebの両方、または片方をビルドする |
| 新規インストールする | `cargo xtask deploy --dest DIR` | 新規ディレクトリに `bin/` と `web/dist/` をまとめて作成する |
| 成果物を更新する | `cargo xtask update` | サーバー2本とWebを指定先または既定先で置き換える |
| Linuxのプレビューを更新する | `cargo xtask preview deploy` | systemdで停止・起動し、更新後のHTTPS応答も確認する |

サーバーだけを作るには `cargo xtask build servers`、Webだけを作るには `cargo xtask build web` を使う。サーバーを最適化する場合は `--release` を付ける。Cargoの出力先を変更している場合は、コマンドが表示する実行ファイルのパスを使う。Windowsの実行ファイルには `.exe` が付く。

稼働中の `web/dist` を使いながら別の場所にWebをビルドするには、新規ディレクトリを指定する。

```sh
cargo xtask build web --web-out-dir target/web-review
```

POSIXシェルでは `./scripts/xtask.sh build`、PowerShellでは `./scripts/xtask.ps1 build` でも実行できる。ラッパーに渡す相対パスはリポジトリルートが基準になる。

## 配備する

版ごとの成果物を用意するには、新規ディレクトリを指定する。通常のサーバー出力と `web/dist` を使って配信している間も、このコマンドで一式を準備できる。

```sh
cargo xtask deploy --release --dest target/releases/0.3.0
```

ビルドがすべて成功すると、指定先にサーバー2本を含む `bin/` とWebクライアントの `web/dist/` ができる。別ホストに配備する場合は、対象と同じOS・アーキテクチャでビルドしてから版ディレクトリを転送する。設定ファイル、証明書・秘密鍵、既存のデータベースは別の場所で管理する。

1. 現在の版のバイナリ・Webクライアント・設定を確保する。データベースの変更を伴う版では、保存先のバックアップと復元手順も確認する。[画像管理](config.md#画像の保存先と上限を変える)を利用する場合は、DB、画像の保存先設定、登録済みの画像原本を合わせて保全する。
2. コンテンツ提供サーバー、権威サーバーの順に停止する。
3. 起動コマンドを新しいバイナリに切り替え、`content.ui_dir` を同じ版の `web/dist/` に向ける。設定内の相対パスは設定ファイルの位置を基準に解決される。[設定項目](config.md)
4. 権威サーバー、コンテンツ提供サーバーの順に起動し、[配備結果を確認する](#配備結果を確認する)。開いたままのブラウザーのタブは再読み込みする。

公開URLを変える場合は、Web用証明書の名前と、認証設定の `auth.public_origin`・`auth.rp_id` を確認する。権威サーバーはコンテンツ提供サーバーから相互TLSで接続できる位置に置く。[接続と証明書の設定](config.md)

切り替え後に不具合が出た場合は、両サーバーを停止し、保存形式の互換性を確認したうえで前の版のバイナリ・Webクライアント・設定に戻す。互換性がない場合は、データベースの復旧手順に従う。

## サーバーとWebをアップデートする

`cargo xtask update` はサーバー2本とWebをビルドし、成果物を更新する。引数なしの `cargo xtask` では「ビルド・デプロイ」→「アップデート」を選び、プロファイル、バイナリ出力先、Web出力先の順に指定して実行内容を確認する。

| 引数 | 更新対象 | 省略時・空欄時の出力先 |
| --- | --- | --- |
| `--bin-out-dir DIR` | 直下の `sousarc-authority` と `sousarc-content`（Windowsでは `.exe` 付き） | `target/debug/`。最適化する `--release` を付けると `target/release/` |
| `--web-out-dir DIR` | 直下の `index.html` と `assets/` 全体 | `web/dist/` |

既定先はワークスペースのルートが基準になる。片方だけ指定しても、もう片方は既定先で更新される。次の2つは同じ更新を行う。

```sh
cargo xtask update
cargo xtask update --bin-out-dir "" --web-out-dir ""
```

`deploy` で作成した配備先を更新する場合は、両方の出力先を直接指定する。例えば配備先が `/opt/sousarc` の場合は次のように実行する。

```sh
cargo xtask update --release \
  --bin-out-dir /opt/sousarc/bin \
  --web-out-dir /opt/sousarc/web/dist
```

出力先がなければ作成する。設定ファイル、証明書、データベースなどは更新しない。**Web出力先の `assets/` は丸ごと入れ替える**ため、独自ファイルはその外に置く。出力先のパスや置き換える項目にシンボリックリンクは使えない。バイナリの出力先はWebの公開ディレクトリの外に置く。

ビルドと成果物の検証が完了してから置き換えを始める。途中で配置に失敗すると変更済みの項目を元に戻す。復元にも失敗した場合は表示された退避先を確認する。成功時は旧版を残さないため、手動で前の版に戻す予定があれば実行前にバックアップを取る。

**サーバーの停止・起動は行わない。** 稼働中の環境では更新前にコンテンツ提供、権威の順に停止する。更新後は `content.ui_dir` がWeb出力先を指すことを確認し、権威、コンテンツ提供の順に起動する。systemdで管理するプレビューには [`cargo xtask preview deploy`](#ローカルプレビューをsystemdで管理する) を使う。

## 端末で起動・停止する

手元で動作を確認するときは、権威サーバーを起動してから、別の端末でコンテンツ提供サーバーを起動する。次は証明書を用意済みの開発用設定での例。Windowsでは各実行ファイル名に `.exe` を付ける。PostgreSQLを使う場合は、権威サーバーを起動するシェルに `storage.url_env` が指定する環境変数を設定する。

```sh
./target/debug/sousarc-authority serve --config examples/local.toml
```

```sh
./target/debug/sousarc-content --config examples/local.toml
```

停止時はコンテンツ提供、権威の順にそれぞれの端末で `Ctrl+C` を押す。再起動は、停止後に同じ設定を指定して起動する。fjallでサンプル投入や索引再生成を行うときは、権威サーバーが停止している間に管理コマンドを実行する。[サンプル投入の手順](run.md#所有者にサンプルを投入する)

## ローカルプレビューをsystemdで管理する

既存のプレビューを更新するには、プレビューを起動したLinuxユーザーで `cargo xtask preview deploy` を実行する。設定は `~/.config/sousarc-v3/local-postgres.toml`、権威のDB接続情報は同じディレクトリの `database.env` を使う。設定の `content.ui_dir` はこのworktreeの `web/dist` を指定する。初回の起動前には `cargo xtask build` で既定の場所に成果物を用意する。

| 操作 | コマンド |
| --- | --- |
| ビルドして更新する | `cargo xtask preview deploy` |
| 起動する | `cargo xtask preview start` |
| 起動し直す | `cargo xtask preview restart` |
| 停止する | `cargo xtask preview stop` |
| 2つのユニットの状態を確認する | `cargo xtask preview status` |

`deploy` はビルドと旧版のバックアップを済ませてからサーバーを停止する。新しいサーバー2本とWebクライアントを切り替えて起動し、`curl` と `examples/certs/public-ca.pem` で `https://localhost:8443/` のHTTPS応答を確認する。切り替え、起動、応答確認のいずれかに失敗すると、旧成果物と事前の稼働状態を復元する。

旧成果物は、コマンドが表示する `target/xtask/preview-backups/` 配下のディレクトリに残る。手動で戻す場合は `preview stop` で両方を停止する。バックアップの `bin/` の2本を `target/debug/` に戻し、`web/dist/` はディレクトリごとバックアップの内容に置き換える。保存形式の互換性を確認してから `preview start` で起動する。

## 配備結果を確認する

画面のHTTPS応答と、コンテンツ提供サーバーから権威サーバーへのAPI中継を確認する。以下は開発用CAを使うプレビューでの確認例。

```sh
cargo xtask preview status
curl -sS --cacert examples/certs/public-ca.pem -o /dev/null -w '%{http_code}\n' https://localhost:8443/
curl -sS --cacert examples/certs/public-ca.pem -o /dev/null -w '%{http_code}\n' https://localhost:8443/api/v1/auth/me
```

両サービスは `active`、画面は `200`、Cookieなしの `/api/v1/auth/me` は `401` が期待値。ブラウザーでページを再読み込みし、ログイン後に文書が開けることと、更新した機能を確認する。

| 症状 | 確認する箇所 |
| --- | --- |
| 接続を拒否される、またはサービスが `failed` になる | サービスのログから、待受アドレスの重複、証明書・設定・バイナリのパス、権威のDB接続を確認する |
| 画面が表示されるがAPIは `502` | 権威サーバーの稼働状態、`content.authority_url`、相互TLSのCAとクライアント証明書を確認する |
| 新しい画面から呼んだAPIだけが `404` | 起動中の権威サーバーとWebクライアントが同じ版か確認する |
| 更新直後にJavaScriptやWASMの取得が失敗する | タブを再読み込みし、`content.ui_dir` の `index.html` と `assets/` が同じビルドの成果物か確認する |

systemdで起動した場合は、次のコマンドで直近の起動・停止時のログを確認できる。

```sh
journalctl --user -u sousarc-v3-preview-authority.service -u sousarc-v3-preview-content.service -n 80 --no-pager
```
