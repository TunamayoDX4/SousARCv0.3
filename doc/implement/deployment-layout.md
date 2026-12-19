# SousARC の配備ルートと更新単位

配備先は一つのルートと、そこに含まれるサービス種別の組で識別する。開発用は既定で worktree の `.sousarc/dev`。専用の本番用ディレクトリと OS の `/` を同じ配置規則で扱う。後者に書き込むのは、準備済み成果物を適用する管理者だけとする。

## 共有契約

- 配置の正本は [sousarc-layout](../../crates/layout/src/paths.rs) の `Paths::for_role`。JSON のパスは指定ルート内の論理絶対パスで、ホスト上のパスを組み立てるのは `Layout`。不明な版・役割の取り違え・配置パスの上書きは拒否する。
- Cargo パッケージ名は `sousarc-authority` と `sousarc-content`。ターゲット名は末尾に `-server` を付ける。各バイナリは該当する `SOUSARC_BUILD_INFO_AUTHORITY` または `SOUSARC_BUILD_INFO_CONTENT` をコンパイル時の `option_env!` から直接取り込む。値は配置する UTF-8 JSON とバイト単位で同一。通常の Cargo テストを可能にするため、値のないバイナリもコンパイルはできるが配備用として起動しない。
- 起動時の優先順は `--sousarc-root-dir`、`SOUSARC_ROOT_DIR`、`/`。管理操作も同じ規則に従う。`--build-info` は配置や実行時設定がなくても埋め込み情報を出力する。旧 `--config` は廃止。
- `usr/share/sousarc/info/build-info-<role>.json` はサーバーに対する情報。`build-info-web.json` は Content のフロントエンドの情報で、component は content、build.target は web。開発時の Web 単独更新でサーバーの情報を書き換えない。
- `usr/share/sousarc/info/manifest-<role>.json` に実行ファイルとその JSON、Content ではフロントエンド一式と Web の JSON も含める。一覧に対する署名は `.json.sig`。未知のファイルを含むフロントエンド、リンク、余分な特殊ファイルは拒否する。開発中は Content のサーバー組と Web 組の片方だけでも構築可能とし、起動と完全検査は両方を要求する。
- 共通鍵は `usr/share/sousarc/keys/{private/signature-priv.pem,public/signature.pem}`。同ディレクトリ直下の `authority` と `content` にそれぞれ `private/as_product-priv.pem`・`public/as_product.pem` と `private/cs_product-priv.pem`・`public/cs_product.pem` を置く。公開鍵と役割の組に共通鍵で署名し、公開鍵の隣の `.pem.sig` に格納する。初版は Ed25519。信頼の起点は管理者が保護する配備先の共通公開鍵。配布元そのものの身元を証明する仕組みではない。
- 既存鍵は再利用する。鍵の欠損や不一致、旧形式のディレクトリへの誤更新は変更前に失敗させる。初期設定、鍵、DB、原本、運用者の辞書・共通アセット、ログとキャッシュは更新で置換しない。

## データと設定の分担

各役割の `etc/sousarc/<role>/<role>-server.toml` に動作設定を置く。Fjall の `storage.path`、`content.handle_store`、`content.ui_dir` は省略し、明示された場合は旧構成として修正方法を案内する。PostgreSQL は `storage.url_env` を維持する。ローカル画像は `var/lib/sousarc/authority/images` を基準とし、組み込み local の root は省略する。別の保存先を併用する場合にも S3 の設定を維持する。

TLS は各 TOML に対して相対指定する。既定は `tls/` 配下で、Authority は authority.pem・authority.key・client-ca.pem、Content は web.pem・web.key・authority-ca.pem・client.pem・client.key と開発用の public-ca.pem を使う。相互接続可能な開発用証明書を初回に一組だけ生成する。本番の証明書は管理者が用意する。辞書を使う場合は `search_dictionary` に `usr/share/sousarc/dictionaries` 内の版別ディレクトリ名を指定する。

実行ユーザー用の `var/lib/sousarc/<role>` に db と connect-keys/{private,public} を作成する。Authority の画像原本もこの領域に保存する。配信用ハンドルの DB は Content の db を直接使用する。ログ・キャッシュ用ディレクトリを作成し、既存の標準エラー出力、journald、メモリキャッシュを維持する。

## 権限と適用

通常のディレクトリと実行ファイルは 0755、通常ファイルは 0644、秘密鍵ディレクトリは 0500、署名秘密鍵は 0400 とする。設定のディレクトリは 0750、設定ファイルは 0640。実行時領域は 0700、内部の通常ファイルは 0600 とする。OS 直下では配布物を root が所有し、設定は root と対象サービスのグループ、実行時領域は対象サービスのユーザーとグループが所有する。専用ルートは実行ユーザーの所有とする。

管理パスは固定の項目に限定し、既存の共有ディレクトリの権限を変更しない。準備物から指定された任意の配置パスやコマンドは受け付けない。更新時は変更単位を配置先と同じファイルシステム内で退避し、配置または検証に失敗した場合は逆順に復元する。

## コマンドと選択単位

| cargo xtask の引数 | 対象 |
| --- | --- |
| `build [all\|authority\|content\|servers\|web] [--dest DIR] [--release]` | 既定は開発用の両サービスと Web。content は Web を含み、servers は両サーバーのみ。 |
| `deploy [all\|authority\|content] --dest DIR [--release]` | 本番用の新規配置。別サービスを後から追加できる。 |
| `update [all\|authority\|content] --dest DIR [--release]` | 既定は配置済みサービスとそのプロファイルを引き継ぐ。稼働中サービスは再起動しない。 |
| `prepare [all\|authority\|content] --out DIR [--release]` | 一般ユーザーが OS 直下への配置に使う成果物を準備する。 |
| `deploy` または `update` に `--dest / --from DIR [--sha256 HEX]` | 信頼できるビルド済み xtask で管理者が適用する。Cargo や npm は起動しない。対象とプロファイルは準備物で決まる。 |
| `verify --dest DIR` | 配備された全サービスの鍵、署名、配置、権限を検証する。 |

Linux の `preview` は `SOUSARC_ROOT_DIR` または開発用の既定ルートを使う。PostgreSQL 用の環境ファイルは `etc/sousarc/authority/database.env`。両サービスを更新するときは旧成果物を退避し、停止と差し替えの後で起動・HTTPS 応答確認を行う。失敗時には成果物を復元し、元の起動状態に戻す。
