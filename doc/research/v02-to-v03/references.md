# 「参照」タブで文書の一部を再利用する

**現在地**　[本体の「参照」タブ](../../implement/document-references.md)で、見出し・節・表・連続ブロックの輸出・輸入・取寄、目次、スニペットが使える。[単独モック](mock.html)で試せる行・文字・セル単位の指定は[今後の拡張案](remaining.md#d-の範囲ごとの判断)。輸出の一覧は自分の定義を管理する画面で、[利用箇所の一覧と一括検査](remaining.md#c-の一覧と一括検査)は未実装。

## v0.2 から採用した範囲

v0.2 の参照版は `e83d23b`。旧版のパスはそのリポジトリのルートから示す。v0.3 は `253aa66` の[文書参照](../../implement/verification.md#reference-review)と `edb982e` の[表関数を含む再取得](verification.md#表関数を使った参照の照合)を確認した。[保存仕様](../../implement/document-references.md#ssdf)も参照。

| 観点 | v0.2 の根拠 | v0.3 での扱い |
| --- | --- | --- |
| 輸出と参照 | `crates/sousarc-document/src/document/expression.rs:84` に `export`・`reference` と短縮形 | [輸出 ID](../../../crates/ssdf/src/document/reference.rs#L18)を文書内で維持する。未輸出のブロックは取寄で指定する。旧式を文字列から自動実行しない。 |
| 目次 | `crates/sousarc-document/src/document/outline_directive.rs:37` と同 `:312` | 既定の開き方、原文の見出し、Markdown の階層リンクを採用。WYSIWYG で対象と初期展開を変更できる。 |
| スニペット | `crates/sousarc-document/src/document/snippet.rs:12`、同 `:52`・`:457` | [原文の見出し経路に対する条件](../../../crates/ssdf/src/document/resolution/snippet.rs#L99)と表の表示上限を採用。行アンカーは後続の作業。 |
| 文書取得 | `crates/sousarc-mcp/src/tests.rs:3072` では省略時に展開し、原文を明示指定 | [通常は原文](../../../crates/content/src/external/tests/resolution.rs#L111)。REST・MCP は要求に応じて文書全体の Markdown・annotated を展開する。 |
| 検索 | `crates/sousarc-workspace-query/src/search.rs:40` と同 `:71` に解決結果と診断 | [展開指定時](../../../crates/documents/src/search.rs#L377)に限り、表示された語と関数の表示値で利用側を検索する。 |

## 今使える操作とモックの違い

「人物設定」の隊長を「第一章」に載せる。設定の作者が再利用する範囲を決めるなら**輸出と輸入**、章の作者だけで選ぶなら**取寄**を使う。いずれも閲覧権限が必要で、開き直し・再取得時に保存済みの変更に追従する。

| 目的 | 本体で可能な操作 | 今後の案 |
| --- | --- | --- |
| 隊長の説明を載せる | 段落にカーソルを置いて「輸出」。1段落全体に名前を付けて保存し、別文書で「輸入」から選ぶ | 段落の中の「青葉」だけを「行を輸出」で選び、「隊長は」と「です」の間に輸入する |
| 設定表を載せる | 「取寄」で表全体を指定する。元文書に輸出定義を書き込まない。セルにカーソルがある状態での輸出も表全体 | 1セルを文中に差し込む。複数セルは矩形の表として別のブロックにする |
| 年齢の合計だけを載せる | 元文書に集計だけの1行1列の表を作り、表全体を輸出・輸入する。[1セルの表で再取得を確認](verification.md#表関数を使った参照の照合) | 既存の実セルを段落内に差し込む D2 と、利用側の式で外部値を計算する拡張は別に検討する |
| 出典付きで抜粋する | 「スニペット」で文書・見出し・表から条件を指定する | 旧版の表の行アンカーにも対応する |
| 見出しを並べる | 「目次」で自文書または別文書と初期展開レベルを選ぶ | 既存の目次をそのまま利用する |

[選択の解釈](../../../web/src/editor/referenceActions.ts#L40)と[挿入先の判定](../../../web/src/editor/referenceActions.ts#L56)は別々に行う。段落の一部分を選んでも、その区間を輸出したり上書きしたりはできない。原文の[連続ブロック](../../../web/src/editor/referenceTargets.ts#L37)は親と並びを照合する。[保存できる2文書の例](ssdf.md#v11-で往復できる2文書)で、利用側の `block_reference` と輸出元の `metadata.exports` を照合できる。

挿入結果は読み取り専用。選択後の「変更」は現在の指定から始める。「解除」は挿入した参照だけを削除し、結果を本文に残さない。輸出側の「解除」は定義だけを外す。[本体の操作例](../../implement/document-references.md#人物設定を第一章で使う)と[関数セルを含む選択のプレビュー](../../../web/tests/e2e/reference-editor.spec.ts#L84)を参照。

**表関数での範囲指定との違い**　「関数」タブの集計で選択した矩形は、式の引数にして1つの数値を得る。「参照」タブは現在も表全体を対象にする。閲覧者には元文書の閲覧権が必要で、結果表だけの輸出は元文書の一部に閲覧権を付ける操作ではない。

### 行とブロックの選び方

以下は拡張後の例。上の4行は未実装で、末尾2行が現在のブロック指定に相当する。操作名はモック上の案を含む。

| 元の選択 | 操作と結果 | 挿入先 |
| --- | --- | --- |
| 1段落の一部 | 「行を輸出」または取寄の「行」。選択したインライン列の装飾・リンク・ルビ・画像を保つ | 段落内、通常セル内 |
| `昼は港↵夜は城` の後半 | カーソルを置き「この行」を選ぶと「夜は城」。段落端と明示改行を境界にし、画面の折返しと末尾の改行は含めない | 同上。手動選択でまたいだ段落内の改行は残す |
| 単一セル | 通常セル内の選択、または「セル全体」で実セルの中身を取得。関数セル全体は評価結果だけを表示。結合部分は所有セルを強調して確認する | 同上。行列番号で隣のセルへ乗り換えない |
| 表の矩形範囲または行全体 | 「ブロックを輸出」または取寄の「表の範囲」。表のキーと実セルの並びを記録し、結合を途中で切る場合は拡大して再確認する | 表の抜粋ブロック。段落内には挿入しない。データ1セルだけなら「セル全体」も選べる |
| 見出し「隊員」 | 「ブロックを輸出」または取寄の「ブロック」から「見出しのみ」なら見出し1個、「節全体」なら本文と下位の節も含む | ブロックを挿入できる位置 |
| 段落・表・画像など | ブロック全体を選択。複数なら同じ親の連続した兄弟に限り、表は見出しや結合を含む | 同上。段落途中なら「段落の後へ」を提示する |

段落をまたぐ部分選択では「ブロック全体を選び直す」を案内する。空範囲、ルビの途中、表をセルに入れる指定は確定できない。参照を関数セルの式と混在させない。`cell_ref(self, 0, 1).inner()` は現在の表の見出しを除く1行目2列目のインライン列を座標で読む式で、別文書のセルを追う取寄とは用途が違う。Markdown の `{{…}}` や本文の式は文字として扱い、`export` と `reference` を関数にしない。

表の範囲を本文に使う例では、人物表の「名前」と「年齢」2列を選び「ブロックを輸出」→「主要人物」とする。別文書で「参照」→「輸入」→「主要人物」を選んで段落の後へ挿入する。未輸出の1セルの値だけを文章中へ置くときは「取寄」→「セル全体」。どちらも値の編集には追従する。範囲の間に列が入る、実セルが結合で消えるなど、同じ矩形を確認できないときは再選択させる。元文書の編集者が同じ輸出IDの範囲を更新すれば、輸入側は更新後の指定を使う。

### スニペットと目次

- **スニペット**は文書全体から「全体」「見出しのみ」「節」を選ぶ。「全体」は冒頭からの抜粋。「見出しのみ」と「節」では祖先を含む見出しの経路を空白区切りの全語で絞る。例えば「北部 港」は「北部 › 港」の見出しに一致し、「節」ならその直下の本文も付ける。本文だけに「港」があっても一致しない。
- 文書単位では見出しの深さを選べる。[個別指定の制約](../../../crates/ssdf/src/document/reference.rs#L286)では検索と深さを外し、見出しを対象に「見出しのみ」か「節」、表を対象に「全体」を使う。対象の種類に `section` や `blocks` を直接指定することはできない。[条件の試験](../../../crates/ssdf/src/document/v11_tests.rs#L434)と[表示量の上限](../../implement/document-references.md#ssdf)を参照。旧版の表の行は `crates/sousarc-workspace-query/src/snippet.rs:392` に分岐がある。**D1 で行を直接指定できるようにしても、スニペットの個別対象を許可する変更が別途必要**。
- **目次**は原文の H1 から見出しを文書順に読む。取り込んだ節や生成した目次を再収集しない。初期展開レベルは 0〜6、既定2。開閉状態と見出しの有無を区別する。[未保存の見出しの試験](../../../web/tests/e2e/reference-editor.spec.ts#L111)もある。

**計算結果を含む表**　[スニペットの表](../../../crates/ssdf/src/document/resolution/snippet.rs#L491)は文字列の抜粋になる。計算できなかったセルも空欄になるため、空欄の数から未入力や異常の件数は決められない。表の書式とエラー位置を確認するには輸入・取寄で表全体を開き、詳しい原因は元文書の式で確認する。[点検するときの判断](runtime.md#参照内で計算に失敗した場合)

## 更新と修復の提案

**現行の修復**　輸出の改名や範囲変更では ID を維持する。連続していた複数ブロックが分断された場合、元文書では[「輸出一覧」で修復か解除](../../implement/document-references.md#参照が切れたとき)を求める。一方、利用側は、輸出の削除や取寄対象の消失後も指定を保持し「変更」から選び直せる。削除後に同じ名前で新設した輸出は別の ID であり、既存の輸入を結び直さない。

**部分輸出の案（D3）**　編集中に両端の外側に足した文字は含めない。「青葉」を「紅葉」に全面置換して境界が消えた場合は、元文書で範囲を確認して同じ ID で指定し直す。輸入したすべての文書で個別に選び直す必要はない。

**未輸出の部分取寄の案（D4）**　元文書を編集できないため、利用側には[選択時の本文の版と境界](ssdf.md#本文を取寄するために必要な版の情報)を記録する。次の順で確認する。

1. 同じ段落または実セルの中で、選択時の版、両端のノードキーとその中の境界を使う。範囲は開始を含み終了を含まない。文字列の境界は書記素単位、画像とルビは各1要素とし、画面の位置やバイト数を流用しない。
2. 例として `集合👩🏽‍🚀は青葉へ` で「青葉」に「あおば」のルビがあるとする。「👩🏽‍🚀は青葉」を選ぶと、絵文字の途中や読みだけを切り出さない。前に別の段落が増えても、元の段落と選択境界が変わらなければ同じ範囲を表示する。
3. 版が変わったら両端の連続性を確かめる。例えば独立したインライン要素全体なら同一キーの両端を使える。文字列の途中にある端点は編集履歴などで一意に対応できる場合だけ移す。同じキーでも途中の挿入で位置がずれ、対応を証明できなければ「範囲を再選択」とする。履歴を利用できない場合も同じ扱いにする。
4. 「青葉」が2回現れる、元の要素が消えて複製だけ残る、ルビの境界が崩れる場合に、同じ語や近い位置を根拠に切り替えない。読み取り専用の元文書で選び直し、プレビューを確定するまで元の指定を保つ。

### 一覧とエラーからの戻り方

**後続の案（C1・C2）**　「参照」→「参照元」で輸出ごとに「1文書・2か所」のように集計し、文書を展開して各挿入位置へ移動する。取寄は対象要素ごとに区別する。「健全性」では本の中の参照を文書・種類・状態で絞り、「正常」「要修復」「未確認」を分ける。「該当箇所を編集」で参照を選択し、保存後に再検査する。参照元の本文を読めない場合は、その文書名や件数も一覧に含めない。

| 状態 | 表示と次の操作 |
| --- | --- |
| 読込中・通信失敗 | その位置に「取得中」または「取得できませんでした」を出し、「再取得」。未確認を破損に数えない |
| 元文書の削除・権限失効 | 共通の「参照先を利用できません」。存在や以前の内容を明かさず、再取得・変更・解除を選べる |
| 読める文書で輸出が消失、または結果の種類が変化 | 「輸出を選び直す」または「挿入先を変更」。自動で文字列化しない |
| 取寄の同一性が不明 | 「範囲を再選択」から原文に戻る。キャンセルしても別候補に移らない |
| 循環・展開上限 | 問題の箇所だけ止めて指定を残す。「参照を変更」で循環を切るか範囲を狭める |

## v0.3 の現状と拡張する箇所

| 既存の仕組み | 残る判断 |
| --- | --- |
| [リンク索引](../../../crates/documents/src/index/links.rs#L146)は本文・明示リンク・概要を扱う。[本文リンクの走査](../../../crates/ssdf/src/document.rs#L1401)は参照ブロックを除く | [利用箇所](remaining.md#c-の一覧と一括検査)は輸入している側の指定から求める。[展開検索で「青葉」を探すとスニペットにも一致する](verification.md#v11-の2文書を使った確認)ので、輸入件数の根拠にできない |
| [段落内の改行](../../../web/src/editor/adapter.ts#L12)を復元し、[複製](../../../web/src/editor/identity.ts#L133)では新しいキーを発行する。表には[実セルと結合の空き位置](../../../crates/ssdf/src/document.rs#L553)がある | 段落内で追う境界と、表の格子のどの位置がどの実セルに属するかを別々に判定する。複製先や隣の値へ黙って移動しない |
| ブラウザーと外部出力は[同じ Rust の解決処理](runtime.md#取得と認可の分担)を使う。アーカイブは[同梱した文書の ID を付け替える](../../../crates/ssdf/src/document/reference.rs#L249) | 細かい範囲も表示・検索・外部取得の対象をそろえる。読者向けの一括出力は復元用 SSDF と分ける |

### 権限と一時保存

輸出は閲覧権限を付与しない。依存先を読むたびに利用者と委任の範囲を確認する。取得した本文や出典名は保存用の指定に含めない。ブラウザーは原文を一時的に共有し、[版の照合](../../../web/src/references/sources.ts#L103)を経て表示する。[拒否・セッション変更などを検知した時点](../../../web/src/references/client.ts#L75)で関連する表示や候補を破棄する。常時監視や即時通知を前提にしない。

今後の参照元一覧でも、読めない文書は件数・名前・移動先から除く。部分取寄で再選択が必要になったら、以前の値、前後の原文、照合用の一時情報を表示や下書きに残さない。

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
