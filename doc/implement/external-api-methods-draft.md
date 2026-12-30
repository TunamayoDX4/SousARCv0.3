# 外部APIのHTTPメソッドと移行手順

外部文書APIとブラウザーの詳細検索は、JSON本文を受ける `QUERY` を使います。旧クライアントは次の表に沿って送信先とメソッドを更新してください。検索のPOSTを送ると `405 Method Not Allowed` と `Allow` が返ります。[公開APIの操作一覧](external-api.md#http操作) · [OpenAPI 3.2仕様](external-api.openapi.json)

表と要求例は直下配備です。[指定パスで公開](public-url.md)している場合は、新旧どちらのパスにも配置パスを付けます。たとえば `/apps/arc/` に配備した外部検索は `QUERY /apps/arc/api/v1/external/search` です。

| 操作 | 従来 | 現在 |
| --- | --- | --- |
| 外部RESTの詳細検索 | `POST /api/v1/external/search` | `QUERY /api/v1/external/search` |
| ブラウザーの詳細検索 | `POST /api/v1/search` | `QUERY /api/v1/search`。Cookie、同一オリジン、`X-SousARC-CSRF: 1` が必要。ハンドル付きの結果は `?include_handles=true` |
| ノードの挿入・置換 | `POST /api/v1/external/documents/{h}/node-edits` | `PATCH /api/v1/external/documents/{h}/nodes`。同じ `operations`、`base_revision`、`request_id` を送る |
| 個人用トークンの失効 | `POST /api/v1/auth/api-tokens/{id}/revoke` | `DELETE /api/v1/auth/api-tokens/{id}` |
| OAuth接続の解除 | `POST /api/v1/auth/oauth-grants/{id}/revoke` | `DELETE /api/v1/auth/oauth-grants/{id}` |

管理画面からの `DELETE` は本文を使いません。ログインCookie、同一オリジン、`X-SousARC-CSRF: 1` を付けて送ると、失効成功は `204`、既に失効したIDや利用者に属さないIDは `404` になります。[認証](external-api.md#認証)

## 詳細検索の要求

次は「交換札」を含み「廃止」を含まない見出し・本文を検索する例です。権限のある文書と一致ノードは、従来と同じ `hits`、`node_hits`、`incomplete` で返ります。応答は `Cache-Control: no-store` です。[検索条件](search.md) · [RFC 10008](https://www.rfc-editor.org/rfc/rfc10008.html#section-2)

```http
QUERY /api/v1/external/search HTTP/1.1
Host: sousarc.example
Authorization: Bearer <token>
Content-Type: application/json
Accept: application/json

{
  "condition": {"and": [{"term": "交換札"}, {"not": {"term": "廃止"}}]},
  "fields": ["heading", "body"],
  "methods": {"exact": 1, "partial": 0.5},
  "limit": 20
}
```

検索にヒットした文書は、利用者に有効なハンドルがあれば同じ値と期限を返します。未発行または期限切れなら参照用のハンドルを発行します。検索直後に期限が切れた場合は、結果の `hits[].entry.key` または `node_hits[].document_key` を `POST /api/v1/external/handles` に渡すと、同じ文書を再度参照できます。[ハンドルの契約](external-api.md#取得したハンドルを使う)

## 操作の使い分け

| メソッド | 操作 |
| --- | --- |
| `HEAD` | 画面や文書ダウンロードのヘッダーを確認する。文書の取得権は消費しない。[文書転送](document-transfer.md#ブラウザー-api) |
| `GET` | 前方一致検索、ハンドル詳細、周辺関係、メタデータ、SSDF、ノード一覧・単体、見出しの節、エクスポート、トークン・接続の一覧。周辺関係のホップ範囲や取得件数はURLで指定する。 |
| `QUERY` | JSONの条件式、検索方式の重み、起点文書などを指定する詳細検索。 |
| `OPTIONS` | 検索で使えるメソッドと本文形式を確認する。外部検索は認証不要で `Allow: QUERY, OPTIONS` と `Accept-Query: application/json` を返す。 |
| `POST` | Pageの作成、ハンドルの発行、ノード仮IDの予約、トークン・委任の発行。OAuthの同意・コード交換・更新・標準失効と、MCPのJSON-RPC呼び出しにも使用する。 |
| `PATCH` | 文書の指定項目の更新、ノード集合への挿入・置換。一括編集で版が競合した場合は `409`、確定済みの同一要求の再送には保存済みの結果を返す。 |
| `DELETE` | 所有する個人用トークンを失効させる、またはOAuth接続を解除する。 |

Cloudflareを使う配備では、公開ホストから対応メソッドを確認し、検証CLIで実際に本文付き検索を送ります。「API設定」の「API検証」でHTTPを選んでも試せます。[Cloudflare経由の確認手順](verify-external-api.md#cloudflare経由で検索を確認する)
