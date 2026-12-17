# 本文の折りたたみ・囲み枠・ルビ・色

v0.3 の `bc49600` を基点に、v0.2 の `e83d23b` から見出し開閉、範囲の折りたたみ、Alert、色選択の操作を取り込む。文書は SSDF のまま扱う。v0.2 の合言葉、保存色・色の参照、Markdown 記法変換は対象外。ルビと任意の文字背景色は新たに実装する。

## SSDF v7

すべての新要素に通常の key と children を持たせる。先頭 H1、見出し、表題の形式を変えない。既存の表や横線と同様、必要になった時に版を上げ、保存済みの v7 は維持する。v6 以下に新要素があれば拒否する。

| type | 属性 | children |
| --- | --- | --- |
| collapse | title は省略可、default_close は必須の真偽値 | quote と同じブロック列 |
| box | title は省略可、kind は plain / note / tip / important / warning / caution | 同上 |
| ruby | reading は空白だけでない一行の読み | 改行のないインライン列。空の親文字、入れ子不可 |
| text_color / background_color | color は不透明な小文字の #rrggbb | インライン列。同じ種類を入れ子にしない |

タイトルは任意の装飾なしの一行。空欄は省略する。保存する title と reading は空白だけの値、制御文字、U+2028、U+2029 を認めない。開閉は本文から独立し、見出しは section の配下を対象にする。開閉で履歴・下書きは変更しない。折りたたまれた見出しや表に移動するときは祖先を開く。

## UI と担当の境界

- 親が web/src/reader/types.ts、web/src/editor/schema.ts と adapter.ts、リボン、設定窓、右クリック、Plugin と View の登録、統合、台帳を担当する。マークとノード名は SSDF と同名。属性も同名で省略時は null。マークは key, depth 付き。親が schema.ts に下記の specs を組み込む。
- A が crates/ssdf、外部APIのノード編集と型検証を担当する。plain_text の inline_text は親文字を返す。出力専用の平文では月影（つきかげ）を使う。検索は node_search.rs にてブロックの明示タイトルと中身、親文字を返す。読みの追加と抜粋の切り替えは F が統合後に行う。
- B が editor/blockFrames.ts で frameSpecs（collapse, box の NodeSpec を持つオブジェクト）、framePlugin（Plugin。nodeViews もここに登録）、revealEditorAnchor(view: EditorView, anchor: string): void、insertFrame(options: FrameOptions): Command、updateFrame(pos: number, options: FrameOptions | null): Command を export。null で解除。FrameOptions は editor/formatTypes.ts。設定用に編集領域の枠要素に data-frame 属性を付ける。親が右クリックで対象枠の開始位置を取得する。ブロックの子に .reader-frame-body、折りたたみの題に .reader-frame-title を使う。編集は初期展開。reader-section と reader-heading の親子関係、コピーを維持する。
- C が editor/inlineFormats.ts で formatSpecs（ruby, text_color, background_color の MarkSpec を持つオブジェクト、ruby を先頭）、inlineFormatPlugin（Plugin）、rubySelection(state: EditorState): { base: string; reading: string | null } | null、applyRuby(reading: string | null): Command、colorSelection(state: EditorState, name: ColorName): string | null | 'mixed' | undefined、applyColor(name: ColorName, color: string | null): Command を export。colorSelection は不可なら undefined、未指定は null。null の適用で解除。spec 定義は循環 import 時に schema に触れない。親が wrapperSelector に ruby と span[data-text-color], span[data-background-color] を追加する。
- D が widgets/ColorPickerWidget.tsx で ColorPickerWidget を名前付き export。引数は widgets/colorPickerTypes.ts。24色標準パレットとHEX、標準色選択、見本、色を解除、キャンセル、適用。候補変更だけでは onApply を呼ばない。
- E が reader 以下の閲覧表示・移動、編集と共通のスタイル、editor/linkOutlineTree.ts を担当。枠のクラスは .reader-frame と .reader-box または .reader-collapse、data-kind、子は .reader-frame-title と .reader-frame-body。色は span の style に color / background-color、ルビは ruby と rt。編集時の開閉ボタン自体は B が担当する。
- G が web/tests/e2e の新規試験。ボタン名は「挿入」の「折りたたみ」「囲み枠」、「基本」の「ルビ」「文字色」「背景色」。各窓名はボタンと同じ。入力欄は「タイトル」「初期状態を閉じる」（既定チェック）「種類」（通常・補足・ヒント・重要・警告・注意）「読み」「HEX」。決定は「適用」。右クリックに「折りたたみの設定」「囲み枠の設定」、各設定窓で「解除」。ルビも窓で「解除」。色の解除は「色を解除」後に「適用」。未指定のタイトルは折りたたみなら「詳細」、通常枠なら表示なし、それ以外は種類名を表示する。

いずれも窓の確定時に一操作として履歴へ反映する。キャンセルや Esc、編集中の対象喪失で適用しない。新規の枠は同一親の選択段落全体、未選択は空段落を含む枠を挿入。ルビは段落またはセル内の選択全体に1つの読みを付け、再編集と解除を可能にする。複数セルの色は空セルを飛ばして文字に適用。複合例は重要枠内の「月影」に読み「つきかげ」、文字色 #3366cc、背景色 #fff0aa を付けて折りたたみ、その中の見出しへのリンクと読み検索を確認する。
