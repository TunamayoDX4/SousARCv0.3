# 何をどこまで確認したか

2026年12月23日　[8件の修正後の検証結果](../../implement/verification.md#v15-fixes)を参照。修正前の[中断時点の全体試験・追加調査](audit-v15/repair/verification.md)と、`a103176` の[初回の検証記録](audit-v15/verification.md)・[再現した5件](audit-v15/README.md)を分けて記載した。

[調査の入口](README.md) ・ [引き継ぎ時の再確認](#引き継ぎ時の再確認) ・ [分野別の差分](inventory.md) ・ [製品向けの受入例](functions.md#受入例の提案)

<a id="v15"></a>
## 式言語4と本文リンクの実装後

2026年12月22日、`971469a` で挙げた残件を `44137d7` で再検証した。転送と移行の追加試験は `dbc49e7`。以下の「引き継ぎ時の再確認」以降は各版での観測記録として残す。

| 対象 | 実装前 | 今回の確認 |
| --- | --- | --- |
| E5 | 他文書の合計は通常セルを介して計算 | [関数セル、本文の各出力](../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L57)から直接読める。合計が72→73のとき、1を足した結果は73→74。文字列「73」でも明示変換で74。ブロックはブロック関数に限定 |
| C3 | 同じ消失見出しを指す通常リンクの検出は0件 | [個々のリンクを編集して保存](../../../web/tests/e2e/reference-partial.spec.ts#L531)すると2→1→0件。旧キーで段落を取寄する操作を維持 |
| A3・A4 | 同一文書で旧表検索12例のうち9例が一致 | [12例を3配置で照合](../../../crates/ssdf/tests/wasm.cjs#L541)して36件一致。例6の正規表現は24、例7はMica、例9の `row_name` は18。別文書の表を直接呼び出す旧 `pageid` は比較に含めていない |

[実装・試験の版と再実行手順](../../implement/verification.md#v15) ・ [SSDF と入力の保存例](../../implement/body-functions.md#別文書の内容を式に渡す) ・ [4件の完了例](remaining.md#次の実装単位)

## 引き継ぎ時の再確認

2026年12月22日、[引き継ぎの4件](handoff.md#今回完了した作業)を v0.3 `4fa465a` で再確認した。製品コード・既存試験には変更を加えていない。以下は[一括出力の試験](#文書の一括出力の実装後)とは別の確認で、以前の実行件数とは合算しない。

### 式の配置と旧表検索

`1352cfd` の配備物とバイト単位で一致する SSDF の WASM を使用。[本文関数の原稿](../../../crates/ssdf/tests/fixtures/body-functions.json)の人物表を[表関数の人物表](../../../crates/ssdf/tests/fixtures/table-functions.json)に置き換え、Mica の役割を Support とした。[既存試験と同じ試算処理](../../../crates/ssdf/tests/wasm.cjs#L556)で、インライン `output0000A`、ブロック `output0001A`、関数セル `totalCell0A` に同じ条件を渡した。

| 試算した内容 | 現行の結果 |
| --- | --- |
| [旧12例](#旧表検索の照合)の検索条件を同じ文書の表で照合 | 3配置とも9例が一致。例6・7は `"regex"` を指定できず、例9は「この方向に見出しがありません」。[表の見出しと行名の違い](functions.md#旧版の列検索で行名を使う場合)を参照 |
| `list_of(column(table("people0000A"), "名前"))` と `result("region0001A", "output0002A", "blocks")` | どちらもブロックでは3項目。インラインとセルでは「ブロック列はブロック関数でのみ使えます」 |
| `selected()`、`selected().number() + 1`、`table_view(range(…))`、文書 UUID と表キーを渡す `table` | 3配置とも前3つは未対応の関数。最後は[引数の数で拒否](../../../crates/ssdf/src/document/formula/parser.rs#L404) |

### 輸出の型と識別子

元の v14 試料の `output0000A` を輸出し、[v13 の利用側](../../../crates/ssdf/tests/fixtures/linked-inputs.json)で同じ ID を段落と通常セルに輸入した。状態ごとに [ReferenceSession](../../../crates/ssdf/tests/wasm.cjs#L485) を作り直して表示と加算を確認した。

- 年齢を24から25に変えると合計は72から73、利用側の加算は73から74。合計の式を文字列 `"73"` に変えると、元文書で数値を要求する `result` は型違い、利用側の `.number()` は引き続き74。
- 数値に戻し、同じ輸出 ID を箇条書きに向けると段落・加算とも配置エラー。解除と同名の別 ID では輸出なし。元の ID に戻して閲覧不可として渡すと利用不可。閲覧可能な元の定義を渡すと73と74へ戻った。出力キーを `retrieve` に直接渡すと[下書き検査で拒否](../../../crates/ssdf/src/document/reference.rs#L342)された。

### 通常リンクの一括点検

Fjall と Chromium の一時環境で[旧見出しの試料](../../../web/tests/e2e/reference-partial.spec.ts#L423)を応用した。旧見出しキーの段落を元文書に置き、利用側の同じ段落にそのキーへの通常リンク2個と、同じ段落から輸出した文字範囲の輸入1件を保存。リンクの原文キーが別々であることを読戻しで確認した。

| 元文書の定義 | [Book の検査](../../../web/tests/e2e/reference-partial.spec.ts#L81)で検出 | 未検査文書 |
| --- | --- | ---: |
| 元の輸出あり | 0件 | 0 |
| 解除 | 輸入位置だけ1件（`missing_export`） | 0 |
| 同名・同じ範囲を別 ID で定義 | 同じ輸入位置に1件 | 0 |
| 元の ID を復元 | 0件 | 0 |

4回とも通常リンク2個の宛先は変えていない。[リンク索引](../../../crates/documents/src/index/links.rs#L156)は通常リンクの原文を読み、[Book 検査](../../../crates/documents/src/api/reference_health/scan.rs#L209)は参照要素と式を列挙する。C3 で追加したいのは、見出しがなくなった通常リンクを個別に検出して修正する操作。

### 既存試験と台帳の照合

**Fjall の既存画面試験61件がすべて成功**。本文関数12件、関数セル8件、表関数8件、参照の編集5件、部分参照19件、文書転送9件を、`1352cfd` のビルドから作った一時環境で実行した。内訳には[旧見出しと部分参照の移動](../../../web/tests/e2e/reference-partial.spec.ts#L451)、[輸出を失効させたときの本文関数](../../../web/tests/e2e/body-functions.spec.ts#L188)、[転送後の再計算](../../../web/tests/e2e/document-transfer.spec.ts#L378)を含む。上の WASM での試算と通常リンクの追加確認1件は別枠。

[旧18構文](functions.md#v02-の18種と移行先)の主名称に重複がなく、[133項目](inventory.md)の判定を分野別に数え直して[集計表](README.md#11分野の集計)と全行一致した。今回の実装照合は文書・関数・参照・一括出力を対象にした。その他の分野は前回の判定を引き継いだ。

```bash
# SOUSARC_ROOT_DIR にテスト対象のビルド先を絶対パスで指定する
(cd web && SOUSARC_ROOT_DIR="${SOUSARC_ROOT_DIR:?}" npm run test:e2e -- --project=fjall body-functions.spec.ts function-cells.spec.ts table-functions.spec.ts reference-editor.spec.ts reference-partial.spec.ts document-transfer.spec.ts)
```

## 文書の一括出力の実装後

2026年12月22日、本文関数までの整理 `c3014d3` から `4fa465a` までを照合した。**F の Markdown 一括取得は完了。** 当初の案から閲覧の既定値が変わった。下の `82f232a` 以前の「原文が既定」「一括出力が未実装」は当時の結果。[現在の使い分け](remaining.md#一括取得の使い分け) ・ [形式と制限](../../implement/document-export.md)

### 取得方法を変えて確認したこと

| 操作 | 確認結果 |
| --- | --- |
| [本文関数の試料](../../../crates/ssdf/tests/fixtures/body-functions.json)から[関数セルだけを平文で取得](../../../crates/content/src/external/tests/resolution/selection.rs#L214) | 全文では本文72、セル73、ブロック74。セル `totalCell0A` だけでも、表示範囲外の式を使って `73` を返した。`resolution=source` は `result(` を含む式を返した |
| [節・ノードの閲覧](../../../crates/content/src/external/tests/resolution/selection.rs#L145)と[通常の文書取得・検索](../../../web/tests/e2e/external-api.spec.ts#L1053) | 節とノードの Markdown・HTML・平文・annotated に権限内の参照結果を反映。構造の JSON は原文。展開検索は明示指定で利用文書の挿入位置を返した |
| [Web で Book と個別文書を出力](../../../web/tests/e2e/document-export.spec.ts#L59) | 3ブラウザーとも起点と配下の Page はツリー順で、本文に「合計は72です。」と表示。個別指定は Page → Book → Tag の順で、原文の Markdown に `sum(`、対応する JSON に SSDF v14 を確認 |
| [輸入と依存式がある文書を REST・MCP で取得](../../../web/tests/e2e/external-api.spec.ts#L1338) | 通常の一括取得は本文に72、依存セルに73。各文書の Markdown が単独取得、REST 一括、MCP 一括で一致。原文指定では式・輸入の印と SSDF 本文を受け取れた |
| [同じ利用者の委任範囲を変更](../../../web/tests/e2e/external-api.spec.ts#L1272) | 参照先だけが範囲外なら `unavailable`。その文書自体を出力対象に加えると原文・解決済みとも全体を拒否。[原文指定時の依存先の読取り](../../../crates/documents/src/external/tests/exports.rs#L259)は0件 |
| [輸出を解除](../../../web/tests/e2e/document-export.spec.ts#L108)し、[未保存の子ページとキャンセル](../../../web/tests/e2e/document-export.spec.ts#L128)も試す | 通常は ZIP の一覧に `missing_export`。厳格指定では ZIP を渡さず HTTP 422、画面に文書名とノードを表示。未保存のページを除外すれば出力を選べ、キャンセルしても編集内容は残った。[キャンセル後の応答破棄](../../../web/tests/document-export.test.ts#L116)は単体試験で確認 |
| [サーバーで一括出力を無効化](../../../web/tests/e2e/external-api.spec.ts#L1252)、[PAT の切替](../../../web/tests/e2e/batch-export-permissions.spec.ts#L8)、[不正な入力](../../../web/tests/e2e/external-api.spec.ts#L1313) | 無効時も単独取得は成功。有効時は同じ PAT で許可と解除が可能。Web・REST ともに `resolution` の型違いは HTTP 400、個別指定257件は HTTP 413。MCP は両方とも引数エラー `-32602` |
| [生成中の改版・権限失効](../../../crates/documents/src/external/tests/exports.rs#L464)と[外部応答の準備後の照合](../../../crates/content/src/external/tests/batch.rs#L143) | 取得開始時の世代や権限が保たれない場合、生成済みの本文を返さなかった |

### 今回の試験範囲

- Rust は **298件成功**。SSDF を全機能有効で246件実行した。ほかに下記の名前で絞り込み、認証5件、設定1件、配信18件、文書27件、共通型1件を実行した。
- Web は **単体779件、Fjall の通し試験14件成功**。通し試験は ZIP 6件、PAT 設定1件、外部連携7件。ZIP は Chromium・Firefox・WebKit を使用した。
- 通し試験には `1352cfd` の権威・配信・Web のビルドを使った。`4fa465a` との差分はコードグラフと文書のみ。[試験用の一時環境](../../../web/tests/e2e/harness.ts#L40)に配備物と公開鍵を複製し、稼働中のサービス・設定・利用者の文書は変更していない。

```bash
cargo test --locked -p sousarc-ssdf --all-features
cargo test --locked -p sousarc-config -p sousarc-auth -p sousarc-model -p sousarc-documents -p sousarc-content -- batch external::tests::exports:: external::tests::resolution:: reference_health:: reference_usages:: document_exports --test-threads=3
(cd web && npm test)
# SOUSARC_ROOT_DIR は上記と同じ実装のビルド先を絶対パスで指定する
(cd web && SOUSARC_ROOT_DIR="${SOUSARC_ROOT_DIR:?}" npm run test:e2e -- --project=fjall document-export.spec.ts batch-export-permissions.spec.ts external-api.spec.ts:1053 external-api.spec.ts:1167 external-api.spec.ts:1201 external-api.spec.ts:1252 external-api.spec.ts:1269)
```

**実装時の検証記録**　[初回統合](../../implement/verification.md#document-export)後、解決指定の型と257件時の応答を修正。[修正後の再検証](../../implement/verification.md#document-export-audit)では Fjall と PostgreSQL で各77件が成功した。開発プレビュー `a483e67` で Web・REST・MCP の結果を比較し、一括出力の設定を無効に戻した。上記の再実行とは重なるため合算しない。

**残件の確認範囲**　前回から[式の入力](../../../crates/ssdf/src/document/formula/parser.rs#L451)、[照合方法](../../../crates/ssdf/src/document/formula/parser/tables.rs#L133)、[見出し方向](../../../crates/ssdf/src/document/formula/grid.rs#L215)、[Book の検査対象](../../../crates/documents/src/api/reference_health/scan.rs#L209)には変更がない。E5・A3・A4 は[本文関数の試算](#部分参照と式の対応範囲)、C3 は[通常リンク切れ2件が検出されなかった例](#通常リンクの検査と一括出力)を引き継いだ。この段階では個別試料は再作成していない。[引き継ぎ時の追試](#引き継ぎ時の再確認)で再度確認した。

## 本文関数実装後の再照合

2026年12月22日、v0.3 `82f232a` で[6段階の計画](remaining.md#ここまでの実装状況)を再確認した。前回の「段落に関数を置けない」という結果は v13 時点の記録。現在は [WYSIWYG での挿入](../../../web/src/editor/bodyFunctions.ts#L29)と [v14 の保存検査](../../../crates/ssdf/src/document/body_function.rs#L75)があり、本文で直接計算できる。

### 文書内の型と別文書への輸入

手元の Web 用 WASM に架空の2文書を渡した。[元文書 A](../../../crates/ssdf/tests/fixtures/body-functions.json) は段落で年齢を合計し、関数セルで `result("region0000A", "output0000A", "number") + 1`、ブロックでそのセルにさらに1を足す。別の出力に名前3件の一覧がある。段落の合計だけを輸出した。

[利用文書 B](../../../crates/ssdf/tests/fixtures/linked-inputs.json) は A の合計を文中と通常セルに輸入する。試験用に B を v14 にし、既存の関数セルの「通常セルの値 + 1」に加え、段落に本文関数 `cell_ref(table("scores0000A"), 0, 0).number() + 2` を挿入した。各行で新しい [ReferenceSession](../../../web/src/wasm.ts#L33) を使い、B の保存要求が変化しないことも確認した。

| A に加えた変更 | A の合計 → セル → ブロック | B の文中への輸入 → セル → 本文関数 |
| --- | --- | --- |
| 初期状態 | 72 → 73 → 74 | 72 → 73 → 74 |
| 領域と出力を改名、ブロックの出力順を反転、年齢24を25に変更 | 73 → 74 → 75 | 73 → 74 → 75 |
| 合計の式を文字列 `"73"` に変更 | 文字列73 → 型不一致 → 型不一致 | 73 → 74 → 75 |
| 合計の式を戻し、同じ輸出 ID で一覧を指定 | 73 → 74 → 75 | `incompatible`。依存する2式も配置エラー |
| 輸出を解除 | 73 → 74 → 75 | `missing_export`。依存する2式も輸出なし |
| 元の ID と合計への指定を復元 | 73 → 74 → 75 | 73 → 74 → 75 |

**型変更の影響**　同一文書の [`result`](../../../crates/ssdf/src/document/formula/body_tests.rs#L351) は指定した型を要求する。通常セルへの輸入では表示できるインライン列を受け取り、式で明示的に `.number()` に変換できる。将来の外部入力でどちらの動作を求めるかは未決定。

### 部分参照と式の対応範囲

| 確認した操作 | 結果 |
| --- | --- |
| 輸出なしの A から、段落中の関数1要素を `range` と `basis` で、ブロック関数全体を `blocks` で取寄 | 年齢の変更で前者は72→73、後者は74→75と一覧3件。[文中では関数全体が1要素](../../../crates/ssdf/src/document/range_target.rs#L127) |
| `retrieve` に `target.kind = result` を指定 | 下書き検査・更新要求の生成がともに拒否。[1件の出力をキーで指定するには輸出が必要](../../../crates/ssdf/src/document/reference.rs#L342) |
| インラインとブロックで `selected()`、`table_view(range(…))`、`row_count(table("文書UUID", "表キー"))` を試算 | [前2つは未対応](../../../crates/ssdf/src/document/formula/parser.rs#L451)。最後は引数エラー。[表の指定](../../../crates/ssdf/src/document/formula/parser.rs#L404)は同じ文書に限る。`list_of` はブロックで成功、インラインでは拒否 |
| [旧表検索12例](#旧表検索の照合)と同じ条件の表を A に置き、同じ式をインラインと関数セルで試算 | 両方とも9例で旧版の値に一致。6・7は[正規表現が指定できず](../../../crates/ssdf/src/document/formula/parser/tables.rs#L133)、9は[先頭行見出しの表で行名を解決できない](../../../crates/ssdf/src/document/formula/grid.rs#L215)。旧版の文書間指定は比較外 |

**`82f232a` 時点の確認**　Book の[検査対象](../../../crates/documents/src/api/reference_health/scan.rs#L209)には、参照と[関数セル・本文の各出力](../../../crates/ssdf/src/document/external.rs#L534)が入る。通常リンクの[原文走査](../../../crates/ssdf/src/document.rs#L1575)はこの検査に含まれない。当時の外部の明示解決は1文書単位。[Web のダウンロード](../../../web/src/reader/transferApi.ts#L108)と[受け側](../../../crates/documents/src/mutations/portable/download.rs#L55)は復元用 SSDF に限る。その後、[一括取得専用の経路](#文書の一括出力の実装後)が加わった。C3 と F の以前の[再現試験](#通常リンクの検査と一括出力)は今回再実行していない。

### 今回実行した試験

| 試験 | 結果 |
| --- | --- |
| Rust | SSDF 全機能234件、文書の参照元・健全性・複製・外部編集21件、転送形式32件、外部の解決8件の計295件成功。[出力単位の修復](../../../crates/documents/src/api/reference_health/tests.rs#L697)、[複製先の参照](../../../crates/documents/src/tests_library.rs#L1123)、[転送時の競合](../../../crates/document-archive/src/merge/tests.rs#L735)を含む |
| Web 単体 | `web/` で `npm test`。767件成功。配置、通常コピー、Undo・Redo、出力切替中の未確定の式、下書き復旧を含む |
| WASM | `cargo xtask test-wasm` 成功。Rust → WASM → エディタ → WASM で [v14 の試料](../../../crates/ssdf/tests/wasm.cjs#L542)を含む原稿と保存要求を照合。上記の追加例はローカルで別に実施 |

ブラウザーの通し試験と配備は今回実施していない。[実装時の実機検証・修正と配備結果](../../implement/verification.md#body-functions-audit)を参照。

## 見出しリンク修正後の再調査

2026年12月22日、[残る機能](remaining.md#当初の計画で残る機能)を v0.3 `818f9cbef987b7480a09b251474d9513bc2f9f60` で確認した。計画の基点は `e774e25` の6段階。旧表検索は v0.2 `e83d23b` の例を使用した。製品と既存試験には手を加えず、追加の確認には一時コピーと架空の文書を使った。

### 本文に置けるものと式の互換性

| 試した操作 | 観測した結果 |
| --- | --- |
| [文中参照と関数セルがある文書](../../../crates/ssdf/tests/fixtures/linked-inputs.json)を Web の編集状態に読み込み、段落先頭に `cell_ref(table("scores0000A"), 0, 1).inner()` を入力 | 段落では [`functionTarget`](../../../web/src/editor/functionCells.ts#L12) が `null`、`applyFunction` が `false`。書き出した段落には文字として残り、式は元からある1セルだけ。通常のデータセルでは切替可能 |
| [人物表と計算表](../../../crates/ssdf/tests/fixtures/table-functions.json)を v13 にし、`sum(column(table("people0000A"), "年齢"))` を試算。同じ式を段落の文字にも追加 | 関数セルでは `72`。段落追加後も計算対象は12セル。仮の `inline_function` を段落直下、`block_function` を節直下に置くと、どちらも WASM の `validate_draft_body` と `encode_write("update", …)` が未知の型として拒否 |
| 同じ輸出 ID の対象を合計セル → 表全体 → 合計セルに替え、利用側の文中参照を毎回解決 | `72` → `incompatible` → `72`。この追従は現行の[文中参照の機能](../../../crates/ssdf/tests/wasm.cjs#L485)。関数セルで試した `selected()` は「未対応の関数です」 |
| [旧検索12例](#旧表検索の照合)と同じ条件で Mica の役割を Support にして、同一文書の表キーで再試算 | 9例は期待値と一致。6・7の `"regex"` は[照合方法の検査](../../../crates/ssdf/src/document/formula/parser/tables.rs#L106)で拒否。9の行名指定は式言語2として下書き検査・更新要求の生成を通るが、評価は[「この方向に見出しがありません」](../../../crates/ssdf/src/document/formula/grid.rs#L213)。[式の編集画面](../../../web/src/editor/FormulaDialog.tsx#L26)は試算エラーで確定を止める |
| 表だけを式の結果にする。別文書 UUID と表キーを `table` の2引数にする | 前者は「表は関数の引数に指定してください」、後者は引数エラー。[本体の表指定](../../../crates/ssdf/src/document/formula/parser.rs#L368)は `self` と自文書の表キー。[外部の輸出表を指定する試作](../../../crates/ssdf/src/document/formula.rs#L20)はテスト時だけ組み込まれる |

### 通常リンクの検査と一括出力

**C3**　[Book 検査の試験環境](../../../crates/documents/src/api/reference_health/tests.rs#L157)で、元文書の段落に旧見出しのキーを持たせた。利用側の同じ段落にそのキーを指す通常の内部リンクを2個置き、元段落を正しく取寄するブロックも置いた。[原文の走査](../../../crates/ssdf/src/document.rs#L1522)は異なるキーのリンクを2個返した。

| 利用文書の変更 | 「参照の健全性」の検出数 | 未検査文書数 |
| --- | ---: | ---: |
| 通常リンク2個と有効な取寄 | 0 | 0 |
| 存在しない輸出 ID の輸入を追加 | 1（`missing_export`） | 0 |
| その輸入だけを削除 | 0 | 0 |

[検査対象の列挙](../../../crates/documents/src/api/reference_health/scan.rs#L209)には、輸入・取寄・目次・スニペットと関数セルが入る。この検出数が0でも通常リンクの有効性は判断できない。リンクを開いたときの通知は[修正済みの画面試験](../../implement/verification.md#anchor-navigation)を参照。

**F**　[転送の試験環境](../../../crates/documents/src/tests_portable.rs#L24)で同じ Book を指定し、`POST /api/v1/document-downloads` を比較した。[Web が送る `format: "ssdf"`](../../../web/src/reader/transferApi.ts#L108) では HTTP 200、6ページ・1タグの `.sarcbook` 用の受取情報が返った。`format: "markdown"` は HTTP 422。`resolution: "resolved"` を追加すると SSDF、Markdown ともに 422 だった。[受取形式](../../../crates/documents/src/mutations/portable/download.rs#L6)は SSDF のみ。別経路の[単一文書の REST・MCP](../../../crates/content/src/external/tests/resolution.rs#L111)では明示した展開が使える。

### 今回実行した既存試験

Rust 233件（SSDF 201、参照元と健全性18、展開検索6、外部解決8）、Web 単体106件が成功。別に [WASM の検証](../../../crates/ssdf/tests/wasm.cjs#L445)と[編集状態の往復](../../../web/tests/editor-wire.ts)も成功した。追加観察と試料生成は件数に含めていない。今回はブラウザーの E2E と配備環境の確認は行っていない。

```bash
cargo test --locked -p sousarc-ssdf --all-features
cargo test --locked -p sousarc-documents --lib -- api::reference_health:: api::reference_usages::
cargo test --locked -p sousarc-documents --lib -- search_api::resolved::
cargo test --locked -p sousarc-content --bin sousarc-content-server -- external::tests::resolution::
(cd web && node --test --test-concurrency=3 tests/{editor-heading-links,editor-link-paste,editor-picked-link,editor-reference-v13,editor-references,formula-picker,function-cells,function-clipboard,linked-inputs,reference-inspection,reference-picker,reference-roundtrip,reference-sources,reference-view,reader-wysiwyg-v7}.test.ts)
```

WASM は [xtask の手順](../../../crates/xtask/src/build.rs#L187)でビルドだけ `--release` に変更し、Node.js 向けの生成物と試料を一時ディレクトリに置いた。

## 部分参照の追加後

**追記（2026年12月22日）**　以下の節リンクの失敗は[閲覧と編集の移動先を区別して解消](../../implement/verification.md#anchor-navigation)した。下表の試験件数と結果は12月21日時点の記録。

2026年12月21日、v0.3 `02f038906b079ab05d17bd7718a2d6b02fb8da36` と v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` を照合した。[C1・C2 と D1〜D4](remaining.md#部分参照実装後の状況)を確認した一方、**見出しを段落に戻した後の通常リンクで、既存の画面試験が失敗した**。実装時の[再検査・配備記録](../../implement/verification.md#reference-audit)とは試験の選び方が異なる。今回は稼働中の環境や利用者の文書を使わず、専用のローカル環境で検査した。

| 今回実行した既存試験 | 成功 | 失敗 | 対象 |
| --- | ---: | ---: | --- |
| v0.3 Rust | 510 | 0 | SSDF 全機能201、文書サービス188、転送形式31、配信側82。別途 PostgreSQL 専用7件・辞書1件を加算。[通知の子プロセス](../../../crates/documents/src/hooks/tests/process.rs#L17)は独立に数えない |
| Web 単体 | 739 | 0 | `tests/*.test.ts`。除外0件。文字範囲・結合・下書き・復旧・挿入位置を含む |
| 画面・外部経路 | 88 | 2 | Fjall と一時 PostgreSQL 18 で各45件中44件成功。同じ [link-guards の1例](../../../web/tests/e2e/link-guards.spec.ts#L94)が両構成で失敗 |
| v0.2 Rust | 15 | 0 | `sousarc-workspace-query` の `export_relations`。通常リンク・輸出・言語別の検査を含む。旧版の画面試験はソース照合のみ |

v0.3 の既存試験は延べ1,339件中1,337件成功。別枠で、下記の追加観察5例を Chromium で両構成とも確認した。追加観察には問題の再現も含む。比較用の過去版・再試行・試作中の確認と WASM 往復は合計に含めない。画面確認には一時コピーで[既存の試験文書と保存処理](../../../web/tests/e2e/reference-library.ts#L70)を利用し、製品や試験には変更を残していない。

### 通常リンクと参照の点検範囲

旧版の `tests/browser/export-relations.spec.js:603-665` は本文の `前😀 [Missing](sousarc:page:…)` を対象に、Book の検査から欠落リンクの記述全体を選び、修正後に検出が消えることを確認する。同 `:667` は言語と概要欄を区別。`crates/sousarc-workspace-query/src/export_relations/book_health.rs:814` でも通常リンクと輸出の欠落を検査する。

v0.3 では同じ Book の読める2文書を使う。利用文書には「前😀 」に続けて存在しない文書への `sarcdoc:018f1f4a-3c3b-7c8f-9e2a-222222222222`、読める元文書の存在しない節 `#absent0000A`、さらに `metadata.links` に最初と同じ宛先を保存した。保存内容と再読込結果が一致することを確認した。

| 保存して「参照の健全性」を開く、または再検査する | 検出 | 未検査文書 |
| --- | ---: | ---: |
| 上の通常リンクと明示リンクのみ | 0 | 0 |
| 同じ段落に存在しない輸出 ID の `inline_reference` を追加 | 1（輸入の `missing_export`） | 0 |
| その輸入だけを解除し、リンクは残す | 0 | 0 |

[検査が列挙する対象](../../../crates/documents/src/api/reference_health/scan.rs#L209)は参照と式。編集画面の[「リンク先を確認」](../../../web/src/editor/Toolbar.tsx#L552)は[形式が不正なリンク](../../../web/src/editor/ToolbarLinkOverlay.tsx#L18)があるときに出る。この例では両方のリンクが[形式の検査](../../../web/src/editor/schema.ts#L26)を通るためボタンも出ない。初回はボタンを押す想定で待ち時間を超えたため、表示条件を確認して両構成で非表示を検証した。対照の [`sarcdoc:broken` の修復試験](../../../web/tests/e2e/link-picker.spec.ts#L210)は両方で成功した。従って通常リンク切れの修復は部分実装に残した。

### 消した見出しへの移動

1. [既存試験](../../../web/tests/e2e/link-guards.spec.ts#L94)で「スプライトの通貨」を編集し、節 `_FbFaMe64-c` の見出し「交換札の仕組み」を選んで Backspace。空の見出しでもう一度 Backspace を押して段落に戻す。
2. 同じ URL のハッシュを一度外してから元のキーへ移動する。期待は見出し消失の通知。[128行目](../../../web/tests/e2e/link-guards.spec.ts#L128)で5秒以内に通知が現れない。Fjall の単独再試行2回でも再現した。
3. 別の一時試験でスクロール先を記録すると、旧キーは空の `P` へ、未使用の `absent0000A` は消失通知へ、Undo 後の旧キーは `SECTION` へ進んだ。別に v13 の段落にその旧キーを持たせて閲覧画面で通常の URL を開くと、同じキーの節がなくても `P` に移動した。いずれも両構成で同じだった。

| 同じ試験を独立ビルドで比較 | 結果 |
| --- | --- |
| `938b813d102f19ab31fea6629af0682f00ddf315`（変更直前） | Fjall で成功 |
| `55586cfdebbf24123bbaf04efa6f3d1e7a9a3c79`（部分参照から段落・通常セルへ移動する変更） | Fjall で通知の検査に失敗 |
| `02f0389`（今回の調査版） | Fjall と PostgreSQL で同じ失敗。部分参照から[元段落](../../../web/tests/e2e/reference-partial.spec.ts#L340)と[元セル](../../../web/tests/e2e/reference-partial.spec.ts#L386)を開く試験は成功 |

[空の見出しからの変換](../../../web/src/editor/editorInput.ts#L94)では、[節アンカーを段落キーに引き継ぐ](../../../web/src/editor/commands.ts#L122)。`02f0389` の編集画面は通常のリンク移動でもその段落の位置を返し、閲覧画面も節や表のほかに原文キーを探索した。当時の Graphify の `backspace → paragraphCommand` と `RichTextEditor → revealEditorAnchor` は EXTRACTED。画面でどの要素へ移動するかは上の試験で確認した。[現在の移動先と残る一括点検](remaining.md#通常リンクの移動と一括点検)

### 別文書の値を検索条件にする

[既存の2文書](../../../web/tests/e2e/reference-library.ts#L70)を使う。元文書の[人物表と集計表](../../../crates/ssdf/tests/fixtures/table-functions.json)を v13 にして合計セル `totalCell0A` を輸出。利用側は[文中・通常セルの2か所に輸入](../../../crates/ssdf/tests/fixtures/linked-inputs.json)し、同じセルの取寄と合計行 `Cell000031A` のスニペットを追加した。直接の利用は1文書の輸入2・取寄1、輸出 ID で絞ると輸入2。スニペットは[索引](../../../crates/documents/src/index/usages.rs#L48)の対象外。

利用側に対応表 `maptable00A` と[検索式](functions.md#評価と参照機能の境界)を置き、元文書の Beryllium の年齢だけを変えて保存、利用側で再取得した。次に同じ輸出 ID で対象を実セルから表全体に変え、元に戻した。

| 年齢・輸出対象 | 文中の輸入 | 利用側の検索結果 | Book の検出 |
| --- | --- | --- | --- |
| 30・合計セル | 72 | 出発前 | 0件 |
| 31・合計セル | 73 | 出発後 | 個別照会なし |
| 32・合計セル | 74 | 範囲外（未一致） | 0件 |
| 31・表全体 | 種類の不一致 | 同じ理由のエラー。取寄は73を表示 | `incompatible` が輸入2件と式1件 |
| 30・合計セルに復旧 | 72 | 出発前 | 0件 |

輸出の種類が変わっても輸出 ID 別の参照元は2か所。検査側は `inline0000A` と `lookup0000A` が `broken`、`result0000A` が `formula`。元の1件を直すと3件とも消えた。利用側の原文とリビジョンは試験の前後で同じだった。

### 同じ文字要素を全体と部分で取寄する

上の元文書の通常セル `Cell000009A` にある `Beryl`（原文キー `Cell000008A`）から、利用文書の段落に2つの取寄を置いた。元の人物表を残し、取寄に使わない集計表とその輸出を外して名前を `Keryl` に変えた。

| 0始まりの端点 | 初回 | 再取得 | 元の原文に戻した後 |
| --- | --- | --- | --- |
| `[1, 4)` | ery | 再選択。`broken` の `reselect` が1件 | ery |
| `[0, 5)` | Beryl | Keryl | Beryl |

[取寄の一覧用キー](../../../crates/documents/src/index/usages.rs#L35)は両方とも開始側の `Cell000008A`。利用側の挿入キーで区別できる。復旧後の検出は0件、利用文書は不変。**同じ語が1か所だけ残っていても追従は保証されない。** 文字途中を指定した葉の全文が照合に含まれるため。[照合する情報](ssdf.md#本文を取寄するために必要な版の情報)

### 文書版と範囲の照合

[資料内の v11 の2文書](ssdf.md#v11-で往復できる2文書)から一時的に複製を作り、現行の Web 用 WASM で `validate_draft_body`、`encode_write` と [`ReferenceSession`](../../../crates/ssdf/src/wasm/references.rs#L22) を確認した。

- **元 v11 → 利用 v13**　[掲載した文中取寄の JSON](ssdf.md#本文を取寄するために必要な版の情報)の `basis` と [`range_basis` の戻り値](../../../crates/ssdf/src/wasm/references.rs#L137)が一致。「👩🏽‍🚀は」とルビ付きの「青葉」（読み「あおば」）を表示した。元の「集合」を「合流」に変えると `reselect`。展開前後で利用側の更新要求のバイト列は一致した。文中参照を v11 に残した場合と、v13 で `basis` が欠落または仮値 `v-A7` の場合は拒否された。
- **元 v13 → 利用 v11**　「人物設定」だけを v13 とし、最初の輸出 ID を保ったまま対象をデータ行 `QQAAAAAAABI` に変更。「第一章」の既存のブロック輸入が1行の表を返した。いずれもローカルの更新要求作成まで。画像を含むこの例をサーバーに保存していない。

### 部分参照の再確認手順

旧版は別のビルド先で `cargo test --offline --locked -p sousarc-workspace-query --lib -- export_relations` を実行。v0.3 は次の既存試験を実行した。[専用 PostgreSQL の試験と辞書試験](#表関数の再確認手順)は既定の除外から個別に実行。画面ではテスト専用の `SOUSARC_TEST_DATABASE_URL` を設定し、プロジェクト別に実行する。節リンクの再現だけなら末尾のファイル指定を `link-guards.spec.ts:94` に絞る。

```sh
cargo test --offline --locked -p sousarc-ssdf --all-features
cargo test --offline --locked -p sousarc-documents -p sousarc-document-archive -p sousarc-content -- --test-threads=2
(cd web && node --test --test-concurrency=3 tests/*.test.ts)
cargo xtask test-wasm
d="$(mktemp -d)"
cargo xtask dev-build --dest "$d/dev"
for project in fjall postgresql; do
  SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- \
    --project="$project" --workers=2 --output="$d/out-$project" \
    reference-partial.spec.ts reference-editor.spec.ts reference-lifecycle.spec.ts \
    reference-picker.spec.ts document-references.spec.ts reference-conflict.spec.ts \
    document-transfer.spec.ts:448 external-api.spec.ts:1151 external-api.spec.ts:1053 \
    link-guards.spec.ts:94 link-picker.spec.ts:210
done
```

`cargo xtask test-wasm` は [v13 試料を含む編集往復](../../../web/tests/editor-wire.ts#L32)と更新要求のバイト比較に成功した。以下は以前の版ごとの検証記録。本文の版や当時の未実装項目は[最新の残作業](remaining.md)と区別する。

## 表関数の追加後

[初回実装](../../implement/verification.md#table-functions) ・ [修正と配備試験](../../implement/verification.md#table-function-review) ・ [使い方](../../implement/table-functions.md) ・ [索引の比較](../../implement/table-function-cost.md) ・ [SSDF v12 の保存例](../../../crates/ssdf/tests/fixtures/table-functions.json)

2026年12月21日、`edb982e902c784f6301f3a1e043d651a9e549b69` と旧版 `e83d23b` を照合。**v0.3 の既存試験は延べ1,174件、v0.2 は8件成功、失敗0件**。別に、下記の2例を使った画面試験が2構成で計4件成功した。いずれもローカルの試験環境を使用。実装時の集計や以下の v11 導入時の件数は加算していない。

| 今回実行した既存試験 | 成功 | 内訳 |
| --- | ---: | --- |
| v0.3 Rust | 439 | SSDF 156、文書サービス165、外部取得を含む配信側80、転送形式30。専用 PostgreSQL 18 の7件と辞書の1件を別実行して加算。再起動試験の子プロセスは単独集計から除外 |
| Web 単体 | 687 | `web/tests/*.test.ts`。除外0件。[式入力と改行](../../../web/tests/formula-picker.test.ts#L74)、[v12 下書きの復旧と競合](../../../web/tests/editor-session.test.ts#L1557)を含む |
| 画面・外部経路 | 48 | Fjall と PostgreSQL 18 で各24件。表関数8、関数セルとコピー11、輸出の競合2、Book 転送1、REST・MCP 2。一部の表操作は Firefox・WebKit でも確認 |
| v0.2 Rust | 8 | `sousarc-workspace-query` の旧表検索・代替値の2試験と `table_context_tests` の6試験。検索12例はこのうち1試験内の例 |

[WASM の検査](../../../crates/ssdf/tests/wasm.cjs#L445)と[エディタ往復](../../../web/tests/editor-wire.ts#L32)では、言語1・2を含む本文の計算結果と保存要求のバイト列が一致した。以下は `efddaa3` までの実装と、それに続く修正を合わせた確認箇所。

| 比較点 | 結果 |
| --- | --- |
| 旧 `tbllookup` と `tblasrowhead` | [旧実装と操作例](functions.md#旧版の根拠)を調査。行・列、先頭列の一意性、前方一致、符号付き差分、未一致時だけの代替を[言語2で確認](../../../crates/ssdf/tests/table_functions.rs#L74)。旧例との違いは[下表](#旧表検索の照合)を参照 |
| 言語版と文書版 | [混在試験](../../../crates/ssdf/tests/table_functions.rs#L12)で言語1・2を v12 に保存。v11 までの本文への言語2の混入、言語1での新しい命令、未対応の言語版を拒否 |
| 同一文書と転送後の別表 | [検索語を別セルから取得](../../../web/tests/e2e/table-functions.spec.ts#L200)。[転送先の年齢を変更](../../../web/tests/e2e/document-transfer.spec.ts#L378)し、輸出元での再計算を確認。別文書を直接検索する構文は追加していない |
| 結合表での検索と集計 | 4 × 5 の表に対する[全150矩形の6種の集計と、順序を変えた3,936式の検索](../../../crates/ssdf/src/document/formula/differential_tests.rs#L88)で、直接走査と索引による値・診断・出力量を照合 |
| 修正後の境界 | [失敗時の参照深度](../../../crates/ssdf/tests/table_lookup.rs#L371)、[集計の再利用](../../../crates/ssdf/tests/table_aggregate.rs#L336)、[初回 v12 保存中の取り消し・再起動・競合](../../../web/tests/e2e/table-functions.spec.ts#L109)、[輸出定義の競合後の表関数](../../../crates/document-archive/src/merge/tests.rs#L617)を再確認 |

### 旧表検索の照合

v0.2 の `crates/sousarc-workspace-query/src/directives/expressions/tests.rs:5,213-252` の12例を確認した。元の試験は `pageid` で別文書の表を読む。ここでは**検索条件と戻り値**を比較するため、[v12 の試料](../../../crates/ssdf/tests/fixtures/table-functions.json)を複製し、人物表の Mica の役割を空欄から旧例の Support に変更。集計表の `lookupRow0A` に式を入れ、`table("people0000A")` と `.text()` を使った。本文への配置や別文書を引数に渡す機能、旧記法からの自動変換は対象外。

| 旧テストの順 | 条件 | 照合結果 |
| --- | --- | --- |
| 1〜5 | 行検索の位置指定、名前列から年齢列、差分 −2、差分 0、前方一致 | 順に `24`、`24`、`Beryl`、`Beryl`、`24` が一致 |
| 6・7 | 正規表現で2人のどちらか、または10代の年齢に一致 | 旧版は `24` と `Mica`。現行の `"regex"` は構文検査で拒否。A3 |
| 8・10 | 列検索で行差 +1、−1 | `18`、`24` が一致 |
| 9 | 先頭行見出しを保ち、Beryl の行で 24 を探し、Mica の行から読む | 旧版は `18`。現行では[指定方向に見出しがない](../../../crates/ssdf/src/document/formula/grid.rs#L220)ため評価で失敗。A4 |
| 11・12 | 検索未一致時だけ代替文字列を返す | `未登録` と空文字が一致 |

同じ表構造で再現したのは9例。これに[見出しの変更や並べ替えなど10例](functions.md#旧版の列検索で行名を使う場合)と、2引数の `table`、単独の `range`、`selected()` の3例を加え、計25例を一時的な検査で比較した。20例は Rust の保存往復・索引利用・直接走査と WASM の評価で値または診断が一致。残り5例は双方が式を拒否した。これとは別に v12 の輸出対象に `cell`、`rect`、`row`、`range` を指定すると下書き検査と保存要求の生成で拒否された。

### 表関数を使った参照の照合

[表関数の試料](../../../crates/ssdf/tests/fixtures/table-functions.json)をそのまま元文書 A とし、[参照の試料](../../../crates/ssdf/tests/fixtures/references.json)の利用文書 B を次のように組み替えた。前節の Support は加えない。

- A は v12。`people0000A` を入力にした `report0000A` の表全体を1件だけ輸出。結果の1行目には、前方一致の年齢、文字列 `"24"` を探す列検索、名前 `"Beryl"` の一意検索が並ぶ。
- B は v11。同じキーの人物表を複製して Beryl の年齢を 97 にする。A の輸出 ID を使う輸入を2個、同じ表キーで取寄とスニペットを各1個挿入する。挿入キーは順に `Q000000002A`、`Q000000009A`、`Q000000003A`、`Q000000004A`。
- 各行は初期状態から独立に実施。WASM の `ReferenceSession` と Rust の `Resolver::for_output`（Full・Search・Annotated）に同じ原文を渡すと、1回の解決で追加要求は A の1文書だけ。B の更新要求のバイト列は展開前後で一致した。

| A の変更 | 表示と検索 | Rust の挿入位置別の診断 |
| --- | --- | --- |
| 変更なし | 年齢24、合計72。展開検索で `72` が4か所。B の 97 は使わない | なし |
| Beryllium を 30 → 31 | 4か所とも合計73 | なし |
| Beryl を 24 → 25 | 年齢25、合計73。固定の `"24"` を探す列検索だけが未一致 | `formula` 4か所 |
| Mica を Beryl に改名 | 一意検索が重複。先頭一致は24、合計72 | `formula` 4か所 |
| 同名で輸出 ID を変更 | 取寄とスニペットだけが合計72を表示 | `missing_export` が輸入の2か所 |
| A を提供できない | 古い結果を表示せず、合計も検索に出ない | `unavailable` 4か所 |

**点検に使う情報**　計算失敗の2例では、輸入2か所と取寄に「セルを計算できません」と出て、[スニペットは該当セルが空欄](../../../crates/ssdf/src/document/resolution/snippet.rs#L571)。失敗した式の文言は展開検索に含まれない。WASM の参照プレビューでは表の取得に成功し、各結果の最上位の `issue` は省略された。[C1 の利用一覧は原文、C2 の点検は挿入位置別の診断](remaining.md#c-の一覧と一括検査)を使う根拠になる。

**追加の画面確認**　実装版の一時コピーで、[保存の補助処理](../../../web/tests/e2e/reference-library.ts#L13)から試料を入れ、Chromium で「再取得」した。Fjall・PostgreSQL 18 のそれぞれで次の2例が成功。利用側の原文とリビジョンは不変、画面の例外は0件。これらの一時試験はリポジトリに追加していない。

1. A の結果表を `totalCell0A`（`sum(column(table("people0000A"), "年齢"))`）だけの1行1列にし、B は輸入1個だけとする。30を31に変更すると、表は1セルのまま72から73に更新された。
2. 4か所の初期値、24から25への変更、同名による重複、輸出 ID の変更を順に確認。表示と空欄は上表のとおり。読めない場合はローカルの解決器で確認し、画面の権限境界は既存の[外部取得・検索の試験](../../../web/tests/e2e/external-api.spec.ts#L1053)で確認した。

### 表関数の再確認手順

v0.2 のルートで以下を実行。v0.3 とビルド先を分ける。

```sh
CARGO_TARGET_DIR="$(mktemp -d)" cargo test --locked --offline -p sousarc-workspace-query --lib -- \
  directives::expressions::tests::lookup_supports_both_axes_names_offsets_and_matching_modes \
  directives::expressions::tests::fallback_is_lazy_and_does_not_hide_invalid_queries \
  directives::expressions::table_context_tests
```

v0.3 は `edb982e` のルートで次を実行する。既定で除外される9件のうち、[試験専用の空の DB](../../implement/run.md)を個別に用意する7件と、展開した辞書を `SOUSARC_TEST_SEARCH_DICTIONARIES` で指定する1件を追加実行した。画面試験は PostgreSQL の場合に試験用の `SOUSARC_TEST_DATABASE_URL` が必要。WASM は[往復試験の手順](#再現方法)でリリースビルドを使い、`node crates/ssdf/tests/wasm.cjs "$d"` も実行した。

```sh
cargo test --locked --offline -p sousarc-ssdf --all-features
cargo test --locked --offline -p sousarc-document-archive
cargo test --locked --offline -p sousarc-documents -p sousarc-content -- --test-threads=2
(cd web && node --test --test-concurrency=4 tests/*.test.ts)
d="$(mktemp -d)"
cargo xtask dev-build --dest "$d/dev"
for project in fjall postgresql; do
  SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- \
    --project="$project" --workers=2 --output="$d/out-$project" \
    table-functions.spec.ts external-api.spec.ts:980 external-api.spec.ts:1053 \
    document-transfer.spec.ts:378 reference-conflict.spec.ts \
    function-cells.spec.ts function-clipboard.spec.ts
done
```

## 文書参照実装後の再検証

2026年12月21日、作業ブランチの `253aa66bd92b2af83f6d9b080b027b66c4c75ce3` を使用。**既存試験で延べ1,154件成功、失敗0件**。さらに下の保存例を使った画面試験が2構成で成功した。実データや配備先を使わず、[実装時の試験](../../implement/verification.md#document-references)・[修正時の試験](../../implement/verification.md#reference-review)・[負荷の計測](../../implement/reference-cost.md)とは別集計。ブランチ全体の全試験を再実行した件数ではない。

| 実行した範囲 | 結果 |
| --- | --- |
| Rust の SSDF・転送形式・文書サービス・外部取得・検索・移行 | 通常421件。既定で除外される9件のうち、専用 PostgreSQL の7件と辞書2種を使う1件を別実行し、計429件。残る1件は[再起動試験が呼ぶ子プロセス](../../../crates/documents/src/hooks/tests/process.rs#L17)で、単独の件数に含めない |
| Web の単体試験 | 659件。スキップ0件。例として[表内の選択から表全体を指定](../../../web/tests/editor-references.test.ts#L153) |
| ブラウザーと外部経路 | Fjall・一時 PostgreSQL で各33件。参照の表示・編集・競合・再取得19件、REST・MCP 2件、転送1件、関数セル・コピー11件。別文書の目次と抜粋は[複数のブラウザー](../../../web/tests/e2e/document-references.spec.ts#L202)でも確認 |
| 別枠の往復・照合 | [既存の WASM 試験](../../../crates/ssdf/tests/wasm.cjs)と[エディタ往復](../../../web/tests/editor-wire.ts#L32)が成功。下の2文書の照合、11分野133項目と旧構文18種の集計も上記の件数に加えていない |

### v11 の2文書を使った確認

[保存例](ssdf.md#v11-で往復できる2文書)の「人物設定」を A、「第一章」を B とする。B には A からの輸入2件、表の取寄1件、スニペット1件と、自文書の目次1件がある。Rust の [Resolver](../../../crates/ssdf/src/document/resolution.rs#L536) には原文を直接、WASM の [ReferenceSession](../../../crates/ssdf/src/wasm/references.rs#L18) には取得 API と同じ形の架空の応答を渡した。この段階では画像の要素と属性を確認し、実体の読込みは別に画面で試した。

| 操作 | 確認結果 |
| --- | --- |
| 2文書を個別に読み書き | Rust の `pack` → `unpack`、WASM の下書き検証、編集ノードへの変換・復元で元と一致。同一の要求 ID と基準版で更新要求を符号化すると、往復前後で A は1,786バイト、B は898バイトのまま全バイト一致 |
| B の5件をまとめて表示 | 必要な外部文書は A の1件。段落のルビと連続した2ブロックを輸入。取寄した表の結合セルに、太字・リンク付きの 24 と画像「星」が現れる。抜粋には出典、目次には「第一章」のみ |
| 輸出 ID を維持して改名し、青葉を紅葉、24 を 25 に変更 | B の原文を変えずに表示が更新される。2件の輸出に同じ名前を付けても ID で特定。先頭だけ ID を変更するとその輸入だけ `missing_export` |
| A を読めない状態にする | 外部の4件は `unavailable`。元の題名・青葉は出ず、自文書の目次は残る。ブラウザーの表示破棄は[失効の試験](../../../web/tests/e2e/document-references.spec.ts#L80)でも確認 |
| 連続する輸出の途中に区切り線を追加 | A は修復待ち1件。下書きは通り、更新要求は拒否。該当の輸出定義を外し、B が分断前の並びを直接取寄すると、B の指定の保存は通り、表示時は `missing_target` |
| 既存の結合表をキー付きの参照元として渡す | 関数のない表も v9・v10・v11 で取寄できた。通常の閲覧用に一部のキーを省く処理と、[参照先の取得](../../../crates/documents/src/api/reference_sources/tests.rs#L224)を区別する |
| B の原文と検索用の展開結果を比較 | 原文で「青葉」は0か所。展開すると同じ節 `QgAAAAAAAAE` 内の輸入 `QgAAAAAAAAQ` と抜粋 `QgAAAAAAAAo` の2か所。輸出 ID が変わっても抜粋は残る。2文書へのヒットとは数えない |
| 通常リンクと比較 | B の明示リンクは1件、[本文のリンク走査](../../../crates/ssdf/src/document.rs#L1592)は0件、原文の輸入は2件。通常リンク数や展開した語の一致数から[輸出別の利用箇所](remaining.md#c-の一覧と一括検査)を復元できない |

**画像を含む保存例の画面試験**　Fjall と PostgreSQL 18 の一時環境で、Chromium を使い各1件成功。調査用コピーで[テスト用の2文書](../../../web/tests/e2e/editor-library.ts#L10)、[画像登録](../../../web/tests/e2e/inline-images.spec.ts#L23)、[本文の保存](../../../web/tests/e2e/reference-library.ts#L13)、[再取得の試験](../../../web/tests/e2e/document-references.spec.ts#L59)を利用した。再現手順は次のとおり。追加の試験コードは本体に組み込んでいない。

1. テスト用アカウントに24×24ピクセルの PNG を登録する。A・B の文書 UUID を `life.key`・`money.key` に、A の `image_key` を登録した素材のキーに替える。B の明示リンクにも A の UUID を反映し、輸出 ID と要素キーは維持する。
2. A、B の順に保存して編集用の本文を読み直し、両方とも入力と一致することを確認。B の表示でルビ「あおば」、もう一方の輸入「出発は正午」、抜粋、目次を確認。取寄した表で元セルと関数セルの両方に「24」のリンクがあり、2画像の `naturalWidth` はそれぞれ24だった。
3. A の輸出 ID を保って改名し、「紅葉」「25」に変更する。B で再取得し、ページの再読込み後にも新しい表示を確認。B の原文と改訂番号は変化しなかった。
4. 輸出名を保って先頭の ID だけを変更する。B で再取得すると最初の位置に「輸出が見つかりません」と出て、もう一つの輸入、スニペット、取寄した表は残った。

**未対応を確認した入力**　試料を複製し、次の変更を1件ずつ加えると下書き検証と更新要求の生成がともに失敗した。形式名は試験用の案。現在受理する形式は[現行の型](../../implement/document-references.md#ssdf)を参照。

- v10 の輸出または参照、当時未対応だった文書版12。現在は表関数用に[文書版12を受け付ける](#表関数の追加後)。
- `inline_reference`、`inline_function`、`block_function`。取寄対象 `row`・`rect`・`cell`・`range`、通常の表の取寄に加えた `basis`。スニペットの個別対象 `row`・`blocks`。
- 言語1の `lookup_row`・`lookup_column`・`if_missing`・`selected()`、文書 ID と表キーを渡す `table`、旧機能名の `export()`・`reference()`。通常文字としての保存は従来どおり。

### 再実行するには

当時の `253aa66` のルートで依存導入済みのローカル環境を使う。以下の画面試験の行番号はこの版のもの。現行の表関数試験は[表関数の再確認手順](#表関数の再確認手順)を参照。追加8件には専用の `SOUSARC_TEST_POSTGRES_URL` または `SOUSARC_TEST_SEARCH_DICTIONARIES` を用意し、対象の試験名を指定して `-- --ignored --exact` で個別に実行した。ブラウザーの PostgreSQL 構成はテスト専用の `SOUSARC_TEST_DATABASE_URL` を指定し、プロジェクトを `postgresql` に替える。

```sh
d="$(mktemp -d)"
SSDF_WASM_FIXTURES="$d/fixtures" RUST_TEST_THREADS=3 cargo test --offline --locked \
  -p sousarc-ssdf -p sousarc-document-archive -p sousarc-content -p sousarc-documents \
  -p sousarc-search -p sousarc-ssdf-migrate --no-fail-fast
npm --prefix web test
cargo xtask dev-build --dest "$d/dev"
SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- \
  --project=fjall --workers=2 --output="$d/e2e-out" --reporter=line \
  document-references.spec.ts reference-conflict.spec.ts reference-editor.spec.ts \
  reference-lifecycle.spec.ts external-api.spec.ts:980 external-api.spec.ts:1013 \
  document-transfer.spec.ts:367 function-cells.spec.ts function-clipboard.spec.ts
```

次は[往復試験の手順](#再現方法)で `$d/fixtures` と `$d/bindings` を作った後に実行する。上の比較のうち、保存例の往復・依存先の集約・閲覧不能時の表示を再現できる。保存要求を生成するだけで、サーバーには送らない。

```sh
node crates/ssdf/tests/wasm.cjs "$d"
node --input-type=module - "$d" <<'JS'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { bodyToDoc, docToBody } from './web/src/editor/adapter.ts'
const dir = process.argv[2]
const w = createRequire(import.meta.url)(dir + '/bindings/sousarc_ssdf.js')
const read = path => readFileSync(path, 'utf8')
const request = JSON.parse(read(dir + '/fixtures/writes/references-update.json'))
const text = read('doc/research/v02-to-v03/ssdf.md')
const [a, b] = [...text.matchAll(/\x60{3}json\n([\s\S]*?)\n\x60{3}/g)]
  .slice(0, 2).map(match => JSON.parse(match[1]))
const encode = body => w.encode_write('update', { ...request, body })
for (const body of [a, b]) {
  const doc = bodyToDoc(w.validate_draft_body(body))
  doc.check()
  assert.deepEqual(docToBody(doc), body)
  assert.deepEqual(encode(docToBody(doc)), encode(body))
}
const refs = b['doc-root'].children
const key = refs[0].ref.document
function show(source) {
  const s = new w.ReferenceSession('01900123-4567-7000-8000-000000000002', b, refs)
  try {
    assert.deepEqual(s.step([]).needed, [key])
    const { needed, results } = s.step([source])
    assert.deepEqual(needed, [])
    return refs.map(r => results[r.key])
  } finally { s.free() }
}
const ok = show({ key, title: '人物設定', version: 'local', body: a })
assert.equal(ok[0].blocks[0].children[1].reading, 'あおば')
assert.equal(ok[4].headings[0].title, '第一章')
const denied = show({ key })
assert.deepEqual(denied.map(r => r.issue), [...Array(4).fill('unavailable'), undefined])
assert.doesNotMatch(JSON.stringify(denied), /人物設定|青葉/)
console.log(encode(a).length, encode(b).length, 'OK')
JS
```

## 関数セル実装後の再検証

2026年12月21日、作業ブランチの `848e87286fa1fc5140f3c7384cc675ce72888a04` で関数セルと関連機能を再確認した。[実装時の総合試験](../../implement/verification.md#function-cells)や下の初回調査と重なるため合算しない。[現行と残作業](remaining.md)を区別するために選んだ試験は **216件成功、失敗0件**。

| 対象 | 実行範囲 | 成功 |
| --- | --- | ---: |
| SSDF と転送形式 | `cargo test --offline --locked -p sousarc-ssdf -p sousarc-document-archive`。[式の検証・評価](../../../crates/ssdf/tests/functions.rs#L33)、[マージ](../../../crates/document-archive/src/merge/tests.rs#L536)など | 92 + 26 |
| 文書サービス | `cargo test --offline --locked -p sousarc-documents --lib` の末尾に `tests::portable` または [関数セル置換の試験名](../../../crates/documents/src/mutations/external_edit/tests.rs#L1368)を指定 | 9 + 1 |
| Web | `web/` で `node --test tests/function-cells.test.ts tests/function-clipboard.test.ts tests/editor-session.test.ts tests/ssdf-migration.test.ts` | 77 |
| ブラウザ | 下の一時ビルドで [関数セル](../../../web/tests/e2e/function-cells.spec.ts#L44)と[クリップボード](../../../web/tests/e2e/function-clipboard.spec.ts#L30)。Fjall 構成。Firefox・WebKit はキーボードでの確定・再編集も確認 | 11 |

```sh
d="$(mktemp -d)"
cargo xtask dev-build --dest "$d/dev"
SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- --project=fjall \
  --workers=2 --output="$d/e2e-out" --reporter=line function-cells.spec.ts function-clipboard.spec.ts
```

### 関数セル実装時点の保存・評価の境界

以下は `848e872` に対する別枠の記録。ここに出てくる「提案例」は `git show 660cfc7:doc/research/v02-to-v03/ssdf.md` で確認できる。当時の案では文書版を仮に11としていた。[現行の v11](#v11-の2文書を使った確認)は異なる内容で実装済み。[往復試験の手順](#再現方法)を当時のソースに対して実行し、[既存の試験](../../../web/tests/editor-wire.ts#L32)で関数セル入りの本文も保存要求のバイト列が一致した。同じ生成物で `validate_draft_body`、`encode_write`、`evaluate_functions`、`decode` を呼び、設計例と照合した。

| 入力 | 確認した結果 |
| --- | --- |
| [標準の2表](../../../crates/ssdf/tests/fixtures/functions.json#L1)を `document` として復号 | Rust が生成した `functions-results.json` と WASM が全5セルで一致。数値48と51、リンク・ルビ・画像の列、文字列「北港 帆船 白」、範囲外の診断 |
| 「航海」の `nested0000A` で式をプレビュー | 行・列の数は1と5、現在位置は0と3。別表の「年齢」は24、2列目の数値は48。行見出し「朝」と列見出し「港」を取得。`-7 % 3` は −1 |
| 2引数の `table`、`lookup_row`、`lookup_column`、`if_missing`、`selected()`、`export()`、`reference()`、`{{index}}` | 言語1の式として受理されず、プレビューで診断。通常文字の `{{…}}` は実行対象外 |
| 先頭行見出しの表で行名「24」を指定。ほかに画像の数値化、自己参照、ゼロ剰余、範囲外を試す | 各式の構文は有効で、下書き検証・更新要求の符号化が通る。実際の評価では個別にエラー。新規入力の[確定を止める処理](../../../web/src/editor/FormulaDialog.tsx#L30)と、壊れた既存式を残す保存時の検証を混同しない |
| 当時の元文書の提案例の文書版を10にし、試験用の複製から `metadata.exports` だけを外す | 結合セルで太字・リンク付きの 24 と星の画像を返す。エディタ往復と更新要求のバイト比較に成功。v9 の関数セル、言語2の式、`children: []` の併記は拒否 |
| 文書版を10にして輸出定義を残す。利用側の8ブロックも1つずつ個別に検査 | 輸出定義は `exports`、各要素は `inline_reference`・`block_reference`・`inline_function`・`block_function` で拒否。下書き検証と更新要求生成の両方を確認 |
| `merged-body.msgpack` の v9 と、版の値だけを10にした同じ結合表、関数セルを含む `functions-body.msgpack` を閲覧用に復号 | 前2例では実セルのキーが省かれ、最後の例は通常セルのキーも保持。当時は閲覧用の変換しかなかった。現在は[参照元をキー付きで読む経路](../../../crates/documents/src/api/reference_sources.rs#L147)もある |
| [標準の2表](../../../crates/ssdf/tests/fixtures/functions.json#L1)の中身を変えずに文書版だけ10から11へ変更 | 当時の下書き検証と更新要求の生成は `unsupported SSDF version 11` で拒否。Web の `bodyToDoc` と `currentBody` も拒否。判定関数を単独で呼ぶと `containsFormulas` は偽、`needsSsdfV9Upgrade` は真。未対応版を実際に変換した結果ではない |

試験用の削除・版変更は判定箇所を切り分けるためだけに行った。既存データの移行手順には使わない。この段階では別文書の認可・展開、本文関数、次の保存形式は未実装だった。利用者データ・稼働中のサービスは使っていない。

## 初回調査の記録

**検証の範囲**　以下は `6e05b35` を基準とした初回記録。2026年12月20日に両版のコード・既存テストを調べ、SSDF v9 の保存境界と候補ライブラリを一時環境で試した。製品の保存形式、依存定義、実行コードに変更はない。設計案に対する今後の試験と、今回実行した確認を分けて示す。

## 初回の比較表の照合

初回の棚卸しを分野と判定で再集計した。当時の未実装は旧版の35項目と、旧版のスニペットに近い新提案の「取寄」1項目。現在の集計は[更新後の一覧](README.md#11分野の集計)を参照。部分実装、提供条件が未確定のもの、合意により再現しない動作は別に数えた。

旧エディタの `sousarc-static-doc/portal/markdown-editor/directive-registry.js:6-24` から名前を取り出し、[旧18構文の表](functions.md#v02-の18種と移行先)と集合・件数が一致することを確認した。Rust の `crates/sousarc-document/src/document/expression.rs:77-101` で扱う16種との差は `index` と `collapse-info`。表に関わる10種のうち `tblinfo` は表の構造設定、値を求めるものは9種。

## 初回の SSDF v9 を往復させた結果

通常の文章とセルを式に変換せずに読み書きできる。新しい式をセル属性に足すだけでは保存に到達しない。特に、**エディタで情報が失われる前の型検査**と、**閲覧用にキーを落とす前の参照解決**が必要になる。

| 入力・操作 | 実際に観測した結果 | 設計への影響 |
| --- | --- | --- |
| 通常セル、リンク内の太字、コードブロックをそれぞれ `cell_ref(self, 0, 1).inner()` という文字に変更 | 下書き検証、エディタの往復とノード検査に成功。往復前後で更新要求のバイト列が一致 | 専用の関数要素にだけ式の解析を適用できる。通常文字の自動変換は不要 |
| 実セルを空にして仮の `formula` 属性を追加。または `metadata.exports` を追加 | どちらも下書き検証と更新要求の符号化で `unknown field` | [本文・メタデータの型](../../../crates/ssdf/src/document.rs#L47)と[セルの型](../../../crates/ssdf/src/document.rs#L568)を変更し、言語版と排他を検証する |
| インライン側に `inline_function`、ブロック側に `function_block` を個別に挿入 | どちらも両経路で `unknown variant` | [行内](../../../crates/ssdf/src/document.rs#L420)と[ブロック](../../../crates/ssdf/src/document.rs#L299)に受け口が要る |
| 比較用に上の仮のセル属性を検証に通さずエディタへ直渡し | [読込](../../../web/src/editor/adapter.ts#L74)と[書戻し](../../../web/src/editor/adapter.ts#L241)の往復で仮の属性が消失。`cellHasContent` は偽 | 通常の利用経路では入力時に拒否される。拡張時は[空判定](../../../web/src/editor/tableCellContent.ts#L11)と[結合確認](../../../web/src/editor/tableCommands.ts#L104)も合わせて更新する |
| 同じ結合表を `editSnapshot` と閲覧用 `document` で復号 | 節アンカー・表キーは一致。実セルと内部テキストのキーは閲覧用から消える | [閲覧用変換](../../../crates/ssdf/src/document.rs#L1187)の[保持対象](../../../crates/ssdf/src/document.rs#L1194)に注意。許可された本文をまず共有 Rust で解決し、その後に表示用に変換する |
| 先頭列見出しの結合表で、表全体の (0, 2) と (1, 1) を引く | どちらも同じ `Merged body` の実セルを指した | 提案のデータ (0, 1) から見出し列の1列分だけずらし、[実セルを引く](../../../web/src/reader/tableGrid.ts#L127)。配列の添字ではダミーを読む恐れがある |

### 再現方法

1. v0.3 の [既存試験データの生成](../../../crates/ssdf/tests/contract.rs#L1253)に空の作業ディレクトリを指定し、次のコマンドを実行する。Web の依存導入済みで、Node.js が TypeScript を直接読める環境を使った。
2. [既存の往復試験](../../../web/tests/editor-wire.ts#L10)と同じく `bindings/sousarc_ssdf.js` を読み、`fixtures/writes/merged-update.json` の表の最初の行の2番目の実セルを使う。装飾・コードは `update.json` を使う。
3. 正常例は [validate_draft_body](../../../crates/ssdf/src/wasm.rs#L155) → [bodyToDoc](../../../web/src/editor/adapter.ts#L92) → `doc.check()` → [docToBody](../../../web/src/editor/adapter.ts#L269) の前後の値と、[encode_write](../../../crates/ssdf/src/wasm.rs#L205) に同じ要求ID・版を渡した結果を比較する。仮の変更は元の試料を複製して1種類ずつ加え、下書き・書き込みの両関数で例外を確認する。
4. `merged-snapshot.msgpack` と `merged-body.msgpack` をそれぞれ復号し、キーと結合の対応を比べる。表は2行3列で、左列が行見出し、残り4マスを1個の実セルが占める。

```sh
d="$(mktemp -d)"
SSDF_WASM_FIXTURES="$d/fixtures" cargo test --offline --locked -p sousarc-ssdf --test contract write_wasm_fixtures -- --exact
cargo build --offline --locked -p sousarc-ssdf --target wasm32-unknown-unknown --target-dir "$d/target"
wasm-bindgen --target nodejs --out-dir "$d/bindings" "$d/target/wasm32-unknown-unknown/debug/sousarc_ssdf.wasm"
node web/tests/editor-wire.ts "$d"
```

仮の型名は初回調査時の拒否条件を調べるための試料。将来のワイヤ形式は [SSDF 拡張案](ssdf.md)を参照。上記はローカルの検証と更新要求の生成までで、拡張後のサーバーに保存した結果ではない。

## ライブラリの小規模な比較

製品ツリーの外に試験用プロジェクトを置き、固定の短い入力だけを扱った。版・選定理由・公開資料は[実行基盤の比較](runtime.md#候補の比較)にまとめた。ブラウザは Playwright の Chromium 159.0.8154.6、Firefox 159.0、WebKit 27.2。各試験で同じ値を期待して照合した。

| 試料 | 手順と結果 |
| --- | --- |
| winnow 1.0.5 | 一時 crate の `Parser::parse` に、固定の先頭 `cell_ref(self,`、空白、十進 `u32`、コンマ、空白、十進 `u32`、固定の末尾 `).inner()` を渡した。ネイティブ単体試験と同じ7入力を `wasm32-unknown-unknown` でも使い、Node.js とブラウザ3種で受理・拒否が一致 |
| jsep 1.6.0 | Node.js で11入力の構文木の種類を検査。ブラウザでも代表式、複数式、末尾の余分な文字、三項演算の4例で `CallExpression`、`Compound`、`Compound`、`ConditionalExpression` を確認。構文木の評価は行っていない |
| Luau 0.751 | [公式ソースの CLI](https://github.com/luau-lang/luau/blob/0.751/README.md#L33) を Release ビルド。位置を検査して 24 を返す固定の試験関数でドット呼出しを確認。優先順位、符号の異なる剰余、ゼロ除算の5例を実行 |
| luau-web 1.5.1 | ブラウザの試験内で配布 JS をローカルから供給。既定の JSPI と、JSPI 機能がない状態を試験側で模した Asyncify の各経路で、上記6例の結果を比較。3種とも `24, 4, 2, -2, inf, nan`。別の `return {24,4}` で返った配列状の値は、直接 JSON 化できなかった |

winnow の試料は、空白ありの `cell_ref(self, 0, 1).inner()` と空白なしの `cell_ref(self,0,1).inner()` を受理。後者の行を −1 にする、末尾に `a` または `.extra()` を加える、列を 4294967296 にする、列を空にする、の5例を拒否した。**この実験の整数型は試料専用**。全式の構文解析、参照の取得、セルの評価、装飾の受け渡し、任意スクリプトの隔離は検証していない。

## 既存テスト

v0.2 で **607件**、v0.3 で **924件**、合わせて **1,531件**が成功した。両版のリポジトリルートから実行し、同じ試験の再実行やデータ生成の再実行は加算していない。Rust・Cargo 1.100.0、Node.js 24.22.1、wasm-bindgen 0.2.129 を使用した。

| 対象 | コマンド | 成功件数・内容 |
| --- | --- | --- |
| v0.2 文書・参照 | `cargo test --offline --locked -p sousarc-document -p sousarc-workspace-query --lib` | 249 + 164。式・検索・権限・目次・抜粋など |
| v0.2 編集 | `node --test sousarc-static-doc/portal/markdown-editor/*directiv*.test.js` | 35。補完、設定、入れ子、セル位置など |
| v0.2 転送・統合 | `cargo test --offline --locked -p sousarc-transfer --lib` と `cargo test --offline --locked -p sousarc-workspace-merge` | 84 + 75。依存情報・言語・原文保持と固定値化など |
| v0.3 本文・転送 | `cargo test --offline --locked -p sousarc-ssdf -p sousarc-document-archive` | 78 + 25。本文、表、リンク、外部表示、転送、三者マージなど |
| v0.3 Web | `cd web && npm test` | 602。エディタ、閲覧、下書き、表、検索、移動など |
| v0.3 サーバー | `cargo test --offline --locked -p sousarc-documents -p sousarc-content -p sousarc-ssdf-migrate -p sousarc-search -p sousarc-mcp --lib --bins --no-fail-fast` | 133 + 65 + 3 + 2 + 4。権限、失効、文書配信、移行、外部読取など |
| v0.3 PostgreSQL | `SOUSARC_TEST_POSTGRES_URL` に試験ごとの専用DBを指定し、`cargo test --offline --locked -p sousarc-documents --lib <試験名> -- --ignored --exact` | 通常スキップの7件。保存、複製、ツリー移動・ページ移動、検索、閲覧期限、フック。Unix ソケットのみの一時クラスタを使用し、試験後に停止 |
| v0.3 検索 Worker | WASM のビルド後、`cd web && node --test tests/book-search.browser.ts` | 1。[辞書なしでネイティブ検索と一致し、無効な結果を破棄](../../../web/tests/book-search.browser.ts#L76) |
| v0.3 ブラウザ | 下記の Fjall 版 E2E | 4。編集・保存と閲覧、旧形式の拒否、移送とマージ |
| v0.3 WASM の往復 | `cargo xtask test-wasm` | 別枠。既存7本文、結合表、リンク、装飾・画像で Rust → WASM → ProseMirror → WASM と保存要求のバイト一致を確認 |

一時ディレクトリを使い、[日本語入力、表、リンクの編集と閲覧](../../../web/tests/e2e/editor.spec.ts#L908)の途中で、当時は関数タブに「登録された関数はありません」と出る（`6e05b35` の `web/tests/e2e/editor.spec.ts` 956行目。[現在はセル選択の案内](../../../web/tests/e2e/editor.spec.ts#L956)）ことも確認した。残り3件は [Book を別の WorkShop で編集して競合を解決](../../../web/tests/e2e/document-transfer.spec.ts#L171)、[旧 ZIP と取り消したプランを拒否](../../../web/tests/e2e/document-transfer.spec.ts#L285)、[別所有者へ画像・表・折りたたみのある Page を転送](../../../web/tests/e2e/document-transfer.spec.ts#L312)する試験。

```sh
d="$(mktemp -d)"
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=6 npm_config_offline=true cargo xtask dev-build --dest "$d/dev"
SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- --project=fjall \
  --output="$d/e2e-results" --reporter=line editor.spec.ts document-transfer.spec.ts \
  -g '1024×640 と狭幅|旧ZIPを拒否|別環境の別所有者|Bookを別WorkShop'
```

v0.2 の大規模マージのメモリ計測と v0.3 の実辞書2種を必要とする試験は対象外。通知の[再開試験で起動する補助プロセス](../../../crates/documents/src/hooks/tests/process.rs#L36)は独立に数えていない。両製品の全機能や匿名公開の実機試験、利用者データの変換試験は行っていない。

## SSDF 案の例を照合した結果

元文書・利用側・部分取寄の初回版（`git show e774e25:doc/research/v02-to-v03/ssdf.md`、文書版は当時仮置きの10）の JSON 3例を読み、輸出 ID と利用側の対応、実セル指定、矩形の並び、関数の入力を照合した。「集合👩🏽‍🚀は」の書記素範囲 `[2, 4)` は「👩🏽‍🚀は」になり、利用側の保存例に「青葉」はない。

- **拒否の確認**　2文書をそのまま、次に `schema_version` だけを9に替えて、当時の v9 用 WASM の下書き検証と保存要求の符号化に渡した。元文書は `exports`、利用側は `inline_reference` で毎回拒否された。版番号だけ変えて新しい型を受け入れることはできない。
- **比較用の対照**　新設の輸出定義を外し、行内の新型は記号1文字、ブロックの新型は区切り線、式のセルは同じキー・結合幅の通常空セルにした v9 を一時作成した。両文書とも実際の下書き検証、エディタの往復と保存要求のバイト比較に成功した。表は見出し込み2行4列で、最終列のダミーから同じ結合元を取得できた。これらの置換は試験専用であり、移行時に情報を削る手順として使わない。
- **初回の制約**　この時点では参照を読み書きする製品経路がなく、権限の異なる利用者間の連携や依存先の変更への追従は確認していない。現在のブロック参照は[冒頭の再検証](#文書参照実装後の再検証)を参照。

## モックの操作確認

**2026年12月21日の再確認**　作業ブランチ（`253aa66`）の [mock.html](mock.html) を Chromium・Firefox・WebKit でそれぞれオフラインで開いた。「行を輸出」から第一章に「青葉」を輸入し、元文書を変更して再取得すると「紅葉」に変わった。画面内の「開き直す」では更新後の内容を維持し、ブラウザーの再読み込みでは初期状態に戻った。3環境とも HTTP・HTTPS 要求とページ例外は0件。この行単位の操作は本体では[今後の対象](remaining.md#d-の範囲ごとの判断)。

**初回調査**　[操作手順](README.md#モックを試す)に沿い、[mock.html](mock.html) を `file://` から直接開いた。Playwright の Chromium、Firefox、WebKit をオフライン設定にし、各ブラウザの 1366 × 930 と 390 × 820 で次の動作を確認した。ブラウザからの HTTP・HTTPS リクエスト、ページ例外、コンソールエラーはいずれも0件。上の既存テストの件数には含めない。

| 試した操作 | 結果 |
| --- | --- |
| 選択例を Enter で切替。元の段落の「夜明け」をマウスでドラッグし、取寄 | 3文字だけ挿入。輸出は0件。名前と港を変えて再取得した後も「夜明け」 |
| 「青葉」を輸出して輸入。「北港」は取寄 | 輸出済みの同じ範囲を改めて取寄しようとすると輸入へ案内。保存直後は旧表示。「再取得」で「紅葉」「東港」、「開き直す」で次の変更も反映 |
| 段落を複製・変更後に再取得し、再選択をキャンセル、再度確定 | 輸出は元文書側、取寄は利用側で再選択。キャンセルで診断を維持 |
| 輸出名を「隊長」から「艦長」に変更。いったん解除して同じ「艦長」を新規作成 | 改名後は同じ ID を参照。再作成後は利用側で新しい ID を選び直すまで接続しない |
| 見出し、表全体、単セル、逆順の2点による矩形、スニペット、目次 | 表の選択で列見出しの有無を切替。2行2列の取寄と変更に追従。抜粋の省略と目次の初期折りたたみ、移動を確認 |
| 原稿メモ・通常セルに式や旧構文を記入。関数セルに変えて Esc、置換、取り消し、やり直し、通常に戻す | 文字のまま入力可能。Esc は無変更。1回の Undo でリンク・太字・星の画像が復元。通常に戻すと前後の空白を含む原文を保持 |
| 絶対・相対・名前でセル参照、行列の数と位置、四則・剰余、誤入力 | 相対参照の 24 × 2 は 48、`-7 % 3` は −1。ゼロ除算、末尾の余分な文字、範囲外、循環を拒否。24 を「24歳」に直すと下流の式を保持してその場にエラーを表示 |
| 本文のインライン関数に表を指定。次にセルを指定して確定し、入力の型を変更 | 前者は確定不可でブロックに変更すると挿入可能。後者は `selected()` が残り、表からセルに戻すと値を再表示 |
| 権限失効・参照循環の例、リセット | 失効中は元文書と参照結果の文字が画面から消える。別文書の目次は非表示になり、自文書の目次は引き続き使える。循環中は診断。解除で復帰し、リセットで履歴を消去 |

幅 320・375・640・851・1024・1070・1440 px でも「参照」「関数」とセルの式編集画面でページ全体の横あふれを検査した。狭幅はブラウザの表示領域を縮めた試験で、スマートフォン実機のタッチ選択や日本語入力は未検証。

**試作の限界**　架空のデータと決められた挿入位置を使う。式は入力例を中心とする小さな文法で、旧表の検索や任意の入れ子をすべて扱う評価器は未実装。範囲変更、権限、循環、入力の型変更は画面上で状況を再現している。実際の認可、版の取得、SSDF の永続化、Rust と WASM の照合は[本体側の検証](#文書参照実装後の再検証)で扱う。

例えば名前と港はそれぞれ独立した要素とし、「元文書を変更」で同じ要素を更新する。「夜明け」など固定部分は試作内で変更の経緯が分かるので、前の要素の長さが変わっても位置を移せる。実際の部分取寄では、[版と境界の照合](ssdf.md#本文を取寄するために必要な版の情報)ができない限り再選択とする。

## 統合後に通す試験の案

A は「人物設定」、B は「第一章」。既存の2文書に必要な変更だけを加える。通常の節リンク、C1・C2、D1〜D4、E1〜E4、F は実装済みの動作を保つための試験。C3・A3・A4 と E5 の直接入力は[次の実装単位](remaining.md#次の実装単位)の受入案。上の実行件数には加算しない。

| 対象 | 加える変更と確認方法 | 期待する結果 |
| --- | --- | --- |
| 通常の節リンク | 節を段落化し、同じ URL と未使用のキーを開く。Undo で戻す | [修正後の試験](../../implement/verification.md#anchor-navigation)で消失通知と復帰を確認。部分参照からは引き続き元の段落を開ける |
| C3　通常リンクの一括点検 | 同じ宛先のアンカー切れを2か所に置く。片方だけ修復し、別の対象の閲覧権を外す | 編集先を取り違えず、読める範囲の検出は1件に減る。読めない宛先は未確認 |
| A3　正規表現 | 旧パターンを集め、構文不一致、空文字、長い共通部分、処理上限を試す | 利用できる条件を明記し、対応範囲では Rust と WASM の結果と制限をそろえる |
| A4　行名を指定する列検索 | 旧例の行順を入れ替え、重複名、存在しない名前、先頭列での一致も試す | 先頭行見出しのまま通常は18。重複・消失は代替式へ進めない。補助列を作らず既存の集計結果も保つ |
| C1　利用箇所 | B に同じ輸出の輸入をもう1個置く。ほかに読めない文書にも1個置く。B の抜粋、目次、明示リンクも残す | 1文書・2か所で、2件の挿入位置を開ける。改名、複製、解除、削除、復元、同梱転送後の一覧と原文を照合する |
| C2　Book の検査 | 同名の輸出を作り直す。取寄範囲を分断する。読めない依存先と取得上限を加える | 読める範囲だけで輸出消失と対象消失を区別。後二者は未確認。[表の計算失敗](#表関数を使った参照の照合)を参照切れと区別し、修復後は再検査で消える |
| D1　矩形と行 | A の表の結合をまたいで一部を選び、外側と内側に列を追加。完全な行をスニペットにも指定 | 中途半端な結合は拡大を確認。外側への追加は追従、同じ被覆を確認できない変更は再選択。抜粋の行数・文字数を維持 |
| D2　実セル | 関数セルを B の文中に挿入し、A の行順、結合、参照先の画像権限を変更 | 元の表で評価した装飾・リンクだけを許可範囲内で表示。キーを失ったら隣の値に接続しない。式と参照が相互に依存する場合の循環も検査 |
| D3・D4　段落の一部 | 絵文字・ルビを含む範囲を輸入・取寄。別の位置に同じ語を追加し、選び直す | 輸入は修復した同じ ID を追う。取寄の照合値が一致しなければ前回の値を隠し再選択。取寄先の編集・解除で A の本文や輸出を変更しない |
| E1〜E4　本文の関数 | 通常の文章と専用の要素に同じ式を入力する。インラインで `list_of` を試し、ブロックで確定する | 通常文字は実行しない。箇条書きはインラインで確定できない。依存する `result` の型が後から合わなくなったら式を保持する |
| E5　式への直接入力 | 通常セルを用意せず、A の合計を B の式に渡す。A の値・型・閲覧権限を順に変更する | 数値72に1を足した結果は73。文字列「72」の扱いは[今後決める型規則](remaining.md#次の実装単位)に従い、単独・一括・展開検索でそろえる。権限を失ったら再取得時に前の値を見せない |
| F　[一括出力](#文書の一括出力の実装後) | B を含む複数の文書で同じ依存先を使う。原文と展開を比較し、生成後・受取前に権限を外す | 原文の追加取得は0件。展開では同じ版で読み、[処理全体の制限](runtime.md#一括出力の実装範囲)を超えたときや失効時に古い生成物を渡さない |

**各段階で再実行する試験**　[保存形式の互換性](ssdf.md#次の形式を読み書きする前の確認)、[編集時の競合](../../../web/tests/e2e/reference-conflict.spec.ts#L59)、[権限失効](../../../web/tests/e2e/document-references.spec.ts#L80)、[転送のプレビューと再取得](../../../web/tests/e2e/document-transfer.spec.ts#L403)、[検索と外部取得](../../../web/tests/e2e/external-api.spec.ts#L1053)を含める。新しい出力を追加する場合は、同じ原文に対する Rust と WASM の対象・位置・表示内容・診断を突き合わせる。

## 調査の分担と版

Orca Run `run_c0b3d92899c0` の各担当はローカルの専用子作業ツリーを使用した。A〜D は `6e05b35e3af79247eeaecec891c95d84185220ad` を基点に分担し、照合と共通仕様の調整後、E・F は `3fb9d0ed8d3b41556698994c5257da88f8cbcf9b` を基点とした。起動記録の指定と実効は全件ともエージェントが `codex`、モデルと推論強度が `null` で、個別の値は未確認。以下は統合前の返却コミットである。

| 担当 | 子作業ツリー | Task | Dispatch | 返却版 |
| --- | --- | --- | --- | --- |
| A　棚卸し | `v02-a-c0b3` | `task_be73b65e895b` | `ctx_4f2653db202b` | `6bf398c4d13ab0501c92b2a3b67e6ce9c7e35fb3` |
| B　関数 | `v02-b-c0b3` | `task_984f30e8a857` | `ctx_0fa875be747c` | `e3ba06397a13ca033daa560faf03109484ce261d` |
| C　参照 | `v02-c-c0b3` | `task_97a1dfe1f318` | `ctx_639df8f73136` | `355db9303b9bd0a7dc5e7f093387689d4897e2c1` |
| D　実行基盤 | `v02-d-c0b3` | `task_c7b2c2ce81eb` | `ctx_e079a9c6d75f` | `a0148d14012be995e37d15fca013d82f4a365a50` |
| E　SSDF | `v02-e-c0b3` | `task_d516fb6c7297` | `ctx_ff7e590bbb4f` | `4fb77f0dfbcb2bc499f35b66f8e129d78faa7bc9` |
| F　モック | `v02-f-c0b3` | `task_a2e82e329082` | `ctx_21c84860fce4` | `94b5e62e205bd357dc44c0c22b3be41ca51b3646` |

統合時に基点、単独ファイルの差分、根拠の範囲と相互参照を照合した。関数の原文と言語版、本文での配置、表の検索、矩形の取寄、版識別、API の明示解決の条件をそろえ、旧版からの移行例と追加の検証結果を反映した。
