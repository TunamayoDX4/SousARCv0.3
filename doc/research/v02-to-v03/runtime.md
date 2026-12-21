# 関数セルと参照の実行基盤

**実装済み**　2026年12月21日現在、関数セルは [Rust の専用パーサー](../../../crates/ssdf/src/document/formula/parser.rs#L53)と[型付きの評価器](../../../crates/ssdf/src/document/formula.rs#L510)を使う。[ブラウザの Worker](../../../web/src/functions/formula.worker.ts#L10)が WASM で1文書を評価する。winnow、jsep、Luau は当初の比較候補。ここに記録した試験用の処理を製品の評価器には取り込んでいない。

**文書参照の実装後**　[共通の解決器](../../../crates/ssdf/src/document/resolution.rs#L422)に、認可した原文をブラウザーの Worker またはサーバーから渡す。[実装と上限](../../implement/document-references.md) ・ [Rust・WASM・HTTP の実測](../../implement/reference-cost.md)。以下の比較は実装前のもので、現在の REST・MCP の文書取得は `resolution=resolved` が指定された場合に限り、Markdown・annotated で展開する。一括出力は後続の検討対象。

## 操作と実行対象

- WYSIWYGで通常セルを選び、式エディタで置き換わる内容と結果を確認して確定する。関数セルには式だけを保存する。キャンセルなら変更せず、確定後も1回のUndoで元の装飾・リンク・画像ごと戻す。「通常セルに戻す」では式の原文をテキストにする。
- Markdownの `{{…}}`、本文や通常セルに書いた式、貼り付けた文字列は実行しない。明示した関数セルと、将来のインライン関数は数値・文字列・インライン列を返せる。外部の表や節を返せるのは将来のブロック関数だけとする。構文違反や既知の型違いは確定前に止め、参照先の変化などで後から失敗したら式を残し、その位置に理由を示す。
- 「参照」タブで行（段落内の選択範囲）またはブロックを輸出する。輸入は輸出IDをたどり、取寄は非輸出の範囲や要素を取寄側の文書に記録し、元文書を変更しない。どちらも再取得・開き直しで更新し、範囲を一意に特定できなければ再選択を促す。スニペット・目次もSSDFで扱う。旧 `export`・`reference` を式から呼ぶ経路は設けない。

## 既存実装から分かること

- v0.2 `e83d23b56a26c438b2436c1d40a625e4568b19c7` の `crates/sousarc-document/src/document/expression.rs:33-51` は式を既定8階層、最大64階層、4,096文字に制限し、輸出・参照を関数に含める。`crates/sousarc-workspace-query/src/directives/evaluation.rs:585-598` は評価中の出所と範囲を照合する。`crates/sousarc-workspace-query/src/directives/expressions/tests.rs:364-396` は定義元の文脈と表の自己参照を検査する。上限と循環検出の考え方を引き継ぐ。
- v0.3 では [SSDF v10 の関数セル](../../../crates/ssdf/src/document.rs#L556)と[検証](../../../crates/ssdf/src/document/table.rs#L225)が加わり、式と通常の子要素の併存を拒む。[Rust の直接評価](../../../crates/ssdf/src/document/formula.rs#L123)と[WASM 経由](../../../crates/ssdf/src/wasm.rs#L164)で同じ処理を使う。
- v0.3の検索は[ブラウザのWorker](../../../web/src/reader/bookSearch.worker.ts#L81)から[SSDFのWASM境界](../../../crates/ssdf/src/wasm.rs#L47)を経て、[サーバー](../../../crates/documents/src/search.rs#L411)と同じ `sousarc_search::run` を呼ぶ。[ネイティブの入力と出力](../../../web/tests/book-search-native.rs#L13)を[実際のWorkerと比較する試験](../../../web/tests/book-search.browser.ts#L170)がある。この分け方を式と参照にも使える。

## 候補の比較

2026年12月20日にContext7でRust、winnow、jsep、Luauの資料を調べ、以下の版の一次資料で確認した。依存量は実行用の直接依存とビルド構成で示す。下表に続いて、隔離した試験で確認した式の挙動と、ブラウザ用の配布ファイルの大きさを示す。実文書での速度・最大メモリは未計測。

| 候補と確認した依存 | 構文・評価・資源制御 | 共有と保守の判断 |
| --- | --- | --- |
| Rust専用パーサー。本体に実装済み、追加crateは0。調査環境の[Rust 1.100.0](https://github.com/rust-lang/rust/tree/1.100.0#license)は主にMIT・Apache-2.0 | 許可した字句だけを読み、優先順位を処理して型付きの後置命令を作る。評価は値のスタックを使う。スタックを伸ばす前に[桁あふれを検出する加算](https://doc.rust-lang.org/std/primitive.usize.html#method.checked_add)と上限検査を行える | WASMとネイティブで共有。採用済み。字句境界、エラー位置、優先順位の試験を自前で維持する |
| [winnow 1.0.5](https://github.com/winnow-rs/winnow/blob/v1.0.5/Cargo.toml#L143)、MIT、直接1 crate。単体の既定機能で追加の通常依存は0。[現行ロック](../../../Cargo.lock#L5465)には0.7.15と1.0.5があり後者にmemchrが付く | 字句や文法を組み合わせ、[入力末尾まで検査](https://github.com/winnow-rs/winnow/blob/v1.0.5/src/parser.rs#L62)できる。評価器は別途必要。分岐の再試行、再帰、構文木の確保を呼び出し側で制限する | Rustの両経路で共有可能。文字列の構文や分岐が増え、手書きのエラー処理が重複する時に再考。ロック済みでも直接依存の宣言と機能の確認が要る |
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

## 共有処理の入出力案

Rustには検証済みのSSDF、対象の文書・表・セルのキー、配置、式原文、処理上限を渡す。渡す文書は呼び出し側が読取りを許可したものに限る。戻り値は型付きの値、追加で必要な依存先、または診断（対象キー、式内のUTF-8バイト範囲、理由）とする。通信・認証情報・ファイル操作は式に公開しない。次の例は内部の受け渡しを示す。

| 入力 | 期待する出力 |
| --- | --- |
| 表の先頭に見出し行があり、最初のデータ行の2列目が太字の「赤」、リンク、画像。他のセルで `cell_ref(self, 0, 1).inner()` | 同じ順のインライン列。リンク先、画像の出所と装飾を保ち、結果のキーを元文書に書き戻さない |
| 同じ座標の内容が文字「12」で、別セルから `cell_ref(self, 0, 1).number() * 2 + 1` | 数値 `25`。末尾が `.text()` の参照だけなら文字列 `12`。後日「未定」に変われば数値化の失敗を示す |
| 文書Aの輸入が文書Bの輸出IDを指し、Bが未取得 | Bの取得要求を返す。許可済みのBを渡すと輸出範囲をBの文脈で解決し、行ならインライン列、ブロックならブロック列を返す |
| セルに外部の節を返す式を指定 | 配置と型の不一致で確定を止める。未取得のため判定できなかった場合は解決後に同じ検査を行う |

`self` は定義元の表。見出し行または見出し列を除いたデータの行・列を0から数え、相対移動だけに `cell_offset` を使う。計算は行数・列数、四則演算と剰余に限る。許可した関数、引数の型と個数、戻り値に対する `.inner()`・`.text()`・`.number()` の適否を検査する。演算のためにインライン列を暗黙に数値化しない。

### 解決の順序と上限案

1. 式全体を解析し、型と配置を検査する。乗除と剰余を加減より優先し、同順位は左から処理する案とする。参照用のSSDF要素は種類に応じて対象を特定する。目次は見出しの構造を読み、リンクの表示だけでリンク先の本文を展開しない。
2. 不足する文書のキーを呼び出し側へ返し、取得後に同じ評価を再開する。輸出IDと取寄の選択範囲は、取得した文書の要素キーと範囲に正規化する。曖昧な一致を近い別の文字列で補わない。
3. 1回の解決中は各文書の内容を固定する。文書キーと対象（表と実セルのキー、または要素キーと範囲）を明示的なスタックに積む。評価中の同じ対象へ戻れば循環とし、セルから自分への参照も、Aの輸入からBの取寄を経てAの同じ輸入に戻る場合も止める。完了済みの同じ対象は同じ文脈・権限で再利用できる。結合セルは実セルにそろえて比較する。
4. **単一文書の実装値**　[式は UTF-8 で4 KiB・命令256個・入れ子16段](../../../crates/ssdf/src/document/formula/parser.rs#L6)、[セル依存16段・処理10万ステップ・結果合計1 MiB](../../../crates/ssdf/src/document/formula.rs#L20)。[プレビュー](../../../crates/ssdf/src/document/formula.rs#L188)も先頭から同じ順序で処理量を計上する。**複数文書の案**　依存の深さ16、文書32件、取得本文合計16 MiBを仮置きし、文書単位で予算をリセットせず、再開・再試行・複製の分も累計する。
5. 受信中にバイト数を制限し、復号時のノード・文字列・一時領域も確保前に合計を検査する。上限超過時は以後の取得と展開を止め、途中の値を成功扱いしない。呼び出し側にも期限、同時実行枠と中断手段を置く。ブラウザはWorkerを破棄でき、サーバーは処理の区切りで中止を検査する。具体値は実文書での計測後に決める。

## 取得と認可の分担案

| 経路 | v0.3の現状 | 解決時の責務 |
| --- | --- | --- |
| 通常閲覧 | [読取API](../../../web/src/reader/api.ts#L36)は同一オリジンの資格情報で `GET /api/v1/documents/{key}` を使う。[サーバー](../../../crates/documents/src/api.rs#L182)は可視性を検査し本文をMessagePackで返す | ブラウザが依存ごとに既存APIで取得し、WASMに渡す。任意のURLは取得しない。再取得・開き直しで取り直し、画面やセッションが変われば古い応答と結果を破棄する。本文の応答だけで複数文書の同時点の版は保証できない |
| 権威サーバー | [経路別の認可](../../../crates/authority/src/external.rs#L46)、[許可範囲](../../../crates/documents/src/external.rs#L145)、[本文読取り](../../../crates/documents/src/external.rs#L562)、[期限と世代の照合](../../../crates/documents/src/external.rs#L391)を行う | 元の利用者と付与された権限で依存先ごとに読取り、範囲、失効、版を再検査する。輸出IDや取寄の指定自体に読取権を与えない。書込権限だけで読ませない |
| コンテンツ提供サーバー | [RESTの読取りと表示変換](../../../crates/content/src/external.rs#L340)、[MCPの呼出し](../../../crates/content/src/mcp.rs#L157)、[版照合後のキャッシュ利用](../../../crates/content/src/external/snapshot.rs#L102)がある | 外部REST・MCPで明示された場合だけ、元の経路の資格で権威サーバーから必要な文書を集め、共有Rustで解決し、要求形式へ変換する。応答前に全依存の権限と版を再照合し、変更時は結果を捨てる |
| 一括出力 | [SSDF書出しの準備](../../../crates/documents/src/mutations/portable/download.rs#L119)と[利用者に結びついた受け渡しの試験](../../../crates/documents/src/tests_portable.rs#L168)がある | 復元用のSSDFは原文を維持する。解決済みの出力を明示した場合だけ、出力ジョブが依頼者の権限で共有Rustを使う。依存文書全体を同梱しない。生成完了時と受取時に権限・版を再検査し、失効や変更があれば破棄する |

**原文と結果**　外部読取り・出力の既定では式と参照指定を原文のまま扱い、依存先を取りに行かない。明示解決時も原文を上書きせず、結果と診断を表示・出力用に分ける。検索索引や保存済みSSDFへ閲覧者ごとの値を混ぜない。

**権限の違い**　Aを読めてもBを読めない場合、Bの存在、名前、本文、取得経路や以前の値を結果・診断に出さず「参照できません」とする。読める範囲でのみ再選択を案内する。外部の[画像取得](../../../crates/content/src/external/images.rs#L79)には別の許可も必要で、画像を含む結果から権限外の画像や取得用URLを返さない。解決済みの値は要求内だけで再利用し、原文のキャッシュも利用者、許可ID、経路、権限、文書と版を区別する。既存の[権限別キャッシュ試験](../../../crates/content/src/external/tests.rs#L578)と[読取中の失効試験](../../../crates/documents/src/external/tests.rs#L815)を各依存先にも適用する。

### 明示解決を指定する場合の例

次は拡張候補であり、現行の [REST の入力型](../../../crates/content/src/external.rs#L250)と [MCP の引数](../../../crates/content/src/mcp/schema.rs#L169)には `resolution` がない。現行の [REST の書出し](../../../crates/content/src/external/operations.rs#L40)と [MCP の get_document](../../../crates/content/src/external/operations.rs#L240)は同じ表示変換を利用する。ここに共通の選択肢を設ける。

| 入口 | 依存先を展開する指定案 | 応答の扱い |
| --- | --- | --- |
| REST | `GET /api/v1/external/documents/{h}/export?format=annotated&resolution=resolved` | 読めた範囲の表示内容と、問題の起きた挿入位置・理由を返す |
| MCP | `get_document` の引数に `{"handle":"…","format":"annotated","resolution":"resolved"}` | REST と同じ結果を構造化して返す。画像許可は別に検査する |
| 一括出力 | 「表示内容を出力」を明示 | 解決できない箇所は出力前の確認一覧へ。既定は中断し、未確認の値で完成扱いにしない |

1. 省略時は `source`。復元用の `/ssdf`、転送ファイルと更新要求は原文だけを扱う。外部表示では式原文を通常の文字としてエスケープし、参照は種別と自文書内の挿入位置で示す。相手先の表示名などを補完しない。文書の所有者自身が書いた原文・識別子は、その文書の読者にも見える点を編集時に知らせる。
2. 最初は `resolved` を文書全体の `annotated` 表示だけに限定し、未対応の形式・部位や未知の値は入力エラーとする。根文書のアクセス失敗は従来の読取エラー。依存先だけの欠落は許可済みの挿入位置に共通の `unavailable` を返し、他の位置を表示できるようにする。決定済みの本文、診断、元文書を開くハンドルを混同しない。解決済みの複製には書き込み可能なノードIDを発行しない。
3. 取得中に許可や文書の版が変化したら応答全体を破棄する。再検査後の新しい要求で解決し直す。元文書の `expected_revision` が一致しても依存先が同じ版とは限らない。依存する版の一覧は内部で管理し、読めない文書の一覧や件数を返さない。
4. SSDF の参照要素と式を解決してから表示用の装飾位置を生成する。元の本文の位置を展開後に流用しない。同じ節を2回挿した場合も挿入位置ごとに識別し、画像とリンクは定義元の文脈で解決する。画像を読めない呼出元にはリンクも渡さない。

## 共通の比較試験案

同じSSDF、開始位置、許可別の取得応答、上限と期待値を一組にし、ネイティブとブラウザのWorkerに与える。期待値と各経路の結果を個別に検査し、値の型、インラインの順序と属性、診断の種類・範囲、取得した依存と打切り位置を突き合わせる。表示言語や時刻は比較に含めない。

- 上の入出力に加え、通常テキストの不実行、見出しなし・先頭列見出し、相対移動の範囲外、型違い、ゼロ除算、負数の剰余を検査する。
- 自己循環、文書間の循環、複数経路から同じ文書を読む場合、各上限の直前・一致・超過、大きな結果の繰返しを比較する。
- 外部読取りと出力の既定では依存取得0件、明示解決では読める範囲だけを期待する。更新・削除・範囲の曖昧化、画像権限の差、途中の失効、別利用者への切替、一括出力の受取前の取消しで古い値が漏れないことを確かめる。

**TSで同じ結果を出す代案**　通常はTSから同じWASMを呼ぶ。WASMを使えない場合に限り、原文の字句を先に検査し、jsepの構文木から許可した形だけを取り出す。TS評価器でRustと同じ型規則と上限を適用する。JSの動的評価は使わない。数値は有限の倍精度、ゼロ除算とゼロによる剰余はエラー、負数の剰余は[商をゼロ方向に切り捨てる規則](https://tc39.es/ecma262/multipage/ecmascript-data-types-and-values.html#sec-numeric-types-number-remainder)で `-5 % 2` を `-1` とする案を比較する。

**両経路でそろえる規則**　[関数仕様案](functions.md)の十進数変換、有限の倍精度、画像の文字列化、結合セルの左上を合わせる。診断の範囲は式原文の UTF-8 バイト単位とし、UI で位置を変換する。本文の取寄で使う書記素単位の範囲と分ける。日本語や絵文字を含む同じ試験に合格するまでは代替経路を有効にしない。[構文解析候補を実際に WASM で試した範囲](verification.md)も参照。
