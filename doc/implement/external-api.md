# 文書の外部API

公開HTTPSの文書APIは `/api/v1/external`、MCPは `/api/v1/mcp` です。権威サーバーが操作ごとに利用者と対象のBook・Workshopを確認し、コンテンツサーバーが利用者別の文書ハンドルを保存します。[OpenAPI仕様](external-api.openapi.json) · [旧クライアントの移行手順](external-api-methods-draft.md) · [文書索引と閲覧セッション](browsing.md)

このページの HTTP パスは直下配備の例です。[指定パスで公開する](public-url.md)場合、通常のパスの先頭に配置パスを付けます。たとえば `https://www.tmdx4-lab.jp/sousarcv3/` の REST 基点は `https://www.tmdx4-lab.jp/sousarcv3/api/v1/external`、MCP は `https://www.tmdx4-lab.jp/sousarcv3/api/v1/mcp` です。REST の画像の `uri` と `stored_uri` には既に配置パスが含まれています。MCP の `sousarc://` は変わりません。

## 検索結果から本文を読む

1. 利用者メニューの「オプション」→「API設定」→「発行済APIトークン一覧」で「新規発行」を開き、対象のWorkshopまたはBookと「読み取り」を選んでトークンを発行します。「検証に使う」を押すと、そのトークンで同じ画面から要求を送れます。
2. HTTPクライアントから使う場合は、各要求に `Authorization: Bearer <token>` を付けます。`Bearer` の大文字小文字は区別せず、トークンの前には半角空白を1個以上置きます。JSONを送る要求には `Content-Type: application/json` を付けます。
3. `QUERY /api/v1/external/search` に次のJSONを送ります。サンプルBookでは、通貨を説明するPageの表セルが `node_hits` に含まれます。

```json
{"query":"受け取るもの","fields":["body"],"methods":{"exact":1},"preprocess":"identity"}
```

4. `node_hits` の同じ項目から `document_handle` と `node_handle` を取り、`GET /api/v1/external/documents/{document_handle}/nodes/{node_handle}` に渡します。応答にはセルのキーと子ノードが含まれます。`GET /api/v1/external/documents/{document_handle}/export?format=markdown` で文書全体も読めます。端末での一括確認と書き込み例は検証ツールの手順を参照してください。[HTTPS検証ツール](verify-external-api.md)

## HTTP操作

ブラウザーの「オプション」→「API設定」→「API検証」で検証方式を「HTTP」にすると、下表の全操作を選んで送信できます。「周辺関係の取得」では関係の種類を選び、必要に応じて「ホップ数（任意）」に `3` や `2..=3` を入力します。次のページを読むときは、取得条件を保ったまま応答の `next_cursor` を「カーソル（任意）」に貼り付けます。「ハンドル詳細の取得」では、参照先の文書とハンドルの有効期限を確認できます。

次のパスはすべて `/api/v1/external` からの相対パスです。`h` は文書ハンドル、`n` は文書内のノードキーです。UUIDは小文字でハイフンを含むUUIDv7を指定します。文書の指定には、配置パスを含む公開入口の `/?read=…`（例 `https://www.tmdx4-lab.jp/sousarcv3/?read=…`） または `sarcdoc:<uuid>` が使えます。HTTPS の閲覧 URL は `read` を1つだけ指定し、見出しの断片は省きます。

REST の未知の経路は `404` と `{"error":"not_found"}` を返します。既知の経路で未対応のメソッドを使うと `405` になります。

| 操作 | 要求と応答 |
| --- | --- |
| POST /handles | JSONの Locator（url、またはkeyと任意のkind・workshop_key・book_key）。{handle,key,revision,expires_at} |
| GET /handles/{h} | ハンドルの有効期限と参照先文書のサマリ。読み取り権限が必要 |
| GET /documents/{h}/relations | relation で指定した周辺文書のハンドル・サマリ。[関係の種類と返却項目](#周辺関係の取得) |
| GET /ssdf、GET /documents/{h}/ssdf | Locatorをクエリで指定、またはハンドルを指定。名前付きMessagePack、本文未作成は204 |
| GET /documents/{h}/metadata | DocumentHeaderにrevisionを追加したJSON |
| GET /documents/{h}/nodes、GET /documents/{h}/nodes/{n} | JSONの一覧 `{nodes:[…]}`、またはキーを保持したSSDF部分木。一覧で `heading` を指定すると、名前が完全に一致するすべての節と配下のノードを文書順に返す。 |
| GET /documents/{h}/section | `heading` の完全一致と出現順 `occurrence`（既定1）、または索引が返す `heading_id` で節全体を取得。既定はJSONで、Markdown・HTML・平文・annotatedも指定できる。 |
| GET /documents/{h}/index | 見出しを文書順に50件ずつ取得。[索引と出力形式](browsing.md#索引と出力形式) |
| GET /documents/{h}/export | format=markdown（既定）/html/json/text/annotated、part=document（既定）/metadata/node。part=nodeではnodeにキーを指定。annotatedではmetadataを指定できない。閲覧形式で文書・ノードを読むときは `resolution=resolved`（既定）または `source`。 |
| QUERY /document-exports | 起点または複数のハンドルを指定して、順序付きの Markdown と診断を取得。サーバーと認証情報の両方で許可が必要。[利用例](#文書の一括取得) |
| GET /documents/{h}/images/{n} | 画像を挿入したノードのキーと文書の版 `revision` を指定。応答は画像本体。`variant=vision`（既定）または `stored`。文書と画像の読み取り権限が必要 |
| OPTIONS /search | 認証不要。204。Allow: QUERY, OPTIONS と Accept-Query: application/json を返す。 |
| QUERY /search | SearchRequest に任意の `resolution` を指定。hits[].document_handle、node_hits[].{document_key,document_handle,node_handle,field,snippet,score}、incomplete |
| POST /pages | {parent_handle,request_id,id,title,body,…}。CreatePageと同じデータを親のハンドルで指定し、成功時は200でSaveReceiptとdocument_handleを返す。 |
| PATCH /documents/{h} | 既存UpdateDocumentと同じJSON。request_id、base_revision。戻りはSaveReceipt |
| POST /documents/{h}/node-reservations | {request_id,count} → {temp_ids:[…],expires_at}。仮IDの期限は15分 |
| PATCH /documents/{h}/nodes | {request_id,base_revision,operations:[…]} → {revision,node_keys:{仮ID:正式キー}}。各操作は {op:"insert",target,position:"before"/"after"/"first_child"/"last_child",node} または {op:"replace",target,node}。新ノードの key、節の anchor、表の header.metadata.key に予約した仮IDを置ける。未指定の新しいキーはサーバーが補い、置換対象のキーは引き継ぐ。 |

予約は利用者・委任・文書に束縛し、確定済み要求の再送は同じ結果を返す。409は版または要求IDの競合。文書ハンドルは正常利用の最終時刻から7日間有効で、検索結果に含めるときは有効なハンドルとその期限を再利用し、未発行・期限切れなら発行する。長期参照にはUUID・URLを使用する。メタデータだけが一致した検索結果のノード配列は空になる。既存のCookie検索は `QUERY /api/v1/search?include_handles=true` で拡張結果を指定する。セッションを許可したPATが使える `/sessions` 以下の操作は、[位置を保存して読む手順](browsing.md#位置を保存して読む)を参照。

外部のWorkshop委任はその工房に所属する文書、Book委任はそのBookに所属する文書を対象にする。Global Tagは工房を持たない。既存のブラウザセッション検索ではログイン利用者の可視集合を使う。読み取り権限を持たない書き込みトークンでも、編集できる対象をURL・UUIDから解決し、ハンドルと編集版を取得できる。

### 参照と関数セルを展開して読む

[インライン関数とブロック関数](body-functions.md#共通の契約)にも同じ解決指定が使えます。原文の取得と置換には領域キーを指定します。個々の出力キーは `result` と出力単位の輸出で使います。出力内容や計算時の診断は書き込めません。

閲覧用の文書・節・ノードは、通常の取得で[文書参照](document-references.md)と式を展開します。対象は Markdown、HTML、平文、annotated、MCP の json_markdown です。全文の Markdown は題名と本文で構成し、題名と同じ先頭の大見出しを重ねません。概要などはメタデータから取得してください。

以前の既定のように式と参照位置を読みたい場合は `resolution=source` を指定します。依存する文書を取りに行かず、式と参照位置の印を表示します。正確な出力キー・型・範囲は JSON または SSDF で読みます。REST の節は形式省略時に構造を表す JSON、MCP の節は Markdown です。閲覧セッションの現在地でも同じ規則です。

```http
GET /api/v1/external/documents/{h}/export
GET /api/v1/external/documents/{h}/export?resolution=source
GET /api/v1/external/documents/{h}/section?heading_id={id}&format=markdown
GET /api/v1/external/documents/{h}/export?part=node&node={n}&format=text
GET /api/v1/external/sessions/{code}/current/export?resolution=resolved&format=annotated
```

MCP では `tools/call` の `params` を次のように指定します。`handle` には検索などで得た利用側の文書ハンドルを入れます。

```json
{"name":"get_document","arguments":{"handle":"…","resolution":"resolved","format":"annotated"}}
```

- Markdown では輸入・取寄の本文を挿入位置にそのまま差し込みます。目次は見出しへの階層リンク、スニペットは出典付きの抜粋、関数セルは計算結果になります。
- [部分参照](reference-v13.md)も展開します。行や矩形は元の表で計算して切り出し、実セルや文字範囲は段落・通常セルの挿入位置に表示します。通常セルの値を使う式も展開後の値で評価します。[REST と MCP での比較](../../web/tests/e2e/external-api.spec.ts#L1151)
- 「参照元」と「参照の健全性」の照会は Web のログイン中に限ります。
- 展開した `annotated` では、既定で折りたたみの中身を省きます。その中だけにある参照は取得せず、出典や診断にも含めません。`expand_collapses=true` を指定すると、折りたたみ内も展開します。[REST と MCP の比較試験](../../web/tests/e2e/external-api.spec.ts#L980)
- `annotated` では展開した本文に加え、`sources` に `node_handle`、`document`、`title`、任意の `anchor`、`diagnostics` に `node_handle` と `issue` が入ります。取得不能な文書の題名や ID は出典に含まれません。画像リンクの発行には元文書と画像の権限が必要です。`images=links` で返る `uri`・`stored_uri` は元文書のハンドル、版、画像位置を含みます。展開先の `node_handle` は表示用なので、取得には応答内の URI をそのまま使います。
- 元文書は利用者とトークンの両方が読める範囲に限ります。途中で版が変わると HTTP 409（`revision_conflict`）になります。古い結果を捨て、文書全体を取得し直してください。
- 構造取得の JSON・メタデータに `resolution=resolved` を指定すると HTTP 400 になります。SSDF と編集には原文を使います。展開後の一時的なキーは編集に使えません。編集には原文のキーを使ってください。

[検索](search.md#参照を展開して検索)の既定は原文です。展開結果を検索するには `QUERY /api/v1/external/search` の JSON 本文または MCP `search` の引数で `"resolution":"resolved"` を指定します。参照内の一致には `hits[].reference_key` が付き、`node_hits[].node_handle` も利用側の挿入位置を指します。

### 文書の一括取得

[利用条件と出力形式](document-export.md)を確認してから、HTTP は `QUERY /api/v1/external/document-exports`、MCP は `get_documents` に次のいずれかの JSON を渡します。検索やハンドル解決で取得した値に置き換えます。

```json
{"root_handle":"AAAAAAAAAAE"}
```

```json
{"handles":["AAAAAAAAAAE","AAAAAAAAAAI"],"resolution":"source"}
```

起点を指定した場合は Book または Page 自身と配下の Page を順に返します。個別に指定した場合はその順に返します。省略による全件取得はできません。参照先は利用側の本文にだけ現れます。出力対象は256件以内です。診断があっても通常は成功し、厳格に失敗させる場合だけ `"strict":true` を追加します。HTTP では 422 と修正箇所、MCP ではツールエラーが返ります。版が変わったら最初から読み直し、容量の上限を超えた場合は対象を絞ります。

<a id="ssdf-v9v13-の表"></a>
<a id="ssdf-v9v14-の表"></a>
### SSDF v9〜v15 の表

全文の取得では `schema_version` が 9〜15 の本文が返ります。新規作成・本文保存は 10 を基本とし、`metadata.exports` や `block_reference` には 11 以上、[式言語2](table-functions.md)には 12 以上、[表と本文の部分参照](reference-v13.md)や `inline_reference` には 13 以上、[本文関数](body-functions.md)や式言語3、出力ごとの輸出には 14 以上、式言語4には 15 を使います。全文の書き込みでは全永続キーを指定します。既存の本文より古い形式の全文で置換すると 400 を返します。表の構造は[SSDF v9 の表と移行](table-v9.md)を参照してください。

```json
{
  "type": "table",
  "header": {
    "metadata": {
      "key": "AAAAAAAAAAE",
      "id": "moon_1",
      "display_name": "月の名前",
      "description": "観測用の呼び名"
    },
    "settings": {}
  },
  "body": {
    "rows": [
      {"type":"table_row","key":"AAAAAAAAAAI","cols":[
        {"type":"table_cell","key":"AAAAAAAAAAM","rowspan":2,"colspan":2,"children":[
          {"type":"text","key":"AAAAAAAAAAU","text":"月影"}
        ]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","key":"AAAAAAAAAAY","cols":[{"type":"dummy","count":2}]}
    ]
  }
}
```

表の識別子は `header.metadata.key` に保存します。表の `header.metadata`、`header.settings`、`body.rows`、行の `cols` は必須です。セルの `children` はインライン配列です。空セルは `[]` にします。実セルの幅・高さは `colspan`・`rowspan`（省略時1）で示し、結合が覆う残りの座標は行ごとにまとめた `dummy` の `count` で表します。dummy にキーやノードハンドルはありません。

部分編集では、表の `first_child`・`last_child` は `body.rows`、行では `cols`、実セルでは `children` を対象にします。行・実セル・段落などの `before`・`after` は該当する配列内での挿入位置です。仮IDは表の metadata.key、行・実セル・段落・画像・インラインの key に指定できます。置換では対象のキーを引き継ぎ、置換部分木の既存キーを再利用できます。バッチ終了時に本文全体の結合座標、キーの一意性、セルの内容を検証し、不正な要求には400を返します。例えば表に1行を追加する操作は次の形式です。

```json
{"op":"insert","target":"AAAAAAAAAAE","position":"last_child","node":{
  "type":"table_row","cols":[
    {"type":"table_cell","children":[]},
    {"type":"table_cell","children":[]}
  ]
}}
```

検索で表の ID・表示名・説明を対象にするときは `fields: ["table"]` を指定します。条件は同じ表内で評価され、表ごとに1件返ります。結果の anchor と node_handle は表キーです。表フィールドの重みは0.5です。他のフィールドを混ぜた検索は文書単位です。セルの文字と読みは `body` として検索され、ノード一致には実セルのキーを使います。

### 色や折りたたみを確認しながら読む

`GET /api/v1/external/documents/{h}/export?format=annotated` は本文の Markdown と一緒に、文字色・背景色を `styles`、折りたたみの見出しを `collapses`、画像の挿入位置を `images` に返します。表で同じ文字列が繰り返されても、`styles[].targets` のキーで対象を区別できます。指定色は `#rrggbb` です。

最初は折りたたみの中身を省きます。`collapses[].node_handle` を `part=node&node={n}`、応答の `revision` を `expected_revision` に渡すと、その枠を一段開けます。選択範囲をまとめて開く場合は `expand_collapses=true` を指定します。版が変わっていれば409になるので、本文から読み直してください。従来の形式や検索の対象範囲は変わりません。[REST と MCP の要求例・応答項目](document-api-contract.md)

### 関数セル

v10 以降のデータセルに [関数セル](function-cells.md) を置けます。見出しと本文の配置、結合、式の構文や引数の型は保存時に検証します。部分木編集で通常セルを置換する例を示します。

```json
{"op":"replace","target":"doubled000A","node":{
  "type":"function_cell",
  "formula":{"language_version":1,"source":"cell_offset(0, -1).number() * 2"}
}}
```

同じ文書の人物表から年齢を引く場合は `formula` を次のように指定します。

```json
{"language_version":2,"source":"lookup_row(table(\"people0000A\"), \"名前\", \"Beryl\", \"年齢\").number()"}
```

表の行・列検索、`if_missing`、`sum` などの範囲集計には `language_version: 2` 以上が必要です。全文書き込みでは `schema_version` に 12 以上を指定します。部分編集では[全操作を適用した結果](../../crates/documents/src/mutations/external_edit/tree.rs#L381)に言語2があれば v12 以上になり、式を取り除いても保存済みの版を保ちます。`resolution=resolved` で展開した結果を保存用の入力には使えません。

[正規表現・行名による表検索](table-functions.md)と[式への直接入力](body-functions.md#別文書の内容を式に渡す)は `language_version: 4` を使います。部分編集では最終的な本文に式言語4があれば v15 になります。次の `formula` は指定した輸出の表示を数値に変換して 1 を足します。`document` と `export_id` は実際の元文書と輸出の UUID に置き換えてください。

```json
{"language_version":4,"source":"selected().number() + 1","input":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000002"}}
```

置換後も対象のキーを維持します。関数セルの子の追加、計算結果の同梱、未対応の言語バージョンは拒否します。文書内の別表には `table("表キー")` を使い、確定済みの `header.metadata.key` を指定してください。既定の本文検索は原文を使います。テキスト・Markdown・HTML の閲覧では既定で計算結果を返し、`resolution=source` で原文を返します。

### 画像を含む本文の編集と出力

[画像](images.md#ssdf-と外部連携)はブロックの `image` と、段落・実セルの直下に置く `inline_image` があります。親が変わる配置変更は共通の祖先の部分木または全文を更新し、画像のノードキーを引き継ぎます。外部 REST と文書 MCP は、同じ文書に既にある `image_key` と表示設定を SSDF の JSON で読み取れます。文書を書き込めるのは外部 REST のみです。画像の登録・管理は本人の Web 画面から行います。書き込み権限があっても、その文書で使っていない画像 UUID を追加すると403になります。削除済みの参照も維持できます。

平文と Markdown は代替テキストと画像要素の説明を書き出し、HTML ではブロック画像に `figure`、インライン画像に `span` を使います。これらの出力に原本や配信用 URL は含めません。

`format=annotated&images=links` の場合、画像を読み取れる挿入位置に `uri` と `stored_uri` が付きます。REST では同じ公開オリジンで Bearer を付けて GET してください。`uri` は長辺最大1536px、2 MiB以内の静止画、`stored_uri` は保存された画像です。同じ画像を複数回挿入したときも、代替文とリンクは挿入位置ごとに返ります。権限がない場合や削除済みの場合は参照情報だけが残ります。

### 枠・ルビ・色の保存と出力

SSDF v9〜v15 は `collapse`、`box`、`ruby`、`text_color`、`background_color` に対応します。全文の書き込みでは各要素に文書内で一意の `key` を指定します。例えば段落の `children` に次の要素を入れると「月影」に読みが付きます。

```json
{
  "type": "ruby",
  "key": "AAAAAAAAAAE",
  "reading": "つきかげ",
  "children": [{ "type": "text", "key": "AAAAAAAAAAI", "text": "月影" }]
}
```

ノード編集で新しい要素を追加するときはサーバーがキーを発行します。タイトルや読みは1行に収め、色は小文字の `#rrggbb` で渡してください。平文で書き出すと「月影（つきかげ）」になります。検索の抜粋には「月影」が使われます。[外部編集の試験](../../crates/documents/src/mutations/external_edit/tests.rs)

### 水平線の保存と出力

節・引用・リスト項目の直下に水平線を置けます。本文全体を送る場合は水平線に文書内で一意のキーを指定します。水平線は `{"type":"horizontal_rule","key":"AAAAAAAAAAE"}` のように表し、子ノードや本文を持ちません。

`PATCH /documents/{h}/nodes` では、たとえば次の操作で指定したブロックの後に水平線を挿入できます。サーバーがキーを発行します。

```json
{"op":"insert","target":"AAAAAAAAAAI","position":"after","node":{"type":"horizontal_rule"}}
```

水平線はノード一覧と部分木の取得対象です。Markdown と平文では独立した行に `---`、HTML では `<hr>` として出力します。検索対象や抜粋には含めません。

## 認証

管理はブラウザセッションで `GET/POST /api/v1/auth/api-tokens`、失効は `DELETE /api/v1/auth/api-tokens/{id}`。発行要求は `{name,target:{kind:"book"/"workshop",key},read,write}` と、任意の `sessions`・`images`・`batch_export`・`replaces_id`。一括取得は既定で無効。`read: true` がある本人の PAT は `PATCH /api/v1/auth/api-tokens/{id}` で `batch_export` だけを変更できる。画像本体を読むには `read: true` と `images: true` が必要。既存のトークンに画像権限は追加されない。閲覧セッションを許可するには `read: true` と `sessions: true` を指定する。発行に成功すると201で `{id,token,expires_at}` が返る。一覧は `{tokens:[{id,name,target,read,write,sessions,images,batch_export,expires_at,…}]}`。秘密値を表示するのは発行時だけで、有効期間は30日。変更系の管理要求には同一Originと `X-SousARC-CSRF: 1` を付ける。[PATの再発行と管理API](account-options.md#ブラウザーセッション用管理api)

発行済みトークンとOAuth接続の一覧は1ページ最大25件です。続きがある場合、応答の `next_cursor` を次のGETの `cursor` に指定します。トークンの発行などで `409 stale_cursor` が返ったら先頭から読み直してください。

利用者は「オプション」→「認証設定」→「各種トークン・連携一覧」で接続を選び、解除できます。OAuth接続を個別に管理するAPIは `GET /api/v1/auth/oauth-grants` と `DELETE /api/v1/auth/oauth-grants/{id}` です。解除後はその接続のアクセストークンと更新トークンが失効します。[複数の接続をまとめて失効する](account-options.md)

OAuth は公開 URL を基準とする /oauth/authorize、/oauth/token、/oauth/revoke とRFC 8414・9728のメタデータを使う。scope は documents:read、documents:write、documents:batch-read、images:read、resource は /api/v1/external または /api/v1/mcp の完全な公開URL。利用者が同意時にBookまたはWorkshopを選ぶ。CIMDの公開HTTPS、PKCE S256、単回利用コード、更新トークンのローテーションを利用する。旧sarc_mcp_委任は検索専用。

### OAuthクライアントを接続する

認証情報なしの 401 では、直下配備を含めて `WWW-Authenticate` の Bearer チャレンジから `error` を省きます。無効・期限切れのトークンに対しては `error="invalid_token"` を返します。サブパス配備の REST では、検索や文書の 401 応答に `resource_metadata` がなくても次の手順で基点から検出できます。

1. クライアントが管理する公開HTTPS URLに次の形式のJSONを置きます。`client_id` はその文書のURL、`redirect_uris` はクライアントが受け取るコールバックの完全なURLです。開発用のループバックHTTPコールバックにも対応します。

```json
{
  "client_id": "https://app.example.org/oauth/client.json",
  "client_name": "文書閲覧クライアント",
  "redirect_uris": ["https://app.example.org/oauth/callback"],
  "token_endpoint_auth_method": "none",
  "token_endpoint_auth_methods_supported": ["none"],
  "grant_types": ["authorization_code", "refresh_token"]
}
```

2. MCP は 401 の `resource_metadata`、REST はリソース基点のパスを `/.well-known/oauth-protected-resource` に続けた URL からメタデータを取得します。`authorization_servers` の発行者 URL も、オリジンとパスの間に `/.well-known/oauth-authorization-server` を挿入して認可・トークン・失効の各 URL を調べます。[3経路の具体例と REST の注意点](public-url.md#oauth-と検出)を参照してください。
3. 認可URLをブラウザで開きます。`response_type=code`、上記の `client_id`、登録した `redirect_uri`、対象の完全な `resource`、`scope`、`state`、PKCEの `code_challenge` と `code_challenge_method=S256` を渡します。利用者は新しいタブでログインするか、ログイン済みのアカウントで続行します。アプリ、戻り先、権限を確認し、Book または Workshop の UUIDv7 を指定して許可するとコールバックに戻ります。拒否するときは UUID を省略でき、登録済みの戻り先に `error=access_denied` が返ります。
4. クライアントが `state` と `iss` を照合し、トークンURLにフォーム形式で `grant_type=authorization_code`、`code`、`client_id`、`redirect_uri`、`resource`、元の `code_verifier` を送ります。認可コードの有効期間は5分、アクセストークンは最長15分です。更新時は応答の新しい更新トークンを保存してください。クライアントの接続を解除するときは失効URLに `client_id` と `token` を送ります。

仕様の参照版はOAuth 2.1のドラフト17、CIMDのドラフト03です。リソースの指定と検出にはRFC 8707・9728を使います。[OAuth 2.1](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-v2-1-17)・[CIMD](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document-03)・[RFC 8707](https://www.rfc-editor.org/rfc/rfc8707)・[RFC 9728](https://www.rfc-editor.org/rfc/rfc9728)

ネイティブアプリまたはクライアントのバックエンドでトークン交換とAPI呼び出しを行います。ブラウザの同一オリジン検証はSousARC自身の画面を対象にしています。

SousARC が使うクライアント認証方式は `none` です。[CIMD 草案03 §5](https://www.ietf.org/archive/id/draft-ietf-oauth-client-id-metadata-document-03.html#section-5) に従い、複数方式に対応するアプリは一覧に `none` を含めてください。希望方式の `token_endpoint_auth_method` も載せる場合、その値を一覧に含めます。たとえば希望方式が `private_key_jwt` で一覧が `["none", "private_key_jwt"]` なら、SousARC は `none` を選びます。一覧がない旧形式では単数形の `none` または省略を受け付けます。

PKCE S256 は必須です。公開文書には `client_secret`、`client_secret_expires_at` や共有秘密を使う方式を含めないでください。交換・更新・失効時には HTTP の `Authorization`、クライアント秘密、署名付きアサーションを送らないでください。

MCPでは `documents:read` を使います。RESTでは `documents:read` と `documents:write` を個別に指定できます。どちらも一括取得には `documents:read documents:batch-read`、画像本体を読むには `documents:read images:read` の同意が必要です。既存のOAuth接続を更新しても同意の範囲は広がりません。CIMDで `scope` を宣言した場合、その範囲内で利用者が同意した権限を使います。更新にはCIMDの `grant_types` に `refresh_token` が必要です。数値ループバックアドレスを登録したネイティブアプリは、OSが割り当てたポートを指定できます。

### OAuth の接続に失敗したとき

`/oauth/authorize` を直接開くと、接続に必要な情報がありません。連携アプリの設定から接続を始めてください。エラー画面では「次にできること」に従ってください。問い合わせるときは発生時刻と「問い合わせ情報を表示」の内容だけを共有します。アドレスバーの URL、Cookie、認可コード、トークンは共有しないでください。

| 理由コードの例 | 確認先 |
| --- | --- |
| `client_auth_method` | アプリの提供元と SousARC の管理者が、公開文書の希望方式と一覧、両者の共通方式を確認します。アカウント設定の変更は不要です。 |
| `redirect_mismatch` | アプリの提供元が、認可要求の戻り先と公開文書の登録値を確認します。未登録の戻り先への転送は行いません。 |
| `target_unverified` | 同意画面に戻り、対象の種類と UUID を確認します。 |
| `result_unknown` | 再送を避け、管理者が [問い合わせ ID で処理結果を照合](logging.md#oauth-inquiry) するまで待ってください。 |

認可の GET・POST でその場で返すエラーは、`Accept` で HTML が優先されれば日本語の画面になります。`application/json`、`*/*` 単独、指定なしでは従来の JSON を返します。どちらも HTTP 状態は同じです。検出・交換・更新・失効の応答形式は変わりません。

### MCPツール

表・色・折りたたみ・画像の読み方は[文書と画像の読み取り契約](document-api-contract.md)を参照してください。

個人トークンまたはMCPリソース向けのOAuthトークンで `POST /api/v1/mcp` を呼びます。`tools/list` から `search`、`resolve_document`、`get_document`、`list_nodes`、`get_node`、`get_section`、`list_document_relations`、`get_handle`、`get_index` の入力スキーマを取得できます。たとえば `search` のノード一致を `get_node` に渡す引数は `{"handle":"<document_handle>","node":"<node_handle>"}` です。JSONは `structuredContent` でも返します。編集にはHTTPの書き込み操作を使ってください。

[一括取得](#文書の一括取得)が許可されていれば `tools/list` に `get_documents` が加わります。1文書につき1件のテキストを `content` に、文書識別情報と診断、原文指定時は SSDF の構造も `structuredContent` に返します。

セッションを有効にした読み取り可能な個人トークンでは、さらに `manage_session` と `move_cursor` が使えます。本文・節・ノードは既定でMarkdownです。従来のキー付きJSONを使うクライアントは `format: "json"` を指定してください。検索・一覧はMarkdownサマリを `content`、機械処理用の結果を `structuredContent` に返します。[索引・セッションの操作手順](browsing.md)

`get_document`、`get_node`、`get_section` は `format: "annotated"` を指定すると本文と補足情報を返します。画像権限があるときは `images: "links"` で受け取った `resource_link` の URI を `resources/read` またはツール `asset_get` に渡せます。`resources/list` の一覧は空です。画像は委任範囲の文書を起点に探します。

## サーバー間の契約

mTLS専用の `/internal/external/{rest|mcp|session}` 以下に GET /principal（利用者、委任とその権限）、QUERY /resolve（Locator → DocumentVersion）、GET /documents/{uuid}/version、GET /documents/{uuid}/snapshot（DocumentSnapshot）、QUERY /search を配置する。session入口は既存Cookie検索のアダプタ用で、権威が同一Origin・CSRF検証を行う。公開ルーターからinternalへの汎用中継は行わない。単独のSSDFと派生表現は配信側の同じスナップショットを読む。複数文書は権威側の QUERY /document-exports で一括生成する。配信側は応答を準備してから QUERY /document-exports/check で世代と許可を照合する。内部照合値は公開しない。版照合は資格情報を伴って毎回行う。REST・MCP向けの画像参照確認と本体取得は[文書単位の認可](document-api-contract.md#画像)を通す。権威の書き込み先は同じ内部基点の POST /pages（parent_key）、PATCH /documents/{uuid}、POST /documents/{uuid}/node-reservations と PATCH /documents/{uuid}/nodes。

権威ミドルウェアはsousarc_model::external::ExternalAccessをExtensionに入れる。target=Noneは検証済みブラウザセッション専用。権威は対象範囲を変更確定時にも照合し、checksとexpires_atを同じ永続化バッチに適用する。APIの失敗はHTTP状態と短いコードで表し、本文・秘密値は監査記録に含めない。

## 周辺関係の取得

周辺文書を取得するとき、`hops` で起点からの距離を指定できます。1ホップは、表のいずれか一つの関係をたどる1回の移動です。

| `relation` | 1ホップで到達する文書 |
| --- | --- |
| hierarchy | 直属の親と、直下のPage・Book Local Tag |
| children | 直下の可視Page。指定できる最大距離は1ホップ |
| siblings | 同じWorkshop・親・種類のきょうだい（起点を除く） |
| tags | BookまたはPageに実際に付与された可視Tag |
| tag_members | 起点Tagを付与したBook・Page |
| shared_tags | 可視Tagを共有する他のBook・Page。可視文書から可視Tagを経由して別の可視文書に移動するまでが1ホップ |
| outgoing_links / incoming_links | リンク先／リンク元。本文・Markdown概要・SSDFの明示リンクを対象に、自己参照を除き文書ごとに集約 |

### 距離を指定する

RESTでは、`hops=N` で1から `N` ホップまで、`hops=M..=N` で `M` から `N` ホップまでを取得します。範囲には両端を含みます。たとえば、1から3ホップまでの祖先と子孫は `GET /documents/{h}/relations?relation=hierarchy&hops=3` で取得できます。起点から最短で2ホップまたは3ホップのリンク先を取得するURLは `/api/v1/external/documents/{h}/relations?relation=outgoing_links&hops=2..%3D3` です。`%3D` は `=` のURLエンコードです。

MCPの `list_document_relations` では、正の整数 `N` または `{"min":M,"max":N}` を `hops` に渡します。たとえば `tools/call` の `params` に次のJSONを指定します。

```json
{"name":"list_document_relations","arguments":{"handle":"abcdefghijk","relation":"outgoing_links","hops":{"min":2,"max":3}}}
```

同じ引数で `"hops":3` を指定すると、1から3ホップまでが対象になります。RESTとMCPのどちらでも、省略、整数の `1`、範囲の `1` から `1` までは同じ条件として扱います。指定できる最大距離は既定で8です。配備先の上限は設定で変更できます。[上限の設定](config.md#周辺関係の探索距離を変更する)

たとえば、閲覧できる文書がリンクで `A → B → C → D` とつながっている場合、Aから `outgoing_links` をたどる結果は次のとおりです。

| RESTの `hops` | MCPの `hops` | `items` に入る文書と `hop` |
| --- | --- | --- |
| 省略、`1`、`1..=1` | 省略、`1`、`{"min":1,"max":1}` | B（`hop` フィールドは省略） |
| `2` | `2` | B（1）、C（2） |
| `2..=2` | `{"min":2,"max":2}` | C（2） |
| `2..=3` | `{"min":2,"max":3}` | C（2）、D（3） |

### 応答とページ送り

最大距離が1の場合、応答は従来と同じ形式です。変更前に受け取った1ホップのカーソルも、文書や関係が更新されるまでは引き続き使えます。`hierarchy` は可視の直属の親を `parent`、直下の可視の子を文書ツリー順で `items` に返します。可視の親がなければ `parent` は `null` です。`parent` は各ページに付き、`limit` は `items` の件数に適用します。ほかの関係では、文書ツリー順の `items` を返します。

最大距離が2以上の場合、同じ関係を繰り返したどり、可視範囲内の最短距離が指定範囲に入る文書を各1件返します。起点は除外します。`hierarchy` では上向きだけにたどった結果を `ancestors`、下向きだけにたどった結果を `items` に返します。ほかの関係では `items` を返します。`siblings`、`tags`、`tag_members` は1ホップで探索を終えるため、最小距離が2以上なら `items` は空です。

複数ホップの結果は距離の昇順でページ分けします。同じ距離では祖先を先に並べ、子孫とほかの関係の文書は文書ツリー順です。`hierarchy` の `limit` は `ancestors` と `items` の合計件数に適用します。たとえば `hops=2&limit=1` の最初のページで距離1の祖先が返る場合、同じ距離の子孫は後続ページに入ります。

各文書のサマリには、文書ハンドル `handle`、種別 `kind`、タイトル `title` が入ります。最大距離が2以上の場合、すべてのサマリに起点からの最短距離を表す正の整数 `hop` が入ります。最大距離が1の場合、`hop` は省略します。`id` は著者指定の文書ID、`summary` は一言要約です。RESTの `include=description,snippet` でMarkdown概要 `{format:"markdown",text}` と本文冒頭の最大160文字の抜粋 `{type:"body_lead",text}` を個別に要求できます。MCPでは `include` に文字列の配列を指定します。未設定の値は省略します。サーバーは返す文書にだけサマリの生成とハンドルの発行・更新を行い、有効なハンドルがあれば再利用します。

`limit` は既定25件、最大100件です。続きがある場合は `next_cursor` が返ります。次の要求では、同じトークンで起点、関係、`include`、`limit`、正規化後の最小・最大距離を保ち、`next_cursor` の値を `cursor` に指定します。たとえば `hops=3` と `hops=1..=3` には同じカーソルを使えます。公開 URL を変更した場合は `cursor` を外し、先頭から取得し直してください。

### エラーから再試行する

| HTTP状態とコード | 条件と対処 |
| --- | --- |
| `400 invalid_request` | `hops` の形式、値、順序、上限に問題があるか、カーソルが要求条件に合いません。正の整数を昇順で指定し、配備先の上限を確認してください。条件を変えて取得する場合は、`cursor` を外します。 |
| `409 stale_cursor` | ページ送り中に文書の状態が変わり、カーソルが古くなりました。`cursor` を外して先頭から取得し直してください。 |
| `413 traversal_too_large` | 複数ホップの探索1回で、関係の候補とタグの照会の合計が16,384件を超えました。この場合、途中までの結果も返りません。最大距離を小さくして再試行してください。 |

MCPでは `hops` が不正な場合、JSON-RPCエラー `-32602` が返ります。カーソルの不一致、`stale_cursor`、`traversal_too_large` は、対応するHTTP状態を含むツールエラーとして返ります。

### 取得したハンドルを使う

`GET /handles/{h}` は `{handle,expires_at,document:{key,revision,kind,title,id?,summary?,description?,snippet?}}` を返します。同じ `include` が使えます。`expires_at` は利用後の期限（Unix秒）です。MCPでは `get_handle` を使います。

SSDF v9〜v15 では任意の `metadata.links` に著者が登録した `{href,label?}` の配列を保存します。文書URIには sarcdoc:UUID と任意のアンカー、または絶対HTTPSの閲覧URLを使います。現在の公開オリジンと配置パスで一意に解決できる閲覧URLが一覧に現れます。明示リンクだけを変更する場合は PATCH /documents/{h} に request_id、base_revision、links を送ります。空配列でクリアし、省略で保持します。body.metadata.links と links の同時指定は400です。

たとえば、Pageの付与タグから別のPageを開くには、次の順に呼び出します。各要求に同じ読み取り用Bearerトークンを付けます。

1. `GET /documents/{h}/relations?relation=tags` の `items` から、使いたいTagの `handle` を選びます。
2. 選んだハンドルで `GET /documents/{tag_handle}/relations?relation=tag_members&include=snippet` を呼びます。抜粋がある項目では `snippet.text` から本文の冒頭を読めます。
3. 選んだ文書の `handle` を `GET /handles/{h}` に渡すと、`document.key` で長期保存に使えるUUIDを確認できます。`GET /documents/{h}/ssdf` で本文も取得できます。

文書解決・検索・周辺一覧は利用者ごとに同じ有効なハンドルを返します。Book委任では、そのBookから見える相手と経由タグだけが対象です。リンク先のタイトルやハンドルを調べる操作には読み取り権限が必要です。SSDFや文書全体のJSONエクスポートでは、著者が保存した明示リンクのURIとラベルを確認できます。
