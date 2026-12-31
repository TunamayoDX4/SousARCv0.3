# sousarc-logs

Linux の対話端末で、配備ルートにある SousARC JSONL v1 の原本を読みます。配備・運用者と権限のある UNIX ユーザー本人、またはその権限で動く管理アプリケーション向けです。原本は機密情報です。配置ユーザーの許可なく持ち出さず、エンドユーザーや外部の第三者に提供しないでください。[管理者向けの運用手順](../../doc/implement/logging.md#view)

## 起動

~~~sh
sousarc-logs --root /
sousarc-logs --root /srv/sousarc --role content --file application.log --no-color
./usr/bin/sousarc-logs --root . --role authority --file user_security_ops.log
.sousarc/dev/usr/bin/sousarc-logs --root .sousarc/dev
sousarc-logs --help
sousarc-logs --version
~~~

- `--root` は必須です。配備ルートを相対パスか絶対パスで指定します。`.` と `/` を使えます。空文字、`..`、リンクを経由する経路は拒否します。環境変数から補完しません。
- `--role` は `authority` または `content`、`--file` は次表の固定名です。両方とも初期選択を絞ります。省略時は読める全対象を開きます。追加の位置引数、抽出、非対話出力はありません。
- `--no-color`、`NO_COLOR` の設定、単色端末では重大度を文字で示します。色付きでは ERROR は赤、WARN は黄、INFO は緑、DEBUG はシアン、TRACE はマゼンタです。

| 役割 | 固定名 |
| --- | --- |
| 共通 | application.log、db.log、error.log、user_important_ops.log、user_security_ops.log |
| Authority | conn_content.log |
| Content | conn_authority.log |

正常終了、ヘルプ、版表示は終了値 0 です。引数の誤りは 2 です。有効な配備がない、選択した対象がすべて拒否された、標準入力か標準出力が非 TTY、`TERM=dumb`、端末障害、内部障害は 1 です。Ctrl+C、SIGINT、SIGTERM、SIGHUP は終了要求として処理します。引数、パス、入力文字列、下位エラーは診断に含めません。

## 読取対象と権限

`ROOT/var/log/sousarc/authority/` と `ROOT/var/log/sousarc/content/` にある固定名と正規の保存世代を読みます。各役割の所有 UID は個別に検査します。片側だけの配備も、片側しか読めない両役割の配備も扱えます。選択に読める対象が残れば閲覧を続けます。サーバーの起動、設定、署名検査、DB、秘密鍵、`log-state` は不要です。

経路の検索権とログの読取権が必要です。既定は役割ディレクトリ 0700、原本 0600 です。[管理者が委任](../../doc/implement/logging.md#delegation) した役割ではディレクトリ 2750 と専用の非ゼロ GID、原本は同じ GID の 0640 を使います。既存の 0600 も許容します。リンク、特殊ファイル、複数ハードリンク、拡張アクセス ACL とディレクトリのデフォルト ACL は拒否します。

Authority の監査原本を OS から読める人には `actor_hash` と `key_id` も見えます。Reader と TUI は両項目を検索・表示から除外します。検索条件は画面での絞り込みです。[本人照会と鍵操作](../../doc/implement/logging.md#lookup) には独立した承認が必要です。

## 調査範囲

初回は「直近」です。対象ごとに走査枠を分けて末尾を優先し、必要に応じて新しい保存世代から遡ります。検索画面で「直近」と「全世代」を切り替えます。期間を指定すると全世代が対象です。1回の走査は最大 256 MiB または20万行、保持は4,096イベントまたは64 MiB です。

未作成、読取不能、空、破損を区別します。未走査の範囲を `i` で確認し、中断や上限で止まったときは `n` で続行できます。行番号を確認できない位置はバイト位置で示します。末尾からの追従は既読分を再度取り込まず、未作成の固定名も作成を待てます。表示中や休止中も権限に変更があれば旧結果、通知、履歴を再利用しません。

## 操作

| キー | 操作 |
| --- | --- |
| / | 検索条件を編集。↑↓ または Tab で移動、←→ で選択。Space で複数選択、Delete でその選択を解除。Enter で適用、Esc で取消 |
| ↑↓、PageUp、PageDown、Home、End | 一覧の選択と詳細・経過・走査範囲のスクロール |
| Enter | 詳細を開く。詳細では ←→ で参照を選び、Enter で移動 |
| t | 同一 trace の経過を UTC 昇順で表示。親の記録がなければ明示 |
| i | ファイルの状態、世代、走査済み範囲、保留、再開位置、異常の位置と固定理由を表示 |
| f | 追従を開始。続けて押すと休止・再開 |
| Esc | 読込の中断、参照元や前画面への復帰 |
| n | 中断や上限で停止した走査を続行 |
| ? | 一覧で操作説明を表示 |
| q、Ctrl+C | 終了。検索の文字入力中は q と f を文字として扱う |

検索は全項目または1項目を対象に、部分一致、前方一致、完全一致、正規表現、全体正規表現を選べます。同じ欄の複数選択は OR、異なる欄は AND です。未選択なら読める対象全体を検索します。検索語と期間は伏字で表示します。文字入力は1行 256 バイト以内で、期間は `YYYY-MM-DDTHH:mm:ss.sssZ` の両端を入力します。期間の両欄を空にすると期間で絞り込まず、選択した走査範囲を使います。式の検証に失敗すると直前の結果と選択を保持します。

読み取った範囲で、仮名の除去前に同じ `log_event_id` の原本・要約・再配送の矛盾を検出します。一覧は時刻降順です。見出しの行数は現在の検索結果に対応する原本・要約・再配送の合計、件数は重複をまとめたイベント数です。走査した有効行数が異なる場合は両方を表示します。狭幅では時刻・重大度・コードを優先し、詳細で表示対象の全項目を確認できます。画面の最大範囲は 240 列 × 100 行です。

## 接続と試験

[CLI](src/cli.rs) は `--root` と初期選択を受け取ります。`Deployment::open(root)` で配備を検出し、[読取スレッド](src/worker.rs) で `Reader::open(deployment, query, mode)` を開始します。検索世代が異なる結果は破棄します。端末出力・復元、固定診断とパニック通知は [terminal.rs](src/terminal.rs) に集約しています。

~~~sh
cargo test --locked -p sousarc-logs
~~~

[画面試験](src/tests.rs) は Ratatui の TestBackend で検査します。[CLI と PTY](tests/pty.rs) は実行ファイルを起動します。Linux の PTY 試験は Python 3.9 以降の標準ライブラリを使い、`python3` を PATH から起動します。画面内容・標準エラーの原文は試験結果に転記しません。
