# 辞書と検索の比較試験

リポジトリのルートから実行する。検証用の `lindera-ipadic-7.3.0.zip` と
`lindera-ipadic-neologd-7.3.0.zip` を同じディレクトリに置く。

```sh
export SOUSARC_LINDERA_FIXTURES="$(realpath develop-assets/dictionary/lindera)"
cargo test --locked --release -p sousarc-lindera --test dictionary -- --include-ignored
cargo test --locked --release -p sousarc-lindera --test relevance -- --ignored --nocapture
```

`support::open_dictionary(Dictionary::Ipadic)` は一時ディレクトリ、解析器、読込時間を返す。
解析器を使い終えるまで一時ディレクトリを保持する。両試験で辞書名と指紋を照合し、
辞書試験は語形、読み、品詞、UTF-8 の範囲を確認する。

検索比較の標準エラーには `legacy`、`auto`、`ipadic`、`ipadic-neologd` の集計と個別行を出す。
`query_no` は [評価クエリ](../../../tests/search-fixtures/queries.json) の1始まりの順番。
`document_rank` と `entry_anchor_rank` は既知の文書と節の最初の順位で、上位5件の範囲外は
`-` とする。`hits` は返った件数。各クエリを1回準備して100回計測する。
分類は `Category` の10種類に限定する。辞書の読込時間はミリ秒、検索の p50 と p95 はマイクロ秒。
