# 文書の補足情報と画像取得を REST・MCP に追加する案

[現状サマリ](document-api-review.md) ・ [v0.2 の画像リソース調査](image-resources-v02.md)

**実装前の提案（2026年12月19日）**　以下の追加形式、引数、URI、権限、エラー名は仮称。現行の API で送れる例は[現状サマリ](document-api-review.md)を参照。

先に本文・節・ノードに共通する読み取り形式を追加する。次に、委任された文書にある画像だけを権威サーバーから取り出せるようにする。最後に REST の画像配信と MCP のリソース取得を同じ認可処理につなぐ。表や装飾の保存形式は SSDF v9 のまま維持できる。

## 1. 色と折りたたみを本文に添える

### 読み取りの契約案

| 対象 | 外部 REST での指定例（`/api/v1/external` 配下） | 文書 MCP の引数例 |
| --- | --- | --- |
| 文書 | `GET /documents/{h}/export?format=annotated` | `get_document` に `{"handle":"{h}","format":"annotated"}` |
| 節 | `GET /documents/{h}/section?heading_id={id}&format=annotated` | `get_section` に `{"handle":"{h}","heading_id":"{id}","format":"annotated"}` |
| 指定した範囲 | `GET /documents/{h}/export?part=node&node={n}&format=annotated` | `get_node` に `{"handle":"{h}","node":"{n}","format":"annotated"}` |
| 配下も全展開 | 上記に `&expand_collapses=true` を追加 | 同じ引数に `"expand_collapses":true` を追加 |

- **既定**　新形式は `expand_collapses=false`。閲覧画面の初期状態が開でも、`collapse` をタイトルとキーに置き換える。元の `default_close` と今回の応答が子を省いたかを別々に返す。無題なら表示に「詳細」を使う。
- **個別取得**　`node` で指定した `collapse` 自身は開く。内側の `collapse` は再びキーとタイトルにする。`true` なら選んだ範囲の子孫をすべて返す。節や表だけを選んだときも、その範囲の外にある兄弟を含めない。
- **互換性**　既存の Markdown、HTML、平文、JSON、MessagePack、MCP の `json_markdown` はそのまま。新しい引数は新形式だけで受け付け、`part=metadata` との併用は拒否する。不完全な本文を SSDF 本体として渡すと再保存時に欠落するため、表示用の応答型を分ける。
- **対象外**　見出しの一時開閉と `box` は省略しない。検索、見出し索引、既存ノード一覧の対象は維持する。折りたたみは読取量の制御であり、機密性の境界には使わない。

### 同じ文書を2回で読む例

表のセルにある「月影」に文字色と背景色を指定し、その後に「由来」という範囲があるとする。以下は REST の JSON 応答例。Markdown 本文の短い参照表示と補足情報が同じノードキーを使う。画像を含む表などで HTML が入っても CSS を再解析せずに扱える。

```json
{
  "handle": "AAAAAAAAAAE",
  "revision": "12",
  "markdown": "<table><tbody><tr><td>月影〔文字 AAAAAAAAAAM〕</td></tr></tbody></table>\n\n〔折りたたみ AAAAAAAAAAQ〕由来",
  "styles": [
    {"node_handle":"AAAAAAAAAAU","type":"text_color","color":"#3366cc","targets":["AAAAAAAAAAM"]},
    {"node_handle":"AAAAAAAAAAY","type":"background_color","color":"#fff0aa","targets":["AAAAAAAAAAM"]}
  ],
  "collapses": [
    {"node_handle":"AAAAAAAAAAQ","title":"由来","default_close":false,"omitted":true}
  ],
  "images": []
}
```

2回目は `get_node` に `{"handle":"AAAAAAAAAAE","node":"AAAAAAAAAAQ","format":"annotated","expected_revision":"12"}` を渡す。REST は上表の範囲指定に `&expected_revision=12` を加える。「由来」の本文と、その中に現れた色・入れ子の範囲・画像参照だけを返す。版が変わった場合は再取得を促し、同じ場所にある別の内容を黙って開かない。

- `styles` は作者が明示した `text_color` と `background_color` を別々に記録する。値は保存した `#rrggbb` をそのまま返す。`targets` は対象の文字列やコードの葉ノードキーを文書順に並べる。色の指定がない箇所にテーマ色やセル背景を補わない。キーは文字列の一致や文字オフセットに依存しない。
- 選択した葉が色ノードの内側なら、祖先から有効な色を引き継ぎ、`targets` は選択範囲に限定する。現行の [部分木取得](../../crates/ssdf/src/document/external.rs#L383-L396)で切り出した後では祖先が消えるため、元の木をたどる段階で収集する。
- 表の実セル、段落、リスト、引用、囲み枠を同じ規則でたどる。省略した子孫の本文、色、内側の枠のタイトル、画像一覧やリンクは生成しない。原文に参照表示と同じ文字があっても、取得対象は構造化配列を正とする。
- MCP は `content[].text` に本文と人が読める短い注記（例「月影の文字色 #3366cc、背景色 #fff0aa」）、`structuredContent` にハンドル、版、補足配列を返す案。本文を二重に送らない。テキストだけ読むクライアントでもキーを拾えるようにする。

## 2. 画像を必要なときだけ取得する

### 文書と画像を結ぶ

新形式の `images` 引数に `none`、`metadata`（既定案）、`links` を用意する。`none` は本文の代替文と要素説明だけ。`metadata` では見えている挿入位置ごとに `node_handle, type, image_key, alt, element_description` を返す。`links` は権限のある画像に取得先を追加する。原本の全台帳、ファイル名、所有者の管理用説明、保存先、Cookie、署名付き URL を文書応答に含めない。

| 取得方法の案 | 対象と応答 |
| --- | --- |
| REST `GET /api/v1/external/documents/{h}/images/{n}?revision=12&variant=stored` | `{n}` は画像を挿入したノードのキー。保存バイト列を MIME と長さ付きで返す。縮小版は `variant=vision` |
| MCP 文書ツールの `images: "links"` | `structuredContent.images[]` の位置ごとに URI を付け、`content[]` に `resource_link` を加える。バイト列は含めない |
| MCP `resources/read` | 指定 URI の画像を1件、`result.contents[]` の `uri, mimeType, blob` で返す。blob は Base64 |
| MCP `resources/list` | 初期段階は一覧を空にし、文書ツールのリンクから発見できるようにする案。横断一覧が必要なら、委任範囲内の参照だけをページ分割して返す段階を追加する |
| MCP `asset_get`（追加候補） | リソースを直接開けないクライアント用。既定を `vision` とし、`content[]` の `type: "image"` に `data` と `mimeType` を返す。構造化メタデータに Base64 を重複させない |

例として、次のリンクを MCP ツールの `content[]` で受け取ったら、URI を変更せずに個別に読む。次の2行はリンクと、その後に送る要求の順。

```jsonl
{"type":"resource_link","name":"月の図","uri":"sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision","mimeType":"image/png"}
{"jsonrpc":"2.0","id":5,"method":"resources/read","params":{"uri":"sousarc://documents/AAAAAAAAAAE/revisions/12/images/AAAAAAAAAAc/vision"}}
```

URI は文書ハンドル、版、画像ノード、表現の組を表す。期限切れは文書を再解決する。旧版の資産 UUID 単独の URI は流用しない。挿入位置ごとに代替文を保ち、同じ画像の台帳確認や変換処理だけを同一要求内で共有する。MIME が変換前に確定しない場合、リンクの MIME は省略し、読取結果には実際の MIME を付ける。

MCP の両対応版で、リソース提供には `resources` 能力を宣言する。ツールから返した URI は一覧への掲載を前提とせずに読める。購読や一覧変更通知は別の任意機能なので初期案から外す。[2025-11-25 Resources](https://modelcontextprotocol.io/specification/2025-11-25/server/resources) ・ [同 Tools](https://modelcontextprotocol.io/specification/2025-11-25/server/tools) ・ [2025-06-18 Resources](https://modelcontextprotocol.io/specification/2025-06-18/server/resources) ・ [同 Tools](https://modelcontextprotocol.io/specification/2025-06-18/server/tools)

### 取得のたびに権威サーバーで検査する

1. 認証済みの所有者・委任・経路を確定する。既発行の文書 read 権限だけで新たに画像バイト列まで読めるようにするかは合意が必要。推奨は PAT・OAuth とも画像取得を明示許可制にし、既存トークンには自動付与しない。参照情報は既存 SSDF で読める範囲に限定する。
2. 文書ハンドルを解決し、対象 Book / WorkShop の現時点の可視性、文書の版、対象ノードが `image` または `inline_image` であることを確かめる。外部から渡された画像 UUID を直接ストレージ検索に使わない。権威側でそのノードの `image_key` を取り出す。
3. 所有者と画像キーで台帳を引き、削除・参照解除・失効を再確認する。文書に残った参照だけでは配信しない。権限外・別所有者・不在を区別できない応答にそろえる（REST 404、MCP リソース不在 `-32002`）。認証失敗や引数不備とは区別する。版競合の詳細は対象の可視性を確認した後に限る。
4. 要求した表現だけを読み、サイズと MIME を検証する。REST は `no-store` と `nosniff` を維持する案。監査には種別、サイズ、成功・失敗を残し、本文・認証情報・画像本体は記録しない。出力直前に委任の失効や版の変更があった場合の扱いをテストする。

**上限の違い**　Base64 の長さは `4 × ceil(元バイト数 / 3)`。6 MiB の原本だけで 8 MiB に達し、JSON-RPC の入れ物が収まらない。v0.3 の画像登録の既定上限 32 MiB を、そのまま MCP で返すのは不可能。旧版のように `vision` は最大 2 MiB の静止画を候補とし、`stored` は最終応答が収まるときだけ明示的に提供する。超過時は原本を無断で縮小せず、縮小版または REST での取得を案内する。MCP 向け OAuth トークンを REST に転送しない。REST 用の認可が別途必要になる。

## 3. 実装順と変更箇所

| 順 | 変更のまとまり | 着手時に確認するコードと完了条件 |
| --- | --- | --- |
| 1 | SSDF の読み取り | [ノード走査](../../crates/ssdf/src/document/external.rs#L196-L269)と[既存の出力](../../crates/ssdf/src/external.rs#L135-L175)から、選択範囲・祖先・省略を反映した表示用データを作る。[画像キー集合](../../crates/ssdf/src/document.rs#L1138-L1166)は位置を失うため、挿入ごとのキーも収集する。既存の保存型と出力は変えない |
| 2 | REST と文書 MCP で共用 | [SectionQuery / ExportQuery](../../crates/content/src/external.rs#L231-L260)、[形式変換](../../crates/content/src/external.rs#L387-L495)、[MCP の操作変換](../../crates/content/src/external/operations.rs#L222-L257)、[ツール定義](../../crates/content/src/mcp/schema.rs#L125-L204)、[出力選択](../../crates/content/src/mcp/presentation.rs#L13-L90)を対応させる。閲覧セッション経由でも同じ結果を得る |
| 3 | 画像の認可と REST 配信 | [委任情報](../../crates/model/src/external.rs#L55-L68)、[権威の経路](../../crates/authority/src/external.rs#L33-L59)、[文書の検査](../../crates/documents/src/external.rs#L530-L574)に取得権限と参照確認を追加。[画像サービス生成](../../crates/images/src/lib.rs#L102-L121)と[原本取得](../../crates/images/src/api.rs#L121-L144)を共有可能にする。画像サービスの初期化と回収処理は二重に起動しない |
| 4 | MCP Resources | [Service](../../crates/mcp/src/lib.rs#L15-L40)、[許可メソッド](../../crates/mcp/src/transport/envelope.rs#L122-L148)、[能力宣言・処理の振り分け](../../crates/mcp/src/transport.rs#L37-L120)、[応答制限](../../crates/mcp/src/transport/envelope.rs#L194-L214)を更新する。文書 MCP の画像許可に応じて能力を提示し、検索専用委任からの呼び出しは拒否する。リンクと画像ブロックは[現在のテキスト生成部](../../crates/content/src/mcp/presentation.rs#L132-L185)でサイズ計算に含める |
| 5 | クライアントと仕様 | [OpenAPI](external-api.openapi.json)、[API 手順](external-api.md)、[画像仕様](images.md)、[検証画面の通信](../../web/src/auth/mcpVerifier.ts#L48-L100)、[HTTPS 検証](verify-external-api.md)を更新。実クライアントでリソースリンク・画像ブロックとテキストだけの両方を試す |

### 実装後の受入条件

| 入力・操作 | 期待する結果 |
| --- | --- |
| 結合表に同文の文字を2つ配置し、片方だけに文字色と背景色、リンク、ルビを設定 | REST と MCP の対象キー・種類・コードが一致する。実セルは一度だけ現れ、空セル、dummy、画像に色が混ざらない。葉だけ取得しても指定色を特定できる |
| 同名・無題・入れ子の枠、`default_close` の両値、枠内の表と画像 | 既定応答は外側のキーと見出しだけ。個別取得で一段、全展開で配下全部。省いた固有文字列や画像 URI がテキスト・構造化結果・リンクのどこにも出ない |
| 旧形式、検索、見出し索引、閲覧セッションから同じ文書を取得 | 旧形式の SSDF・既定出力と検索ヒットを維持。セッションから新形式も指定できる。MCP の形式変換に失敗したときに閲覧位置の有効期限を延ばさない |
| 同一画像を本文・セル・折りたたみに挿入し、挿入ごとに異なる代替文を設定 | 選択範囲だけの参照が返る。文書取得時に原本を先読みしない。取得可能な `stored` は REST と MCP の復号後バイト列が一致。透過・縦長・アニメーションの `vision` は決めた形式と上限を満たす |
| 別 Book、別所有者、未参照 UUID、削除・差し替え、失効・期限切れ、別 audience、改変 URI | 認可の再確認で拒否。キャッシュや一覧からも権限外の情報が出ない。削除済み画像の代替文は文書に残せる |
| MCP 両版・検索専用委任、応答上限の直前直後、識別子の長い要求 | 能力と呼べる操作が一致する。上限内は完全な応答、超過時は明示的な失敗と小さい取得方法。巨大な Base64 の多重格納や途中切断がない |

## 4. 実装前に決めること

1. **既定で閉じる範囲**　新形式だけを対象にする案を推す。既存クライアントにも適用する場合は、全文が必要な呼び出し元の移行方法と切り替え時期を決める。
2. **画像配信の権限**　新たな画像取得の同意を求めるか、文書 read に含めるか。原本と縮小画像を別々に許可する必要があるか。特に既発行 PAT と OAuth の同意範囲を確認する。
3. **旧版との互換範囲**　文書内リンクからの個別取得を先行するか、初回から一覧・画像検索・`asset_get` まで揃えるか。後者は委任範囲による絞り込み、ページ送り、変換負荷の上限も同時に設計する。
