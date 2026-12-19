# 表・装飾・折りたたみ・画像を API と MCP から読む

[拡張後の契約と取得例](document-api-contract.md) ・ [公開 API](external-api.md)

**拡張前の調査（2026年12月19日）**　SousARC v0.3 `defc13736e24845a80075bf6dd353fcb7592f04e` の Web 本体、SSDF v9、権威・コンテンツ提供サーバーが対象。GUI モックや将来の仕様案は実装に数えない。

[旧版の画像取得手順](image-resources-v02.md) ・ [次の実装に向けた統合案と受入条件](document-api-extension.md) ・ [外部 API の操作一覧](external-api.md) ・ [OpenAPI](external-api.openapi.json)

## 調査結果と実装後の読み方

**現在は REST と文書 MCP の両方で `format=annotated` を指定できる。** 本文に対応する指定色と折りたたみのキーを取得し、必要な範囲だけを追加で読める。画像権限がある場合は `images=links` で原本・縮小版へのリンクを取得できる。[実装後の取得例](document-api-contract.md#文書から画像までを段階的に読む)

以下は拡張前の状況をまとめたもの。REST の JSON または MCP の `format: "json"` で表、指定色、折りたたみのキーと初期状態、画像参照まで取得できた。本文に必要な情報だけを添える方法と、画像のバイト列を外部から読む経路が不足していた。

| 対象 | WYSIWYG と保存 | 拡張前の外部 REST・文書 MCP | 調査時の不足点 |
| --- | --- | --- | --- |
| 表 | 行列操作、結合・解除、見出し、表の属性、セル内の文字・画像 | 表・行・実セルの部分木を取得可能。表の属性で検索できる | 表やセルを読むための新規 API は不要。セル全面の色や罫線を指定するなら保存形式から検討が必要 |
| 文字色・背景色 | 選択文字にそれぞれの色を保存。複数セルにも適用可能 | JSON に種類とコード、Markdown・HTML に CSS 指定が残る | 平文に色は残らない。本文と一緒に対象・種類・コードを照会する簡潔な一覧がない |
| 折りたたみ範囲 | `collapse` はキー、タイトル、初期状態、子ブロックを保存 | キー指定で部分取得可能。閉じた範囲も本文ごと返る | 既定で子孫を省き、キーとタイトルを残す読み方。全展開の指定 |
| 見出し・囲み枠 | 見出しの開閉は一時的。`box` は通常枠と5種のプリセット | 見出し索引・節取得と `box` 部分木がある | 見出しの一時状態は保存されない。どちらも `collapse` の対象から区別する |
| 画像 | 本人用 API で管理・配信。挿入ごとに代替文や表示設定を保存 | 画像 UUID と挿入位置の情報を JSON で取得可能 | 委任範囲内の画像情報、取得用 URI、外部 REST のバイナリ配信、MCP Resources・画像出力 |

## 1. WYSIWYG から SSDF v9 に何が残るか

[リボンの定義](../../web/src/editor/toolbarTabs.json#L8-L63) → [編集内容の変換](../../web/src/editor/adapter.ts#L83-L180) → [保存前の検証](../../crates/ssdf/src/document.rs#L722-L763) → [閲覧表示](../../web/src/reader/DocumentContent.tsx#L26-L124) の順に照合した。通常の本文は `schema_version: 9` と `doc-root` を持ち、表がない場合も v9 になる。

### 表

- 既定は2行2列で先頭行が見出し。行・列の追加、削除、コピー、切り取り、貼り付け、矩形範囲の選択、結合と解除、表題・詳細設定を扱う。結合は左上の内容を残し、ほかの内容が失われる場合は確認する。[挿入](../../web/src/editor/commands.ts#L290) ・ [行列メニュー](../../web/src/editor/editorMenu.json#L25-L51) ・ [結合・解除](../../web/src/editor/tableCommands.ts#L81-L131) ・ [表の詳細](../../web/src/reader/TableDetailsWindow.tsx#L45-L58)
- Tab と Shift＋Tab は前後のセル、Enter と Shift＋Enter は上下のセル、Alt＋Enter はセル内改行。セル内にはインライン要素を並べる。段落・入れ子の表・折りたたみ・ブロック画像をセル直下に置く形は扱わない。[移動](../../web/src/editor/editorTab.ts#L90-L95) ・ [入力](../../web/src/editor/editorInput.ts#L116-L131) ・ [セルの型](../../crates/ssdf/src/document.rs#L515-L554)
- 表のノードキーは `header.metadata.key`。任意の `id` は文書内で一意の表 ID で、ノードキーとは用途が違う。`display_name` と `description` も設定できる。`header.settings.header_position` は `first_row`、`first_column`、省略のいずれか。[表の型](../../crates/ssdf/src/document/table.rs#L11-L98) ・ [属性の検証](../../crates/ssdf/src/document/table.rs#L153-L185)
- `body.rows[].cols[]` の実セルは `table_cell` で、`rowspan` と `colspan` の省略値は1。結合が覆う座標は `dummy.count` にまとめる。実セルだけが内容とキーを持つ。行幅、重複、見出し境界を検証し、結合は高さ65,534、幅1,000、面積65,536が上限。[結合の検証](../../crates/ssdf/src/document/table.rs#L192-L292) ・ [表の仕様と移行](table-v9.md)

### スタイルと開閉

| 編集内容 | 保存と表示 | 実装根拠 |
| --- | --- | --- |
| 太字、強調、斜体、縮小、打消、コード、リンク、ルビ | ルビは `reading` と親文字を保持する。平文は「月影（つきかげ）」、Markdown・HTML は `ruby` と `rt` | [書式](../../web/src/editor/inlineSpecs.ts#L29-L56) ・ [出力試験](../../crates/ssdf/tests/v7.rs#L362-L422) |
| 文字色と文字の背景色 | `text_color` と `background_color` がそれぞれ `key, color, children` を持つ。保存値は小文字の `#rrggbb`。両者は入れ子にできる。同種の重複した入れ子は拒否する | [色の検証](../../crates/ssdf/src/document.rs#L585-L601) ・ [入れ子の検証](../../crates/ssdf/src/document.rs#L931-L945) ・ [組合せ例](../../crates/ssdf/tests/v7.rs#L43-L63) |
| 複数セルの色 | 各セル内の文字を対象にする。空セルやインライン画像は塗らない。見出しや偶数行の背景は画面の CSS。セルの保存属性に塗り、罫線、列幅はない | [適用処理](../../web/src/editor/inlineFormats.ts#L114-L173) ・ [複数セル試験](../../web/tests/editor-inline-formats.test.ts#L195-L230) ・ [閲覧 CSS](../../web/src/reader/document.css#L306-L320) |
| 折りたたみ範囲 | `collapse` は任意の `title`、必須の `default_close`、`children` を持つ。挿入画面の既定は閉じる。閲覧時に初期値を反映し、無題なら「詳細」と表示する | [設定画面](../../web/src/editor/FormatDialog.tsx#L57-L77) ・ [保存型](../../crates/ssdf/src/document.rs#L317-L342) ・ [閲覧](../../web/src/reader/DocumentContent.tsx#L109-L119) |
| 見出しの開閉、囲み枠 | 見出しの一時開閉は編集・閲覧中の表示状態。`section` に開閉値は保存しない。`box.kind` は `plain, note, tip, important, warning, caution`。囲み枠に初期開閉値はない | [一時開閉](../../web/src/editor/blockFrames.ts#L117-L171) ・ [書き戻し](../../web/src/editor/adapter.ts#L132-L149) ・ [枠の種類](../../crates/ssdf/src/document.rs#L358-L366) |

### 画像と本人用 API

`image` はブロック、`inline_image` は段落・実セルの直下に置ける。各挿入位置の `key` と、画像原本を指す `image_key`（UUID）を分けている。後者が同じでも `alt`、`element_description`、`viewer_enabled`、`thumbnail` は挿入ごとに異なり得る。`thumbnail` は同じ原本の表示寸法を制限する設定で、縮小画像ファイルを取得する API はない。[画像要素](../../crates/ssdf/src/document.rs#L251-L274) ・ [親の制約](../../crates/ssdf/src/document.rs#L660-L677) ・ [表示 URL と寸法](../../web/src/images/types.ts#L32-L59)

本人のブラウザーセッションでは `/api/v1/images` の GET/POST で一覧・登録、`/{key}` の GET で原本、`/{key}/metadata` の GET/POST で情報取得・更新、`/{key}/delete` の POST で削除ができる。原本配信は認証済み利用者と画像キーで台帳を読み、記録された保存先から取得する。既定の登録上限は 32 MiB。[権威のルート](../../crates/authority/src/main.rs#L371-L397) ・ [画像 API](../../crates/images/src/api.rs#L25-L38) ・ [原本配信](../../crates/images/src/api.rs#L121-L152) ・ [既定値](../../crates/images/src/lib.rs#L24-L41) ・ [画面と運用](images.md)

## 2. 現行の外部 API と MCP

### 認証と公開範囲

| 入口 | できること | 境界 |
| --- | --- | --- |
| Web 本体 `/api/v1/…` | 所有する文書の閲覧、編集、画像管理 | ブラウザーセッションで認証。[文書取得](../../crates/documents/src/api.rs#L38-L64) ・ [権威での認証](../../crates/authority/src/main.rs#L190-L204) |
| 外部 REST `/api/v1/external` | 文書の取得・検索、権限に応じた作成・更新 | PAT または REST 向け OAuth。対象の Book / WorkShop と read / write を確認 |
| 文書 MCP `POST /api/v1/mcp` | 通常9ツール、閲覧セッションを許可した PAT は11ツール | 読み取り可能な PAT または MCP 向け OAuth。文書の書き込みは提供しない |
| 同じ MCP 入口の `sarc_mcp_` 委任 | 指定された Book の `search` のみ | v0.3 に残る検索用の別経路。v0.2 の画像対応 MCP とは別。[委任の手順](search-mcp.md) |

[公開ルート](../../crates/content/src/main.rs#L560-L575) ・ [トークンによる分岐](../../crates/content/src/mcp.rs#L17-L54) ・ [検索委任](../../crates/authority/src/mcp.rs#L113-L211) ・ [権威の読み書き分離](../../crates/authority/src/external.rs#L24-L59) ・ [Bearer と read 検査](../../crates/authority/src/external.rs#L136-L211) ・ [委任範囲の判定](../../crates/documents/src/external.rs#L114-L163)

コンテンツ提供サーバーは利用者ごとの文書ハンドルを引き、権威サーバーに資格情報を付けて版を確認する。ハンドルは正常な利用で期限を更新する7日間の参照。REST と MCP で共有できるが、ハンドルだけでは閲覧できない。スナップショットのキャッシュは所有者・委任・経路・書き込み可否・文書・版で区別される。[ハンドル](../../crates/content/src/external/handles.rs#L151-L264) ・ [期限](../../crates/content/src/external/handles.rs#L16) ・ [版照合](../../crates/content/src/external/snapshot.rs#L97-L157)

### REST とツールの対応

以下の HTTP パスは `/api/v1/external` からの相対指定。`{h}` は文書ハンドル、`{n}` は文書内ノードキー。MCP 列は文書 MCP のツール名。

| HTTP 操作 | MCP | 返却内容・制約 |
| --- | --- | --- |
| `POST /handles`、`GET /handles/{h}` | `resolve_document`、`get_handle` | URL・文書 UUID からハンドルを発行。詳細、期限、サマリの確認 |
| `QUERY /search` | `search` | 条件検索。文書・ノードの一致と `incomplete`。ノード一致の `document_handle` と `node_handle` を部分取得に利用 |
| `GET /documents/{h}/relations` | `list_document_relations` | 階層、子、兄弟、タグ、内部リンクなど8種。距離やページを指定できる |
| `GET /documents/{h}/index`、`…/section` | `get_index`、`get_section` | 見出しを50件ずつ列挙。節は `heading_id` または見出し名の完全一致と出現順（1始まり）で取得 |
| `GET /documents/{h}/nodes` | `list_nodes` | 文書順の `node_handle, parent, type` と節の `heading`。見出し名で絞れる。色値・枠のタイトル・画像 UUID は一覧にない |
| `GET /documents/{h}/nodes/{n}` または `…/export?part=node&node={n}` | `get_node` | 前者は JSON 部分木。MCP は後者の形式変換を利用し、`node` にキーを渡す |
| `GET /documents/{h}/export`、`…/metadata` | `get_document` | 全文または `part=metadata`。JSON 全文は `{metadata, body}`。本文がなければ `body: null` |
| `GET /ssdf`、`GET /documents/{h}/ssdf` | 専用ツールなし | 本文の名前付き MessagePack。本文なしは HTTP 204。MCP の JSON 全文からも本文構造を読める |
| `/sessions`、`/sessions/{code}`、同配下の `cursor, current, search` | `manage_session`、`move_cursor`、既存ツールの `session_code` | 閲覧位置と履歴を管理。文書の内容は変えない。[操作手順](browsing.md) |
| `POST /pages`、`PATCH /documents/{h}`、`POST …/node-reservations`、`PATCH …/nodes` | なし | REST は Page 作成、文書更新、仮 ID 予約、ノード挿入・置換に対応。表や色・枠の部分編集も可能 |

根拠は [REST ルート](../../crates/content/src/external.rs#L64-L112)、[セッション](../../crates/content/src/external/browsing.rs#L33-L51)、[ツール定義](../../crates/content/src/mcp/schema.rs#L61-L203)、[操作への変換](../../crates/content/src/external/operations.rs#L129-L258)、[応答の生成](../../crates/content/src/external.rs#L387-L495)、[部分編集の試験](../../crates/documents/src/mutations/external_edit/tests.rs#L1166-L1263)。

**画像参照を編集できる範囲**　外部 REST で書き込み権限があれば、更新前の同じ文書で使っていた `image_key` を再利用できる。既存の削除済み参照も保持できる。新たな画像 UUID を持ち込むと 403。MCP はこれらの参照を読める。[更新時の集合差と拒否](../../crates/documents/src/mutations.rs#L762-L792) ・ [回帰試験](../../crates/documents/src/mutations/external_edit/tests.rs#L1069-L1148)

### 本文の形式で情報量が変わる

REST の `export` は Markdown、`section` は JSON が既定。MCP の `get_document`、`get_section`、`get_node` はいずれも Markdown が既定。

| 形式 | 表・色・ルビ | 折りたたみ・画像 |
| --- | --- | --- |
| `json` | 表の設定、結合、キー付き装飾と色値。節・ノード単位はその部分木 | `collapse.children` まで含む。`image_key` と挿入設定あり。画像本体なし |
| `markdown` / `html` | 表はどちらも HTML の table、見出し・結合・表題を表現。色は span の `color` / `background-color`、ルビは ruby / rt | `default_close` に応じて `<details>` または `<details open>`。どちらも本文を送る。画像は代替文・要素説明で表現し、配信 URL と UUID は出さない |
| `text` | 実セルをタブ、行を改行で区切る。結合座標や色情報は落ちる。ルビは親文字と読み | タイトルと子の本文を出力。画像は代替文と要素説明 |
| MCP の `json_markdown` | 本文3ツールは Markdown と、文書キー・ハンドル・版などの識別情報 | `structuredContent` に SSDF 全文は入らない。検索・一覧系は既定がこの形式で、構造化された検索・一覧結果も返す |

MCP の `json` は JSON 文字列を `content[0].text`、同じオブジェクトを `structuredContent` に返す。Markdown・HTML・平文だけを選ぶと `structuredContent` は付かない。HTML 指定は本文3ツールのみ。[形式の選択と変換](../../crates/content/src/mcp/presentation.rs#L13-L185) ・ [JSON の形](../../crates/ssdf/src/external.rs#L135-L175) ・ [表](../../crates/ssdf/src/document/external/render/table.rs#L10-L129) ・ [枠と画像](../../crates/ssdf/src/document/external/render.rs#L232-L375) ・ [色](../../crates/ssdf/src/document/external/render.rs#L502-L526) ・ [平文](../../crates/ssdf/src/document/external/render/text.rs#L58-L123)

### 現行機能で折りたたみ範囲と色を調べる例

1. `resolve_document` または `search` で文書ハンドルを得る。REST は `GET /documents/{h}/nodes`、MCP は `list_nodes` で `type` が `collapse`、`text_color`、`background_color` の項目を探す。
2. 一覧の `node_handle` を REST の `GET /documents/{h}/nodes/{n}`、または MCP の `get_node` に渡す。以下は MCP 初期化後の要求例で、ハンドルとキーは例示値。各行を別々に送る。

```jsonl
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"list_nodes","arguments":{"handle":"AAAAAAAAAAE","format":"json"}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_node","arguments":{"handle":"AAAAAAAAAAE","node":"AAAAAAAAAAI","format":"json"}}}
```

たとえば2件目のキーが折りたたみ範囲を指すと、REST の部分木と MCP の `result.structuredContent` は次の形になる。これは[既存の試験データ](../../crates/ssdf/tests/v7.rs#L43-L97)を簡略化した例。`default_close: true` でも「月影」まで受信する。

```json
{
  "type": "collapse", "key": "AAAAAAAAAAI", "title": "由来", "default_close": true,
  "children": [
    {"type":"paragraph","key":"AAAAAAAAAAM","children":[
      {"type":"text_color","key":"AAAAAAAAAAQ","color":"#3366cc","children":[
        {"type":"background_color","key":"AAAAAAAAAAU","color":"#fff0aa","children":[
          {"type":"text","key":"AAAAAAAAAAY","text":"月影"}
        ]}
      ]}
    ]}
  ]
}
```

色ノードを取れば指定色とその対象を読める。文字ノードだけを取得すると祖先の色は付かない。親をたどるか、段落・実セル単位で取得する。表のキーは `header.metadata.key`、節は `anchor`、通常の要素は `key` に対応し、`dummy` は列挙されない。`heading_id` は節の取得用で、折りたたみキーとは別。[キーの対応](../../crates/ssdf/src/document/external.rs#L107-L194) ・ [一覧と親子関係](../../crates/ssdf/src/document/external.rs#L196-L269) ・ [部分取得](../../crates/ssdf/src/document/external.rs#L374-L396)

**検索は別経路。** `fields: ["table"]` だけを指定すると表 ID・表示名・説明を表単位で評価する。セル内の文字と読みは `body` を使う。折りたたみ内の見出しや本文も索引・検索の対象。したがって「本文応答で省く」と「検索で見つからない」は別の仕様になる。[検索用の走査](../../crates/ssdf/src/document/node_search.rs#L179-L238) ・ [見出し索引](../../crates/ssdf/src/document/external.rs#L272-L319) ・ [検索結果のハンドル](../../crates/content/src/external/search.rs#L58-L98)

## 3. MCP に画像を返せない箇所

- 通信はステートレスな Streamable HTTP。対応版は `2025-11-25` と `2025-06-18`。公開能力は `tools` のみ。要求は `initialize`、`ping`、`tools/list`、`tools/call`、通知は `notifications/initialized` を許可する。`resources/list` と `resources/read` は現状 `-32601`。ツールを足すだけではこの検査を通らない。[通信処理](../../crates/mcp/src/transport.rs#L30-L120) ・ [メソッド検査](../../crates/mcp/src/transport/envelope.rs#L99-L148)
- 文書 MCP は成功時にテキストと形式に応じた構造化オブジェクトを組み立てる。画像ノードを読んでも `image` や `resource_link` の MCP ブロックは返さない。外部 REST のルートにも原本取得はない。[応答生成](../../crates/content/src/mcp/presentation.rs#L132-L185) ・ [公開ルート](../../crates/content/src/external.rs#L64-L112)
- MCP は要求 128 KiB、応答 8 MiB。JSON 文字列のエスケープ、構造化データ、最終的な JSON-RPC 全体がサイズに影響する。大きい文書は節やノードで取得する。[定数](../../crates/mcp/src/lib.rs#L9-L13) ・ [最終応答の検査](../../crates/mcp/src/transport/envelope.rs#L194-L214)

[統合案](document-api-extension.md)では、現行の読み取りを保ったまま追加できる補足形式と、画像を個別に読むために必要な認可・転送処理を分けている。

## 調査と検証の記録

[並行調査の分担](orca.md#document-api-research)を基に、各版のコードグラフで処理の入口を探し、ソース、ルート定義、テストの期待値を突き合わせた。グラフの辺の有無だけで対応状況を判定していない。v0.2 の確認範囲は[旧版の調査記録](image-resources-v02.md)に分けた。

v0.3 の既存テストは調査時点のコミットを使用した。Rust の出力先と Web の検証用コピーを一時ディレクトリに置いた。以下はリポジトリルートからの同等の実行例。Web の E2E にはサーバー実行ファイルとブラウザーが必要になる。[試験環境の準備](run.md#試験)

```sh
cargo test --locked --offline -p sousarc-ssdf -p sousarc-mcp -p sousarc-content -p sousarc-images
cargo test --locked --offline -p sousarc-documents -p sousarc-authority
npm --prefix web ci --offline --ignore-scripts --no-audit --no-fund
npm --prefix web test
npm --prefix web run build
npm --prefix web run test:e2e -- --project=fjall mcp-functional.spec.ts table-v9.spec.ts v7-editor.spec.ts:108 v7-editor.spec.ts:430 image-api.spec.ts:28 inline-images.spec.ts:142 external-api.spec.ts:500
```

| 実行した範囲 | 結果 |
| --- | --- |
| Rust 6パッケージ | 251件成功、失敗0件。12件が既定で除外（PostgreSQL、S3 互換ストレージ、辞書、別試験から起動するワーカー） |
| Web のテスト・ビルド | 584件成功、失敗0件。ビルド成功。縮小処理後の一部チャンクが 500 kB を超える警告あり |
| fjall の選択 E2E | 12件成功。[MCP の両版・REST との一致](../../web/tests/e2e/mcp-functional.spec.ts#L22)、[検索専用委任](../../web/tests/e2e/external-api.spec.ts#L500)、[表・画像](../../web/tests/e2e/table-v9.spec.ts#L87)、[色・折りたたみ](../../web/tests/e2e/v7-editor.spec.ts#L108)、[複数セルへの色指定](../../web/tests/e2e/v7-editor.spec.ts#L430)など |

ここまでは拡張前の版の検証結果。追加された機能は[読み取り契約](document-api-contract.md)と[拡張後の検証記録](verification.md#document-resource-checks)を参照。
