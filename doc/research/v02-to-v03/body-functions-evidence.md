# 本文関数の調査記録

[設計案と実装順](body-functions.md) ・ [旧18構文の個別対応](functions.md#v02-の18種と移行先) ・ [前回の調査](verification.md#見出しリンク修正後の再調査)

2026年12月22日。v0.3 `7b902773cba2a9c85bd5339b6a6b39ce62e3be26` と v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` を比較した。**現行の文中参照は「何を見せるか」を解決できる。一方、表示した「24」から元の出力型を一意には復元できない。** そのため、名前付きの出力を再計算に使う場合は、表示前の値を扱う設計を提案する。

## 設計資料から読み取れる意図

[初期調査](../../implement/research.md#L3)で参照した SousARC の Book `sousarc-v3-concepts` を、今回も MCP で原文指定して確認した。下表は取得日の内容。旧構想、現行の挙動、今回の提案を区別する。

| ページ | 関連する記述と今回の解釈 |
| --- | --- |
| SSDF（`f309df31-efab-4578-a401-2e97976cc88e`）「テーブル」「特殊関数機能」「互換性」 | セルの座標・見出し・計算と、公開名による輸出、読者の権限に従う参照を別々に扱う。部分一致・前方一致・正規表現や Markdown 拡張も構想にある。現行の式で使える照合方法は完全一致と前方一致 |
| 文書要素案（`5ab9124b-12bd-4ab7-8046-eba422cfe5d7`） | 見出し・表のノードを内部キーで参照する構想。名前を読みやすくしつつ参照を維持する根拠になる |
| 基本的な方針（`88681c63-ba4b-4068-9be9-78eac082bc0e`） | v0.2 は機能比較の材料。編集と閲覧で同じ原文位置へ戻れることを判定項目に入れる |

上記の記述だけでは、領域名と出力名の区別、複数出力、構造化した値の受け渡し方法は決まらない。本文に書いた式らしい文字列は[現在の明示挿入方針](functions.md#評価と参照機能の境界)に合わせて通常文字として扱う。

<a id="legacy"></a>
## v0.2 の配置・名前・出力

旧版のパスは[比較元リポジトリ](README.md#版と出典)のルート基準。`D` は `crates/sousarc-document/src/document`、`Q` は `crates/sousarc-workspace-query/src` を表す。旧エディタの候補18種は `sousarc-static-doc/portal/markdown-editor/directive-registry.js:6–52` にあり、`D/expression.rs:45–101` の固定名16種に専用解析の `index` と `collapse-info` を加えた数。`e`、`r`、`s` は別名。

| 旧版での役割 | 旧名 | 本文関数への判断 |
| --- | --- | --- |
| 本文・セルで値を取得 | `tblref`、`tbllookup` | 明示した表から取り出す式を優先。外部表の直接指定は独立して判断 |
| 名前付きの値の定義・利用 | `export`、`reference` | 文書間の受け渡しは輸出・輸入。文書内の再計算は型付きの出力指定を追加する案 |
| 独立段落の生成 | `snippet`、`index` | 抜粋・目次は現行の「参照」。構造を返す式の配置の参考にする |
| 表のセル位置に依存 | `tblhead`、`tblrownumb`、`tblcolnumb`、`tblrefrow`、`tblrefcol`、`tblascolhead`、`tblasrowhead` | セル専用。本文に暗黙の「現在の表」を与えない |
| 構造の設定 | `tblinfo`、`collapse-info` | 表と折りたたみの編集機能。初期開閉や寸法は計算結果に混ぜない |
| パス・色 | `getuuid`、`colorstr`、`colorpal` | 対象選択や装飾を優先。パス解決・色見本や名前付き色の完全互換は別途必要 |

**名前の違い。** 旧版の名前付き表は文書内で一意な表を選び、重複なら失敗する（`Q/directives/table_query.rs:84–100`）。旧輸出では単一行の値に固定の名前を付ける。名前は NFC 正規化後64文字以内で、同名輸出が2件あれば両方に重複診断が出る。「か＋結合濁点＋く」と「がく」が一致しても原文の範囲は維持される（`D/name.rs:10–38,94–123`、`D/tests.rs:199–223`）。式の領域と複数出力を別名で管理する機能は、この名前解決にはない。

**評価位置。** 子文書のセルで `{{export:row|{{tblrownumb}}}}` を定義し、親の本文で参照すると子の行番号「0」を得る。定義側のセル位置を引き継ぐためで、親側の位置で計算し直すと壊れる（`Q/directives/expressions/table_context_tests.rs:131–156`、`Q/directives/evaluation/calls.rs:125–155`）。旧版で `Ber` の前方一致から右隣を読むと文字列「24」。[旧検索12例の照合](verification.md#旧表検索の照合)は同一文書の表に置き換えた比較で、別文書指定まで含めた一致率ではない。

**構造。** 旧表の値取得では強調やリンクの中身、画像の代替文を使う。置換済みの `**Beryl**` や `{{getuuid:.}}` は文字のまま（`Q/directives/evaluation/calls.rs:192–245`、`Q/directives/expressions/tests.rs:431–473`）。一方、独立段落の抜粋・目次には専用処理があり、行アンカーからの抜粋は c と d の2列を持つ表として保たれる（`D/parser/block.rs:130–160`、`Q/tests.rs:1560–1589`）。リスト内に入れた抜粋は配置エラー（`Q/directives/expressions/tests.rs:703–711`）。新版のブロック配置を通常ブロックの位置に合わせる案は、旧版より許容範囲が広い。

<a id="placement"></a>
## v0.3 で挿入と試算を比較した結果

[人物表と計算表](../../../crates/ssdf/tests/fixtures/table-functions.json#L9)の版をメモリ内だけで13に設定した。[利用側の試料](../../../crates/ssdf/tests/fixtures/linked-inputs.json#L8)には、同じ輸出を文中と通常セルで輸入し、別の関数セルで数値に変換して1を足す式がある。[既存の WASM 試験](../../../crates/ssdf/tests/wasm.cjs#L485)と同じ文書 ID で、各条件ごとに新規の `ReferenceSession` を使った。実際の文書保存やネットワーク取得は行っていない。

| 同じ輸出 ID が指す対象 | 文中参照 | ブロック参照 |
| --- | --- | --- |
| 計算表の合計セル `totalCell0A` | テキスト「72」 | `incompatible` |
| 人物表の Beryl の行 `Cell000015A` | `incompatible` | 1行の表 |
| 人物表 `people0000A` | `incompatible` | 見出しを含む4行の表 |
| ルート節 `AAAAAAAAAAE` | `incompatible` | 2表を含む節 |

`incompatible` は診断の表示を伴う。[文中の対象](../../../crates/ssdf/src/document/reference.rs#L261)はセルと文中範囲。[ブロック側](../../../crates/ssdf/src/document/resolution.rs#L470)はこれらを拒む。**現行の「表の行」はブロック**で、段落中の「この行」の文中範囲とは別。試料の表を輸入した後、利用側で `row_count(table("キー"))` を試算すると、生成された表示キーでも元の `people0000A` でも「参照先の表がありません」。自文書の `scores0000A` なら1だった。

| 同じ原文・試料で変えた条件 | 下書き検査・試算・更新要求の観測 |
| --- | --- |
| 合計式を新しい段落の文字にする | 原文のまま。計算結果は既存12セル分。段落・文字のキーで `preview_function` を呼ぶと `missing preview cell`、合計セルのキーなら言語2で72 |
| 試料に `inline_function`、`block_function`、`formula.name`、`function_cell.name`、輸出先 `kind: "result"` を1つずつ追加 | それぞれ `validate_draft_body` と `encode_write("update", …)` が未知の型・フィールドとして拒否 |
| 行数、年齢列の平均、全データの `counta`、名前が Ber で始まる人の年齢 | 3、24、8、24。最後の検索に一意性を要求すると複数一致のエラー |
| `table("people0000A")`、単独の `row`・`range`、`selected()`、`result(…)`、`list_of(…)`、`table_view(…)`、`concat(…)` | 関数セルの試算でもエラー。集計の引数として使う `row`・`range` は[専用構文](../../../crates/ssdf/src/document/formula/parser/tables.rs#L22) |
| Beryl の検索に未一致用の `row_index()` を添える | セルでは代替を通らず24。本文では試算値だけで配置の可否を判定すると、禁止したい座標依存を見落とす。引用符で囲った `"row_index()"` は言語1の文字列 |

<a id="typed"></a>
## 表示名と型の比較

合計セルの輸出の ID を維持したまま、式の原文を `cell_ref(table("people0000A"), 0, "年齢")` と次の取り出し方の組に変更した。左列の型は元文書の `evaluate_functions`、中央は利用側の `ReferenceSession`、右は `ReferenceSession.calculation` の結果。

| 定義元の式と出力 | 文中で受け取った列 | 通常セルで受けて `.number() + 1` |
| --- | --- | --- |
| `.number()` の数値 24 | `text` の「24」 | 25 |
| `.text()` の文字列「24」 | `text` の「24」 | 25 |
| `.inner()` のインライン列 | `strong` の中に `text` の「24」。表示キーは原文と異なる | 25 |
| 文字列リテラル `"24歳"` | `text` の「24歳」 | 数値に変換できない |
| `1 / 0` | `formula` の診断 | 0 で割れない |

この差は[現行の表示変換](../../../crates/ssdf/src/document/formula.rs#L94)と一致する。`.number()` で文字から数値を取り直せることと、元の数値型を受け渡すことには違いがある。出力型を保証したい `result` は[表示に変換する前の値](../../../crates/ssdf/src/document/formula.rs#L401)を使うのが適切。

次は式を合計に戻した状態での比較。輸出先は `report0000A` の `totalCell0A`、比較対象は最小値 `lowValue00A`。文書 UUID と利用側の輸出 ID は固定した。

| 元文書の変更 | 結果 |
| --- | --- |
| 輸出名だけを「合計年齢」に変更。続いて同名・別 ID の最小値も追加 | どちらも下書き検査・更新要求の生成に成功。元の輸入は72、加算後は73 |
| 別名で同じ ID の定義を追加 | 両検査で `duplicate SSDF export ID` |
| 定義を1件に戻し、同じ ID の対象を最小値へ変更 | 輸入18、加算後19。名前や式の一致は不要 |
| その定義を同名・新 ID で作り直す | 元の輸入は `missing_export`。自動的に接続しない |
| 合計を指す元の ID で Beryl の24を25に変更 | 輸入73、加算後74 |
| 年齢を24に戻して人物表の表示名だけを変更。その後「年齢」列を「歳」に変更し、最後に復元 | 表の改名では72を維持。列の改名で見出し不明となり、文中は `formula`。復元後は72 |

検査は[同一本文内の輸出 ID の重複](../../../crates/ssdf/src/document.rs#L776)を拒む。過去に削除された ID の再使用まで禁止できるかは、この比較では確認できない。

<a id="paths"></a>
## v0.3 で変更が波及する箇所

Graphify の `FormulaDialog`、`useFormulaResults`、`FormulaResult`、`applyFunction` などを手掛かりに原典と試験を照合した。ここでは原典で確認できた条件を記す。静的な関係から実行時の挙動は推測していない。

| 現行の制約と根拠 | 本文関数の追加で必要な確認 |
| --- | --- |
| [SSDF の上限](../../../crates/ssdf/src/lib.rs#L5)は13。[Block](../../../crates/ssdf/src/document.rs#L299)・[Inline](../../../crates/ssdf/src/document.rs#L420)の参照と[セルの式](../../../crates/ssdf/src/document/table.rs#L226)は別の型 | 新版だけで配置と原文キーを検証。旧版に新型を混ぜた場合、誤った親、重複キー、計算値の混入を拒否する |
| [式の保存と検査](../../../crates/ssdf/src/document/formula.rs#L45)は言語版と原文。[解析](../../../crates/ssdf/src/document/formula/parser.rs#L115)は最終の型を保存していない。上限は[4 KiB・256命令・構文深さ16](../../../crates/ssdf/src/document/formula/parser.rs#L8) | 最終型と全命令の配置条件を検査。型と式言語版を分ける。未実行の分岐を解析し、実行時の不要な依存は取得しない |
| [評価対象と試算](../../../crates/ssdf/src/document/formula.rs#L240)は表内の実セル。[参照を含む式の試算](../../../crates/ssdf/src/wasm/references.rs#L42)もキーと原文を組にする | 仮の表やセルを作らず、本文の位置・入力・出力を扱う。定義元で参照セルを評価して[深さの再利用と循環](../../../crates/ssdf/src/document/formula.rs#L700)を検査 |
| 段落と通常セルはともに [inline*](../../../web/src/editor/schema.ts#L55)。[式の確定](../../../web/src/editor/functionCells.ts#L12)と[プレビュー](../../../web/src/editor/FormulaDialog.tsx#L17)は対象セルを要求 | 段落だけに許す葉とブロックを明示。装飾・通常貼付から実行要素を作らない。選択中の変化、入力中の日本語、削除、Undo を試す |
| [編集位置の走査](../../../web/src/editor/adapter.ts#L142)はテキストブロックの手前で止まり、[計算開始判定](../../../web/src/functions/values.ts#L24)は表のみ。[閲覧](../../../web/src/reader/DocumentBlocks.tsx#L41)と[参照の表示結果](../../../web/src/references/types.ts#L60)に既存の描画経路がある | 表のない本文と閉じた折りたたみも列挙。表示を編集ツリーから分離し、未計算・空・失敗を区別する |
| [原文の対象](../../../crates/ssdf/src/document/target.rs#L100)の連続ブロックは親と順序が必須。[展開](../../../crates/ssdf/src/document/resolution/project.rs#L18)は表示キーと出所を分け、[表を走査](../../../crates/ssdf/src/document/resolution/project.rs#L283)する | 結果の識別を原文側に追加。出力の再配置で検索先・画像の権限・[循環の判定](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L426)を壊さない |
| [式の列挙](../../../crates/ssdf/src/document/external.rs#L525)は段落で打ち切り。[Book 検査](../../../crates/documents/src/api/reference_health/scan.rs#L209)・[修正先](../../../web/src/editor/editorAnchors.ts#L46)もセルが前提 | 出力単位での問題、閉じた領域内の問題、入力の輸入・取寄を列挙。検索と修復で利用側・定義側の原文に戻す |
| [MCP の取得条件](../../../crates/content/src/mcp/schema.rs#L61)、[REST・MCP の照合](../../../crates/content/src/external/tests/resolution.rs#L111)は原文が既定。展開は文書全体の Markdown・annotated。[読取後の版照合](../../../crates/content/src/external/resolution.rs#L72)がある | 追加取得0件の既定を維持。展開は認可された値だけを含め、失効した入力を捨てる。未公開の診断や生成キーを更新先にしない |
| [範囲の複製照合](../../../crates/ssdf/src/document.rs#L876)、[転送の検査](../../../crates/documents/src/mutations/portable/preview/ranges.rs#L57)は原文を使う | 依存入力と出力の識別子も列挙。文書全体と領域だけの複製で再採番の範囲を区別し、失効した範囲を復活させない |

## 他の文書・表計算ツールから得た判断材料

2026年12月22日に以下の一次資料を参照。右列は SousARC 向けの判断で、外部ツールの構文を取り込む提案ではない。

| 例 | 参考になる点 | 採用する考え方と境界 |
| --- | --- | --- |
| [Quarto の文中計算](https://quarto.org/docs/computations/inline-code.html)と[別文書からの埋め込み](https://quarto.org/docs/authoring/notebook-embed.html) | 文中式の通常出力は文字として扱え、別の文書にラベルを指定して計算結果を埋め込める | 計算場所と利用場所を分ける。元の名前が変わってもキーで同一性を保つ |
| [Org のコード配置](https://orgmode.org/manual/Structure-of-Code-Blocks.html)と[評価結果の型と形式](https://orgmode.org/manual/Results-of-Evaluation.html) | 名前を付けられるブロックと無名のインラインを区別し、結果に表・リスト・文字などの扱いを指定できる | 結果型と表示形式を分ける。SousARC は文中に置いた計算の再利用も考え、両配置で任意の名前を許す案 |
| [Excel の定義名と有効範囲](https://support.microsoft.com/en-us/excel/names-in-formulas) | 名前の一意性を範囲ごとに定め、管理画面で値、参照先、範囲を確認できる | 出力名は領域内で区別。候補で名前と現在値、型、定義位置を一緒に見せる |
| [Jupyter のノートブック形式](https://nbformat.readthedocs.io/en/latest/format_description.html) | 同じ表示データに複数の表現形式を対応させられる | 表現の違いと独立した複数出力を分ける。SousARC では動的な結果を原文へ永続化しない |

<a id="tests"></a>
## 試験と再確認の手順

| 対象 | 今回の結果 |
| --- | --- |
| v0.2 の固定版から作った一時コピー | 文書4件、式22件、目次・抜粋など8件、計34件成功 |
| v0.3 の既存 Rust 試験 | SSDF 201件、参照元・検査・展開検索・複製26件、外部展開8件、計235件成功 |
| v0.3 の Web 単体試験 | 式・参照関連9ファイル58件成功 |
| v0.3 の WASM と文書変換 | [WASM](../../../crates/ssdf/tests/wasm.cjs#L445)と[編集往復](../../../web/tests/editor-wire.ts)が成功。試料の生成と上表の追加観察は試験件数に含めていない |

v0.2 は上記 SHA の `git archive` から Cargo ワークスペースを一時ディレクトリに展開した。手元の未確定変更は含めていない。旧版ルートでの実行条件を示す。

```sh
cargo test --offline --locked --lib -p sousarc-document -- name::tests:: duplicate_exports_invalidate_every_definition rejects_inline_snippets_and_reference_fragments
cargo test --offline --locked --lib -p sousarc-workspace-query -- directives::expressions::
cargo test --offline --locked --lib -p sousarc-workspace-query -- tests::document_index:: resolves_bounded_snippets_and_references_inside_them builds_bounded_document_heading_table_and_row_snippets snippet_options_filter_sections_and_reject_incompatible_anchors resolves_exports_and_references_from_gfm_table_cells
```

v0.3 はリポジトリのルートで実施した。

```bash
cargo test --locked -p sousarc-ssdf --all-features
cargo test --locked -p sousarc-documents --lib -- api::reference_health:: api::reference_usages:: search_api::resolved:: book_copy_and_cut_on_fjall subtree_copy_verifies_ranges_before_changing_document_ids
cargo test --locked -p sousarc-content --bin sousarc-content-server -- external::tests::resolution::
(cd web && node --test --test-concurrency=3 tests/{editor-reference-v13,editor-references,formula-picker,function-cells,function-clipboard,linked-inputs,reference-inspection,reference-roundtrip,reference-view}.test.ts)
```

追加観察を再現する場合は、[xtask の手順](../../../crates/xtask/src/build.rs#L187)で `write_wasm_fixtures` の出力と Node.js 用バインディングを一時領域に用意する。今回は現在のワークツリーの `--release` ビルドを使った。

1. `writes/table-functions-update.json` の `body` を元に `schema_version` を13へ変更。輸出定義の `target` を `cell`、表キー `report0000A`、セルキー `totalCell0A` に変更する。試料の段落・セルにある2つの輸入は同じ ID を指す。
2. [既存の呼出例](../../../crates/ssdf/tests/wasm.cjs#L485)に従い、`step([])` で必要な文書を確認し、`step([source])` で元文書を渡す。配置の比較では文中参照と同じ `ref` を持つ別キーのブロック参照を利用側へ追加し、両方を同時に解決する。
3. 対象・名前・式を各表の条件に替えて、検査、更新要求の生成、元の評価値、利用側の表示と加算を別々に確認する。エラー文字列は表示として記録し、数値や空欄には数えない。

**未確認。** 実際の利用文書での頻度、ブラウザー E2E、配備環境、提案した新形式の受理・性能・操作性は未検証。今回の成功件数は既存機能のもの。提案した機能・保存型の実装や、試験コードの追加は行っていない。

## 分担と受け入れ

Orca Run `run_8c234890b00d`。全担当が冒頭の v0.3 基点からローカルの独立した子 Worktree で読み取り専用の調査を行った。指定・実効エージェントはともに `codex`。モデルと推論強度は指定なしで、起動結果の実効値も未報告。成果は各 Dispatch の完了報告で、子の変更コミットはない。

| 調査と Worktree | Task ／ Dispatch | 親で受け入れた根拠 |
| --- | --- | --- |
| 旧版の原典 `body-legacy-8c23` | `task_1ea206f38a96` ／ `ctx_6196cb24a72a` | 旧候補・名前の正規化・定義元での評価を照合。旧同名定義の扱いを明確にした |
| 現行の実装 `body-current-8c23` | `task_c41c69a32497` ／ `ctx_e531ab49aa8c` | セル専用の起点と文書版の分岐を確認。段落キーでの試算失敗を再現 |
| 名前と構造 `body-outputs-8c23` | `task_bcdce456fbbf` ／ `ctx_167e178189cb` | 改名・対象変更・同名再作成と型の変化を比較。複製・転送と表示キーの制約を照合 |

親が設計資料と外部の一次資料の確認、上記試験・追加観察、要件の切り分けと[実装計画](body-functions.md#plan)を担当した。
