# 文書・関数・参照の残件再調査

**修正前の調査記録**　以下の1〜5と[追加調査の6〜8](repair/README.md)はすべて修正済み。[修正後の挙動と回帰試験](../../../implement/verification.md#v15-fixes)と[現在の判断事項](../handoff.md#未決の仕様)を参照。

2026年12月23日　調査版 `a103176873e9aded5be46e580e570f23e925fe4d`（SSDF v15、式言語4）

[対応済みの範囲](../handoff.md) ・ [実行記録と再現用の入力](verification.md) ・ [Orca の分担](../../../implement/orca.md#v15-remaining)

[前回の4件](../remaining.md#次の実装単位)は、式への外部入力（E5）、本文リンク点検（C3）、正規表現検索（A3）、行名指定（A4）とも利用できる。**当初の6段階に機能単位の未着手は見つからなかった。** 一方、組み合わせや上限を変えると5件の問題が再現した。今回の変更は調査資料に限った。

## 次に直す順序

優先順は出力内容への影響と、利用者が自力で修復できるかで付けた。番号は今回の調査内で使う。

| 順 | 担当 | 起きること | 当面の対応 |
| --- | --- | --- | --- |
| [1](#nested) | SSDF の抜粋と外部入力 | スニペットの内側にある別のスニペットが、式を介した場合だけ表示・展開検索・配布物に入る | 対象の節を通常の取寄で挿入し、配布前に内容を確認する |
| [2](#origin) | 式の診断と Book 検査 | 外部入力の計算エラーから元の式を開けない | 輸出元の文書で該当する式を確認する |
| [3](#depth) | ブラウザーの計算と全文展開 | 深さ49段で閲覧・試算は成功し、同じ原稿の厳格な一括出力が止まる | 入れ子を浅くする。再現例では引用を1段減らす |
| [4](#index) | Web の参照更新 | 外部原稿の版が変わると、自文書の目次も利用不能になる | 「再取得」を押すと見出しの編集も反映される |
| [5](#usages) | 参照元一覧 | 極端に長い題名を複数回返すと、最小の表示件数でも一覧を読めない | 利用側の題名を短くできる場合は短くする |

<a id="nested"></a>
### 1　式を介した抜粋で内側の文書まで読み込む

A に B 全体のスニペットを置く。B から C の節を取寄する。C の節には「本文C」と、D の「朝焼けD」を抜粋するスニペットを置く。**B の配置だけ**を切り替えた。すべて閲覧可能な試験文書を使った。

| B で C の節を表示する方法 | A の閲覧で要求した文書 | A の ZIP、REST・MCP 一括取得 | 「朝焼けD」で A にヒット |
| --- | --- | --- | --- |
| [通常の取寄](nested_ref.png) | B、C | 本文Cまで | 原文・展開検索とも0件 |
| [ブロック関数の外部入力](nested_fx.png) `selected().blocks()` | B、C、D | **朝焼けDも入る**。厳格指定でも診断0件 | 原文0件、展開検索は REST・MCP とも1件 |

[スニペットの仕様](../../../implement/document-references.md#L15)では内側を再展開しない。[抜粋処理](../../../../crates/ssdf/src/document/resolution/snippet.rs#L286)が渡した行数が、[式から選択ブロックを展開する処理](../../../../crates/ssdf/src/document/resolution/project.rs#L269)では `None` になる。[内側を省く判定](../../../../crates/ssdf/src/document/resolution.rs#L59)に抜粋中だと伝わらず、[依存先を追加要求](../../../../crates/ssdf/src/document/resolution/project.rs#L880)する。今回確認したのは閲覧可能な内容が意図した抜粋を超える現象。権限外の本文取得を示す結果はない。

**修正完了の条件**　両経路で D の要求は0件、A の表示・検索・一括出力は本文Cまで。B 自体を通常閲覧したときは D の抜粋を維持する。[通常の節に含まれる抜粋の試験](../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L405)を残し、同じ式の結果を全文と抜粋で使う場合も確認する。

<a id="origin"></a>
### 2　外部入力のエラーで修正先が利用側自身になる

別 Book の数値出力に `1 / 0` を設定した保存用試料を使い、同じ Page に通常の文中輸入と `selected().number() + 1` を置く。利用側 Book の「参照の健全性」で検出2件、未検査0文書。両方に「0 で割れません」が出る。[元の式の分母を画面で1から0に変えた場合](verification.md#追加で再現した5件)も同様だった。[画面で2件を比較](health.png)

| 表示位置 | 検査結果の `source` | 「元の式を編集」 |
| --- | --- | --- |
| 通常の輸入 `C000000019A` | 別 Book の `C000000007A` | あり |
| 関数の出力 `usedOut000A` | 利用側の `usedOut000A` | なし |

[元の失敗情報](../../../../crates/ssdf/src/document/resolution/inline.rs#L205)は[一括評価後に消え](../../../../crates/ssdf/src/document/resolution/project.rs#L445)、[出力時に利用側の文書とキーが記録される](../../../../crates/ssdf/src/document/resolution/project.rs#L499)。[健全性検査](../../../../crates/documents/src/api/reference_health/scan.rs#L363)の時点で差があり、[同じ場所へのボタンを省く画面](../../../../web/src/references/InspectionDialog.tsx#L229)だけを変更しても元の式には移動できない。

**修正完了の条件**　[検査仕様](../../../implement/reference-v13.md#L33)どおり、利用位置はそのままで、読める原因側の文書・節・出力を `source` に返す。両方から同じ原式を直せる。利用側の演算自体のエラーは利用側に残し、閲覧不能な元文書の情報は返さない。

<a id="depth"></a>
### 3　引用の中に置くとブラウザーと一括出力の深さ判定がずれる

[48段と49段の既存試験](../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L451)に合わせた14文書で、先頭をブロック関数に変更した。48段で全経路が「深さの境界」を表示する。その式を引用1段で包むと、49段でもブラウザーの閲覧・編集・試算と WASM の計算が成功する。Rust の全文展開では `limit` となり、Web の厳格な一括出力は HTTP 422 を返す。

[全文展開](../../../../crates/ssdf/src/document/resolution/project.rs#L475)は挿入位置と選択ブロックの深さを加算する。[計算・試算](../../../../crates/ssdf/src/document/resolution.rs#L739)は式の評価で終了し、この照合を通らない。**修正完了の条件**は、48段は成功、49段はすべての表示経路で同じ位置に上限エラー、厳格出力のみ全体を中止。独立した式の値は維持する。

<a id="index"></a>
### 4　外部参照の競合で自文書目次も止まる

[既存の競合試験](../../../../web/tests/e2e/document-references.spec.ts#L175)を基に、原稿取得と版照合の間で元文書を更新し、実サーバーから HTTP 409 を受けた。外部参照と同時に処理された自文書目次も「参照先を利用できません」になる。見出しを「出発時刻」に編集しても[目次は復帰せず](toc-edited.png)、[再取得で反映](toc-edited-refreshed.png)された。

[同時要求全体の失効](../../../../web/src/references/client.ts#L176)で[自文書への依存フラグも消える](../../../../web/src/references/client.ts#L101)ため、[編集時の再計算](../../../../web/src/references/client.ts#L40)から漏れる。**修正完了の条件**は、外部の古い値を隠したまま自文書目次は原稿から表示でき、未保存の見出しにも追従すること。

<a id="usages"></a>
### 5　長い題名の反復で参照元一覧を開けない

保存できる極端な入力で再現した。利用文書1件の題名を「文」15万文字、同じ輸出の輸入を10か所にする。[一覧応答](../../../../crates/documents/src/api/reference_usages.rs#L325)は利用箇所ごとに題名を繰り返す。Fjall では `limit=50` と `10` がともに HTTP 200、4,502,382バイト。[Web の読取上限4 MiB](../../../../web/src/references/inspection.ts#L89)を超えて表示できない。`limit=1` は450,509バイトで取得できるが、[画面の最小件数は10](../../../../web/src/references/InspectionDialog.tsx#L184)。

**修正完了の条件**　題名の表示用短縮や応答サイズに応じた分割を行い、保存済みの題名を変えず、合計1文書・10か所を欠落・重複なくたどれる。

## 仕様を決めてから扱う3点

| 論点 | 観測結果 | 判断案 |
| --- | --- | --- |
| 抜粋で見えないセルの診断 | [先頭8列の制限](../../../implement/reference-v13.md#L20)の外にある9列目だけを `1 / 0` にすると、通常の取寄を抜粋した厳格出力は成功、1と同じ関数経由では表が消えて422。別の例で、1列2行を `AB` と `1 / 0` にし `chars=2` とすると、表示は同じ「A…」でも `lines=1` は成功、`lines=2` は422 | [式を評価する範囲](../../../../crates/ssdf/src/document/resolution/project.rs#L570)と[最終的に表示する範囲](../../../../crates/ssdf/src/document/resolution/snippet.rs#L558)が異なる。表示に必要な依存は残し、使われなかったセル単独の失敗を厳格中止に含めるか決める。[9列目の対照試験](../../../../crates/ssdf/src/document/resolution/tests/partial.rs#L546)も参照 |
| `annotated` の出典 | 別文書の数値72を通常輸入すると REST・MCP とも `sources` は1件。直接入力で73を計算すると0件。[出典欄](../../../../crates/content/src/external/annotated.rs#L220)に式の入力先は現れない | [出典の契約](../../../implement/external-api.md#L73)に、計算に使った文書も含めるかを明記する。権限のない出典は引き続き返さない |
| 厳格中止時の最終照合 | 権威側は[生成前後に照合](../../../../crates/documents/src/external/batch.rs#L218)。配信側は[422の診断を先に返し](../../../../crates/content/src/external/batch.rs#L146)、[成功時の最終照合](../../../../crates/content/src/external/batch.rs#L202)を通らない。[競合を有効にした既存試験](../../../../crates/content/src/external/tests/batch.rs#L183)で REST・MCP とも診断位置を返す | [最終照合の説明](../../../implement/document-export.md#L46)を、本文を返さないエラー応答にも適用するか決める。実通信で失効と応答の競合を起こす試験は未実施 |

[外部表を式から直接検索する案、未輸出の出力1件の取寄、旧データ変換と配布形式](../handoff.md#別に判断するもの)は別途採否を決める。旧版全体の[11分野133項目](../README.md#11分野の集計)は今回再集計していない。
