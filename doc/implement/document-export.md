# 文書をまとめて読み出す

## 原稿と読取り用の表現

|使い道|形式|内容|
|---|---|---|
|保存と復元|SSDF v9〜v14、既存の転送ファイル|式、出力の型と名前、永続キー、輸出・輸入・取寄の指定。表示結果は保存しない|
|編集と構造確認|単独の `format=json`|文書情報と SSDF 原文。部分取得は選択した原文の構造|
|読む、配る|Markdown、HTML、平文|既定で計算と参照を反映。原文指定では式と参照位置の印|
|装飾や出典を調べる|annotated|本文、色、折りたたみ、画像情報。展開時は出典と診断も含む|
|MCP の本文と識別子|json_markdown|Markdown と文書識別情報。原稿の構造は JSON で取得|

文書全体・節・ノードの閲覧形式は `resolution=resolved` が既定。通常の全文 Markdown は題名と本文を出し、題名と同一の先頭 H1 は一度だけ表示する。異なる H1 は残す。概要や管理情報はメタデータ取得を使う。REST の節とノードの構造取得は従来どおり JSON が既定で、ノードの閲覧には `export?part=node&node=…` を使う。検索の既定も変わらない。

例として `crates/ssdf/tests/fixtures/body-functions.json` の数値出力は「合計は72です。」となり、再利用したセルは73、ブロックは74になる。`resolution=source` では合計の式が読める。輸入の表示は `〔輸入 inline0000A〕` などの印になる。依存文書は取得せず、輸出IDや範囲は元文書の JSON で確認できる。

## 一括取得

- Web の「Markdown 一括出力」は `QUERY /api/v1/document-exports` に `root`（Book または Page の UUID）か `keys`（選択した文書の UUID 配列）を渡す。応答は ZIP。連番と安全な題名を使った文書別の .md、出力順・版・診断を示す manifest.json、原文指定時は対応する .json を格納する。画像は代替文と説明で表す。
- REST は `QUERY /api/v1/external/document-exports`、MCP は `get_documents`。要求は `{"root_handle":"xxxxxxxxxxx"}` または `{"handles":["xxxxxxxxxxx","yyyyyyyyyyy"],"resolution":"source"}`。どちらも `resolution` と `strict` は任意。
- 起点自身と配下の Page をツリー順で返す。個別指定はタグを含められ、指定順を保つ。空配列、重複、対象省略、両方式の併用はエラー。対象外の参照先を独立した文書として追加しない。
- REST は `{resolution,documents:[{key,title,revision,markdown,diagnostics,source?}]}`。版は文字列。`source` は原文指定のときだけ SSDF 本文の JSON（未作成なら null）。MCP は同じ順で1文書1テキストの `content` に Markdown、`structuredContent` に本文を除く同じ情報を返す。
- 診断は利用側の `node_handle` と `issue`。参照切れや計算失敗は既定で診断とともに出力する。`strict: true` では診断がある場合に成果物を返さず、修正位置を通知する。原文では解決を行わない。
- 一括出力の上限は256文書、延べ2,048入力、入力と出力各32 MiB、60秒、同一利用者1件、全体4件。MCP は符号化後の応答8 MiBまで。対象文書の権限不足、途中の失効・改版、全体予算の超過では部分的な成果物も渡さない。

## 利用を許可する

権威サーバーの `[authority]` に `batch_export_enabled = true` を設定し再起動する。省略時は無効で、Web と外部からの新しい一括出力が停止する。単独の読取り、検索、復元用の転送は維持する。

外部はさらに読取り権限と個別の許可が必要。PAT の `batch_export` は既定で無効。本人のブラウザーから `PATCH /api/v1/auth/api-tokens/{id}` に `{"batch_export":true}` または `false` を送り、トークンを再発行せずに切り替えられる。OAuth は `documents:read documents:batch-read` の同意を必要とする。既存の委任には自動付与しない。
