# 何をどこまで確認したか

[調査の入口](README.md) ・ [分野別の差分](inventory.md) ・ [製品向けの受入例](functions.md#受入例の提案)

## 文書参照実装後の再検証

2026年12月21日、`1b261e9` で[参照・再利用・計算](inventory.md#参照再利用計算)の5項目を再判定した。11分野133項目のうち実装済み36、代替済み17、部分実装46、未実装30、移行対象外1、要確認3。[統合試験](../../implement/verification.md#document-references)と[負荷の計測](../../implement/reference-cost.md)を参照。以降の件数は各調査時点の値を残している。

## 関数セル実装後の再検証

2026年12月21日、作業ブランチの `848e87286fa1fc5140f3c7384cc675ce72888a04` で関数セルと関連機能を再確認した。[実装時の総合試験](../../implement/verification.md#function-cells)や下の初回調査と重なるため合算しない。[現行と残作業](remaining.md)を区別するために選んだ試験は **216件成功、失敗0件**。

| 対象 | 実行範囲 | 成功 |
| --- | --- | ---: |
| SSDF と転送形式 | `cargo test --offline --locked -p sousarc-ssdf -p sousarc-document-archive`。[式の検証・評価](../../../crates/ssdf/tests/functions.rs#L33)、[マージ](../../../crates/document-archive/src/merge/tests.rs#L536)など | 92 + 26 |
| 文書サービス | `cargo test --offline --locked -p sousarc-documents --lib` の末尾に `tests::portable` または [関数セル置換の試験名](../../../crates/documents/src/mutations/external_edit/tests.rs#L1368)を指定 | 9 + 1 |
| Web | `web/` で `node --test tests/function-cells.test.ts tests/function-clipboard.test.ts tests/editor-session.test.ts tests/ssdf-migration.test.ts` | 77 |
| ブラウザ | 下の一時ビルドで [関数セル](../../../web/tests/e2e/function-cells.spec.ts#L76)と[クリップボード](../../../web/tests/e2e/function-clipboard.spec.ts#L30)。Fjall 構成。Firefox・WebKit はキーボードでの確定・再編集も確認 | 11 |

```sh
d="$(mktemp -d)"
cargo xtask dev-build --dest "$d/dev"
SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- --project=fjall \
  --workers=2 --output="$d/e2e-out" --reporter=line function-cells.spec.ts function-clipboard.spec.ts
```

### 現行の保存・評価の境界

以下は別枠。後述の[往復試験の手順](#再現方法)を現行ソースに対して実行し、[既存の試験](../../../web/tests/editor-wire.ts#L31)で関数セル入りの本文も保存要求のバイト列が一致した。同じ生成物で `validate_draft_body`、`encode_write`、`evaluate_functions`、`decode` を呼び、設計例と照合した。

| 入力 | 確認した結果 |
| --- | --- |
| [標準の2表](../../../crates/ssdf/tests/fixtures/functions.json#L1)を `document` として復号 | Rust が生成した `functions-results.json` と WASM が全5セルで一致。数値48と51、リンク・ルビ・画像の列、文字列「北港 帆船 白」、範囲外の診断 |
| 「航海」の `nested0000A` で式をプレビュー | 行・列の数は1と5、現在位置は0と3。別表の「年齢」は24、2列目の数値は48。行見出し「朝」と列見出し「港」を取得。`-7 % 3` は −1 |
| 2引数の `table`、`lookup_row`、`lookup_column`、`if_missing`、`selected()`、`export()`、`reference()`、`{{index}}` | 言語1の式として受理されず、プレビューで診断。通常文字の `{{…}}` は実行対象外 |
| 先頭行見出しの表で行名「24」を指定。ほかに画像の数値化、自己参照、ゼロ剰余、範囲外を試す | 各式の構文は有効で、下書き検証・更新要求の符号化が通る。実際の評価では個別にエラー。新規入力の[確定を止める処理](../../../web/src/editor/FormulaDialog.tsx#L134)と、壊れた既存式を残す保存時の検証を混同しない |
| [元文書の提案例](ssdf.md#保存例の提案)の文書版を10にし、試験用の複製から `metadata.exports` だけを外す | 結合セルで太字・リンク付きの 24 と星の画像を返す。エディタ往復と更新要求のバイト比較に成功。v9 の関数セル、言語2の式、`children: []` の併記は拒否 |
| 文書版を10にして輸出定義を残す。利用側の8ブロックも1つずつ個別に検査 | 輸出定義は `exports`、各要素は `inline_reference`・`block_reference`・`inline_function`・`block_function` で拒否。下書き検証と更新要求生成の両方を確認 |
| `merged-body.msgpack` の v9 と、版の値だけを10にした同じ結合表、関数セルを含む `functions-body.msgpack` を閲覧用に復号 | 前2例では実セルのキーが省かれ、最後の例は通常セルのキーも保持。[キー保持の条件](../../../crates/ssdf/src/document.rs#L941)は「参照される文書」全般には適用できない |
| [標準の2表](../../../crates/ssdf/tests/fixtures/functions.json#L1)の中身を変えずに文書版だけ10から11へ変更 | 現行の下書き検証と更新要求の生成は `unsupported SSDF version 11` で拒否。Web の `bodyToDoc` と `currentBody` も拒否。判定関数を単独で呼ぶと `containsFormulas` は偽、`needsSsdfV9Upgrade` は真。未対応版を実際に変換した結果ではない |

試験用の削除・版変更は判定箇所を切り分けるためだけに行った。既存データの移行手順には使わない。別文書の認可・展開、本文関数、次の保存形式は未実装。今回、利用者データ・稼働中のサービスは使っていない。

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
| 実セルを空にして仮の `formula` 属性を追加。または `metadata.exports` を追加 | どちらも下書き検証と更新要求の符号化で `unknown field` | [本文・メタデータの型](../../../crates/ssdf/src/document.rs#L39)と[セルの型](../../../crates/ssdf/src/document.rs#L533)を変更し、言語版と排他を検証する |
| インライン側に `inline_function`、ブロック側に `function_block` を個別に挿入 | どちらも両経路で `unknown variant` | [行内](../../../crates/ssdf/src/document.rs#L396)と[ブロック](../../../crates/ssdf/src/document.rs#L285)に受け口が要る |
| 比較用に上の仮のセル属性を検証に通さずエディタへ直渡し | [読込](../../../web/src/editor/adapter.ts#L68)と[書戻し](../../../web/src/editor/adapter.ts#L180)の往復で仮の属性が消失。`cellHasContent` は偽 | 通常の利用経路では入力時に拒否される。拡張時は[空判定](../../../web/src/editor/tableCellContent.ts#L11)と[結合確認](../../../web/src/editor/tableCommands.ts#L104)も合わせて更新する |
| 同じ結合表を `editSnapshot` と閲覧用 `document` で復号 | 節アンカー・表キーは一致。実セルと内部テキストのキーは閲覧用から消える | [閲覧用変換](../../../crates/ssdf/src/document.rs#L942)の[保持対象](../../../crates/ssdf/src/document.rs#L1049)に注意。許可された本文をまず共有 Rust で解決し、その後に表示用に変換する |
| 先頭列見出しの結合表で、表全体の (0, 2) と (1, 1) を引く | どちらも同じ `Merged body` の実セルを指した | 提案のデータ (0, 1) から見出し列の1列分だけずらし、[実セルを引く](../../../web/src/reader/tableGrid.ts#L127)。配列の添字ではダミーを読む恐れがある |

### 再現方法

1. v0.3 の [既存試験データの生成](../../../crates/ssdf/tests/contract.rs#L1250)に空の作業ディレクトリを指定し、次のコマンドを実行する。Web の依存導入済みで、Node.js が TypeScript を直接読める環境を使った。
2. [既存の往復試験](../../../web/tests/editor-wire.ts#L10)と同じく `bindings/sousarc_ssdf.js` を読み、`fixtures/writes/merged-update.json` の表の最初の行の2番目の実セルを使う。装飾・コードは `update.json` を使う。
3. 正常例は [validate_draft_body](../../../crates/ssdf/src/wasm.rs#L153) → [bodyToDoc](../../../web/src/editor/adapter.ts#L82) → `doc.check()` → [docToBody](../../../web/src/editor/adapter.ts#L200) の前後の値と、[encode_write](../../../crates/ssdf/src/wasm.rs#L179) に同じ要求ID・版を渡した結果を比較する。仮の変更は元の試料を複製して1種類ずつ加え、下書き・書き込みの両関数で例外を確認する。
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

一時ディレクトリを使い、[日本語入力、表、リンクの編集と閲覧](../../../web/tests/e2e/editor.spec.ts#L908)の途中で、当時は関数タブに「登録された関数はありません」と出る（`6e05b35` の `web/tests/e2e/editor.spec.ts` 956行目。[現在はセル選択の案内](../../../web/tests/e2e/editor.spec.ts#L956)）ことも確認した。残り3件は [Book を別の WorkShop で編集して競合を解決](../../../web/tests/e2e/document-transfer.spec.ts#L159)、[旧 ZIP と取り消したプランを拒否](../../../web/tests/e2e/document-transfer.spec.ts#L273)、[別所有者へ画像・表・折りたたみのある Page を転送](../../../web/tests/e2e/document-transfer.spec.ts#L300)する試験。

```sh
d="$(mktemp -d)"
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=6 npm_config_offline=true cargo xtask dev-build --dest "$d/dev"
SOUSARC_ROOT_DIR="$d/dev" npm --prefix web run test:e2e -- --project=fjall \
  --output="$d/e2e-results" --reporter=line editor.spec.ts document-transfer.spec.ts \
  -g '1024×640 と狭幅|旧ZIPを拒否|別環境の別所有者|Bookを別WorkShop'
```

v0.2 の大規模マージのメモリ計測と v0.3 の実辞書2種を必要とする試験は対象外。通知の[再開試験で起動する補助プロセス](../../../crates/documents/src/hooks/tests/process.rs#L36)は独立に数えていない。両製品の全機能や匿名公開の実機試験、利用者データの変換試験は行っていない。

## SSDF 案の例を照合した結果

[元文書と利用側](ssdf.md#保存例の提案)と[部分取寄](ssdf.md#輸出と対象の位置)の初回版（`e774e25`、文書版は当時仮置きの10）の JSON 3例を読み、輸出 ID と利用側の対応、実セル指定、矩形の並び、関数の入力を照合した。「集合👩🏽‍🚀は」の書記素範囲 `[2, 4)` は「👩🏽‍🚀は」になり、利用側の保存例に「青葉」はない。

- **拒否の確認**　2文書をそのまま、次に `schema_version` だけを9に替えて、当時の v9 用 WASM の下書き検証と保存要求の符号化に渡した。元文書は `exports`、利用側は `inline_reference` で毎回拒否された。版番号だけ変えて新しい型を受け入れることはできない。
- **比較用の対照**　新設の輸出定義を外し、行内の新型は記号1文字、ブロックの新型は区切り線、式のセルは同じキー・結合幅の通常空セルにした v9 を一時作成した。両文書とも実際の下書き検証、エディタの往復と保存要求のバイト比較に成功した。表は見出し込み2行4列で、最終列のダミーから同じ結合元を取得できた。これらの置換は試験専用であり、移行時に情報を削る手順として使わない。
- **未実施**　提案の新型を読み書きする製品、権限の異なる利用者間の実データ連携、依存先の変更に追従する実サービスはまだない。以下の試験を実装時の受入条件とする。

## モックの操作確認

[操作手順](README.md#モックを試す)に沿い、[mock.html](mock.html) を `file://` から直接開いた。Playwright の Chromium、Firefox、WebKit をオフライン設定にし、各ブラウザの 1366 × 930 と 390 × 820 で次の動作を確認した。ブラウザからの HTTP・HTTPS リクエスト、ページ例外、コンソールエラーはいずれも0件。上の既存テストの件数には含めない。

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

**試作の限界**　架空のデータと決められた挿入位置を使う。式は入力例を中心とする小さな文法で、旧表の検索や任意の入れ子をすべて扱う評価器は未実装。範囲変更、権限、循環、入力の型変更は画面上で状況を再現している。実際の認可、参照先の版の取得、SSDF の永続化や復元、Rust と WASM の評価結果の同一性は今後の試験項目。

例えば名前と港はそれぞれ独立した要素とし、「元文書を変更」で同じ要素を更新する。「夜明け」など固定部分は試作内で変更の経緯が分かるので、前の要素の長さが変わっても位置を移せる。実際の部分取寄では、[版と境界の照合](ssdf.md#本文を取寄するために必要な版の情報)ができない限り再選択とする。

## 統合後に通す試験の案

単一文書の式と v9・v10 の保存は[再検証済み](#関数セル実装後の再検証)。以下は文書参照の実装前にまとめた確認項目。今回確認した範囲は[文書参照の統合試験](../../implement/verification.md#document-references)に記録した。

[SSDF 保存例](ssdf.md#保存例の提案)の「人物設定」を A、「第一章」を B とする。B の表示結果と元文書の保存データを別々に比較する。数値・インラインの並び・診断の位置・依存集合は Rust ネイティブとブラウザ WASM で同じ試料を使う。

| 境界 | 操作・異常条件 | 期待する結果 |
| --- | --- | --- |
| 配布・復旧 | v9 下書きを開き、式を確定、再起動後に復旧。旧クライアントでも開く | 対応する版だけが保存可能。式、内容、スパン、要求IDの整合を守り、未対応側で破壊的に再保存しない |
| 関数と再評価 | A の 24 と画像を読み、画像だけを除いた後に数値化。続いて「24歳」に変更 | 初めは `.inner()` の装飾・リンク・画像を保持し、画像を含む `.number()` を拒否。削除後は 24、文字追加後は原文付き診断 |
| 参照の連鎖 | B に A の同じ範囲を2回輸入し、別の位置で B → A → B と循環させる | 前者は正常に2箇所を描画。後者の循環だけを止め、重複取得を抑える。元のキーが利用側で重複しない |
| 変更と競合 | 版1の応答を遅らせて版2を先に取得。輸出を改名、削除、同じ名前で作成 | 版2だけを採用。改名は同じ ID を追い、再作成には自動接続しない |
| 部分取寄 | 絵文字の前に文字を追加し、同じ語をもう一度挿入。続けて選択し直す | 境界不明なら旧結果を使わない。選択し直しても A の本文と輸出数は不変 |
| 検索と転送 | A だけにある固有語を B が輸入。B 単体、次に A と B を一緒に転送 | B の索引やファイルに固有語・画像本体を複製しない。同梱時だけ新しい対応を検査。単独で対応不明なら修復を求める |
| 権限・再取得 | A の文書権限と画像権限を別々に外し、利用者を切り替える | 読取不可の内容・画像 URL・ログ・過去の値・参照元件数が残らない。未確認と破損を区別 |
| 外部読取・一括出力 | B を原文、明示解決の順で取得し、出力の受取前に A への許可を取り消す | 原文時の追加取得は0件。解決時は依存先ごとに認可し、失効後の出力を渡さない |
| 制限と停止 | [実行基盤の上限案](runtime.md#解決の順序と上限案)の直前・一致・超過を比較 | 取得と再開を含む累計で判定。上限超過時は未完の値を返さず、同じ位置で停止する |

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
