# 事前調査

対象は v0.3 の基点 `9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d`、v0.2 の参照版 `e83d23b56a26c438b2436c1d40a625e4568b19c7`、SousARC MCP の Book `sousarc-v3-concepts`（`2c1f8d95-6d32-4cd1-a058-00a02866dc33`）である。

| 原典 | 採用する内容 |
| --- | --- |
| 「基本的な方針」「重要な変更点」「開発言語・ライブラリ・FW」 | v0.2 を機能の参考とする。Web は Axum + React、通信型は Rust で共有する。コンテンツ提供と権威を分け、TOML で権威 DB を選ぶ。 |
| 「文書の階層構造」「文書要素案」「機能・用語整理」 | User、WorkShop、Book、Page の所有階層、3種の Tag、UUIDv7 と任意の Page ID、WorkShop 内および横断検索を採用する。 |
| 「SSDF」 | 名前付き MessagePack と保存時の Zstd 圧縮、既定の非公開 Book と可視性継承を採用する。 |
| 「認証とMFA」 | 初版は登録・再ログイン・認証器追加・復旧。メールの到達確認と使い捨て復旧コードを組み合わせ、復旧中の権限を認証器の再登録に限定する。 |

## 確認した動作

Chrome 155、Chromium 158 の secure context で ML-DSA-87 の鍵生成、PKCS#8 の再読込、4,627バイトの署名の検証に成功した。Chromium の署名は Node.js の OpenSSL 3.5.9 でも検証した。手元の Firefox 151 は同じ生成要求で NotSupportedError を返した。WebAuthn では Chromium の CTAP2 仮想認証器で登録・認証に成功し、UV フラグを確認した。実機試験とは別の結果である。[WebAuthn](https://www.w3.org/TR/webauthn-3/)・[WebCrypto](https://developer.chrome.com/docs/modern-web-guidance/guides/security/digital-signatures)・[FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)

PostgreSQL 18.6 の既存クラスタ（127.0.0.1、ポート5432）へ postgres ロールで接続し、読み取り専用トランザクションでバージョンを確認した。アプリの保存先には専用の DB とロールを使用する。

## 入力データと参考実装

モックの [Book 定義](../../src/static-doc/mock/sousarc-v3-mock/src/assets/workshops/sousarc/books/sprite-ideas.json) に Book 1冊、Page 6件、Book Local Tag 1件がある。本文7件にはセクション、段落、リスト、引用、表、コード、強調が含まれる。「交換札」は見出しと段落、「受け取る」は表セルの先頭から「スプライトの通貨」の同一セクションへ到達する受入例になる。モックの `assets.ts` は Vite で本文 JSON を配信するため、製品用フロントエンドのエントリを独立させる。

v0.2 の `sousarc-server/src/web/msgpack.rs:36` は名前付き MessagePack 応答、`sousarc-client/src/bridge/workspace.rs:43` は WASM から表示用データを得る境界の先例である。`crates/sousarc-search/src/search/model/entry.rs:15` と `crates/sousarc-store/src/search_documents.rs:25` は文書と見出しの検索用表現を原本から導出する。v0.3 では権威側で所有範囲を決めたうえで検索する。
