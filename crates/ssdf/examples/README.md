# SSDF の合成計測

リポジトリのルートから実行する。引数なしで計測し、`--web` を付けると Node の照合用データを
標準出力に JSONL で渡す。終了値0のときだけ全行を利用する。

```sh
cargo run --locked --release -p sousarc-ssdf --example reference_cost
cargo run --locked --release -p sousarc-ssdf --example table_function_cost --features formula-metrics
```

参照計測は標準エラーに5ケースの件数、バイト数、101回の中央値を出す。`--web` でも同じ表を
出し、標準出力に `copies`、`formula`、`key`、`sources`、`wire` を含む5行を渡す。
表計測の標準出力は通常時に9ケースの件数、バイト数、51回の中央値、計算回数を出す。
`--web` では `body`、`direct`、`indexed`、`limited`、`name` を含む9行を渡す。
両方とも時間はマイクロ秒。計測値は `ReferenceMetric` と `TableMetric` で整形する。

WASM バインディングを用意してから、次のコマンドで合成ケースを照合できる。
表計測には `formula-metrics` を有効にしたバインディングのディレクトリを指定する。

```sh
target/release/examples/reference_cost --web > target/reference-input.jsonl
node web/tests/reference-cost.ts < target/reference-input.jsonl
target/release/examples/table_function_cost --web > target/table-input.jsonl
node web/tests/table-function-cost.ts "$FORMULA_METRICS_BINDINGS" < target/table-input.jsonl
```

未知または重複した引数では終了値2、出力失敗では終了値1を返す。失敗時の標準エラーは固定の
`ssdf.cost.*` コードを使う。
