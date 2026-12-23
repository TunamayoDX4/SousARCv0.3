# 関数セルと参照の実行基盤

**2026年12月22日更新**　[本文関数と名前付き出力](../../implement/body-functions.md)をセルと同じ評価器で扱う。領域・出力のキーと型を検査し、本文とセルの依存を合わせて深さ・処理量・出力量を制限する。

**実装済み**　関数セルと本文関数は [Rust の専用パーサー](../../../crates/ssdf/src/document/formula/parser.rs#L127)と[型付きの評価器](../../../crates/ssdf/src/document/formula.rs#L1067)を使う。[式専用の Worker](../../../web/src/functions/formula.worker.ts#L10)は渡された原文だけを評価する。v13 以降は[参照を使える画面](../../../web/src/functions/useFormulaResults.ts#L15)で、[参照の Worker](../../../web/src/references/reference.worker.ts#L18)が表示と式の評価に必要な原文を取得する。winnow、jsep、Luau は当初の比較候補。ここに記録した試験用の処理を製品の評価器には取り込んでいない。

**文書の取得と出力**　ブラウザーとサーバーは[同じ解決器](../../../crates/ssdf/src/document/resolution.rs#L561)に認可済みの原文を渡す。単独の外部読取りでは[原文上で表示範囲を選択](../../../crates/ssdf/src/document/resolution.rs#L603)し、範囲外の表や本文関数も計算入力として使える。解決済みの一括出力では[選んだ文書ごとに全文を解決](../../../crates/documents/src/external/batch/inputs.rs#L83)する。[閲覧と検索の既定値](#閲覧と検索の既定値) ・ [一括出力の実装範囲](#一括出力の実装範囲) ・ [Rust・WASM・HTTP の実測](../../implement/reference-cost.md)

## 操作と実行対象

- WYSIWYGで通常セルを選び、式エディタで置き換わる内容と結果を確認して確定する。関数セルには式だけを保存する。キャンセルなら変更せず、確定後も1回のUndoで元の装飾・リンク・画像ごと戻す。「通常セルに戻す」では式の原文をテキストにする。
- Markdown の `{{…}}`、本文や通常セルに書いた式、貼り付けた文字列は実行しない。関数セルとインライン関数は数値・文字列・インライン列を返せる。ブロック関数では複数出力と箇条書きも使える。既存の表や節の表示には「参照」を使う。構文違反や既知の型違いは確定前に止め、参照先の変化などで後から失敗したら式を残し、その位置に理由を示す。
- 「参照」タブで見出し・節・表・連続ブロックのほか、表の行・矩形・実セル、段落や通常セル内の範囲、[本文関数の出力1件](../../implement/body-functions.md#別文書に1件だけ渡す)を輸出する。輸入は輸出IDをたどり、取寄は非輸出の範囲や要素を取寄側の文書に記録し、元文書を変更しない。どちらも再取得・開き直しで更新し、範囲を一意に特定できなければ再選択を促す。スニペット・目次もSSDFで扱う。旧 `export`・`reference` を式から呼ぶ経路は設けない。

## 既存実装から分かること

- v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` の `crates/sousarc-document/src/document/expression.rs:33-51` は式を既定8階層、最大64階層、4,096文字に制限し、輸出・参照を関数に含める。`crates/sousarc-workspace-query/src/directives/evaluation.rs:585-598` は評価中の出所と範囲を照合する。`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:364-396` は定義元の文脈と表の自己参照を検査する。上限と循環検出の考え方を引き継ぐ。
- v0.3 では [SSDF v10 の関数セル](../../../crates/ssdf/src/document.rs#L599)と[検証](../../../crates/ssdf/src/document/table.rs#L226)が加わり、式と通常の子要素の併存を拒む。v12 では[表の検索・集計](../../implement/table-functions.md)にも対応する。[Rust の直接評価](../../../crates/ssdf/src/document/formula.rs#L236)と[WASM 経由](../../../crates/ssdf/src/wasm.rs#L190)で同じ処理を使う。
- v0.3の検索は[ブラウザのWorker](../../../web/src/reader/bookSearch.worker.ts#L81)から[SSDFのWASM境界](../../../crates/ssdf/src/wasm.rs#L49)を経て、[サーバー](../../../crates/documents/src/search.rs#L433)と同じ `sousarc_search::run` を呼ぶ。[ネイティブの入力と出力](../../../web/tests/book-search-native.rs#L13)を[実際のWorkerと比較する試験](../../../web/tests/book-search.browser.ts#L170)がある。[展開検索](../../../web/src/reader/bookSearch.ts#L42)はサーバーで実施する。

## 候補の比較

2026年12月20日にContext7でRust、winnow、jsep、Luauの資料を調べ、以下の版の一次資料で確認した。依存量は実行用の直接依存とビルド構成で示す。下表に続いて、隔離した試験で確認した式の挙動と、ブラウザ用の配布ファイルの大きさを示す。実文書での速度・最大メモリは未計測。

| 候補と確認した依存 | 構文・評価・資源制御 | 共有と保守の判断 |
| --- | --- | --- |
| Rust専用パーサー。本体に実装済み、追加crateは0。調査環境の[Rust 1.100.0](https://github.com/rust-lang/rust/tree/1.100.0#license)は主にMIT・Apache-2.0 | 許可した字句だけを読み、優先順位を処理して型付きの後置命令を作る。評価は値のスタックを使う。スタックを伸ばす前に[桁あふれを検出する加算](https://doc.rust-lang.org/std/primitive.usize.html#method.checked_add)と上限検査を行える | WASMとネイティブで共有。採用済み。字句境界、エラー位置、優先順位の試験を自前で維持する |
| [winnow 1.0.5](https://github.com/winnow-rs/winnow/blob/v1.0.5/Cargo.toml#L143)、MIT、直接1 crate。単体の既定機能で追加の通常依存は0。[現行ロック](../../../Cargo.lock#L5466)には0.7.15と1.0.5があり後者にmemchrが付く | 字句や文法を組み合わせ、[入力末尾まで検査](https://github.com/winnow-rs/winnow/blob/v1.0.5/src/parser.rs#L62)できる。評価器は別途必要。分岐の再試行、再帰、構文木の確保を呼び出し側で制限する | Rustの両経路で共有可能。文字列の構文や分岐が増え、手書きのエラー処理が重複する時に再考。ロック済みでも直接依存の宣言と機能の確認が要る |
| [jsep 1.6.0](https://github.com/EricSmekens/jsep/blob/v1.6.0/package.json)、MIT、npm 1件、通常依存0、TS型定義あり | [演算子の削除と構文木の生成](https://github.com/EricSmekens/jsep/blob/v1.6.0/src/jsep.js#L114)が可能。評価器は別途必要。解析前に長さと入れ子を制限し、解析後に複数式、任意のプロパティ参照や呼び出しを拒む。Workerの停止も用意する | ブラウザで導入しやすい。ネイティブRustと共有するにはJS実行環境か別実装が要る。TS限定の試作、または両側がJSを使う場合に再考 |
| [Luau 0.751](https://github.com/luau-lang/luau/blob/0.751/README.md#L76)、MIT。[C++のCompilerとVM](https://github.com/luau-lang/luau/blob/0.751/CMakeLists.txt#L117)にAst・Bytecode・Commonなども伴う | コンパイラと評価用VMを含み、ループや関数も書ける。構文の絞り込みと公開機能の制限が要る。[割り込み](https://github.com/luau-lang/luau/blob/0.751/VM/include/lua.h#L623)と[専用アロケータ](https://github.com/luau-lang/luau/blob/0.751/VM/include/lua.h#L132)を組み込み、コンパイルやホスト処理も別に制限する。[サンドボックス](https://luau.org/sandbox/)だけでは時間・メモリを制限できない | 同じVMのソースを使えても、Rustとの接続とWeb用ビルドの保守が必要。利用者がスクリプトを書く要件と隔離環境が整う時に再考 |

### Luauのブラウザ経路

公式0.751の[リリース手順](https://github.com/luau-lang/luau/blob/0.751/.github/workflows/release.yml#L38)ではEmscriptenを使い、[Luau.Web](https://github.com/luau-lang/luau/blob/0.751/CMakeLists.txt#L364)がCompiler・VM・AnalysisとWASMを含むJSを生成する。[実行部](https://github.com/luau-lang/luau/blob/0.751/CLI/src/Web.cpp#L95)は成功時に値を印字し、[公開関数](https://github.com/luau-lang/luau/blob/0.751/CLI/src/Web.cpp#L183)はエラー文字列またはヌルを返す。インライン列の受け渡しと資源制限には専用の接続処理が要る。

別配布の[luau-web 1.5.1](https://github.com/xNasuni/luau-web/blob/365b3823d3a7cd2e5ed2ac820978bafe102dd4e9/package.json)はMIT、npm 1件、通常依存0。[JSPIとAsyncifyを切り替え](https://github.com/xNasuni/luau-web/blob/365b3823d3a7cd2e5ed2ac820978bafe102dd4e9/src/index.js#L1)、[非同期初期化とソースの読込み](https://github.com/xNasuni/luau-web/blob/365b3823d3a7cd2e5ed2ac820978bafe102dd4e9/src/index.d.ts#L37)を提供する。公開型からはCPU・メモリ上限の設定を確認できない。Context7で該当したのはLuau本体で、このパッケージは配布元のソースを確認した。同梱VMが公式0.751と同じ版かは確認できていない。

### 代表式を試した結果

製品から切り離し、決めた入力だけを使った。[検証手順と環境](verification.md#ライブラリの小規模な比較)も参照。

| 試したこと | 観測結果 | 判断 |
| --- | --- | --- |
| winnow 1.0.5 で `cell_ref(self, 0, 1).inner()` の形を認識 | Rust ネイティブと WASM で空白あり・なしを受理。負の絶対位置、余分な文字や呼び出し、桁あふれ、引数欠落を拒否 | 小さな文法を Rust で共有できる。値の評価や全構文の検証は別途必要 |
| jsep 1.6.0 の既定の構文木 | 代表式の外側は `CallExpression`。末尾に `a` を足しても `Compound` になり、`["inner"]()` での呼び出しや三項演算も受理 | 字句・構文木ともに検査が必要。許可した名前や数値の書式、メソッドの呼び方まで限定する |
| Luau 0.751 と luau-web 1.5.1 で `-7 % 3`、`7 % -3` | どちらも 2、−2。仕様案の −1、1 と異なる。公式VMは[商を負の無限大方向に丸める](https://github.com/luau-lang/luau/blob/0.751/VM/src/lnumutils.h#L78) | 剰余をそのまま委譲できない。ゼロ除算とゼロによる剰余でも `inf` と `nan` が出るため、式の診断へ変換する |
| luau-web の数値とテーブルの受け渡し | 3エンジンで JSPI と Asyncify の両方を確認。複数の数値は読めたが、`return {24,4}` の結果に直接 `JSON.stringify` を適用すると `TypeError` | VM の表は行内要素の配列として直接使えない。明示的な変換、要素の型・長さ・循環の検査が必要 |

配布ファイルの参考値は npm から展開した JS を個別に `gzip -9n` で圧縮して得たバイト数。jsep の `dist/jsep.min.js` は 3,457、luau-web の `src/index.js` は 2,059、さらに実行環境に応じて JSPI 版 298,113 または Asyncify 版 403,035 を読み込む。パーサー単体と VM 込みの差があり、同機能の実装サイズは比較していない。製品に組み込む前に既存の SSDF WASM に追加した差分と、読み込み・初回評価の時間を測る。

## 共有処理の入出力例

[式の評価](../../../crates/ssdf/src/document/formula.rs#L359)では、原稿内の表と関数領域を集め、セルと本文の出力間の依存を解決する。[参照の展開](../../../crates/ssdf/src/document/resolution.rs#L723)では追加で必要な文書 ID を呼出元へ返し、読取りが許可された原文だけを受け取る。通信・認証情報・ファイル操作は式に公開しない。本文関数は同じ表の情報を使い、基準セルを必要とする命令は許可しない。

| 入力 | 期待する出力 |
| --- | --- |
| 表の先頭に見出し行があり、最初のデータ行の2列目が太字の「赤」、リンク、画像。他のセルで `cell_ref(self, 0, 1).inner()` | 同じ順のインライン列。リンク先、画像の出所と装飾を保ち、結果のキーを元文書に書き戻さない |
| 同じ座標の内容が文字「12」で、別セルから `cell_ref(self, 0, 1).number() * 2 + 1` | 数値 `25`。末尾が `.text()` の参照だけなら文字列 `12`。後日「未定」に変われば数値化の失敗を示す |
| 文書 B の輸入が文書 A の輸出 ID を指し、A が未取得 | A の取得要求を返す。許可済みの A を渡すと、行・矩形などはブロック列、実セル・文中の範囲はインライン列を返す。配置と不一致なら `incompatible` |
| インライン関数で `list_of` を指定 | ブロック列のため確定を止める。保存後に別の式が参照する出力の型が変わった場合は式を保ち、その場に診断を出す |

`self` は定義元の表。見出し行または見出し列を除いたデータの行・列を0から数え、相対移動だけに `cell_offset` を使う。行数・列数、四則演算と剰余に加え、言語2では行・列検索、検索で未一致だったときだけ使う代替式と6種の範囲集計を扱う。言語3で名前付き出力の再利用と箇条書きの生成が加わる。許可した関数、引数の型と個数、戻り値に対する `.inner()`・`.text()`・`.number()` の適否を検査する。演算のためにインライン列を暗黙に数値化しない。

<a id="解決の順序と上限案"></a>
### 解決の順序と上限

**同じ Rust を二つの用途で使う。** [評価器](../../../crates/ssdf/src/document/formula.rs#L198)は1文書内の表と本文関数を集める。[検索と集計の索引](../../implement/table-function-cost.md)はその計算中だけ保持する。[参照解決器](../../../crates/ssdf/src/document/resolution.rs#L589)は挿入先と出力の用途から必要な文書を選び、呼出元が認可して渡した原文を使う。取り込む表に式があれば[その元文書内で評価](../../../crates/ssdf/src/document/resolution.rs#L148)する。これで参照先を連鎖して読める。式から別の文書の表を直接引く機能は未実装。通常セルに差し込んだ値は[依存する式へ渡し、文書とセルをまたぐ循環を止める](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L263)。

| 範囲 | 実装値と上限に達した場合 |
| --- | --- |
| 関数セルと本文関数 | [式は UTF-8 で4 KiB・命令256個・入れ子16段](../../../crates/ssdf/src/document/formula/parser.rs#L8)。[依存16段・処理10万ステップ・結果合計1 MiB](../../../crates/ssdf/src/document/formula.rs#L40)。[本文とセルの計算で上限を共有](../../../crates/ssdf/src/document/formula/body_tests.rs#L498)し、試算にも適用する |
| 文書参照 | [依存32文書・参照16段・構造48段・訪問4,096回](../../../crates/ssdf/src/document/resolution.rs#L31)。依存入力と生成する表示にそれぞれ16 MiB。収まらない枝は `limit` とし、[同じ要求内の小さな参照を残す](../../../web/tests/e2e/document-references.spec.ts#L133) |
| 展開検索 | [検索全体の上限](../../../crates/documents/src/search/projection.rs#L20)も適用。2,048訪問、16,384断片、本文ごとに1 MiB、全体8 MiB。打切りは `incomplete`。不完全な結果を[否定条件の一致にしない](../../../crates/documents/src/tests_search_resolved.rs#L346) |

一括出力は上の文書ごとの制限に加えて、[一度の要求で使える総量](#一括出力の実装範囲)も制限する。複数文書から同じ入力を読むたびに計上する。計算負荷は[参照の展開](../../implement/reference-cost.md)と[検索・集計で読むセル数と時間](../../implement/table-function-cost.md)を比較基準にする。

[失敗した検索・集計の再利用](../../../crates/ssdf/src/document/formula.rs#L700)でも、読んだ依存先の深さを呼出元へ加える。[循環時に繰り返す集計](../../../crates/ssdf/tests/table_aggregate.rs#L336)で他の式の処理量を使い切らないことも確認済み。A3・A4 の処理を足す場合は、先頭一致で読まなかった候補、実際に読んだエラー、同じ範囲の再利用を区別し、[直接走査との比較](../../../crates/ssdf/src/document/formula/differential_tests.rs#L39)を続ける。

### 参照内で計算に失敗した場合

[元文書内の式の評価](../../../crates/ssdf/src/document/formula.rs#L236)と[表示を作る処理](../../../crates/ssdf/src/document/resolution/project.rs#L324)で扱う情報の粒度が異なる。[同じ失敗を4か所で表示した結果](verification.md#表関数を使った参照の照合)から、C2 の点検では次を区別する。

| 確認先 | 取得できる情報 | 点検での使い方 |
| --- | --- | --- |
| 元文書の式評価 | [セルキー・出力キー](../../../crates/ssdf/src/document/formula.rs#L349)ごとの結果とエラー。未一致と重複を区別できる | 元文書を読める場合に、式や検索条件を修正する |
| ブラウザーの参照プレビュー | [表示単位の `issue`](../../../crates/ssdf/src/document/resolution.rs#L891)。表取得に成功した場合は内部の式が失敗してもこの欄は省略され得る | [単独で輸入する一覧の計算失敗](../../../web/tests/e2e/body-functions.spec.ts#L239)も挿入前に確認する。エラー文や空欄を解析して件数を推測しない |
| 共通 Rust の解決結果 | [挿入位置の診断と失敗した式](../../../crates/ssdf/src/document/resolution.rs#L224)を保持。計算入力ごとに[元の失敗原因](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L625)を保つ | [サーバーの Book 検査](../../../crates/documents/src/api/reference_health/scan.rs#L230)で問題が見える場所と元の式を区別。同じ挿入位置でも[失敗したセルが複数](../../../crates/documents/src/api/reference_health/tests.rs#L733)になる場合がある |

[版照合に失敗した場合](../../../web/src/functions/useFormulaResults.ts#L58)は、取得済みの値を破棄し、独立した式を原文で再計算する。単一セルの試算は失敗を伝える。`if_missing` は条件に合う行・列がない場合だけを扱う。輸出解除・取得不能は参照側の状態として通知する。参照内の計算失敗は、解決済みの正常なセルや無関係な文書の表示を妨げない。

## 取得と認可の分担

| 経路 | 原文と権限の扱い |
| --- | --- |
| 通常閲覧・編集 | 利用側の[本文 GET](../../../crates/documents/src/api.rs#L188)または編集中の原文と、[表示範囲に入った参照](../../../web/src/references/client.ts#L49)を使う。ブラウザーの [Worker](../../../web/src/references/reference.worker.ts#L17) が [WASM のセッション](../../../crates/ssdf/src/wasm/references.rs#L18)に原文を渡す |
| 依存文書の読取 | [ブラウザー専用 QUERY](../../../web/src/references/sources.ts#L11) は `/api/v1/reference-sources` に文書キーと残量を送り、[権威側でセッションと可視性を検査](../../../crates/documents/src/api/reference_sources.rs#L147)。読み取れない文書はキーだけ、容量超過は `limited: true`。画面に渡す前に[取得時の版を再照合](../../../web/src/references/sources.ts#L103)し、権限変更や版不一致を検知した表示は破棄。常時監視は行わない |
| 参照元・健全性 | [Web からの専用照会](../../../web/src/references/inspection.ts#L99)。サーバーで保存済み原文の直接利用を数え、Book の参照と全式を検査する。表示値の全文検索は使わない。[検査の上限と未確認](../../implement/reference-v13.md#参照元と-book-健全性の照会)を参照 |
| 単独の REST・MCP | [文書・節・ノードの閲覧形式を展開](../../../crates/content/src/external/resolution.rs#L8)。[残量を指定して依存先を読む](../../../crates/content/src/external/snapshot.rs#L145)。呼出元と委任の両方の範囲内で、[依存先から利用側の順に版を再照合](../../../crates/content/src/external/resolution.rs#L89)。画像には[出所の許可](../../../crates/content/src/external/tests/resolution/selection.rs#L268)も必要 |
| 一括取得 | [Web の ZIP と外部連携で対象選択・解決を共用](../../../crates/documents/src/external/batch.rs#L293)。保存済みの原文を使う。[出力対象とその参照先で失敗時の扱いが異なる](#一括出力の実装範囲) |
| 展開検索 | [用途を検索に限定](../../../crates/documents/src/search/projection/bodies.rs#L181)し、目次と診断を除く。ヒットを返す Book と、委任により参照先を読める Book は別条件。[Book の絞り込みと委任の試験](../../../crates/documents/src/tests_search_resolved.rs#L59) |
| 転送 | [復元用の原文と画像を収集](../../../crates/documents/src/mutations/portable/download.rs#L228)。参照指定と式を保存し、表示結果を本文へ固定しない |

<a id="明示解決を指定する場合の例"></a>
### 閲覧と検索の既定値

当初の案では、展開を明示しない限り追加の文書を取得しない想定だった。現在は [REST](../../../crates/content/src/external/resolution.rs#L8) と [MCP](../../../crates/content/src/mcp/presentation.rs#L53) が形式に応じて動作を決める。[検索の既定値](../../../crates/mcp/src/lib.rs#L127)は従来どおり原文。詳細は[外部連携の書式](../../implement/external-api.md#参照と関数セルを展開して読む)を参照。

| 用途 | 省略時の動作 | 指定例と結果 |
| --- | --- | --- |
| 文書・節・ノードの閲覧 | Markdown・HTML・平文・annotated は `resolved`。MCP の `json_markdown` も同様 | REST の `GET /api/v1/external/documents/{h}/export?part=node&node=totalCell0A&format=text` は[試料で `73`](../../../crates/content/src/external/tests/resolution/selection.rs#L251)。`&resolution=source` を加えると `result(…)` の式 |
| 出典と診断 | `annotated` では折りたたみの中を省く | MCP の `get_document` に `{"handle":"…","format":"annotated"}`。折りたたみ内だけの参照は[展開を指定したときだけ取得](../../../web/tests/e2e/external-api.spec.ts#L1020) |
| 原稿の構造 | `format=json` は原文。REST の[節取得は JSON が既定](../../../crates/content/src/external.rs#L285)。[`/nodes/{n}`](../../../crates/content/src/external.rs#L573) は構造を返す | 参照位置や式の正確なキーを読む。構造の JSON に [`resolution=resolved` は指定できない](../../../crates/content/src/external/tests/resolution.rs#L325) |
| 一括取得 | 有効な場合、文書ごとの Markdown は `resolved` | `"resolution":"source"` を指定すると式と参照位置を表示し、原稿の JSON も添える。参照先の追加取得は0件 |
| 詳細検索・REST・MCP | `source`。検索索引に計算結果を保存しない | 検索本文や `search` の引数に `"resolution":"resolved"` を加えると、[利用側の節・挿入位置](../../../crates/ssdf/src/document/resolution/project.rs#L50)が返る |

メタデータ、SSDF、編集には原文を使う。利用文書を読めても、参照先が読めなければその位置を利用不可として前の値や相手の名前を返さない。版の変更で HTTP 409 が返ったら古い結果を破棄し、読み直す。

<a id="一括出力で残る判断"></a>
### 一括出力の実装範囲

Web は [ZIP](../../../web/src/reader/documentExport.ts#L71)、REST は [JSON](../../../crates/content/src/external/batch.rs#L154)、MCP は [文書順の `content` と `structuredContent`](../../../crates/content/src/mcp/presentation.rs#L196) を返す。[有効化と再試行の手順](../../implement/document-export.md) ・ [実装後の照合](verification.md#文書の一括出力の実装後)

1. **対象の確定**　[権威サーバー](../../../crates/documents/src/external/batch.rs#L237)で起点と配下の Page、または個別に並べた文書の全件を検査する。対象に読めない文書があれば、残りの文書も返さない。選択外の依存先は別ファイルにしない。
2. **一度の要求に対する制限**　[256文書と入出力各32 MiB](../../../crates/model/src/external/batch.rs#L5)、[依存先を含む延べ2,048入力](../../../crates/documents/src/external/batch/inputs.rs#L31)。[ZIP の管理情報](../../../crates/documents/src/external/batch/output.rs#L160)も含める。MCP は[応答全体で8 MiB](../../../crates/mcp/src/lib.rs#L14)。生成時間は[60秒](../../../crates/documents/src/external/batch.rs#L32)、[権威プロセス全体4件、同一利用者1件](../../../crates/documents/src/external/batch.rs#L166)まで。
3. **解決時の診断**　輸出が消えた場合や参照先だけが読めない場合は、文書ごとに利用側の `node_handle` と `issue` を返す。[`strict: true` は最初の診断で中止](../../../crates/documents/src/external/batch.rs#L317)。原文指定では解決しないため、厳格指定を付けても参照切れの検査には使えない。
4. **受け渡し**　権限と世代を[生成前後](../../../crates/documents/src/external/batch.rs#L210)に照合し、[REST](../../../crates/content/src/external/batch.rs#L201) と [MCP](../../../crates/content/src/mcp.rs#L190) は応答を準備してから再確認する。失効や改版を検出したら破棄する。Web での[キャンセル](../../../web/src/reader/DocumentExportDialog.tsx#L71)は受け取りを止める。[進行中の計算](../../../crates/documents/src/external/batch.rs#L181)が終了するまで処理枠を使うことがある。

## 共通の比較試験案

同じSSDF、開始位置、許可別の取得応答、上限と期待値を一組にし、ネイティブとブラウザのWorkerに与える。期待値と各経路の結果を個別に検査し、値の型、インラインの順序と属性、診断の種類・範囲、取得した依存と打切り位置を突き合わせる。表示言語や時刻は比較に含めない。

- 上の入出力に加え、通常テキストの不実行、見出しなし・先頭列見出し、相対移動の範囲外、型違い、ゼロ除算、負数の剰余を検査する。
- 自己循環、文書間の循環、複数経路から同じ文書を読む場合、各上限の直前・一致・超過、大きな結果の繰返しを比較する。
- 外部読取りと一括出力の原文指定では依存取得0件、既定の閲覧形式では読める範囲だけを期待する。更新・削除・範囲の曖昧化、画像権限の差、途中の失効、別利用者への切替、一括出力の受取前の取消しで古い値が漏れないことを確かめる。

**TSで同じ結果を出す代案**　通常はTSから同じWASMを呼ぶ。WASMを使えない場合に限り、原文の字句を先に検査し、jsepの構文木から許可した形だけを取り出す。TS評価器でRustと同じ型規則と上限を適用する。JSの動的評価は使わない。数値は有限の倍精度、ゼロ除算とゼロによる剰余はエラー、負数の剰余は[商をゼロ方向に切り捨てる規則](https://tc39.es/ecma262/multipage/ecmascript-data-types-and-values.html#sec-numeric-types-number-remainder)で `-5 % 2` を `-1` とする案を比較する。

**両経路でそろえる規則**　[関数仕様案](functions.md)の十進数変換、有限の倍精度、画像の文字列化、結合セルの左上を合わせる。診断の範囲は式原文の UTF-8 バイト単位とし、UI で位置を変換する。本文の取寄で使う書記素単位の範囲と分ける。日本語や絵文字を含む同じ試験に合格するまでは代替経路を有効にしない。[構文解析候補を実際に WASM で試した範囲](verification.md)も参照。
