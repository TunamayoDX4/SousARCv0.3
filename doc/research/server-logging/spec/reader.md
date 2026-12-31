# 第5〜6フェーズ　JSONL の読込・検索とログ閲覧 TUI

> ここでのファイル・期間・項目ごとの閲覧許可と複写は旧案です。現在の読取は役割単位で、仮名と鍵世代の除外は Reader の検索・表示に適用します。期間は検索条件です。初回は「直近」で、全世代検索もできます。 現行の [直接閲覧の仕様](../../../implement/logging-direct.md) と [運用手順](../../../implement/logging.md#view) を参照してください。

調査基点は `3baee6554166d22441185fd2cb6553bdfbcf121c`。第5〜6フェーズの調査から、読込ライブラリ `sousarc-log-reader` と独立バイナリ `sousarc-logs` を分ける。仕様案と受入試験は未実装。[出力契約](contract.md)、[Schema](schema.md)、[照会権限](audit.md)、[実装順](work.md)を参照する。

## 現行の確認

- [ワークスペース](../../../../Cargo.toml#L1)に両クレートはない。[配備ルート](../../../../crates/layout/src/paths.rs#L66)の `var/log/sousarc/<role>/` は[新規配備時に作成](../../../../crates/installer/src/distribution/plan.rs#L421)し、[起動時に存在を検査](../../../../crates/layout/src/runtime.rs#L160)する。[標準エラーと journald](../../../implement/deployment-layout.md#データと設定の分担) が現行の確認先。
- [Unix の権限規則](../../../../crates/installer/src/permissions.rs#L283)は実行時ディレクトリ 0700、内部ファイル 0600。[/ への配備](../../../../crates/installer/src/permissions/unix.rs#L44)は役割別のアカウント、専用ルートは両役割とも配備者の UID/GID を使う。[サーバーの起動処理](../../../../crates/layout/src/runtime.rs#L49)は設定・鍵・DB にも依存する。
- [インストーラ](../../../../crates/installer/src/tui.rs#L31)は端末を確認し、[描画と入力](../../../../crates/installer/src/tui.rs#L105)、[終了時の復元](../../../../crates/installer/src/tui.rs#L142)を実装済み。[操作ログ表示](../../../../crates/installer/src/tui.rs#L177)は文字列を出力する。[起動診断](../../../../crates/startup/src/lib.rs#L100)は工程・原因・修正を分けて表示する。
- Graphify 0.9.61 のグラフ生成時点（`3645af5c27c3b918ceece49851a955d298bd130c`）から基点まで、対象コードの差分は0件。`graphify explain` で `stage_installation()` → `initial_files()`（EXTRACTED）と `build_installer()` → `run_artifacts()`（INFERRED）を確認し、[配備処理](../../../../crates/installer/src/distribution/plan.rs#L262)と[ビルド処理](../../../../crates/xtask/src/compile/standalone.rs#L111)で照合した。新規クレートは該当ノードがなく、依存宣言を直接確認した。

## 第5フェーズの仕様案　読込元と権限

最初の対象は Linux 上の通常ファイル。役割ごとに下表の **6 種類**を選べる。稼働中は固定名とし、世代ファイルも元の種類に属する。[既存の追加案](../files.md#保存先と記録する内容)にある HTTP と公開側接続の記録は `application.log` に含める。

| 役割 | 運用の3種類 | 操作の2種類 | 6番目の `error.log` に抜粋する `ERROR` |
| --- | --- | --- | --- |
| Authority | `application.log`、`db.log`、`conn_content.log` | `user_important_ops.log`、`user_security_ops.log` | 元の5種類すべて |
| Content | `application.log`、`db.log`、`conn_authority.log` | `user_important_ops.log`、`user_security_ops.log` | 運用の3種類だけ |

1. `sousarc-logs` が明示した配備ルートと役割から [`Layout::log()`](../../../../crates/layout/src/paths.rs#L120) を求める。別ホストはあらかじめ許可されたログだけを同じ配置で取り込んだ読み取り専用のルートを指定する。単一ファイル、役割内の複数、両役割を選択できる。管理者が同一配備に属すると確認した入力元だけをまとめる。画面では安全な入力元名で区別する。
2. 管理者が許可した入力元・役割・種類・期間・項目のうち、OS でも読める範囲だけを使う。一般の運用担当と監査担当を分ける。Authority の `error.log` は監査由来の行を含むため、初期案ではファイル全体を監査権限の対象とする。運用担当は元の3種類で `ERROR` を検索する。両役割の操作ログも別途許可を要する。
3. 運用・監査閲覧には、[権限ごとの受渡し](runtime.md)で期間・項目も制限した読取用ディレクトリを用意する。画面上の非表示だけでは OS から原本が読めてしまう。実ファイルの追従はログだけを読める環境に限る。サービス UID や root での閲覧は要求しない。Reader の依存は共通スキーマと復号・検索処理に限定し、鍵・DB・サーバー設定を渡さない。
4. [既存の安全な取込](../../../../crates/installer/src/distribution/bundle.rs#L427)に沿い、信頼済みの起点から各要素をディレクトリ FD 基準で `openat` する。`..`、リンク、任意のファイル名を拒否し、`O_RDONLY | O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK` と中間の `O_DIRECTORY` を指定する。[開いた FD の検査](../../../../crates/installer/src/permissions/unix.rs#L161)で通常ファイル、リンク数1、許可した所有者を確認する。再オープン時も同じ検査を行う。
5. Reader は読取ハンドル、入力元・世代、許可範囲、検索条件を受け取り、型付きの結果、進捗、診断、再開位置を返す。開く前に入力元・種類の許可を確認し、検証後に期間と項目を絞る。範囲外を検索、集計、索引、参照に含めない。開始・再開・ページ表示・参照移動時と追従更新ごとに許可の版と期限を再確認する。許可変更・確認不能時は中断し、結果・索引・参照履歴を破棄する。

許可された入力の「未作成」「読取不能」「空」「破損あり」と、全件を検査した「該当0件」を区別する。許可外の存在・件数・参照先は明かさない。権限を確認できないときは処理を止める。

## 第5フェーズの仕様案　行の検証と追従

- **行境界**　8 KiB のバッファで `fill_buf` と `consume` を使い、LF までのバイト数を数える。UTF-8 の JSON オブジェクト1件と LF の合計が **16 KiB（16,384 バイト）以下**。LF より前に16,384バイトに達したら追加確保を止め、次の LF まで読み捨てて超過1件とする。分割された UTF-8 は行が揃ってから検証する。
- **復号**　BOM、CR（CRLF を含む）、不正 UTF-8 を拒否し、先頭の非空白文字 `{` を確認して、`schema_version` ごとの専用型へ `serde_json::from_slice` で復号する。`service`・`category` とファイルの組、必須項目、重複キー、型、ID、`refs` 最大8件を検証する。任意項目も明示的な `null` を受け付けず、`refs` 以外の配列、配列の入れ子も拒否する。欠落と null を区別する Visitor を使い、`Option` の既定動作に任せない。`error.log` は表の対象に該当する `ERROR` の `projection=error`、他のファイルは `projection=full` のみ受け付ける。
- **時刻と版**　時刻は UTC の RFC3339 ミリ秒表記 `YYYY-MM-DDTHH:mm:ss.sssZ` の24バイトと暦を検査し、UTC のミリ秒に変換する。対応する旧版は変換表で読み、未対応版は件数と位置だけを示す。未知の診断コードは不正行とし、入力値を再掲しない。登録済みで説明だけが欠ける開発版では「説明未登録」とする。
- **破損**　空行、不正 UTF-8、壊れた JSON、余分な値、未知項目、型違反を行単位で隔離する。入力元・種類・世代・行番号・先頭バイト位置・固定の理由をメモリに保持して次へ進む。パーサーのエラー文や生の行は出力しない。静止した入力の LF なし末尾は「未完」、追従中は保留とする。
- **追従**　通常は開始時のファイル長までを検索する。`f` で追従を切り替え、500 ms ごとに FD の位置と固定名の `dev/inode`、長さを再確認する。保留中の行は同一世代の追記で LF が届いたときだけ採用する。一時停止中は選択位置を維持し、再開時は読取位置と保留分を引き継ぐ。
- **切替**　[改名規則](runtime.md)に従い、`<分類>.YYYYMMDD.NNNNNN.log` と新しい固定名を照合する。旧 FD の末尾まで読み、未完行を確定する。切替中に新固定名が未作成なら待つ。連続で切り替わった場合は旧実体と新固定名の間にある全世代を管理上の作成順に照合して順読し、新固定名の先頭へ移る。日をまたぐ場合や時刻逆行時にはファイル名の辞書順だけに依存しない。日付付きの保存分は writer と合意した名前規則だけを探索し、同じ実体は一度読む。縮小、世代の飛び、読取不能は「欠落の可能性」を示して再走査する。短時間の切詰めと再伸長の検出には世代識別が必要。

## 第5フェーズの仕様案　検索と関連付け

**検索単位は権限内の論理イベント1件。** 配備管理側は閲覧用の抽出より先に、同一 ID の原本同士を仮名・鍵世代・参照を含む全項目で検査する。要約も原本の許可項目から作った期待値と照合する。矛盾があればその ID を隔離し、マスクして同じに見せない。片方が期限切れ・欠落の場合は照合未完として、存在する正当な行だけを扱う。Reader 自身は選択・許可したファイルの範囲内で同じ検証を行い、表示可能な項目へ絞ってから重複をまとめる。同じ配備の `log_event_id` で元行・抜粋・再配送を1件に集約する。元行を優先し、許可された記録先と複写数を表示する。抜粋だけならその項目で検索できる。元の分類は `category`、実際の記録先は別に保持する。同じ ID で共通項目が矛盾したら衝突として隔離し、その ID の参照を停止する。

| 条件 | 判定 |
| --- | --- |
| 範囲 | 入力元、役割、ファイル、UTC 期間 `[開始, 終了)`、重大度、種類、コード、`outcome` を AND で結ぶ。同じ条件内の複数選択は OR。結果は `success`、`denied`、`failure`、`unknown` を保持し、HTTP 状態から推定しない。 |
| 全項目・個別項目 | 表示を許可したスカラー値を1つずつ照合する。全項目はどれか1値、個別は指定欄の値が一致すれば採用する。`refs` は各要素の `relation` と `log_event_id` を個別に扱う。欠損は不一致。数値は10進表記、時刻は保存時の UTC 表記を使う。 |
| 4方式 | 前方 `starts_with`、部分 `contains`、完全 `==`、正規表現 `is_match`。既定は大文字・小文字を区別し、正規化は行わない。正規表現は値の一部でも一致し、全体指定は `\A(?:…)\z`。空欄は条件解除。不正な式は前回の結果を維持し、固定の理由を示す。 |
| 経過 | `trace_id` 完全一致で要求・ジョブを集め、同じ trace の `span_id` と `parent_span_id` から親子を描く。親 ID のない区間は根とし、指定された親が見つからなければ「親の記録なし」。`connection_id` は発行元の接続を調べる補助とする。複数の要求が同じ接続を共有できる。時刻だけで因果を結ばない。 |
| 参照 | `caused_by`、`retry_of`、`recovery_of`、`related_to` の向きを表示し、`log_event_id` で移動する。逆引きは読込済みの許可範囲内に限る。訪問済み ID で循環を止め、欠落・期限切れ・権限外は「閲覧範囲に参照先なし」とする。 |

**初期上限案**　同時に開くファイルは64本まで。1回の走査は256 MiB または20万行、保持は4,096イベントまたは64 MiB（索引・参照・表示用の複製を含む）まで。先に達した上限で止め、走査範囲・件数・未検査の有無と再開位置を示す。集計と重複排除は表示中の範囲に限る。追従時は古い範囲を順に外し、選択が外れたら通知する。参照は深さ8・合計256件まで。

検索語は UTF-8 で256バイトまで。正規表現は検索ごとに1回だけコンパイルし、`nest_limit(32)`、`size_limit(1 << 20)`、`dfa_size_limit(1 << 20)` を指定する。後二者は各1 MiB の目安であり、実際のメモリ使用量を別に測る。

## 第6フェーズの仕様案　端末操作

起動例は `sousarc-logs --root /srv/sousarc --role content --file application.log`。役割とファイルは列挙値で選ぶ。複数の入力元は画面で許可済みのルート・役割の組から選ぶ。検索語は画面で入力し、メモリにだけ保持する。

| 操作 | 表示と動作 |
| --- | --- |
| 対象選択・`/` | 許可されたファイル、期間、検索項目、方式を選び、Enter で検索。上部に範囲、追従状態、進捗、破損件数、打切りを表示する。 |
| ↑↓・PageUp・PageDown | 一覧は UTC 時刻の降順。同時刻は役割・`log_event_id` 順に固定し、追記・再描画では ID で選択を維持する。時刻、役割、記録先、重大度、イベント、結果、コードを示す。 |
| Enter・`t`・戻る | 詳細は発生時刻と UTC、工程、操作、結果、所要時間、関連 ID、コード表の原因・対処を示す。`t` で同じ trace の経過を開く。参照移動後は元の行へ戻れる。 |
| `f`・Esc・`q`・Ctrl+C | 追従の切替、検索の中断または前画面へ戻る、終了。読込を別スレッドで行い、検索ごとに世代番号を付け、通知は最大8件のキューで渡す。各バッファ・行・参照の間で中断を確認し、旧検索の遅延結果は捨てる。 |

重大度は常に文字で示し、色は **ERROR 赤、WARN 黄、INFO 緑、DEBUG シアン、TRACE マゼンタ**。単色端末、`NO_COLOR`、`--no-color` では文字と選択記号を維持する。狭い画面は時刻・重大度・コードを優先し、詳細を縦にスクロールする。最大描画範囲は240列×100行とする。リサイズで列幅と選択位置を再計算する。

[検査例 A](fixtures.md) を開く場合、Content の `application.log` と `conn_authority.log` の両方を選択する。アプリの行で応答の `trace_id` を探し、`caused_by` で `conn_authority.log` の `TLS_SERVER_NAME_MISMATCH` を開く。「証明書の対象名が一致しない」「`content.authority_url` のホスト名または IP と証明書の SAN を照合」と表示する。さらに `error.log` を選んでも要約を含む4行は2件にまとまる。`application.log` 単独の選択では1件で、参照先は「閲覧範囲に参照先なし」。自動的に選択範囲や権限を広げない。

**出力制約**　writer は `LogWrapper` の専用型と `#[instrument(skip_all)]` を使う。Reader は許可項目だけを型付きで受け、復号後の CR/LF、ESC、C0/C1、双方向制御文字を拒否または可視化する。生の利用者情報、認証情報、本文、DB の内容・接続情報、エラー原文を画面、診断、標準出力・標準エラー、パニック通知に渡さない。`User.key` 由来の `actor_hash` と `key_id` は Authority の本人照合サービス内だけで扱い、TUI での検索・表示・抜粋に含めない。対象者の UUID や ID は [Authority の独立した照会経路](audit.md)でのみ受け付ける。パスや検索語をエラー文へ埋め込まず、失敗理由は固定文から選ぶ。

**端末の復元**　標準入出力が TTY で `TERM=dumb` 以外の場合に起動する。同一スレッドで `poll` と `read` を使い、50 ms ごとに終了要求と進捗を確認する。入力は1行に制限し、貼付は受信した文字列全体を検証してから反映する。開始前に復元ガードを設置し、正常終了、初期化・描画・入力失敗、パニック、SIGINT・SIGTERM・SIGHUP で貼付モード、カーソル、代替画面、raw mode を復元する。シグナル処理は終了フラグだけを立てる。非 TTY では固定の診断で終了する。

### 画面例　同じ要求から原因を開く

[検査例 A](fixtures.md) の3ファイルを選んだ単色表示。時刻降順の一覧から 502 を開き、参照を選択して証明書の詳細へ移動した状態を示す。時刻・コードは辞書で説明し、外部から渡されたメッセージや実ホスト名は使わない。

```text
SousARC Logs   Content   2026-12-30 UTC    追従 OFF    完了 4行 / 2件    破損 0
ファイル  application.log   conn_authority.log   error.log
絞り込み  trace_id   完全一致   aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa

  10:00:00.014  ERROR  application     http.response     HTTP_5XX
> 10:00:00.007  ERROR  conn_authority  upstream.request  TLS_SERVER_NAME_MISMATCH

詳細   2026-12-30 10:00:00.007 UTC     failure    3 ms    server_certificate
原因   証明書の対象名が一致しない
対処   content.authority_url のホスト名または IP と証明書の SAN を照合
参照   http.response の原因  ←  caused_by    原本1 / 要約1

/ 検索    Enter 詳細・参照へ移動    t 経過    f 追従    Esc 戻る    q 終了
```

キーの優先順位は検索入力中、参照選択中、一覧の順。入力中の `q` と `f` は文字として扱い、Enter で適用、Esc で編集を捨てる。参照先に移動する前の選択、絞り込み、位置を履歴に保持し、戻るときも権限を再確認する。閲覧できるデータが空なら「該当0件」、一部だけ走査済みなら「未検査あり」と表示し、同じ結果に見せない。

## クレート比較と採用根拠

[Cargo.lock](../../../../Cargo.lock#L1) と `cargo tree --locked --offline --workspace --format '{p} [{f}]'` で基点の版とワークスペース全体の有効機能を確認した。新規クレートでは必要な feature を直接指定する。Context7 の `resolve-library-id` → `query-docs` と、以下の固定版の公式資料・ソースを照合した。`serde-jsonlines` は Context7 に該当 ID がなく、公式ソースを確認した。

| 候補 | 基点の版と feature | 採用案と根拠 |
| --- | --- | --- |
| Ratatui / Crossterm | [installer](../../../../crates/installer/Cargo.toml#L17) は Ratatui 0.30.2、既定無効・`crossterm_0_29`。間接依存の Crossterm 0.29.0 は既定の `events`、`bracketed-paste` 等が有効。 | 同じ構成で [`TableState`](https://docs.rs/ratatui/0.30.2/ratatui/widgets/struct.TableState.html) に選択とスクロールを任せる。Crossterm 単独では一覧の位置管理も自前になる。[イベント](https://docs.rs/crossterm/0.29.0/crossterm/event/index.html)・[端末](https://docs.rs/crossterm/0.29.0/crossterm/terminal/index.html)・[Ratatui の feature](https://docs.rs/crate/ratatui/0.30.2/features)・[Crossterm の feature](https://docs.rs/crate/crossterm/0.29.0/features) |
| tui-input / clap / signal-hook | [入力](../../../../crates/installer/Cargo.toml#L25)は 0.15.5、既定無効。[clap](../../../../Cargo.toml#L24) 4.6.10 は `derive,env`。signal-hook 0.3.18 は間接依存の既定機能。 | [既存のキー処理](../../../../crates/installer/src/tui.rs#L279)に倣い [`Input`](https://docs.rs/tui-input/0.15.5/tui_input/struct.Input.html) に検証済みの操作だけを渡す。[clap](https://docs.rs/clap/4.6.10/clap/_derive/index.html) は `derive` で明示指定、[signal-hook](https://docs.rs/signal-hook/0.3.18/signal_hook/flag/fn.register.html) は既定無効で終了フラグに使う。 |
| 標準ライブラリ / Serde / serde_json | [共通依存](../../../../Cargo.toml#L14)は Serde 1.0.229 の `derive` と serde_json 1.0.154 の既定機能。全体では `raw_value` も有効。 | [`BufRead`](https://doc.rust-lang.org/std/io/trait.BufRead.html#tymethod.fill_buf) で区切り、[`from_slice`](https://docs.rs/serde_json/1.0.154/src/serde_json/de.rs.html#2507-2518) で末尾まで検査する。[構造体の復号](https://github.com/serde-rs/serde/blob/v1.0.229/serde_derive/src/de/struct_.rs)で重複を拒否し、`deny_unknown_fields` で未知項目を拒否する。`unbounded_depth` は使わない。 |
| serde-jsonlines / simd-json | ともに未導入。比較対象は [0.7.0](https://docs.rs/crate/serde-jsonlines/0.7.0/features)（既定機能なし、任意の `async`）と [0.19.0](https://docs.rs/crate/simd-json/0.19.0/features)（既定の `serde_impl` 等）。 | [`JsonLinesReader::read`](https://docs.rs/serde-jsonlines/0.7.0/src/serde_jsonlines/lib.rs.html#337-344) は `read_line` 後に復号するので行上限と LF 保留を別途要する。[simd-json](https://docs.rs/simd-json/0.19.0/simd_json/serde/fn.from_slice.html) は入力を上書きする。初期は既存の serde_json を使い、実測で復号が律速なら再比較する。 |
| regex | [search](../../../../crates/search/Cargo.toml#L10) で 1.13.2、既定の `std,perf,unicode`。 | 同じ版の [`RegexBuilder`](https://docs.rs/regex/1.13.2/regex/struct.RegexBuilder.html) を使う。先読み・後方参照は非対応。[`is_match` の最悪計算量](https://docs.rs/regex/1.13.2/regex/#untrusted-input)は式の大きさと対象長の積に比例するため両方に上限を置く。 |
| time / nix | [xtask](../../../../crates/xtask/Cargo.toml#L17) は time 0.3.55 の `formatting`、全体では `parsing,macros` も有効。[nix](../../../../Cargo.toml#L26) 0.32.0 は `fs,user`。 | time は `parsing` を明示する。[RFC3339 の実装](https://docs.rs/time/0.3.55/src/time/parsing/parsable.rs.html#648-699) は区切り・小数桁・オフセットを広く受け付けるため厳密な書式も確認する。Unix の `fs` で [`openat`](https://github.com/nix-rust/nix/blob/v0.32.0/src/fcntl.rs) と [`fstat`](https://github.com/nix-rust/nix/blob/v0.32.0/src/sys/stat.rs) を使う。 |

## 第6フェーズの仕様案　配布と更新

現行の [`prepare`](../../../../crates/xtask/src/delivery.rs#L33) は索引 v1、[ローカル配備と installer](../../../../crates/xtask/src/delivery.rs#L94) は v2 を作る。[取込](../../../../crates/installer/src/distribution/bundle.rs#L530)は全ファイルの許可パスと SHA-256 を検証し、[署名対象](../../../../crates/layout/src/signature/manifest.rs#L37)は役割ごとのサーバー・ビルド情報と Content 用の Web 一式。[`verify`](../../../../crates/layout/src/signature.rs#L57) は署名済み一覧と再計算した一覧を照合する。

1. [ビルド対象](../../../../crates/installer/src/request.rs#L5)に `logs` を追加し、`cargo xtask build logs` と `all` で `bin/sousarc-logs` を生成する。[既存の独立ビルド](../../../../crates/xtask/src/compile/standalone.rs#L92)に沿って `--locked`、ホスト向け、対象名を指定し、Cargo の実行ファイル報告が1件であることを検査する。[メニュー](../../../../crates/installer/src/menu/choices.rs#L252)とヘルプも更新する。
2. Linux のサーバー同梱物は、役割数やプロファイルによらず Release の閲覧ツールを1本だけ含める。[ステージ作成](../../../../crates/xtask/src/compile.rs#L42)で `usr/bin/sousarc-logs` を生成し、[tar.gz の実行ファイル一覧](../../../../crates/xtask/src/archive.rs#L67)に追加する。Web 単独の開発ビルドは従来の v2 を使う。
3. [索引の版](../../../../crates/installer/src/distribution/bundle.rs#L31)を v3 に進め、v2 の項目に `logs` のプロファイルを加える。実行ファイルと `usr/share/sousarc/info/build-info-logs.json` を一組とし、[ビルド情報生成](../../../../crates/xtask/src/compile/provenance.rs#L45)に閲覧ツール専用の型を追加し、版・対象・対応ログスキーマ・プロファイル・ハッシュを検査する。[許可パス](../../../../crates/installer/src/distribution/bundle.rs#L411)はこの2つを明示し、管理者権限で準備物を実行せずに検査する。旧 v1/v2 の読込を維持し、索引にないファイルや組の片方だけの同梱を拒否する。
4. 配備ルートの `usr/share/sousarc/info/` に `manifest-logs.json` と `manifest-logs.json.sig` を置く。署名対象は閲覧ツールとそのビルド情報だけ。サーバー別の署名とは独立させ、[共通署名鍵](../../../../crates/layout/src/signature/keys.rs#L15)をインストーラ側で使う案とする。署名入力には閲覧ツール専用の識別子を付ける。[`verify` と既設検査](../../../../crates/installer/src/distribution/inspect.rs#L208)で欠損・改変・権限違反を検出する。[配布物の権限](../../../../crates/installer/src/permissions.rs#L237)に倣い実行ファイル 0755、情報と署名 0644、システム用は root 所有とする。
5. 空の配備先への v3 配備で導入する。既設への追加・更新は `update --with-logs` または同等の対話選択で明示する。役割の追加・片側更新だけでは既設の閲覧ツールを置換しない。v1/v2 に対する `--with-logs` と、更新後に残るサーバーのログ形式を閲覧できない組合せは配置前に拒否する。[対象選択](../../../../crates/installer/src/distribution/plan.rs#L65)、[既設の再照合](../../../../crates/installer/src/distribution/mod.rs#L619)、[退避と復元](../../../../crates/installer/src/distribution/transaction.rs#L214)に独立した1組として加える。ログと保存世代は更新対象外とし、閲覧ツールの新しい版は次回の起動から使う。

## 受入試験と分担

| 担当 | 受入条件 |
| --- | --- |
| 親・writer → Reader | 両役割の各6種類を合成データで生成する。5種類ずつに各1件の `ERROR` がある場合、抜粋は Authority 5件・Content 3件。全件を閲覧できる担当者の横断検索では18行を10件にまとめる。監査原本、抜粋、再配送の ID と安全な項目を照合する。 |
| Reader | LF 込み16,384・16,385バイト、巨大な LF なし入力、UTF-8 分割、破損の直後の正常行、重複キー、旧版・未対応版・未知コード、時刻の桁と日付、`refs` 8・9件を検査する。ファイル切替、切詰め、追記、再読込で保留・欠落・重複を確認する。 |
| Reader | 単一・横断 × 全項目・個別 × 4方式の16通り、期間の両端、無効・過大な正規表現、同時刻の別 trace、親欠落、再試行、参照の循環、同一 ID の衝突を検査する。リンク・FIFO・権限変更を試し、権限外の入力を増やしても表示・件数・参照結果が変化しないことを確認する。 |
| TUI | [TestBackend](https://docs.rs/ratatui/0.30.2/ratatui/backend/struct.TestBackend.html) で5色と文字、単色、狭幅、日本語、選択維持を照合する。非 TTY での拒否と、疑似端末での中断・シグナル・描画失敗後の復元を確認する。JSON エスケープした制御文字や機密の試験値がそのまま画面や診断に出ないことを検査する。 |
| 配布担当 | [模擬 Cargo](../../../../crates/xtask/tests/support/mod.rs#L37)を拡張し、[索引の異常系](../../../../crates/installer/src/distribution/bundle.rs#L849)、[署名の改変](../../../../crates/layout/src/signature/tests.rs#L312)、[オフライン更新](../../../../crates/xtask/tests/update.rs#L558)を再検証する。新旧索引、単独・両役割、混在プロファイル、権限、失敗時の復元と[既存ログの保持](../../../../crates/xtask/tests/update.rs#L92)を確認する。[隔離環境の試験](../../../../scripts/test-installer.sh#L105)で展開した実行ファイルの起動も確認する。 |

実装順は共通スキーマの確定、Reader と合成データの照合、TUI、配布の順。依存宣言とロックファイルは統合担当がまとめる。本番前に監査権限の付与者・失効手順、配布索引の移行時期、Linux 以外の対応範囲を確認する。大容量の合成ログでピーク RSS、検索時間、中断応答を測って上限を確定する。

## 将来の Web の境界

Web 側で認証・認可を完了し、許可済みの読取ハンドルと項目範囲だけを Reader に渡す。運用閲覧、監査閲覧、本人照合、管理操作は個別の権限とする。認証は FIDO2 またはパスフレーズで保護した秘密鍵による署名に限定する。後者は ML-DSA-87 と SLH-DSA の具体的な方式を明示許可し、許可表を更新可能にする。秘密鍵とパスフレーズは利用者の端末に留め、秘密鍵方式のサーバー側はチャレンジに対応した署名を検証する。許可表は提供時に保守中と確認した最新の方式だけを明示し、未確定のパラメーターは拒否する。未許可・失効・検証失敗時に別方式へ自動移行せず、ダウングレードを拒否する。第5〜6フェーズの範囲はこの境界まで。[WebAuthn](https://www.w3.org/TR/webauthn-3/)・[FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)・[FIPS 205](https://csrc.nist.gov/pubs/fips/205/final)
