# SousARC v0.2 で文書から画像を取得する仕組み

[v0.3 の実装](document-api-contract.md) ・ [拡張前の比較](document-api-review.md) ・ [v0.3 への統合案](document-api-extension.md)

2026年12月19日に `/work/01.dev/01.tool/sousarc/sousarc_v0.2` のコミット `e83d23b56a26c438b2436c1d40a625e4568b19c7` を調査した。以下のファイル名と行番号はすべてこの版のルートからの相対位置。作業中の変更は含めていない。旧版はソースと既存テストで確認し、サーバーは起動していない。

**v0.2 で再利用したい点は、画像の発見とバイト列の取得を分けたこと。** 本文を読むだけなら画像名や URI で済む。モデルが図を見るときは縮小画像を選べる。保存済みバイト列が必要な場合は同じ URI で取得できる。HTTP と MCP で資格情報と入口が異なる。

## どこから何が取れるか

| 入口 | 認証と対象 | 応答 |
| --- | --- | --- |
| 通常の Web API `GET /api/v1/private/assets` | Web 側で決定した利用者の非公開画像 | `assets`、使用量、割当量。一件の情報は `GET /api/v1/private/assets/{asset_id}/metadata` |
| `GET /api/v1/private/assets/{asset_id}` | 同じ利用者の保存先とメタデータを確認 | Content-Type と Content-Length 付きのバイナリ。MCP の URI と別の名前空間 |
| 外部 HTTP `POST /api/v1/external/{json\|msgpack}/{operation}` | 操作ごとに認可 | 検索・文書等の読み取り用。画像一覧・取得の専用操作はない |
| MCP `/mcp` | MCP トークンまたは OAuth による利用者と操作権限。マウント設定によって接頭辞が付く | POST で JSON-RPC。GET で SSE、DELETE でセッション終了。初期化では `2025-11-25` と `resources` 能力を提示 |

経路は `sousarc-server/src/web/mod.rs:254-265,355-395`、`private_assets.rs:104-122,186-277,1115-1122`、`external_api.rs:35-63`、`mcp.rs:155-242,579-693`、`mcp/auth.rs:14-106`（後ろ4件は同じ `web/` 配下）。操作の区別は `crates/sousarc-identity/src/api_permissions.rs:82-106`、MCP 初期化は `crates/sousarc-mcp/src/lib.rs:1397-1424,1466-1479` を参照。

## MCP で画像を選んで読む

1. **文書から探す**　`document_get` の `assets` は既定の `metadata` で、参照画像の記述子を `structuredContent.private_asset_resources` とテキストに付ける。`links` ならさらに `content[]` に `type: "resource_link"` を追加し、`none` なら補足を省く。索引取得は別処理。選んだ言語の文書ソース全体から `/api/v1/private/assets/{uuid}` を検出し、重複を除き、所有画像の台帳と突き合わせる。選択した部分木だけに絞る保証はない。
2. **一覧や検索から探す**　`resources/list` は所有画像全体の `uri, name, title, description?, mimeType, size` を返す。ページ分割はない。`asset_search` は名前・説明を検索し、`scope=user|book|page`、`scope_id`、`limit`（既定20、最大100）、`cursor` で絞れる。検索は参照先や寸法などの情報を返す。この段階で画像本体は読まない。
3. **保存画像を読む**　`resources/read` の `params.uri` に取得済みの `sousarc://private-assets/{uuid}` を渡す。`result.contents[0]` の `uri`、`mimeType`、`blob`（標準 Base64）を使う。UUID は小文字の正規形で、サーバーが認証済み利用者の保存先から読む。
4. **モデルに画像を見せる**　ツール `asset_get` に同じ URI を渡す。既定の `variant: "vision"` は向きを補正した静止画で、長辺を最大 1,536 px から段階的に下げ、出力を 2 MiB 以内にする。透過が必要なら PNG、ほかは JPEG。`stored` は保存バイト列と元の MIME を返す。どちらも `content[]` の `type: "image"` に `data` と `mimeType` が入り、`structuredContent` は URI・種別・サイズなどの情報に絞る。

旧版で初期化後に送る例。1件目で得た URI を使い、目的に合わせて2件目または3件目を選ぶ。以下の各行は独立した要求で、UUID はテスト用の例。

```jsonl
{"jsonrpc":"2.0","id":2,"method":"resources/list"}
{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"sousarc://private-assets/018f2d64-5bbc-7aa3-b7d4-24e7d176f253"}}
{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"asset_get","arguments":{"uri":"sousarc://private-assets/018f2d64-5bbc-7aa3-b7d4-24e7d176f253","variant":"vision"}}}
```

## 認可と失敗時の違い

- `document_get` の画像補足は `DocumentGet`、`resources/list` と `asset_search` は `AssetSearch`、`resources/read` と `asset_get` は `AssetGet` で検査する。権限不足は本体の読み込み前に HTTP 403 となる。
- メタデータを列挙できても保存ファイルが欠けていることがある。不在・別利用者の画像は `resources/read` で JSON-RPC `-32002`、`asset_get` で `isError: true`。後者は `vision` 変換不能でも同じ扱い。入力スキーマ違反や一般のストレージ障害とは区別する。
- 文書や検索から取得した URI は認証情報を含まない。所有者を決めるのは毎回の認証で、任意の HTTP URL を取りに行く処理はない。

| 確認対象 | 旧版ソース。行番号は上記コミットに固定 |
| --- | --- |
| 引数と応答 | `crates/sousarc-mcp/src/tool_catalog.rs:239-296,695-816,930-956`、`crates/sousarc-mcp/src/lib.rs:139-232,4501-4548,5060-5086` |
| 文書の参照抽出と画像検索 | `crates/sousarc-mcp/src/lib.rs:3581-3683,3967-4195,4551-4645`、`sousarc-server/src/web/private_assets.rs:915-977` |
| 権限とデータの先読み | `crates/sousarc-mcp/src/permissions.rs:17-106`、`sousarc-server/src/web/mcp.rs:215-233,317-340`、`sousarc-server/src/web/mcp/resource_loading.rs:5-44` |
| 所有者照合・保存画像・縮小処理 | `sousarc-server/src/web/private_assets/mcp.rs:23-83,126-191,200-235,269-405` |
| HTTP 経由の検証例 | `sousarc-server/src/web/mcp/tests.rs:1174-1336,1398-1725`。一覧、保存画像と縮小画像、他者隔離、欠損時の文書補足を確認できる |

## v0.3 への適用範囲

v0.3 では同一利用者でも Book ごとに委任範囲が異なる。旧版の「所有する画像すべて」を返すと、別の Book や未使用画像まで発見できてしまう。SSDF の画像要素から参照を集め、文書の範囲、参照の存続、画像の所有者を取得時にも検査する。旧 URI の単純な置き換えでは、この判定に必要な文書情報が足りない。[取得先と権限の設計案](document-api-extension.md)で具体化する。
