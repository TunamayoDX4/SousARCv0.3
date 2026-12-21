# 文書参照の原文取得と展開の負荷

[文書参照](document-references.md)を **32 文書から計 128 か所** に挿入した例では、Rust で利用側の画面用原文を作るのに 113 µs、参照先 32 件の原文をまとめて JSON にするのに 290 µs かかった。毎回 Rust で展開まで行うと、Markdown は 953 µs（原文 Markdown の 3.4 倍）、検索入力は 736 µs（原文検索入力の 7.1 倍）。この条件では、通常表示に原文を渡すことで、サーバー側で毎回表示内容を組み立てる負荷を省ける。以下は共用コアのローカル計測で、通信や認可を含む応答時間は分からない。

## 再現手順

2026-12-21、基点 `66b02b8c7c8ebf7ffd5bb727b7e7ce907460a9e7`。Ubuntu 26.04.1 x86_64、Ryzen 7 9800X3D、rustc / Cargo 1.100.0、wasm-pack 0.15.2、wasm-bindgen 0.2.129、Node 24.22.1、npm 11.19.1。Rust と WASM はともに release。リポジトリ直下で、依存と WASM ツールのキャッシュがある状態で実行する。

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

取得バッチは空でない [needed](../../crates/ssdf/src/document/resolution.rs#L425) の回数。参照先はすべて直下にあり、同じ ID は 1 回だけ要求された。実際のブラウザーでは別途[版の再照合](../../web/src/references/sources.ts#L79)がある。参照先 JSON は固定版 `one` を含む配列のみで、0 件は取得なし。検索本文は展開後の `SearchText.text` の合計、WASM 結果は `results` を計測外で JSON 化した大きさ。文字列は UTF-8 で数えた。

## 処理時間の中央値（µs）

|別文書数 × 回数|画面原文|参照先原文|原文 MD|原文検索|解決のみ|復号込み解決|展開 MD|展開 annotated|展開検索|
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|0|1.23|0|1.94|1.04|0.19|1.17|1.48|1.46|1.30|
|1|6.23|9.26|12.40|5.76|8.43|22.62|28.77|28.76|24.15|
|10|37.50|90.90|92.42|33.55|95.33|220.54|280.90|281.26|235.09|
|32|112.93|290.06|281.03|103.04|293.02|684.96|952.63|957.20|735.68|
|1 × 32|111.17|9.32|280.54|102.19|219.41|337.07|540.67|533.25|384.26|

各列を独立に計測した。入力の圧縮は事前に行い、保存バイト列をメモリから読む。

- [画面原文](../../crates/documents/src/api.rs#L198)は利用側の `unpack` と `encode`。[参照先原文](../../crates/documents/src/api/reference_sources.rs#L215)は各参照先の `unpack` と JSON への書き出し。双方とも解決器を呼ばない。
- 原文 MD は利用側の復号、JSON 値への変換と `external::render`。原文検索は復号と `searchable_nodes`。MD は外部メタデータを null に固定した。
- 解決のみは復号済みの各文書を共有し、毎回 [Resolver::new](../../crates/ssdf/src/document/resolution.rs#L362) → `needed` / `provide` → `finish` を実行。復号込み解決では利用側と要求された全参照先も毎回復号する。右端 3 列はこの復号込み解決から [markdown、annotated、searchable_nodes](../../crates/ssdf/src/document/resolution.rs#L128) のいずれかを生成するまでの総時間。検索は照合前、annotated は応答の JSON 化前まで。

|別文書数 × 回数|WASM 原文復号（µs）|WASM 参照表示（µs）|処理後の線形メモリ容量（バイト）|
|---|---:|---:|---:|
|0|4.05|7.52|2,031,616|
|1|14.14|95.17|2,031,616|
|10|101.76|496.67|2,097,152|
|32|189.35|1,621.55|2,293,760|
|1 × 32|185.98|1,044.08|2,293,760|

Node では `decode('document', bytes)` と、復号済み原文からの [ReferenceSession](../../crates/ssdf/src/wasm/references.rs#L18) の生成・`step([])`・要求時の `step(sources)`・`free()` を別々に測った。0 件でも比較用にセッションを作る。参照表示には JS と WASM 間の変換を含む。WASM 初期化、試験入力の読込、Worker との通信、DOM 描画は含めない。

## 読み方と上限

- 32 文書を 1 文書の繰り返しに変えると参照先 JSON は約 1/32 になったが、表示結果は同じ 71,809 バイトで、WASM には約 1 ms 残った。[式の結果は文書ごとに共有](../../crates/ssdf/src/document/resolution.rs#L89)しても、[選択範囲は挿入位置ごとに複製](../../crates/ssdf/src/document/resolution/project.rs#L489)される。少数の文書から大きな範囲を繰り返し取り込む場合も、挿入数と出力量に注意が必要。
- [解決器の上限](../../crates/ssdf/src/document/resolution.rs#L29)は別文書 32 件、深さ 16、訪問 4,096 回。取得側は題名と本文の JSON 換算で計 16 MiB、[表示側](../../crates/ssdf/src/document/resolution/project.rs#L112)にも別に 16 MiB の予算がある。これはプロセスの使用メモリを制限する値ではない。
- 5 条件を通した最大 RSS は Rust 8,540 KiB、Node 153,192 KiB。試験データ、ランタイム、結果の保持も含む。線形メモリは同じ WASM インスタンスの `memory.buffer.byteLength` で、解放後も容量が残る。いずれも 1 要求の割当量を表さない。
- 短い同型本文、固定順、単一要求での測定。JIT、GC、CPU の負荷で変動する。実ストレージ、ネットワーク、権限・版の検証、多段の依存、大きな表、容量上限付近、同時アクセスは未測定。
