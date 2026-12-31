# sousarc-logs

Linux の対話端末で、管理者が閲覧用に公開した SousARC JSONL v1 を読みます。閲覧用ディレクトリの検索権限と、許可ファイル・公開済みログの読取権限が必要です。配備と公開については [管理者向けの手順](../../doc/implement/logging.md#view) を参照してください。

## 起動

~~~sh
sousarc-logs --root /absolute/view
sousarc-logs --root /absolute/view --role content --file application.log --no-color
sousarc-logs --help
sousarc-logs --version
~~~

- 必須の `--root` は閲覧用ルートの絶対パスです。環境変数から補完しません。
- `--role` は `authority` または `content`、`--file` は次表の固定名です。両方とも初期選択を絞ります。省略時は許可された全対象を開きます。以後の選択も同じ許可の範囲内です。
- `--no-color`、`NO_COLOR` の設定、単色端末では重大度を文字で示します。色付きでは ERROR は赤、WARN は黄、INFO は緑、DEBUG はシアン、TRACE はマゼンタです。

| 役割 | 固定名 |
| --- | --- |
| 共通 | application.log、db.log、error.log、user_important_ops.log、user_security_ops.log |
| Authority | conn_content.log |
| Content | conn_authority.log |

正常終了、ヘルプ、版表示は終了値 0 です。引数の誤りは 2 です。標準入力か標準出力が非 TTY、`TERM=dumb`、許可の拒否・失効、端末障害、内部障害は 1 です。Ctrl+C、SIGINT、SIGTERM、SIGHUP は終了要求として処理します。引数、パス、入力文字列、下位エラーは診断に含めません。

## 閲覧用ルート

次は Content の15分間の記録を、調査対象期間の終了から30分後まで公開する例です。実際に許可した時刻とファイルだけを指定してください。時刻は UTC のミリ秒表記で、期間は開始以上・終了未満です。`revision` は正の整数とし、`end` は `expires` 以下にします。

~~~json
{
  "version": 1,
  "revision": 1,
  "expires": "2027-01-01T03:45:00.000Z",
  "start": "2027-01-01T03:00:00.000Z",
  "end": "2027-01-01T03:15:00.000Z",
  "audit": false,
  "inputs": [
    {"service": "content", "files": ["application.log", "conn_authority.log", "error.log"]}
  ],
  "fields": "all"
}
~~~

管理者は `grant.json` をルート直下に置きます。公開済みの行は `var/log/sousarc/<role>/` 以下に置きます。ルートと各中間ディレクトリは同一所有者の 0700 または 0750、許可ファイルとログは同一所有者の通常ファイルでリンク数1、0400 または 0440 とします。第3者に権限を付けず、閲覧者のグループには読取・検索だけを許します。

[受け渡しプロセス](../logging/src/writer/transfer.rs#L199) が原本を照合し、許可された期間・項目に絞って公開します。本人照合用の仮名と鍵世代は除去します。操作ログと Authority の `error.log` は監査許可が必要です。`fields` は `all` または [許可項目名](../log-reader/src/search.rs) の配列です。許可の差し替えは同じ版でも現在の閲覧を終了させます。再開には新しい起動が必要です。

[公開情報](../logging/src/writer/transfer/README.md#公開の有効期限と更新)がある場合は、静止・休止中も公開期限と実体を確認します。期限到達や撤去時は一覧・詳細・経過を画面から外し、残っている公開分で表示を更新します。再公開までの間は「未作成」と表示できます。追記だけなら静止・休止中の表示範囲を維持し、追従時には追加分を読みます。選択と戻り先は現在も閲覧できる ID に限ります。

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

検索は全項目または1項目を対象に、部分一致、前方一致、完全一致、正規表現、全体正規表現を選べます。同じ欄の複数選択は OR、異なる欄は AND です。未選択なら許可範囲全体を対象にします。検索語と期間は伏字で表示します。文字入力は1行 256 バイト以内で、期間は `YYYY-MM-DDTHH:mm:ss.sssZ` の両端を入力します。期間の両欄を空にすると許可期間を使います。式の検証に失敗すると直前の結果と選択を保持します。

一覧は時刻降順です。見出しの行数は現在の検索結果に対応する原本・要約・再配送の合計、件数は重複をまとめたイベント数です。走査した有効行数が異なる場合は両方を表示します。狭幅では時刻・重大度・コードを優先し、詳細で全項目を確認できます。画面の最大範囲は 240 列 × 100 行です。

## 接続と試験

公開入口は [CLI](src/cli.rs) です。`Permission::open` で開き、`current()` を入力・描画・結果採用・検索の直前と休止中も確認します。確認不能なら端末を復元し、スレッド・保留結果・履歴を破棄して終了します。[読取スレッド](src/worker.rs) は `Reader::open(move || permit.current(), query, mode)` で開き、`scan`、`poll`、`resume`、`references`、`visit`、`back`、`trace` を使います。追従の間隔は 500 ms、通知キューは最大8件です。検索世代が異なる結果は捨てます。端末出力・復元、固定診断とパニック通知は [terminal.rs](src/terminal.rs) に集約しています。

~~~sh
cargo test --locked -p sousarc-logs
~~~

[画面試験](src/tests.rs) は Ratatui の TestBackend で検査します。[CLI と PTY](tests/pty.rs) は実行ファイルを起動します。Linux の PTY 試験は Python 3.9 以降の標準ライブラリを使い、`python3` を PATH から起動します。画面内容・標準エラーの原文は試験結果に転記しません。
