# ユーザオプションと連携管理

「オプション」は閲覧中の文書の上に設定窓を開く。プロフィール設定、認証設定、API設定を切り替え、子項目から対応する見出しに移動できる。認証設定の「各種トークン・連携一覧」は、現在有効なPAT、OAuth接続、検索専用の短期MCP委任を対象にする。

## ブラウザーセッション用管理API

すべての経路は `/api/v1/auth` 配下に置く。書き込みでは本人のセッション、同一Origin、`X-SousARC-CSRF: 1` を照合する。

| 経路 | 入出力 |
| --- | --- |
| `GET /integrations?cursor=…` | `{items, next_cursor?, total, revision}`。有効な連携を1ページ25件で返す。totalは全ページの有効件数。revisionは確認した集合に結び付く不透明な文字列。 |
| `GET /integrations/{kind}/{id}` | 本人の連携詳細を1件返す。現アカウント世代の期限切れPATも発行済一覧から確認できる。終了した接続や他の所有者には404を返す。 |
| `POST /integrations/revoke` | `{"items":[{"kind":"pat","id":"…"}]}` または `{"all":true,"revision":"…"}` を受け、`{"revoked":件数}` を返す。全件操作はその版の有効集合のみを対象にする。確認後に集合が変わった場合は409 `stale_cursor` を返す。 |
| `POST /api-tokens` | 従来の発行入力に任意の `replaces_id` を追加する。再発行元は本人のPATであることを確認する。旧PATは手動で失効でき、新PAT詳細と発行済一覧には再発行元のIDを含める。 |
| `GET /options` | `api_verifier_protocols` に `http`・`mcp` の有効な方式を設定順で返す。 |

連携の参照は `{kind, id}`。kindは `pat`、`oauth`、`mcp_delegation`。idは公開用のUUIDv7。各項目はこの参照に `name, target, read, write, expires_at` を加える。targetは既存のBook・Workshop型、期限はUnix秒。OAuthには `client_id, resource` を、再発行したPATには `replaces_id` を含める。資格情報を複数の用途で使えても1行とする。

## 検証方式

```toml
[auth.api_verifier]
enabled = ["http", "mcp"]
```

項目を省略するとHTTPとMCPの両方、空配列では検証画面を非表示とする。設定の適用先はGUI。HTTPの操作は開発者が定義に追加する。MCPは接続先が `tools/list` で返す入力スキーマを参照し、選択したツールにJSON引数を渡す。秘密値はAPI設定を表示している間だけメモリに保持する。
