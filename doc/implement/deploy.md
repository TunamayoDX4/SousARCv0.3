# SousARC v0.3をビルド・配備・再起動する

初めて使うときは `cargo xtask build` で、両サーバー、Web、設定、開発用証明書が `.sousarc/dev` に揃う。本番用の新規配置には `deploy`、既存の新形式の配置には `update` を使う。旧版の `bin/` や `web/dist/` を使っている場合は、先に [旧構成から移行する](#旧構成から移行する) を参照。

| したいこと | コマンド例 |
| --- | --- |
| 手元で開発用に両方を起動する準備をする | `cargo xtask build` |
| 権威サーバーだけをビルドする | `cargo xtask build authority --dest .sousarc/review` |
| コンテンツ提供サーバーとWebだけをビルドする | `cargo xtask build content --dest .sousarc/review` |
| 専用のディレクトリへ配備する | `cargo xtask deploy --release --dest "$HOME/sousarc"` |
| 配備済みのサービスを更新する | `cargo xtask update --dest "$HOME/sousarc"` |
| 配備した版と権限を確認する | `cargo xtask verify --dest "$HOME/sousarc"` |
| Linuxのシステムに配備する | [準備と管理者による適用](#linuxのシステムに配備する) |
| 開発用プレビューを再起動まで含めて更新する | `cargo xtask preview deploy` |

ビルドにはGitの作業ツリーが必要。リポジトリのルートで実行する。[必要な開発ツールと初回起動](run.md)・[配備仕様と鍵](deployment-layout.md)・[設定](config.md)

## ビルドする

ビルドする対象を選ぶと、選んだサービスの実行ファイルとビルド情報だけを更新できる。対象を省略すると `all` になる。`--release` を付けるとサーバーを最適化する。

```sh
cargo xtask build
cargo xtask verify --dest .sousarc/dev
.sousarc/dev/usr/bin/sousarc-authority-server --build-info
.sousarc/dev/usr/bin/sousarc-content-server --build-info
```

- `authority` は権威サーバーだけをコンパイルする。Web用のnpmやWASMビルドは走らない。
- `content` はコンテンツ提供サーバーとWebを作る。`servers` は両サーバーの実行ファイル、`web` はWebだけを更新する。初回に `servers` と `web` を分けた場合は、両方を作ってからコンテンツ提供サーバーを起動する。
- `--dest` の既定はこの作業ツリーの `.sousarc/dev`。ビルドの中間生成物は `target/xtask/build` などに置く。配備先にはDBや画像も入るため、清掃の対象となる `target/` の外を選ぶ。
- 端末で引数なしの `cargo xtask` を実行すると、メニューから対象や配備先を選べる。スクリプトでは `cargo xtask help` と各サブコマンドの `--help` で指定方法を確認する。POSIXシェルでは `./scripts/xtask.sh`、PowerShellでは `./scripts/xtask.ps1` も使える。

実行ファイルの `--build-info` は起動前でも使える。出力にはGitコミットと変更の有無、ビルド時刻、環境、対象、プロファイル、ビルド時に指定した配備先と各格納先が含まれる。配備時のJSONは `usr/share/sousarc/info/build-info-<role>.json` にあり、実行ファイル内の情報と一致する。Webには別に `build-info-web.json` がある。

更新元を確認するには `cargo xtask verify --dest DIR` を使う。サーバーごとに、版、Gitコミット、プロファイル、UTC日時、コマンド、対象を表示する。Webは独立して更新できるため別の行に表示する。コミットの末尾に `+dirty` が付いていれば、ビルド時に作業ツリーに変更があった。更新中と表示された場合は、更新が終わってから検証する。

## 専用ディレクトリに配備する

既存の設定やデータを参照せずに新しい環境を用意するには、空の専用ディレクトリか未作成のパスを指定する。一般ユーザーで実行でき、配備したユーザーがファイルを所有する。この例は権威を先に配備し、コンテンツ提供を同じルートに追加する。

```sh
root="$HOME/sousarc"
cargo xtask deploy authority --dest "$root" --release
cargo xtask deploy content --dest "$root" --release
cargo xtask verify --dest "$root"
```

一度に配備する場合は、新しいルートに `cargo xtask deploy all --dest "$root" --release` を実行する。別ホストで運用するときは、それぞれのホストで対象のサービスを選び、通信先と相互TLSを設定する。同じルートに開発用と本番用の配備を混在させることはできない。

### 起動する

サービスを起動するには、各 [TOMLとTLSファイル](config.md) を用意し、権威、コンテンツ提供の順に実行する。本番用の初回配備ではTLSファイルを運用者が用意する。ブラウザーの公開URLを変更したら証明書の名前、`auth.public_origin`、`auth.rp_id` も確認する。PostgreSQLを使う場合は権威の起動環境にDBの接続URLを設定する。

```sh
# 端末1
"$HOME/sousarc/usr/bin/sousarc-authority-server" serve --sousarc-root-dir="$HOME/sousarc"

# 端末2
SOUSARC_ROOT_DIR="$HOME/sousarc" "$HOME/sousarc/usr/bin/sousarc-content-server"
```

指定の優先順は `--sousarc-root-dir`、`SOUSARC_ROOT_DIR`、`/`。JSON内の `/usr/`、`/var/`、`/etc/` はそのルートの下で解決する。ビルド時の配備先は記録用であり、移設後のパス解決には使わない。起動する実行ファイルも指定ルート内のものを使う。Windowsでは実行ファイルに `.exe` が付く。

## Linuxのシステムに配備する

OSの `/` に配備するには、一般ユーザーが成果物を準備し、管理者が信頼できるビルド済みの `xtask` で適用する。管理者が適用する段階ではCargoやnpmを実行しない。自動での権限昇格やユーザー作成は行わない。

1. 管理者は対象サービス用のユーザーと同名グループを用意する。権威は `sousarc-authority`、コンテンツ提供は `sousarc-content`。各ユーザーを同名グループに所属させ、相互に異なる非ゼロのUID・GIDを使う。
2. 一般ユーザーが配備先と同じプラットフォームで以下を実行する。準備先は新規ディレクトリを選び、表示されたSHA-256を記録する。

   ```sh
   cargo build --locked --release -p xtask
   cargo xtask prepare all --release --out "$HOME/sousarc-bundle"
   ```

3. 管理者は配布元と実行ファイルの信頼性を確認し、自分だけが書き換えられる場所に `xtask` を用意する。以下はそのファイルを `/root/tools/xtask`、受け取った準備物を `/root/sousarc-bundle` に置いた例。`DIGEST` には信頼できる経路で取得した64桁の値を設定する。準備物の一覧から読み直した値だけでは配布元を確認できない。

   ```sh
   /root/tools/xtask deploy --dest / --from /root/sousarc-bundle --sha256 "$DIGEST"
   /root/tools/xtask verify --dest /
   ```

4. 管理者は設定と本番用のTLSファイルを `/etc/sousarc/<role>/` に配置する。サービスの実行ユーザーが読めるよう、設定ディレクトリは `0750`、設定ファイルは `0640`、所有者はroot、グループは対象サービスとする。各実行ユーザーで `/usr/bin/sousarc-authority-server serve` または `/usr/bin/sousarc-content-server` を起動する。

片方だけの場合は `prepare authority` または `prepare content` を使う。更新時は新しい準備物を作り、管理者が上記の `deploy` を `update` に変えて適用する。対象とプロファイルは準備物で決まる。`--sha256` を省略した場合も一覧と各ファイルの照合は行う。署名用の秘密鍵は初回適用時に配備先で生成される。

### Linuxの配備を隔離コンテナで試験する

システムの `/` への配置とサービス権限をテストするには、[コンテナ試験](../../scripts/test-system-deployment.sh) を実行する。Linux のローカル Docker で `postgres:18-trixie` イメージを用意し、リポジトリルートで次を実行する。試験対象はコンテナ内のファイルシステム。ホスト側では一般ユーザーが一時ディレクトリに準備物と試験用の TLS 証明書を作る。

```sh
(
  set -eu
  work="$(mktemp -d)"
  trap 'rm -rf -- "$work"' EXIT
  cargo build --locked -p xtask --target-dir "$work/target"
  for role in authority content all; do
    cargo xtask prepare "$role" --release --out "$work/$role"
  done
  ./scripts/test-system-deployment.sh "$work/target/debug/xtask" \
    "$work/authority" "$work/content" "$work/all"
)
```

試験ではネットワークを無効化したコンテナに準備物を読み取り専用で渡す。サービスユーザーの不足、管理者権限の不足、準備物の不一致を拒否できることを確認する。続いて実行ユーザー、所有者、モード、片方ずつの配備と一括更新、設定と鍵の保持、既定ルートでの HTTPS 起動を検査する。試験後はコンテナと一時ディレクトリを削除する。

## サーバーとWebをアップデートする

配置済みの実行ファイルとWebを置き換えるには `update` を使う。対象を省くと、配置済みのサービスごとに以前のプロファイルを引き継ぐ。通常の更新ではサービスを再起動しない。

```sh
root="$HOME/sousarc"
cargo xtask verify --dest "$root"
cargo xtask update --dest "$root"
cargo xtask verify --dest "$root"
```

1. 作業前に配備を検証し、設定、鍵、DB、画像原本などのバックアップを確保する。版に応じて [SSDFの移行](run.md#ssdf-v9-への移行) も確認する。
2. 利用者の書き込みを止め、コンテンツ提供、権威の順で停止する。特にWebとサーバーの版を同時に切り替えたい場合は、更新中にリクエストを受けないようにする。
3. 更新して再検証する。片方だけの場合は `update authority` または `update content` を使う。途中の配置や検証に失敗したときは、退避した成果物を逆順に戻す。
4. 権威、コンテンツ提供の順で起動し、[配備結果を確認する](#配備結果を確認する)。ブラウザーでタブを読み直す。

既存の鍵、設定、証明書、実行時データ、共通アセット、辞書は更新で置換しない。鍵の欠損や署名の不一致があれば更新は中止する。復元に失敗したときは表示された退避先を保全する。電源断やDBの変更に対しては、作業前に取得したバックアップからの復旧が必要になる。

## 旧構成から移行する

旧版を使っている場合は、別のルートに新形式で配備してから設定とデータを移す。新しい `update` は旧形式のディレクトリを直接変換しない。

既存のサービスを止めずに確認した手順と、取得時点の異なるデータの扱いは [隔離コピーでの移行検証](deployment-migration.md) にまとめた。

| 旧構成 | 新しい配置・操作 |
| --- | --- |
| `target/debug`、`target/release`、配備先の `bin/` | `build` または `deploy` で `usr/bin/*-server` と対応するJSON・署名を生成する |
| `web/dist`、`content.ui_dir` | ビルドで `usr/share/sousarc/frontend` を生成する。旧設定項目は削除する |
| `--config FILE`、共通のTOML | 生成された2つのTOMLに必要な設定を移し、ルートを指定して起動する |
| `storage.path` のFjall | 停止後に中身を `var/lib/sousarc/authority/db` に移す。旧設定項目は削除する |
| `content.handle_store`、`content-data/handles` | 停止後に中身を `var/lib/sousarc/content/db` に移す。旧設定項目は削除する |
| `resources/images` | `var/lib/sousarc/authority/images` に原本を移す。追加の保存先は [画像の設定](config.md#画像の保存先と上限を変える) を参照 |
| `search_dictionary` | 辞書を `usr/share/sousarc/dictionaries` に展開して [版別のディレクトリ名](lindera.md) に変更する |
| `--bin-out-dir`、`--web-out-dir` | 配備先のルートを `--dest DIR` で指定する |

移行の予行では、隔離したDB、別ポート、開発用証明書を使う。本番の切り替え時は書き込みと両プロセスを停止し、同じ時点のDB、ハンドル、原本を保全する。開いたままのFjallを直接コピーしない。権威がPostgreSQLでもコンテンツ側のFjallは必要。DBの自動変換・自動復元は行わない。元の版に戻す場合は保存形式も確認する。

## ローカルプレビューをsystemdで管理する

開発用の両サーバーをまとめて再起動するには、Linuxのユーザーセッションで `preview` を実行する。既定は `.sousarc/dev`。別の開発用ルートを使う場合は `SOUSARC_ROOT_DIR` を設定する。PostgreSQLの接続情報はルート内の `etc/sousarc/authority/database.env` に `変数名=値` の形式で用意し、起動ユーザーだけが読めるようにする。

```sh
cargo xtask preview start
cargo xtask preview status
cargo xtask preview restart
cargo xtask preview deploy
cargo xtask preview stop
```

初回起動の前に `cargo xtask build` を実行する。別の作業ツリーや別ルートのユニットが既に同名で稼働している場合は操作を中止する。旧形式のプレビューを切り替える際は、元の環境で停止してから新しい環境で起動する。

`preview deploy` は既存の各サーバーのプロファイルを引き継いでビルドし、旧成果物を `target/xtask/preview-backups/` に退避してから両サーバーを停止する。新しい成果物で起動後、HTTPS応答を確認する。失敗時は旧成果物を復元し、もとの稼働状態に戻す。バックアップにDB、設定、鍵は含まれない。手動で戻す場合は両サービスを停止して、退避先の `usr/` にある実行ファイル、Web、JSONと署名を相対パスを保って一式で戻し、再検証する。

## 配備結果を確認する

画面とAPI中継が動いているか確認するには、両サービスを起動した状態で公開HTTPS入口に接続する。開発用CAと既定ポートで確認する例を示す。

```sh
ca=.sousarc/dev/etc/sousarc/content/tls/public-ca.pem
curl -sS --cacert "$ca" -o /dev/null -w '%{http_code}\n' https://localhost:8443/
curl -sS --cacert "$ca" -o /dev/null -w '%{http_code}\n' https://localhost:8443/api/v1/auth/me
```

画面は `200`、Cookieなしの `/api/v1/auth/me` は `401` が期待値。ブラウザーでページを再読み込みし、ログイン後に文書が開けることも確認する。

| 症状 | 確認する箇所 |
| --- | --- |
| 接続を拒否される、またはサービスが `failed` になる | サービスのログから、待受アドレスの重複、証明書・設定・バイナリのパス、権威のDB接続を確認する |
| 画面が表示されるがAPIは `502` | 権威サーバーの稼働状態、`content.authority_url`、相互TLSのCAとクライアント証明書を確認する |
| 新しい画面から呼んだAPIだけが `404` | 起動中の権威サーバーとWebクライアントが同じ版か確認する |
| 更新直後にJavaScriptやWASMの取得が失敗する | タブを再読み込みし、`usr/share/sousarc/frontend` の `index.html` と `assets/` が同じビルドの成果物か確認する |

systemdで起動した場合は、次のコマンドで直近の起動・停止時のログを確認できる。

```sh
journalctl --user -u sousarc-v3-preview-authority.service -u sousarc-v3-preview-content.service -n 80 --no-pager
```
