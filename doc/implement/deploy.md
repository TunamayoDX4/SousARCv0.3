# SousARC v0.3をビルド・配備・再起動する

開発環境を初めて作るときは `cargo xtask deploy --debug --dest .sousarc/dev` で両サーバー、Web、初期設定、開発用証明書をまとめて用意できる。以前の `build` で開発用の配備や部分ビルドを繰り返していた場合は、コマンド名を `dev-build` に変更する。旧版の `bin/` や `web/dist/` を使っている場合は、先に [旧構成から移行する](#旧構成から移行する) を参照。

| したいこと | コマンド例 |
| --- | --- |
| Rust のないサーバーに渡す[インストーラ](installer.md)を作る | `cargo xtask installer all --out ./sousarc.tar.gz` |
| 同梱バイナリで既存のサービスを更新する | `./sousarc-installer/sousarc-installer update --dest "$HOME/sousarc"` |
| 両サーバーとWeb用のWASM、Linux では閲覧ツールもビルドする | `cargo xtask build` |
| ログ閲覧ツールだけをビルドする（Linux） | `cargo xtask build logs --out ./logs-output` |
| 手元の開発環境を作る、または再ビルドする | `cargo xtask dev-build` |
| 開発環境の権威サーバーを更新する | `cargo xtask dev-build authority --dest .sousarc/review` |
| 開発環境のコンテンツ提供サーバーとWebを更新する | `cargo xtask dev-build content --dest .sousarc/review` |
| 専用のディレクトリへ配備する | `cargo xtask deploy --release --dest "$HOME/sousarc"` |
| 配備済みのサービスを更新する | `cargo xtask update --dest "$HOME/sousarc"` |
| 閲覧ツールを必須にして更新する（Linux） | `cargo xtask update --with-logs --dest "$HOME/sousarc"` |
| 配備した版と権限を確認する | `cargo xtask verify --dest "$HOME/sousarc"` |
| Linuxのシステムに配備する | [準備と管理者による適用](#linuxのシステムに配備する) |
| 開発用プレビューを再起動まで含めて更新する | `cargo xtask preview deploy` |

配備用のビルドは Git 作業ツリーのルートで実行する。単体インストーラで配備するホストにはソースやビルド環境は不要。[必要な開発ツールと初回起動](run.md)・[配備仕様と鍵](deployment-layout.md)・[設定](config.md)

<a id="conflicts"></a>
## 既存ファイルを置き換える

単体インストーラと `cargo xtask` は、置き換えるファイルやディレクトリがあるときだけ確認画面を表示する。PgUp・PgDn で一覧を読み、↑↓ で操作を選び Enter で確定する。選択は今回の操作全体に適用される。

| 画面の選択 | CLI での事前指定 | 結果 |
| --- | --- | --- |
| キャンセル（初期選択、Esc） | `--on-conflict cancel` | 既存の出力を保持し、同時に作成する予定だったファイルも配置しない |
| 退避 | `--on-conflict backup` | 元のファイルを残し、新しい一式を配置する |
| 上書き（前のものは削除） | `--on-conflict overwrite` | 新しい一式を配置し、成功後に古いファイルを削除する |

「退避」では各対象の親ディレクトリに `.sousarc-backup.<番号>/` を作り、元のファイル名で保存する。番号は一回の操作で共通で、完了時に表示される。Unix では退避ディレクトリは所有者専用の 0700。古い秘密鍵を含む退避先も保護する。プレビューだけは従来の `target/xtask/preview-backups/` に保存する。

**自動実行の変更点**　端末がない場合や `TERM=dumb` の場合、置き換えが発生すると事前指定なしでは停止する。従来から上書きしていた `update`、`dev-build`、再ビルドも対象。たとえば退避して更新するには `cargo xtask update --dest "$root" --on-conflict backup` を実行する。`--interactive` は設定の編集用で、置換確認の有無とは独立している。

設定作成・編集、鍵と証明書、配布物の生成、再配備にも同じ選択を使う。`prepare` は空のディレクトリか検証できる準備物だけを置換する。署名・権限の検査、リンクの拒否、実行時データの保護は引き続き有効。確認後に対象の変更を検出した場合は中止し、配置や検証の失敗時は置換したものを元に戻す。

## ビルドする

コンパイルだけ行う場合は `build` で、実行ファイルとWASMパッケージを取得できる。起動できる環境は「新規展開」で作る。

```sh
cargo xtask build
cargo xtask build authority content --debug --out ./compiler-output
cargo xtask build wasm tests --out ./test-output
```

- 対象は `authority`、`content`、`wasm`、`tests` と Linux の `logs` から複数選べる。省略時は両サーバーとWASMに加え、Linux では `bin/sousarc-logs` も作る。対象を指定すると選んだものだけを作る。`all` はテストと補助プログラムも含めてコンパイルする。テストは実行しない。
- 既定はRelease。Debugは `--debug` で指定する。WASMのうちSSDFは選択したプロファイルでコンパイルし、Linderaはnpmのロックファイルにある配布版を使う。ViteによるWebの生成は Content を含む配布物のビルド時に行う。
- 出力先の既定は `target/xtask/artifacts/release/` または `target/xtask/artifacts/debug/`。その下の `bin/`、`wasm/{ssdf,lindera}/`、`tests/` に選んだものを出力する。配備先に対応するビルド情報や署名、設定、鍵は生成しない。
- `--out` には新規・空のディレクトリ、またはこのコマンドの出力先を指定する。再ビルドで `wasm` や `tests` を選ぶと、対応するディレクトリを丸ごと置き換える。出力先はコンパイル専用とし、配備先、設定ファイル、手元のデータは外に置く。置換対象に既存の配備構造やTOML、鍵などを検出すると処理を中止する。その場合は別の空の出力先を選ぶ。
- 中間生成物は `target/xtask/build/` に置く。別のディスクを使うときは環境変数 `SOUSARC_XTASK_TARGET_DIR` に専用の絶対パスを指定する。指定したディレクトリの下に作業ツリーごとの `workspace-<ハッシュ値>/` が作られる。

### メニューで操作する

端末で引数なしの `cargo xtask` を実行すると、次の操作を選べる。↑↓で移動し、Enterで決定する。Escで一つ前の画面に戻り、Ctrl+Cで中止する。

| メニュー | 操作 |
| --- | --- |
| ビルド・展開 → SousARCのコンパイル | Spaceで対象を切り替え、プロファイル・出力先を選んで実行 |
| ビルド・展開 → インストーラの作成 | 配備種別と対象を選び、指定した tar.gz ファイルを作成 |
| ビルド・展開 → 新規展開 | ローカルでプロファイルと対象を選んでビルドするか、準備物を選択。配備ルートを指定し設定を確認 |
| ビルド・展開 → アップデート | 配備ルートと更新元を選び、対象・プロファイルと設定を確認 |
| 管理 → 設定 → 作成・編集 | [設定エディタ](config.md#エディタで確認して保存する)でTOMLを作成・変更 |
| 管理 → 鍵・証明書 | [Ed25519 鍵ペア、内部の相互 TLS、開発用証明書を生成](#鍵と証明書を生成する) |
| 検証 → 起動チェック | コンフィグ起動チェック、起動構成のチェックから選択 |
| 検証 → SSDFチェック・systemd起動状況のチェック | 配備物の対応版、またはユニットの状態を確認 |
| 引数一覧 | メニューにない補助コマンドを含め、各引数をスクロールして確認 |
| 終了 | xtaskを終了 |

メニューからコンパイル、インストーラの作成、新規展開、アップデート、設定の作成・編集、鍵・証明書の生成を実行すると、成功時に「■正常終了■」と作業名が表示される。Enterで最初のメニューに戻り、続けて別の作業を選べる。前の入力や選択はリセットされる。最初のメニューでEscを押すと終了する。`cargo xtask build` など、サブコマンドを直接指定した場合は作業後にそのまま終了する。

メニューからの保存や配備に失敗した場合、エラー画面のEnterで同じ内容を再試行できる。確認済みの設定は再入力せずに使える。確認後に元の設定や配備物が変わった場合は上書きを中止するので、Escで戻って読み直す。エラー画面から戻ると確認済みの下書きは破棄される。復元に失敗したときは再試行せず終了する。

検証結果は↑↓やPageUp・PageDownでスクロールできる。Rで同じ検査を再実行し、EnterまたはEscで入力画面に戻る。

入出力が端末に接続されていない場合や `TERM=dumb` の端末では、メニューと設定エディタを使えない。`cargo xtask help` と各サブコマンドの `--help` で引数を確認して実行する。POSIXシェルでは `./scripts/xtask.sh`、PowerShellでは `./scripts/xtask.ps1` も使える。

### 開発環境を部分的にビルドする

開発中に一部を作り直す場合は、`dev-build` に対象を指定する。対象を省略すると両サービスとWebを作り直す。既定はDebugで、`--release` を付けても開発用の配置を維持する。

```sh
cargo xtask dev-build
cargo xtask verify --dest .sousarc/dev
.sousarc/dev/usr/bin/sousarc-authority-server --build-info
.sousarc/dev/usr/bin/sousarc-content-server --build-info
```

- `authority` は権威サーバー、`content` はコンテンツ提供サーバーとWeb、`servers` は両サーバーをビルドする。Linux ではいずれも閲覧ツールを追加・更新する。`web` はWebだけを更新する。初回に `servers` と `web` を分けた場合は、両方を作ってからコンテンツ提供サーバーを起動する。
- `--dest` の既定はこの作業ツリーの `.sousarc/dev`。配備先にはDBや画像も入るため、清掃の対象となる `target/` の外を選ぶ。

配備した実行ファイルの `--build-info` は起動前でも使える。出力にはGitコミットと変更の有無、ビルド時刻、環境、対象、プロファイル、論理ルート（通常は `.`、システム用は `/`）と各格納先が含まれる。配備時のJSONは `usr/share/sousarc/info/build-info-<role>.json` にあり、実行ファイル内の情報と一致する。Webには別に `build-info-web.json` がある。

更新元を確認するには `cargo xtask verify --dest DIR` を使う。サーバーごとに、版、Gitコミット、プロファイル、UTC日時、コマンド、対象を表示する。Webは独立して更新できるため別の行に表示する。コミットの末尾に `+dirty` が付いていれば、ビルド時に作業ツリーに変更があった。更新中と表示された場合は、更新が終わってから検証する。

## 専用ディレクトリに配備する

ドメインの下に他のサービスがある場合は、[指定パスでの公開](public-url.md)を参照。配備ルートはサーバー上のファイルの置き場所を決める。ブラウザーから見えるパスは別に設定できる。

新規展開には `deploy` を使う。既定は実展開用のReleaseで、相互TLSと公開HTTPSの証明書を個別に持ち込みまたは自動生成にできる。`--debug` は開発用のDebugと既定の開発用TLSを選ぶ。対話メニューと同様に設定を確認したい場合は `--interactive` を付ける。省略すると既存の設定を検査し、未作成のサービスには既定の設定を用意する。

既存の設定やデータを参照せずに新しい環境を用意するには、空の専用ディレクトリか未作成のパスを指定する。一般ユーザーで実行でき、配備したユーザーがファイルを所有する。この例は権威を先に配備し、コンテンツ提供を同じルートに追加する。

```sh
root="$HOME/sousarc"
cargo xtask deploy authority --dest "$root" --release
cargo xtask deploy content --dest "$root" --release
cargo xtask verify --dest "$root"
```

一度に配備する場合は、新しいルートに `cargo xtask deploy all --dest "$root" --release` を実行する。別ホストで運用するときは、それぞれのホストで対象のサービスを選び、通信先と相互TLSを設定する。同じルートに開発用と本番用の配備を混在させることはできない。

### 鍵と証明書を生成する

「管理」→「鍵・証明書」で種類を選び、保存先と生成内容を確認してEnterを押す。既存ファイルがあれば[置換方法を選ぶ](#conflicts)。生成には Ed25519 を扱える OpenSSL CLI を使う。

**実展開用の証明書を選ぶ**　両サーバーの新規展開では設定エディタの確認後に次の2つの設問が表示される。それぞれ独立して選択でき、既定はどちらも「自分で用意する」。非対話実行で省略した項目も持ち込みになる。`--interactive` で選択を引数に指定すると、その設問をスキップする。

| 設問 | CLI での選択 | 自動生成する証明書のホスト名 |
|---|---|---|
| サーバー間の相互 TLS | `--internal-tls existing` または `generate` | `content.authority_url` のホスト名または IP アドレス |
| 公開 HTTPS の証明書 | `--public-https existing` または `generate` | `auth.public_origin` の DNS ホスト名 |

両方を自動生成する場合は、先にブラウザーで使う公開オリジンと WebAuthn RP ID を設定しておく。

```sh
cargo xtask deploy --dest "$HOME/sousarc" --internal-tls generate --public-https generate
```

**公開 HTTPS の自動生成**　Content の既定の `etc/sousarc/content/tls/` にサーバー証明書 `web.pem`、秘密鍵 `web.key`、専用のローカル CA 証明書 `public-ca.pem` を配置する。既存ファイルの置換を承認すると3ファイルをまとめて再発行する。`content.cert`、`content.key` が独自パスの場合は生成を中止する。持ち込みの場合は独自パスを使える。

ローカル CA 発行の証明書で接続するには、利用端末で `public-ca.pem` を信頼する設定が必要。秘密鍵は配布しない。一般公開サイトなど、利用端末に CA を登録できない場合は、ブラウザーが信頼する認証局の証明書を自分で用意する。サーバー証明書の有効期間は825日。CA 秘密鍵は残らず、自動更新も行わない。

Content 単独で新規展開するときは公開 HTTPS だけを選択する。自動生成時は Authority 側の公開オリジンに合わせ、ホスト名だけを入力する。CLI では次のように指定する。

```sh
cargo xtask deploy content --dest "$HOME/sousarc" --public-https generate --public-host books.home.arpa
```

**相互 TLS のみ自動生成する**　公開 HTTPS を持ち込む場合の例を示す。

```sh
cargo xtask deploy --dest "$HOME/sousarc" --internal-tls generate
```

`--internal-tls existing` は既存の証明書を使う。非対話で指定を省略した場合も持ち込みになる。片方ずつ展開した場合や、両方を既に展開していて内部 TLS をこれから用意する場合は、配備ルートを「管理」→「鍵・証明書」→「サーバー間の相互 TLS 証明書の生成」で指定する。CLI からも実行できる。

```sh
cargo xtask keys mtls --dest "$HOME/sousarc"
```

生成前に `content.authority_url` を確認する。そのホスト名または IP アドレスが Authority 証明書の SAN になる。内部 TLS の保存先には次の既定パスを使う。

| 配備ルート内の保存先 | 自動生成するファイル |
| --- | --- |
| `etc/sousarc/authority/tls/` | `authority.pem`、`authority.key`、`client-ca.pem` |
| `etc/sousarc/content/tls/` | `authority-ca.pem`、`client.pem`、`client.key` |

6ファイルが全部または一部だけ存在する場合も、置換を承認すると新しい CA と鍵で6ファイルをまとめて再発行する。「退避」を選ぶと両側の `tls/` 直下に同じ番号の退避ディレクトリができる。旧版に戻す場合は同じ世代の一式を使う。独自の内部 TLS パスを使う場合は、対応するファイルを自分で用意する。公開 HTTPS の選択や保存先には影響しない。起動前に `cargo xtask check startup --dest "$HOME/sousarc"` で確認する。

内部用のサーバー証明書とクライアント証明書はそれぞれ別の CA から発行する。証明書の有効期間は825日、CA は3,650日。CA 秘密鍵は保存しない。`update` は鍵の再発行や期限の延長を行わないので、有効期限までに両側を一緒に交換する。生成時にサービスは再起動しない。

**単独の鍵ペアを作る**　`cargo xtask keys ed25519 --dir "$HOME/sousarc-client-keys"` で、暗号化なしの PKCS#8 秘密鍵 `ed25519-private.pem` と SPKI 公開鍵 `ed25519-public.pem` を作る。Linux の新規ディレクトリは `0700`、秘密鍵は `0600`、公開鍵は `0644`。秘密鍵は配布しない。この操作は利用者の登録、証明書の発行、配備用署名鍵の変更を行わない。

**開発用証明書を作る**　`cargo xtask dev-certs DIR` で localhost 用の公開 HTTPS と相互 TLS の一式を指定ディレクトリ直下に出力する。開発用の `deploy --debug` と `dev-build` は初回に従来どおり各サービスの `tls/` に開発用証明書を配置する。

### 起動する

サービスを起動するには、各 [TOMLとTLSファイル](config.md) を用意し、権威、コンテンツ提供の順に実行する。[公開 URL](public-url.md) を変更したら、`content.public_url` と権威側の `auth.public_origin`・`auth.public_path` を照合する。ホスト名を変更した場合は証明書の名前と `auth.rp_id` も確認する。PostgreSQLを使う場合は権威の起動環境にDBの接続URLを設定する。

```sh
# 端末1
"$HOME/sousarc/usr/bin/sousarc-authority-server" serve --sousarc-root-dir="$HOME/sousarc"

# 端末2
SOUSARC_ROOT_DIR="$HOME/sousarc" "$HOME/sousarc/usr/bin/sousarc-content-server"
```

指定の優先順は `--sousarc-root-dir`、`SOUSARC_ROOT_DIR`、`/`。JSON内の `/usr/`、`/var/`、`/etc/` はそのルートの下で解決する。ビルド時の配備先は記録用であり、移設後のパス解決には使わない。起動する実行ファイルも指定ルート内のものを使う。Windowsでは実行ファイルに `.exe` が付く。

Linux の新規配備と通常の `cargo xtask update --dest "$root"` で `usr/bin/sousarc-logs` が入る。旧版から片側ずつ更新する場合は、最後の未対応サーバーの更新時に自動で追加する。`cargo xtask verify --with-logs --dest "$root"` で閲覧ツールの4ファイルも検証する。閲覧時は `"$root/usr/bin/sousarc-logs" --root "$root"` で配備先の原本を開く。別の UNIX ユーザーに読取権限を与えるには [役割単位の委任](logging.md#delegation) を参照。

## 起動前に検査する

配備先の設定とファイルを検査すると、サービスを起動する前に、書式の誤りやTLSファイルの不足、両サーバー間の設定の食い違いを確認できる。

```sh
root=.sousarc/dev
cargo xtask check config "$root"
cargo xtask check startup --dest "$root"
cargo xtask check ssdf --dest "$root"
```

| 検査 | 確認する内容 |
| --- | --- |
| `check config PATH [--role authority\|content]` | TOMLファイル、配備ルート、または設定ディレクトリ直下のTOMLをサーバーと同じ型と規則で検査。両設定があれば公開オリジンと配置パスも照合する。原文は書き換えない |
| `check startup --dest DIR` | 配備の署名と権限、設定、TLS証明書・鍵・CAの読み込み、辞書、保存先、環境変数の指定を確認。両サービスがある場合は公開 URL、上限、待ち受け、接続先、内部 TLS の証明書も照合 |
| `check ssdf --dest DIR` | 署名を検証し、サーバーとWebのSSDF対応版を実行中のxtaskの対応版と比較。版の不一致と、ビルド情報v1で版が不明な場合は失敗として表示 |
| `check systemd` | Linuxでプレビュー用のユーザーユニットを照会。`--scope system` でシステムユニットに切り替え |

DB・SMTP・S3の環境変数名に表示できない文字があると、`check config` と `check startup` は変数名を伏せ、該当する設定キーを示して警告する。S3の保存先名は `images.storages.*.secret_key_env` のように `*` で示す。警告だけでは検査は失敗しない。設定を確認し、接続URLやパスワードそのものが書かれていれば、[設定エディタで変数名に置き換える](config.md#エディタで確認して保存する)。

CLIでは失敗があると終了コードは非ゼロになる。「未確認」の項目は実際の起動環境で確認する。検査はサービスを起動せず、ポートの確保、TLS通信、DBの初期化・接続、保存済み文書の検査や移行も行わない。サービスにだけ渡した環境変数はxtaskから確認できないことがある。

**内部 TLS の証明書**　コンテンツ側の `content.authority_ca` で原典の `authority.cert` を、原典側の `authority.client_ca` で `content.client_cert` を検証する。どちらも証明書チェーン、用途、有効期間を確認し、原典証明書ではさらに `content.authority_url` のホスト名または IP アドレスを照合する。公開 HTTPS の証明書はこの相互照合の対象に含めない。

| 接続先と配備の関係 | 判定 |
| --- | --- |
| 両サービスを配備し、`localhost`・ループバックアドレスと原典の待ち受けが直接接続できる設定、または明示した IP アドレスとポートが原典の待ち受けに一致 | 証明書の不一致は「失敗」。`preview start`・`restart`・`deploy` も稼働中のサービスを停止する前に中断する |
| 一般の DNS 名や中継などで、配備した原典が実際の接続先か判断できない | 手元の証明書との不一致は「警告」。実際の接続先は「未確認」として、コンテンツ側から疎通を確認する |
| 片方だけを配備 | 相互照合は「未確認」。配備した側のファイルや TLS 構成は引き続き検査する |

たとえば `authority.example.test` だけを対象に発行した証明書は、URL を `https://localhost:9443` に変えると名前が一致しない。同じマシンに接続する場合でも、URL には証明書に合う名前を指定する。その名前をコンテンツサービスの実行環境で解決できるか、[認証中継の確認手順](#auth-gateway)で調べる。起動検査は DNS や hosts を使った名前解決を行わない。

権威側で指定した辞書を読み込めない場合は起動構成の検査に失敗する。コンテンツ側の任意の辞書が読み込めない場合は警告を表示する。コンテンツ側は権威側に検索を中継できる。辞書のパス指定が不正な場合は両方とも失敗になる。

systemdの既定のユニット名はプレビュー用の `sousarc-v3-preview-authority.service` と `sousarc-v3-preview-content.service`、システム用の `sousarc-authority.service` と `sousarc-content.service`。独自のユニット名を使うときは照会先を指定する。停止中、異常終了、未導入、照会失敗はそれぞれ区別して表示する。

```sh
cargo xtask check systemd
cargo xtask check systemd --scope system --role content --content-unit my-content.service
cargo xtask check systemd --scope system --authority-unit my-auth.service --content-unit my-content.service
```

## Linuxのシステムに配備する

[システム用インストーラ](installer.md)を使う場合は `cargo xtask installer all --system --out ./system.tar.gz` で作成する。以下の手順1でユーザーを用意し、手順2・3の代わりに、検証して展開した `sousarc-installer` で `deploy --dest /` または `update --dest /` を実行する。

従来の `prepare` で OS の `/` に配備するには、一般ユーザーが成果物を準備し、管理者が信頼できるビルド済みの `xtask` で適用する。管理者が適用する段階ではCargoやnpmを実行しない。自動での権限昇格やユーザー作成は行わない。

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

4. 管理者は設定と持ち込むTLSファイルを `/etc/sousarc/<role>/` に配置する。サービスの実行ユーザーが読めるよう、設定ディレクトリは `0750`、設定ファイルは `0640`、所有者はroot、グループは対象サービスとする。各実行ユーザーで `/usr/bin/sousarc-authority-server serve` または `/usr/bin/sousarc-content-server` を起動する。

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

配置済みの実行ファイルとWebを置き換えるには `update` を使う。対象を省くと、署名を検証したビルド情報から配置済みのサービスを判定する。権威、コンテンツ提供、Webの各プロファイルを個別に引き継ぐ。選択した対象をすべてReleaseにそろえる場合は `--release` を指定する。通常の更新ではサービスを再起動しない。

```sh
root="$HOME/sousarc"
cargo xtask verify --dest "$root"
cargo xtask update --dest "$root"
cargo xtask verify --dest "$root"
```

1. 作業前に配備を検証し、設定、鍵、DB、画像原本などのバックアップを確保する。版に応じて [SSDFの移行](run.md#ssdf-v9-への移行) も確認する。
2. 利用者の書き込みを止め、コンテンツ提供、権威の順で停止する。特にWebとサーバーの版を同時に切り替えたい場合は、更新中にリクエストを受けないようにする。旧版のログ閲覧用プロセスを使っていた場合は、更新前に [旧公開先の停止と回収](logging.md#retire-view) を行う。
3. 更新して再検証する。片方だけの場合は `update authority` または `update content` を使う。途中の配置や検証に失敗したときは、退避した成果物を逆順に戻す。
4. 権威、コンテンツ提供の順で起動し、[配備結果を確認する](#配備結果を確認する)。ブラウザーでタブを読み直す。

設定の不足や変更を確認するには `cargo xtask update --dest "$root" --interactive` を使う。確定した設定は成果物と一緒に反映し、配置や検証に失敗した場合は一緒に復元する。対話なしでは既存の設定を書き換えず、不正な設定を検出するとビルド前に中止する。

既存の鍵、証明書、実行時データ、共通アセット、辞書は更新で置換しない。鍵の欠損や署名の不一致があれば更新は中止する。復元に失敗したときは各対象の親にある `.deploy.*` とその中の `recovery.json`、退避を選択した場合は `.sousarc-backup.*` も保全する。電源断やDBの変更に対しては、作業前に取得したバックアップからの復旧が必要になる。

## 旧構成から移行する

旧版を使っている場合は、別のルートに新形式で配備してから設定とデータを移す。新しい `update` は旧形式のディレクトリを直接変換しない。

既存のサービスを止めずに確認した手順と、取得時点の異なるデータの扱いは [隔離コピーでの移行検証](deployment-migration.md) にまとめた。

| 旧構成 | 新しい配置・操作 |
| --- | --- |
| `target/debug`、`target/release`、配備先の `bin/` | `dev-build` または `deploy` で `usr/bin/*-server` と対応するJSON・署名を生成する |
| `web/dist`、`content.ui_dir` | ビルドで `usr/share/sousarc/frontend` を生成する。旧設定項目は削除する |
| `--config FILE`、共通のTOML | 生成された2つのTOMLに必要な設定を移し、ルートを指定して起動する |
| `storage.path` のFjall | 停止後に中身を `var/lib/sousarc/authority/db` に移す。旧設定項目は削除する |
| `content.handle_store`、`content-data/handles` | 停止後に中身を `var/lib/sousarc/content/db` に移す。旧設定項目は削除する |
| `resources/images` | `var/lib/sousarc/authority/images` に原本を移す。追加の保存先は [画像の設定](config.md#画像の保存先と上限を変える) を参照 |
| `search_dictionary` | 辞書を `usr/share/sousarc/dictionaries` に展開して [版別のディレクトリ名](lindera.md) に変更する |
| `--bin-out-dir`、`--web-out-dir` | 配備先のルートを `--dest DIR` で指定する |

移行の予行では、隔離したDB、別ポート、開発用証明書を使う。本番の切り替え時は書き込みと両プロセスを停止し、同じ時点のDB、ハンドル、原本を保全する。開いたままのFjallを直接コピーしない。権威がPostgreSQLでもコンテンツ側のFjallは必要。DBの自動変換・自動復元は行わない。元の版に戻す場合は保存形式も確認する。JSONL 原本と区画管理情報の保全、旧公開物の回収、旧版に戻す前の権限の復元は [ログの移行と切り戻し](logging.md#deploy) に従う。

## ローカルプレビューをsystemdで管理する

開発用の両サーバーをまとめて再起動するには、Linuxのユーザーセッションで `preview` を実行する。既定は `.sousarc/dev`。別の開発用ルートを使う場合は `SOUSARC_ROOT_DIR` を設定する。PostgreSQLの接続情報はルート内の `etc/sousarc/authority/database.env` に `変数名=値` の形式で用意し、起動ユーザーだけが読めるようにする。

```sh
cargo xtask preview start
cargo xtask preview status
cargo xtask preview restart
cargo xtask preview deploy
cargo xtask preview stop
```

初回起動の前に `cargo xtask dev-build` を実行する。別の作業ツリーや別ルートのユニットが既に同名で稼働している場合は操作を中止する。旧形式のプレビューを切り替える際は、元の環境で停止してから新しい環境で起動する。

`start`、`restart`、`deploy` は、起動や停止の前に両サーバーの設定、TLS、辞書、画像の保存先、上限の一致と接続先を確認する。設定に問題があれば `cargo xtask check startup --dest DIR` で詳細を確認する。

`start` と `restart` は、公開CA、curl、Contentの固定ポートがそろうと、画面と認証APIのHTTPS応答も確認する。そろわない場合は約1秒間、同じプロセスが稼働していることを確認し、HTTPS応答は未確認と表示する。`deploy` ではHTTPS確認が必須のため、ビルド前とビルド後の両方でこれらの条件を検査する。`content.listen` のポートが `0` の場合はサービスを停止せずに中止する。

`preview deploy` は既存の各サーバーのプロファイルを引き継いでビルドし、両サーバーを停止する前に置換方法を確認する。「退避」を選ぶと旧成果物を `target/xtask/preview-backups/` に保存する。新しい成果物で起動後、HTTPS応答を確認する。失敗時は旧成果物を復元し、もとの稼働状態に戻す。バックアップにDB、設定、鍵は含まれない。手動で戻す場合は両サービスを停止して、退避先の `usr/` にある実行ファイル、Web、JSONと署名を相対パスを保って一式で戻し、再検証する。

## 配備結果を確認する

画面とAPI中継が動いているか確認するには、両サービスを起動した状態で公開HTTPS入口に接続する。以下は開発用CAと既定ポートで直下を確認する例。指定パスでは base の末尾に /sousarcv3 などを加える。プレビューの疎通確認は Content の待受先と配置パスを使うため、前段を通る接続は外部からも確認する。

```sh
ca=.sousarc/dev/etc/sousarc/content/tls/public-ca.pem
base=https://localhost:8443
curl -sS --cacert "$ca" -o /dev/null -w '%{http_code}\n' "$base/"
curl -sS --cacert "$ca" -o /dev/null -w '%{http_code}\n' "$base/api/v1/auth/me"
```

画面は `200`、Cookieなしの `/api/v1/auth/me` は `401` が期待値。ブラウザーでページを再読み込みし、ログイン後に文書が開けることも確認する。

| 症状 | 確認する箇所 |
| --- | --- |
| 接続を拒否される、またはサービスが `failed` になる | 起動時の固定診断と [JSONL の障害記録](logging.md) を読み、待受、証明書、設定、権威の DB 接続を配備先で照合する |
| 画面が表示されるがAPIは `502` | [認証APIの中継を調べる](#auth-gateway)手順で、コンテンツ側から原典に接続できるか確認する |
| 新しい画面から呼んだAPIだけが `404` | 起動中の権威サーバーとWebクライアントが同じ版か確認する |
| 更新直後にJavaScriptやWASMの取得が失敗する | タブを再読み込みし、`usr/share/sousarc/frontend` の `index.html` と `assets/` が同じビルドの成果物か確認する |

systemd の journal には直近の起動・停止や固定の緊急診断が残る。サービスの通常記録は [専用 TUI](logging.md#view) で確認する。旧版の journal には利用者情報が含まれる可能性があるため、取扱いに注意する。

```sh
journalctl --user -u sousarc-v3-preview-authority.service -u sousarc-v3-preview-content.service -n 80 --no-pager
```

<a id="auth-gateway"></a>
### 画面は開くが認証 API が 502 を返す場合

コンテンツサーバーは画面を直接配信し、認証 API を原典（権威）サーバーに中継する。ブラウザーから公開ポートに接続できても、コンテンツサーバーから `content.authority_url` への通信には別の名前解決と相互 TLS が必要になる。メール配送を停止していても、正常時は Cookie なしの `/api/v1/auth/options` が 200、`/api/v1/auth/me` が 401 を返す。

ブラウザーのネットワーク欄で 502 の応答ヘッダー `X-SousARC-Upstream-Error` を確認する。ヘッダーがない旧版でも、下記の接続確認は行える。

| 分類 | 管理者が確認する箇所 |
| --- | --- |
| `dns` | コンテンツ側のホスト名解決と `content.authority_url` の綴り |
| `refused` | 原典の起動状態、`authority.listen` と接続先ポート、IPv4 と IPv6 の違い |
| `timeout`、`connect` | サービスの通信制限、経路、ファイアウォール、タイムアウト時は原典の負荷も確認 |
| `server_certificate` | 原典証明書のホスト名と有効期限、`content.authority_ca`、両環境の時刻 |
| `client_certificate` | `content.client_cert` と `content.client_key` の組、証明書の有効期限、`authority.client_ca` |
| `tls`、`transport` | 両プロセスのログ、相互 TLS の設定、応答前の切断 |

コンテンツサービスの実行環境で、接続先と証明書を実際の設定に合わせて次のように確認する。例は同一ホスト上で原典が IPv4 のループバックも待ち受け、証明書を標準の相対パスに配置した場合。秘密鍵はサーバーに置いたまま、サービスの実行ユーザーで使う。

```sh
host=authority.example.test
port=9443
tls="${SOUSARC_ROOT_DIR:-/}/etc/sousarc/content/tls"
getent ahosts "$host"
check_authority() {
  curl -q --noproxy '*' --connect-timeout 8 --max-time 15 -sS \
    --cacert "$tls/authority-ca.pem" --cert "$tls/client.pem" --key "$tls/client.key" \
    -o /dev/null -w 'HTTP %{http_code}\n' "$@" "https://$host:$port/api/v1/auth/options"
}
check_authority
check_authority --resolve "$host:$port:127.0.0.1"
```

2 回目は証明書の検証に使う名前を維持し、接続先の IP だけを固定する。2 回目だけが 200 なら、名前解決の結果とそのアドレスへの経路を調べる。両方が TLS エラーなら、上表の証明書と CA を確認する。両方が 200 で公開側が 502 の場合は、稼働中のコンテンツプロセスが読み込んだ設定、証明書の更新時刻とプロセスの起動時刻、サービス固有の通信制限を確認する。
