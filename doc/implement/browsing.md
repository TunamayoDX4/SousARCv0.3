# 文書索引と閲覧セッション

読み取りを許可した個人用APIトークン（PAT）の発行時に `sessions: true` を指定すると、同じPATから複数の閲覧セッションを開始できます。RESTとMCPが現在地を共有します。新規・再発行のPAT名には半角英数字と `-._~` を1〜80文字使えます。既存PATのセッション権限は無効です。

## 位置を保存して読む

公開RESTの基点は `/api/v1/external` です。MCPでは `POST /api/v1/mcp` に対して対応するツールを呼びます。セッションに触れるときは発行元のBearerも指定します。

| REST | MCP | 動作 |
| --- | --- | --- |
| POST /sessions | manage_session(action=create) | 任意の idle_seconds。空の現在地と revision=0、サーバー生成の session_code を含む状態を返す |
| GET /sessions | manage_session(action=list) | このPATの有効なセッション一覧 {sessions:[…]}。一覧取得では期限を延長しない |
| GET /sessions/{code} | manage_session(action=status, session_code) | 現在地、revision、戻る・進むの可否、無操作期限（Unix秒） |
| DELETE /sessions/{code} | manage_session(action=close, session_code) | セッションと履歴を破棄 |
| PATCH /sessions/{code}/cursor | move_cursor(session_code, action, base_revision, …) | open、first_child、parent、back、forward。成功時は新しい状態 |
| GET /sessions/{code}/current | get_handle(session_code) | 現在の文書をハンドル・スニペット付きで読む |
| GET /sessions/{code}/current/{index,relations,export,nodes,section} | get_index、list_document_relations、get_document、list_nodes、get_section | 現在の文書を対象にする。get_nodeにもsession_codeを指定できる |
| QUERY /sessions/{code}/search | search(session_code, scope, …) | 既存の検索JSONに任意のscopeを追加。documentは現在の文書、subtreeはその文書と可視の子孫Page、globalは委任範囲全体。セッション検索の既定はsubtree |

`open` は文書の `key`（UUID）、`url`、`handle` のどれか一つと任意の `heading_id` を受け取ります。索引の `sarcdoc:<UUID>#<アンカー>` も指定できます。成功した移動は revision を進めます。古い base_revision は409、現在地が空で現在地が必要な操作も409、移動先がない場合は404です。検索や索引の取得で現在地は動きません。現在地の親または最初の子Pageに移動すると、見出し指定は解除されます。範囲外の文書を現在地・履歴に基づく応答へ含めません。

`relation=children` は直属の可視Pageを文書ツリー順に返します。先頭項目が first_child の移動先です。応答の current は文書の key、kind、title、handle と、該当する場合は snippet、heading_id と node_handle を含みます。セッションコードの形式は `PAT名:Base64URL乱数` です。

権威サーバーの `[authority]` 節で `session_idle_seconds`（既定86400）と `session_max_idle_seconds`（既定604800）を設定します。どちらも正の整数で、既定値は上限以下にします。各セッションの期限は、そのコードで最後に成功した操作から数え、PATの期限を越えません。期限切れは404として扱い、期限索引を使って記録と履歴を回収します。

## 索引と出力形式

`GET /documents/{handle}/index` または `get_index` で、SSDF本文の見出しを文書順に取得します。JSONは `{items,total,next_cursor?}`。1ページ50見出しです。各項目は `heading_id,parent_id,level,depth,title,node_handle,href` を持ちます。levels に H1〜H6 の数値範囲（例 2、1..=3、2..4、..=3、3..）を指定できます。省略時は全レベルです。ページ送りでは同じ文書・版・範囲の cursor を渡します。改版後は409を受けて先頭から取得します。get_sectionでは heading と occurrence の代わりに heading_id を指定できます。

MCPの本文・節・ノードは既定でMarkdown、検索・索引・一覧・現在地はMarkdownと構造化JSONを返します。format には markdown、text、json、json_markdown を指定できます。文書・ノードのHTML出力も利用できます。RESTの索引は既定がJSONで、format=markdown または text も指定できます。RESTの文書 export は既定がMarkdownです。

RESTの索引をMarkdownまたは平文で読む場合は、応答ヘッダー `X-SousARC-Total` で対象件数、`X-SousARC-Next-Cursor` で次ページを確認できます。
