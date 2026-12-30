# 文書索引と閲覧セッション

読み取りを許可した個人用APIトークン（PAT）の発行時に `sessions: true` を指定すると、同じPATから複数の閲覧セッションを開始できます。RESTとMCPが現在地を共有します。新規・再発行のPAT名には半角英数字と `-._~` を1〜80文字使えます。既存PATのセッション権限は無効です。

## MCPでBookから子Pageへ移動する

「オプション」→「API設定」→「発行済APIトークン一覧」で対象のBookを選び、「読み取り」と「閲覧セッション」にチェックを入れて発行します。「検証に使う」からMCPのツール一覧を取得すると、次の操作を試せます。以下の山括弧の値は、実際の応答またはBookのUUIDに置き換えてください。

| 順 | ツール | 引数 |
| --- | --- | --- |
| 1 | `manage_session` | `{"action":"create"}` |
| 2 | `move_cursor` | `{"session_code":"<code>","action":"open","key":"<BookのUUID>","base_revision":0}` |
| 3 | `get_handle` | `{"session_code":"<code>"}` |
| 4 | `get_index` | `{"session_code":"<code>","levels":"1..=3"}` |
| 5 | `list_document_relations` | `{"session_code":"<code>","relation":"children"}` |
| 6 | `move_cursor` | `{"session_code":"<code>","action":"first_child","base_revision":1}` |
| 7 | `move_cursor` | `{"session_code":"<code>","action":"parent","base_revision":2}` |

手順1の `structuredContent.session_code` を手順2以降で使います。手順3で現在のBookのタイトルとハンドルを確認できます。手順5では同じ応答の `content` にMarkdownの一覧、`structuredContent.items` にツリー順の子Pageが入ります。手順6で先頭の子Pageに移り、手順7でBookに戻ります。並行して操作するクライアントは、直前の移動結果の `revision` を次の `base_revision` に指定します。競合したら `manage_session` の `action:"status"` で現在地と版を取得できます。

現在地から検索するには、`search` に `{"session_code":"<code>","query":"調べたい語"}` を渡します。別の場所を開くには `scope:"global"` で検索し、選んだ結果の `document_handle` を `move_cursor` の `action:"open"` と `handle` に渡します。調査を並行して進めるときは、同じトークンでもう一度セッションを作成できます。1トークンで同時に32件まで利用でき、各セッションは戻る履歴と進む履歴をそれぞれ最大64件保持します。使い終えたセッションは `manage_session` の `action:"close"` とコードで終了できます。

## 位置を保存して読む

公開 URL に `/api/v1/external` を付けた基点で REST を使います。MCP は同じ公開 URL に `/api/v1/mcp` を付けて POST します。[指定パスで公開](public-url.md)する場合、たとえば `/apps/arc/` では `POST /apps/arc/api/v1/external/sessions` でセッションを作り、`POST /apps/arc/api/v1/mcp` で同じ現在地を参照できます。セッションの操作には発行元の Bearer トークンを指定します。

閲覧履歴は配置ごとに分かれます。配置パスを変更したら、新しい入口で閲覧セッションを作成してください。直下に戻すと、同じ有効な PAT で期限内の直下のセッションを再開できます。

| REST | MCP | 動作 |
| --- | --- | --- |
| POST /sessions | manage_session(action=create) | 本文を省略するか、任意の idle_seconds をJSONで指定する。201で空の現在地、revision=0、サーバー生成の session_code を含む状態を返す |
| GET /sessions | manage_session(action=list) | このPATの有効なセッション一覧 {sessions:[…]}。一覧取得では期限を延長しない |
| GET /sessions/{code} | manage_session(action=status, session_code) | 現在地、revision、戻る・進むの可否、無操作期限（Unix秒） |
| DELETE /sessions/{code} | manage_session(action=close, session_code) | セッションと履歴を破棄。RESTの成功応答は204 |
| PATCH /sessions/{code}/cursor | move_cursor(session_code, action, base_revision, …) | open、first_child、parent、back、forward。成功時は新しい状態 |
| GET /sessions/{code}/current | get_handle(session_code) | 現在の文書をハンドル・スニペット付きで読む |
| GET /sessions/{code}/current/{index,relations,export,nodes,section} | get_index、list_document_relations、get_document、list_nodes、get_section | 現在の文書を対象にする。節の取得で `heading`・`heading_id`・`occurrence` を省略すると、現在地に設定した見出しを使う |
| GET /sessions/{code}/current/nodes/{n} | get_node | 現在の文書からノードキーで部分木を取得する |
| QUERY /sessions/{code}/search | search(session_code, scope, …) | 既存の検索JSONに任意のscopeを追加。documentは現在の文書、subtreeはその文書と可視の子孫Page、globalは委任範囲全体。セッション検索の既定はsubtree |
| OPTIONS /sessions/{code}/search | — | 認証なしの204で検索メソッドと本文形式を返す |

`open` は文書の `key`（UUID）、`url`、`handle` のどれか一つと任意の `heading_id` を受け取ります。索引の `sarcdoc:<UUID>#<アンカー>` も指定できます。成功した移動は revision を進めます。古い base_revision は409、現在地が空で現在地が必要な操作も409、移動先がない場合は404です。検索や索引の取得で現在地は動きません。現在地の親または最初の子Pageに移動すると、見出し指定は解除されます。範囲外の文書を現在地・履歴に基づく応答へ含めません。

`relation=children` は直属の可視Pageを文書ツリー順に返します。指定できる最大距離は1ホップで、先頭項目が first_child の移動先です。応答の current は文書の key、kind、title、handle と、該当する場合は snippet、heading_id と node_handle を含みます。セッションコードの形式は `PAT名:Base64URL乱数` です。

権威サーバーの `[authority]` 節で `session_idle_seconds`（既定86400）と `session_max_idle_seconds`（既定604800）を設定します。どちらも正の整数で、既定値は上限以下にします。各セッションの期限は、そのコードで最後に成功した操作から数え、PATの期限を越えません。期限切れは404として扱い、期限索引を使って記録と履歴を回収します。

## 索引と出力形式

`GET /documents/{handle}/index` または `get_index` で、SSDF本文の見出しを文書順に取得します。JSONは `{items,total,next_cursor?}`。1ページ50見出しです。各項目は `heading_id,parent_id,level,depth,title,node_handle,href` を持ちます。levels に H1〜H6 の数値範囲（例 2、1..=3、2..4、..=3、3..）を指定できます。省略時は全レベルです。ページ送りでは同じ文書・版・範囲の cursor を渡します。改版後は409を受けて先頭から取得します。get_sectionでは heading と occurrence の代わりに heading_id を指定できます。

MCPの本文・節・ノードは既定でMarkdown、検索・索引・一覧・現在地はMarkdownと構造化JSONを返します。format には markdown、text、json、json_markdown を指定できます。本文・節・ノードの `json_markdown` では、Markdown本文に加えて、解決した文書のUUID、ハンドル、版を `structuredContent` から取得できます。HTML出力も利用できます。RESTの索引は既定がJSONで、format=markdown または text も指定できます。RESTの文書 export は既定がMarkdownです。

現在地の文書・節・ノードを閲覧形式で読むと、既定で[参照と関数を展開](external-api.md#参照と関数セルを展開して読む)します。`GET /sessions/{code}/current/export?resolution=source` は式と参照の印を含む Markdown を返します。構造を読む JSON は原文です。

現在地の本文、節、ノードにも [`annotated`](document-api-contract.md) を使えます。例えば `GET /sessions/{code}/current/export?format=annotated&part=node&node={n}` と MCP の `get_node` に `{"session_code":"<code>","node":"<n>","format":"annotated"}` を渡す操作は同じノードを選びます。`expected_revision` には文書の版を使います。現在地の移動に使うセッションの `base_revision` とは別の値です。画像のリンクには取得時の文書ハンドル・版・挿入位置が入り、現在地を動かしても参照先は変わりません。

RESTの索引をMarkdownまたは平文で読む場合は、応答ヘッダー `X-SousARC-Total` で対象件数、`X-SousARC-Next-Cursor` で次ページを確認できます。

## 索引とMCPサーバーの実装

SousARC v0.2（`e83d23b5`）では、`crates/sousarc-mcp/src/lib.rs` の `document_index_tool` が `document_get(part="index")` の結果を組み立て、見出しリンクを文書順に50件ずつ返します。v0.3でも見出し単位でページを区切ります。見出しのUUIDは文書UUIDとSSDFに保存した8バイトのアンカーから生成します。同じ文書で見出しの題名や順番が変わっても、アンカーが維持されれば同じUUIDでその節を開けます。[SSDFの索引と出力](../../crates/ssdf/src/external.rs)

公開MCPはRust SDK `rmcp 3.12.1` のStreamable HTTPを使い、各POSTでBearerを照合します。対応するプロトコル版は `2025-11-25` と `2025-06-18` です。MCP接続を張り直しても、保存された現在地は同じPATと `session_code` で読み出せます。RESTとMCPの読み取りは、同じ文書・権限・版の取得処理を通ります。[共通の取得処理](../../crates/content/src/external/operations.rs) · [MCPの通信処理](../../crates/mcp/src/transport.rs) · [MCPの通信仕様](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports) · [ツール応答の仕様](https://modelcontextprotocol.io/specification/2025-11-25/server/tools)
