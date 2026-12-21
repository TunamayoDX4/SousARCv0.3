# 関数と参照を SSDF に保存する

**決定**　関数セルには式を、輸入・取寄には対象の指定を保存する。閲覧者ごとに変わる展開結果は保存しない。例えば「隊長は青葉です」という段落を含む節を輸入した場合、利用側には文書 UUID と輸出 ID が残る。元文書を読めない人には挿入位置に「参照先を利用できません」と表示する。

**実装済みと提案の区別**　[SSDF v10](../../implement/function-cells.md#保存復元)で関数セル、[SSDF v11](../../implement/document-references.md#ssdf)で `metadata.exports` と `block_reference` に対応した。現行の本文指定はブロック単位で、式言語は引き続き1。以下は実装前の設計案。特にインライン参照、本文関数、式言語2の例は現行の保存形式には含まれない。[残作業の整理](remaining.md#文書参照実装後の状況)から対象を確認できる。

## 現行の v9 読取と v10 保存

以下は v0.3 `848e872` 時点の記録。当時の保存形式は v10 だった。[本文の検証](../../../crates/ssdf/src/document.rs#L743)は9と10を受理し、[関数セルは v10 の見出し以外](../../../crates/ssdf/src/document/table.rs#L225)に限る。正常な v9 を開くだけでは本文は変わらない。[新規作成](../../../web/src/editor/session.ts#L75)と[本文の保存](../../../crates/documents/src/mutations.rs#L423)は式の有無にかかわらず v10。タイトルやタグだけの変更とは扱いが異なる。

| 対象 | 現在の読み書き |
| --- | --- |
| 文書 | [Body](../../../crates/ssdf/src/document.rs#L39) は `schema_version`、H1 の `doc-root`、任意の `metadata` を持つ。現行の文書メタデータは任意の `links` のみ。[DocumentLink](../../../crates/model/src/external.rs#L104) は `href` と任意の `label`。[本文の保存形式](../../../crates/ssdf/src/storage.rs#L14)は名前付き MessagePack を圧縮したもの。 |
| 識別 | [NodeKey](../../../crates/ssdf/src/document.rs#L102) は8バイトをパディングなしの Base64URL で表す11文字で、保存時に文書内で一意。[節は anchor、表は header.metadata.key](../../../crates/ssdf/src/document.rs#L1055)、[段落](../../../crates/ssdf/src/document.rs#L294)・[インライン](../../../crates/ssdf/src/document.rs#L396)・[行と実セル](../../../crates/ssdf/src/document.rs#L1180)は `key`。見出しの文字列、表題、改行、`dummy` に独立した永続キーはない。[画像の image_key](../../../crates/ssdf/src/document/image.rs#L16) は素材の正規形 UUIDv7 で、配置のキーとは別。 |
| 表 | [TableHeader と TableBody](../../../crates/ssdf/src/document/table.rs#L83) の `header.metadata`、`header.settings`、`body.rows` は必須。`id`・`display_name`・`description` は任意。`header_position` は `first_row`・`first_column`・省略（見出しなし）。[Cell](../../../crates/ssdf/src/document.rs#L533) は `table_cell`（必須の `children`）、`function_cell`（必須の `formula`）、結合で覆う `dummy`（正整数 `count`）を区別。[Web の型](../../../web/src/reader/types.ts#L129)も同じ。 |
| 結合 | [格子検証](../../../crates/ssdf/src/document/table.rs#L240)では `rowspan`・`colspan` の省略は1、1は保存時に省く。行幅の不一致、被覆の抜け・重複、見出し境界越えを拒む。[省略の試験](../../../crates/ssdf/tests/tables.rs#L73)と[不正な形の試験](../../../crates/ssdf/tests/tables.rs#L230)がある。 |
| 明示リンク | 本文の全置換で `metadata.links` を省略すると[既存の明示リンクを継承](../../../crates/documents/src/mutations.rs#L441)し、[空配列で解除](../../../crates/documents/src/mutations/external_edit/tests.rs#L729)する。更新要求の外側の `links` との[二重指定は拒否](../../../crates/documents/src/mutations.rs#L364)する。 |

v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` では `export` と `reference` を式として認識し、`{{e:pipes|A|B}}` の参照結果は `A|B` になる（`crates/sousarc-document/src/document/expression.rs:81-86`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:431-473`）。移行時は旧構文を文字として保つ。対応付けを利用者が確認してから輸出と輸入を作る。旧関数を再導入せず、Markdown の二重波括弧、通常セルや本文に書いた式を実行しない。

## 保存例の提案

**この2文書は現行の保存要求には使えない。** v10 で使える実例は[関数セルの試験本文](../../../crates/ssdf/tests/fixtures/functions.json#L1)。以下では現行と混同しないよう、新しい要素を持つ文書を仮に `schema_version: 11`、本文の `selected()` を仮に `language_version: 2` とする。番号の採用は未決。実装済みのセルの式は言語1を維持する。文書 UUID は本文の外で決まり、新しい文書指定と輸出 ID は小文字・ハイフン付き UUIDv7 文字列とする。

### 元文書「人物設定」

文書 UUID は `01900123-4567-7000-8000-000000000001`。「隊長」はルビ全体を行として、「注意」は段落と区切り線をブロックとして輸出する。表には見出しが1行あり、最後の2列を結合した関数セルが、同じ行の「24」と画像を装飾ごと読む。

```json
{
  "schema_version": 11,
  "metadata": {
    "exports": [
      {"id":"01900123-4567-7000-8000-000000000011","name":"隊長",
       "target":{"kind":"range","parent":"QQAAAAAAAAI","start":{"key":"QQAAAAAAAAQ","offset":0},"end":{"key":"QQAAAAAAAAQ","offset":1}}},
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

最初の段落と次のブロックが輸入。続く段落は未輸出のセル全体を取寄し、その後に表の矩形を取寄する。表を開くための明示リンクは作者が別に登録したもの。末尾の段落内とその次のブロックは後期の関数例で、同じ参照指定を入力として使う。

```json
{
  "schema_version": 11,
  "metadata":{"links":[{"href":"sarcdoc:01900123-4567-7000-8000-000000000001#QQAAAAAAAAo","label":"資料へ"}]},
  "doc-root":{
    "type":"section","anchor":"QgAAAAAAAAE","heading":{"level":1,"title":"第一章"},
    "children":[
      {"type":"paragraph","key":"QgAAAAAAAAI","children":[
        {"type":"text","key":"QgAAAAAAAAM","text":"隊長は"},
        {"type":"inline_reference","key":"QgAAAAAAAAQ","ref":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000011"}},
        {"type":"text","key":"QgAAAAAAAAU","text":"です"}
      ]},
      {"type":"block_reference","key":"QgAAAAAAAAY","ref":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000012"}},
      {"type":"paragraph","key":"QgAAAAAAAAc","children":[
        {"type":"inline_reference","key":"QgAAAAAAAAg","ref":{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001","target":{"kind":"cell","table":"QQAAAAAAAAo","key":"QQAAAAAAABM"}}}
      ]},
      {"type":"block_reference","key":"QgAAAAAAAAk","ref":{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001",
       "target":{"kind":"rect","table":"QQAAAAAAAAo","owners":[["QQAAAAAAAAw","QQAAAAAAAA4"],["QQAAAAAAABM","QQAAAAAAABU"]]}}},
      {"type":"block_reference","key":"QgAAAAAAAAo","ref":{"kind":"snippet","document":"01900123-4567-7000-8000-000000000001","mode":"sections","query":"人物"}},
      {"type":"block_reference","key":"QgAAAAAAAAs","ref":{"kind":"index","open":2}},
      {"type":"paragraph","key":"QgAAAAAAAAw","children":[
        {"type":"inline_function","key":"QgAAAAAAAA0","formula":{"language_version":2,"source":"selected()"},
         "input":{"kind":"import","document":"01900123-4567-7000-8000-000000000001","export_id":"01900123-4567-7000-8000-000000000011"}}
      ]},
      {"type":"block_function","key":"QgAAAAAAAA4","formula":{"language_version":2,"source":"selected()"},
       "input":{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001","target":{"kind":"table","key":"QQAAAAAAAAo"}}}
    ]
  }
}
```

## 新しい型と検証の提案

### セルと本文

| 保存する型 | 許す内容と位置 |
| --- | --- |
| `table_cell`（実装済み） | 従来どおり `children` のみを内容とする。通常セル直下の行の参照は追加案。 |
| `function_cell`（実装済み） | データ部分の実セル。必須の `key` と `formula`、任意の `rowspan`・`colspan` のみを `type` に加える。`children: []` でも併記を拒む。 |
| `dummy`（実装済み） | `type` と正整数の `count` だけ。式もキーも持たず、照合は左上の実セルに戻る。 |
| `inline_function`・`block_function` | それぞれ `Inline`・`Block` に追加。`key` と `formula` を持つ。前者は本文段落直下、後者はブロックを置ける位置。関数セルも含め、結果は数値・文字列・インライン列。ブロック関数ではこれらを1段落に包み、外部の表や節も返せる。 |
| `inline_reference`・`block_reference` | `key` と `ref` を持つ独立した要素。前者は段落・通常セル直下でインライン列を、後者はブロック位置でブロック列を表示する。関数の式や通常の子を持たない。 |

**式**　保存する `formula` は整数の言語版と原文文字列だけ。原文の空白・引用符を保つ。保存時と読込み時に同じ Rust で全体を解析し、[型付きの命令列](../../../crates/ssdf/src/document/formula/parser.rs#L46)を作り、名前・引数・型・配置・上限を検査する。渡された命令列や構文木、計算済みの値、診断を受け付けない。[本文の関数](functions.md#本文の関数を後から追加するとき)で `selected()` を使う場合だけ、関数要素に `input` を1個要求する。`import` か `retrieve` の指定で、式内の呼出しはすべてその入力を読む。未使用の入力、複数入力、セルでの使用、本文での `self`、`cell_offset`、`row_index()`、`column_index()` は拒む。

**座標**　例の `cell_ref(self, 0, 1).inner()` は定義元の表で見出しを除く0始まりのデータ1行目・2列目を指す。`.inner()` は太字、リンク、画像を順に保ち、`.text()` は表示文字と画像の代替文・説明を使う。`.number()` は画像があるため失敗する。`cell_offset(dr, dc)` は関数セルの左上から行差・列差で移動し、例の `cell_offset(0, -1)` は左隣を指す。`row_count(self)` は1、`column_count(self)` は4。結合で件数を減らさない。計算は行列数、四則演算、剰余まで。言語1の表指定は `self` と `table("表キー")`。別文書を使う `table("文書UUID", "表キー")` は追加案で、キーを動的に組み立てない。

### 輸出と対象の位置

`metadata.exports` は元文書の定義の配列で、各項目に重複しない `id`、空白だけでない1行の `name`、自文書内の `target` を必須とする。新規文書で省略すれば空。全置換時の省略は既存定義を継承して再検証し、明示した配列で全置換、`[]` で全解除する。定義を保持できない編集は範囲変更か解除を確認するまで保存を止める。リンクだけの更新で輸出を消さない。

- 改名・同じ文書内での移動・確認済みの範囲変更では ID を保つ。削除済み ID の再使用を防ぐため、保存側で文書ごとに発行済み ID を記録し、本文と同時に更新する。削除後の同名作成・複製は新規 ID。保存前の Undo は同じ定義に戻し、削除を保存した後の再作成には再接続を求める。
- `ref.kind = import` は `document` と `export_id` で毎回定義を引く。`retrieve`（取寄）は `document` と `target` を利用側だけに記録し、元文書を更新しない。両指定の混在や表示名による代替探索を禁じる。いずれも対象の種類を挿入先と照合し、取寄で後から同じ範囲が輸出されても自動で輸入に変えない。

| `target.kind` | 位置と更新の判定 |
| --- | --- |
| `range`（行） | 同一の段落または通常セルの `parent` と、内部の両端 `start`・`end`。各端は対象の `key` と、その中の0始まりの非負整数 `offset`。開始を含み終了を含まない。装飾とリンクは該当部分の祖先を再現し、段落越え、空、逆順、存在しない端を拒む。 |
| `cell`（行） | `table` と実セルの `key` で全内容を追う。関数セルなら評価した値をインライン列にする。行移動に追従し、結合でキーを失った場合は再選択する。 |
| `blocks` | 同じ `parent` に属する連続した兄弟ブロックの `keys` を文書順に1個以上。途中の追加、欠落、順序や親の変更で再選択する。 |
| `heading`・`section`・`table` | `key` に節のアンカーまたは表キーを入れる。順に見出しだけ、本文・下位節を含む節全体、設定と全行を含む表全体。例の節全体なら `{"kind":"section","key":"QQAAAAAAAAE"}`。同じ種類・キーなら改題や内容変更に追従する。 |
| `rect` | `table` と、見出しを含め実際に選んだ論理格子の各位置に実セルキーを並べた `owners`。空・不揃いを拒み、結合の被覆位置は左上と同じキーを反復する。全実セルの範囲が収まる連続した矩形に限り、一部だけの選択は拡大して再確認する。選択外の行挿入に追従し、内側の列挿入や結合変更で一致しなければ再選択する。 |

[移動・改題後の保存試験](../../../crates/ssdf/tests/contract.rs#L336)は節のキー保持を確認している。ただし、[分割や複製でキーが変わる](../../../web/src/editor/identity.ts#L83)場合がある。保存されたキーだけを使い、同一性を証明できないときは再選択する。

**部分範囲**　文字・コードは書記素単位、明示改行は1、画像とルビはそれぞれ全体で1。インライン関数・参照も原文の1要素として数え、展開後の文字数を使わない。ルビの親文字や読みだけは選べない。装飾の切れ目でも書記素の途中を拒む。表示上の折返し、検索や式診断の UTF-8 バイト位置は使わない。次は元文書から未輸出の「👩🏽‍🚀は」を取寄する `ref` の例。`basis` は `range` の取寄だけに要求する選択時の本文の版識別子で、読取権を与えない。

```json
{"kind":"retrieve","document":"01900123-4567-7000-8000-000000000001","basis":"v-A7",
 "target":{"kind":"range","parent":"QQAAAAAAAAI","start":{"key":"QQAAAAAAAAM","offset":2},"end":{"key":"QQAAAAAAAAM","offset":4}}}
```

- 輸出側は編集中の変更に両端を対応付け、範囲内の加筆を含め、両端の外への挿入は除く。分割で対応を失う、選択全体を置換する場合は同じ ID で範囲を再指定する。外部からの全置換でも数値が範囲内というだけで続行せず、境界を変える編集には定義の明示的な更新を求める。
- 部分取寄は `basis` と受信本文の版が一致すれば境界を検査する。版が変われば独立した画像・ルビ全体など同じ両端と連続性を確認できる範囲だけ追う。文字途中の端は編集履歴などで移動先が一意の場合だけ移す。同じ語や同じキーが残っていても、途中に加筆され対応が不明なら指定を保って再選択する。
- **現状の制約**　[通常の本文 GET](../../../crates/documents/src/api.rs#L182) は可視性を検査し、本文なしなら 204、あれば SSDF を返す。応答本文には確定した文書改訂番号がない。[編集用の revision](../../../web/src/reader/types.ts#L163) や別時点のヘッダーから推定しない。本文と一緒に版を保証する仕組みが必要で、履歴の提供も未確認。版が得られない間、文字途中の新規取寄は確定を保留し、既存指定を証明できなければ再選択とする。元文書の抜粋や照合用の前後文は保存しない。

### 本文を取寄するために必要な版の情報

**段階案**　通常閲覧の取得・照合・展開はブラウザに置いたままにする。まず、今の読取応答だけで照合できる節・表・セル・連続ブロック・矩形と、作者が指定を維持する輸出 ID を扱う。文字途中の取寄も扱う段階で、本文と同時に返す不透明な版識別子を加える。取寄操作によって元文書の書換えや編集権限の要求は発生しない。

- **候補**　通常の本文 GET の成功応答に `SousARC-Body-Version` ヘッダーを追加し、本文と識別子を1組で WASM に渡す。形式例の `v-A7` は架空の値。識別子は文書ごとに有効な本文の世代を指し、内容を変えた書込みごとに更新する。複製や別内容への復元でも使い回さない。認可に使わず、他文書や他利用者の更新回数・原文・前後の文字を含めない。ヘッダー名と配布方法は案である。
- **読取の整合**　[編集用の読取](../../../crates/documents/src/mutations.rs#L101)は本文の前後で世代を確認し、[外部読取](../../../crates/documents/src/external.rs#L473)は世代がずれた応答を捨てる。通常閲覧でも同様に、認可、有効な本文、版を一度の整合した読取りで取得する。[題名だけ変わる場合](../../../crates/documents/src/catalog.rs#L201)や[作業中の本文の選択](../../../crates/documents/src/catalog.rs#L371)もあるので、個別に取った改訂番号や受信時刻は流用しない。外部のサーバー側解決でも同じ版識別子を照合する。
- **履歴がない最初の実装**　再取得した版が同じなら上の例は「👩🏽‍🚀は」を示す。異なる版で文字の途中から始まるなら、同じ段落・同じオフセットで同じ語が見えてもいったん「範囲を再選択」とする。履歴を提供できる段階で、その両端が途切れず同じ区間へ写る場合だけ自動追従を広げる。再選択時だけ取寄側の `basis` と境界を保存し直す。読取りだけで利用側に編集履歴を作らない。
- **画面での代替手段**　版が得られないときは、部分取寄を選ぶ前に「この文書では段落全体またはセル全体を選べます」と案内する。元の作者が範囲を指定できる場合は「行を輸出」と「輸入」でも、段落の一部を追従させられる。

### スニペットと目次

どちらも `block_reference.ref` に表示条件を保存する。`snippet` は `document` 必須、`mode` は `full`（省略時）・`headings`・`sections`。文書指定の見出し・節では `query` で祖先を含む見出し経路を全語検索し、`depth` は既定6。`full` と検索語、個別の `target` と検索語・深さの併記は拒む。個別指定は `heading` なら `headings` で見出しのみ、`sections` で直下本文付き。`table` と行全体の `rect` は `full` のみとする。`lines` は既定24、`chars` は各節360、`keep_breaks` は真、`small_heading` は偽。抜粋内のスニペットは展開しない。

`index` は `document` 省略で自文書、`open` は0〜6で既定2。原文の H1 から階層を読み、初期開閉だけを変える。取り込んだ節や生成した目次を再収集しない。[現行の一覧用抜粋](../../../crates/ssdf/src/document/plain_text.rs#L4)は最大5行・400字で、本文用の設定とは独立させる。

## 編集から再取得までの提案

1. **編集と確定**　現行の[関数セルの編集ノード](../../../web/src/editor/schema.ts#L119)は表示用の `function_value` を子にする。[読込](../../../web/src/editor/adapter.ts#L70)で作り、[書出し](../../../web/src/editor/adapter.ts#L182)では式だけを内容にする。[通常セルへ復帰](../../../web/src/editor/functionCells.ts#L39)すると式を改行も含め通常の文字に戻す。本文の関数と参照にも同じく、結果を保存せず、確定まで本文を変更せずに Undo 1回で戻せる操作を用意する。
2. **下書きと復旧**　[下書き検証](../../../crates/ssdf/src/document/v9_tests.rs#L5)と同様、未完成の表題などは許してもキー、格子、排他は崩さない。確定済みの式と指定だけを本文に入れる。[復旧処理](../../../web/src/editor/session.ts#L185)で基点・作業中・送信時の本文と保留要求の版を確認し、旧要求の受領記録を先に照合する。変換後の内容を同じ要求 ID で再送しない。照合失敗時は原記録を残す（[復旧試験](../../../web/tests/editor-session.test.ts#L1106)）。
3. **保存**　[WASM の書込み](../../../crates/ssdf/src/wasm.rs#L179)とサーバー、転送取込みで同じ構造検証を行う。未知の型・版・欄、重複欄、必須項目の欠落、新設欄の `null`、不正なキー・UUID・配置は拒否する。全体の深さ・容量、式の長さと命令数、範囲の要素数・矩形面積を確保前に制限する。継承・再キー化後の本文を再検証し、基点の改訂と要求 ID を確認して保存する。式原文・入力・輸出を要求の[同一性判定](../../../crates/documents/src/mutations.rs#L654)に含め、派生値は含めない。
4. **確定時と後日の違い**　[評価手順](functions.md#評価手順の提案)に従い、新規・変更時は分かっている型違い・範囲外・循環・計算失敗を止め、対象未取得なら確定を保留する。他文書に依存する値の検査は読取権のあるプレビューで行い、保存要求を使って他文書の存在や権限を探れないようにする。構造が正しい既存の式や参照は、後から対象が消えても保持して別の編集を保存できる。その場に診断と再取得・修復手段を示し、失敗を空や0に置き換えない。
5. **通常閲覧**　ブラウザが[既存の文書取得経路](../../../web/src/reader/api.ts#L36)で依存先を個別に取得する。[WASM の閲覧用変換](../../../crates/ssdf/src/wasm.rs#L139)は[関数セルのない文書で実セル・文字のキーを省く](../../../crates/ssdf/src/document.rs#L941)ため、変換前の検証済み SSDF で共有 Rust が対象を照合する。編集中の自文書は下書き、他文書は読める保存版を使う。定義元の文脈で式と参照を解決し、取り込んだ結果を式や Markdown として再解析しない。表示用の結果は挿入位置ごとに区別し、元のキーを利用側の編集キーとして発行しない。
6. **再取得と失効**　同じ解決中は文書ごとに入力を固定し、文書と実セルまたは正規化した範囲への再入で循環を止める。[外部の原文キャッシュ](../../../crates/content/src/external/snapshot.rs#L102)と同様に利用者・許可 ID・経路・版を区別し、許可範囲と全依存の版が一致する間だけ使う。完了値の再利用は同じ要求・指定内に限る。版未保証の通常閲覧では同じ取得内のメモリに限る。再取得・開き直しでは再認可して取り直し、失敗・失効・利用者変更で旧表示、画像、キャッシュを破棄し、遅れた応答を採用しない。即時失効通知や複数文書の同時点性は未確認。

## 保存と配布に伴う変更案

| 境界と現行の根拠 | 変更と受入条件 |
| --- | --- |
| [複製時のキー再発行](../../../web/src/editor/identity.ts#L131)、[表複製の試験](../../../web/tests/editor-tables.test.ts#L689) | 同じ表の移動はキーを保ち、複製は全ノードを再キー化する。`self`・相対指定は複製先を起点とし、明示した表は元を指す。別文書への式貼付けでは省略された文書を補って確認する。輸出定義の複製は範囲を写せる場合だけ新 ID で行う。 |
| [文書のコピー](../../../crates/documents/src/mutations/library/transfer.rs#L291)、[転送の参照変換](../../../crates/documents/src/mutations/portable/preview.rs#L255)、[既存のリンク・画像の置換](../../../crates/ssdf/src/document.rs#L904) | 先に旧文書ごとの文書・輸出・ノード・素材の新旧対応を確定する。同梱した対象だけ、輸出範囲、`ref`、`input`、本文・明示リンクのアンカーと式内の該当キーを付け替える。式はパーサーでキーを表す文字列リテラルの位置を特定し、その箇所だけを書き換えて再解析する。複製元の版を転用しない。対応不明・同梱外は未解決としてプレビューし、誤接続を防げる保存形式がなければ再指定か解除まで適用を止める。 |
| [編集の再統合](../../../web/src/editor/session.ts#L127)、[転送マージ](../../../crates/document-archive/src/merge/body.rs#L230)、[表全体の競合試験](../../../crates/document-archive/src/merge/tests.rs#L281) | 現状はメタデータ一式が比較単位。明示リンクと輸出を分け、輸出は ID ごとに照合する。段落内・表全体はそれぞれ一体で扱い、両側が別セルを変えた場合も選択を求める。範囲削除と定義変更の競合を見逃さず、選択後に全定義と本文を再検証する。 |
| [リンク索引](../../../crates/documents/src/index/links.rs#L146)、[出現位置の試験](../../../crates/documents/src/index/tests.rs#L57)、[検索本文の抽出](../../../crates/ssdf/src/document/node_search.rs#L18) | 本文・明示・概要に加え、参照指定と式の静的な表指定から依存リンクを導く。利用文書、挿入キー、種別、対象文書と輸出 ID または対象キーを対応付ける。`metadata.links` に自動登録しない。検索や一覧に取得結果を混ぜず、参照元の件数も権限で絞ってから集計する。 |
| [画像を含む表の試験](../../../crates/ssdf/tests/tables.rs#L482)、[画像追加の制約](../../../crates/documents/src/mutations.rs#L778)、[外部の画像許可](../../../crates/content/src/external/images.rs#L79) | 利用側の素材一覧と転送には利用側が配置した画像だけを数える。展開中の画像・リンクは定義元の文脈で扱い、画像ごとに許可を確認する。不許可なら画像や取得 URL を渡さない。外部更新で新規素材を持ち込めない制約も保つ。 |
| [外部の部分木判定](../../../crates/ssdf/src/document/external.rs#L75)、[子の文法](../../../crates/ssdf/src/document/edit.rs#L13)、[キー割当て](../../../crates/documents/src/mutations/external_edit/tree.rs#L148) | 新型を列挙し、式と参照は葉として扱う。外部から関数セルへの子追加、`dummy` の直接編集、展開結果を指定した書込みを拒む。一括編集の最終状態でキー、格子と輸出境界を検査する。 |

**原文の公開範囲**　利用側に書いた式のリテラル、識別子、リンクのラベル、検索語はその文書の読者に見えると確定前に知らせる。選択時に取得した文書名、見出し名、周辺の本文、画像、認証情報を自動で式やリンクに補わない。別文書の列名を式に入れる場合も原文に残ることを確認する。診断・ログ・索引・下書きに依存先の内容を複製しない。

**外部への出力**　[REST](../../../crates/content/src/external/operations.rs#L40)・[MCP](../../../crates/content/src/external/operations.rs#L241)・[一括出力](../../../crates/documents/src/mutations/portable/download.rs#L119)は既定で依存先の取得を行わない。復元用 SSDF は原文のみ。表示用の原文出力では式をエスケープし、参照は種類と挿入位置で示す。[明示解決](runtime.md#明示解決を指定する場合の例)のときだけサーバーでも共有 Rust を使い、結果・診断を別に返す。当初は REST・MCP の明示解決を文書全体の `annotated` に限り、装飾位置は展開後に算出する。各依存先で[読取権と範囲](../../../crates/documents/src/external.rs#L562)を確認し、応答前、一括出力は受取時にも権限と版を照合する。[読取中の失効](../../../crates/documents/src/external/tests.rs#L815)や[許可・版の変更](../../../crates/content/src/external/tests.rs#L578)があれば結果全体を破棄する。

### 次の形式を読み書きする前の確認

**版定数だけを11に変えると、既存の v10 が読めなくなる。** 現在の Rust は「9 または現行版」のみを許す。正常な v10 を残す条件を追加する。仮の番号だけを変えた[再現結果](verification.md#現行の保存評価の境界)と併せて、次の箇所を確認する。

| 見直す箇所 | 現在の条件 | 変更後も確認する操作 |
| --- | --- | --- |
| [Rust 本文検証](../../../crates/ssdf/src/document.rs#L745)と[表の検証](../../../crates/ssdf/src/document/table.rs#L225) | 本文は9か現行版。関数セルは10以上 | 正常な v9、v10 の通常表と関数表、新形式の参照を個別に再読込。v9 の関数セルや未知の版は拒否 |
| [Web の型](../../../web/src/reader/types.ts#L156)、[読込](../../../web/src/editor/adapter.ts#L83)と[書出し](../../../web/src/editor/adapter.ts#L202) | 読込は9・10、書出しも9か10に決める | 参照要素を編集・Undo・再保存しても v10 に戻らず、定義・式原文・キーを保つ |
| [式の検出](../../../web/src/functions/values.ts#L24) | 版が10と一致する本文だけを探索 | 関数セルと目次だけが同居する新形式の本文も再計算し、式のない本文で不要な評価を始めない |
| [旧本文の判定](../../../web/src/migration/ssdfV9.ts#L26)、[下書きの復旧](../../../web/src/editor/session.ts#L187)、[保存データ検査](../../../crates/ssdf-migrate/src/main.rs#L120) | 特別扱いする版は10。送信済み本文が10以外なら旧要求とみなす | 旧形式・現行形式・未対応の新形式を分ける。送信済みの受領確認と[未送信の編集の保持](../../../web/tests/editor-session.test.ts#L1221)を各対応版で確認する |
| [本文置換](../../../crates/documents/src/mutations.rs#L450)、転送の[画面](../../../web/src/reader/TransferPreview.tsx#L60)と[サーバー](../../../crates/documents/src/mutations/portable/preview.rs#L344) | v9 による v10 の全文上書きを防ぐ | 新形式へ旧 v10 を上書きして輸出定義が失われる操作も、画面と API で同じく止める。別名追加、タイトルだけの変更、[部分更新](../../../crates/documents/src/mutations/external_edit/tree.rs#L350)と区別 |

### 配布順序と後方互換

1. [現行の保存データ検査](../../../crates/ssdf-migrate/src/main.rs#L120)は v10 を検証して旧表変換を通さず、正常な v9 と試作のブロック入り v9 を区別する。v0.2 の固有形式は[別の変換手順](inventory.md#旧版の持ち出しファイルを読む場合)を要する。バックアップと変換前後の件数・キー・画像・リンク・格子の往復確認を行う。既存の有効な v9 に式や輸出を推定追加しない。
2. 新版の書込みを無効にしたまま、v9・v10 と新版を区別して読めるサーバー、移行・索引・転送・外部処理、Web と WASM を配布する。[配布物の版検査](../../../crates/xtask/src/checks.rs#L165)に加え、各経路の対応型と式言語版を確認する。未対応のクライアントには更新を案内し、新版を v9・v10 で上書きさせない。
3. 旧形式の読取と復旧を維持したまま、対応済みの機能から書込みを有効にする。現行の本文保存は v10。次の形式への移行時期は別途決める。新型の削除や計算結果への固定で降版しない。新版の障害時は新版書込みを止め、全対応版を読める構成で復旧する。

## 受入例と未確認事項

以下は次の形式での受入条件。当時の v10 に通る部分と拒否される部分は[実測結果](verification.md#関数セル実装後の再検証)を参照。

| 入力・操作 | 期待結果 |
| --- | --- |
| 例を JSON → 名前付き MessagePack → 保存 → 編集 → 再読込 | 式原文、キー、結合、輸出と明示リンクが残る。利用側の本文に「青葉」や画像を追加しない。 |
| 例の版だけを9または10に変更、関数セルに `children` を追加、または `dummy.count` を2に変更 | いずれも拒否。新型を知らない読込処理は原データを維持し編集を開始しない。 |
| `cell_offset(0, -1).inner() * 2`、入力なしの `selected()`、表全体を返すインライン関数 | 型・入力・配置の違反を確定前に示す。保存後の変更で表になったときは式と入力を残し、配置変更を案内する。 |
| 「隊長」を改名し、次に解除後に同名で作成 | 改名時は追従し、再作成時は旧輸入を接続しない。旧 ID を再利用する書込みも拒否する。 |
| 取寄した名前セルの前へ列を追加、または矩形の内側に列を追加 | セル全体はキーで追従する。元の並びを失った矩形は再選択する。 |
| A が B を輸入し、B の取寄先 C を読めなくする | C の題名・有無・旧結果を表示しない。A と B が互いの同じ範囲を展開すれば循環を示す。 |

**未決**　次の形式の版番号、本文と一緒に返す版識別子の発行方法、書記素境界の規則の版、削除済み ID の保管期間と復元手順、転送先で未解決の指定を安全に保つ方法は要検討。これらを要する操作は、同一性を確認できる範囲に限る。
