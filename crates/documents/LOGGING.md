# 文書・画像・MCP の計測とサーバーへの接続

サーバーは K02 の writer から得た `sousarc_logging::Logger` を起動時に一度だけ `install()` する。文書・画像・MCP のルーター、サービス、購読者の公開 API は従来どおり。起動前や計測なしの呼び出しでも業務を実行する。登録済みの Logger があれば独立した定期処理は各回で新しいルートを作る。

## Authority

Logger の登録後に `ImageService::start`、`DocumentHooks::spawn`、`start_browse_session_cleanup` を起動する。書き込みルーターと配送ワーカーには同じ購読者集合を渡す。画像は同じ `Arc<ImageService>` を画像ルーター、搬入出、外部画像の拡張に共有する。

```rust
logger.install()?;
let hooks = sousarc_documents::hooks::DocumentHooks::standard();
let images = sousarc_images::ImageService::start(store.clone(), config, &images_root)?;
let delivery = hooks.spawn(store.clone());
let expiry = sousarc_documents::start_browse_session_cleanup(store.clone()).await?;
let editor = sousarc_documents::editor_router(
    store.clone(), max_bytes, request_limit, hooks.clone(),
);
let transfer = sousarc_documents::transfer_router(
    store.clone(), max_bytes, images.clone(), hooks.clone(), public_base,
);
let external = sousarc_documents::external_write_router(
    store.clone(), max_bytes, request_limit, hooks,
);
```

K12 はセッション・Origin・外部認可などの既存の検証と拡張を適用し、ハンドラーの Future を要求単位でスコープに入れる。検証済みの内部通信だけで `from_verified_peer` を使う。通常の入口では `root` を使う。外側は入口拒否、HTTP 応答、転送の終端を観測する。内部の `oneshot` は子区間にする。

```rust
let context = logger.from_verified_peer(request.headers())?;
let response = context.scope(router.oneshot(request)).await?;
```

文書や画像の操作は `resource.operation`、対象の権限判定は `security.operation / access.check` に出す。業務 ID、本文、エラー文字列、本人の仮名は出力項目に含めない。保存・移動・削除の成功は比較付きバッチの確定後に発行する。受領済みの結果は `document.replay / reused`、同位置への移動は `document.move / unchanged`。画像の新規公開と既存の受領は `image.write` の `commit` と `reused` で区別する。変更件数には新規確定だけを含める。

文書の一括出力は生成と最終照合の完了で `document.export / confirmed`。照合要求は `document.read / verify`。ポータブル文書の準備は `document.transfer / prepare`、GET の取得権消費は `document.export / commit`、HEAD は `document.read / lookup`。本文は `body` に別の終端を残す。取得権の消費後に本文が中断しても消費は有効。搬入の `document.import / commit` は画像を含む一括確定。保存応答の喪失後に受領を再照合できた場合は `confirmed`、再送は `reused`、結果が不明な場合は `unknown`。

文書の反映と画像の登録は `LogContext::bind` で引き継いだ子タスクで確定する。要求側の切断後も処理が続く。ブロッキング処理では生成時に取得した子区間を同期処理の実行中に適用する。ストリームは生成時の文脈を保持し、ポーリング・読取失敗・破棄のうち最初の終端を一度だけ記録する。

配送の `job.run / hook.delivery` は予約から独立し、削除の比較成功が `commit`。待機時間の保存成功が `retry`。失敗回数から試行番号を求め、既存の業務キューにはログ用 ID を追記しない。再起動や別の走査をまたぐ関連は推測しない。画像の `image.delete / commit` は論理削除。物理処理は `image.storage`、容量の解放は `images.cleanup / released`。復旧走査の件数は今回実際に解放した件数。閲覧の期限処理も比較成功で実際に削除したセッションだけを数える。

## Content と MCP

K13 は公開入力の相関ヘッダーを除去し、認証を含む `respond` 全体を一つの要求スコープで呼ぶ。旧委任の Authority 呼び出しも同じ API を使う。

```rust
let context = logger.root()?;
let response = context.scope(sousarc_mcp::respond(&service, request)).await;
```

MCP は認証・Host・Origin の判定、RPC の検査、列挙・ツール・リソースの結果を記録する。HTTP 200 の中でも RPC エラーは `verify`、ツールエラーは `dispatch`、サイズ超過は `body`、遅延処理の失敗は `commit`。成功は応答の上限・形式検査と遅延処理の完了後に確定する。上流の HTTP 応答で結果が不明な場合は `unknown`。K13 は中継経路と公開応答を記録し、同一 RPC 結果を重ねて発行しない。

## 試験と依存の確認

`RUST_LOG=trace cargo test --locked -p sousarc-documents -p sousarc-images -p sousarc-mcp` で独立した捕捉用 Sink と実際のハンドラーを照合する。試験は Logger をグローバル登録しない。文書・画像の共通ライブラリは業務データの受け渡しを維持し、診断の発行は各処理の境界で行う。

ZIP 出力は zip 4.6.1 の `ZipWriter` と `Cursor<Vec<u8>>` を使う。依存の `Drop` には最終化失敗時に標準エラーへ書く経路がある。現行は最大 256 文書、名前は連番と最大 48 文字の許可文字、格納方式は Stored、ペイロードは 32 MiB 以内。書き込み先や圧縮方式の変更時には失敗時の破棄経路を再検証する。RMCP・object_store の依存イベントの除外とパニック時の固定通知はサーバー入口の担当。K15 で writer・subscriber・両サーバーを接続した実出力と、独立 DB を使う試験を確認する。
