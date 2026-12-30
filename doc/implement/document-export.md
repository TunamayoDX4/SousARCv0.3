# 文書をまとめて読み出す

## Web で Markdown をダウンロードする

1. [サーバーで一括出力を有効にする](config.md#文書の一括出力を許可する)。ログイン中の画面を再読み込みし、ツリーの文書行か閲覧画面の文書名を右クリックして「Markdown 一括出力」を開く。無効のときは項目を表示しない。
2. Book や章をまとめて読むには「起点と配下の Page」を選ぶ。必要な文書だけを配るには「個別に選択」で同じ Workshop の文書を選び、「出力順」の上下ボタンで並び替える。タグは個別に選べる。
3. 通常は「解決済み（計算と参照を反映）」を使う。式や参照設定も調べたいときは「原文」を選ぶ。参照切れや計算エラーを先に直したいときは「診断がある場合は出力を中止」を選ぶ。
4. 「ZIP をダウンロード」を押す。対象の編集中の文書に未保存の変更や競合があれば、保存・解消してからやり直す。計算と参照には保存済みの値を使う。処理中は「キャンセル」で受け取りを止められる。

ZIP 内の `manifest.json` に並ぶ `markdown` は文書ごとのファイル名。例として `001-人物の統計.md` の原文には `001-人物の統計.json` が対応する。番号は出力順を表し、文書の識別には `key` を使う。ほかの環境で編集を続けたいときは、画像原本なども含む[復元用のダウンロード](document-transfer.md)を使う。

## 原稿と読取り用の表現

|使い道|形式|内容|
|---|---|---|
|保存と復元|SSDF v9〜v15、既存の転送ファイル|式、出力の型と名前、永続キー、輸出・輸入・取寄の指定。表示結果は保存しない|
|編集と構造確認|単独の `format=json`|文書情報と SSDF 原文。部分取得は選択した原文の構造|
|読む、配る|Markdown、HTML、平文|既定で計算と参照を反映。原文指定では式と参照位置の印|
|装飾や出典を調べる|annotated|本文、色、折りたたみ、画像情報。展開時は出典と診断も含む|
|MCP の本文と識別子|json_markdown|Markdown と文書識別情報。原稿の構造は JSON で取得|

文書全体・節・ノードの閲覧形式は `resolution=resolved` が既定。通常の全文 Markdown は題名と本文を出し、題名と同一の先頭 H1 は一度だけ表示する。異なる H1 は残す。概要や管理情報はメタデータ取得を使う。REST の節とノードの構造取得は従来どおり JSON が既定で、ノードの閲覧には `export?part=node&node=…` を使う。検索の既定も変わらない。

例として[本文関数の原稿](../../crates/ssdf/tests/fixtures/body-functions.json)の数値出力は「合計は72です。」となり、再利用したセルは73、ブロックは74になる。`resolution=source` では `sum(column(table("people0000A"), "年齢"))` という式が読める。輸入の表示は `〔輸入 inline0000A〕` などの印になる。依存文書は取得せず、輸出 ID や範囲は利用側の原稿の JSON で確認できる。

|要素|SSDF 原稿の JSON|解決済み Markdown|原文 Markdown|
|---|---|---|---|
|本文関数|領域 `region0000A`、出力 `output0000A`、名前「合計年齢」、型 `number`、式と言語の版|合計は72です。|合計の式を挿入位置に表示|
|[文中の輸入](../../crates/ssdf/tests/fixtures/linked-inputs.json)|`inline_reference`、利用側のキー、元文書と輸出の ID|合計は72です。|合計は〔輸入 inline0000A〕です。|
|同じ表の関数セル|`function_cell` と `formula`|表のセルに 73|`cell_ref(self, 0, 0).number() + 1`|

Markdown は表示と配布に使う。結合や見出しを保持する表には HTML も含む。原文 Markdown にも表示用の変換が入るので、式の厳密な比較や編集には JSON の `formula.source` と永続キーを使う。保存形式や SSDF の版に変更はない。

## 一括取得

以下の HTTP パスは直下配備の例。[指定パスで公開](public-url.md)するときは、Web と REST のどちらにも配置パスを付ける。たとえば `/apps/arc/` での Web の一括出力は `QUERY /apps/arc/api/v1/document-exports` を使う。

- Web の「Markdown 一括出力」は `QUERY /api/v1/document-exports` に `root`（Book または Page の UUID）か `keys`（選択した文書の UUID 配列）を渡す。応答は ZIP。連番と安全な題名を使った文書別の .md、出力順・版・診断を示す manifest.json、原文指定時は対応する .json を格納する。画像は代替文と説明で表す。
- REST は `QUERY /api/v1/external/document-exports`、MCP は `get_documents`。要求は `{"root_handle":"xxxxxxxxxxx"}` または `{"handles":["xxxxxxxxxxx","yyyyyyyyyyy"],"resolution":"source"}`。どちらも `resolution` と `strict` は任意。指定するときは `resolution` に文字列 `"resolved"` または `"source"`、`strict` に真偽値を渡す。既定値を使う項目は省略する。明示的な `null` は受け付けない。
- 起点自身と配下の Page をツリー順で返す。個別指定はタグを含められ、指定順を保つ。空配列、重複、対象省略、両方式の併用はエラー。対象外の参照先を独立した文書として追加しない。
- REST は `{resolution,documents:[{key,title,revision,markdown,diagnostics,source?}]}`。版は文字列。`source` は原文指定のときだけ SSDF 本文の JSON（未作成なら null）。MCP は同じ順で1文書1テキストの `content` に Markdown、`structuredContent` に本文を除く同じ情報を返す。
- 診断は利用側の `node_handle` と `issue`。参照切れや計算失敗は既定で診断とともに出力する。`strict: true` では最初の診断で中止し、修正位置を通知する。原文では解決を行わない。

### 上限と再試行

1回につき256文書、依存先を含む延べ2,048入力、入力と出力各32 MiB。入力には題名、保存データ、復号した本文が含まれ、別の出力対象から同じ文書を使う場合も計上する。出力には ZIP の管理情報や JSON のエスケープも含む。MCP は応答全体で8 MiBまで。各文書には[展開時の上限](reference-cost.md)も適用する。

生成は権威サーバーの1プロセスで同一利用者1件、全体4件、60秒まで。世代を生成前後に照合し、REST と MCP では応答の準備後にも権限と世代を確認する。対象の読取り不可、途中の失効・改版、全体の上限超過では文書を一部だけ返すこともない。処理中の切断後、計算中の工程が終わるまでは処理枠を保持することがある。

|HTTP|対処|
|---|---|
|400|対象の指定方法、重複、`resolution` と `strict` の型を確認する|
|403|サーバーと PAT・OAuth の許可を確認する|
|404|選択対象とハンドルの有効期限、閲覧範囲を確認する|
|409|出力中に変更があったので選択を更新して読み直す|
|413・504|対象を絞るか複数回に分ける|
|422|診断にある文書とノードを修正するか、厳格指定を外す|
|429|実行中の出力が終了してから再試行する|

MCP では `handles` が257件以上の場合や `resolution` の型が違う場合は引数エラー `-32602` になる。対象を分けるか、指定を修正して再試行する。

## 利用を許可する

権威サーバーの `[authority]` に `batch_export_enabled = true` を設定し再起動する。省略時は無効で、Web と外部からの新しい一括出力が停止する。単独の読取り、検索、復元用の転送は維持する。

外部はさらに読取り権限と個別の許可が必要。PAT の `batch_export` は既定で無効。本人のブラウザーから `PATCH /api/v1/auth/api-tokens/{id}` に `{"batch_export":true}` または `false` を送り、トークンを再発行せずに切り替えられる。OAuth は `documents:read documents:batch-read` の同意を必要とする。既存の委任には自動付与しない。
