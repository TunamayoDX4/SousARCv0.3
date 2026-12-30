# 文書参照の追加仕様（SSDF v13）

基点 `461a56a90f325c14caf50c70f8f04bcf43bd06ad`。[従来の操作](document-references.md)と[範囲の扱い](../research/v02-to-v03/remaining.md#d-の範囲ごとの判断)を引き継ぐ。

## 保存

- [Rust](../../crates/ssdf/src/document/reference.rs)と[Web](../../web/src/references/types.ts)の型を共有する。新形式の輸出・取寄・行スニペット・inline_reference は v13 以上。ブロック輸入は従来の指定のまま。再保存で降版しない。参照は合計512、輸出は256まで。
- row は表の連続行キーで指定し、列追加に追従。rect は選択時の縦横と実セルごとの相対位置・結合幅を行優先順で保存し、並びと被覆を維持する。65536マスまで。結合を切る場合は必要な拡大範囲を示して再確認。row のみ full スニペットにも使用可能。cell は表と所有セルのキーを使い、分割で残った左上のキーには追従。
- range は段落または通常セル内。親と端点の原文キー、0始まりの拡張書記素単位で開始を含み終了を除く。改行は1、ルビ・画像・インライン参照は各1。外側の加筆を含めず、全面置換、境界消失は再選択。輸出の不整合は下書きに保持し正式保存時に検査する。
- range の取寄だけに ref.basis が必要。文書 UUID・親・対象のキー順と端点・文字途中を指定する葉の内容から共通 Rust で作る64桁の小文字16進識別子を照合する。本文、前後文、取得版、認証情報は複製しない。改訂で同一区間を確認できない時は旧表示を隠す。転送時は同梱先で照合できた範囲だけ識別子を再発行する。
- inline_reference は段落・通常セル直下の読取専用の葉。cell・range を輸入か取寄。行・矩形は block_reference。輸出種別の後発変更は incompatible、曖昧な取寄は reselect。装飾、リンク、ルビ、画像の出所を保つ。表示用結果は保存しない。

## 計算、一覧、検査

通常セルの参照も解決してから .inner()・.text()・.number()・見出し名・検索・集計に使う。元表で計算し、式の文法は変更しない。自己参照と相互参照はセルと参照の両方を追う。失効・上限・循環は if_missing の未一致にしない。文書の原文・復元用 SSDF・転送プレビューは外部取得なし。
Web の参照元と Book 健全性は保存済みの原文を対象とし、ブラウザー専用 QUERY /api/v1/reference-usages と QUERY /api/v1/reference-health を使う。直接の輸入は元文書 UUID と輸出 ID ごとに集計。取寄は区別する。検査は Book 内の全式を対象にし、利用側の問題箇所と元の式の場所を分ける。読めない文書の題名・存在・件数は開示しない。

表示時に参照先の版照合に失敗した場合、[取得済みの値を捨てて原文だけで再計算する](../../web/src/functions/useFormulaResults.ts#L58)。未解決の参照を読む式はエラーになる。単一セルの試算では失敗をそのまま返す。

表のスニペットでは、[先頭8列、本文4行まで](../../crates/ssdf/src/document/resolution/snippet.rs#L13)を表示できる。先頭行が見出しの場合はその行も表示する。指定した行数には見出しも含む。本文では CRLF を1つの改行として数え、改行を残さない設定では1つの空白にする。

抜粋の中では、[残りの行数と字数に合わせて](../../crates/ssdf/src/document/resolution/project/excerpt.rs#L105)参照先を読み、内側のスニペットと目次を除く。`selected().blocks()` と再掲にも同じ条件を適用する。表示する式が9列目を読む場合は元表の座標で計算する。表示にも計算にも使わない9列目の失敗は診断や厳格出力の中止理由に含めない。

## 編集と表示の接続

- 編集側の `selectionTarget(state)` は段落・通常セルの選択文字列を range、複数セルを rect、セル内のカーソルを cell、表ノードを table とする。第2引数に `line`（この行）、`row`、`rect`、`cell`、`table`、`blocks`、`range` も指定できる。`selectionGridProposal(state, "row" | "rect")` が返す `expanded` が真なら、拡大した `area`（0始まり、両端を含む）を人向けの行・列番号で示し、確認後だけ target を採用する。未確認の拡大は selectionTarget から返さない。
- `selectedReference` は AnyReferenceNode。挿入可能性の判定とトランザクション生成は `referenceDestination(state,replace,inline)` と `authorReference(state,ref,replace,inline)` を使う。第三・第四引数の inline は省略時 false。表と文の選択の共通処理は [gridTarget](../../web/src/references/gridTarget.ts) と [rangeTarget](../../web/src/references/rangeTarget.ts) にある。
- [Web の WASM 呼出](../../web/src/wasm.ts)の `rangeBasis(documentKey,body,target)` が取寄の照合値を返す。`createReferenceSession(documentKey,body,refs)` は挿入位置別の結果、`createCalculationSession(documentKey,body,key?,source?)` は式の評価と試算を担当する。同じ版の依存文書を使う。step の needed が空になれば、それぞれ results と evaluation から値を取得できる。表示用のキーは毎回作り、原文の選択や保存に使わない。

## 参照元と Book 健全性の照会

どちらも Web のログイン中に行う QUERY。以下のパスは直下配備の例で、[指定パスで公開](public-url.md)する場合は先頭に配置パスを付ける。型と取得処理は [inspection.ts](../../web/src/references/inspection.ts)。初回は offset を 0、limit を 50 とし、1〜100件に変更できる。次は offset に items の件数を足し、前の応答の version も送る。409 では古い行を破棄して先頭から読み直す。利用箇所への移動時にも版と権限を再確認する。閲覧を拒否されたら直前の一覧も隠す。

- `/api/v1/reference-usages` の `view=locations` では、document に輸出や取寄の対象文書を指定する。kind で import と retrieve を切り替える。export_id の指定時は該当する輸入に絞る。documents は利用文書の数、total は挿入箇所の数。items の anchor は利用文書側の節、key は参照ノード。v15 で[式の外部入力](body-functions.md#別文書の内容を式に渡す)を使う場合は `formula: true` を付け、key に関数セルまたは本文出力のキーを返す。
- 同じ照会先の [`view=exports`](../../crates/documents/src/api/reference_usages/exports.rs#L91) で、利用箇所と同じ document と version を使って輸出候補を得る。search は名前または ID の部分一致で128文字まで。ID 昇順で more が真なら末尾の export_id を次の after に指定する。未使用の定義と、輸出解除後も利用箇所の残る ID を含む。definitions は現存する定義の ID と名前の対応表で最大256件。409 では両方の一覧を先頭から取り直す。
- [参照元の応答](../../crates/documents/src/api/reference_usages.rs#L352)は符号化後4 MiB まで。従来どおり view を省略すると利用箇所に輸入の集計を最大100件添える。続きがあるときは `exports_truncated` が真になり、全件をたどるには `view=exports` を使う。参照元と健全性の[表示用の文書名](../../crates/documents/src/api.rs#L35)は256文字を超えると先頭256文字に「…」を付ける。保存した文書名は保持する。
- `/api/v1/reference-health` の book は対象 Book。documents は対象文書数、unchecked は処理上限などで検査を終えられなかった文書数、total は未確認を含む検出項目数。category を broken（参照切れなど）、formula（計算エラー）、empty（空）、unchecked（未確認）に分ける。items の anchor と key は利用側。本文の [`sarcdoc:` リンク](document-links.md#book-で本文リンクを点検する)も `kind: "link"` として検査し、key は該当リンクを示す。読める式が問題なら source に元文書と節・セルのキーが入る。

対象は [Book 自身とその配下の Page、Book に属する Tag](../../crates/documents/src/api/reference_health.rs#L266)。参照先が別の Book にあっても、挿入箇所の検査に必要な範囲で閲覧権限を確認して読む。[1回の検査](../../crates/documents/src/api/reference_health/scan.rs#L24)では、依存先を含めた延べ訪問数を 2,048 回、タイトル・保存本文・展開した原文に使う合計を 32 MiB に制限する。各文書を[直接検査する場合](../../crates/documents/src/api/reference_health/scan.rs#L141)は設定した本文上限と残り容量を適用する。[依存先として読み込む場合](../../crates/documents/src/api/reference_health/scan.rs#L167)はさらに 16 MiB の展開上限を適用する。健全性の応答は最大 512 KiB。検査できなかった文書があるときは、検出項目が0件でも「検査済みの範囲」と表示する。
