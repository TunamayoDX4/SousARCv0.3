# 文書と画像の読み取り契約

[設計の背景](document-api-extension.md) ・ [拡張前の調査](document-api-review.md) ・ [v0.2 との比較](image-resources-v02.md)

2026年12月19日。SSDF v9 の保存・編集、既存の既定形式、検索と索引、検索専用 MCP 委任には変更を加えない。

## 文書

- 外部 REST の `export`（全文と `part=node&node={n}`）、`section`、同じ閲覧セッションの現在地からの読み取り、文書 MCP の `get_document`、`get_node`、`get_section` に `format=annotated` を追加する。`part=metadata` との併用は不可。既存の `/nodes/{n}` は JSON 部分木のまま。
- 新形式だけで `expand_collapses`（真偽値、既定 false）、`images`（none、metadata、links、既定 metadata）、`expected_revision`（任意の版文字列）を受け付ける。版はサーバーの返した非負十進整数の文字列を使う。無効な引数は HTTP 400 または MCP -32602。閲覧可能な文書の版不一致は HTTP 409 `revision_conflict`、MCP ツールでは再読込を促す `isError`。
- REST は `{handle, revision, markdown, styles, collapses, images}`。本文がなくても全文なら配列は空、本文は空文字で取得できる。節・ノードがなければ 404。MCP は Markdown を `content[].text` に一度だけ載せ、指定色と対象キー、画像取得用の情報を短く付記する。`structuredContent` に残りの5項目を載せる。
- 表示用 Markdown は指定した本文だけを対象とする。折りたたみ、装飾対象、画像には本文と配列で対応が分かる短い参照表示を置く。リンク、ルビ、表の結合や見出しを維持する。作者の入力は通常と同じくエスケープする。機械処理には配列を使う。
- `styles[]` は `{node_handle, type, color, targets}`。type は text_color / background_color、color は保存した #rrggbb。targets は選択された text / code の葉のキーを文書順に並べる。祖先の色を引き継ぎ、結合表の dummy と空セルを除く。テーマ色は補わない。
- `collapses[]` は `{node_handle, title, default_close, omitted}`。無題は「詳細」。初期表示設定にかかわらず子を省き、キーとタイトルを残す。直接指定した collapse は一段だけ開き、全展開なら選択範囲以下をすべて開く。省略部分の子孫を本文・配列・リンクに一切含めない。見出しの開閉や box には適用しない。
- `images[]` は各挿入位置の `{node_handle, type, image_key, alt, element_description}`。none は本文の代替文・要素説明だけを残し空配列。links は利用可能な挿入位置だけに `uri`（vision）と `stored_uri`（stored）を足す。権限なし・削除済みは参照情報のみ。原本の事前取得は行わない。

## 画像

- PAT の `images`（既定 false）と OAuth の `images:read` を明示許可。いずれも文書 read が必須。原本と縮小版は同一権限。既発行分の権限は自動拡張しない。OAuth の対象 URL と refresh 時の上限を維持する。Web 本人の管理 API は現状維持。
- REST の uri は `/api/v1/external/documents/{h}/images/{n}?revision={r}&variant={v}`。GET でバイナリ、Content-Type、Content-Length、no-store、nosniff を返す。revision 必須。MCP の uri は `sousarc://documents/{h}/revisions/{r}/images/{n}/{v}`。h は文書ハンドル、n は画像ノードキー。いずれも正規の Base64URL 11文字。画像 UUID だけの取得は提供しない。
- `vision`（既定）は向き補正・拡大なし・長辺最大 1536px・2 MiB 以内の静止画。透過時は PNG、それ以外は JPEG。アニメーションは最初のフレーム。`stored` は保存内容と MIME を維持する。変換不能や上限超過を明示する。
- 権威サーバーが読み取りごとに資格情報、対象 Book / Workshop、版、画像ノード、所有者の台帳を確認する。許可外・削除・参照解除・不在は 404、リソースでは -32002。無効な資格情報は 401。表示可能な文書についてのみ版の競合を知らせる。応答確定時にも資格情報・文書世代・画像台帳を照合する。
- 内部 mTLS は両チャネルの `QUERY /documents/{key}/image-links` に共通型 `ImageNodes` を送り、同じ revision と使用可能な挿入位置の部分集合だけを受け取る。1回最大 IMAGE_NODE_BATCH 件に分ける。`GET /documents/{key}/images/{n}` に REST と同じクエリを送り画像を取得する。key は権威側で再検査する文書 UUID。管理情報や保存先は返さない。
- 文書 MCP の画像権限がある場合だけ `resources` 能力、`resources/list`（空）、`resources/read`（URI と実際の MIME、Base64 blob）、`asset_get`（uri 必須、variant 省略時 vision、image ブロックを1件）を提供する。links 時は vision の resource_link を挿入位置ごとに返す。検索専用委任は従来通り。横断検索、購読、一覧変更通知は対象外。
- MCP は 2025-11-25 と 2025-06-18。要求 128 KiB、最終応答 8 MiB。変換・上限検査に失敗した場合は閲覧セッションの期限を延長しない。原本が大きすぎる場合は vision または別途認可した外部 REST を案内する。ログに認証情報、本文、画像を残さない。

[受入試験の入力と期待値](document-api-extension.md#実装後の受入条件)
