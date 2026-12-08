# 文書の要約・概要

Book・Page・両スコープのLocal Tagの作成・編集で、任意の一言要約と概要を設定できる。要約はプレーンテキスト1行・半角換算80、概要はGFM原文の表示文字で600。編集ゲージと保存時の検証には同じRustコードを使う。全角は2、半角は1、改行は0、半角濁点は1。結合文字と連続した絵文字はv2の表示幅に従う。通常の空白は表示どおりにまとめ、コードの空白は数える。画像は代替テキストとして表示・計測する。

名前付きMessagePackの DocumentHeader、EditSnapshot、CreatePage、UpdateDocument、CreateBook、CreateTag に省略可能な文字列 short_summary と overview_markdown を追加する。更新では省略で保持、空文字で削除する。旧行の summary はプレーンな概要として引き継ぐ。互換用のヘッダー summary には概要の平文を返す。旧要求の再送と旧下書きの読み込みを保つ。

編集ゲージと保存APIは `sousarc_ssdf::summary_units` と `try_analyze_overview` を使う。概要のHTML、平文、検索用の表示ブロック、使用量を同じ構文木から生成する。WASMの公開名は `summary_units` と `analyze_overview`。見出しはh1〜h6の構造を保ち、段落と同じサイズの太字で表示する。HTTP(S)と有効な `sarcdoc:` はリンクとして開ける。入力されたHTMLはエスケープする。

概要の表示幅が600を超えると保存APIは400を返す。解析には原文1 MiBとパーサー処理量の上限があり、いずれかを超えた場合はゲージを未計測にして、保存APIは413を返す。リンク先URLは表示幅に含まれない。保存済みデータの読み込み・索引化に使う `analyze_overview` は、現在の解析上限を超える旧概要も平文として読み込む。`legacy_overview` は旧平文の記号を保つMarkdownを返し、`remap_overview_links` は複製先の文書内リンクを更新する。

ストレージのEntryRowは short_summary、overview_markdown を Option<String> として持つ。検索は要約と概要の各表示ブロックを既存の前方一致に加える。Hit.field は一致したフィールド（追加値 summary、overview）、anchor は実際の節、snippet は要約、概要平文、本文の優先順で1つ。タイトル・IDだけの一致では本文の先頭の抜粋も使える。旧索引は所有者・Globalの各スコープで初回検索時に更新する。

受入例は `# ああああ` が8、`![森の地図](map.png)` が8、`[精霊](https://example.org)` が4。「森の精霊」は「森の」で前方一致し、文中の「精霊」では一致しない。要約・概要の変更・消去後も本文検索の節アンカーを保持する。
