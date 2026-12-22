# 「参照」タブで文書の一部を再利用する

**現在地**　[本体の「参照」タブ](../../implement/document-references.md)で、従来のブロックに加えて表の行・矩形・実セルと段落や通常セルの範囲を扱える。v14 で[本文関数から1件を選ぶ輸出・輸入](../../implement/body-functions.md#別文書に1件だけ渡す)も加わった。参照元・Book 健全性の照会は [v13 の仕様](../../implement/reference-v13.md)を参照。[通常リンクの点検範囲](remaining.md#通常リンクの移動と一括点検)と、[本体とモックの違い](#今使える操作とモックの違い)を整理した。

## v0.2 から採用した範囲

v0.2 の参照版は `e83d23b`。旧版のパスはそのリポジトリのルートから示す。v0.3 は `253aa66` の[文書参照](../../implement/verification.md#reference-review)、`edb982e` の[表関数を含む再取得](verification.md#表関数を使った参照の照合)、`02f0389` の[部分参照と点検](verification.md#部分参照の追加後)を確認した。`4fa465a` で[文書取得と一括出力](verification.md#文書の一括出力の実装後)を再確認した。[保存仕様](../../implement/document-references.md#ssdf)も参照。

| 観点 | v0.2 の根拠 | v0.3 での扱い |
| --- | --- | --- |
| 輸出と参照 | `crates/sousarc-document/src/document/expression.rs:84` に `export`・`reference` と短縮形 | [輸出 ID](../../../crates/ssdf/src/document/reference.rs#L39)を文書内で維持する。未輸出の範囲・要素は取寄で指定する。旧式を文字列から自動実行しない。 |
| 目次 | `crates/sousarc-document/src/document/outline_directive.rs:37` と同 `:312` | 既定の開き方、原文の見出し、Markdown の階層リンクを採用。WYSIWYG で対象と初期展開を変更できる。 |
| スニペット | `crates/sousarc-document/src/document/snippet.rs:12`、同 `:52`・`:457` | [原文の見出し経路に対する条件](../../../crates/ssdf/src/document/resolution/snippet.rs#L165)と表の表示上限を採用。表の行は [`row` 指定](../../../web/tests/e2e/reference-picker.spec.ts#L171)に対応する。旧アンカーから新しい行キーへの自動変換は未実装。 |
| 文書取得 | `crates/sousarc-mcp/src/tests.rs:3072` では省略時に展開し、原文を明示指定 | [REST・MCP の閲覧形式](../../../crates/content/src/external/tests/resolution/selection.rs#L145)では、文書・節・ノードの式と参照を既定で展開する。[一括取得](remaining.md#一括取得の使い分け)も同じ。`resolution=source` は参照位置の印を表示し、参照先を取得しない |
| 検索 | `crates/sousarc-workspace-query/src/search.rs:40` と同 `:71` に解決結果と診断 | [展開指定時](../../../crates/documents/src/search.rs#L377)に限り、表示された語と関数の表示値で利用側を検索する。 |

## 今使える操作とモックの違い

「人物設定」の隊長を「第一章」に載せる。設定の作者が再利用する範囲を決めるなら**輸出と輸入**、章の作者だけで選ぶなら**取寄**を使う。いずれも閲覧権限が必要で、開き直し・再取得時に保存済みの変更に追従する。

| 目的 | 本体の操作 | 単独モックとの違い |
| --- | --- | --- |
| 隊長の名前だけを載せる | 段落で「青葉」を選び「参照」→「輸出」。元文書の保存後、利用側の「隊長は」と「です」の間に輸入 | モックの「行を輸出」は選択例の操作名。本体は選択範囲と「この行」を区別する |
| 部分表を載せる | 「取寄」で表の行または矩形を指定。結合を切る場合は拡大を確認する | 本体は[実セルの並びと結合の被覆](../../../crates/ssdf/src/document/grid_target.rs#L158)を照合する |
| 年齢の合計だけを載せる | 元の関数セルを輸入・取寄するか、本文関数の合計だけを輸出・輸入する。通常セルに入れると[別文書の計算にも使える](verification.md#文書内の型と別文書への輸入) | 本体では同じ文書の表なら本文関数で直接集計できる。外部入力を直接受ける `selected()` はモックの案 |
| 出典付きの抜粋や目次を置く | [スニペットと目次](#スニペットと目次)を置く。目次は自文書や他文書を選べる | 本体の見出し収集、再取得、権限判定は[画面試験](../../../web/tests/e2e/document-references.spec.ts#L202)で確認する |

[選択の解釈](../../../web/src/editor/referenceActions.ts#L72)と[挿入先の判定](../../../web/src/editor/referenceActions.ts#L113)を分ける。挿入結果は読取専用。「変更」は現在の指定から始まり、「解除」は結果も残さず参照を外す。輸出側の「解除」は定義だけを外す。結果だけを輸出しても元文書の閲覧権は必要。

### 行とブロックの選び方

| 元の選択 | 指定と結果 | 挿入先 |
| --- | --- | --- |
| 1段落または通常セルの一部 | `range`。装飾・リンクを残し、ルビ・画像・参照は全体で選ぶ | 段落内、通常セル内 |
| `昼は港↵夜は城` の後半 | [「この行」](../../../web/src/editor/ReferenceTargetPicker.tsx#L30)は明示した改行で区切って「夜は城」。折返しは無視し、改行自体は除く。CRLF は1つの改行 | 同上 |
| 単一セル | `cell`。カーソル位置の実セルを選ぶ。関数セルなら計算結果。セル内の文字を選んでいる場合は範囲指定もできる | 同上。式欄に参照ノードは置かない |
| 関数の出力1件 | 輸出時に [`result` の対象を選ぶ](../../../web/src/editor/ReferenceTargetPicker.tsx#L245)。未輸出なら[関数を含む文中範囲やブロック全体を取寄](verification.md#部分参照と式の対応範囲)できる | 1件を輸入する場合は結果の型で決まる。数値・文字列・インライン列は段落内や通常セル内、箇条書きはブロック位置 |
| 表の連続行・矩形 | `row` は列を追加すると広がる。`rect` は選択時の実セルを保つ。[結合の拡大確認](../../../web/tests/editor-reference-v13.test.ts#L356)が必要な場合がある | 表を表示できるブロック位置 |
| 見出し「隊員」 | `heading` なら見出しだけ、`section` なら本文と下位の節も含む | ブロック位置 |
| 表全体・段落・画像など | `table` か `blocks`。複数なら同じ親の連続した兄弟に限る | ブロック位置。段落をまたぐ部分範囲は表せない |

「関数」で選ぶ矩形は見出しを除いた[式の座標](remaining.md#d-の範囲ごとの判断)で集計する。「参照」の矩形は見出しも含む格子から選び、表の外にある入力も[元文書で計算して表示](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L109)する。

### スニペットと目次

- **スニペット**は文書全体から「全体」「見出しのみ」「節」を選ぶ。「全体」は冒頭からの抜粋。「見出しのみ」と「節」では祖先を含む見出しの経路を空白区切りの全語で絞る。例えば「北部 港」は「北部 › 港」の見出しに一致し、「節」ならその直下の本文も付ける。本文だけに「港」があっても一致しない。
- 文書単位では見出しの深さを選べる。[個別指定](../../../crates/ssdf/src/document/reference.rs#L391)では検索と深さを外し、見出しに「見出しのみ」か「節」、表・連続行に「全体」を使う。`rect`、`cell`、`range` はスニペットの対象外。旧版の表の行の処理は `crates/sousarc-workspace-query/src/snippet.rs:392` を参照。
- **目次**は原文の H1 から見出しを文書順に読む。取り込んだ節や生成した目次を再収集しない。初期展開レベルは 0〜6、既定2。開閉状態と見出しの有無を区別する。[未保存の見出しの試験](../../../web/tests/e2e/reference-editor.spec.ts#L111)もある。

**計算結果を含む表**　[表示上限](../../../crates/ssdf/src/document/resolution/snippet.rs#L19)は先頭8列・データ4行。先頭行見出しがあれば別に表示し、指定行数には含める。表示外の列のエラーは抜粋には含めないが、[表示する式が必要とする入力](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L502)は範囲外でも読む。空欄の理由や元の式は[Book の検査](runtime.md#参照内で計算に失敗した場合)で確認する。

## 更新と修復の提案

**現行の修復**　輸出の改名や範囲変更では ID を維持する。連続していた複数ブロックが分断された場合、元文書では[「輸出一覧」で修復か解除](../../implement/document-references.md#参照が切れたとき)を求める。一方、利用側は、輸出の削除や取寄対象の消失後も指定を保持し「変更」から選び直せる。削除後に同じ名前で新設した輸出は別の ID であり、既存の輸入を結び直さない。

**部分輸出（D3）**　[編集中の範囲の更新](../../../web/src/editor/referenceRanges.ts#L96)で外側の加筆を除く。端点消失時は下書きを保ち、元文書で同じ ID の範囲を選び直す。個々の輸入を修正する必要はない。

**未輸出の部分取寄（D4）**　[原文の指定と照合値](ssdf.md#本文を取寄するために必要な版の情報)を保存する。元文書で同じキーの `Beryl` が `Keryl` に変わると、5文字全体の取寄は変更に追従する。中央の `ery` だけを取寄した場合は、その3文字が今も一意でも[再選択になる](verification.md#同じ文字要素を全体と部分で取寄する)。元の文字要素の途中を指定し、要素の文字が変わったため。同じ語を検索して追従する処理はない。

### 一覧とエラーからの戻り方

- **変更前**　編集画面の「参照」→「参照元」で元文書と輸出 ID ごとの[保存済みの直接の輸入](../../../crates/documents/src/index/usages.rs#L48)を数える。取寄も別枠で表示できる。目次・抜粋・通常リンクは集計外。同じ対象を使う箇所は利用側の節と挿入キーで区別し、[2番目の利用箇所へ直接移動](../../../web/tests/e2e/reference-partial.spec.ts#L129)できる。
- **変更後**　Book の「参照の健全性」で、[未参照の式](../../../web/tests/e2e/reference-partial.spec.ts#L144)を含む式と参照を確認。[本文関数は出力ごとに修正できる](../../../web/tests/e2e/body-functions.spec.ts#L221)。問題箇所と[元の式](../../../web/tests/e2e/reference-partial.spec.ts#L321)を開き分け、保存後に再検査する。件数は原因の数と異なる。[照会の上限と対象](../../implement/reference-v13.md#参照元と-book-健全性の照会)

| 状態 | 対応 |
| --- | --- |
| `missing_export`・`missing_target` | 輸出 ID または指定先を確認する。利用側で「変更」を選ぶか、元文書の定義を修復する |
| `incompatible` | 文中の輸入が表全体を指すなど配置と不一致。元の種別に直すか、挿入先に合う対象を選び直す |
| `reselect` | 以前の表示を隠す。[元の原文を選んで再指定](../../../web/tests/e2e/reference-picker.spec.ts#L133)する。キャンセルでは元の指定を保持 |
| `cycle`・`formula`・`empty` | 循環の経路・失敗した式・空の抜粋を区別し、参照の指定や式、抜粋条件を見直す |
| `unavailable`・`limit` | 未確認として扱う。閲覧不能と削除は同じ表示。上限に達した場合は対象を小さくする |

## v0.3 の現状と拡張する箇所

旧版の[通常の内部リンク切れの修復](#参照元と健全性)は独立した残件。現行の「リンク先を確認」は[リンクの形式](../../../web/src/editor/schema.ts#L26)を調べる。節や表が消えた場合は[リンクを開いたときに通知](../../implement/document-links.md#移動)する。[Book 一括検査の追加案](remaining.md#通常リンクの移動と一括点検)を参照。旧版の言語別原稿・概要の区別も移行時に残す。

### 権限と一時保存

輸出は閲覧権限を付与しない。取得した本文や出典名は指定に含めない。ブラウザーは[版の照合](../../../web/src/references/sources.ts#L103)を経て表示し、拒否やセッション変更を検知すると関連する表示や候補を破棄する。常時監視や即時通知は前提にしない。照会は[表示可能な原文](../../../crates/documents/src/api/reference_usages/tests.rs#L235)に限り、[移動前にも版とアクセスを再確認](../../../web/src/references/inspection.ts#L50)する。

[「参照」タブの輸出](../../implement/document-references.md)は他の文書で使える範囲を定義する。[「Markdown 一括出力」](../../implement/document-export.md)は選んだ文書の保存済みの内容を配布する。後者は元文書に輸出定義を追加しない。配布後の ZIP は元文書の変更に追従しないので、最新版が必要なら再出力する。

## v0.2 で確認した挙動

以下のパスと行番号はすべて v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` のもの。旧構文の例は比較用である。

### 輸出と参照

`{{e:leader|Beryl}}` は値を定義し、`{{r:sousarc:page:〈ページID〉|leader}}` は対象文書のキーを引く。長い名前の `export`、`reference` も受け付ける。定義が重複すれば無効で、参照先が未取得の公開文書なら保留する。公開先の解決失敗は理由を伏せて「利用不可」にまとめる。解決時は対象文書の定義が一つか確かめ、定義の原文を評価する。置換済みの文字列は再評価しない。表セル間のテストでは Markdown に `Beryl`、HTML にリンク、解決結果に出典が残る。未輸出の任意範囲を指定する機能とは区別できる。

- 構文と定義　`crates/sousarc-document/src/document/directive.rs:714`、`crates/sousarc-workspace-query/src/directives.rs:1585`
- 参照と評価　`crates/sousarc-workspace-query/src/directives.rs:1197`、`crates/sousarc-workspace-query/src/directives.rs:1247`、`crates/sousarc-workspace-query/src/directives.rs:1886`、`crates/sousarc-workspace-query/src/directives/evaluation/calls.rs:125`
- 表・公開文書のテスト　`crates/sousarc-workspace-query/src/tests.rs:150`、`crates/sousarc-workspace-query/src/tests.rs:284`

### 参照元と健全性

輸出元とキーごとにローカルの参照元をページ分けし、文書数と出現数を分けて集計する。未解決一覧は構文不正・対象なし・輸出なし・重複を区別し、公開先の保留を混ぜない。別に本単位の検査があり、言語・本文／概要を保って記述位置を示す。動的な対象や公開先の保留は未確認として扱う。

- 一覧と表示　`crates/sousarc-workspace-query/src/export_relations/mod.rs:385`、`sousarc-static-doc/portal/export-relations.js:989`、`sousarc-static-doc/portal/export-relations.js:1010`
- 件数と未解決理由のテスト　`crates/sousarc-workspace-query/src/export_relations/tests.rs:140`、`crates/sousarc-workspace-query/src/export_relations/tests.rs:187`
- 本の検査と修復テスト　`crates/sousarc-workspace-query/src/export_relations/book_health.rs:317`、`crates/sousarc-workspace-query/src/export_relations/book_health.rs:498`、`tests/browser/export-relations.spec.js:603`、`tests/browser/export-relations.spec.js:667`

### スニペット

独立した段落に置く。文書全体のほか、見出し・表・表の行をアンカーで指定できる。`full` は全体から、`headings` は見出し、`sections` は見出しと直下本文を抜粋する。検索語は祖先を含む見出しの経路に対する大文字小文字を区別しない全語の部分一致で、`full` と併用できない。アンカー付きでは検索と見出し深さの明示を禁止し、表・表の行は `full` に限る。既定は24行・節ごと360字・深さ6・改行保持・通常の見出しで、上限は60行・節ごと480字。対象内の参照を解決してから抜粋し、内側のスニペットは再展開しない。

- 条件　`crates/sousarc-document/src/document/directive.rs:26`、`crates/sousarc-document/src/document/directive.rs:353`、`crates/sousarc-document/src/document/directive.rs:1122`、`crates/sousarc-workspace-query/src/snippet.rs:452`
- 抽出と展開　`crates/sousarc-document/src/document/snippet.rs:62`、`crates/sousarc-document/src/document/snippet.rs:457`、`crates/sousarc-workspace-query/src/directives.rs:1055`、`crates/sousarc-workspace-query/src/directives.rs:1396`
- 配置・展開・条件のテスト　`crates/sousarc-document/src/document/tests.rs:226`、`crates/sousarc-workspace-query/src/tests.rs:401`、`crates/sousarc-workspace-query/src/tests.rs:1506`、`crates/sousarc-workspace-query/src/tests.rs:1628`、`crates/sousarc-document/src/document/directive.rs:2082`

### 目次

単独の `{{index}}` は記述した文書を対象とし、`target` で別文書も選べる。`default-open` は0〜6、既定2で、見出しの出力範囲は変えない。閲覧時は表示まで読込を遅らせ、ページ取得中に対象や版が変われば取り直す。一覧カードはリンクだけ、検索は目次を除外する。解決済み出力では原文の見出しを使い、自文書の目次を再帰展開しない。

- 構文と配置テスト　`crates/sousarc-document/src/document/outline_directive.rs:20`、`crates/sousarc-document/src/document/outline_directive.rs:83`、`crates/sousarc-document/src/document/outline_directive.rs:475`
- 表示と出力　`sousarc-static-doc/portal/document-index.js:49`、`sousarc-static-doc/portal/document-index.js:85`、`crates/sousarc-workspace-query/src/directives/index.rs:88`
- テスト　`tests/browser/document-index.spec.js:3`、`crates/sousarc-workspace-query/src/tests/document_index.rs:174`

## 確認できた範囲

[既存テストと現行の閲覧用変換を確認した結果](verification.md)を参照。旧版のブラウザ試験はソースで照合した。版をまたぐ部分選択に使える編集履歴の保持や、閲覧者別の失効の即時通知は前提にしない。履歴が不足する場合は再選択、権限を確認できない場合は非表示とする。
