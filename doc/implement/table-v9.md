# SSDF v9 の表と移行

## 保存・転送の契約

本文の `schema_version` は常に 9。表を含まない本文、新規作成、部分編集、外部 API、WASM も同じ。本文の `metadata.links` は従来どおり。名前付き MessagePack と JSON でキーの名前と必須性を共有し、保存時は従来どおり Zstd 圧縮する。

```json
{
  "type": "table",
  "header": {
    "metadata": {
      "key": "AAAAAAAAAAE",
      "id": "moon_1",
      "display_name": "月の名前",
      "description": "観測用の呼び名"
    },
    "settings": {}
  },
  "body": {
    "rows": [
      {"type":"table_row","key":"AAAAAAAAAAI","cols":[
        {"type":"table_cell","key":"AAAAAAAAAAM","rowspan":2,"colspan":2,"children":[
          {"type":"paragraph","key":"AAAAAAAAAAQ","children":[{"type":"text","key":"AAAAAAAAAAU","text":"月影"}]}
        ]},
        {"type":"dummy","count":1}
      ]},
      {"type":"table_row","key":"AAAAAAAAAAY","cols":[{"type":"dummy","count":2}]}
    ]
  }
}
```

- `header`、`metadata`、`settings`、`body`、`rows`、`cols` は必須。NodeKey は従来の8バイト、Base64URL 11文字。表の metadata.key は旧 anchor を保持し、節と同じリンク先として閲覧時にも残す。ほかのキーは編集・保存時に必須。永続キー全体で文書内一意。
- metadata の id、display_name、description は省略可能。id は ASCII の英数字とハイフン、アンダースコア1〜32文字。大文字小文字を区別して文書内一意。表示名は1行、半角換算60以内。説明は複数行可、300以内。幅は summary_units。空欄は省略。空白のみ、制御文字は禁止（説明のタブ・改行を除く）。設定中の不完全な入力は保存前に修正できる。
- settings.header_position は first_row / first_column。省略時は見出しなし。画面上の none は保存時に省略する。rowspan、colspan は正の u32、省略時1、1は省略して出力する。見出し境界をまたぐ結合禁止。1結合の高さ65,534、幅1,000、面積65,536まで。空表、幅0も可。
- 実セル1件で座標を1つ進め、その右側や下側で結合が覆う全座標を dummy の count（正の u32）で表す。横に連続する dummy は所有セルをまたいで行ごとにまとめる。余分、欠落、隣接する複数の dummy、幅違い、重なり、空隙を拒否。幅は JS の安全な整数内。全面展開せず区間を走査する。dummy にキー、ノードハンドル、描画要素はない。
- セルの children は1個以上の paragraph / image のみ。空セルは空段落1つ。画像のみも可。段落内は通常のインラインをすべて許可。表の内容は実セルを行順に各1回走査する。画像権限、リンク収集、複製、部分木、外部編集、出力、抜粋も同じ。
- 将来の分類や検索属性は header.metadata、表示設定や列幅・罫線は header.settings に型を追加する。式は実セルの属性として保持する。統計・解決結果は表のキーと本文改訂・依存先の改訂にひも付け、無効時に再計算可能にする。未使用の任意データ領域は設けない。

## 操作と検索

- エディタは実セルだけを置き、表の属性 anchor、headerPosition、tableId、description を保持する。表示名は caption ノードと双方向で同じ値を参照する。編集の右クリック「表の詳細設定」、閲覧の「表の詳細」から WindowWidget を開く。見出し位置も変更可能。説明は詳細で表示。ID 重複時はコピー先の ID だけ外す。表の複製では全キーを再発行する。
- Enter / Shift+Enter は下 / 上、Tab / Shift+Tab は右 / 左、Alt+Enter は改行。Ctrl または ⌘ + Enter と右クリック「セル内で段落を分割」で段落を分ける。セル内カーソルで画像挿入時は段落を分割し、空セルでは画像だけ置ける。書式は段落内の文字に適用。結合は左上以外の文字・画像が失われる前に確認する。
- 検索フィールド table（表）は ID・表示名・説明を別断片とし、anchor とノードキーに表キーを使う。表だけの詳細検索は条件式を同じ表の中で評価し、表ごとに1件返す。混合検索は従来の文書単位。重み0.5。セルの文字と読みは body・所属節・実セルキーを使う。画像は本文と同じく alt・element_description を索引化する。検索結果から閉じた祖先を開いて移動できる。

## 移行

旧 v1〜v8 本文の変換は TypeScript の共通関数を Node.js と端末下書き復元から呼ぶ。旧 v1〜v3 の header 推定と不足セルの補完規則は旧版のまま。旧 caption は display_name へ移す。旧インラインは新しい段落で包み、既存のすべてのキーを保つ。追加キーは入力に対し決定的に生成し、衝突を回避する。変換不能な入力は原本を保護して知らせる。未確定の旧要求は受領記録で照合する。通常の Rust 本体は v9 専用とする。
