# 検索辞書の配備と検証

## 辞書の配置

検索で形態素解析を使うには、Lindera 7.3.0 で構築したIPADICまたはIPADIC-NEologdを、配備ルートの `usr/share/sousarc/dictionaries` に版ごとに展開する。次の例では `lindera-ipadic-7.3.0` の直下に `metadata.json` と辞書バイナリを置く。設定にはディレクトリ名だけを書く。

`authority-server.toml` の例

```toml
[authority]
search_dictionary = "lindera-ipadic-7.3.0"
```

権威の起動時に辞書を検証して開く。辞書を設定すると、辞書を利用できる検索範囲の能力応答に `lindera` と `dictionary: {name, fingerprint}` が加わる。辞書の指定を省略すると文字列検索を利用できる。

ブラウザがBook検索で使う辞書を配信サーバーから直接返すには、権威と同じIPADICを配信サーバーにも展開し、`content-server.toml`に辞書ディレクトリを指定する。解析用の9ファイルと`NOTICE.txt`には権威と同じ配布物を使う。

```toml
[content]
search_dictionary = "lindera-ipadic-7.3.0"
```

ブラウザは権威が提示する`name`と`fingerprint`の組で辞書を識別し、公開 URL に `/api/v1/search/dictionary/{fingerprint}/{file}` を付けた先から辞書ファイルを取得する。[指定パスで公開](public-url.md)する場合、たとえば `/apps/arc/api/v1/search/dictionary/{fingerprint}/metadata.json` から始める。配信サーバーは、IPADICの指紋と配信対象のファイル名が一致するリクエストごとに、同じCookieを付けて権威の内部経路 `/api/v1/search/dictionary/{fingerprint}/{file}` へ `HEAD` を送る。権威がセッションと辞書の配信を承認すると、配信サーバーが手元のファイルをストリームで返す。権威が`401`や`404`を返すと、そのステータスをブラウザへ返す。

配信側の設定を省略した場合、指定した辞書を配信サーバーが検証できない場合、または要求と指紋やファイル名が一致しない場合は、元の`GET`を権威に中継する。手元に対象ファイルがない場合も同じ内部経路へ中継する。ブラウザで辞書を使えない場合や権威でIPADIC-NEologdを選んだ場合は、権威の解析を使う。[検索APIの契約](search.md)

辞書は管理者が用意した不変のファイルとして扱う。起動前に読み取り専用の場所に置き、その辞書を開いているプロセスが終了するまで各ファイルを保持する。版の更新時は別ディレクトリへ展開し、設定を切り替えてプロセスを再起動する。権威と配信サーバーは、起動時に辞書ファイルを順に読み取って同じ手順で指紋を算出する。権威は形態素解析に使う大きな辞書バイナリをメモリマップ（mmap）で開く。

## 解析と辞書の指紋

`sousarc-lindera` はネイティブ側の `Analyzer` 実装で、Lindera の `analysis` と `mmap` を有効にする。メタデータの `name` は `ipadic` または `ipadic-neologd`、`format_version` は 3、`lindera_version` は 7.3.0 を受け付ける。IPADIC の品詞・基本形・読みの列位置も検証する。通常モードで原文を解析し、原文の UTF-8 バイト位置を半開区間 `[start, end)` で返す。辞書の空欄、`*`、`UNK` は詳細値の欠落として扱う。

`fingerprint` は下のバイト列の SHA-256 を小文字の16進数64桁で表した値。最初に ASCII の `sousarc-lindera-dictionary-v1` とゼロバイト1個を連結し、その後に表の順で各ファイルのフレームを連結する。1フレームはファイル名のバイト長（符号なし32ビット、ビッグエンディアン）、UTF-8 のファイル名、内容のバイト長（符号なし64ビット、ビッグエンディアン）、内容の生バイトの順。

```text
char_def.bin
dict.trie
dict.vals
dict.valsidx
dict.words
dict.wordsidx
matrix.mtx
metadata.json
unk.bin
```

この9ファイルが解析用アセットの指紋を決める。名前は辞書ディレクトリを基準にし、パスの違いや ZIP の再圧縮にかかわらず内容が同一なら同じ指紋になる。`metadata.json` は空白も含めてファイルの生バイトを使う。

| 辞書 | 検証用 ZIP の展開後の指紋 |
| --- | --- |
| IPADIC | `46a7bc91df8649425f1628ce2943ab951eb82a39693cb1e888e750015d2eac50` |
| IPADIC-NEologd | `d7475a6cd4b52c7d865e4eef6357f423c48ad3ab21fae67b00e2e069fd77291d` |

## 検索比較の再現

リポジトリルートで、検証用の2 ZIP が入ったディレクトリを絶対パスで指定する。試験中だけ一時領域に展開する。

```sh
export SOUSARC_LINDERA_FIXTURES="$(realpath develop-assets/dictionary/lindera)"
cargo test --locked --release -p sousarc-lindera --test dictionary -- --include-ignored --nocapture
cargo test --locked --release -p sousarc-lindera --test relevance -- --ignored --nocapture
```

辞書試験は両 ZIP の指紋と品詞・基本形・読み・UTF-8 バイト範囲を検証する。どちらの辞書も `走っ`（11–17 バイト）の基本形は `走る`、読みは `ハシッ`。IPADIC は `東京`、`スカイ`、`ツリー` に分け、IPADIC-NEologd は `東京スカイツリー` を1語として返した。

順位・遅延の比較には、スプライトの Book と Page 計7文書を SSDF として取り込んだ検索用断片と、10件の評価クエリを使う。legacy は旧 GET と同じ NFKC・小文字化・前方一致・文書と節の順序で、事前正規化した断片をメモリ上で照合する。auto は検索コアの既定値（空白分割、exact・prefix・partial）、IPADIC と IPADIC-NEologd はそれぞれ Lindera 前処理と BM25 の重み 1.0 を使う。各クエリの上位5件と、既知の文書とアンカーの最初の順位を出力する。遅延はウォームアップ後100回のメモリ内の検索呼び出しから求め、辞書ロード時間も個別に出力する。[検索の評価クエリ](../../tests/search-fixtures/queries.json)

### 上位5件の順位

各セルは既知の関連文書の最初の順位と、文書・アンカーがともに一致した最初の順位。ダッシュは上位5件の範囲外を示す。アンカーなしのラベルは、文書単位の結果を指す。

| クエリ | legacy | auto | IPADIC + BM25 | IPADIC-NEologd + BM25 |
| --- | --- | --- | --- | --- |
| `sprites-money` | 1 / 1 | 1 / 1 | 1 / 1 | 1 / 1 |
| 交換札 | 1 / 1 | 1 / 1 | 1 / 1 | 1 / 1 |
| 道具 | 2 / 2 | 1 / 1 | 1 / 1 | 1 / 1 |
| 交換札 共同体 | – / – | 1 / – | 1 / – | 1 / – |
| 修理する | – / – | – / – | 1 / 1 | 1 / 1 |
| 交換札の仕組み | 1 / 1 | 1 / 1 | 1 / 1 | 1 / 1 |
| 春になってからの種まきの手伝い。 | 1 / 1 | 1 / 1 | 1 / 1 | 1 / 1 |
| ｽﾌﾟﾗｲﾄ | – / – | – / – | – / – | – / – |
| 架空検索語彙未存在987654321 | 0件 | 0件 | 0件 | 0件 |
| スプライト | – / – | – / – | – / – | – / – |

両辞書の BM25 で「修理する」は「修理した」を含む評価対象の節が1位になった。`sprites-money` は全方式で1位に入り、BM25 は指定の ID に加えて他の4文書も上位5件に返した。「交換札 共同体」では auto と両辞書の BM25 が目的の文書を1位に返し、代表アンカーは評価対象と異なる節だった。

### 遅延

Linux x86_64、Ryzen 7 9800X3D、Rust 1.100.0、release ビルドの1回分。検索コアは `50e2a2b` 時点、各方式の全10クエリ、計1,000回の集計。

| 方式 | 既知の文書 / 文書・アンカーが上位5件に入ったクエリ数（全9件） | p50 (µs) | p95 (µs) |
| --- | ---: | ---: | ---: |
| legacy | 5 / 5 | 0.73 | 1.21 |
| auto | 6 / 5 | 554 | 805 |
| IPADIC + BM25 | 7 / 6 | 2,861 | 3,572 |
| IPADIC-NEologd + BM25 | 7 / 6 | 2,930 | 3,406 |

形態素 BM25 の p50 は auto の約5.2〜5.3倍だった。ZIP 展開後の指紋計算と辞書ロードは IPADIC が約29 ms、IPADIC-NEologd が約464 ms だった。
