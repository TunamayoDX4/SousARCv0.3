# 4　Web の参照再計算と再取得

調査基点 `4c856935d9166cb69adcde39d7223962e85c918f`。対象は [前回の4番](../README.md#index) と [再現操作](../verification.md#L76)。
**自文書目次は要求を作る時点で、下書きだけから計算できると分かる。** この性質を購読中ずっと保持し、外部の版照合から切り離す。
もう一つの修正点は、購読解除後に届く通信失敗が、新しい参照の未送信の要求まで消すこと。両方とも表示部品の外で直せる。

## 何を比べたか

前回は [試料](../../../../../web/tests/e2e/reference-library.ts#L40) の輸入元を取得と照合の間に書き換え、実サーバーの 409 を確認した。
[既存の競合試験](../../../../../web/tests/e2e/document-references.spec.ts#L175) が目次を確認するのは最初の取得の 413 直後。続く 409 では輸入の失敗、旧本文・題名の消去と再取得を検査する。
今回は失敗の届く順番と購読の入れ替わりを固定した。以下の「送信」は画面から Worker への要求で、HTTP の件数とは区別する。

- Chromium で [既存の模擬 Worker](../../../../../web/tests/reference-view.test.ts#L63) と同じく送信ごとの応答関数を保存し、実際の `ReferenceProvider draft`、`ReferenceView`、`ReferenceClient` を使用。
- 最小構成は H1「出発」、自文書目次 L（`{kind:'index',open:0}`）、別文書の目次 A（`{kind:'index',document:A}`）。B、C は異なる外部文書。同時に並べる目次には別の挿入キーを使う。
- 成功は L に `usesRoot:true`、依存 `[]`、要求時の見出し、A に依存 `[A]` と版 v1 を返す。競合は `{denied:[A]}`、`{status:409}` の順。編集は同じ Provider に新しい本文オブジェクトを渡す。非表示の要素を後から表示して送信回を分けた。

| 操作と対照 | 観測結果 |
| --- | --- |
| L+A 送信中に改題。成功と 409 を比較 | 成功なら A を表示し L だけ新しい本文で再送。409 では両方「参照先を利用できません」。さらに改題しても送信は初回の1回だけ。403・404 相当でも同じ |
| L を先に表示。改題と A の表示を同時に行い L+A 送信、さらに2回改題 | 成功なら最新の見出しで L を1回再送。409 では既に表示できていた L も消え、待ち行列にあった編集も、その後の編集も反映されなかった |
| L+A 成功後、B 単独の送信中に改題。A+B の照合が 409 | A と B は消えるが、待っていた L は再計算され、その後の編集にも追従。**同じ 409 でも L が失敗した回に含まれるかで変わる** |
| L+A+B の応答前に別経路から `reportSource(A)`、その後に旧版の成功を返す | A だけ利用不能。B を表示し L は改題に追従。成功応答の依存別の破棄は働く |
| L+A+B 成功後、L を手で開き A の「再取得」を押す | 新しい Worker に L+A+B を送信。全件「取得中…」になり、旧 Worker の遅着応答は反映されず、新しい成功後に L は閉じた。個別のボタンでも再取得の範囲は Provider 全体 |
| L+A 成功後、B だけ送信、C は非表示。改題中に B が `status:500` または `0` | L、A、B、未送信の C まで「取得できませんでした」。次の改題と C の表示でも送信は累計2回のまま。`status:413` は全件が上限表示。401 は全参照の表示を終了 |
| 同じ挿入キーで A→B と変更し、旧 A の応答を遅らせる | 旧成功と 409 では A を表示せず B を送信。500、0、413 では **B は送られず失敗**。401 はセッション全体が失効 |

### 解除済みの要求が新しい購読を消す最小例

リポジトリ直下から Node 24 で実行できる。[参照試料](../../../../../crates/ssdf/tests/fixtures/references.json#L12) の末尾 2 の輸入を末尾 3 の取寄に交換する。表示処理も通信も使わない。ログは送信先の末尾、L または購読に届いた値。

```sh
cd web
node --input-type=module <<'JS'
import { ReferenceClient } from './src/references/client.ts'
import { readFileSync } from 'node:fs'
const {key, body} = JSON.parse(readFileSync('../crates/ssdf/tests/fixtures/references.json'))
const [l, a, , , b] = body['doc-root'].children
let tick
globalThis.window = {setTimeout(fn, ms) { if (ms === 32) tick = fn }, clearTimeout() {}}
for (const status of [409, 500]) {
  const log = [], replies = []
  globalThis.Worker = class {
    postMessage({refs}) {
      log.push(refs.map(n => n.ref.document?.slice(-1) ?? 'L').join(''))
      replies.push(this.onmessage)
    }
    terminate() {}
  }
  const c = new ReferenceClient(key, body)
  const sub = node => c.subscribe(null, node, true, v => log.push(v?.issue ?? v))
  const stop = sub(a)
  tick()
  stop()
  const next = {...b, key: a.key}
  c.updateDraft({...body, 'doc-root': {...body['doc-root'], children: [l, next]}})
  sub(l)
  sub(next)
  const [reply] = replies
  if (status === 409) reply({data: {denied: [a.ref.document]}})
  reply({data: {status}})
  console.log(status, log)
  c.dispose()
}
JS
```

実測は `409 [ '2', 'L3' ]` と `500 [ '2', 'failed', 'failed' ]`。3 の取得可否を判定する前に差が出る。ブラウザー側では目次同士の変更でも確認した。
[参照の変更](../../../../../web/src/editor/referenceActions.ts#L136)はキーを保持し、[表示側](../../../../../web/src/references/ReferenceView.tsx#L121)は指定変更で購読を作り直す。キー単独では応答の宛先を判別できない。

## どこで失敗の範囲が広がるか

1. [解決器](../../../../../crates/ssdf/src/document/resolution.rs#L425)は目次から参照をたどらず、[宛先省略時は所有文書](../../../../../crates/ssdf/src/document/resolution.rs#L458)を使う。[各結果の usesRoot](../../../../../crates/ssdf/src/document/resolution/project.rs#L389) はその回に原稿を読んだ記録。外部から原稿へ戻る経路も含むため、これが真でも外部依存がないとは言えない。
2. [送信時](../../../../../web/src/references/client.ts#L117)は表示をまとめ、計算・試算は1件ずつ直列化する。[Worker](../../../../../web/src/references/reference.worker.ts#L21) は [最終照合](../../../../../web/src/references/sources.ts#L112) まで成功して初めて結果と依存を返す。照合失敗時は拒否キーの通知と状態番号しか届かず、L の結果も届かない。
3. [失敗処理](../../../../../web/src/references/client.ts#L176)は 403・404・409 で当該回の全購読を [無効化](../../../../../web/src/references/client.ts#L101)。初回は未判明だった `usesRoot` も、前に判明した値も false になり、再計算待ちからも除かれる。[編集通知](../../../../../web/src/references/client.ts#L36)はその値を条件にする。[成功時の原稿差し替え検出](../../../../../web/src/references/client.ts#L155)には到達しない。
4. それ以外は [全購読と可視待ちを失敗にして dispose](../../../../../web/src/references/client.ts#L187) する。[解除](../../../../../web/src/references/client.ts#L87)しても進行中の要求は残る。古い Worker を弾く [照合](../../../../../web/src/references/client.ts#L137) は同じ Worker で旧購読の要求が完了する場合を防げない。0 には例外や30秒のタイムアウトも入る。
5. [再取得ボタン](../../../../../web/src/references/ReferenceView.tsx#L181) はキーを渡さず [attempt を更新](../../../../../web/src/references/ReferenceView.tsx#L29)。[編集ツールバー](../../../../../web/src/editor/RichTextEditor.tsx#L195) の refresh も Client を交換する。旧 Client の値は [描画対象から外れ](../../../../../web/src/references/ReferenceView.tsx#L137)、[開閉状態](../../../../../web/src/references/ReferenceView.tsx#L98) も初期化される。現仕様に個別更新の保証は見当たらず、範囲変更は改善案とする。

### 版照合と部分失敗の境界

実際の `ReferenceSources.resolve` に模擬 fetch と `step` を渡し、要求、失効通知、[結果別の依存](../../../../../web/src/references/sources.ts#L170)を記録した。

- A 成功 → L のみ → B の照合で 409 → A を再解決。通信順は `read A → check A → read B → check A+B → read A → check A`。L 単独の通信は0件。B の回の versions は B だけでも [版を持つキャッシュ全件を照合](../../../../../web/src/references/sources.ts#L103)する。[サーバー](../../../../../crates/documents/src/api/reference_sources.rs#L205)は不一致の内訳を返さず、[A と B の両方を破棄](../../../../../web/src/references/sources.ts#L62)するのが正しい。
- 200 で A は版と本文あり、B は `{key}`、C は `{key,limited:true}`。拒否通知は B、照合は A のみ。目次の依存は A が `[A]`、L・B・C はいずれも `[]`。**空配列からローカルと推定できない**。別の試行で拒否された A を同じキャッシュで2回要求すると読取は1回。明示再取得では拒否や上限の記録も捨てる必要がある。
- [初回読取の HTTP 413](../../../../../web/src/references/sources.ts#L80) は個別の limited へ変換された。照合に 413 を注入すると例外が伝播した。後者や [Worker の RangeError](../../../../../web/src/references/reference.worker.ts#L29) から届く状態番号と、最初の HTTP 413 を混同しない。
- Chromium の模擬 Worker で表示に一度だけ 409 を返し、待機していた試算に新版の成功値 74 を与えると、表示は利用不能のまま試算欄に 74 が出た。[計算は別要求](../../../../../web/src/references/client.ts#L122)で、拒否時に [待機中の直接参照を外す条件](../../../../../web/src/references/client.ts#L95) に試算は含まれない。実際の値の漏出や計算誤りは確認していない。

## 修正設計案

### 購読の種類とその回の結果を分ける

`web/src/references` に純粋な状態遷移関数を置く。次は型の骨格。購読ごとに状態を持ち、認証セッションはその外側で一括管理する。

```ts
type Ticket = { session: number, subscription: number, request: number, draft: number }
type CheckedVersions = ReadonlyMap<string, string> & { readonly checked: unique symbol }
type Headings = NonNullable<ReferenceResult['headings']>
type Outline = { tag: 'waiting' } | { tag: 'queued' } | { tag: 'running', ticket: Ticket }
  | { tag: 'ready', draft: number, headings: Headings } | { tag: 'error', reason: 'limit' | 'invalidDraft' | 'worker' }
type Result<T> = { tag: 'value', value: T } | { tag: 'issue', reason: ReferenceIssue }
type Remote<T> = { tag: 'waiting' } | { tag: 'queued' } | { tag: 'running', ticket: Ticket }
  | { tag: 'settled', result: Result<T>, versions: CheckedVersions, readsDraft: boolean }
  | { tag: 'blocked', reason: 'denied' | 'conflict' | 'limit' | 'transport' | 'worker' }
type Subscription = { kind: 'localIndex', state: Outline }
  | { kind: 'reference', state: Remote<ReferenceResult & { issue?: never }> }
  | { kind: 'calculation' | 'trial', state: Remote<Evaluation & { results: FormulaResults, failed?: never }> }
```

- 入口で最上位の `index` かつ document 省略または原稿 ID と一致するものだけを `localIndex` にする。可視化後は見出しが空でも失敗しても下書き更新を受ける。別文書目次、同一文書の節の取寄、外部から原稿へ戻る参照をここに含めない。後者には結果ごとの `readsDraft` を使う。
- `Visible / DraftChanged / Replace / Retry / Settled / Revoked / Expired` を入力に、次状態と送信・中断・通知の指示を返す。Client が Worker、タイマー、[版観測](../../../../../web/src/references/observations.ts#L15)を扱う。UI は可視性と操作を伝え、見出し、開閉状態、診断文を描く。許可判定や再試行の範囲を JSX に置かない。
- 同一挿入・同一指定の複数購読は送信を共有し、解除は購読単位。変更は同じキーでも新しい購読番号にする。終了通知、例外、タイムアウトを同じ Ticket で照合し、解除済みの表示に関する完了を捨てる。現セッションで判明した拒否・版違いは別イベントとして依存する購読に配る。401 は全体終了、後着の成功で復帰させない。
- [Worker の応答](../../../../../web/src/references/reference.worker.ts#L10) に要求番号と失敗段階を加える。例えば `{kind:'checkFailed', checkedKeys, status}` と `{kind:'readFailed', requestedKeys, status}` を分ける。受信時に対象を照合してから購読別のイベントに変換する。原稿世代の一致は目次、原稿を読んだ参照、計算・試算で必須とする。
- `CheckedVersions` は必要な照合の成功と途中の版観測を検査した箇所だけで作る。結果ごとの依存と、要求全体の照合対象を別に持つ。拒否・上限・輸出消失など通常の解決診断は項目ごとに扱い、失敗状態に旧値・題名・移動先を保持しない。計算成功時は [試算で使う式言語の版](../../../../../web/src/editor/FormulaDialog.tsx#L36) も保持する。

### 実装順と副作用

1. **目次を先に独立させる。** 可視の自文書目次だけをまとめ、[既存の ReferenceSession](../../../../../crates/ssdf/src/wasm/references.rs#L19) に最新原稿とともに渡す。`step([])` で完結することを検査し、外部読取は許さない。外部要求が保留中でも処理できるよう、原稿専用の実行経路と要求番号を持たせる。古い原稿への応答は捨て、最新世代を1回処理する。
2. **失敗の宛先を限定する。** 表示の待ち行列と Worker の寿命を分ける。通信失敗では検証できなかった値を隠し、影響のない購読、可視待ち、新しい要求を残す。破損・タイムアウト時は Worker とキャッシュを破棄して未送信分を引き継ぐ。失敗した外部要求の自動反復は避ける。照合 409 は [対象全件を失効](../../../../implement/document-references.md#L105)し、対象不明なら外部側を保守的に破棄する。
3. **個別更新を導入するなら** `Retry(insertion)` を直接・間接の同じ依存先を使う購読に広げる。該当キャッシュを除去し、再取得中から旧表示と依存値を隠す。別の版を混ぜず、同じ原稿の表示と計算に照合済みの新版を配る。依存を特定できない式は一括再計算し、[独立式の原文再計算と単独試算の失敗](../../../../../web/src/functions/useFormulaResults.ts#L57)を維持する。保存・セッション変更時の全体更新は別操作にする。
4. 実行経路を分けると原稿の転送・検証が増え、[目次の出力予算](../../../../../crates/ssdf/src/document/resolution/project.rs#L1085)の配分も変わり得る。目次単位の Worker 増設を避け、原稿世代ごとに集約する。[32文書・16 MiB](../../../../implement/document-references.md#L91) の外部取得枠は共有し、分割で上限を増やさない。単に `usesRoot=true` を残す案では初回の結果が戻らず、UI で旧表示を残す案では失効した外部値を隠せない。

## 次に固定する回帰試験

| 層 | 入力と期待値 |
| --- | --- |
| 純粋な遷移 | 目次の初回・再計算中に外部 409、連続改題、遅着成功。旧見出しの再公開0、最新の目次1件、目次編集由来の外部再送0。最小例の 500 でも L と 3 を処理し、旧要求からの失敗通知0 |
| 解決器との境界 | 文書指定なしと自文書 ID 明示の目次は外部要求0。別文書の目次は要照合。外部→自文書の節に戻る経路は下書き変更で再計算し、外部失効時は古い節を隠す。目次の空・上限診断を通信失敗に置き換えない |
| 計算・試算 | 表示と試算の片方だけを 409 にし、順序も反転。拒否された版に由来する値はどちらにも残らず、試算の失敗を原文の計算成功で上書きしない。試算中の式変更・取消後は旧結果を採用しない |
| Client と Worker | 200 の拒否・上限・成功混在、取得 413 と照合失敗、A→B の交換・解除・同一キー再購読、タイムアウト後の遅着。未送信 C は可視化時に1回。照合 A+B の 409 は両方非表示、途中で [間接依存の拒否](../../../../../web/tests/reference-view.test.ts#L140) が届けば遅着値を出さない。401 後は送信0 |
| 画面 | [既存の 409](../../../../../web/tests/e2e/document-references.spec.ts#L190) 直後と編集画面で「出発」→「出発時刻」を再取得なしで確認。目次を開いたまま A を再取得し、旧値・題名の消去と開閉維持を確認。個別化する場合は無関係な B の再読取0、同じ A の [段落・セル・式](../../../../../web/tests/e2e/reference-partial.spec.ts#L43) は 73・73・74、[独立式](../../../../../web/tests/e2e/reference-partial.spec.ts#L368) は失敗中も 42、原稿と保存状態は不変 |

**実行範囲**　Node v24.22.1、一時コピーの web で `node --test tests/{editor-references,editor-reference-v13,formula-input,reference-view,reference-sources}.test.ts`。初回に不足した SSDF 試料を同版から複製し再実行、44件成功、除外0。上記の追加観測は別集計。Graphify は約700トークンで138候補中24件を表示し、該当箇所をソースで照合した。

型案は [参照の型](../../../../../web/src/references/types.ts#L62) と [評価の型](../../../../../web/src/functions/values.ts#L9) を読み込んだ一時ファイルで TypeScript 7.0.2 の strict 検査を実施。目次成功と試算成功の2例を受理し、目次の外部競合、未照合 Map、値と参照エラーの同居、成功した試算の failed 指定の4例を拒否した。受信データの実行時検査は別途必要。

この担当の単独試験では実 WASM・実サーバー・DB を組み合わせた再試験、実際の30秒経過、長大な目次の費用測定は未実施。追加の失敗条件は Web に当該応答を与えた場合の結果で、運用環境での発生頻度は分からない。

親による[実ブラウザーでの追加確認](verification.md#waiting)では、応答を保留して約30秒経過した場合も未送信の参照が失敗した。
