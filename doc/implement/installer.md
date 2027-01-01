# Rust のないサーバーに SousARC を配備・更新する

ビルド機でインストーラを作り、サーバーに転送するのは tar.gz ファイル1個です。展開後の `sousarc-installer` から、新規展開、アップデート、設定編集、鍵と証明書の生成、検証を実行できます。更新時は新しい版で作ったインストーラを使います。更新用のバイナリも同梱され、配備時のダウンロードはありません。

## 1. ビルド機で作る

[ビルド環境](run.md)のある Git 作業ツリーから実行します。配備先と同じ OS と CPU アーキテクチャを使い、Linux では glibc などの実行環境も合わせてください。ホスト向けのネイティブビルドです。OS と CPU の照合だけでは、共有ライブラリや CPU 拡張の互換性までは判断できません。

```sh
cargo xtask installer all --out ./sousarc.tar.gz
```

`cargo xtask` の「ビルド・展開 → インストーラの作成」からも種類、対象、プロファイル、出力ファイルを選べます。既存ファイルがあれば[キャンセル・退避・上書き](deploy.md#conflicts)から選びます。出力はソース、ビルド作業領域、配備先の外に置きます。出力例は `target/xtask/installers/sousarc.tar.gz` です。

| 指定 | 内容 |
| --- | --- |
| 省略または `all` | Authority、Content、Web 一式 |
| `authority` | Authority のみ。Web のビルドは不要 |
| `content` | Content と Web 一式 |
| オプションなし | 通常の本番用 Release。専用ディレクトリに配備 |
| `--debug` | 開発用 Debug。開発用 TLS を初回に用意 |
| `--system` | Linux の `/` 用 Release。`--debug` との併用不可 |

Linux ではサーバーの選択やプロファイルにかかわらず、閲覧ツール `sousarc-logs` の Release 版を1本同梱します。新規配備と通常の更新で `usr/bin/sousarc-logs` に配置します。

作成時に表示される **アーカイブ SHA-256** と **索引 SHA-256** を記録します。両方とも信頼できる経路で管理者に渡してください。インストーラ自身は常に Release です。単体だけをビルドする場合は `cargo build --locked --release -p sousarc-installer` を使います。

## 2. サーバーで確認して展開する

ソース、Git、Cargo、rustc、Node.js、npm、wasm-pack は不要です。tar.gz の展開手段と各バイナリの実行環境を用意します。開発用 TLS や証明書を生成する場合は OpenSSL CLI、systemd の状態照会には systemctl が必要です。

実行ファイルを含むため、**展開前**に配布元から別途受け取ったアーカイブ SHA-256 で照合します。Linux では次のように実行できます。`ARCHIVE_SHA256` には信頼した値を設定しておきます。版ごとに新しい作業ディレクトリを使ってください。

```sh
printf '%s  %s\n' "$ARCHIVE_SHA256" sousarc.tar.gz | sha256sum -c - &&
  mkdir unpack &&
  tar -xzf sousarc.tar.gz -C unpack
```

確認と展開に成功したら、次のコマンドで TUI を起動します。

```sh
./unpack/sousarc-installer/sousarc-installer
```

[指定パスで公開する](public-url.md)場合も同じ配布物を使えます。配信・権威を別々に配備する場合は、公開オリジンと配置パスを両ホストで照合してください。

「展開 → 新規展開」で、展開したファイルとは別の配備ルート（例 `/srv/sousarc`）と対象を選びます。初回は未作成か空のディレクトリ、または事前に設定を作成したルートを使います。[設定エディタ](config.md#エディタで確認して保存する)で内容を確認し、Ctrl+S、Enter で確定します。必要に応じて[内部の相互 TLS と公開 HTTPS](deploy.md#鍵と証明書を生成する)を選びます。公開サービスには運用環境で信頼される証明書を用意してください。

再配備と更新でも、既存の出力を置き換える前に確認します。端末のない自動更新では、元の成果物を保存する場合は `--on-conflict backup`、保存しない場合は `--on-conflict overwrite` を指定してください。

CLI では次のように指定します。`INDEX_SHA256` にはビルド機で表示された**索引**の値を設定します。`--interactive` を省略すると、既存設定を検査し、未作成の設定には既定値を使います。実展開で証明書の生成を指定しなければ持ち込みとなります。

```sh
tool=./unpack/sousarc-installer/sousarc-installer
root="$HOME/sousarc"
"$tool" deploy --dest "$root" --sha256 "$INDEX_SHA256" --interactive
"$tool" verify --dest "$root"
"$tool" check config "$root"
"$tool" check startup --dest "$root"
```

実行ファイルの隣にある `payload/` を使うため、起動時のカレントディレクトリは問いません。別の準備物を指定する場合は `--from /path/to/sousarc-installer/payload` を付けます。ツール単体でも `config create`、`config edit`、`check`、`keys`、`dev-certs`、`verify` を使えます。

Linux のシステム用は、先に[サービスごとのユーザーとグループ](deploy.md#linuxのシステムに配備する)を作成します。管理者だけが書き換えられる場所で検証・展開し、管理者として `--dest /` を指定します。自動での権限昇格やユーザー作成は行いません。

## 3. 新しい配布物で更新する

1. 同じ配備種別・プロファイルで新しい版をビルドし、手順2と同様に別の場所へ展開します。DB と運用データをバックアップし、対象サービスを停止します。
2. **新しい**インストーラの「展開 → アップデート」で既存ルートを指定します。自動判定は、同梱され、かつ配備済みのサービスだけを更新します。未配備のサービスを追加する場合は「新規展開」を使います。
3. 検証後、運用中の起動方法でサービスを再起動します。ツールはサービスの停止・再起動や DB の移行を行いません。

```sh
tool=./next/sousarc-installer/sousarc-installer
"$tool" update --dest "$root" --sha256 "$NEW_INDEX_SHA256"
"$tool" verify --dest "$root"
"$tool" check startup --dest "$root"
```

`update authority` は Authority を、`update content` は Content と Web を差し替えます。`update all` は両方の同梱と配備を要求します。明示した対象がない場合、配備種別やプロファイルが違う場合、準備物や既設の署名検証に失敗した場合は適用を中止します。版番号の大小では判定しないため、適用する版は管理者が確認します。

Linux の通常の更新は、未導入の閲覧ツールを追加し、導入済みなら更新します。`deploy` で役割を追加する場合は既設のツールを保持します。ログ形式に未対応のサーバーが残る場合は、最後の未対応サーバーを更新したときにツールを追加します。詳しくは [段階更新](logging.md#deploy) を参照してください。

閲覧ツールを必須にする場合は `update --with-logs` を使います。ツールが同梱されていない場合や未対応のサーバーが残る場合は更新を中止します。配備後は `verify --with-logs --dest "$root"` で署名と対応版を検証できます。

旧版の閲覧用複製がある場合は、更新前に [旧公開先を回収](logging.md#retire-view) します。更新後は権限のある UNIX ユーザーが `"$root/usr/bin/sousarc-logs" --root "$root"` で原本を読みます。新規配備は役割ごとに 0700/0600 です。更新は [役割別の委任](logging.md#delegation) を含め、既存のログの所有権とモードを検査して維持します。

更新では DB、画像、署名鍵、TLS、ログ、監査鍵、未配送の予約、承認消費の記録、キャッシュ、辞書を保持します。設定ファイルは対話で承認した変更だけを反映し、非対話更新では原文を維持します。配置や配置直後の検証に失敗した場合は、設定と成果物を一緒に復元します。自動復元に失敗した場合は、配備先の親にある管理者専用の `.deploy.*` 内の `recovery.json` と `previous` を保全し、[復元手順](../../crates/installer/README.md) を確認してください。

## 配布物と実装の境界

```text
sousarc-installer/
  sousarc-installer                 Windows は .exe
  payload/
    sousarc-bundle.json             閲覧ツール同梱時は v3、ほかは v2
    usr/bin/                        選んだサーバーと Linux 用の閲覧ツール
    usr/share/sousarc/info/         同梱する各実行物と Web のビルド情報
    usr/share/sousarc/frontend/     Content を含む場合のみ
```

- [xtask のコンパイル処理](../../crates/xtask/src/compile.rs)は対象とプロファイルを受け取り、一時ディレクトリに出力します。実際の配備先は受け取りません。新規展開の TUI はローカルビルド後に配備先を尋ねます。ローカル更新では先に既設の署名、対象、プロファイル、設定を読み、ビルド中の変更を適用前に検査します。
- [一次パッケージング](../../crates/xtask/src/delivery.rs)で索引を作ります。v3 索引を扱えない旧インストーラでは作業を停止し、同じ配布物の検証済みインストーラに切り替えてください。索引には配備種別、サーバーと Web のプロファイル、ファイルごとの SHA-256 が入ります。[アーカイブ作成](../../crates/xtask/src/archive.rs)はこれと実行ファイルを梱包します。配備先の設定・秘密鍵・証明書・DB は含みません。
- [共有 TUI](../../crates/installer/src/menu.rs)と[配備処理](../../crates/installer/src/distribution/mod.rs)は `sousarc-installer` クレートにあります。xtask のローカル実行は圧縮を省き、同じ[索引検査と取込](../../crates/installer/src/distribution/bundle.rs)を通します。取込時は指定対象以外も含めて内容を照合し、署名・適用するのは選択対象だけです。信頼した索引の値を指定しなければ、照合だけで配布元は確認できません。
- `cargo xtask deploy` と `cargo xtask update` にも `--from DIR [--sha256 HEX]` を渡せます。従来の `prepare` の v1 索引は Linux のシステム用として受け付け、対象の完全一致を要求します。[配置とビルド情報](deployment-layout.md)・[統合試験](verification.md#installer)・[Orca の分担](orca.md#installer)
