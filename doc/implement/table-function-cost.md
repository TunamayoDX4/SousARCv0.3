# 表関数の索引と計測

同じ表を何度も読む場合に、検索済みの範囲と統計を使い回す。50 行の末尾を 400 回検索すると、直接走査で 20,000 回だった候補の読み出しが 50 回になる。同じ列の集計を 400 回繰り返した場合も、数値の判定と加算は最初の 50 セル分で済む。400 行の末尾を一度だけ探す場合は索引を作る分だけ遅くなった。

## 計算中のデータ

- [表の選択](../../crates/ssdf/src/document/formula/grid.rs#L43)と座標の正規化を済ませてから索引を引く。現在の表と、同じ表をキーで指定した場合で索引を共有する。
- [検索](../../crates/ssdf/src/document/formula/lookup.rs#L55)は表キー、走査方向、調べる列または行の番号ごとに、正常に読み終えた位置までを[圧縮トライ](../../crates/ssdf/src/document/formula/lookup/trie.rs#L17)に記録する。異なる検索語の完全一致・前方一致を同じ索引で調べる。最初の位置と2件目の位置を区別し、必要な分だけ読み進める。先頭一致で使わない後続セルのエラーを拾わない。結果の列・行は呼び出しごとに選べる。
- [集計](../../crates/ssdf/src/document/formula/aggregate.rs#L51)は表キーを含む同じ矩形ごとに、合計、数値の件数、空でない件数、最小、最大を共有する。平均は合計と数値の件数から得る。結合セルが範囲の外からはみ出していても、[重なる実セル](../../crates/ssdf/src/document/formula/aggregate.rs#L98)を一度だけ数える。重なり方が違う矩形には別の統計を使う。
- 依存深度と循環を確認し、索引を引く処理と返す値にも上限を適用する。処理量は文書ごとに10万ステップ、出力量は1 MiB。[直接走査](../../crates/ssdf/src/document/formula/direct.rs)も同じ上限で比較した。直接走査と計測用の入口はテストまたは `formula-metrics` を有効にしたビルドで使う。
- 寿命は1回の計算。下書きの更新や行・列の挿入、プレビュー、別の原文の評価では再構築する。SSDF のキーや言語版は永続化する。索引・結果・統計はメモリにだけ置き、編集時の無効化情報を本文や転送ファイルに加えない。

## 実測（2026年12月21日）

Linux x86_64、Rust 1.100.0、wasm-bindgen 0.2.129、Node.js 24.22.1。各方式を20回予熱し、次の51回の中央値を µs で示す。毎回、新しい計算を開始した。Rust は検証済み本文から格子の構築と式の解析を含めて評価する。WASM は Node.js 上で JS の本文を渡して検証し、値・診断・計測値を JS に返すところまでを含む。画面描画、Worker の起動・通信、ネットワークの時間は含まない。実行環境や負荷で変わるため、時間を合否基準にはしていない。

| 条件 | 式数 | Rust 直接 | Rust 索引 | WASM 直接 | WASM 索引 | 読み出した候補または実セル（直接 → 索引） |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 400行の末尾を1回 | 1 | 87.58 | 116.21 | 1,304.61 | 1,341.18 | 400 → 400 |
| 50行の先頭 | 400 | 258.22 | 255.94 | 1,182.98 | 1,145.38 | 400 → 1 |
| 50行の末尾 | 400 | 1,528.68 | 317.98 | 2,652.70 | 1,267.80 | 20,000 → 50 |
| 50行で長い共通部分のある前方一致 | 400 | 1,105.36 | 491.17 | 2,641.98 | 1,601.77 | 10,200 → 50 |
| 50行で毎回異なる未一致と代替値 | 400 | 1,485.28 | 263.76 | 2,535.99 | 1,235.17 | 20,000 → 50 |
| 50行の同じ列に6種の集計 | 400 | 2,688.36 | 191.55 | 3,955.22 | 894.22 | 20,000 → 50 |
| 240行を毎回異なる語で末尾から順に検索 | 240 | 1,890.17 | 293.94 | 3,202.99 | 1,348.05 | 28,920 → 240 |

さらに、400行を異なる語で末尾から順に検索すると、直接走査では400式中253式、256 × 256 の結合セルを含む矩形の集計では256式すべてが処理上限に達した。両方とも索引利用時は全式成功。前者は Rust 464.57 µs、WASM 2,222.13 µs、後者は Rust 168.58 µs、WASM 755.21 µs。限度を超えて途中で止まる直接走査との時間比較は省いた。

9条件すべてで、Rust と WASM の同じ方式の結果・計測値が一致した。直接走査が完了した値は索引利用時と一致した。計算前後で SSDF の符号化結果はバイト単位で同一。9条件と両方式を通したプロセス全体の最大常駐量は Rust が 9,332 KiB、Node.js が 117,352 KiB。共用した WASM の線形メモリは各条件の測定後に 2,949,120 バイト。これらの値には実行基盤や入力も含まれ、索引単独の占有量は測っていない。

## 再現方法

リポジトリ直下で次を実行する。通常の配布用バインディングと分け、作業用ディレクトリを使う。[Rust の測定と共通入力の生成](../../crates/ssdf/examples/table_function_cost.rs#L88) ・ [WASM の照合と測定](../../web/tests/table-function-cost.ts#L17)

```sh
d=$(mktemp -d)
cargo build --locked --release -p sousarc-ssdf --example table_function_cost --features formula-metrics
cargo build --locked --release -p sousarc-ssdf --lib --features formula-metrics --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir "$d/measure" target/wasm32-unknown-unknown/release/sousarc_ssdf.wasm
target/release/examples/table_function_cost --web > "$d/input.jsonl"
/usr/bin/time -f 'rust maxrss %M KiB' target/release/examples/table_function_cost
/usr/bin/time -f 'node maxrss %M KiB' node web/tests/table-function-cost.ts "$d/measure" < "$d/input.jsonl"
```

[検索と集計の使い方](table-functions.md) ・ [検証結果](verification.md#table-functions) ・ [文書参照の負荷](reference-cost.md)
