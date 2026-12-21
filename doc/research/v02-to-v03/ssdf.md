# 関数と参照を SSDF に保存する

**決定**　関数セルには式を、輸入・取寄には対象の指定を保存する。閲覧者ごとに変わる展開結果は保存しない。例えば「隊長は青葉です」という段落を含む節を輸入した場合、利用側には文書 UUID と輸出 ID が残る。元文書を読めない人には挿入位置に「参照先を利用できません」と表示する。

**2026年12月21日、作業ブランチ `edb982e` を確認。** [関数セル](../../implement/function-cells.md#保存復元)は v10 から、[文書参照](../../implement/document-references.md#ssdf)は v11 から、[検索と集計](../../implement/table-functions.md)は v12 から利用できる。[v11 の2文書](#v11-で往復できる2文書)もそのまま読める。セル単位・矩形の輸出、段落の部分参照と本文関数は[次の実装案](remaining.md#次の実装単位)。

## v9 から v12 までの読み書き

[本文検証](../../../crates/ssdf/src/document.rs#L798)は v9〜v12 に対応する。読み取っただけでは保存形式を変えない。本文を書き込むときに[少なくとも v10 にする](../../../crates/ssdf/src/document.rs#L864)。新しい形を推測して既存の文字列を変換する処理はない。

| 入力 | 読める内容 | 保存・表示で守ること |
| --- | --- | --- |
| v9 | 通常の表、インライン列、画像、明示リンクなど | [関数セルを禁止](../../../crates/ssdf/src/document/table.rs#L226)。旧試作の表と正常な v9 を区別。タイトル変更だけで本文を作り直さない |
| v10 | 上記に加え `function_cell`。式は `language_version: 1` | データ部分の実セルだけ。輸出・参照がなければ通常の本文保存は v10。明示的な `exports: []` も v11 の欄 |
| v11 | 上記に加え `metadata.exports` と `block_reference`。式言語は1のまま | [エディタ](../../../web/src/editor/adapter.ts#L238)は初回の輸出・参照で v11 とし、最後の1件を消して再保存しても降版しない。編集中の Undo で初回利用前に戻す場合とは区別する |
| v12 | `function_cell.formula.language_version` に 2 を追加。言語1も併用できる | [保存と再読込](../../../crates/ssdf/tests/table_functions.rs#L12)で言語版を維持する。新しい命令を言語1に書いた場合と、言語2を v11 以下に入れた場合は拒否 |

- [Body と Metadata](../../../crates/ssdf/src/document.rs#L44) は `schema_version`、H1 の `doc-root` と任意の `metadata`。本文は[名前付き MessagePack を圧縮](../../../crates/ssdf/src/storage.rs#L14)して保存する。[明示リンク](../../../crates/model/src/external.rs#L104)と輸出は[別々に継承・解除](../../../crates/documents/src/mutations.rs#L441)する。片方を省略しても、もう片方の空配列で消えない。
- [要素のキー](../../../crates/ssdf/src/document.rs#L105)は8バイトをパディングなしの Base64URL で表す11文字。文書内で一意。節は `anchor`、表は `header.metadata.key`、段落・インライン・行・実セルは `key`。見出し文字列・表題・明示改行・結合の `dummy` に独立したキーはない。[画像素材の UUIDv7](../../../crates/ssdf/src/document/image.rs#L16)と配置のキーも分ける。
- [表の設定](../../../crates/ssdf/src/document/table.rs#L70)は見出しなし・先頭行・先頭列のいずれか。[格子検証](../../../crates/ssdf/src/document/table.rs#L193)は幅の不一致、被覆の抜け・重複、見出し境界越えを拒む。[実セルとダミー](../../../crates/ssdf/src/document.rs#L553)の扱いは v12 でも維持する。
- [輸出の検査](../../../crates/ssdf/src/document.rs#L762)は ID の重複や形式違反を常に拒否する。編集途中に範囲が消えた状態は下書きとして残せる。[原文への保存](../../../crates/ssdf/src/document.rs#L834)には範囲の修復か解除が必要。[利用側の検証](../../../crates/ssdf/src/document/reference.rs#L229)は他文書を読まず、正しい形の指定なら参照先の変更後も原文を保持する。

v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` では `export` と `reference` を式として認識し、`{{e:pipes|A|B}}` の参照結果は `A|B` になる（`crates/sousarc-document/src/document/expression.rs:81-86`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:431-473`）。移行時は旧構文を文字として保つ。対応付けを利用者が確認してから輸出と輸入を作る。旧関数を再導入せず、Markdown の二重波括弧、通常セルや本文に書いた式を実行しない。

<a id="保存例の提案"></a>
## 表関数と表構造

[保存例](../../../crates/ssdf/tests/fixtures/table-functions.json)の人物表と集計表は別の表キーを持つ。集計表の式は `table("people0000A")` からデータを読み、人物表の変更を保存前から反映する。従来の実セル、結合、見出しの情報で次の処理を表現できる。

| 表が持つ情報 | 検索・集計での使い方 | 注意点 |
| --- | --- | --- |
| 表・実セルのキー | [同じ文書内で表を選択](../../../crates/ssdf/src/document/formula/grid.rs#L43)し、計算済みの実セルを再利用 | 複製先や別文書では同じキーがあり得る。再利用する単位は1文書の1回の計算 |
| 先頭行または先頭列の見出し | [見出し名の索引](../../../crates/ssdf/src/document/formula/grid.rs#L245)を必要時に作り、データ座標に変換 | 2方向を同時には指定できない。空・重複・結合は番号で指定。旧 `tblasrowhead` は先頭データ列の一意検索で扱える。[行名を使う列検索](functions.md#旧版の列検索で行名を使う場合)は別途判定 |
| `dummy.count` と実セルの `rowspan`・`colspan` | [疎な格子](../../../crates/ssdf/src/document/formula/grid.rs#L80)で被覆をたどる。検索は行・列の位置ごと、集計は範囲と交差する実セルごとに判定 | 左上が矩形の外にあっても1回だけ集計。結合された検索候補が2行を覆えば2件の一致 |
| 式の原文と版 | 端点の番号は固定し、見出し名・行列全体・現在位置からの差は毎回解決する。[挿入後の動作](../../../web/tests/e2e/table-functions.spec.ts#L224) | `range` は式内の引数。参照で表の一部分を輸出する対象型は増やしていない |

[保存検証](../../../crates/ssdf/src/document/formula.rs#L48)は式の宣言と言語の構文を照合する。旧読取側は新しい呼び出しを解釈できないため、表関数を使った本文で初めて v12 を要求する。格子、照合用の文字列、[検索と集計の索引](../../implement/table-function-cost.md)は未保存の変更も含んだ本文から作る。保持する情報を原文に限ることで、永続索引の再構築・同期と転送先での無効化を省ける。

別文書から輸入した表の式は[元の文書全体で評価](../../../crates/ssdf/src/document/resolution/tests.rs#L236)する。将来、外部を計算の入力にする場合も、呼び出し元で展開した表示表を検索しない。閲覧可能な文書の UUID と輸出 ID から[対象を解決](../../../crates/ssdf/src/document.rs#L904)し、明示的な表の輸出に限って元文書の格子を使えることを[接続試験](../../../crates/ssdf/src/document/formula/exported_table_tests.rs#L13)で確認した。実際の接続には通信、閲覧権・版の再照合、文書間循環、全体の処理上限の設計が残る。

### 保存する版と参照先の版

[必要な言語の判定](../../../crates/ssdf/src/document/formula/parser.rs#L102)は命令列を調べる。従来の命令だけなら必要な言語は1。`"lookup_row("` という文字列があっても2には上がらない。保存済みの宣言は必要な版以上であることを確認する。本文の版は自文書の保存内容と既存の版で決まり、取り込む表の式に合わせて利用文書を書き換えない。

| 場面 | 現行の処理と再確認する条件 |
| --- | --- |
| v10・v11 の下書きで初めて表関数を使う | [プレビュー](../../../crates/ssdf/tests/wasm.cjs#L460)は本文を維持。[確定](../../../web/src/editor/functionCells.ts#L24)時に式と本文版を一緒に変更する。保存済みの v12 は最後の言語2の式を外しても維持する。[外部の部分更新](../../../crates/documents/src/mutations/external_edit/tests.rs#L1497)も同じ |
| 初回の v12 保存中に取り消し、再起動する | [保留記録](../../../web/src/editor/session.ts#L147)で再送対象と取り消し時の本文版を区別する。受理時は v12 を維持し、拒否時は元の版へ戻す。[版だけの変更](../../../web/tests/editor-session.test.ts#L1752)も復元する |
| 旧アプリの仮の v12 と最新版が競合する | [本文の上書き判定](../../../web/src/editor/session.ts#L768)では、編集開始時が v12 より前、手元に言語2の式がなく、最新版にある場合も保護する。すでに v12 で編集を始めた場合の[意図した削除](../../../web/tests/editor-session.test.ts#L1741)を一律に止めない |
| v11 の利用文書が v12 の結果表を輸入する | [元文書にだけある入力表を使って計算](../../../crates/ssdf/src/document/resolution/tests.rs#L236)。元を編集して再取得しても[利用側は v11 のまま](verification.md#表関数を使った参照の照合)。複製後は[転送先の文書を使う](../../../web/tests/e2e/document-transfer.spec.ts#L378) |

**D1・D2 への引継ぎ**　範囲や実セルを指す新しい `target` は、式の中の `range` や `cell_ref` と独立に版を決める。位置と実セルキーの対応を確認し、元文書で計算した後に切り取る。ブロック参照だけを保存する利用側にも、未対応の対象型を誤って上書きしない仕組みが要る。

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

[Rust・WASM での照合](verification.md#文書参照実装後の再検証)では、原文に5個の指定を保存する場合と、表示のために解決した場合を比べた。以下の追加案は上の本文に混ぜない。

## 新しい型と検証の提案

### セルと本文

| 保存する型 | 許す内容と位置 |
| --- | --- |
| `table_cell`（実装済み） | 従来どおり `children` のみを内容とする。通常セル直下の行の参照は追加案。 |
| `function_cell`（実装済み） | データ部分の実セル。必須の `key` と `formula`、任意の `rowspan`・`colspan` のみを `type` に加える。`children: []` でも併記を拒む。 |
| `dummy`（実装済み） | `type` と正整数の `count` だけ。式もキーも持たず、照合は左上の実セルに戻る。 |
| `inline_function`・`block_function`（案） | それぞれ `Inline`・`Block` に追加。`key` と `formula` を持つ。前者は本文段落直下、後者はブロックを置ける位置。関数セルも含め、結果は数値・文字列・インライン列。ブロック関数ではこれらを1段落に包み、外部の表や節も返せる。 |
| `block_reference`（実装済み） | 本文の葉。`key` と `ref` を持ち、式・子・取得結果を持たない。`ref.kind` は `import`、`retrieve`、`snippet`、`index`。 |
| `inline_reference`（案） | 段落に挿入する葉。インライン列に限る。通常セル内の扱いは計算との依存関係を決めてから追加する。 |

**式**　保存する `formula` は整数の言語版と原文文字列だけ。原文の空白・引用符を保つ。保存時と読込み時に同じ Rust で全体を解析し、[型付きの命令列](../../../crates/ssdf/src/document/formula/parser.rs#L115)を作り、名前・引数・型・配置・上限を検査する。渡された命令列や構文木、計算済みの値、診断を受け付けない。[本文の関数](functions.md#本文の関数を後から追加するとき)で `selected()` を使う場合だけ、関数要素に `input` を1個要求する。`import` か `retrieve` の指定で、式内の呼出しはすべてその入力を読む。未使用の入力、複数入力、セルでの使用、本文での `self`、`cell_offset`、`row_index()`、`column_index()` は拒む。

**座標**　例の `cell_ref(self, 0, 1).inner()` は定義元の表で見出しを除く0始まりのデータ1行目・2列目を指す。`.inner()` は太字、リンク、画像を順に保ち、`.text()` は表示文字と画像の代替文・説明を使う。`.number()` は画像があるため失敗する。`cell_offset(dr, dc)` は関数セルの左上から行差・列差で移動し、例の `cell_offset(0, -1)` は左隣を指す。`row_count(self)` は1、`column_count(self)` は4。結合で件数を減らさない。この保存例は言語1。言語2では検索と集計もできる。どちらも表指定は `self` と `table("表キー")` に限る。

### 輸出と対象の位置

`metadata.exports` は元文書の定義の配列で、各項目に重複しない `id`、空白だけでない1行の `name`、自文書内の `target` を必須とする。新規文書で省略すれば空。全置換時の省略は既存定義を継承して再検証し、明示した配列で全置換、`[]` で全解除する。定義を保持できない編集は範囲変更か解除を確認するまで保存を止める。リンクだけの更新で輸出を消さない。

- **実装済み**　編集時の改名・範囲変更では[元の ID を保ち、新規作成時だけ発行](../../../web/src/editor/ReferenceTargetPicker.tsx#L66)する。文書 UUID と輸出 ID は[小文字・ハイフン付き UUIDv7](../../../crates/ssdf/src/document/reference.rs#L179)。同名でも異なる ID なら別の定義。[輸入は ID で引き、取寄は指定した範囲を引く](../../../crates/ssdf/src/document/resolution.rs#L339)。後から同じ範囲を輸出しても既存の取寄は変えない。
- **要判断**　[現行の ID 検査](../../../crates/ssdf/src/document.rs#L771)は同じ本文内の重複を拒む。過去に削除した ID の永続的な再使用防止は別の要件。外部の全文置換や復元でも禁止するなら、履歴の保存期間、正当な復元との区別、コピー先文書の扱いを先に決める。

| `target.kind` | 位置と更新の判定 |
| --- | --- |
| `heading`・`section`・`table`（v11） | `key` は節アンカーまたは表キー。順に見出しだけ、本文・下位節を含む節全体、設定と全行を含む表全体。該当する種別とキーで照合する |
| `blocks`（v11） | 同じ `parent` の直下に連続する1〜128個の `keys` を文書順に指定。[順序・連続性が変われば無効](../../../crates/ssdf/src/document/target.rs#L99)。元文書の輸出は保存前に修復し、利用側の取寄は指定を保って再選択 |
| `rect`（D1 案） | `table` と、見出しを含め実際に選んだ論理格子の実セルキーの並び `owners`。結合部分は左上と同じキー。例の左上2行2列は `[["QQAAAAAAAAw","QQAAAAAAAA4"],["QQAAAAAAABM","QQAAAAAAABU"]]`。結合全体が収まる矩形に限り、不揃い・空・分断を拒む。大きな結合で展開量が膨らむため、面積と保存量の上限や連続部分の圧縮方法を先に決める |
| `cell`（D2 案） | `table` と実セルの `key`。例の「Beryl」は `{"kind":"cell","table":"QQAAAAAAAAo","key":"QQAAAAAAABM"}`。元の表で関数セルを評価し、結果をインラインで表示。行移動に追従し、結合でキーを失えば再選択 |
| `range`（D3・D4 案） | 1段落の `parent` と `start`・`end`。各端は `key` とその中の0始まりの `offset`。開始を含み終了を含まない。装飾とリンクの祖先を再現し、段落越え・空・逆順・端の欠落を拒む |

[移動・改題後の保存試験](../../../crates/ssdf/tests/contract.rs#L336)は節のキー保持を確認している。ただし、[分割や複製でキーが変わる](../../../web/src/editor/identity.ts#L83)場合がある。保存されたキーだけを使い、同一性を証明できないときは再選択する。

**部分範囲**　文字・コードは書記素単位、明示改行は1、画像とルビはそれぞれ全体で1。インライン関数・参照も原文の1要素として数え、展開後の文字数を使わない。ルビの親文字や読みだけは選べない。装飾の切れ目でも書記素の途中を拒む。表示上の折返し、検索や式診断の UTF-8 バイト位置は使わない。次は元文書から未輸出の「👩🏽‍🚀は」を取寄する `ref` の例。`basis` は `range` の取寄だけに要求する選択時の本文の版識別子で、読取権を与えない。

```json
{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001","basis":"v-A7",
 "target":{"kind":"range","parent":"QQAAAAAAAAI","start":{"key":"QQAAAAAAAAM","offset":2},"end":{"key":"QQAAAAAAAAM","offset":4}}}
```

- 輸出側は編集中の変更に両端を対応付け、範囲内の加筆を含め、両端の外への挿入は除く。分割で対応を失う、選択全体を置換する場合は同じ ID で範囲を再指定する。外部からの全置換でも数値が範囲内というだけで続行せず、境界を変える編集には定義の明示的な更新を求める。
- 部分取寄は `basis` と受信本文の版が一致すれば境界を検査する。版が変われば独立した画像・ルビ全体など同じ両端と連続性を確認できる範囲だけ追う。文字途中の端は編集履歴などで移動先が一意の場合だけ移す。同じ語や同じキーが残っていても、途中に加筆され対応が不明なら指定を保って再選択する。

### 本文を取寄するために必要な版の情報

**取得応答の `version` は読取り時の再照合に使う。** [ブラウザー向け原文取得](../../../crates/documents/src/api/reference_sources.rs#L287)は文書キー・題名・本文と一緒に不透明な `version` を返す。[生成時の入力](../../../crates/documents/src/api/reference_sources.rs#L189)は所有者、許可 ID、文書キー、改訂、所有者と全体の世代、容量設定。[別ログイン](../../../crates/documents/src/api/reference_sources/tests.rs#L537)や[全体の世代変更](../../../crates/documents/src/api/reference_sources/tests.rs#L308)でも不一致になり得る。同一本文を別の閲覧者が再取得しても同じ値になる保証がなく、部分範囲の保存には適さない。[Rust が受け取る原文](../../../crates/ssdf/src/document/resolution.rs#L94)には題名と本文があり、[WASM の境界](../../../crates/ssdf/src/wasm/references.rs#L91)でも `version` は受渡し時の検査にだけ使う。

| 操作 | 必要な情報と方針案 |
| --- | --- |
| 既存のブロック、今後のセル全体 | 文書 UUID と要素キーで再取得する。取得時の版は要求内で管理。利用側に保存しない。元文書の編集権も不要 |
| 作者が指定する部分輸出 | 変更と一緒に元文書で端点を直す。輸入側は文書 UUID と輸出 ID を追う。範囲の消失は元文書の保存前に修復 |
| 未輸出の部分取寄 | 既存の原文取得経路とサーバーの依存読取・検索で、本文の同じ版を示す利用者に依存しない識別子を返す案。上例の `basis` は仮名。範囲の対象文書と結び付け、閲覧権限の判定と分ける。本文と同時に照合し、原文や前後文を保存しない |
| 版変更・別文書への複製 | 文字途中の端点は、変更履歴などで同じ範囲へ一意に対応する場合だけ動かす。証拠がなければ旧表示を隠して再選択。確定時にだけ利用側の指定を更新し、読取りやキャンセルでどちらの原文も変更しない |

現在の `retrieve` は `document` と `target` のみ。[追加欄が拒否されること](verification.md#文書参照実装後の再検証)を確認した。版の発行・照合が整うまでは段落全体を選べる。変更履歴を提供すること自体は、既存の輸出・輸入やブロック取寄の前提にしない。

### スニペットと目次

どちらも `block_reference.ref` に表示条件を保存する。`snippet` は `document` 必須、`mode` は `full`（省略時）・`headings`・`sections`。文書指定の見出し・節では `query` で祖先を含む見出し経路を全語検索し、`depth` は既定6。`full` と検索語、個別の `target` と検索語・深さの併記は拒む。個別指定は `heading` なら `headings` で見出しのみ、`sections` で直下本文付き。[v11 の個別指定](../../../crates/ssdf/src/document/reference.rs#L286)で表を使えるのは `table` と `full` の組だけ。`section` や `blocks` は指定できない。表の行全体に限定した `rect` を `full` で扱うのは D1 案。`lines` は既定24、`chars` は各節360、`keep_breaks` は真、`small_heading` は偽。抜粋内のスニペットは展開しない。

`index` は `document` 省略で自文書、`open` は0〜6で既定2。原文の H1 から階層を読み、初期開閉だけを変える。取り込んだ節や生成した目次を再収集しない。[現行の一覧用抜粋](../../../crates/ssdf/src/document/plain_text.rs#L4)は最大5行・400字で、本文用の設定とは独立させる。

<a id="編集から再取得までの提案"></a>
## 編集から再取得まで

| 操作 | v11・v12 で確認できる処理 | 拡張時に守ること |
| --- | --- | --- |
| 編集・確定 | [選択と置換](../../../web/src/editor/referenceActions.ts#L56)はブロック境界で行い、変更時には挿入キーを保つ。[確定前のプレビュー](../../../web/src/editor/ReferenceDialog.tsx#L199)は原文に含めない | インラインはカーソル位置と置換範囲を区別し、操作1回を Undo 1回にする。取得結果や式らしい通常文字から実行要素を作らない |
| 下書き・保存 | [下書き](../../../crates/ssdf/src/document/v11_tests.rs#L127)は修復待ちの輸出範囲を保持。[書込みと再送](../../../crates/documents/src/tests_editor.rs#L1091)は明示リンク、輸出、対象とキーを検査する | 部分範囲の構造違反と編集中の消失を分ける。他文書の閲覧可否を原文保存の条件にしない。再取得や診断だけでは更新要求を作らない |
| 同時編集 | [エディタ](../../../web/src/editor/session.ts#L158)と[転送マージ](../../../crates/document-archive/src/merge/body.rs#L321)は輸出を ID ごとに比較。エディタは[競合の適用を許した場合、編集した本文は下書きの本文全体を採用](../../../web/src/editor/session.ts#L184)する | 片側の基準位置が消える変更と、もう片側の範囲変更が同時に起きたときも、[最終本文との整合](../../../crates/document-archive/src/merge/tests.rs#L692)と[表関数の維持](../../../crates/document-archive/src/merge/tests.rs#L617)を検査する |
| 複製・転送 | [同梱先のある文書 UUID だけを置換](../../../crates/ssdf/src/document/reference.rs#L249)。輸出 ID・表キー・節アンカーは維持。同梱外の文書 UUID は残し、利用時に認可。[プレビュー中は参照を取得しない](../../../web/tests/e2e/document-transfer.spec.ts#L403) | [エディタ内の複製](../../../web/src/editor/identity.ts#L131)でキーを新しくする場合と区別。新型の `target`・式の入力は対応関係の確定後に付け替える。複製前の部分取寄の版を流用しない |
| 閲覧・再取得 | [通常の閲覧用変換](../../../crates/ssdf/src/document.rs#L1040)は v11 以上と関数セル入りの v10 で全キーを保持。参照先は[原文取得](../../../crates/documents/src/api/reference_sources.rs#L147)で v9・v10 もキー付きで読める | 本文自体を v11 に上げるための編集権を取寄先に要求しない。表示用キー、出典名、画像 URL、診断、版照合用の値を挿入先に書き込まない |
| 検索・出力 | [検索の表示位置](../../../crates/ssdf/src/document/resolution/project.rs#L49)と[画像の出所](../../../crates/ssdf/src/document/resolution.rs#L180)は別。外部では[文書全体の明示展開](runtime.md#明示解決を指定する場合の例)が使える | 検索の一致は利用側の原文位置に戻し、画像は出所で認可する。展開結果の永続索引を作らない。参照元一覧では[原文から直接の利用箇所を抽出](remaining.md#c-の一覧と一括検査)する |

**原文に残る情報**　識別子、検索語、作者が付けた名前・リンクのラベル、式のリテラルはその文書の読者にも見える。元文書から取得した題名・抜粋・周囲の本文や認証情報を自動で式やリンクに補わない。取得を拒まれた依存先では、以前の値や名前を表示しない。

## 保存と配布に伴う変更案

### 次の形式を読み書きする前の確認

v12 でも参照の対象に `range`、`cell`、`rect` は指定できず、`inline_reference` と本文関数も保存できない。[式内の範囲指定](#表関数と表構造)は利用可能。以下は将来の書込みを有効にする前の確認箇所。

| 変更箇所 | 現在の条件 | 次の確認 |
| --- | --- | --- |
| [Rust 本文](../../../crates/ssdf/src/document.rs#L798)、[対象型](../../../crates/ssdf/src/document/reference.rs#L33)、[式言語](../../../crates/ssdf/src/document/formula.rs#L48) | v9〜[上限の12](../../../crates/ssdf/src/lib.rs#L5)。参照と輸出は11以上、式言語2は12以上 | 新しい要素を旧版に混ぜた文書を拒否する。WASM・サーバー・移行・転送の往復でキーと原文を保持し、範囲の面積・境界・配置・処理量を検査 |
| [式の型](../../../web/src/reader/types.ts#L133)、[読込](../../../web/src/editor/adapter.ts#L84)、[書出し](../../../web/src/editor/adapter.ts#L238)、[初回挿入](../../../web/src/editor/referenceActions.ts#L73) | [読取範囲](../../../web/src/reader/types.ts#L159)は v9〜v12。[式の検出](../../../web/src/functions/values.ts#L24)は10以上。[格子の読込](../../../web/src/reader/tableGrid.ts#L140)は言語1・2を検査 | 新版の参照と式を同時に読み、Undo・全削除・再保存で意図せず降版しない。新しい言語を採用するときは格子検証も同時に更新 |
| [位置の検出](../../../web/src/editor/adapter.ts#L97)、[表示結果の型](../../../web/src/references/types.ts#L46)、[Rust の選択結果](../../../crates/ssdf/src/document/resolution.rs#L333) | 編集側の探索は表・テキストブロックの中に入らず、結果はブロック列 | インラインの探索・描画・選択・再取得を追加。ブロック専用の出力をインラインで確定させない。後発の型変更では原文と修復手段を保つ |
| [下書きの版判定](../../../web/src/migration/bodyVersion.ts#L3)、[復旧と再送](../../../web/src/editor/session.ts#L217)、[移行検査](../../../crates/ssdf-migrate/src/main.rs#L120) | v10〜v12 は旧変換器を経由しない | 旧・対応済み・未知の版を区別。受領記録を先に確認し、変更後の内容を同じ要求 ID で送り直さない。未知の版は未送信の原記録を保持 |
| [本文置換](../../../crates/documents/src/mutations.rs#L451)、[外部の部分更新](../../../crates/documents/src/mutations/external_edit/tree.rs#L381)、転送の[画面](../../../web/src/reader/TransferPreview.tsx#L61)・[サーバー](../../../crates/documents/src/mutations/portable/preview.rs#L374) | 旧版による全文上書きを防止。部分更新は既存の版を下限にし、新しい式に必要な版に上げる | 旧クライアント、別名追加、題名だけの変更、外部の部分木、再送を区別。[葉の配置制約](../../../crates/ssdf/src/document/v11_tests.rs#L209)と[輸出を継承した後の範囲検査](../../../crates/documents/src/tests_portable/body.rs#L408)も保つ |

### 配布順序と後方互換

1. v9〜v12 の実例と次の試料を分け、バックアップと読込試験を先に用意する。v0.2 の固有形式には[旧ファイル専用の手順](inventory.md#旧版の持ち出しファイルを読む場合)が必要。通常文から式や輸出を推測しない。
2. 対応するサーバー、移行・索引・転送、外部読取、Web と WASM を先に配布する。[配布物の版検査](../../../crates/xtask/src/checks.rs#L165)に加え、各経路が同じ型と式言語を受理することを確認する。
3. 書込みは対応済みの機能から開放する。旧版へ戻す必要が生じたら新規書込みを止め、既存の全形式を読める構成で復旧する。新型の削除や計算結果への固定で降版しない。

## 受入例と未確認事項

v12 の[表関数の検証](verification.md#表関数の追加後)、v11 の[再現結果](verification.md#文書参照実装後の再検証)と[次に追加する試験](verification.md#統合後に通す試験の案)を分けた。未決事項は、部分範囲の版の発行方法、書記素境界の規則、矩形の保存量、削除済み ID の扱い、既存の参照とセル計算が相互に依存するときの処理上限。出力の型や呼出し名が決まるまで、[モック](mock.html)の試作を保存仕様として扱わない。
