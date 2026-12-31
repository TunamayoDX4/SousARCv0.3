# Content のログと停止

## 起動

実行入口は [main.rs](src/main.rs) の `main`。パニック通知を設定し、[cli.rs](src/cli.rs) で引数を検査する。配置とビルド情報の確認は `ServerArgs::initialize` が担当する。`--build-info` はここで終了する。

引数なしで起動する場合は [server.rs](src/server.rs) の `run` が設定を検証し、次の順に初期化する。設定読取前や writer を開けない場合は固定診断を使う。

```rust
let writer = Writer::open(Service::Content, config.logging, &layout.log(), &layout.data())?;
let logger = writer.logger();
sousarc_logging::subscriber::install()?;
logger.install()?;
let opened = sousarc_fjall::open_observed(&layout.db(), &logger).await?;
let handles = external::HandleStore::new(opened.store);
```

公開側は `ObservedTls::new(logger.clone(), cert, key, None)` と `axum_server::from_tcp` を使う。内部 HTTPS クライアントは `client_tls` の相互 TLS、リダイレクト禁止、`connector_layer(relay::ObserveConnection)` を組み合わせる。起動の TLS 準備と実際の接続は別の観測。辞書の読取失敗は `DICTIONARY_DISABLED` で通知し、Authority 配信に切り替える。

SIGTERM と SIGINT は待受前に登録する。停止時は受付と定期処理を止め、既存の要求とハンドル回収を待つ。復旧失敗の集約、`opened.shutdown.close`、`service.stop`、`writer.shutdown` の順で終了する。要求・ジョブ・DB に計25秒、残りのログ排出に5秒を割り当てる。

## 公開ルーターと上流の境界

操作の分類はリクエスト本文の許容サイズから独立させる。画像の一覧・原本・情報取得、メタデータ更新・削除、ツリーの並べ替え・ページ移動・複数項目移動を、メソッドと経路の組で判定する。上流が 2xx を返した変更は `headers / unknown`、Content が本文上限で拒否したものは `body / denied` として記録する。経路中のキーやクエリーは出力しない。

`sousarc_transport::observation::wrap` で完成したルーター全体を囲む。公開パスは末尾のスラッシュを除く。ルート配備は空文字列。

```rust
let mount = up.public_path.clone();
let app = observation::wrap(router(layout, up), logger.clone(), &mount);
let server = tls.wrap(axum_server::from_tcp(listener)?.handle(handle));
server.serve(app.into_make_service()).await?;
```

公開入力の相関ヘッダーの除去、`no-store` の API 応答に付ける問い合わせ ID、HTTP 応答と本文の計測は共通の外側で行う。復旧開始・復旧メールは入口だけを記録する。内部へ渡す相関情報と問い合わせ ID は省き、失敗を定期処理で集約する。

[relay.rs](src/relay.rs) の `send` を通常中継、検索版照会、辞書 HEAD、外部 JSON、外部画像の5経路で使う。引数の `Operation` は固定の中継分類。第3引数はアップロードの転送中に上限超過を検出する場合だけ指定する。

```rust
let reply = relay::send(builder, Operation::ExternalJson, None).await?;
let status = reply.response.status();
let bytes = reply.bytes().await?;
```

送信直前に許可済みのヘッダーへ子区間を注入する。1回の送信で `upstream.request` を1件発行する。HTTP 503 は受信成功と状態を記録する。通信断では `failure` を発行し、受理された原因だけを `observation::caused_by` に渡す。`Reply` は本文を一括読取、上限付きの逐次読取、ストリームのいずれかで処理する。本文の終端は送信と同じ子区間で一度だけ記録する。

コネクタの呼出し単位で独立した接続 ID を生成する。プール再利用時は新しい接続記録を作らない。reqwest 0.12.28 で観測できるのはコネクタの完了まで。実際の切断や要求ごとの接続 ID は省略する。TLS 警告は受信した事実を記録し、証明書の検証結果はローカルで判別できた場合に限定する。

[operations.rs](src/operations.rs) は公開操作単位の結果を記録する。本人の認証や変更の確定が判断できない場合は `unknown`。ローカルの権限拒否は `access.check / denied`。現行 MCP の RPC 終端は `sousarc_mcp::respond` が担当する。旧委任は通常中継を使う。ハンドル発行・更新・回収と DB 操作の確定は別の観測。Content の監査には本人の仮名や鍵世代を含めず、監査 ERROR の要約は作らない。

## ログの直接閲覧

Linux では、権限のある UNIX ユーザーが配備ルートを指定して `layout.log()` の原本を直接読む。Content の接続ログは次のように開く。

```sh
sousarc-logs --root /srv/sousarc --role content --file conn_authority.log
```

サーバーは停止中でもよい。旧 `view-logs` と `--view-root` は用法エラー（2）。[役割単位の委任](../../doc/implement/logging.md#delegation) は監査を含む6種類と保存世代に及ぶ。原本は機密情報として扱い、配置ユーザーの許可なく持ち出さない。エンドユーザーや外部の第三者に提供しない。本人照会は [Authority の独立承認](../authority/LOGGING.md#本人照会と鍵管理) を要する。

## 統合試験

初期実装の K15 では実際の両サーバーで相互 TLS、旧 Authority との片側更新、確定後の応答喪失と監査原本の照合、旧方式の閲覧許可の失効を確認する。子 Worktree の試験はループバックの合成 Authority、専用の一時配置、実際の Writer と Fjall を使う。試験用の Logger は明示的に渡す。

```sh
RUST_LOG=trace RUST_BACKTRACE=full RUST_LIB_BACKTRACE=1 cargo test --locked -p sousarc-content
```

直接閲覧の検証は [現行の受入条件](../../doc/implement/logging-direct.md) に従い、役割ごとの閲覧権限と切り戻し後の読取拒否を確認する。

[logging_tests.rs](src/logging_tests.rs) は相関、上流失敗、本文中断、公開応答と監査の件数を検査する。[startup_tests.rs](src/startup_tests.rs) は起動失敗、TLS、DB とログの停止順、SIGTERM と SIGINT を検査する。[CLI 試験](tests/startup.rs) は合成した引数・環境値の不在と終了値を照合する。
