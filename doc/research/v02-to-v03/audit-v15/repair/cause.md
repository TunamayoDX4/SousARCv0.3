# 式の利用位置と修正先を分ける

基点 `4c856935d9166cb69adcde39d7223962e85c918f`、SSDF v15、式言語4。[既知2](../README.md#origin)と [annotated の判断](../README.md#L77)を扱う。以下は調査と設計案で、製品は未変更。

**SSDF の評価結果に、失敗を表示する位置と修正すべき原式の両方を残す。**さらに、ブロック入力では先頭の失敗しか残らず、同じ内容でも並べ替えると検査完了の判定まで変わった。代表の一文で処理を決めない設計が必要になる。

## 観測した最小例

[既存の試料生成関数](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L5)と [inline、read](../../../../../crates/ssdf/src/document/resolution/tests/partial.rs#L11)を使う。以下は `inputs.rs` の試験内で再現できる。A は `id(1)`、B は `id(2)`、A5 は A の `key(5)` と略す。B は領域6の数値出力7を `id(50)` で輸出する。

```rust
let a = manuscript(vec![
  json!({"type":"paragraph","key":key(1),"children":[inline(2, import())]}),
  json!({"type":"paragraph","key":key(3),"children":[
    {"type":"inline_function","key":key(4),"outputs":[
      output(5, "number", "selected().number() + 1", import())]}]}),
]);
let r = read(a, source_output("1 / 0", "number"));
dbg!(&r.formula_failures);
```

両行とも `issue=Formula`、詳細は「0 で割れません」。`node_handle` は正しく A2、A5。ところが `(document,cell)` は通常輸入が B7、式が A5。これは[前回の実画面での比較](../verification.md#L74)と同じ差。以下は一時試験で配置・参照段数・失敗条件を変えた結果。一時試験のキーは番号を9桁にゼロ埋めして前に C、後ろに A を付けた。

| 入力と対照 | 実測した修正先候補または診断 |
| --- | --- |
| A に関数セル13とブロック数値出力7も置き、同じ入力で加算 | 通常輸入だけ B7。式は A5、A13、A7。B の表10の関数セル13を `1 / 0` にして全箇所をセル取寄に替えると、通常取寄だけ B13 |
| B7 を72、A5 を `selected().number() / 0` に変更 | 同じ文面で A5。ここは正しい。B7 が72で加算なら73になり診断なし |
| B7 も同じ加算で C7 の `1 / 0` を輸入 | A2 の通常輸入は C7 まで届く。A の3式は引き続き自身。C を `provide(id(3), None)` にすると通常輸入は B7、式は自身、全件 `Unavailable` |
| B の文中出力5が C7 を入力とする。B の段落3で領域4の先頭0から末尾1までを [照合値付きの範囲](../../../../../crates/ssdf/src/document/resolution/tests/partial/body_functions.rs#L322)として通常取寄 | C7 のゼロ除算が B5 で止まる。B7 が C7 を使う節全体の通常取寄でも B7 で止まる。通常参照でも経路次第で原式を失う |
| 輸出 B7 が同じ文書の B8（`1 / 0`）を `result` で読み、A から B7 を輸入 | 通常輸入も B7 で止まる。A の各式は自身 |
| A8 が B7 を輸入し A7 が `result` で A8 を読む。別例で A13 が B7 を輸入し A5 が `cell_ref` で A13 を読む | ゼロ除算時はどちらの組でも A の2式がそれぞれ自身を指す。表10の列0に A13 を置き `sum(column(table("C000000010A"), 0))` 2本と同列の `lookup_row` を実行しても全4件が自身を指す |
| 同じ列の A13 を通常セルにし、子 A15 に通常輸入を置く | A15 は B7。集計2本と検索1本は文面が一致しても A の各出力に戻る。直接入力の構文だけを直すと残る |
| 1領域の4出力を外部ゼロ除算、成功した入力を0で割る式、非開示、上限超過にし、正順と逆順で比較 | 各キーの `Formula / Formula / Unavailable / Limit` は保たれ、すべて自身を指す。別の出力の文面に混ざる現象はこの例では認めず |

## 追加観測　先頭の診断だけが残る

A を新しい原稿に替える。A のブロック出力7で `selected().blocks()` を使い、`retrieve` の対象を B の節0とする。A に独立した段落「独立」を続ける。対照では出力7を同じ指定の通常のブロック取寄2に置換。B の次の二つの子を入れ替える。

1. 領域6に数値出力7の `1 / 0` を置く。
2. 段落1に C の輸出50への通常の文中輸入2を置く。C には[利用不能の応答](../../../../../crates/ssdf/src/document/resolution.rs#L812)として `provide(id(3), None)` を渡す。上限の対照では `limit(id(3))` を渡す。

| A の配置と B の順序 | `Resolved.diagnostics` | Book 集計の `Sites::report` の戻り値と項目数 |
| --- | --- | --- |
| 通常取寄、どちらが先でも | `Formula` と `Unavailable` の2種類 | false、2件 |
| ブロック式、ゼロ除算が先 | `Formula` のみ。詳細も「セルを計算できません」、修正先 A7 | **true、1件** |
| ブロック式、通常輸入が先 | `Unavailable` のみ | false、1件 |

`limit` でも表の `Unavailable` を `Limit` に置き換えた結果になった。B の子を数値出力7と8のゼロ除算だけにすると、通常取寄では公開診断は1件でも `formula_failures` に B7、B8 の2件が残る。ブロック式は A7 の1件だけ。いずれも別段落「独立」は残った。

**実際の段数制限でも再現。** 上の C を文書3とし、3以降は次の文書の輸出50を入力に `selected().number() + 1` を計算し、出力7を同じ ID で輸出。終端だけ72とする。[上限16段](../../../../../crates/ssdf/src/document/resolution.rs#L33)に対して終端を文書17と18に切り替えた。全要求に可読本文を渡し、どちらも文書17まで要求された。

- `Full` と `Search` とも、16段は両順で `limited()=false`。17段は通常取寄が両順で true、ブロック式はゼロ除算が先なら false、輸入が先なら true。ブロック式ではゼロ除算が先の場合だけ17段でも集計が完了扱いになった。
- [Book の未検査数](../../../../../crates/documents/src/api/reference_health.rs#L284)は検査未完了の文書を数え、[展開検索](../../../../../crates/documents/src/search/projection/bodies.rs#L41)は [limited()](../../../../../crates/ssdf/src/document/resolution.rs#L290) を見て文書を除外する。従って同じ上限超過でも未検査の計上漏れや検索対象の差が生じ得る。この担当の単独試験では実サーバーの件数とヒットは未確認。
- 別の組合せで B に C の消えた輸出への通常輸入と、同じ輸出を読む式を置き、A から節を通常取寄。集計は通常輸入だけなら `broken` 1件、式だけなら `formula` 1件、併置でも `formula` 1件。通常輸入の独立した修復が必要でも区別できない。ここでの件数は仕様判断を含む。

## 原因を落とす境界

1. [通常の文中参照](../../../../../crates/ssdf/src/document/resolution/project.rs#L726)は [Values が一時保持した Failure](../../../../../crates/ssdf/src/document/resolution/inline.rs#L205) を消費する。[式の入力](../../../../../crates/ssdf/src/document/resolution/inline.rs#L63)では `Input::expand/selected` の戻り値が [文字列エラー](../../../../../crates/ssdf/src/document/formula.rs#L204)なので文書・キー・種別を運べない。入力ごと、[範囲評価後](../../../../../crates/ssdf/src/document/resolution/inline.rs#L287)、[一括評価後](../../../../../crates/ssdf/src/document/resolution/project.rs#L445)に一時値が消える。クリアを除くと別の出力の失敗を誤用し得る。
2. [依存する式](../../../../../crates/ssdf/src/document/formula.rs#L988)、[検索](../../../../../crates/ssdf/src/document/formula/lookup.rs#L172)、[集計](../../../../../crates/ssdf/src/document/formula/aggregate.rs#L175)もメッセージだけを返す。[呼出元命令の範囲](../../../../../crates/ssdf/src/document/formula.rs#L1297)が付くのはエディタでは有用。実測で `123 + result("C000000006A", "C000000008A", "number")` は UTF-8 の `6..52`、参照された `1 / 0` は `2..5`。外側の範囲で原式を選択できない。
3. [formula_value](../../../../../crates/ssdf/src/document/resolution/inline.rs#L443) は日本語文を8種類の参照エラーと照合し、残りを `Formula` にする。[キャッシュの再利用](../../../../../crates/ssdf/src/document/formula.rs#L1009)や [集計の失敗保存](../../../../../crates/ssdf/src/document/formula/aggregate.rs#L91)も文面に依存する。実測で自己 `result` は `Formula`、自セルを直接取寄した循環は `Cycle`。この区別を翻訳や文面の一致に委ねると壊れやすい。
4. [ブロック入力の一時 Render](../../../../../crates/ssdf/src/document/resolution/project.rs#L258) は最初の `issue` だけを返し、他の診断と詳細を捨てる。[出力処理](../../../../../crates/ssdf/src/document/resolution/project.rs#L497)は利用位置を外側の挿入キーに戻せても、原式には現在の所有文書と評価対象キーを記録する。
5. [隣接診断の圧縮](../../../../../crates/ssdf/src/document/resolution/project.rs#L826)と [Book での突合](../../../../../crates/documents/src/api/reference_health/scan.rs#L358)は同じ位置・同じ種別の一般診断と式の詳細を対応させる。異なる発生でも片方が隠れる。[カテゴリ判定](../../../../../crates/documents/src/api/reference_health/scan.rs#L320)も修正先候補の有無を使う。
6. Web は [同一文書・同一キーならボタンを省く](../../../../../web/src/references/InspectionDialog.tsx#L229)。[移動前の照合](../../../../../web/src/references/inspection.ts#L45)から [節と対象の選択](../../../../../web/src/editor/editorAnchors.ts#L48)、[出力キー指定で開く処理](../../../../../web/src/editor/RichTextEditor.tsx#L219)まで既にある。ボタンの常時表示や `input.document` への差し替えでは C7、利用側演算、非開示を判別できない。

## 修正案　式の結果に原因を保持し、用途ごとに投影する

以下は内部型の例。保存 SSDF と式言語の版は変えない。まず評価器と解決器を変更し、次に Book の集計を切り替える。出典の拡張は別途採否を決められる。

```text
Authored = Cell(DocumentId, CellKey) | Output(DocumentId, OutputKey)
Cause = Evaluation(FormulaCode, Authored, ByteSpan)
      | Reference(ReferenceCode, VisibleBinding) | Placement(LimitCode, UseSite)
Trace = { cause: CauseId, route: Local | ViaInput }
Failure = { at: LocalSpan, causes: NonEmpty<Trace> }
Event = { site: UseSite, evaluated: Option<Authored>, trace: Trace }
```

- `UseSite` はルート原稿の参照・セル・出力の別とキーを持つ。検索用領域、生成キー、式の識別子を別型にする。`VisibleBinding` は当該読取で確認した参照元の式または参照位置だけを持つ。取得不能な相手の ID・題名・節・経路は原因に入れない。
- `CauseId` は一回の解決内で有効な原因への参照。一時 Render も同じ領域を使う。スナップショットに残す値は自己完結させ、別の解決で無効になる番号をキャッシュしない。
- [評価結果](../../../../../crates/ssdf/src/document/formula.rs#L127)の出力ごとに成功値か `Failure` を保存する。演算・変換自体の失敗時に現在の原式と範囲を刻み、入力・依存からの失敗では原因を引き継いで `at` だけ呼出位置に替える。スナップショット単独評価時はローカルキーで持ち、[Batch](../../../../../crates/ssdf/src/document/resolution/inline.rs#L20) で所有文書を確定する。
- `Check`、入力展開、[通常セルのキャッシュ](../../../../../crates/ssdf/src/document/formula.rs#L606)、[式のキャッシュ](../../../../../crates/ssdf/src/document/formula.rs#L1069)、検索・集計を一緒に移す。式内の深さ・循環は `FormulaCode` でキャッシュ再利用を制御し、文書参照の深さ・循環は `ReferenceCode` から `Limit`・`Cycle` に写す。原因の集合を共有し、再利用時に外側の位置を付け直す。遅延要求で[破棄された試行](../../../../../crates/ssdf/src/document/resolution.rs#L766)の一時的な上限診断を持ち越さない。
- ブロック評価が実際に検出した全原因を引き継ぐ。未実行の分岐を診断目的で実行しない。複製や入れ子で無制限に増やさず、件数・容量を制限し、超過時は `Limit` と未完了を必ず残す。一時 Render 内で既に検出した `Limit` は外側でも検索除外、`Limit` または `Unavailable` は検査未完了とする。表示は代表1件でもよい。[厳格応答](../../../../../crates/documents/src/external/batch.rs#L317)の先頭1件とは分離する。
- [一般診断と式詳細の二配列](../../../../../crates/ssdf/src/document/resolution.rs#L211)を照合する処理を廃し、Book はこのイベント列から直接集計する。利用位置・原因種別・可読な原因位置で重複を除く。同じ原因の別挿入、同じ挿入の別原式、独立に直す必要がある式と通常参照を残す。非開示は相手別に数えない。分類は上限・利用不能を `unchecked`、空を `empty`、残りは式での失敗を `formula`、通常の参照切れを `broken` とし、開示の可否で変えない。原稿順を保ち、同一位置では検出順に並べる。件数・順序を変える場合は [ページ版の識別子](../../../../../crates/documents/src/api/reference_health.rs#L259)も更新する。
- [可読本文だけで作る索引](../../../../../crates/documents/src/api/reference_health/scan.rs#L221)と [原式の節](../../../../../crates/ssdf/src/document/external.rs#L537)を `(文書, 原式キー)` で引き、その時点の題名・版・節と `cell` を `source` にする。読めない入力なら [最後の可読な入力設定式](../../../../../crates/documents/src/api/reference_health/tests.rs#L790)まで。索引で確認できない場合は省略。通常の切れた参照に式の位置は付けない。
- 入力由来の失敗が文書境界を越えたら `ViaInput` にし、そこから各呼出元まで引き継ぐ。たとえば A7 → A8 → B7 → B8 の最後で失敗した場合、A7 の案内先は B8。入力取得後に A7 の演算で初めて失敗したら `Local` の A7 とする。純粋な同文書内の連鎖については [既存の各式自身を指す契約](../../../../../crates/documents/src/api/reference_health/tests.rs#L713)を維持する案。内部では原式を保持し、Book の案内先だけを区別する。全連鎖で最深の原式へ変えるならこの試験と操作仕様の改訂が必要。
- [Web の受信型](../../../../../web/src/references/inspection.ts#L25)では現行の任意の `source` を維持し、画面内で「移動先なし・利用位置と同じ・別の式」の3状態に変換する。別の式だけが移動に必要な `InspectionLocation` を持つ。
- 外部 API の公開診断は利用位置と `issue` のみ。内部の `Cause` に直列化を実装せず、[WASM に渡す Evaluation](../../../../../crates/ssdf/src/document/formula.rs#L346) と公開応答にはそれぞれ必要な欄だけを写す。WASM の [式エラー](../../../../../web/src/functions/values.ts#L4)には現在の式の範囲と表示文を渡し、[UTF-16 への変換](../../../../../web/src/functions/values.ts#L99)を維持する。非表示記号や検索キーに診断を埋め込まない。

## annotated の判断案

**成功した表示値の算出に実際に使った可読の外部入力も、展開時の `sources` に含める。** [現契約](../../../../implement/external-api.md#L72)では計算入力まで含むか未規定。現状の0件は仕様違反と断定しない。利用者が73の根拠を追える利点と、返す文書名・件数・応答量が増える影響を明記して採否を決める。

- 実測では `Purpose::Annotated { expand_collapses: false }` で B7 が72の例は A2 の出典のみ。B7 が C7 の72を読んで加算しても、要求先は B、C の2件で出典は A2 の B のみ。A5 が同じ入力を2回足した144だけなら0件。B の節に C の72の通常輸入を置くと、A からの通常取寄は B、C の2件、同じ表示の `selected().blocks()` は0件。
- [通常の文中挿入](../../../../../crates/ssdf/src/document/resolution/project.rs#L694)と [ブロック挿入](../../../../../crates/ssdf/src/document/resolution/project.rs#L923)は出典を積む。式の入力は値になり、一時 Render の出典も外へ渡らない。[配信側](../../../../../crates/content/src/external/annotated.rs#L216)は届いた配列をそのまま使う。失敗の修正先や版照合のために取得した文書一覧からは成功値の出典を復元できない。
- 成功値に別の出典集合を付け、評価済みの依存から合成する。文書と対象の組だけを内部で共有し、題名は確定時に取得済みの可読スナップショットから引く。検索・集計の再利用時も必要な範囲分を引き継ぐ。採用した表示位置に限り、外側の挿入キー、直下なら出力・セルキーを `node_handle` にする。新たな式由来分は位置・文書・対象アンカーごとに初出順で1件。通常挿入の既存の順序・複数箇所は維持する。
- 出典の `anchor` は [入力対象の節または表](../../../../../crates/ssdf/src/document/resolution/inline.rs#L366)に従う。たとえば B13 を読む A5 の出典は A5・B・表10。Book の修正先には B の節と B13 を使う。
- 読取権限と[版の再照合](../../../../../crates/content/src/external/resolution.rs#L89)を通す。未選択・未実行・閉じた部分だけの参照、失敗して採用されない値、非開示先は追加しない。出典分も [容量に算入](../../../../../crates/ssdf/src/document/resolution/project.rs#L1007)し、破棄した枝の出典は取り消す。[画像の認可](../../../../../crates/content/src/external/annotated.rs#L240)は独立に保つ。[MCP は欄数も検査する](../../../../../crates/content/src/mcp/presentation.rs#L265)ため、既存の `Origin` の形を守る。

## 次に固定する試験と実行範囲

1. [SSDF の直接入力](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L56)に上の例を追加。A2、A5、A13、A7 は別位置のまま B7 または B13、三文書なら C7。利用側の除算・数値変換失敗は自身。順序、同一キーの別文書、キャッシュの有無、メッセージ差し替えで判定が変わらないこと。[既存の文面試験](../../../../../crates/ssdf/src/document/resolution/tests/partial.rs#L647)は評価対象と原因を別々に検証する。
2. A だけを対象 Book に置き、17段の両順で `Formula` と `Limit` を保持し、検索から除外、Book は未検査1文書。16段では上限なし。ゼロ除算2箇所は修正先2件、非開示を混ぜても非開示先の情報なし。[独立した出力と遅延分岐](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L534)の維持も確認する。
3. [Book の別文書試験](../../../../../crates/documents/src/api/reference_health/tests.rs#L301)と [Web の移動試験](../../../../../web/tests/e2e/reference-partial.spec.ts#L322)を拡張。A だけを対象 Book に置いた最小例で検出2件、未検査0、両方から同じ B7 を編集し修復後0件。版競合は409、更新不可なら編集不可、閲覧不可なら元文書を返さない。
4. [REST と MCP の比較](../../../../../crates/content/src/external/tests/resolution.rs#L183)では採用案なら加算73単独と二重読取144単独は各1件、節の例は両経路 B、C。拒否・[折りたたみ](../../../../../crates/ssdf/src/document/resolution/tests.rs#L390)・未使用分岐・容量超過・原文指定も検査する。

Graphify で [InspectionDialog が formulaLocation を呼ぶ関係](../../../../../web/src/references/InspectionDialog.tsx#L231)（`EXTRACTED`）を確認し、診断の内容と引数はソースで照合した。

基点を子 Worktree 内に一時複製し、`cargo test --locked --offline -p sousarc-ssdf --lib` で `partial::inputs` 10件、`partial::body_functions` 8件、上記文面と折りたたみ各1件が成功。追加した一時試験7件は現在の挙動を記録・照合して成功した。上の回帰試験は今後の実装に対する期待値。

Book は [Sites 全体](../../../../../crates/documents/src/api/reference_health/scan.rs#L257)と [Page 等の型・集計](../../../../../crates/documents/src/api/reference_health.rs#L108)をそのまま抜き出し、Catalog と本文リンク処理はテスト用の代役で置き換えた。Node v24.22.1 では実装の `formulaLocation` と `confirmInspectionLocation` に模擬応答を渡し、別文書同一キーと文面変更は移動可、版・節・文書・キーの違いと修正先消失は409、更新不可は403を確認。DB、実認可、HTTPS、画面操作、REST・MCP の再実行は対象外。

親が別途、[両DBの Book 検査・REST・MCP 検索](verification.md#order)で、上限超過の扱いが並び順で変わることを確認した。
