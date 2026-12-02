# ビューアからの文書作成・編集

所有者はBook・Pageのヘッダから子Pageを作り、Book・Page・WorkShop Local Tag・Book Local Tagのヘッダからタイトル・一言要約・概要・本文を編集する。子Pageは親を残し同じペインの新規タブ、更新は現在のタブに開く。「保存」で作業版Bを確定し、閲覧、ヘッダ、検索に反映する。新規PageはBから始まり、既存の原本Aは初回更新後も保存する。

## 調査と実装の順序

1. ビューアのヘッダ、モックの編集画面、既存7本文を照合する。Book「スプライト設定」の本文H1は「スプライトの設定」であり、表示タイトルと本文見出しを別々に編集する。v0.2の保存処理からは、送信時点の入力を固定して、送信中に書き足した内容を手元に残す動作を引き継ぐ。[モックのBook](../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/books/sprite-ideas.json)・[本文](../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/documents/sprite-settings.json)
2. ビューアから呼ぶ2つのフック、SSDF、書き込みAPI、永続通知の契約を先に固定する。Reactがタブとフォームを管理し、本文の選択と履歴をProseMirrorが管理する。コードブロックはNodeViewの中にCodeMirror 6を開き、文字変更と選択をProseMirrorのトランザクションに写す。[Reactの外部UIとの連携](https://react.dev/reference/react/useEffect#controlling-a-non-react-widget)・[ProseMirrorの連携例](https://prosemirror.net/examples/codemirror/)
3. 権威サーバー、通知、WASM、ProseMirror、CodeMirror、Reader、ブラウザ試験を別のWorktreeで進める。最後に実際のWASM・HTTPS・DBをつなぎ、保存した本文を別の閲覧タブでも読み、競合と応答喪失を再現する。[Orca作業記録](orca.md)・[検証結果](verification.md)

## 共通契約

転送は名前付きMessagePack。権威サーバーは認証済み所有者・親・所属を確かめ、書き込みでは既存のOriginとCSRF検査を適用する。文書サイズには設定済みの展開上限を使う。

| 操作 | 入力 | 成功応答 |
| --- | --- | --- |
| GET /api/v1/documents/{key}/edit | 編集対象のUUID | EditSnapshot。entry、全キー付きのbody（未登録ならnull）、revision、要約と概要 |
| POST /api/v1/pages | CreatePage。parent_key、request_id、任意のid、title、body、任意のshort_summary・overview_markdown | SaveReceipt。確定したentryとrevision |
| POST /api/v1/documents/{key}/edit | UpdateDocument。request_id、base_revision、変更したtitle・body・short_summary・overview_markdown | SaveReceipt |

[要約・概要の契約](document-descriptions.md)に、半角換算の計測、概要内のリンク、旧概要の引き継ぎ、検索結果の表示順をまとめた。

版は文書ごとの連番を10進文字列で返す。既存の原本は「0」、最初の作業版は「1」。同一所有者・要求ID・内容の再送には同じ結果を返す。競合はHTTP 409。元の本文を持たない文書のタイトルのみの変更では本文を未登録のまま保つ。読み取りヘッダに can_create_child_page と can_update_document を加える。未対応の古い応答からは書き込み権限を得ない。

SSDF v1を読み書きし、新しいブロックは {type: "code_block", key, language, text}、本文リンクは {type: "link", key, href, children} とする。これらを含む本文はv2。文字列キーは全ノードで8バイトのBase64URLを使い、セクション・表のフィールド名はanchor。リンク先はHTTP(S)または sarcdoc:<文書UUID>[#<節・表のアンカー>]。既存の表示用WASMと編集用のすべてのキーを保持する変換を用意する。JSのWASM境界は decode("editSnapshot" または "saveReceipt", bytes) と encode_write("create" または "update", value)。サーバーは sousarc_ssdf::decode_named::<T>(bytes) で厳密な名前付き入力を検査する。

## 画面の接続

Reader側のuseCreateChildPage、useUpdateDocumentが発火元のタブとEntryを受け取り、編集用タブにはEditorTarget {mode, sessionId, entry}を保持する。createの場合のentryは親。DocumentEditorはowner、target、onSaved(receipt)、onExit()を受ける。書き込みは明示保存操作のみ。作成後は同じsessionIdのまま既存文書編集に切り替える。確定したEntryを先にツリーへ反映し、ヘッダ・本文・検索・関連一覧を再取得する。内部リンクはDocumentContentのonDocumentLink(key, anchor)を通して、既存の権限付きヘッダで解決する。

本文コンポーネントRichTextEditorはsessionId、initialBody、onChange(body)を受け、文書ごとのProseMirror状態を持つ。forgetEditorSession(sessionId)で解放する。本文の見かけとCSSは閲覧と共用。CodeMirrorのコードブロックは単一のProseMirror履歴に参加し、language属性の初期値はmarkdown。Markの文字区間とキー付きSSDFの入れ子を往復させ、分割時は前半が元のキーを継承する。編集可能な一時状態も端末下書きに保持し、確定時に検証する。下書きはIndexedDBに利用者・セッション別に保存し、ログアウト時に消去する。

保存の応答が途切れた場合は、要求ID・基準版・送信内容を下書きに保管する。「保存を再試行」は同じ要求を送り、後から入力した箇所は次の保存に残す。別のタブで先に更新されていた場合はサーバーの最新版を表示できる。自分が変更した項目をその版に適用して再度保存するか、サーバーの版を採用するかを利用者が選ぶ。本文のない文書は「本文を追加」で初めて本文を持つ。

## サーバー内の通知

権威サーバーの文書処理にDocumentHooksを渡す。文書・版・索引・要求結果と同一のBatchに登録済み購読者向けの配信待ちイベントを追加する。フィールドはevent_id、request_id、owner、workshop、document、parent、kind、revision、event_type（PageCreatedまたはDocumentUpdated）。文書版順で配信し、最後の完了記録より前に停止した処理を再起動後に再配送する。購読者は安定したIDを使い、event_idで副作用を冪等にする。

## 受入条件

既存7本文のキーを含む無編集往復、タイトルと本文H1の独立、書式・リンク・Markdownコードの保存、日本語IME、1024×640と狭幅での操作を検証する。両DBで親・子Pageからの新規作成、4種の更新、別所有者・Global Tagへの書き込み拒否、再送・競合、検索・再索引、停止後の通知再配送、下書き復元・ログアウトを確認する。

構想資料はSousARCの「開発言語・ライブラリ・FW」。UI配置は[モックの編集画面](../../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx)、原本の扱いは[Pageの書き込み仕様](../frontend-implementation.md#page-write)、コード編集の連携は[ProseMirrorの公式例](https://prosemirror.net/examples/codemirror/)に基づく。
