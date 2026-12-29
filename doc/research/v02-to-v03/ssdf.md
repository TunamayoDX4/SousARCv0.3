# 関数と参照を SSDF に保存する

**決定**　関数セルと[本文関数](../../implement/body-functions.md)には式を、輸入・取寄には対象の指定を保存する。閲覧者ごとに変わる展開結果は保存しない。例えば「隊長は青葉です」という段落を含む節を輸入した場合、利用側には文書 UUID と輸出 ID が残る。元文書を読めない人には挿入位置に「参照先を利用できません」と表示する。

**2026年12月22日**　[v15 の保存契約](v15.md) ・ [SSDF v14 の保存例](../../implement/body-functions.md#共通の契約) ・ [原稿と保存要求の照合](verification.md#今回実行した試験) ・ [v14 の本文関数を旧版から輸入する場合](#保存する版と参照先の版)

[関数セル](../../implement/function-cells.md#保存復元)は v10、[ブロック参照](../../implement/document-references.md#ssdf)は v11、[検索と集計](../../implement/table-functions.md)は v12、[部分参照](../../implement/reference-v13.md#保存)は v13、[本文関数と出力単位の輸出](../../implement/body-functions.md#別文書に1件だけ渡す)は v14、[正規表現、行名指定、式への外部入力](v15.md)は v15 から。

<a id="v9-から-v12-までの読み書き"></a>
<a id="v9-から-v13-までの読み書き"></a>
<a id="v9-から-v14-までの読み書き"></a>
## v9 から v15 までの読み書き

[本文検証](../../../crates/ssdf/src/document.rs#L825)は v9〜[v15](../../../crates/ssdf/src/lib.rs#L5) に対応する。読み取っただけでは保存形式を変えない。本文を書き込むときに[少なくとも v10 にする](../../../crates/ssdf/src/document.rs#L974)。新しい形を推測して既存の文字列を変換する処理はない。

| 入力 | 読める内容 | 保存・表示で守ること |
| --- | --- | --- |
| v9 | 通常の表、インライン列、画像、明示リンクなど | [関数セルを禁止](../../../crates/ssdf/src/document/table.rs#L226)。旧試作の表と正常な v9 を区別。タイトル変更だけで本文を作り直さない |
| v10 | 上記に加え `function_cell`。式は `language_version: 1` | データ部分の実セルだけ。輸出・参照がなければ通常の本文保存は v10。明示的な `exports: []` も v11 の欄 |
| v11 | 上記に加え `metadata.exports` と `block_reference`。式言語は1のまま | [エディタ](../../../web/src/editor/adapter.ts#L291)はブロック全体の輸出・参照に最低 v11 を要求する。最後の1件を消して再保存しても降版しない。編集中の Undo で初回利用前に戻す場合とは区別する |
| v12 | `function_cell.formula.language_version` に 2 を追加。言語1も併用できる | [保存と再読込](../../../crates/ssdf/tests/table_functions.rs#L12)で言語版を維持する。新しい命令を言語1に書いた場合と、言語2を v11 以下に入れた場合は拒否 |
| v13 | `row`・`rect`・`cell`・`range` の輸出と取寄、行スニペット、`inline_reference` | [必要な版の判定](../../../web/src/editor/adapter.ts#L118)は自文書の保存内容による。参照は文中とブロックの[合計512個](../../../crates/ssdf/src/document/v13_tests.rs#L64)、輸出は256件まで |
| v14 | `inline_function`・`block_function`、出力単位の輸出、式言語3の `result`・`list_of` | [式言語1・2](../../../crates/ssdf/src/document/formula.rs#L76)も併用できる。出力型と配置を検査し、領域・出力のキー、名前、型、式を保持。計算結果は書き込まない |
| v15 | `language_version: 4` の `regex`、`row_name`、`selected()` | `formula.input` に輸入・取寄を1件指定できる。式の外部入力も1文書512件の参照上限に含める。既存の式は共存できる |

- [Body と Metadata](../../../crates/ssdf/src/document.rs#L48) は `schema_version`、H1 の `doc-root` と任意の `metadata`。本文は[名前付き MessagePack を圧縮](../../../crates/ssdf/src/storage.rs#L14)して保存する。[明示リンク](../../../crates/model/src/external.rs#L104)と輸出は[別々に継承・解除](../../../crates/documents/src/mutations.rs#L441)する。片方を省略しても、もう片方の空配列で消えない。
- [要素のキー](../../../crates/ssdf/src/document.rs#L109)は8バイトをパディングなしの Base64URL で表す11文字。文書内で一意。節は `anchor`、表は `header.metadata.key`、段落・インライン・行・実セルは `key`。見出し文字列・表題・明示改行・結合の `dummy` に独立したキーはない。[画像素材の UUIDv7](../../../crates/ssdf/src/document/image.rs#L16)と配置のキーも分ける。
- [表の設定](../../../crates/ssdf/src/document/table.rs#L70)は見出しなし・先頭行・先頭列のいずれか。[格子検証](../../../crates/ssdf/src/document/table.rs#L193)は幅の不一致、被覆の抜け・重複、見出し境界越えを拒む。[実セルとダミー](../../../crates/ssdf/src/document.rs#L568)の扱いは v13 でも維持する。
- [輸出の検査](../../../crates/ssdf/src/document.rs#L776)は ID の重複や形式違反を常に拒否する。編集途中に範囲が消えた状態は下書きとして残せる。[原文への保存](../../../crates/ssdf/src/document.rs#L869)には範囲の修復か解除が必要。[利用側の検証](../../../crates/ssdf/src/document/reference.rs#L309)は他文書を読まず、正しい形の指定なら参照先の変更後も原文を保持する。

v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` では `export` と `reference` を式として認識し、`{{e:pipes|A|B}}` の参照結果は `A|B` になる（`crates/sousarc-document/src/document/expression.rs:81-86`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:431-473`）。移行時は旧構文を文字として保つ。対応付けを利用者が確認してから輸出と輸入を作る。旧関数を再導入せず、Markdown の二重波括弧、通常セルや本文に書いた式を実行しない。

<a id="保存例の提案"></a>
## 表関数と表構造

[保存例](../../../crates/ssdf/tests/fixtures/table-functions.json)の人物表と集計表は別の表キーを持つ。集計表の式は `table("people0000A")` からデータを読み、人物表の変更を保存前から反映する。従来の実セル、結合、見出しの情報で次の処理を表現できる。

| 表が持つ情報 | 検索・集計での使い方 | 注意点 |
| --- | --- | --- |
| 表・実セルのキー | [同じ文書内で表を選択](../../../crates/ssdf/src/document/formula/grid.rs#L43)し、計算済みの実セルを再利用 | 複製先や別文書では同じキーがあり得る。再利用する単位は1文書の1回の計算 |
| 先頭行または先頭列の見出し | [見出し名の索引](../../../crates/ssdf/src/document/formula/grid.rs#L246)を必要時に作り、データ座標に変換 | 2方向を同時には指定できない。空・重複・結合は番号で指定。旧 `tblasrowhead` は先頭データ列の一意検索で扱える。[行名を使う列検索](functions.md#旧版の列検索で行名を使う場合)は別途判定 |
| `dummy.count` と実セルの `rowspan`・`colspan` | [疎な格子](../../../crates/ssdf/src/document/formula/grid.rs#L80)で被覆をたどる。検索は行・列の位置ごと、集計は範囲と交差する実セルごとに判定 | 左上が矩形の外にあっても1回だけ集計。結合された検索候補が2行を覆えば2件の一致 |
| 式の原文と版 | 端点の番号は固定し、見出し名・行列全体・現在位置からの差は毎回解決する。[挿入後の動作](../../../web/tests/e2e/table-functions.spec.ts#L224) | `range` は式内の引数。参照の `range` は文中の範囲。表の矩形を輸出する指定は `rect` |

[保存検証](../../../crates/ssdf/src/document/formula.rs#L76)は式の宣言と言語の構文を照合する。式言語2には v12 以上、式言語3には v14 以上、式言語4には v15 を要求する。格子、照合用の文字列、[検索と集計の索引](../../implement/table-function-cost.md)は未保存の変更も含んだ本文から作る。保持する情報を原文に限ることで、永続索引の再構築・同期と転送先での無効化を省ける。

別文書から輸入した表の式は[元の文書全体で評価](../../../crates/ssdf/src/document/resolution/tests.rs#L236)する。通常セルの `inline_reference` を経由すれば、[利用側の式から外部の値を読める](verification.md#別文書の値を検索条件にする)。別文書の表そのものを式に渡す場合は別の拡張が要る。閲覧可能な文書の UUID と輸出 ID から[対象を解決](../../../crates/ssdf/src/document.rs#L1012)し、明示的な表の輸出に限って元文書の格子を使えることを[接続試験](../../../crates/ssdf/src/document/formula/exported_table_tests.rs#L13)で確認した。直接指定の構文を採用するときは、既存の認可・版照合・文書間循環・処理上限へ組み込む。

### 保存する版と参照先の版

[必要な言語の判定](../../../crates/ssdf/src/document/formula/parser.rs#L111)は命令列を調べる。`result` と `list_of` は言語3、表検索や集計は言語2以上を使う。`"lookup_row("` という文字列があっても2には上がらない。保存済みの宣言は必要な版以上であることを確認する。本文の版は自文書の保存内容と既存の版で決まり、取り込む表の式に合わせて利用文書を書き換えない。

| 場面 | 現行の処理と再確認する条件 |
| --- | --- |
| v10・v11 の下書きで初めて表関数を使う | [プレビュー](../../../crates/ssdf/tests/wasm.cjs#L460)は本文を維持。[確定](../../../web/src/editor/functionCells.ts#L24)時に式と本文版を一緒に変更する。保存済みの v12 は最後の言語2の式を外しても維持する。[外部の部分更新](../../../crates/documents/src/mutations/external_edit/tests.rs#L1573)も同じ |
| 初回の v12 保存中に取り消し、再起動する | [保留記録](../../../web/src/editor/session.ts#L147)で再送対象と取り消し時の本文版を区別する。受理時は v12 を維持し、拒否時は元の版へ戻す。[版だけの変更](../../../web/tests/editor-session.test.ts#L1752)も復元する |
| 旧アプリの仮の v12 と最新版が競合する | [本文の上書き判定](../../../web/src/editor/session.ts#L767)では、編集開始時が v12 より前、手元に言語2の式がなく、最新版にある場合も保護する。すでに v12 で編集を始めた場合の[意図した削除](../../../web/tests/editor-session.test.ts#L1741)を一律に止めない |
| v11 の利用文書が v12 の結果表を輸入する | [元文書にだけある入力表を使って計算](../../../crates/ssdf/src/document/resolution/tests.rs#L236)。元を編集して再取得しても[利用側は v11 のまま](verification.md#表関数を使った参照の照合)。複製後は[転送先の文書を使う](../../../web/tests/e2e/document-transfer.spec.ts#L378) |
| v11 の利用文書が、表の行を輸出した v13 の元文書を参照する | `block_reference` の `import` は文書 UUID と輸出 ID を保存する。引用する行のキー列は元文書だけにあり、利用側は v11 のままでよい |
| v11 の段落から取寄した文字を利用側へ差し込む | 元文書は v11 のまま。利用側は `inline_reference` と範囲を保存するため v13。[両方向を WASM で確認](verification.md#文書版と範囲の照合) |
| v14 の本文関数の出力を別文書で輸入する | 数値・文字列・インライン列を文中に入れるときは v13 以上、箇条書きをブロックに入れるときは v11 以上。[輸入側が v13 のまま両方を表示する例](../../../web/tests/e2e/body-functions.spec.ts#L239)。利用側にも本文関数を置くと v14 |

## v11 で往復できる2文書

### 元文書「人物設定」

文書 UUID は `01900123-4567-7000-8000-000000000001`。ルビ付きの隊長名を含む**段落全体**と、次の段落から区切り線までを別々に輸出する。表は未輸出。見出しが1行あり、最後の2列を結合した関数セルが、同じ行の「24」と画像を装飾ごと読む。架空の画像 ID を使っているので、実際の保存先では別途素材が必要になる。

```json
{
  "schema_version": 11,
  "metadata": {
    "exports": [
      {"id":"01900123-4567-7000-8000-000000000011","name":"隊長の紹介",
       "target":{"kind":"blocks","parent":"QQAAAAAAAAE","keys":["QQAAAAAAAAI"]}},
      {"id":"01900123-4567-7000-8000-000000000012","name":"注意",
       "target":{"kind":"blocks","parent":"QQAAAAAAAAE","keys":["QQAAAAAAAAc","QQAAAAAAAAk"]}}
    ]
  },
  "doc-root": {
    "type":"section","anchor":"QQAAAAAAAAE","heading":{"level":1,"title":"人物設定"},
    "children":[
      {"type":"paragraph","key":"QQAAAAAAAAI","children":[
        {"type":"text","key":"QQAAAAAAAAM","text":"集合👩🏽‍🚀は"},
        {"type":"ruby","key":"QQAAAAAAAAQ","reading":"あおば","children":[{"type":"text","key":"QQAAAAAAAAU","text":"青葉"}]},
        {"type":"text","key":"QQAAAAAAAAY","text":"へ"}
      ]},
      {"type":"paragraph","key":"QQAAAAAAAAc","children":[{"type":"text","key":"QQAAAAAAAAg","text":"出発は正午"}]},
      {"type":"horizontal_rule","key":"QQAAAAAAAAk"},
      {"type":"table","header":{"metadata":{"key":"QQAAAAAAAAo","id":"crew","display_name":"隊員"},"settings":{"header_position":"first_row"}},
       "body":{"rows":[
         {"type":"table_row","key":"QQAAAAAAAAs","cols":[
           {"type":"table_cell","key":"QQAAAAAAAAw","children":[{"type":"text","key":"QQAAAAAAAA0","text":"名前"}]},
           {"type":"table_cell","key":"QQAAAAAAAA4","children":[{"type":"text","key":"QQAAAAAAAA8","text":"年齢"}]},
           {"type":"table_cell","key":"QQAAAAAAABA","colspan":2,"children":[{"type":"text","key":"QQAAAAAAABE","text":"再掲"}]},
           {"type":"dummy","count":1}
         ]},
         {"type":"table_row","key":"QQAAAAAAABI","cols":[
           {"type":"table_cell","key":"QQAAAAAAABM","children":[{"type":"text","key":"QQAAAAAAABQ","text":"Beryl"}]},
           {"type":"table_cell","key":"QQAAAAAAABU","children":[
             {"type":"strong","key":"QQAAAAAAABY","children":[{"type":"link","key":"QQAAAAAAABc","href":"https://example.org/crew","children":[{"type":"text","key":"QQAAAAAAABg","text":"24"}]}]},
             {"type":"inline_image","key":"QQAAAAAAABk","image_key":"01900123-4567-7000-8000-000000000020","viewer_enabled":true,"alt":"星","element_description":""}
           ]},
           {"type":"function_cell","key":"QQAAAAAAABo","colspan":2,"formula":{"language_version":1,"source":"cell_ref(self, 0, 1).inner()"}},
           {"type":"dummy","count":1}
         ]}
       ]}}
    ]
  }
}
```

### 利用側「第一章」

文書 UUID は `01900123-4567-7000-8000-000000000002`。「隊長の紹介」と「注意」を輸入し、表全体を取寄する。最後の2件は、見出しに「人物」を含む節のスニペットと自文書の目次。表への明示リンクは作者が別に登録したもの。文書 UUID はどちらも本文の外で割り当てる。

```json
{
  "schema_version": 11,
  "metadata":{"links":[{"href":"sarcdoc:01900123-4567-7000-8000-000000000001#QQAAAAAAAAo","label":"資料へ"}]},
  "doc-root":{
    "type":"section","anchor":"QgAAAAAAAAE","heading":{"level":1,"title":"第一章"},
    "children":[
      {"type":"block_reference","key":"QgAAAAAAAAQ","ref":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000011"}},
      {"type":"block_reference","key":"QgAAAAAAAAY","ref":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000012"}},
      {"type":"block_reference","key":"QgAAAAAAAAk","ref":{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001","target":{"kind":"table","key":"QQAAAAAAAAo"}}},
      {"type":"block_reference","key":"QgAAAAAAAAo","ref":{"kind":"snippet","document":"01900123-4567-7000-8000-000000000001","mode":"sections","query":"人物"}},
      {"type":"block_reference","key":"QgAAAAAAAAs","ref":{"kind":"index","open":2}}
    ]
  }
}
```

[Rust・WASM での照合](verification.md#文書参照実装後の再検証)では、原文に5個の指定を保存する場合と、表示のために解決した場合を比べた。[文中に取寄する例](#本文を取寄するために必要な版の情報)では利用側の複製にだけ新しい要素を加える。

<a id="新しい型と検証の提案"></a>
<a id="現行の型と本文関数の提案"></a>
<a id="現行の型と外部入力の提案"></a>
## 現行の型と外部入力

### セルと本文

| 保存する型 | 許す内容と位置 |
| --- | --- |
| `table_cell`（実装済み） | 内容は `children` のみ。v13 は直下に文中参照を挿入できる。 |
| `function_cell`（実装済み） | データ部分の実セル。必須の `key` と `formula`、任意の `rowspan`・`colspan` のみを `type` に加える。`children: []` でも併記を拒む。 |
| `dummy`（実装済み） | `type` と正整数の `count` だけ。式もキーも持たず、照合は左上の実セルに戻る。 |
| `inline_function`・`block_function`（v14） | [領域](../../implement/body-functions.md#共通の契約)は `key`、任意の `name`、`outputs` を持つ。出力ごとに原文キー、名前、宣言型、式を保存。段落直下で1件、ブロックでは1〜32件。箇条書きはブロックのみ。 |
| `block_reference`（実装済み） | 本文の葉。`key` と `ref` を持ち、式・子・取得結果を持たない。`ref.kind` は `import`、`retrieve`、`snippet`、`index`。 |
| `inline_reference`（v13） | 段落・通常セル直下。`import`・`retrieve` で `cell`・`range` を表示。v14 の輸出のうち数値・文字列・インライン列を `import` でも表示できる。取得結果は保存しない。[型の制約](../../../web/src/references/types.ts#L40)と[挿入先の不一致](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L477)を参照。 |

**式**　保存する `formula` は整数の言語版と原文文字列に加え、v15 で外部入力の指定を持てる。原文の空白・引用符を保つ。保存時と読込み時に同じ Rust で全体を解析し、[型付きの命令列](../../../crates/ssdf/src/document/formula/parser.rs#L115)を作り、名前・引数・型・配置・上限を検査する。渡された命令列や構文木、計算済みの値、診断を受け付けない。本文では `self`、`cell_offset`、`row_index()`、`column_index()` を使えない。

**外部入力**　[`selected()` を含む式](../../implement/body-functions.md#別文書の内容を式に渡す)に `formula.input` を指定する。入力は関数セルまたは本文の各出力に1件。輸入は文書と輸出の ID、取寄は文書 ID と対象・必要な照合値を保存する。内容・結果・診断を保存しない。[往復用の試料](../../../crates/ssdf/tests/fixtures/direct-inputs.json)を参照。

**座標**　例の `cell_ref(self, 0, 1).inner()` は定義元の表で見出しを除く0始まりのデータ1行目・2列目を指す。`.inner()` は太字、リンク、画像を順に保ち、`.text()` は表示文字と画像の代替文・説明を使う。`.number()` は画像があるため失敗する。`cell_offset(dr, dc)` は関数セルの左上から行差・列差で移動し、例の `cell_offset(0, -1)` は左隣を指す。`row_count(self)` は1、`column_count(self)` は4。結合で件数を減らさない。この保存例は言語1。言語2では検索と集計もできる。どちらも表指定は `self` と `table("表キー")` に限る。

### 輸出と対象の位置

`metadata.exports` は元文書の定義の配列で、各項目に重複しない `id`、空白だけでない1行の `name`、自文書内の `target` を必須とする。新規文書で省略すれば空。全置換時の省略は既存定義を継承して再検証し、明示した配列で全置換、`[]` で全解除する。定義を保持できない編集は範囲変更か解除を確認するまで保存を止める。リンクだけの更新で輸出を消さない。

- **実装済み**　編集時の改名・範囲変更では[元の ID を保ち、新規作成時だけ発行](../../../web/src/editor/ReferenceTargetPicker.tsx#L296)する。文書 UUID と輸出 ID は[小文字・ハイフン付き UUIDv7](../../../crates/ssdf/src/document/reference.rs#L243)。同名でも異なる ID なら別の定義。[輸入は ID で引き、取寄は指定した範囲を引く](../../../crates/ssdf/src/document/resolution.rs#L496)。後から同じ範囲を輸出しても既存の取寄は変えない。
- **要判断**　[現行の ID 検査](../../../crates/ssdf/src/document.rs#L788)は同じ本文内の重複を拒む。[解除後に同じ ID を復元すると既存の輸入は再接続する](verification.md#引き継ぎ時の再確認)。過去に削除した ID の永続的な再使用防止は別の要件。外部の全文置換や復元でも禁止するなら、履歴の保存期間、正当な復元との区別、コピー先文書の扱いを先に決める。

| `target.kind` | 位置と更新の判定 |
| --- | --- |
| `heading`・`section`・`table`（v11） | `key` は節アンカーまたは表キー。順に見出しだけ、本文・下位節を含む節全体、設定と全行を含む表全体。該当する種別とキーで照合する |
| `blocks`（v11） | 同じ `parent` の直下に連続する1〜128個の `keys` を文書順に指定。[順序・連続性が変われば無効](../../../crates/ssdf/src/document/target.rs#L100)。元文書の輸出は保存前に修復し、利用側の取寄は指定を保って再選択 |
| `row`（v13） | 表キー `table` と連続した行キーの配列 `keys`。例のデータ行は `{"kind":"row","table":"QQAAAAAAAAo","keys":["QQAAAAAAABI"]}`。列の追加にも追従する |
| `rect`（v13） | `table`、`width`、`height`、実セルごとの `owners`。各要素は `key` と矩形内の0始まりの `row`・`col`、`rowspan`・`colspan`。行優先の順に各実セル1回。[面積は65,536マスまで](../../../crates/ssdf/src/document/grid_target.rs#L17)。内部への挿入で並びや結合の被覆が変われば照合失敗 |
| `cell`（v13） | `table` と実セルの `key`。例の「Beryl」は `{"kind":"cell","table":"QQAAAAAAAAo","key":"QQAAAAAAABM"}`。セル分割時は元のキーの残る左上へ追従 |
| `range`（v13） | 段落または通常セルの `parent` と `start`・`end`。両端は原文の葉の `key` とその中の `offset`。開始を含み、終了を含めない。展開結果の位置を保存しない |
| `result`（v14、輸出専用） | [`region` と `output`](../../../crates/ssdf/src/document/reference.rs#L83) は領域キーと出力キー。[出力1件を選択](../../../web/src/editor/ReferenceTargetPicker.tsx#L245)し、利用文書は輸出 ID を保存する。取寄での直接指定は[検証で拒否](../../../crates/ssdf/src/document/reference.rs#L342) |

**文中の境界**　テキストは0始まりの拡張書記素単位。改行は1、ルビ・画像・文中参照・[インライン関数](../../../crates/ssdf/src/document/range_target.rs#L127)はそれぞれ1要素。装飾が途中で切り替わる場合も[書記素の途中を拒む](../../../crates/ssdf/src/document/range_target.rs#L153)。輸出側は[原文編集と同時に端点を更新](../../../web/src/editor/referenceRanges.ts#L96)する。失った端点は[同一 ID で修復](../../../web/tests/editor-reference-v13.test.ts#L218)して保存する。

### 本文を取寄するために必要な版の情報

**保存する `basis` と、取得後に版を照合する `version` は用途が異なる。** 前者は未輸出の文中範囲を識別し、後者は読んだ文書を表示に使えるか確かめる。

| 項目 | いつ使うか |
| --- | --- |
| `ref.basis` | `retrieve` かつ `target.kind = range` の場合に限り[小文字16進64桁を必須](../../../crates/ssdf/src/document/reference.rs#L349)とする。文書 UUID、親・端点を含む対象、選択にかかる原文の葉のキー列、途中で切った葉の全文から[共通の Rust 処理で計算](../../../crates/ssdf/src/document/range_target.rs#L21)。利用側に前後の本文を複製しない |
| `version` | [原文を取得した応答](../../../crates/documents/src/api/reference_sources.rs#L147)に含まれる。表示前に[要求内で再照合](../../../web/src/references/sources.ts#L103)する。原文への保存・認可には使わない |
| 輸入・その他の取寄 | 輸入は元文書 UUID と輸出 ID を保持し、元の作者が対象を維持する。セルや矩形の取寄は表と対象のキーを直接使う。いずれも `basis` は付けない |

**試せる例**　上の[人物設定](#元文書人物設定)の「集合👩🏽‍🚀は青葉へ」から「👩🏽‍🚀は青葉」を取寄する。利用側「第一章」の複製を v13 にし、末尾にキー `line000000A` の段落を足し、次の1要素を `children` に置く。開始は「集合」の後、終了はルビ「青葉」の直後。次の値はこの文書 UUID と本文用に算出したもので、別の原文にはそのまま使えない。

```json
{
  "type": "inline_reference",
  "key": "inline0000A",
  "ref": {
    "kind": "retrieve",
    "document": "01900123-4567-7000-8000-000000000001",
    "target": {
      "kind": "range", "parent": "QQAAAAAAAAI",
      "start": {"key": "QQAAAAAAAAM", "offset": 2},
      "end": {"key": "QQAAAAAAAAQ", "offset": 1}
    },
    "basis": "d3449634b044352f31230a9d2fcaafce5a257e8292f352a980f3cbd816b7bab5"
  }
}
```

[実測](verification.md#文書版と範囲の照合)では読み「あおば」も保持した。選択外の「集合」を「合流」に変えると、始点を含む文字要素の内容が変わるため[再選択](../../../crates/ssdf/src/document/resolution/inline.rs#L226)になる。要素全体を選んだ場合でも、変更後の端点が同じ範囲を示すことが必要。変更履歴や文字列検索による位置の推測はしない。

### スニペットと目次

どちらも `block_reference.ref` に表示条件を保存する。`snippet` は `document` 必須、`mode` は `full`（省略時）・`headings`・`sections`。文書指定の見出し・節では `query` で祖先を含む見出し経路を全語検索し、`depth` は既定6。`full` と検索語、個別の `target` と検索語・深さの併記は拒む。個別指定は `heading` なら `headings` で見出しのみ、`sections` で直下本文付き。[個別の表指定](../../../crates/ssdf/src/document/reference.rs#L391)は `table` または `row`（v13）に `full` を組み合わせる。`section`、`blocks`、`rect`、`cell`、`range` は指定できない。`lines` は既定24、`chars` は各節360、`keep_breaks` は真、`small_heading` は偽。抜粋内のスニペットは展開しない。

`index` は `document` 省略で自文書、`open` は0〜6で既定2。原文の H1 から階層を読み、初期開閉だけを変える。取り込んだ節や生成した目次を再収集しない。[現行の一覧用抜粋](../../../crates/ssdf/src/document/plain_text.rs#L4)は最大5行・400字で、本文用の設定とは独立させる。

<a id="編集から再取得までの提案"></a>
## 編集から再取得まで

| 操作 | 本体で確認できる処理 | 拡張時に守ること |
| --- | --- | --- |
| 編集・確定 | [選択と置換](../../../web/src/editor/referenceActions.ts#L113)はブロックと文中を区別し、変更時には挿入キーを保つ。[確定前のプレビュー](../../../web/src/editor/ReferenceDialog.tsx#L307)は原文に含めない | インラインはカーソル位置と置換範囲を区別し、操作1回を Undo 1回にする。取得結果や式らしい通常文字から実行要素を作らない |
| 本文関数 | [仮の原稿で試算](../../../web/src/editor/bodyFunctions.ts#L52)し、[出力ごとに編集](../../../web/tests/e2e/body-functions.spec.ts#L319)。出力名を変えても、利用側はキーと型で読み取る | 型変更で計算できない場合も依存する式を保持し、該当箇所から修正できるようにする |
| 下書き・保存 | [下書き](../../../crates/ssdf/src/document/v11_tests.rs#L127)は修復待ちの輸出範囲を保持。[書込みと再送](../../../crates/documents/src/tests_editor.rs#L1091)は明示リンク、輸出、対象とキーを検査する | 部分範囲の構造違反と編集中の消失を分ける。他文書の閲覧可否を原文保存の条件にしない。再取得や診断だけでは更新要求を作らない |
| 同時編集 | [エディタ](../../../web/src/editor/session.ts#L158)と[転送マージ](../../../crates/document-archive/src/merge/body.rs#L322)は輸出を ID ごとに比較。エディタは[競合の適用を許した場合、編集した本文は下書きの本文全体を採用](../../../web/src/editor/session.ts#L184)する | 片側の基準位置が消える変更と、もう片側の範囲変更が同時に起きたときも、[最終本文との整合](../../../crates/document-archive/src/merge/tests.rs#L692)と[表関数の維持](../../../crates/document-archive/src/merge/tests.rs#L617)を検査する |
| 複製・転送 | [同梱先のある文書 UUID だけを置換](../../../crates/ssdf/src/document/reference.rs#L353)。輸出 ID・表キー・節アンカーは維持。同梱外の文書 UUID は残し、利用時に認可。[プレビュー中は参照を取得しない](../../../web/tests/e2e/document-transfer.spec.ts#L403) | [エディタ内の複製](../../../web/src/editor/identity.ts#L133)でキーを新しくする場合と区別。同梱元と反映予定の原文で照合できる範囲だけ `basis` を再発行。[既に失効した範囲を復活させない](../../../crates/documents/src/mutations/portable/preview/ranges.rs#L57) |
| 閲覧・再取得 | [通常の閲覧用変換](../../../crates/ssdf/src/document.rs#L1189)は v11 以上と関数セル入りの v10 で全キーを保持。参照先は[原文取得](../../../crates/documents/src/api/reference_sources.rs#L147)で v9・v10 もキー付きで読める | 本文自体を v11 に上げるための編集権を取寄先に要求しない。表示用キー、出典名、画像 URL、診断、版照合用の値を挿入先に書き込まない |
| 検索・出力 | [検索の表示位置](../../../crates/ssdf/src/document/resolution/project.rs#L50)と[画像の出所](../../../crates/ssdf/src/document/resolution.rs#L267)は別。[外部の閲覧形式は解決済み、検索は原文が既定](runtime.md#閲覧と検索の既定値) | 検索の一致は利用側の原文位置に戻し、画像は出所で認可する。展開結果の永続索引を作らない。参照元一覧では[原文から直接の利用箇所を抽出](remaining.md#c-の一覧と一括検査)する |
| 一括出力 | [保存済みの原稿から Markdown を生成](../../../crates/documents/src/external/batch/output.rs#L60)。原文指定なら SSDF 本文の JSON も渡す。保存形式は v9〜v15 のまま | 生成した本文や診断を SSDF に書き戻さない。画像原本を含めて編集を再開するときは[復元用の転送](../../implement/document-transfer.md)を使う |

**原文に残る情報**　識別子、検索語、作者が付けた名前・リンクのラベル、式のリテラルはその文書の読者にも見える。元文書から取得した題名・抜粋・周囲の本文や認証情報を自動で式やリンクに補わない。取得を拒まれた依存先では、以前の値や名前を表示しない。

## 保存と配布に伴う変更案

### 次の形式を読み書きする前の確認

v14 では本文関数を明示して配置できる。通常の文章や参照から式を推定しない。次の拡張では下表の動作を維持する。

| 変更箇所 | 現在の条件 | 次の確認 |
| --- | --- | --- |
| [Rust 本文](../../../crates/ssdf/src/document.rs#L825)、[輸出対象](../../../crates/ssdf/src/document.rs#L882)、[式言語](../../../crates/ssdf/src/document/formula.rs#L76) | v9〜v15。本文関数・出力単位の輸出・式言語3は v14、式言語4は v15 から | 下位版に新版の要素を混在させた原稿を拒否。読み書きの往復で式とキーを保持し、配置と処理量を検査 |
| [式の型](../../../web/src/reader/types.ts#L135)、[読込](../../../web/src/editor/adapter.ts#L99)、[書出し](../../../web/src/editor/adapter.ts#L291)、[初回挿入](../../../web/src/editor/bodyFunctions.ts#L52) | [読取範囲](../../../web/src/reader/types.ts#L167)は v9〜v15。[必要な版](../../../web/src/editor/adapter.ts#L150)を出力とセルの式から判定し、[表](../../../web/src/reader/tableGrid.ts#L141)も言語1〜4を検査 | 本文と参照を同時に読み、取消・全削除・再保存で意図せず降版しない |
| [位置の検出](../../../web/src/editor/adapter.ts#L155)、[型と配置](../../../crates/ssdf/src/document/body_function.rs#L75) | 出力キーから関数の位置を特定。文中は1出力、ブロックは1〜32出力 | 確定前に型を検査し、後発の型変更では原文と修復手段を保つ。生成したキーを修復先に使わない |
| [下書きの版判定](../../../web/src/migration/bodyVersion.ts#L3)、[復旧と再送](../../../web/src/editor/session.ts#L217)、[移行検査](../../../crates/ssdf-migrate/src/main.rs#L120) | v10〜v15 は旧変換器を経由しない。[v14 の復旧と再送](../../../web/tests/editor-session.test.ts#L1903)も確認済み | 旧・対応済み・未知の版を区別。受領記録を先に確認し、変更後の内容を同じ要求 ID で送り直さない。未知の版は未送信の原記録を保持 |
| [本文置換](../../../crates/documents/src/mutations.rs#L451)、[外部の部分更新](../../../crates/documents/src/mutations/external_edit/tree.rs#L390)、転送の[画面](../../../web/src/reader/TransferPreview.tsx#L61)・[サーバー](../../../crates/documents/src/mutations/portable/preview.rs#L431) | 旧版による全文上書きを防止。部分更新は既存の版を下限にし、新しい式に必要な版に上げる | 旧クライアント、別名追加、題名だけの変更、外部の部分木、再送を区別。[葉の配置制約](../../../crates/ssdf/src/document/v11_tests.rs#L209)と[輸出を継承した後の範囲検査](../../../crates/documents/src/tests_portable/body.rs#L415)も保つ |

### 配布順序と後方互換

1. v9〜v15 の実例と次の試料を分け、バックアップと読込試験を先に用意する。v0.2 の固有形式には[旧ファイル専用の手順](inventory.md#旧版の持ち出しファイルを読む場合)が必要。通常文から式や輸出を推測しない。
2. 対応するサーバー、移行・索引・転送、外部読取、Web と WASM を先に配布する。[配布物の版検査](../../../crates/installer/src/checks.rs#L165)に加え、各経路が同じ型と式言語を受理することを確認する。
3. 書込みは対応済みの機能から開放する。旧版へ戻す必要が生じたら新規書込みを止め、既存の全形式を読める構成で復旧する。新型の削除や計算結果への固定で降版しない。

## 受入例と未確認事項

v15 の[式への直接入力と旧表検索](verification.md#v15)、v14 の[本文・セル・別文書の計算](verification.md#本文関数実装後の再照合)、v13 の[文書版と範囲の照合](verification.md#文書版と範囲の照合)、v12 の[表関数の検証](verification.md#表関数の追加後)、v11 の[再現結果](verification.md#文書参照実装後の再検証)を参照。削除した輸出 ID の再使用を履歴で制限するかは未決定。[モック](mock.html)の式や仮の名前は現行の保存形式に加えない。
