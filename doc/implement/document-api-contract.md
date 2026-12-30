# 文書と画像の読み取り契約

[設計の背景](document-api-extension.md) ・ [拡張前の調査](document-api-review.md) ・ [v0.2 との比較](image-resources-v02.md)

[検証画面で試す](verify-external-api.md#文書内の画像を検証する) ・ [OpenAPI](external-api.openapi.json) ・ [統合試験](verification.md#document-resource-checks)

2026年12月19日に定めた画像と装飾の読み取り契約。12月21日に[参照・関数セルの展開](external-api.md#参照と関数セルを展開して読む)と[展開検索](search.md#参照を展開して検索)を追加した。[文書の一括出力](document-export.md)に合わせ、文書・節・ノードの閲覧形式は既定で展開する。`resolution=source` で原文表示に切り替える。SSDF と構造取得用の JSON、検索の既定は原文。

## 文書から画像までを段階的に読む

HTTP ではすべての要求に `Authorization: Bearer <token>` を付ける。以下では文書ハンドルを `AAAAAAAAAAE`、版を `"12"` とする。実際には検索やハンドル解決の応答と、次の取得結果を使う。

### REST

以下の HTTP 要求はドメイン直下の例。[指定パスで公開](public-url.md)する場合、要求先は配置パスに続けて `/api/v1/external/…` とする。たとえば `/apps/arc` への配備では `GET /apps/arc/api/v1/external/documents/AAAAAAAAAAE/export?format=annotated` となる。

1. 本文を取得する。折りたたみの内側には画像を含めてまだアクセスしない。

   ```http
   GET /api/v1/external/documents/AAAAAAAAAAE/export?format=annotated
   ```

   「月の観察」の応答例では、本文の「月」に付いた `〔文字 AAAAAAAAAAU〕` が `styles[].targets` の両方に対応する。文字色は `#3366cc`、背景色は `#fff0aa`。作者が初期表示を「開く」に設定した「観察記録」も、この要求では中身を省いている。

   ```json
   {
     "handle": "AAAAAAAAAAE",
     "revision": "12",
     "markdown": "# 月の観察\n\n月〔文字 AAAAAAAAAAU〕\n\n〔折りたたみ AAAAAAAAAAI〕観察記録\n",
     "styles": [
       {"node_handle": "AAAAAAAAAAM", "type": "text_color", "color": "#3366cc", "targets": ["AAAAAAAAAAU"]},
       {"node_handle": "AAAAAAAAAAQ", "type": "background_color", "color": "#fff0aa", "targets": ["AAAAAAAAAAU"]}
     ],
     "collapses": [
       {"node_handle": "AAAAAAAAAAI", "title": "観察記録", "default_close": false, "omitted": true}
     ],
     "images": []
   }
   ```

2. `collapses[0].node_handle` と `revision` を渡す。選んだ「観察記録」の中に別の折りたたみがあれば、その中身は引き続き省く。節単位で読むときは `/section?heading_id={id}&format=annotated` でも同じオプションを使える。

   ```http
   GET /api/v1/external/documents/AAAAAAAAAAE/export?format=annotated&part=node&node=AAAAAAAAAAI&expected_revision=12&images=links
   ```

3. 応答の `images[]` に `uri` があれば、その値を同じ公開オリジンで開く。`uri` と `stored_uri` はどちらも配置パスを含むため、先頭に配置パスを付け足さずに使う。原本が必要なら `stored_uri` を使う。次は縮小版の例。

   ```http
   GET /api/v1/external/documents/AAAAAAAAAAE/images/AAAAAAAAAAc?revision=12&variant=vision
   ```

### MCP

初期化後、次の JSON-RPC を順番に送る。1行が1回の要求に対応する。2回目は初回の `structuredContent.collapses` と `revision`、3回目は2回目の `resource_link.uri` を使う。4回目は画像をツール結果として受け取る例で、原本を指定している。

```jsonl
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"get_document","arguments":{"handle":"AAAAAAAAAAE","format":"annotated"}}}
{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"get_node","arguments":{"handle":"AAAAAAAAAAE","node":"AAAAAAAAAAI","format":"annotated","expected_revision":"12","images":"links"}}}
{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision"}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"asset_get","arguments":{"uri":"sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision","variant":"stored"}}}
```

2回目の `result.content` から `type` が `resource_link` の要素を選ぶ。次は「観察記録」に挿入された画像1件の例。画像が複数ある場合は `name` を `result.structuredContent.images[].node_handle` と照合すると、その挿入位置の代替文や要素説明を確認できる。

```json
{
  "type": "resource_link",
  "name": "AAAAAAAAAAc",
  "uri": "sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision"
}
```

`resources/list` の結果は `{"resources":[]}`。画像を探すときは文書・節・ノードを選んで `images: "links"` を指定する。REST の相対 URL と MCP の `sousarc://` URI はそれぞれの取得先で使う。

`resources/read` は URI の表現をそのまま選び、`contents[0].blob` と `mimeType` を返す。`asset_get` は `variant` で表現を選び、省略時は `vision`。画像は `content[0].data` と `mimeType` に入る。いずれも本体は Base64。リンクは権限の代わりにならず、別の接続で使う場合も読み取り時に認可を受ける。

### エラーと再試行

| 条件 | REST | MCP |
| --- | --- | --- |
| 引数・URI の形式が不正 | 400（不正または不在の挿入位置は 404） | `-32602` |
| 無効な資格情報、処理中の失効 | 401 と Bearer の認証要求 | HTTP 401 |
| 表示可能な文書の版不一致 | 409 `revision_conflict` | `resources/read` は `-32001`、ツールは `isError` |
| 画像の削除・挿入の解除・委任範囲外 | 404 | `resources/read` は `-32002`、`asset_get` は `isError` |
| 大きすぎる画像・変換失敗 | 413・422 | `resources/read` は `-32603`、`asset_get` は `isError` |

画像を許可していない委任では、MCP 初期化時の `capabilities.resources` とツール一覧の `asset_get` が省かれる。その場合、リソース操作は `-32601`、未公開のツール呼び出しは `-32602` になる。

### 取得できないとき

| 状況 | 対応 |
| --- | --- |
| 本文に画像の代替文しかない | 形式を `annotated`、`images` を `links` にし、画像を含む範囲を選択する。削除済みや画像権限のない参照にリンクは付かない |
| 版が一致しない | 文書を再取得し、挿入位置と版を確認してから新しいリンクを使う |
| ハンドルが無効 | 文書 UUID または URL から解決し直す。対象の Book・Workshop と付与された権限を確認する |
| MCP の応答が大きすぎる | 本文は節やノードに絞る。画像は `vision` を指定する。原本が必要な場合は REST 用の認可で `stored_uri` を取得する |

## 文書

- 外部 REST の `export`（全文と `part=node&node={n}`）、`section`、同じ閲覧セッションの現在地からの読み取り、文書 MCP の `get_document`、`get_node`、`get_section` に `format=annotated` を追加する。`part=metadata` との併用は不可。既存の `/nodes/{n}` は JSON 部分木のまま。
- 新形式だけで `expand_collapses`（真偽値、既定 false）、`images`（none、metadata、links、既定 metadata）、`expected_revision`（任意の版文字列）を受け付ける。版はサーバーの返した非負十進整数の文字列を使う。無効な引数は HTTP 400 または MCP -32602。閲覧可能な文書の版不一致は HTTP 409 `revision_conflict`、MCP ツールでは再読込を促す `isError`。
- REST は `{handle, revision, markdown, styles, collapses, images}`。本文がなくても全文なら配列は空、本文は空文字で取得できる。節・ノードがなければ 404。MCP は Markdown を `content[].text` に一度だけ載せ、指定色と対象キー、画像取得用の情報を短く付記する。`structuredContent` に残りの5項目を載せる。
- 表示用 Markdown は指定した本文だけを対象とする。省略は表示範囲を選ぶための機能で、既存の検索・SSDF・JSON の読み取り権限に影響しない。折りたたみ、装飾対象、画像には本文と配列で対応が分かる短い参照表示を置く。リンク、ルビ、表の結合や見出しを維持する。作者の入力は通常と同じくエスケープする。機械処理には配列を使う。
- `styles[]` は `{node_handle, type, color, targets}`。type は text_color / background_color、color は保存した #rrggbb。targets は選択された text / code の葉のキーを文書順に並べる。祖先の色を引き継ぎ、結合表の dummy と空セルを除く。テーマ色は補わない。
- `collapses[]` は `{node_handle, title, default_close, omitted}`。無題は「詳細」。初期表示設定にかかわらず子を省き、キーとタイトルを残す。直接指定した collapse は一段だけ開き、全展開なら選択範囲以下をすべて開く。省略部分の子孫を本文・配列・リンクに一切含めない。見出しの開閉や box には適用しない。
- `images[]` は各挿入位置の `{node_handle, type, image_key, alt, element_description}`。none は本文の代替文・要素説明だけを残し空配列。links は利用可能な挿入位置だけに `uri`（vision）と `stored_uri`（stored）を足す。権限なし・削除済みは参照情報のみ。原本の事前取得は行わない。

## 画像

- PAT の `images`（既定 false）と OAuth の `images:read` を明示許可。いずれも文書 read が必須。原本と縮小版は同一権限。既発行分の権限は自動拡張しない。OAuth の対象 URL と refresh 時の上限を維持する。Web 本人の管理 API は現状維持。
- REST の `uri` は `{P}/api/v1/external/documents/{h}/images/{n}?revision={r}&variant={v}`。`{P}` は配置パスで、直下なら空。GET でバイナリ、Content-Type、Content-Length、no-store、nosniff を返す。revision 必須。MCP の uri は `sousarc://documents/{h}/revisions/{r}/images/{n}/{v}`。h は文書ハンドル、n は画像ノードキー。いずれも正規の Base64URL 11文字。画像 UUID だけの取得は提供しない。
- `vision`（既定）は向き補正・拡大なし・長辺最大 1536px・2 MiB 以内の静止画。透過時は PNG、それ以外は JPEG。アニメーションは最初のフレーム。`stored` は保存内容と MIME を維持する。変換不能や上限超過を明示する。
- 権威サーバーが読み取りごとに資格情報、対象 Book / Workshop、版、画像ノード、所有者の台帳を確認する。許可外・削除・参照解除・不在は 404、リソースでは -32002。無効な資格情報は 401。表示可能な文書についてのみ版の競合を知らせる。応答確定時にも資格情報・文書世代・画像台帳を照合する。
- 内部 mTLS は両チャネルの `QUERY /documents/{key}/image-links` に共通型 `ImageNodes` を送り、同じ revision と使用可能な挿入位置の部分集合だけを受け取る。1回最大4096件に分ける。`GET /documents/{key}/images/{n}` に REST と同じクエリを送り画像を取得する。key は権威側で再検査する文書 UUID。管理情報や保存先は返さない。
- 文書 MCP の画像権限がある場合だけ `resources` 能力、`resources/list`（空）、`resources/read`（URI と実際の MIME、Base64 blob）、`asset_get`（uri 必須、variant 省略時 vision、image ブロックを1件）を提供する。links 時は vision の resource_link を挿入位置ごとに返す。検索専用委任は従来通り。横断検索、購読、一覧変更通知は対象外。
- MCP は 2025-11-25 と 2025-06-18。要求 128 KiB、最終応答 8 MiB。変換・上限検査に失敗した場合は閲覧セッションの期限を延長しない。原本が大きすぎる場合は vision または別途認可した外部 REST を案内する。ログに認証情報、本文、画像を残さない。

[受入試験の入力と期待値](document-api-extension.md#実装後の受入条件)
