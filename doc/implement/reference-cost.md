# 文書参照の原文取得と展開の負荷

[文書参照](document-references.md)を **32 文書から計 128 か所** に挿入した例では、Rust で画面用原文を作るのに 115 µs、参照先 32 件の原文をまとめて JSON にするのに 292 µs かかった。展開 Markdown は 968 µs（原文の 3.4 倍）、展開した検索入力は 756 µs（原文の 7.3 倍）。閲覧画面では原文の受け渡しに絞り、展開処理はブラウザーで実行する。以下に共通処理の所要時間と、[認可やデータベースを含めた応答時間](#ローカル-https-での応答時間ms)を分けて示す。

## 再現手順

2026-12-21、基点 `57bd754`。Ubuntu 26.04.1 x86_64、Ryzen 7 9800X3D、rustc / Cargo 1.100.0、wasm-pack 0.15.2、wasm-bindgen 0.2.129、Node 24.22.1、npm 11.19.1。Rust と WASM はともに release。リポジトリ直下で、依存と WASM ツールのキャッシュがある状態で実行する。

```sh
npm --prefix web ci --offline --no-audit
CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=3 npm --prefix web run build:wasm
cargo build --offline --locked -j3 --release -p sousarc-ssdf --example reference_cost
/usr/bin/time -f 'Native peak RSS %M KiB' target/release/examples/reference_cost --web > target/reference-input.jsonl
/usr/bin/time -f 'Node peak RSS %M KiB' node web/tests/reference-cost.ts < target/reference-input.jsonl
```

[Rust の例](../../crates/ssdf/examples/reference_cost.rs)は計測表を標準エラーに出す。`--web` で利用側の MessagePack、参照先の原文と Rust の関数セル評価値を標準出力に書く。[Node 試験](../../web/tests/reference-cost.ts)が同じ入力を生成済み WASM に渡す。各処理は 50 回準備して 101 回の経過時間の中央値を採用。時間による合否判定は設けない。

## 入力とバイト数

利用側は SSDF v11 の見出しと参照のみ。[参照先の固定本文](../../crates/ssdf/tests/fixtures/reference-cost.json)を異なる文書 ID で用意し、各文書につき節の輸入、表の取寄、目次、見出しスニペットの 4 個を置く。「1 × 32」では同じ文書からこの 4 個を 32 回挿入する。取寄表の式は対象外の表にある 24 を 2 倍して 1 を足す。Rust の単独評価、展開 Markdown、検索入力、WASM の全取寄表で **49** を確認した。両環境で診断なし。

|別文書数 × 回数|挿入数|取得バッチ|利用側 Zstd|利用側 MessagePack|参照先 Zstd 合計|参照先 JSON|展開 Markdown|検索本文|WASM 結果 JSON|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|0|0|0|110|101|0|0|12|9|2|
|1|4|1|272|608|441|1,096|339|38|2,245|
|10|40|1|433|5,173|4,410|10,951|3,282|299|22,441|
|32|128|1|714|16,327|14,112|35,041|10,476|937|71,809|
|1 × 32|128|1|562|16,327|441|1,096|10,476|937|71,809|

取得バッチは空でない [needed](../../crates/ssdf/src/document/resolution.rs#L422) の回数。参照先はすべて直下にあり、同じ ID は 1 回だけ要求された。実際のブラウザーでは別途[版の再照合](../../web/src/references/sources.ts#L75)がある。参照先 JSON は固定版 `one` を含む配列のみで、0 件は取得なし。検索本文は展開後の `SearchText.text` の合計、WASM 結果は `results` を計測外で JSON 化した大きさ。文字列は UTF-8 で数えた。

## 処理時間の中央値（µs）

|別文書数 × 回数|画面原文|参照先原文|原文 MD|原文検索|解決のみ|復号込み解決|展開 MD|展開 annotated|展開検索|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|0|1.22|0.00|1.97|1.02|0.21|1.16|1.50|1.47|1.28|
|1|6.24|9.30|12.52|5.77|8.79|23.15|29.45|29.21|24.61|
|10|38.29|90.50|93.12|34.69|98.12|223.49|300.25|294.94|251.55|
|32|115.20|291.92|283.62|104.21|302.95|707.30|968.16|971.78|755.81|
|1 × 32|113.99|9.42|285.29|103.86|191.49|313.59|505.10|503.60|360.65|

各列を独立に計測した。入力の圧縮は事前に行い、保存バイト列をメモリから読む。

- [画面原文](../../crates/documents/src/api.rs#L198)は利用側の `unpack` と `encode`。[参照先原文](../../crates/documents/src/api/reference_sources.rs#L215)は各参照先の `unpack` と JSON への書き出し。双方とも解決器を呼ばない。
- 原文 MD は利用側の復号、JSON 値への変換と `external::render`。原文検索は復号と `searchable_nodes`。MD は外部メタデータを null に固定した。
- 解決のみは復号済みの各文書を共有し、毎回 [Resolver::new](../../crates/ssdf/src/document/resolution.rs#L359) → `needed` / `provide` → `finish` を実行。復号込み解決では利用側と要求された全参照先も毎回復号する。右端 3 列はこの復号込み解決から [markdown、annotated、searchable_nodes](../../crates/ssdf/src/document/resolution.rs#L128) のいずれかを生成するまでの総時間。検索は照合前、annotated は応答の JSON 化前まで。

|別文書数 × 回数|WASM 原文復号（µs）|WASM 参照表示（µs）|処理後の線形メモリ容量（バイト）|
|---|---:|---:|---:|
|0|4.17|7.50|2,031,616|
|1|14.54|97.12|2,031,616|
|10|102.10|521.95|2,097,152|
|32|192.96|1649.77|2,293,760|
|1 × 32|185.76|980.82|2,293,760|

Node では `decode('document', bytes)` と、復号済み原文からの [ReferenceSession](../../crates/ssdf/src/wasm/references.rs#L18) の生成・`step([])`・要求時の `step(sources)`・`free()` を別々に測った。0 件でも比較用にセッションを作る。参照表示には JS と WASM 間の変換を含む。WASM 初期化、試験入力の読込、Worker との通信、DOM 描画は含めない。

## ローカル HTTPS での応答時間（ms）

2026年12月21日、`57bd754` の両サーバーを release で起動した。[計測スクリプト](../../web/tests/reference-http-cost.ts#L58)がテスト用アカウントと Book を作る。テスト用の 32 文書と検索範囲を固定し、利用側の文書の挿入数だけを変えた。原文 Markdown は輸入した語と表の結果を含まず、展開時には両方が指定数だけ現れた。検索語「隊長は青葉」は通常 32 件、参照を置いて展開した場合は利用側を含む 33 件に一致した。

| 保存先 | 別文書数 × 回数 | 画面原文 | 一括原文 | 版照合 | 原文 MD | 展開 MD | 原文検索 | 展開検索 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Fjall | 0 | 0.99 | — | — | 1.14 | 1.33 | 3.87 | 4.88 |
| Fjall | 1 | 0.94 | 0.97 | 0.87 | 1.05 | 1.71 | 4.34 | 4.82 |
| Fjall | 10 | 1.00 | 1.29 | 0.90 | 1.22 | 5.31 | 4.25 | 5.18 |
| Fjall | 32 | 1.18 | 2.07 | 0.85 | 1.58 | 13.80 | 4.58 | 5.96 |
| Fjall | 1 × 32 | 1.08 | 0.93 | 0.81 | 1.32 | 2.26 | 4.47 | 5.21 |
| PostgreSQL | 0 | 1.10 | — | — | 1.81 | 2.18 | 5.37 | 5.77 |
| PostgreSQL | 1 | 0.98 | 1.34 | 1.06 | 1.67 | 3.08 | 5.66 | 6.01 |
| PostgreSQL | 10 | 1.09 | 1.80 | 1.20 | 1.83 | 11.77 | 5.26 | 6.34 |
| PostgreSQL | 32 | 1.39 | 3.00 | 1.28 | 1.89 | 32.34 | 5.39 | 6.55 |
| PostgreSQL | 1 × 32 | 1.26 | 1.31 | 1.08 | 1.78 | 3.77 | 5.51 | 6.76 |

- 画面原文・一括原文・版照合はブラウザーの Cookie で、それぞれ利用側の本文取得、参照先の `QUERY`、取得版の `QUERY` を独立に計測した。参照先 32 件では応答本文が順に 16,327、37,005、14 バイトだった。参照先が 1 文書なら、一括取得の応答は挿入数によらず 1,169 バイト。ヘッダーは含まず、圧縮を解いた後の値。
- Markdown と検索は読み取り可能な Book の PAT を使った。参照先 32 件で Markdown の応答本文は原文 4,028 バイト、展開 10,876 バイト。各欄は[2回の準備後、11回の逐次要求の中央値](../../web/tests/reference-http-cost.ts#L41)。クライアントが本文を読み終えるまでの時間で、認可、ストレージ、ローカル TLS と Playwright の処理を含む。
- この条件では、別文書を増やすと展開 Markdown の応答時間の伸びが大きい。同じ 128 か所でも元文書が 1 件なら 2.26〜3.77 ms、32 件なら 13.80〜32.34 ms だった。[外部取得](../../crates/content/src/external/resolution.rs#L77)では文書ごとに権限と版を確認する。閲覧画面では必要な原文だけをまとめて取得し、WASM で内容を組み立てる。転送量は参照先の本文全体の大きさに左右される。
- 各列の中央値を合算してもブラウザーで表示を終えるまでの時間にはならない。コールドスタート、遠隔 DB、画像本体、DOM 描画、同時アクセス時の分布は未計測。

### HTTPS 計測の再現手順

Playwright 用の Chromium を準備する。PostgreSQL は専用の試験 DB を使い、`SOUSARC_TEST_DATABASE_URL` にその接続先を設定する。リポジトリ直下から実行する。

```sh
export SOUSARC_ROOT_DIR="$PWD/target/reference-http"
cargo xtask dev-build --release --dest "$SOUSARC_ROOT_DIR"
node web/tests/reference-http-cost.ts fjall
node web/tests/reference-http-cost.ts postgresql
```

## 読み方と上限

- 32 文書を 1 文書の繰り返しに変えると参照先 JSON は約 1/32 になったが、表示結果は同じ 71,809 バイトで、WASM には約 1 ms 残った。[式の結果は文書ごとに共有](../../crates/ssdf/src/document/resolution.rs#L89)しても、[選択範囲は挿入位置ごとに複製](../../crates/ssdf/src/document/resolution/project.rs#L495)される。少数の文書から大きな範囲を繰り返し取り込む場合も、挿入数と出力量に注意が必要。
- [解決器の上限](../../crates/ssdf/src/document/resolution.rs#L29)は別文書 32 件、深さ 16、訪問 4,096 回。取得側は題名と本文の JSON 換算で計 16 MiB、[表示側](../../crates/ssdf/src/document/resolution/project.rs#L114)にも別に 16 MiB の予算がある。これはプロセスの使用メモリを制限する値ではない。
- 5 条件を通した最大 RSS は Rust 8,584 KiB、Node 141,864 KiB。試験データ、ランタイム、結果の保持も含む。線形メモリは同じ WASM インスタンスの `memory.buffer.byteLength` で、解放後も容量が残る。いずれも 1 要求の割当量を表さない。
- 短い同型本文、固定順、単一要求での測定。JIT、GC、CPU の負荷で変動する。多段の依存、大きな表、容量上限付近での時間と使用メモリは未測定。
