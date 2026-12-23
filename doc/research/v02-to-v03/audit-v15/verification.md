# 残件再調査の検証記録

2026年12月23日　[判定と修正後の受入条件](README.md) ・ [前回の修正内容](../../../implement/verification.md#v15-audit) ・ [実装版の操作ガイド](../../../implement/README.md)

## どの版を動かしたか

- 調査時の HEAD は `a103176873e9aded5be46e580e570f23e925fe4d`。前回修正 `0606fcd` 以降の差分は資料とグラフ。Graphify の収録版は `0606fcd`。13,571ノードから式・参照・健全性を検索した。600トークンの検索表示は622候補のうち19件なので、[FormulaForm の import](../../../../web/src/editor/FormulaForm.tsx#L7)などの抽出関係と実ファイルを照合し、動作判定には以下の実測を使った。
- `https://localhost:8443/` は HTTP 200。配信中の `index-DZDQVRt6.js` は、手元の `1352cfd` のビルド情報が SSDF v14 を示す Web ファイルとバイト単位で一致した。既存環境への登録、配備、設定変更は行っていない。この比較だけで稼働中のバックエンドの版は判断しない。
- 調査版の両サーバーと Web を専用ディレクトリに構築し、署名・コミット・SSDF v15 を確認した。生成済みの WASM と配備先の WASM は同一。[HTTPS 試験環境](../../../../web/tests/e2e/harness.ts#L192)で `https://localhost:<空きポート>` に接続した。Fjall と専用 PostgreSQL 18 を使用し、試験ごとに原稿・アカウントを分離した。
- 追加試験では Chromium で[新規登録画面](../../../../web/tests/e2e/editor-library.ts#L28)から `audit-sarc-1666` を登録。仮想パスキーを使い、ログイン後の `GET /api/v1/auth/me` が200になることを確認した。例として Fjall の `45111`、`33929`、`32867`、PostgreSQL の `42791`、`40627` で実施した。一時サーバーは終了済み。画面資料には架空の原稿を使用した。
- テスト用の本棚を作り、[保存 API で試料を設定](../../../../web/tests/e2e/reference-library.ts#L16)した。入力の選択、試算、確定、保存、再読込、再取得、健全性の確認、ZIP のダウンロードには実画面を使った。版競合の試験では照合要求を一時停止して別途更新を保存し、サーバーからの409を確認した。

## 既存の検証コード

| 実行対象 | 今回の結果 |
| --- | --- |
| Rust の SSDF・文書・転送・移行（全機能有効） | 502件成功。通常除外のうち [PostgreSQL 用](../../../implement/run.md#L338)7件を個別の空 DB で実行し、[辞書2種の検索試験](../../../../crates/documents/src/tests_search.rs#L764)1件も成功。残る [delivery_worker](../../../../crates/documents/src/hooks/tests/process.rs#L48) は再起動試験から呼ばれる補助プロセス |
| Rust の配信側一括取得 | [3件](../../../../crates/content/src/external/tests/batch.rs)成功。上記を合わせて513件 |
| WASM | `cargo xtask test-wasm` 成功。v10〜v15 の式と参照、Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致を含む |
| Web | ビルドの型検査、テストの型検査、単体798件が成功 |
| Playwright | 両構成とも実サーバー109件と Vite 10件、計238件成功。対象15ファイルの `--list` とプロジェクト・試験名・位置を照合し、重複0、漏れ0。Vite の10件は各プロジェクトで同じブラウザー試験を実行 |

既存試験の成功数に、次の追加調査は含めていない。今回の対象は文書・関数・参照とその出力で、ワークスペース全試験の件数ではない。

### 既存試験の再実行

[環境の準備](../../../implement/run.md#公開httpsのe2eを両方のdbで実行する)に従い、`SOUSARC_TEST_DATABASE_URL` に試験専用の空 PostgreSQL を用意する。リポジトリのルートで以下を実行できる。

```sh
mkdir -p .sousarc
export SOUSARC_ROOT_DIR="$(mktemp -d "$PWD/.sousarc/audit-v15-XXXXXX")/build"
cargo xtask dev-build --dest "$SOUSARC_ROOT_DIR"
cargo xtask verify --dest "$SOUSARC_ROOT_DIR"
cargo test --locked -p sousarc-ssdf -p sousarc-documents -p sousarc-document-archive -p sousarc-ssdf-migrate --all-features --no-fail-fast -- --test-threads=3
cargo test --locked -p sousarc-content external::tests::batch
cargo xtask test-wasm
npm --prefix web run typecheck:test
npm --prefix web test
npm --prefix web run test:e2e -- --project=fjall --project=postgresql --fully-parallel --workers=3 \
  body-functions.spec.ts function-cells.spec.ts formula-input.spec.ts table-functions.spec.ts \
  document-references.spec.ts document-transfer.spec.ts reference-editor.spec.ts reference-conflict.spec.ts \
  reference-partial.spec.ts external-api.spec.ts document-export.spec.ts batch-export-permissions.spec.ts
npm --prefix web run test:e2e -- --project=fjall --project=postgresql --workers=1 \
  function-clipboard.spec.ts reference-picker.spec.ts reference-lifecycle.spec.ts
```

実測では実サーバー用の12ファイルを Fjall は4並列、PostgreSQL は16件と残り93件に分けて2〜3並列で実行した。後者ではテストを一時複製し、元のファイルとの一致を確認して試験用データをメモリー上に置いた。Vite は元の `web` で実行した。通常除外の8件にはそれぞれ `SOUSARC_TEST_POSTGRES_URL` または `SOUSARC_TEST_SEARCH_DICTIONARIES` を設定して `--ignored --exact` を指定する。

## 対応済み4件をどう確認したか

| 要件 | 観測した動作と検査箇所 |
| --- | --- |
| A3・A4 | [正規表現の上限と照合](../../../../crates/ssdf/src/document/formula/lookup.rs#L37)と[行名の解決](../../../../crates/ssdf/src/document/formula/grid.rs#L355)を確認。[旧12例](../../../../crates/ssdf/tests/wasm.cjs#L541)が実セル・インライン・ブロックの各配置で一致。[編集画面](../../../../web/tests/e2e/table-functions.spec.ts#L328)で不正な `[` を確定できず、正しい検索は18、先頭行の見出しも保存された |
| C3 | [本文リンクの列挙](../../../../crates/ssdf/src/document/external/links.rs#L68)から [Book 検査](../../../../crates/documents/src/api/reference_health/scan.rs#L246)へ。同一段落内の消えた節へのリンクを[2件目から個別に修復](../../../../web/tests/e2e/reference-partial.spec.ts#L531)し、検出が2→1→0件。同じキーの段落への取寄は維持された |
| E5 | [式の入力選択](../../../../web/src/editor/FormulaInput.tsx#L20)、[セルと文中関数の再取得](../../../../web/tests/e2e/formula-input.spec.ts#L55)、[転送後の付け替え](../../../../web/tests/e2e/document-transfer.spec.ts#L489)、[外部 API の単独・一括取得と展開検索](../../../../web/tests/e2e/external-api.spec.ts#L1399)を確認。計算結果の73→74、輸出解除後の診断と独立した表の残存を照合した |

### 外部入力と表検索を組み合わせた追加試験

[人物表](../../../../crates/ssdf/tests/fixtures/body-functions.json)を2文書に用意し、元文書で `region0000A` の `output0000A` を数値として輸出した。利用側の本文に `selected().number()` を通常文字として入力し、続けてインライン関数を置いて輸出した数値を選んだ。式は次のとおり。

```text
selected().number() + lookup_column(table("people0000A"), row_name("Beryl"), "^2[0-9]$", row_name("Mica"), "regex").number()
```

通常文字はそのままで、計算は72＋18＝90。保存・再読込後も v15、式言語4、原文と輸出 ID を保持した。元文書の24を25に変えると再取得で91。同じ輸出 ID の対象を `region0001A` の箇条書き `output0002A` に変更すると、元の式を保持して配置エラーになった。`selected().blocks()` をインラインで確定できず、ブロックに切り替えると Beryl、Mica、Beryllium が保存後も表示された。Fjall と PostgreSQL で同じ結果だった。

[直接入力の試料](../../../../crates/ssdf/tests/fixtures/direct-inputs.json)を単独で流す場合は、[試験と同じ輸出定義](../../../../crates/ssdf/tests/wasm.cjs#L682)を元文書に追加する。`body-functions.json` 単体にはこの定義がない。

## 追加で再現した5件

[残件の番号](README.md#次に直す順序)に対応する。基本例は両 DB で再現し、以下の追加操作と REST・MCP の比較には Fjall を使用した。

1. **抜粋**　下記の最小例を使い、A の `reference-sources` の要求先とダウンロードした Markdown を比較した。さらに同じ Book の4文書を読める試験用 PAT で、REST と MCP の `source` 検索、`resolved` 検索、厳格一括取得、`annotated` 出典を照合した。抜粋の9列目と文字数制限の例も、両経路で同じ中止判定だった。
2. **元の式**　別 Book の数値出力と同じ利用側 Page の2か所を使った。直接 `1 / 0` を与えた場合に加え、元の式を `1 / cell_ref(table("people0000A"), 0, 1).number()` とし、編集画面で分母を1→0→1と保存した。検出は0→2→0件。通常の輸入では「元の式を編集」でこの式が開いた。直接入力の項目からは開けなかった。
3. **入れ子**　文書1のブロック関数で文書2の先頭の節を取り寄せる。文書2〜12は引用2段、13は引用1段の中に次の文書の先頭の節を取寄で置く。文書8の取寄だけは `selected().blocks()` を使う。14に「深さの境界」を置く。文書1で式を囲む引用を0段と1段に変え、[Rust の全文展開](../../../../crates/ssdf/src/document/resolution.rs#L595)、WASM の通常計算と試算、ブラウザー、厳格出力を比較した。
4. **自文書目次**　[参照の試料](../../../../web/tests/e2e/reference-library.ts#L40)を使う。初回閲覧で版競合を発生させ、目次と輸入の表示を確認した。別途、編集中に輸入の再取得で競合を発生させてから、見出し「出発」を「出発時刻」に変更して再取得した。
5. **参照元一覧**　同じ試料の利用側を10個の輸入に置き換え、題名を `"文".repeat(150000)` にして保存。`QUERY /api/v1/reference-usages` の `limit` を1、10、50と変え、応答長と「参照元」画面の既定・最小件数の挙動を比べた。

### 抜粋の最小再現

ビルドした調査版で以下を実行すると、1行目は `B,C false`、2行目は `B,C,D true`。修正後の期待値は両方とも `B,C false`。通信は発生せず、WASM が要求した文書にだけ試料を渡す。

```sh
node --input-type=module <<'JS'
import { readFileSync } from 'node:fs'
import { initSync, ReferenceSession, validate_draft_body } from './web/src/generated/sousarc_ssdf.js'
initSync({ module: readFileSync('web/src/generated/sousarc_ssdf_bg.wasm') })
const id = n => '01900123-4567-7000-8000-' + String(n).padStart(12, '0')
const key = n => 'C' + String(n).padStart(9, '0') + 'A'
const doc = (...children) => validate_draft_body({ schema_version: 15, 'doc-root': {
  type: 'section', anchor: key(0), heading: { level: 1, title: '節' }, children,
} })
const text = value => ({ type: 'paragraph', key: key(4),
  children: [{ type: 'text', key: key(5), text: value }] })
const ref = spec => ({ type: 'block_reference', key: key(1), ref: spec })
const snippet = n => ref({ kind: 'snippet', document: id(n) })
const input = { kind: 'retrieve', document: id(3), target: { kind: 'section', key: key(0) } }
const fn = { type: 'block_function', key: key(6), outputs: [{ key: key(7), kind: 'blocks',
  formula: { language_version: 4, source: 'selected().blocks()', input } }] }
for (const middle of [ref(input), fn]) {
  const root = snippet(2)
  const bodies = [doc(root), doc(middle), doc(text('本文C'), snippet(4)), doc(text('朝焼けD'))]
  const session = new ReferenceSession(id(1), bodies[0], [root])
  const visited = []
  let step = session.step([])
  while (step.needed.length) {
    step = session.step(step.needed.map(key => {
      const i = Number(key.slice(-12)) - 1
      const title = 'ABCD'[i]
      visited.push(title)
      return { key, title, version: '1', body: bodies[i] }
    }))
  }
  console.log(visited.join(','), JSON.stringify(step.results).includes('朝焼けD'))
  session.free()
}
JS
```

追試時は入力ダイアログが閉じてから次の式を入力する。前の試料から原稿を差し替える場合、v15 から v14 への降版や、旧輸出定義を継承したまま対象だけを消す保存要求は400になった。新しい試料では必要な輸出を明記し、すべて解除する場合は `metadata.exports: []` を送った。
