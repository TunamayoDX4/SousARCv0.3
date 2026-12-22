# 表の関数セルと旧構文の移行

**2026年12月22日更新**　[本体で使える式と操作](../../implement/function-cells.md) ・ [本体の本文関数と名前付き出力](../../implement/body-functions.md) ・ [旧表関数9種の対応状況](remaining.md#旧表関数の移行判定) ・ [残作業](remaining.md#次の実装単位)

**実装済み**　SSDF v10 以降では実データセル全体を一つの式に切り替え、同じ文書内の別表も読める。通常の文章やセルに書いた `{{…}}`、`=1+2`、関数名は文字のまま残す。v11 の[ブロック参照](references.md)では別文書の表も表示できる。v12 では[行と列の条件検索、未一致時の代替式、6種の集計](../../implement/table-functions.md)を追加した。v13 で[通常セルに輸入・取寄した値を式に渡せる](../../implement/table-functions.md#保存と計算の境界)。v14 で[インライン・ブロックの本文関数、出力の再利用と箇条書き](../../implement/body-functions.md)を追加した。v15 では[正規表現と行名検索](../../implement/table-functions.md)、[式への直接入力](../../implement/body-functions.md#別文書の内容を式に渡す)が使える。別文書の表を式で直接検索する構文は未実装。以下の旧名は移行時の照合用である。

## 使い方の提案

先頭行を見出しにした次の表で、Beryl の年齢を別のセルにも表示する。

| 名前 | 年齢 | 役割 |
| --- | --- | --- |
| Beryl | **24** | Leader |
| Mica | 18 | Support |

1. 表に列を追加し、Beryl の行の空セルを選び「関数セルに切り替え」を開く。まだ文書を変更しない。
2. 式エディタで「現在の表」から **24** を選ぶ。「データ1行目・2列目」と式の座標 `(0, 1)` を併記し、参照先を強調する。「内容（装飾を保持）」を選んで「式に挿入」を押すと `cell_ref(self, 0, 1).inner()`、プレビューは太字の **24** になる。
3. 列の指定を「年齢」に、取り出し方を「数値」に変えて `cell_ref(self, 0, "年齢").number() + 1` とすれば結果は数値の 25 になる。確定後はセルに結果と関数の印を表示する。ダブルクリックまたは「式を編集」で原文を開き直す。

| 操作 | 文書と履歴 |
| --- | --- |
| 通常から関数へ | 空でなければ、消える文章・装飾・画像と新しい結果を並べ、「内容を置き換えて確定」を求める。選択文字だけの置換は不可。セルのキーと結合範囲を保ち、式と通常の内容を同居させない。 |
| キャンセル・Esc | 新規も再編集も開く直前の内容と選択に戻す。履歴は増やさない。編集中に対象のキーや内容が変わったら確定を止め、再選択を求める。 |
| 関数から通常へ | 「通常セルに戻す」で式の原文を空白・引用符ごと一つのプレーンテキストとして残す。結果やエラー文は書き込まない。再び切り替えるまで実行しない。 |
| 取り消し・やり直し | 置換・式の変更・通常セルへの復帰は各1操作。Undo 1回で画像やリンクを含む変更前の内容と選択、Redo で変更後を復元する。プレビューや再計算は履歴に積まない。 |

## 式と型の提案

### 表を選び、セルの値を取り出す

**現行**　[表とセルの選択](../../../web/src/editor/FormulaPicker.tsx#L383)で現在の表や同じ文書内の別表を選べる。式欄には `self` または `table("表キー")` を入れる。表示名、ID、出現順で再検索しない。

**表を直接指定する拡張案**　別文書は閲覧可能な原文の UUID と輸出 ID で指定し、明示的に表を輸出した対象に絞る。[試験用の接続](../../../crates/ssdf/src/document/formula/exported_table_tests.rs#L53)で非公開、解除、同じ表キーを持つ別文書、節・見出し・連続ブロックを区別した。[現在の表指定](../../../crates/ssdf/src/document/formula/parser.rs#L404)は自文書の範囲に限る。

| 式 | 受け取る値と返す型 |
| --- | --- |
| `self` | 式が属する表。別のセルから呼ばれても定義元を使う。 |
| `table("表キー")` | 定義元の文書内にある別表を指定する。キーは文字列リテラルに限る。 |
| `row_count(t)`、`column_count(t)` | 表 t のデータ行数、データ列数をそれぞれ数値で返す。 |
| `row_index()`、`column_index()` | 式のあるデータセルの行番号、列番号をそれぞれ数値で返す。 |
| `cell_ref(t, r, c)` | 表 t の行 r と列 c の交点を指すセル参照。各軸は絶対番号か、その軸の見出し名。 |
| `cell_offset(dr, dc)` | 現在の表で式の位置に整数の行差と列差を加えたセル参照。下・右が正。 |
| `row_header(t, r)`、`column_header(t, c)` | 指定した行番号の行見出し、列番号の列見出しを指すセル参照。 |
| `参照.inner()` | 評価後のインライン列。装飾・ルビ・リンク・改行・画像を順に保つ。数値や文字列の結果は装飾のないテキストにする。 |
| `参照.text()` | 文字列。リンクは表示文字、ルビは親文字、画像は代替文と説明を使う。通常の [SSDF の文字抽出](../../../crates/ssdf/src/document/plain_text.rs#L128)と[画像前後の空白](../../../crates/ssdf/src/document/plain_text.rs#L170)と[代替文・説明の区切り](../../../crates/ssdf/src/document/plain_text.rs#L217)に合わせる。 |
| `参照.number()` | 既に数値ならその値。ほかは画像を含まない場合だけ、文字抽出結果の前後の空白を除いて符号付き十進数として全体を読み、数値を返す。 |

表とセル参照をそのまま最終結果にはできない。セル参照には上記の引数なしのメソッドを一つ付ける。空セルの `.inner()` は空列、`.text()` は空文字、`.number()` は変換エラー。単位付きの「24歳」、桁区切り、画像の代替文が数字だけの場合も数値化しない。参照先が関数なら結果を読み、原文や診断を値にしない。

### 座標と見出し

行・列とも **見出しを除いた論理格子の0始まり**。絶対番号は非負の整数とし、負数で末尾を指定しない。見出しに文字列を指定する場合は `.text()` と完全一致させる。空の名前、見出しのない軸、該当なし、複数一致は区別して知らせる。`"1"` は見出し名、`1` は2番目。先頭行と先頭列を同時に見出しにはしない。

| 見出し設定 | データ座標 (r, c) に対応する表全体の座標 | 名前指定と見出しの取得 |
| --- | --- | --- |
| 先頭行 | (r + 1, c) | 列名だけ使える。冒頭の表で `column_header(self, 1).text()` は「年齢」。 |
| 先頭列 | (r, c + 1) | 行名だけ使える。先頭行が「Beryl、24、Leader」の表で `cell_ref(self, "Beryl", 0).number()` は 24。 |
| なし | (r, c) | 両軸とも番号で指定する。 |

- 行数・列数は該当軸だけ見出し分を引き、最小は0。表題は数えない。空の表の両方の件数は0、見出し行だけならデータ行数は0。存在しない位置は範囲外とする。
- 結合で件数は減らない。覆われた座標からは左上の実セルを読み、式の位置と差分の起点も実セルの左上とする。見出しを番号で直接引くときは指定した軸を保つ。結合見出しが2列にまたがれば名前による列指定は複数一致になる。
- 現行版では関数セルをデータ部分に限る。見出しは通常セルのまま読み取れる。見出しに変わる位置に式があるときは変更を保留し、移動または通常セルへの復帰を案内する。

### 入力と計算

式エディタに先頭の `=` を付けず、式を一つ入力する。関数名は表の小文字表記に固定。引数は位置順に半角コンマで区切る。数値は半角数字の整数部と任意の小数部（小数点の後に1桁以上）、文字列は二重引用符で囲み、`\"`、`\\`、`\n` を使える。文字列外のトークン間の空白は無視する。文字列内の関数名や二重波括弧は文字として扱う。

- 優先順位は括弧・呼び出しと値の取得、単項の `+` `-`、乗除と剰余 `* / %`、加減 `+ -` の順。同順位の二項演算は左から。数値だけが対象で、暗黙の変換・文字列連結・代入は扱わない。
- 数値は有限の倍精度浮動小数点数とし、表示は同じ値に戻る最短十進表記、負のゼロは 0。剰余は商をゼロ方向へ切り捨てた余りで、`-7 % 3` は -1。ゼロ除算、ゼロでの剰余、非有限値はエラー。座標と差分は整数であることを検査し、切り捨てない。
- 入れ子は内側の結果を型の合う位置で使う。冒頭の元の表なら `cell_ref(self, row_count(self) - 1, 1).number()` は 18、`(24 + 18) / 2` は 21。式を新しい行に置くとその行も件数に含む。式言語2では `average(column(self, "年齢"))` でも平均を計算できる。式自身を含む範囲は循環。条件による分岐は検索が未一致のときの `if_missing` に限る。

## 評価と参照機能の境界

**実装済み**　「関数」タブで明示した領域だけを計算する。同じ文書の名前付き出力は、[領域・出力のキーと期待する型](../../../web/src/editor/functionRegion.ts#L57)を指定する `result` で再利用できる。

| 場所 | 許す結果 | 表の指定 |
| --- | --- | --- |
| 関数セル（実装済み） | 数値・文字列・インライン列 | 現在の表と同じ文書内で明示した表 |
| インライン関数（v14） | 数値・文字列・インライン列を段落の途中に1件 | 同一文書内で明示した表 |
| ブロック関数（v14） | 1〜32件。数値・文字列・インライン列は段落に包み、`list_of` は箇条書きにする | 同一文書内で明示した表。既存の表や節を表示するには「参照」または v15 の `selected().blocks()` を使う |

**「参照」タブ**　[見出し・節・表・連続ブロックと各種の部分範囲](../../../crates/ssdf/src/document/reference.rs#L54)を輸出し、元文書と輸出の ID で輸入できる。[本文関数の出力1件](../../implement/body-functions.md#別文書に1件だけ渡す)も輸出できる。未輸出の範囲・ブロックは取寄で直接指定できる。再取得・開き直しで更新し、元文書の表で計算した結果を表示する。スニペットと目次も SSDF のブロックであり、`export`・`reference` を式に加えない。本文への1セルの差し込みや行の指定は[範囲ごとの追従条件](remaining.md#d-の範囲ごとの判断)を参照。

**実行場所**　v13 以降は[参照クライアントを利用できるとき](../../../web/src/functions/useFormulaResults.ts#L15)、[参照の Worker](../../../web/src/references/reference.worker.ts#L18)で計算時の依存先も取得する。認可済みの原文を同じ Rust 処理に渡す。[REST・MCP の閲覧と展開検索](../../../web/tests/e2e/external-api.spec.ts#L1185)でも同じ値を取得・検索できる。輸入した表を利用側に登録し直す処理はない。

**別文書の値で表を検索する例**　見出しなしの表で左上の通常セルに合計を輸入し、隣の関数セルに次の式を置く。`maptable00A` は利用側にある別表のキー。先頭列に72と73、2列目に対応する「出発前」と「出発後」を入れる。

```text
if_missing(lookup_row(table("maptable00A"), 0, cell_ref(self, 0, 0).text(), 1).text(), "範囲外")
```

[画面での照合](verification.md#別文書の値を検索条件にする)では74は「範囲外」。一方、輸出先がセルから表全体に変わると入力を読めず、`if_missing` は「範囲外」を返さない。元の輸出を直せば同じ式で復帰する。

<a id="本文の関数を後から追加するとき"></a>
<a id="本文の関数と外部入力の拡張案"></a>
### 本文の関数と外部入力

「関数」タブから「インライン関数を挿入」または「ブロック関数を挿入」を選び、式を試算して確定する。本文に置いた関数に現在の表や基準セルはない。`self`、`cell_offset`、`row_index()`、`column_index()` は確定できない。明示した表のセルは両方で読める。インライン列や数値をブロックで表示する際は1段落で包む。

[式言語4](v15.md)で外部入力を1件指定できる。エディタの「外部入力を選ぶ」から輸入・取寄を選び、`selected().number() + 1` で再計算したり、`selected().text()` を検索語に使ったりできる。既存の[通常セルを介した入力と出力ごとの輸出](../../implement/body-functions.md#別文書に1件だけ渡す)も使える。

| 選択と式 | インライン関数 | ブロック関数 |
| --- | --- | --- |
| 「隊長は」の後に、選んだ名前を `selected().inner()` で表示 | 名前の装飾を保って挿入 | 名前だけの1段落 |
| 外部の表全体を選んで `selected().blocks()` | 確定を止め、ブロック関数への変更を案内 | 表全体を読み取り専用で表示 |
| 保存後に輸入先が実セルから表全体に変化 | 式と入力を保って診断。再選択か配置変更が必要 | 表を表示するには `selected().blocks()` に変更 |

### 評価手順の提案

1. 専用の関数要素に限り、式の原文を言語の版に従って解析し、関数名、引数の個数・型、配置、最終結果の型を検査する。保存する式には原文、言語版、使う場合のみ外部入力を記録する。現行の言語1〜4では保存時・読込時に[型付きの命令列](../../../crates/ssdf/src/document/formula/parser.rs#L104)を構築して検証する。評価器は命令列を実行し、通常セルの文字や取得結果を式や Markdown として再解釈しない。
2. 編集時の自文書は現在の下書き、他文書は閲覧可能な保存版を使う。文書・表・画像の取得中はその旨を示し、取得失敗や権限喪失後に以前の結果を見せない。
3. 引数を左から評価し、参照した関数セルはその定義位置で評価する。評価中の文書・表・実セルの組に戻れば循環とする。解決済みの値は同じ評価内で再利用し、同じセルを2回読むだけでは循環にしない。編集・再取得時は依存元も再評価し、古い版への応答を破棄する。
4. 確定前に分かる構文・型違い、無効な位置、循環、計算エラーは該当箇所を示して確定を止める。確定後の失敗は式を残し、セル内に短い原因と修正手段を表示する。依存元へエラーを伝え、空や 0 で計算を続けない。新規入力で対象や型を確認できないときはプレビューを保留し、再取得を案内する。保存済みの式は参照先が読めなくても消去しない。権限と不存在は画面では「参照先を利用できません」にまとめる。

| 診断例 | 修正操作 |
| --- | --- |
| 「セルの値の取り出し方を選んでください」 | `cell_ref(self, 0, 1)` に `.inner()` などを付ける。 |
| 「掛け算には数値が必要です」 | `.inner() * 2` の左辺を `.number()` に変える。 |
| 「年齢に一致する列が2列あります」 | 列番号を選ぶか、見出しを区別する。 |
| 「参照先が範囲外です」「循環しています」 | 式の参照箇所を選び直す。権限内の経路だけを示す。 |
| 「数値に変換できません」「0 で割れません」 | 元セルの値か式を直す。依存先が回復すれば結果を再表示する。 |

### 貼り付けと表操作の提案

- 通常の貼り付けでは文字や画像を通常の内容として扱う。関数セルに重ねる場合は式が消える件数を示し、通常セルへの置換を確認する。外部のテキストや HTML から関数を作らない。式エディタへの貼り付けは未確定の入力になる。
- **未実装の案**　アプリ内で構造を保ったセルをコピーし「式を貼り付け」を選んだ場合のみ、式を再検証して一括確定する。通常の結果コピーは表示値だけを渡す。別文書へ移す場合、文書を省略した `table` は元の文書を明示する変更をプレビューし、再選択か確定を求める。
- **式を含める複製案**　複製した表には新しいキーを振る。`self` と相対位置は貼り付け先を起点とし、明示した表キーは元の表を指す。行列を挿入・削除・移動しても絶対番号は固定、見出し名は再照合する。参照対象が変わる場合は変更前後を示す。
- 結合時は左上を残し、失われる式や内容を確認する。分割時は左上にだけ式を保ち、増えたセルは空にする。関数セルを空とみなさず、削除・内容消去は式も対象にする。範囲の一部だけが不正なら貼り付け全体を保留する。各操作を1回の Undo で戻し、既存の式に生じた範囲外や循環はその場に表示する。

## v0.3 で確認した実装

**現在のセル**　[実セルとダミー](../../../web/src/reader/types.ts#L131)、[関数用の編集ノード](../../../web/src/editor/schema.ts#L120)、[プレビューと確定](../../../web/src/editor/FormulaDialog.tsx#L26)が加わった。[通常のコピー](../../../web/tests/function-cells.test.ts#L156)は結果を渡し、同じ画面での表全体のドラッグ移動は式も保つ。

**初回調査との違い**　当初の `6e05b35` は通常セルとダミーのみ。次の格子・表設定は引き続き利用する。

- [SSDF のセル](../../../crates/ssdf/src/document.rs#L568)は通常セル、関数セル、結合で覆われる `dummy` の3種。通常のインライン列と式は排他で、[v9 と見出しセルでの使用を拒否](../../../crates/ssdf/src/document/table.rs#L226)する。[閲覧側](../../../web/src/reader/DocumentBlocks.tsx#L100)は関数の結果と通常のインライン列を描き分ける。
- [編集時の変換](../../../web/src/editor/adapter.ts#L65)は表キー、ID、表示名を区別し、見出し位置の省略を「なし」とする。[格子の検証](../../../web/src/reader/tableGrid.ts#L127)は見出し境界をまたぐ結合を拒む。[格子のテスト](../../../web/tests/table-grid.test.ts#L9)は結合元と明示座標で見出しが異なる例を含む。
- [表設定のテスト](../../../web/tests/editor-table-details.test.ts#L53)では表キーの保持と1回の Undo、[結合のテスト](../../../web/tests/editor-tables.test.ts#L394)では左上の保持と確認、[表複製のテスト](../../../web/tests/editor-tables.test.ts#L689)では新しいキーと競合 ID の除去を検査する。

## v0.2 の18種と移行先

基準は v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7`。旧名・使用場所は[下記の原典](#旧版の根拠)で確認した事実。移行先と難易度は提案で、低は既存の表現か単一の式で対応、中は位置・型や設定の変換が必要、高は文書をまたぐ照合や機能の欠落がある場合を指す。移行時は原文を保ち、利用者が確認した箇所だけを置き換える。括弧内は関数の別名で、記載のないものに短縮名はない。

| 旧名 | 旧版の使用場所と動作 | 移行先の案 | 難易度と注意点 |
| --- | --- | --- | --- |
| `export`（`e`） | 全機能を使える文書で選択内容を囲み、文書内で単一行の値に名前を付ける。入れ子は定義元で評価 | 「参照」でブロックや文中の範囲を輸出 | 高。[旧版では正規化後の同名定義がすべて無効](body-functions-evidence.md#legacy)。[現行版では別 ID なら同名可](body-functions-evidence.md#typed)。移行時は有効な旧定義と輸出 ID の対応を確認する。 |
| `reference`（`r`） | 本文・セルで対象 URI と名前から輸出値を読む | 文書と輸出の ID でブロックまたはインライン列を輸入 | 高。元の輸出が特定できない場合は再選択。取寄への自動変更はしない。 |
| `snippet`（`s`） | 表外の独立段落で文書・アンカーの内容、見出し、節を抽出。検索語や量を指定可能 | 「参照」のスニペット。表の行は `row` と `full` | 高。見出し階層、長さ制限、改行設定で抜粋が変わる。 |
| `index` | 独立段落で自文書か指定先の目次を生成。`default-open` は初期展開レベルで既定2 | 「参照」の目次（自文書・別文書） | 中。展開レベルで見出し自体を間引かない。 |
| `collapse-info` | 折りたたみの先頭に1回、表題・初期開閉・平文パスワードを設定 | 折りたたみの表題と初期開閉 | 高。平文パスワードに相当する欄は[現行型](../../../web/src/reader/types.ts#L148)にない。値を転記せず、公開前に内容の扱いを確認する。 |
| `colorstr` | 色機能が有効な本文・セルで文字を囲み、太字やリンクを保って着色 | 文字色の装飾 | 中。参照色を固定すると色の変更に追従しない。 |
| `colorpal` | 本文・セルに色見本を表示。名前付きの色の定義・参照も可能 | 色名と色値を文字で残し、必要なら着色 | 高。色見本の操作、名前の解決や重複検出を代替できない。 |
| `getuuid` | 本文・セルや他の式の引数で絶対・相対パスを UUID に変換 | 表や取寄先を選び、キーで指定 | 高。同名経路は選び直す。UUID 自体を表示する用途には固定文字列しか残らない。 |
| `tblinfo` | 表左上セルの冒頭で名前、寸法、はみ出し、折り返し、見出しを設定。`{{name=表}}` 等の省略形もある | 表の詳細設定で表示名と見出しを指定 | 中。`noheader=true` は見出しなし。`hidden` は旧先頭行をデータに含めない。非表示行や寸法設定の保持は別途必要。 |
| `tblref` | 本文・セルから自文書または `pageid` の名前付き表を行・列番号で読む | 同じ文書なら `cell_ref(t, r, c).text()`、装飾も必要なら `.inner()` | 中。重複表名はキーで選び直す。別文書の1セルは実セルの輸入・取寄で表示・計算可能。旧式の座標固定とは行挿入時の追従先が異なる。 |
| `tbllookup` | 名前付き表の行・列を完全一致、前方一致、正規表現で走査し、最初の一致から指定位置か差分で値を得る | [`lookup_row` または `lookup_column`](#条件でセルを探す場合の移行案)、`if_missing` | 中。旧 `mode=col` は `column` と同じ。[旧式の行名指定](#旧版の列検索で行名を使う場合)と正規表現は言語4で使える。別文書の直接指定は保留。[本文でもセルと同じ検索が可能](verification.md#部分参照と式の対応範囲)。 |
| `tblhead` | セルから現在列の可視見出しを読む | `column_header(self, column_index()).text()` | 低。先頭行見出しが必要。 |
| `tblrownumb` | データセルの行番号を0から文字で返す | `row_index()` | 低。新しい戻り値は数値。見出し行には置けない。 |
| `tblcolnumb` | セルの列番号を0から文字で返す | `column_index()` | 中。新しい戻り値は数値。先頭列を見出しにするとデータ列の番号が変わる。 |
| `tblrefrow` | 同じ列の行を相対差または `absolute` で指定 | `cell_offset(d, 0).text()` または `cell_ref(self, r, column_index()).text()` | 中。絶対と相対の 0 を取り違えると自己参照になる。 |
| `tblrefcol` | 同じ行の列を相対差または `absolute` で指定 | `cell_offset(0, d).text()` または `cell_ref(self, row_index(), c).text()` | 中。見出し行に式を置く使い方は現行でも未対応。 |
| `tblascolhead` | 同じ行の値を先頭行の見出し名で指定 | `cell_ref(self, row_index(), "備考").text()` | 低。重複見出しでは列番号を選ぶ。 |
| `tblasrowhead` | 通常の見出し行がある表で、先頭データ列の値から行を探し現在列を読む | `lookup_row(self, 0, "2024", column_index(), "exact", "unique").text()` | 低。先頭行の見出しを保ち、先頭データ列で同名を拒む。 |

### 条件でセルを探す場合の移行案

**同一文書内の基本形は式言語2で利用可能**　旧 `tbllookup` の検索は、固定座標に変えると並べ替え時に別人の値を返す。[検索する軸と条件を残す](../../../crates/ssdf/tests/table_functions.rs#L74)。旧式の表名は移行先で表キーに対応付ける。次の例では式が対象の表にある。別表を引くには `self` を `table("表キー")` に置き換える。

| 旧版の指定 | 式言語2の例 | 冒頭の表での結果 |
| --- | --- | --- |
| 行ごとに先頭列で前方一致、右隣を読む | `lookup_row(self, 0, "Ber", offset(1), "prefix").text()` | 文字列「24」 |
| 列ごとに先頭データ行で完全一致、2行目を読む | `lookup_column(self, 0, "24", 1, "exact").number()` | 数値 18 |
| 未一致のときだけ「未登録」を返す | `if_missing(lookup_row(self, "名前", "Kai", "年齢", "exact").text(), "未登録")` | 文字列「未登録」 |

- 引数は表、検索軸内の位置、検索文字列、結果の位置、照合方法、重複時の扱い。`lookup_row` は指定列を上から、`lookup_column` は指定行を左から `.text()` で調べ、最初に一致した行・列の結果セルを返す。検索と結果の位置はデータ番号または対応する見出し名。`offset` は結果位置専用で検索位置からの整数差。通常の相対セル参照とは起点が異なる。
- 範囲外・見出し重複・照合方法の誤りは検索前に検出する。`"first"` は最初の一致で止まり、`"unique"` は2件目の一致をエラーとする。結果が空でも未一致とは扱わない。`if_missing` の第2引数は同じ出力型の式に限り、未一致時だけ評価する。循環、権限や数値変換の失敗を代替値で隠さない。
- `exact` と `prefix` に加え、言語4で [`regex`](../../implement/table-functions.md#正規表現で探す式言語4) を使える。旧 `tblasrowhead` には `"unique"` を付ける。

### 旧版の列検索で行名を使う場合

**先頭行が見出しの表では、旧版の `mode=col` に付く `header:` を単純に文字列へ置き換えられない。** v0.2 の `crates/sousarc-workspace-query/src/directives/table_lookup.rs:69-78` では、行検索の列名は先頭行、列検索の行名は先頭データ列から探す。行名に使った列も列検索の対象。v0.3 の[見出し設定](../../../crates/ssdf/src/document/table.rs#L70)は1方向で、[位置の解決](../../../crates/ssdf/src/document/formula/grid.rs#L351)と[入力支援](../../../web/src/functions/tableExpressions.ts#L24)がこれに従う。

旧テストの `mode=col`、`search=header:Beryl`、`value=24`、`result=header:Mica` は「Beryl の行で 24 を含む列を探し、同じ列の Mica の値を返す」。結果は文字列の 18。`tblasrowhead` は結果の列が現在列に決まっているため、前述の `lookup_row` と `"unique"` で足りる。

| 試した指定 | 結果と移行上の注意 |
| --- | --- |
| 先頭行見出しで `lookup_column(table("people0000A"), row_name("Beryl"), "24", row_name("Mica")).text()` | v15 で18。並べ替え後も18。先頭列もデータとして検索できる |
| 先頭行見出しで `lookup_column(table("people0000A"), "Beryl", "24", "Mica").text()` | 「この方向に見出しがありません」。構文自体は有効。`if_missing` で解消できない |
| 番号で `lookup_column(table("people0000A"), 0, "24", 1).text()` | 初期値は 18。Beryl と Beryllium の行を入れ替えると検索が未一致になる |
| 先頭列を見出しに変更 | 名前で 18 を読めるが、従来の「年齢」列の名前指定が失敗し、「Beryl」自体も列検索の候補から外れる。[先頭列の既存試験](../../../crates/ssdf/tests/table_functions.rs#L113)はこの向きでの検索を検証している |
| 末尾に `row_index()` を入れた補助列「行番号」を追加 | `lookup_row` を2回使い、名前から求めた行番号を `lookup_column` に渡すと、並べ替え後も 18。ただし元の表にない「0」を探すと補助列に一致して「1」を返す。行集計の対象も増える |

**A4**　旧 `mode=column` または `col` の `search`・`result` に `header:` があり、先頭行が見出しなら [`row_name`](../../implement/table-functions.md#先頭列を行名に使う式言語4) で先頭データ列から一意な行を求める。重複・消失はエラー。見出しの向きは維持し、補助列も必要ない。

**A3**　旧正規表現は `crates/sousarc-workspace-query/src/directives/table_lookup.rs:205-233` でパターンを1,024文字、入れ子を32、コンパイル時のサイズと DFA の上限を各1 MiB に設定している。式言語4では同じ制限に加え、1回の評価でのコンパイル数と走査量にも[上限](../../implement/table-functions.md#正規表現で探す式言語4)を設けた。不正なパターンは未一致扱いにしない。[旧検索12例の再検証](verification.md#v15)を参照。

### 旧版の根拠

以下はすべて v0.2 のリポジトリ内パスと行番号。補完候補と、構文解析・評価で許される配置を区別した。

- 18候補と補完条件は `sousarc-static-doc/portal/markdown-editor/directive-registry.js:6-52`、16種の関数名・別名は `crates/sousarc-document/src/document/expression.rs:45-148`。文書種別の扱いは `crates/sousarc-workspace-query/src/directives.rs:62-80` で、本・ページ・タグは全機能、物語系は参照限定。
- 輸出・参照・パスは `crates/sousarc-workspace-query/src/directives/evaluation/calls.rs:38-98`。名前付き引数と引用符内の文字列は `crates/sousarc-document/src/document/expression/quote_tests.rs:122-148`。抜粋設定は `crates/sousarc-document/src/document/directive.rs:281-363`。目次は `crates/sousarc-document/src/document/directive.rs:698-705` から `crates/sousarc-document/src/document/outline_directive.rs:16-103` に分岐する。折りたたみの専用処理は `crates/sousarc-document/src/document/collapse.rs:160-205` と `crates/sousarc-document/src/document/collapse.rs:225-292`。
- 色は `crates/sousarc-document/src/document/color.rs:231-302`、名前付き色は `crates/sousarc-workspace-query/src/directives/colors.rs:1-8`。表設定は `crates/sousarc-document/src/document/table/settings.rs:73-145`。
- 表の引数と検索方法は `crates/sousarc-workspace-query/src/directives/table_query/authored.rs:7-93`。見出し座標と相対・絶対の区別は `crates/sousarc-workspace-query/src/directives/table_lookup.rs:69-78` と `crates/sousarc-workspace-query/src/directives/table_lookup.rs:152-193`。セル内の評価は `crates/sousarc-workspace-query/src/directives/evaluation/local_tables.rs:13-80`、見出し重複と検索は `crates/sousarc-workspace-query/src/directives/evaluation/tables.rs:39-165`、走査方向・符号付き差分は `crates/sousarc-workspace-query/src/directives/table_lookup.rs:69-91,197-234`。旧テスト `crates/sousarc-workspace-query/src/directives/expressions/tests.rs:213-307` で未一致時の代替と前方一致・正規表現の差を確認した。

### 旧テストの入力と期待値

以下は v0.2 のテストコードから読み取った期待値。表検索とセル内の操作は[対象を絞って再実行](verification.md#旧表検索の照合)した。新しい式エディタでは旧式を受け付けない。

- **輸出・参照**　子ページに `{{e:pipes|A|B}}` を置き、親で `{{r:sousarc:page:{child}|pipes}}` を読むと `A|B`。ここで `{child}` はテストが挿入する子ページのキー。別の参照結果の `**Beryl**` は着色しても太字にならない。`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:431-473`
- **スニペット**　`{{s:sousarc:page:target}}` は既定設定で解析され、整形後は `{{snippet:path="sousarc:page:target"}}`。リストの中に置いた入れ子のスニペットは配置エラー。`crates/sousarc-document/src/document/directive.rs:2035-2059`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:703-711`
- **目次・折りたたみ**　`{{index:default-open=0}}` と `{{index}}` の間に Alpha と Beta の見出しを置くと、生成 Markdown の Alpha 項目は2件、本文の見出しは計2件。`collapse-info` に `default_close=false` と `title="資料 | A"` を指定した例では初期状態が開き、表題は「資料 | A」、設定行は平文に現れない。`crates/sousarc-workspace-query/src/tests/document_index.rs:184-213`、`crates/sousarc-document/src/document/collapse/tests.rs:56-77`
- **色**　`{{colorstr:#eFeFeF|**髪色**と[リンク](https://example.com)}}` は色値が `#efefef` になり太字とリンクを保持。`{{colorpal:hsl(123 45% 67%)|named:髪の毛}}` は「髪の毛」を1件登録する。`crates/sousarc-document/src/document/color.rs:572-590`
- **パス・表の交点**　`{{tblref|pageid={{getuuid:./Beryl}}|tablename=プロフィール|row=0|col=1}}` は文字列「24」。別の表で取得値が `{{getuuid:./Missing}}` の場合はその文字列のまま返す。`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:125-160`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:311-359`
- **検索**　同じプロフィールで `tbllookup` の `search=0|value=Ber|offset=1|match=prefix` は「24」、`mode=column|search=0|value=24|offset=1` は「18」。未一致なら `ifnotfound=未登録` が返るが、一致先が空なら空文字。不正な検索条件は代替値で隠せない。`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:213-281`、`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:306-307`
- **設定**　`{{tblinfo|noheader=…}}` の `false` と `hidden` では次の行の `{{tblrownumb}}` は「0」、`true` なら「1」。`hidden` と `true` では見出し参照が `header_unavailable` になる。`crates/sousarc-workspace-query/src/directives/expressions/table_context_tests.rs:42-85`
- **セル内の7種**　列が「年度、備考、値」、行が「2024、first、3」「2025、second、式」の表で、右下の式を順に替える。`{{tblhead}}` は「値」、`{{tblrownumb}}` は「1」、`{{tblcolnumb}}` は「2」。`{{tblrefrow:-1}}` と `{{tblasrowhead:2024}}` は「3」、`{{tblrefcol:-1}}` と `{{tblascolhead:備考}}` は「second」、`{{tblrefcol:0|absolute}}` は「2025」。相対差0は循環、同名の列が2本なら `ambiguous_header`。旧テストの入れ子は8段まで成功、9段で `nesting_limit`。`crates/sousarc-workspace-query/src/directives/expressions/table_context_tests.rs:5-38`、`crates/sousarc-workspace-query/src/directives/expressions/table_context_tests.rs:87-109`、`crates/sousarc-workspace-query/src/directives/expressions/table_context_tests.rs:159-202`

## 受入例の提案

各例は独立に試す。表を指定しない例は冒頭の2行3列を使い、式は参照先と異なる位置に置く。

| 操作・入力 | 期待結果 |
| --- | --- |
| 通常セルに `{{tblhead}}` と `1 + 2` を貼り、保存して開く | 両方とも文字のまま。関数セルで `1 + 2` を確定した場合だけ 3。 |
| リンクと画像を含むセルで切り替えをキャンセル、次に確定して Undo | いずれも元の順序・装飾・画像に戻る。Redo 後に通常セルに戻すと式の原文だけが残る。 |
| 年齢の **24** にリンクと画像を追加し、`cell_ref(self, 0, 1).inner()` を表示 | 太字・リンク・画像を保持し、再編集時は式が開く。同じ参照の `.number()` は失敗する。 |
| Leader のセルに `cell_offset(0, -1).number() * 2` を設定し、Support のセルで式エディタを開き、同じ原文を貼って確定する | 上から 48、36。両方を `cell_ref(self, 0, 1).number() * 2` に替えると 48、48。 |
| `row_count(self)`、`column_count(self)`、`2 + 3 * 4 % 5`、`(2 + 3) * 4 % 5` | 順に 2、3、4、0。`"24" + 1` と `1 % 0` は確定不可。 |
| `cell_ref(self, 1, "年齢").number()` の確定後、列名を変更し、元に戻す | 見出しが見つからない旨を式の位置に表示。復元後は 18。 |
| 左上の式が右隣を参照する2セルを結合する、または別文書を経由して元セルに戻る | 循環を検出し停止。式を失わず、無関係のセルは表示できる。 |
| 別文書の年齢を更新して再取得し、次に閲覧権限を外して開き直す | 当初は更新値、権限喪失後は診断のみ。ブラウザとサーバーで同じ入力・権限なら値と診断が一致する。 |
| 輸入と取寄の対象を更新し、取寄の選択範囲を一意に追えなくする | 輸入は輸出 ID を追い、取寄は再選択を求める。取寄元に輸出を追加しない。 |

**未確認・要判断**　旧文書での各構文の使用頻度と変換可能な件数は未調査。式の一括貼付、別文書の表を直接指定する式は検討中。[実装済みの範囲と個別の着手条件](handoff.md)を参照。
