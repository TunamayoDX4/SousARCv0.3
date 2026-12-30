# MCPからBookを検索する

MCPクライアントでBookを検索するには、閲覧権限のあるアカウントで委任トークンを発行し、そのトークンをクライアントに渡します。委任先は指定したBookの閲覧可能な文書を検索できます。

## 委任トークンを発行する

ブラウザーでSousARCにログインします。ログイン先の公開HTTPSオリジンと、検索するBookのUUIDを確認してください。

以下はローカル環境のBash、`curl`、`jq`を使う例です。`SOUSARC_ORIGIN`は`auth.public_origin`の値に合わせます。[指定パスでの公開](public-url.md)では `SOUSARC_PUBLIC_URL` に末尾の / を除いた公開 URL を入れます。Origin ヘッダーには引き続き `SOUSARC_ORIGIN` を使います。公開サーバーがシステムで信頼済みの証明書を使っている場合は、`TLS_ARGS=()`にします。`SOUSARC_BOOK`の例はスプライトのサンプルBookです。

```bash
SOUSARC_ORIGIN='https://localhost:8443'
SOUSARC_PUBLIC_URL="$SOUSARC_ORIGIN"  # 指定例 "$SOUSARC_ORIGIN/sousarcv3"
SOUSARC_BOOK='01a1cdde-1b0b-7a36-8d65-29143df2e2f1'
TLS_ARGS=(--cacert .sousarc/dev/etc/sousarc/content/tls/public-ca.pem)

read -r -s -p 'ログイン中の __Host-sousarc-session の値: ' SOUSARC_SESSION
printf '\n'
SOUSARC_MCP_TOKEN=$(
  printf 'Cookie: __Host-sousarc-session=%s\n' "$SOUSARC_SESSION" |
    curl --fail-with-body --silent --show-error "${TLS_ARGS[@]}" \
      --header @- \
      --header "Origin: $SOUSARC_ORIGIN" \
      --header 'X-Sousarc-CSRF: 1' \
      --header 'Content-Type: application/json' \
      --data "$(jq -nc --arg book "$SOUSARC_BOOK" '{book:$book}')" \
      "$SOUSARC_PUBLIC_URL/api/v1/search/delegations" |
    jq -er '.token'
)
unset SOUSARC_SESSION
```

ブラウザーの開発者ツールで、ログイン先のCookie `__Host-sousarc-session`の値を確認し、プロンプトで入力します。発行に成功するとHTTP 201で`token`と`expires_at`が返ります。`expires_at`はUnix秒で、発行から最長15分、かつ元のセッションの期限以内です。MCPクライアントに登録する資格情報は`token`です。

## 接続して検索する

クライアントをStreamable HTTPで`$SOUSARC_PUBLIC_URL/api/v1/mcp`に接続すると、`tools/list`で`search`を取得できます。各POSTに`Authorization: Bearer <token>`を付けます。次の例は、初期化と検索までのやり取りを順に実行します。

```bash
sousarc_mcp() {
  printf 'Authorization: Bearer %s\n' "$SOUSARC_MCP_TOKEN" |
    curl --fail-with-body --silent --show-error "${TLS_ARGS[@]}" \
      --header @- \
      --header 'Content-Type: application/json' \
      --header 'Accept: application/json, text/event-stream' \
      "$@" "$SOUSARC_PUBLIC_URL/api/v1/mcp"
}

sousarc_mcp --data '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"curl","version":"1"}}}'

MCP_VERSION_HEADER='MCP-Protocol-Version: 2025-11-25'
sousarc_mcp --header "$MCP_VERSION_HEADER" \
  --data '{"jsonrpc":"2.0","method":"notifications/initialized"}'
sousarc_mcp --header "$MCP_VERSION_HEADER" \
  --data '{"jsonrpc":"2.0","id":2,"method":"tools/list"}'
sousarc_mcp --header "$MCP_VERSION_HEADER" \
  --data '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"search","arguments":{"query":"スプライト","fields":["title"],"limit":5,"explain":true}}}' |
  jq '.result.structuredContent // .result // .error'
```

`notifications/initialized`の応答は本文のないHTTP 202です。通常の要求にはJSONの応答が返ります。対応プロトコルは`2025-11-25`と`2025-06-18`です。継続的なSSE接続を開くGETにはHTTP 405が返ります。 [MCPの通信仕様](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)

検索結果の`result.structuredContent`には、権威APIの検索と同じ`hits`と`incomplete`が入ります。`result.content[0].text`からも同じJSONを読み取れます。検索条件や方式は[汎用検索の契約](search.md)を参照してください。`book`と`workshop`は検索引数から省略します。距離で順位を調整する場合は、`context.active_documents`に文書UUIDの配列、`context.anchor_page`に起点のページUUIDまたは`null`を指定できます。距離の計算には委任範囲で閲覧できる文書が使われます。`context.weights`の`parent`、`child`、`tag`、`link`には0〜10の整数を指定でき、指定した種類をたどらない場合は0にします。

表の ID・表示名・説明だけを検索するには `fields: ["table"]` を指定します。たとえば `condition: {"and":[{"term":"月影"},{"not":{"term":"廃止"}}]}` は同じ表の中で判定され、一致する表ごとに1件返ります。結果の `anchor` は表キー、`snippet` は一致した属性の抜粋です。複数フィールドの検索では文書ごとに結果を返します。

文書に表示される参照先の語や計算結果を含めるには、`search` の `arguments` に `"resolution":"resolved"` を加え、`fields` に `body` を含めます。省略時は原文を検索します。検索専用トークンは委任された Book の文書だけを展開できます。`reference_key` は利用側の挿入位置を示します。[参照を展開して検索](search.md#参照を展開して検索)

## 認証エラーを確認する

- 発行時のHTTP 401はブラウザーセッション、HTTP 403は`Origin`と`X-Sousarc-CSRF: 1`を確認してください。
- HTTP 404は、指定したBookを発行元アカウントで現在閲覧できるか確認してください。委任トークンの使用時にも閲覧権限を照合します。
- `$SOUSARC_PUBLIC_URL/api/v1/mcp`でHTTP 401が返った場合は、ログインして新しい委任トークンを発行してください。ログアウト、セッションの失効、トークンの期限切れ、権威プロセスの再起動でトークンは使えなくなります。
- 発行時のHTTP 429は、保持できる委任数の上限に達しています。トークンの有効期限を過ぎてから再度発行してください。
- HTTP 200でも`result.isError`が`true`の場合は、`result.content[0].text`を確認して検索引数を修正してください。
- 検索結果のJSONが8 MiBを超えると、MCPは内部エラーを返します。`limit`を下げるか、検索条件を絞ってください。

委任は発行した権威プロセスで有効です。複数の権威プロセスを使う構成では、発行と検索のリクエストを同じプロセスに送ります。操作後は`unset SOUSARC_MCP_TOKEN`でシェルの変数を消去できます。

## テストを実行する

セッションの失効、Book範囲の制約、権威APIとの検索結果の一致を確認します。

```bash
cargo test -p sousarc-auth search_delegation
cargo test -p sousarc-authority mcp::tests
```
