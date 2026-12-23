# SSDF の抜粋範囲と挿入位置の検査

基点 `4c856935d9166cb69adcde39d7223962e85c918f`。対象は[既知1](../README.md#nested)、[既知3](../README.md#depth)、[非表示セルの判断](../README.md#L76)。以下は調査と設計案で、製品は未変更。

**提案の要点**　式が選んだ原稿の範囲を保持し、どこまで読むか、そこへ置けるかを利用箇所ごとに解決する。見えているセルの計算には元表全体を使えるようにする。抜粋に使わないセル単独の失敗は、その抜粋の厳格出力を止めない。

## 追試の条件

- 基点の `Cargo.toml`、`Cargo.lock`、`crates/` を子 worktree 内の一時ディレクトリに複製した。[既存の補助関数](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L5)で v15 文書を組み、一時コピーの同じテストモジュールに観測用7本を追加した。
- コピー直下で `CARGO_TARGET_DIR="$PWD/target" CARGO_BUILD_JOBS=2 CARGO_PROFILE_TEST_DEBUG=0 CARGO_INCREMENTAL=0 cargo test --offline --locked -p sousarc-ssdf --lib document::resolution::tests -- --nocapture --test-threads=1`。既存64件成功、観測用7本完走。先に実行した `partial` 42件は既存64件に含む。観測用は現象を記録するもので、修正後の期待値を満たした件数には含めない。
- 以下の A〜D は [id(1)〜id(4)](../../../../../crates/ssdf/src/document/resolution/tests.rs#L11)。各文書のルート節は `key(0)`。入力ごとに新しい Resolver を作り、`needed()` が空になるまで[要求された文書だけを提供](../../../../../crates/ssdf/src/document/resolution/tests.rs#L166)した。「取得不能」は要求された D に `provide(id(4), None)` を返す操作。要求数は HTTP 通信回数を表さない。
- 全文は `for_output(Full) → finish()` の Markdown と診断、検索は `Search` と `searchable_nodes()`、プレビューは `preview → step().results`、計算・試算は `calculation → step().evaluation` を調べた。後二者は [WASM が呼ぶ Rust の入口](../../../../../crates/ssdf/src/wasm/references.rs#L37)を直接実行した。

## 既知1の観測と追加例

[4文書の最小例](../verification.md#L79)で A に B 全体の抜粋、B に C のルート節、C に「本文C」と D 全体の抜粋を置く。D の見出しを「題D」、本文を「朝焼けD」にした。B のみ次の2経路を切り替えた。

以下の「通常」と「式」は上記のテストモジュールで次のように作れる。キー番号は [key(n)](../../../../../crates/ssdf/src/document/resolution/tests.rs#L133) で符号化する。

```rust
let normal = retrieve(1, 3, "section", 0);
let fx = block(vec![output(7, "blocks", "selected().blocks()", normal["ref"].clone())]);
let snippet = |d| node(1, json!({"kind":"snippet", "document":id(d)}));
let a = manuscript(vec![snippet(2)]);
let c = manuscript(vec![paragraph(4, "本文C"), snippet(4)]);
// B は manuscript(vec![normal]) または manuscript(vec![fx])
```

既定の行数で通常は B、C のみ、式は B、C、D を要求。式だけで D の見出しと本文がプレビューと全文に現れ、展開検索の A の挿入位置にも「朝焼けD」が入った。C の節を輸出し、B の取寄指定をその輸出 ID の輸入に替えても、全文で同じ差が出た。

| A の変更、または C 末尾の変更 | 通常の全文 | 式の全文 |
| --- | --- | --- |
| `lines=1` | B だけ要求 | 同左 |
| `lines=2 / 3` | B、C。2行は C 見出しまで、3行は「本文C」まで | D も要求。2行では D の文字はなく、3行では「本文C…」 |
| `lines=4 / 5` | D は要求しない | 4行で「題D…」、5行で「朝焼けD…」まで出る |
| 行数既定、D を取得不能にする | 本文Cが残り診断なし | A の抜粋に `Unavailable`。B 見出しと出典だけ残る |
| C 末尾を `{kind:"index",document:id(4)}` にする | D の要求なし | D を要求。通常の行数では目次の文字は出ない。取得不能なら上と同様に本文Cも消える |

**目次の対照**　式経由でも `Purpose::Search` は目次の D を要求しなかった。`Annotated { expand_collapses: false }` では要求した。内側のスニペットでは3目的とも D を要求した。目次が表示されないことだけでは依存の混入を検出できない。

**同じ式を複数箇所で使用**　A に B の抜粋と B 節の通常取寄を並べ、順序も反転した。D は1回要求。全文の `searchable_nodes()` で「朝焼けD」は通常経由で取寄側に1件、式経由で両方の挿入キーに各1件。片側に正当な要求があるため要求総数だけでは差が消える。

さらに B の領域8・出力9で `result("AAAAAAAAAAY", "AAAAAAAAAAc", "blocks")`（領域6・出力7）を再掲し、9だけを輸出した。A に B 全体の抜粋と9の輸入を並べると、順序によらず Markdown に「朝焼けD」が抜粋2回、輸入1回。D を取得不能にすると両位置に診断が出た。権限外の本文が返る現象は確認していない。

### 根因

1. [抜粋](../../../../../crates/ssdf/src/document/resolution/snippet.rs#L286)は葉ごとに残り行数を渡す。[通常参照](../../../../../crates/ssdf/src/document/resolution/project.rs#L789)は `context.excerpt` を継承し、[内側の目次とスニペットを省く](../../../../../crates/ssdf/src/document/resolution.rs#L59)。目的が Search なら全文でも目次を省く。
2. [外部入力の処理](../../../../../crates/ssdf/src/document/resolution/inline.rs#L85)は出力キー・参照指定・ブロックかどうかを受け、抜粋の残量を受け取らない。[Render::selected](../../../../../crates/ssdf/src/document/resolution/project.rs#L258) は一時的な Render で `reference(..., None, 1)` を呼び、内側まで展開する。[未取得なら追加要求](../../../../../crates/ssdf/src/document/resolution/project.rs#L880)し、最初の診断を選択全体の失敗にする。この時点で本文Cも失われる。
3. [式のブロック値](../../../../../crates/ssdf/src/document/formula.rs#L229)には展開済みノード、相対深さ、検索除外キーが残る。[result()](../../../../../crates/ssdf/src/document/formula.rs#L1098) はその値を再利用する。最終段の文字列や検索結果を削っても、要求・診断・複製費用は既に発生している。順序で結果が変わるキャッシュ破損は今回観測していない。

## 非表示セルと行・文字の境界

表の追試は22条件を5経路で実行した。A が B の表を直接抜粋する経路と、A が B 全体を抜粋し B が C の表または節を通常・式で選ぶ4経路。表はキー10、見出し設定なし、欠けたセルなし。以下の `L` は直接指定の行数で、B 経由は B 見出しの分だけ `lines=L+1`。節選択ではさらに C 見出しが1行使う。

| 変更と対照 | 実測した挙動 |
| --- | --- |
| 1行、末尾だけ `1 / 0`、他は「Z」、L=10 | 末尾が8列目なら全経路で診断。9列目なら直接・通常は8列を残して診断なし。式は表が消え `Formula` |
| 1列、末尾だけ同じ失敗、L=10 | 5行目は直接・通常で診断なし。`first_row` を指定すると5行目は診断あり、6行目はなし。式は全条件で診断あり |
| 1列2行を「AB」と `1 / 0`、`chars=2` | 直接と通常の表選択は L=1、2 とも「A…」。診断は L=2 だけ。式の表選択は両方とも診断が出て表が消えた |
| 上の2セルを横に並べる。L=2、`chars=2` | 直接・通常で「AB」と空セルが残り診断あり。後者を D の取得不能なセル参照に替えると D を要求し `Unavailable` |
| 1列2行、L=2、`chars=3`、通常の節選択 | C 見出しで1行を消費し、表は1行「AB…」のみ。それでも2行目の `1 / 0` が診断に入った |
| B の表選択を A で `lines=2,3` の2か所に抜粋。`chars=360` | 通常は長い側だけ、式は両側に診断。配置順を反転しても同じ |

**必要な非表示セルの対照**　9列目を [cell_read(51,4,14)](../../../../../crates/ssdf/src/document/resolution/tests/partial.rs#L182) にし、D の表10のセル14を `3 * 5` にする。先頭が「Z」なら直接・通常は D を要求せず、式は要求し D が取得不能なら表も消える。先頭を `cell_ref(self, 0, 8).number() + 1` にすると全経路で D が必要になり、成功時16、取得不能時は全経路に診断が出た。

**表以外の対照**　C を段落「AB」と D 節の通常取寄に変更し、A を `lines=3, chars=2` にした。D を取得不能にすると、B が通常取寄でも「A…」の先にある D を要求し診断が残る。式では「A…」も消える。C の2要素を B に直接置く対照では `lines=6, chars=2` で後続を要求せず、3字に広げると要求した。

**容量の対照**　C を ASCII の x だけの1段落とし `lines=3, chars=2`。1,024字なら両経路で「x…」、1,048,576字なら通常は「x…」、式は「計算結果の容量が 1 MiB を超えています」。[式の予約量](../../../../../crates/ssdf/src/document/formula.rs#L735)には符号化したブロック全体が入る。式の上限に由来する差で、これを上限の不具合とは判定しない。

### 原因と判断案

[表の Window](../../../../../crates/ssdf/src/document/resolution/snippet.rs#L19) は残り行数と論理8列、本文4行、先頭見出しを扱う。[対象式の収集](../../../../../crates/ssdf/src/document/resolution/project.rs#L191)と[展開](../../../../../crates/ssdf/src/document/resolution/project.rs#L569)はこの枠を使う。通常の節も[先に一括複製・展開](../../../../../crates/ssdf/src/document/resolution/project.rs#L1048)するため、途中の見出し分を各表の枠から引けない。[最終整形](../../../../../crates/ssdf/src/document/resolution/snippet.rs#L558)で初めて更新済みの行数と節・全体の残り文字数が効く。

**採否を決める契約案**　表示枠に入った処理の失敗と、その処理が実際に読んだ依存の失敗を厳格中止の対象にする。開始時に行・列・文字枠が尽きたセル単独の失敗は対象外。枠内の式が失敗して空欄になった場合は診断を残す。失敗後の文字列が空かどうかで判定すると表示対象だった失敗も隠れる。

- [現行仕様](../../../../implement/reference-v13.md#L20)は残量が未確定なら後続候補の取得を許す。取得した候補は版・権限照合に含め、出力診断は実際の利用範囲から確定する。抑止が確定した内側の目次・抜粋と、必要性が未確定な候補を区別する。
- [厳格一括出力](../../../../../crates/documents/src/external/batch.rs#L317)は最初の診断で422になる。この案で一部の422が成功に変わる。元文書を直接開いた場合や[全式を対象にする Book 検査](../../../../implement/reference-v13.md#L16)では元のエラーを維持する。式で選んだ表の**表示対象**に失敗がある場合の表全体の扱いは、当面現行の失敗処理を保つ。

## 既知3の観測と追加例

[14文書の入力](../verification.md#L75)を使用。文書2〜12は引用2段、13は1段で次のルート節を取寄し、8だけ式にする。14は段落「深さの境界」。1は同じ式を直下または引用1段内に置く。別の対照では1と8をともに通常取寄にし、式を一切使わなかった。

| 文書1の位置 | 全文 | 式の通常計算・同じ式で試算 | 全段通常取寄での参照プレビュー |
| --- | --- | --- | --- |
| 直下、48段 | 両構成で終点を表示 | ともに表示 | 表示 |
| 引用内、49段 | 両構成で終点なし。式は出力7、全段通常は参照1に `Limit` | ともに表示 | 表示 |

全条件で文書2〜14を要求した。通常参照もずれるため式の評価だけを直すと取り残す。[既存のプレビュー試験](../../../../../crates/ssdf/src/document/resolution/tests.rs#L931)は文書13側の引用数を変え、最初の参照は直下に固定している。

**同一値を深さ違いで配置**　文書1に出力7とその再掲9、独立段落を並べ、7または9だけを引用で包んだ。全文は深い側だけ `Limit`、終点は1回、独立段落も残った。通常計算は両方成功し、各キーを個別に試算しても指定した側が成功した。7の配置失敗を式の値に書き戻すと、浅い9まで失う。

### 根因

- 全文はルート0から[節・引用とリスト項目](../../../../../crates/ssdf/src/document/resolution/project.rs#L534)をたどり、[通常参照は次の深さ、式は親の深さ](../../../../../crates/ssdf/src/document/resolution/project.rs#L766)を渡す。式では[親の深さ＋選択の相対最大深さ](../../../../../crates/ssdf/src/document/resolution/project.rs#L472)を判定する。上の48は先頭の参照1、後続12回の節と参照で24、引用23の合計。
- [計算・試算](../../../../../crates/ssdf/src/document/resolution.rs#L739)は評価直後に返る。[相対深さ](../../../../../crates/ssdf/src/document/formula.rs#L234)はシリアライズされない。[通常プレビュー](../../../../../crates/ssdf/src/document/resolution/project.rs#L399)は初回の参照深さを1に固定する。どちらも文書1側の引用を計上できていない。

## 実装への引き渡し案

1. **値と配置を別の型にする。** 内部の `BlockValue` を `Generated`（箇条書きなど）と `Selected`（原稿の所有者、出力キー、取寄・輸入指定を持つ解決前の範囲）に分ける。式の型・選択の適合性を検査し、[式のキャッシュ](../../../../../crates/ssdf/src/document/formula.rs#L1069)と `result()` は同じ範囲を共有する。新しい型を SSDF に保存しない。
2. **配置時に範囲を展開する。** `RenderSite` に挿入キー・節、構造深さ、目的、`Whole | Excerpt(&mut Cursor)` を必須で持たせる。`Cursor` は残り行数、出典を予約した全体字数、節字数を管理する。通常参照と選択式が同じ処理を呼び、[見出しでの節枠更新](../../../../../crates/ssdf/src/document/resolution/snippet.rs#L415)や省略記号も一度だけ反映する。抜粋済みの表示コピーを式に返さない。
3. **要求前に絞る。** [先読み](../../../../../crates/ssdf/src/document/resolution.rs#L415)と後発要求に同じ除外規則を適用する。未確定の残量は候補として扱う。複数の抜粋を[現行の真偽値だけ](../../../../../crates/ssdf/src/document/resolution.rs#L337)で同一視して表示結果を共有しない。別の挿入で読み込み済みの D も、除外した枝では使わない。
4. **必要な評価だけ確定する。** 節を複製してから切る経路も、抜粋中は見出し・出力・表の論理セル順に進める。セルに入る前に枠を判定し、必要な式は元の座標で評価する。同じ評価単位の計算量とキャッシュを保持し、セルごとに予算を初期化しない。失敗は挿入位置と原因を保って記録する。
5. **上限と循環の検査を維持する。** 遅延展開の間も[所有者と原キーの経路](../../../../../crates/ssdf/src/document/resolution/inline.rs#L99)を保持し、訪問・複製費用を共有する。式の1 MiB 枠には、解決したブロックの符号化量を[既存の出力順に再掲分も含めて計上](../../../../../crates/ssdf/src/document/formula/body_tests.rs#L498)する。全文で既存の上限を緩めない。抜粋だけの予約量をどこまで減らすかは別途決める。
6. **位置の検査を共通化する。** Rust で下書きの原キーから親の構造深さを一度収集する。通常参照は親＋1、選択式は親＋相対深さを境界48で検査する。参照の訪問深さ16、式の依存深さ16とは別の型にする。リストでは項目の1段も含める。全文・参照プレビュー・計算・試算で同じ規則を使う。
7. **表示だけを返す。** 配置済みの値から[現行の Web 表示形式](../../../../../web/src/functions/values.ts#L4)を作り、[試算対象だけを返す契約](../../../../../crates/ssdf/src/document/formula.rs#L548)を守る。参照挿入時は[挿入予定の下書き](../../../../../web/src/editor/ReferenceDialog.tsx#L274)を使う。[原稿にない仮キー](../../../../../crates/ssdf/src/document/resolution.rs#L295)は位置未確定として区別し、確定前に実際の位置で再検査する。

Web への返却案では、配置失敗のキーは表示値を省き、`evaluation.placementIssues?.[key]` に `limit` を入れる。[描画](../../../../../web/src/reader/DocumentBlocks.tsx#L68)は値の欠落を判定する前にこれを読み、[確定処理](../../../../../web/src/editor/bodyFunctions.ts#L44)は試算位置での失敗を扱う。通常の式エラーに変換すると[式中の誤った文字を選ぶ操作](../../../../../web/src/editor/FormulaForm.tsx#L93)まで出る。既存の原稿の読込・保存検証に外部依存を導入しない。

式に一律 `Some(lines)` を渡すだけでは文字枠と位置を扱えない。全文を先に解決してから切ると余分な要求が残る。元表を8列で切ると16の対照が壊れる。ブラウザーだけで深さを数え直すと原稿と展開後の構造が食い違う。

## 次に追加する回帰試験と期待値

| 追加先 | 固定する結果 |
| --- | --- |
| [選択式](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L405) | 抜粋だけなら内側の目次・抜粋とも D 要求0、本文Cを維持、診断0、D の検索一致0。B 単体では D を維持し出典は検索対象外。抜粋＋再掲9の輸入では D は輸入側だけに1回、取得不能の診断も輸入側だけ。順序反転も同じ |
| [表と行の抜粋](../../../../../crates/ssdf/src/document/resolution/tests/partial.rs#L506) | 判断案採用時は9列目、見出しなし5行目、見出しあり6行目、文字枠消費後の単独失敗で診断0、厳格成功。8列目・見出しあり5行目の失敗、先頭から必要な9列目の取得不能は診断あり、厳格422。結合セルとダミー列も含める |
| [構造深さ](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L451)・[WASM](../../../../../crates/ssdf/tests/wasm.cjs#L682) | 48段は終点表示、49段は全経路で深い位置のみ上限。7と9の位置交換、通常だけの鎖、引用をリスト項目に替えた同じ深さ、下書きで移動した同じキーを検査。独立した値と浅い再掲を保ち、厳格時だけ全体中止 |
| [画像の所有者](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L265)・[参照段数](../../../../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L372) | 再掲ごとに表示キーを振り直し、画像は元文書と原キーに対応付ける。16回の文書参照は成功、17回目を要求せず上限。循環は該当の枝だけで停止 |

この担当の単独試験で未確認なのは新しい追加例の実ブラウザー・通信・配布物、容量の扱いを変えた場合の負荷、実装後の挙動。既知例の HTTPS・REST・MCP の記録は[前回の検証](../verification.md#L69)を参照。追加例の422は厳格判定のコードに基づく予測である。

親による[実画面・ZIP の追加確認](verification.md#既知の条件の追試)では、内側の文書が存在しない場合の422と、通常取寄の49段での表示差を再現した。
