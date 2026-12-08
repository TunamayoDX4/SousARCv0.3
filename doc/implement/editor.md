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

SSDF v3では、インライン書式 `italic`（斜体）、`small`（ベースラインを保った小さい文字）、`strike`（取り消し線）を追加する。いずれも `{type, key, children}` の形で子のインライン要素を包む。表を含まない既存のv1・v2本文は元の版で読み書きできる。この3書式を使う本文はv3以降、表を含む本文はv4以降で保存する。`emphasis` は引き続き傍点を表し、`Mod-i` は斜体を切り替える。

SSDF v5では、著者が登録した文書リンクを任意の `metadata.links` に保存する。ビューアで本文を編集した場合も、端末下書きと保存要求にこのリンク一覧を引き継ぐ。リンク先とリンク元の取得、一覧の置き換え・クリアの方法は[外部APIの周辺関係](external-api.md#周辺関係の取得)を参照。

## 表の構造と互換性

SSDF v4の表は `header_position` に `first_row`（先頭行）、`first_column`（先頭列）、`none`（なし）のいずれかを持つ。結合セルは左上の座標に1回だけ格納する。`rowspan` は高さ、`colspan` は幅を表し、省略時は1とする。各行にはその行から始まるセルを左から順に格納する。一つの結合セルが次の行全体も覆う場合、その行の `children` は空になる。結合範囲を展開すると、表は隙間や重なりのない矩形になる。ブラウザで同じ範囲を表示できるよう、1セルの結合幅は1,000列、高さは65,534行までとする。1つの結合が覆う座標数は65,536までとする。方向変更や行列編集で一度に65,536個を超えるセルの追加が必要な場合は、対象を展開する前に操作を止める。

座標を（行、列）の順に0から数える。先頭行モードで座標 `(r, c)` に対応する見出しは `(0, c)`、先頭列モードでは `(r, 0)` を覆うセルとする。セル自体から見出しを求めるときは、その左上を代表座標に使う。たとえば「名前」「種類」の下で2列にまたがる結合セルの見出しは「名前」になる。2列目の座標を指定すれば「種類」を参照できる。

旧版の表はセルの `header` から位置を決める。見出しがなければ「なし」、先頭列だけが見出しなら「先頭列」、それ以外は「先頭行」とする。1セルだけの見出しが両方の条件を満たす場合は「先頭行」とする。行幅の差は各行の末尾に空セルを補って吸収する。旧本文1件の矩形化で空セルを65,536個より多く追加する必要がある場合は、変換を中止して元の文書を保持する。既存の本文とキーを保持し、表を含む本文の次回保存時にv4で書き出す。端末下書きでも同じ変換を行う。結果が未確定の保存要求は、元の要求IDと送信内容で再送する。

## 本文編集のリボン

最上段には操作グループと、その右の残り幅の中央に下書きのタイトルを表示する。「文書」「基本」「挿入」「関数」「テーブル編集」はこの順に並び、初期選択は「基本」とする。本文の選択が表内に入ると「テーブル編集」が有効になり、利用者が選ぶまで現在のタブを保つ。表外では「テーブル編集」を無効にし、表を出たときに「テーブル編集」を選んでいた場合だけ直前の通常タブに戻る。

`web/src/editor/toolbarTabs.json` の `operations` に操作グループの名前 `label` と、表示順に並べたコマンドIDの配列 `commands` を指定する。既定では `["undo", "redo"]` を指定し、取り消し（←）とやり直し（→）を本文の各タブで使える。「文書」では本文操作が無効になる。配列を空にするとタイトルだけを表示する。

`tabs` は表示順に並べたタブの配列とする。各タブの `id` は固定ID、`label` は表示名。コマンドは従来の `commands` 配列で平坦に配置するか、代わりに `groups` 配列でグループ化する。両方を同じタブに指定しない。各グループは表示名 `label` と、表示順に並べたコマンドIDの配列 `commands` を持つ。任意の `when` はタブの有効条件を表し、省略したタブは常に有効とする。指定できる値は `"table"` のみで、「テーブル編集」に指定する。文書設定は `panel: "document"` と空の `commands` で配置する。旧定義には先頭に「文書」が補われる。

グループ内のコマンドは上から順に1列最大3個で並べ、続きは右の列に配置する。各グループの下に `label` を表示する。太字や傍点など5種類の文字書式は、書式を適用した「A」で示す。ボタンや選択欄にポインターを1秒置くと、リボンの外側に操作の説明が出る。キーボードでフォーカスするとすぐに表示し、Escapeで閉じる。左右キーで設定順に、ボタン上の上下キーで同じ列内を移動する。

| タブID | 初期配置のグループとコマンドID |
| --- | --- |
| `document` | タイトル、タグ、一言要約、概要を表示する設定画面 |
| `basic` | 「段落」`heading`, `paragraph`／「強調」`italic`, `bold`, `emphasis`／「打消」`small`, `strike`／「リスト」`bullet-list`, `ordered-list`／「引用・リンク」`quote`, `external-link`, `internal-link`／「コード」`inline-code` |
| `insert` | 「挿入」`insert-table`, `code-block` |
| `functions` | `commands: []`（空配列） |
| `table` | 「行」`row-add`, `row-remove`／「列」`col-add`, `col-remove`／「ヘッダ」`header-position`／「セル」`cell-merge`, `cell-split`／「表題」`caption`, `caption-remove` |

よく使うコマンドをまとめるには、`tabs` に次のタブを追加する。コマンドIDは既存のタブや操作グループと重複してもよい。

```json
{ "id": "favorites", "label": "お気に入り", "groups": [{ "label": "よく使う", "commands": ["bold", "insert-table"] }] }
```

変更後はリポジトリの `web/` で `npm run build` を実行する。ビルドは最初にタブ定義を検査し、タブIDの重複や未登録のコマンドIDを報告する。

タブとグループの `keys` に、その階層で使う英数字のキーを指定する。グループの `commandKeys` はコマンドIDと選択キーを対応付ける。同じ階層に重複するキーがあればビルド時に報告する。

## 本文の入力とコピー

本文と引用ではEnterで段落内を改行する。空白行でEnterを押すか、Shift+Enterを押すと段落が分かれる。リストでは同じ操作で次の項目へ進み、空項目からはリストを抜ける。表セルではEnterとShift+Enterのどちらでもセル内を改行できる。段落内の改行はSSDFの文字列にLFとして保存し、編集と閲覧では `<br>` で表示する。

手動改行のない段落の末尾でEnterを押すと、先頭の見出し記号（`#` から `######`）、箇条書き記号（`-`、`*`、`+`）、番号付きリスト記号（`1.`）に続く半角空白と本文を認識する。見出しからは同じ節の本文へ、リストからは次の空項目へ進む。取り消しを1回実行すると記号を含む原文に戻る。

本文の右クリックまたはShift+F10で編集メニューを開く。通常のコピーは選択範囲のHTMLと平文を渡し、「書式なし貼り付け」は貼り付け先の書式を使う。表セルでは「行の操作」「列の操作」から、空の行・列やコピーした行・列をクリック位置に挿入できる。元の行は下へ、元の列は右へ移動する。寸法の差は空セルで補う。結合の境界にかかる場合は対象セルを表示する。

行・列を切り取る際は、対象範囲と削除後のヘッダ境界を先に確認する。クリップボードへの書き込みが成功し、対象が有効な場合に元の行・列を削除する。

本文メニューの並びは `web/src/editor/editorMenu.json` で設定する。各グループの `items` にコマンドIDを `command` として並べ、グループに `label` を付けるとサブメニューになる。`when: "cell"` で表内に表示し、項目に `enabledWhen: "selection"` を付けると選択範囲があるときに有効になる。新しい動作は `editorMenuConfig.ts` のコマンド一覧に登録する。

Altを押して離すとリボンのキーを表示する。文書はDか0、基本はBか1、挿入はIか2、表内のテーブル編集はTか3で開く。基本タブでは段落にpか0、強調にeか1、打消にcか2、リストにlか3、引用・リンクにqか4、コードにgか5で入る。段落のhで見出し一覧、pで段落、コードのpで行内コードを選ぶ。他のエリアは表示順に1から数える。Escでキー操作を終了する。

## 画面の接続

ヘッダとツリーの作成操作は同じモーダルを開く。利用者が「作成」を押した時点のタイトル・任意のID・一言要約・概要を、初期状態のSSDF本文とともに `POST /api/v1/pages` へ送る。送信前にダイアログを閉じた場合は書き込みもタブ追加も行わない。成功時は `SaveReceipt` の `entry` をツリーに反映し、その子Pageを対象に同じペインの新しいタブで更新エディタを開く。指定した文書IDは作成時に確定し、更新エディタの「文書」タブで参照できる。IDを省略した場合、応答の `entry.id` は `null` となる。その後の編集は `POST /api/v1/documents/{key}/edit` で保存する。

編集用タブには `EditorTarget` の `mode`、`sessionId`、`entry` を保持する。通常の新規作成では確定した子の `entry` を持つ更新用タブを開く。以前の作成下書きは `create` を持つ編集セッションで再開できる。保存後はヘッダ・本文・検索・関連一覧を再取得する。内部リンクは `DocumentContent` の `onDocumentLink(key, anchor)` を通して、既存の権限付きヘッダで解決する。

本文コンポーネントRichTextEditorはsessionId、initialBody、onChange(body)を受け、文書ごとのProseMirror状態を持つ。forgetEditorSession(sessionId)で解放する。本文の見かけとCSSは閲覧と共用。CodeMirrorのコードブロックは単一のProseMirror履歴に参加し、language属性の初期値はmarkdown。Markの文字区間とキー付きSSDFの入れ子を往復させ、分割時は前半が元のキーを継承する。編集可能な一時状態も端末下書きに保持し、確定時に検証する。下書きはIndexedDBに利用者・セッション別に保存し、ログアウト時に消去する。

保存結果を確認できない場合は、要求IDと送信内容を保存し、同じ要求を再送する。更新時の送信内容には基準版も含まれる。以前の作成下書きは閉じたタブの候補も含めて親ごとに再開できる。送信済みの作成要求が残っている場合は、その要求を再送して結果を確かめ、作成済みの子Pageがあればその更新へ進む。編集中に保存要求を送った後で入力した箇所は次の保存に残す。別のタブで先に更新されていた場合はサーバーの最新版を表示できる。自分が変更した項目をその版に適用して再度保存するか、サーバーの版を採用するかを利用者が選ぶ。本文のない文書は「本文を追加」で初めて本文を持つ。

## Book・Pageのタグ

「文書」タブでタイトル、付与タグ、一言要約、概要を編集し、文書IDと階層を参照できる。本文の各タブに戻ると、元の選択範囲と編集履歴を引き継ぐ。タグが1行に収まらないときは「▼」で一覧を展開できる。「🔍」には、その文書に付与できるGlobal Tag、同じWorkShopのLocal Tag、所属BookのLocal Tagを表示する。同名のタグはスコープとIDで区別できる。

「＋」でBook LocalまたはWorkShop Localを選んで作成すると、タグを登録し、編集中の文書の下書きにも追加する。タグそのものは作成時に保存する。文書への付与と解除は、本文と一緒に「保存」で確定する。チップの「×」はその文書への付与を解除する。

## サーバー内の通知

権威サーバーの文書処理にDocumentHooksを渡す。文書・版・索引・要求結果と同一のBatchに登録済み購読者向けの配信待ちイベントを追加する。フィールドはevent_id、request_id、owner、workshop、document、parent、kind、revision、event_type（PageCreatedまたはDocumentUpdated）。文書版順で配信し、最後の完了記録より前に停止した処理を再起動後に再配送する。購読者は安定したIDを使い、event_idで副作用を冪等にする。

## 受入条件

既存7本文のキーを含む無編集往復、タイトルと本文H1の独立、書式・リンク・Markdownコードの保存、日本語IME、1024×640と狭幅での操作を検証する。両DBでヘッダとツリーからの新規作成、送信前の取消、作成直後のツリー反映と新規タブでの更新、4種の更新、別所有者・Global Tagへの書き込み拒否、再送・競合、検索・再索引、停止後の通知再配送、旧作成下書きを含む下書き復元・ログアウトを確認する。

構想資料はSousARCの「開発言語・ライブラリ・FW」。UI配置は[モックの編集画面](../../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx)、原本の扱いは[Pageの書き込み仕様](../frontend-implementation.md#page-write)、コード編集の連携は[ProseMirrorの公式例](https://prosemirror.net/examples/codemirror/)に基づく。
