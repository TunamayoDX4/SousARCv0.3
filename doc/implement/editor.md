# ビューアからの文書作成・編集

所有者はBook・Pageのヘッダまたはツリーのコンテキストメニューから子Pageを作成する。作成ダイアログで確定すると親の下にPageを保存し、同じペインの新規タブでそのPageの編集を始められる。既存のBook・Page・WorkShop Local Tag・Book Local Tagはヘッダの「編集」で現在のタブに開き、タイトル・一言要約・概要・本文を更新できる。「保存」で作業版Bの変更を確定し、閲覧、ヘッダ、検索に反映する。新規PageはBから始まり、既存の原本Aは初回更新後も保存する。[操作手順](run.md#子ページを作成編集する)

## 調査と実装の順序

1. ビューアのヘッダ、モックの編集画面、既存7本文を照合する。Book「スプライト設定」の本文H1は「スプライトの設定」であり、表示タイトルと本文見出しを別々に編集する。v0.2の保存処理からは、送信時点の入力を固定して、送信中に書き足した内容を手元に残す動作を引き継ぐ。[モックのBook](../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/books/sprite-ideas.json)・[本文](../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/documents/sprite-settings.json)
2. ビューアから呼ぶ2つのフック、SSDF、書き込みAPI、永続通知の契約を先に固定する。Reactがタブとフォームを管理し、本文の選択と履歴をProseMirrorが管理する。コードブロックはNodeViewの中にCodeMirror 6を開き、文字変更と選択をProseMirrorのトランザクションに写す。[Reactの外部UIとの連携](https://react.dev/reference/react/useEffect#controlling-a-non-react-widget)・[ProseMirrorの連携例](https://prosemirror.net/examples/codemirror/)
3. 権威サーバー、通知、WASM、ProseMirror、CodeMirror、Reader、ブラウザ試験を別のWorktreeで進める。最後に実際のWASM・HTTPS・DBをつなぎ、保存した本文を別の閲覧タブでも読み、競合と応答喪失を再現する。[Orca作業記録](orca.md)・[検証結果](verification.md)

## 共通契約

転送は名前付きMessagePack。権威サーバーは認証済み所有者・親・所属を確かめ、書き込みでは既存のOriginとCSRF検査を適用する。文書サイズには設定済みの展開上限を使う。

| 操作 | 入力 | 成功応答 |
| --- | --- | --- |
| GET /api/v1/documents/{key}/edit | 編集対象のUUID | EditSnapshot。entry、全キー付きのbody（未登録ならnull）、revision、要約と概要。クエリに `include_tags=true` を付けると、同じ時点の付与タグも返す |
| POST /api/v1/pages | CreatePage。parent_key、request_id、任意のid、title、body、任意のshort_summary・overview_markdown | SaveReceipt。確定したentryとrevision |
| POST /api/v1/documents/{key}/edit | UpdateDocument。request_id、base_revision、変更したtitle・body・short_summary・overview_markdown、任意の `tag_changes`（タグUUIDから付与・解除を表す真偽値への対応） | SaveReceipt |

[要約・概要の契約](document-descriptions.md)に、半角換算の計測、概要内のリンク、旧概要の引き継ぎ、検索結果の表示順をまとめた。

版は文書ごとの連番を10進文字列で返す。既存の原本は「0」、最初の作業版は「1」。同一所有者・要求ID・内容の再送には同じ結果を返す。競合はHTTP 409。元の本文を持たない文書のタイトルのみの変更では本文を未登録のまま保つ。読み取りヘッダに can_create_child_page と can_update_document を加える。未対応の古い応答からは書き込み権限を得ない。

SSDF v2以降では、コードブロックは {type: "code_block", key, language, text}、本文リンクは {type: "link", key, href, children} とする。文字列キーは全ノードで8バイトのBase64URLを使い、セクション・表のフィールド名はanchor。リンク先はHTTP(S)または sarcdoc:<文書UUID>[#<節・表のアンカー>]。既存の表示用WASMと編集用のすべてのキーを保持する変換を用意する。JSのWASM境界は decode("editSnapshot" または "saveReceipt", bytes) と encode_write("create" または "update", value)。サーバーは sousarc_ssdf::decode_named::<T>(bytes) で厳密な名前付き入力を検査する。

SSDF v3では、インライン書式 `italic`（斜体）、`small`（ベースラインを保った小さい文字）、`strike`（取り消し線）を追加する。いずれも `{type, key, children}` の形で子のインライン要素を包む。既存のv1・v2本文は移行せずに読み書きし、この3書式のいずれかを含む本文を保存するときは `schema_version` を3にする。`emphasis` は引き続き傍点を表し、`Mod-i` は斜体を切り替える。

## 本文編集のリボン

リボンは上段をタブ、下段を選択中のタブのコマンドとする固定2段で、コマンドが空でも下段の高さを保つ。上段には通常タブ「基本」「挿入」「関数」と「テーブル編集」を常にこの順で表示し、初期選択は「基本」とする。本文の選択が表内に入ると「テーブル編集」が有効になり、利用者が選ぶまで現在のタブを保つ。表外では「テーブル編集」を無効にし、表を出たときに「テーブル編集」を選んでいた場合だけ直前の通常タブに戻る。

`web/src/editor/toolbarTabs.json` は表示順に並べたタブの配列とする。各タブの `id` は固定ID、`label` は表示名、`commands` は固定コマンドIDを表示順に並べた配列とする。任意の `when` はタブの有効条件を表し、省略したタブは常に有効とする。指定できる値は `"table"` のみで、「テーブル編集」に指定する。

| タブID | 初期配置のコマンドID |
| --- | --- |
| `basic` | `heading`, `paragraph`, `italic`, `bold`, `small`, `strike`, `emphasis`, `bullet-list`, `ordered-list`, `quote`, `external-link`, `internal-link`, `inline-code`, `undo`, `redo` |
| `insert` | `insert-table`, `code-block` |
| `functions` | `[]`（空配列） |
| `table` | `row-add`, `row-remove`, `col-add`, `col-remove`, `cell-header`, `row-header`, `col-header`, `caption`, `caption-remove` |

例えば、よく使うコマンドをまとめるには、配列に次のタブを追加する。コマンドIDは既存のタブと重複してもよい。

```json
{ "id": "favorites", "label": "お気に入り", "commands": ["bold", "insert-table"] }
```

変更後はリポジトリの `web/` で `npm run build` を実行する。ビルドは最初にタブ定義を検査し、タブIDの重複や未登録のコマンドIDを報告する。

## 画面の接続

ヘッダとツリーの作成操作は同じモーダルを開く。利用者が「作成」を押した時点のタイトル・任意のID・一言要約・概要を、初期状態のSSDF本文とともに `POST /api/v1/pages` へ送る。送信前にダイアログを閉じた場合は書き込みもタブ追加も行わない。成功時は `SaveReceipt` の `entry` をツリーに反映し、その子Pageを対象に同じペインの新しいタブで更新エディタを開く。指定した文書IDは作成時に確定し、更新エディタの「文書情報」で参照できる。IDを省略した場合、応答の `entry.id` は `null` となる。その後の編集は `POST /api/v1/documents/{key}/edit` で保存する。

編集用タブには `EditorTarget` の `mode`、`sessionId`、`entry` を保持する。通常の新規作成では確定した子の `entry` を持つ更新用タブを開く。以前の作成下書きは `create` を持つ編集セッションで再開できる。保存後はヘッダ・本文・検索・関連一覧を再取得する。内部リンクは `DocumentContent` の `onDocumentLink(key, anchor)` を通して、既存の権限付きヘッダで解決する。

本文コンポーネントRichTextEditorはsessionId、initialBody、onChange(body)を受け、文書ごとのProseMirror状態を持つ。forgetEditorSession(sessionId)で解放する。本文の見かけとCSSは閲覧と共用。CodeMirrorのコードブロックは単一のProseMirror履歴に参加し、language属性の初期値はmarkdown。Markの文字区間とキー付きSSDFの入れ子を往復させ、分割時は前半が元のキーを継承する。編集可能な一時状態も端末下書きに保持し、確定時に検証する。下書きはIndexedDBに利用者・セッション別に保存し、ログアウト時に消去する。

保存結果を確認できない場合は、要求IDと送信内容を保存し、同じ要求を再送する。更新時の送信内容には基準版も含まれる。以前の作成下書きは閉じたタブの候補も含めて親ごとに再開できる。送信済みの作成要求が残っている場合は、その要求を再送して結果を確かめ、作成済みの子Pageがあればその更新へ進む。編集中に保存要求を送った後で入力した箇所は次の保存に残す。別のタブで先に更新されていた場合はサーバーの最新版を表示できる。自分が変更した項目をその版に適用して再度保存するか、サーバーの版を採用するかを利用者が選ぶ。本文のない文書は「本文を追加」で初めて本文を持つ。

## Book・Pageのタグ

編集画面では、タイトルと「文書情報」の間に付与タグを常時表示する。タグが1行に収まらないときは「▼」で一覧を展開できる。「🔍」には、その文書に付与できるGlobal Tag、同じWorkShopのLocal Tag、所属BookのLocal Tagを表示する。同名のタグはスコープとIDで区別できる。

「＋」でBook LocalまたはWorkShop Localを選んで作成すると、タグを登録し、編集中の文書の下書きにも追加する。タグそのものは作成時に保存する。文書への付与と解除は、本文と一緒に「保存」で確定する。チップの「×」はその文書への付与を解除する。

## サーバー内の通知

権威サーバーの文書処理にDocumentHooksを渡す。文書・版・索引・要求結果と同一のBatchに登録済み購読者向けの配信待ちイベントを追加する。フィールドはevent_id、request_id、owner、workshop、document、parent、kind、revision、event_type（PageCreatedまたはDocumentUpdated）。文書版順で配信し、最後の完了記録より前に停止した処理を再起動後に再配送する。購読者は安定したIDを使い、event_idで副作用を冪等にする。

## 受入条件

既存7本文のキーを含む無編集往復、タイトルと本文H1の独立、書式・リンク・Markdownコードの保存、日本語IME、1024×640と狭幅での操作を検証する。両DBでヘッダとツリーからの新規作成、送信前の取消、作成直後のツリー反映と新規タブでの更新、4種の更新、別所有者・Global Tagへの書き込み拒否、再送・競合、検索・再索引、停止後の通知再配送、旧作成下書きを含む下書き復元・ログアウトを確認する。

構想資料はSousARCの「開発言語・ライブラリ・FW」。UI配置は[モックの編集画面](../../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx)、原本の扱いは[Pageの書き込み仕様](../frontend-implementation.md#page-write)、コード編集の連携は[ProseMirrorの公式例](https://prosemirror.net/examples/codemirror/)に基づく。
