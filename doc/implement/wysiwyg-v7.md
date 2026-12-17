# 折りたたみ・囲み枠・ルビ・文字色・背景色

「挿入」の **枠** で段落をまとめ、「基本」の **文字装飾** で本文に読みや色を付ける。例えば「夜の記録」を開くと、見出し「月光の観察」の下に重要枠があり、「月影」に読みと2色が付いている。画像はローカルHTTPSで保存したPageをChromiumで開いたもの。

![初期状態が閉じた範囲を開いた閲覧画面。見出しと重要枠、青い月影と黄色い文字背景](wysiwyg-v7/reading.png)

## 段落をまとめる・開閉する

| 操作 | 結果 |
| --- | --- |
| 同じ親にある連続した段落を選び「挿入」→「折りたたみ」または「囲み枠」 | 両端が段落の途中でも、それぞれ段落全体を囲む。見出しや表をまたぐ選択では作成できない |
| 文字を選ばず挿入 | 空の段落が1つ入った枠を作り、中にカーソルを移す。文末の枠の下の余白をクリックして入力すると、枠の後に段落ができる |
| 枠内を右クリック、または本文で Shift+F10 | 対象の枠の設定からタイトルや種類、初期状態を変更できる。「解除」は中身を残して枠だけを外す。閉じた折りたたみはタイトルを右クリックできる |
| 折りたたみのタイトルを押す | その範囲を開閉する。タイトル省略時は「詳細」。閲覧時の初期状態は既定で閉じる。編集開始時は開く |
| 本文がある見出しの左の矢印を押す | 見出しを残して、その節の本文と下位の節を開閉する。編集中は見出しの右クリックまたは Shift+F10 からも操作できる |

囲み枠の種類は通常・補足・ヒント・重要・警告・注意。タイトルを空欄にすると、通常枠は本文だけを表示し、プリセットは種類名を表示する。枠を入れ子にするには、外側の枠を作った後に内側の段落を選ぶ。

開閉操作は保存、下書き、取り消し履歴に影響しない。タイトルや初期状態の設定変更は本文の編集として記録する。節や表へのリンクは閉じた祖先を開く。本文検索では結果が節単位なので、該当節の本文中にある折りたたみも開く。下位の節は独立した開閉状態を保つ。

[挿入と解除](../../web/src/editor/blockFrames.ts#L42)・[開閉状態](../../web/src/editor/blockFrames.ts#L107)・[編集時の移動](../../web/src/editor/blockFrames.ts#L262)・[閲覧時の移動](../../web/src/reader/readerAnchors.ts#L3)

## ルビと色を付ける

段落、リスト、引用、枠内の本文、表のセルで使える。見出し、表題、コードブロックは対象外。

1. 「月影」を選び「基本」→「ルビ」で「つきかげ」と入力する。「適用」で親文字全体に読みが1つ付く。既存の親文字の中にカーソルを置いて同じ窓を開くと、読みを修正・解除できる。
2. 「文字色」に `#3366cc`、「背景色」に `#fff0aa` を適用する。背景色が付くのは文字の範囲。文字を選んでいないときは、次に入力する文字の色を指定する。
3. 色だけを消すには、対象を選び、該当する色の窓で「色を解除」→「適用」。Esc または「キャンセル」では本文を変更しない。

ルビは改行を含まない1段落または1セル内に限る。既存のルビを途中から範囲外まで選んだ場合は分断を防ぐため操作できない。色は複数の段落やセルにも適用できる。セル範囲の空セルは空のまま残る。選択内に異なる色がある場合はリボンに2色の印を表示する。

[読みの適用](../../web/src/editor/inlineFormats.ts#L94)・[ルビの分断防止](../../web/src/editor/rubyIdentity.ts#L69)・[色の適用](../../web/src/editor/inlineFormats.ts#L153)

## 共通カラーピッカー

![幅360pxで開いた文字色の設定窓。24色のパレット、HEX入力、標準の色選択、見本、解除と適用](wysiwyg-v7/picker.png)

24色の見本、HEX入力、ブラウザー標準の色選択を同じ候補に同期する。HEXは3桁または6桁で、先頭の `#` と英字の大文字・小文字は任意。色見本では矢印で移動し、Space または Enter で候補を選ぶ。入力が不正なときは「適用」を無効にする。

[ColorPickerWidget](../../web/src/widgets/ColorPickerWidget.tsx#L22) は編集中の文書を参照しない。呼び出し側が [ColorPickerProps](../../web/src/widgets/colorPickerTypes.ts#L8) で追加パレットと見本の描画を渡せる。これにより、利用者別の保存色などを追加するときも色の適用処理は共用できる。現在の[呼び出し側](../../web/src/editor/FormatDialog.tsx#L80)は、もう片方の色が単一なら見本にも反映する。色の候補は窓の中で保持し、適用時だけ正規化した値または解除を表す `null` を返す。

## SSDF v7 と検索

新要素はすべて文書内で一意の `key` と `children` を持つ。必要なときに版を上げ、保存済みの v7 は最後の新要素を削除した後も維持する。旧版にこれらの要素を混ぜた全文保存は拒否する。節、見出し、表題の形式は従来どおり。

| type | 属性 | children |
| --- | --- | --- |
| `collapse` | 任意の `title`、必須の真偽値 `default_close` | 引用と同じブロック列 |
| `box` | 任意の `title`、必須の `kind` は `plain` / `note` / `tip` / `important` / `warning` / `caution` | 同上 |
| `ruby` | 必須の `reading` | 改行のないインライン列。空の親文字とルビの入れ子は禁止 |
| `text_color` / `background_color` | 必須の `color` は不透明な小文字の `#rrggbb` | インライン列。同種の色の入れ子は禁止 |

タイトルと読みは装飾なしの1行。空白だけの値、制御文字、U+2028、U+2029 は保存できない。タイトルの空欄は属性を省略する。HTMLとMarkdown出力は枠、ルビ、色にHTML要素を使う。Markdownの表示側でHTMLが無効な場合は表現が制限される。平文出力は「月影（つきかげ）」の形で読みを添える。

検索は「月影」と「つきかげ」を同じ本文ノードの別々の検索対象にする。読みで一致しても、抜粋には親文字のある元の文を使う。明示した枠のタイトルも検索できる。色コードや省略時の既定タイトルは検索語に加えない。

[保存時の版判定](../../web/src/editor/adapter.ts#L146)・[SSDFの検証と出力の試験](../../crates/ssdf/tests/v7.rs)・[検索用の読みと位置](../../crates/ssdf/src/document/node_search.rs#L78)・[前方一致](../../crates/documents/src/index.rs#L161)・[詳細検索](../../crates/documents/src/search/projection.rs#L373)

## v0.2 との対応と実装の選択

参照した v0.2 は `e83d23b56a26c438b2436c1d40a625e4568b19c7`。v0.3 の比較元は `bc4960058a3a114290742e7ceb2376503613aed6`。

| v0.2 の参照箇所 | v0.3 で取り込んだ操作 |
| --- | --- |
| `crates/sousarc-document/src/document/collapse.rs:24`、`sousarc-static-doc/portal/collapse-settings-window.js:6` | タイトルと初期開閉の設定 |
| `sousarc-static-doc/portal/editor-fold-state.js:4`、`sousarc-static-doc/shared/bookshelf/collapsible-sections.js` | 見出しごとの一時開閉 |
| `crates/sousarc-document/src/document/extension.rs:29` | 5種のAlertに通常枠と任意のタイトルを追加 |
| `sousarc-static-doc/portal/theme-color-picker.js:35` | 色候補を見本で確認する操作。文字色と文字背景色で共用 |

合言葉、保存色・色の参照、Markdown記法の自動変換は今回の対象外。ルビと任意の文字背景色はv0.3で追加した。

編集では[ProseMirrorのNodeView・MarkView・Decoration](https://prosemirror.net/docs/ref/#view)を使い、枠のタイトルや読み、開閉ボタンを本文の入力領域と分けた。閲覧では[details](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/details)と[ruby](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/ruby)を使用する。設定窓は既存のWindowWidgetに[Reactの制御入力](https://react.dev/reference/react-dom/components/input)と[標準色選択](https://developer.mozilla.org/en-US/docs/Web/HTML/Reference/Elements/input/color)を組み合わせた。追加のランタイム依存はない。
