# 起動診断・設定・TLS の接続方法

## 実行入口

各実行ファイルの `main` の先頭で `sousarc_startup::install_panic_hook()` を一度呼ぶ。引数解析の前に設定する。捕捉されないパニックの通知は `SousARC PANIC` の固定行。ランタイム構築中は `sousarc_transport::startup_runtime()` が呼び出したスレッドで捕捉し、呼出元が `StartupError` を一度報告する。

```rust
fn main() -> std::process::ExitCode {
  sousarc_startup::install_panic_hook();
  // ここで CLI を解析し、ServerArgs::initialize を呼ぶ。
  // Ok(None) は --build-info の早期終了。
  match sousarc_transport::startup_runtime() {
    Ok(runtime) => run_service(runtime),
    Err(error) => error.report(sousarc_layout::Role::Authority.binary()),
  }
}
```

既存の `StartupError::new`、`with_config`、`with_target`、`with_setting`、`with_note` は互換用。工程、原因、修正案、項目名、補足は固定の候補から選ぶ。位置は行・列、設定ファイル名は役割別の固定名、対象は「非表示」。初期化済みの起動失敗を記録するときは `error.code()` を使う。例えば設定検査で失敗した場合は次のように記録し、最外周で一度だけ `report` を呼ぶ。

```rust
use sousarc_logging::{Event, Level, Operation, Outcome, Stage};
if let Ok(ctx) = logger.root() {
  let _ = ctx.event(Event::ServiceStart, Level::Error)
    .operation(Operation::Config)
    .stage(Stage::Config)
    .outcome(Outcome::Failure)
    .code(error.code())
    .emit();
}
```

## 設定と配置

`sousarc_config::AuthorityFile::read(&layout)?`、`AuthorityFile::read_for_maintenance(&layout)?`、`ContentFile::read(&layout.config())?` の結果から `config.logging` を取得する。配備前の `sousarc_config::validate(role, file, text)?` でも `inspection.logging` に同じ `LoggingSettings` が入る。初期化時に設定が未確定なら `LoggingSettings::for_service(service)` を使う。既存の TOML や部分指定には同じ役割の既定値を補う。

```toml
[logging]
level = "INFO"
db_level = "WARN"
connection_level = "INFO"
slow_db_ms = 500
segment_mib = 64
operational_cap_mib = 2048
audit_cap_mib = 4096
application_days = 30
db_days = 14
connection_days = 14
error_days = 90
audit_days = 210

[logging.rolling]
interval_seconds = 86400
max_files = 0

[logging.authority]
key_rotation_days = 30
deleted_lookup_days = 180
pre_delete_history_days = 30
```

Content は `[logging.authority]` を省き、`audit_days` の既定値は 30 日。両役割の `[logging.rolling]` で切替間隔（秒）と運用ログの種類ごとの保持数を設定する。保持数が 0 の場合も保持日数と容量上限は有効。[設定と自動削除の範囲](../../doc/implement/logging.md#rolling)

`layout.log()` は役割別のログ置き場、`layout.log_state()` は管理情報、`layout.log_maintenance()` は保守用の引渡し先。鍵は `layout.log_keys()` が Authority で `Some(PathBuf)`、Content で `None` を返す。管理情報と鍵の配置は既存の `data` から導出する。旧配備で未作成の場合は起動時の配置検査を通す。配備側が専用ディレクトリを用意し、書込側と鍵管理側がそれぞれ所有者・権限・排他を検査する。Linux で [委任できる範囲](../../doc/implement/logging.md#delegation) は役割別の `layout.log()` に限る。`sousarc-logs` はサーバー起動処理と独立して原本を読む。

## TLS の受入

既存の `server_tls` と同じ証明書設定を `sousarc_transport::ObservedTls::new` に渡す。Authority は `Some(client_ca)`、Content の公開側は `None`。受入側で検証方式を確定するため、リスナーには `axum_server::from_tcp` を使う。

```rust
let tls = sousarc_transport::ObservedTls::new(
  logger.clone(), cert, key, client_ca,
).map_err(|error| error.with_config(&file))?;
let server = axum_server::from_tcp(listener)?.handle(handle);
tls.wrap(server).serve(app.into_make_service()).await?;
```

各要求の extensions から `sousarc_logging::Connection` と `sousarc_transport::TlsPeer` を取得する。接続 ID は同一接続内で共通。乱数取得に失敗した場合は接続 ID を省く。Authority の内部経路で `peer.is_verified_content()` が真の場合に限り、復旧入口の判定後に `logger.from_verified_peer(headers)` を使える。公開側と未確認の場合は独立した要求文脈を使う。復旧の要求には接続 ID を載せない。

```rust
let peer = request.extensions().get::<sousarc_transport::TlsPeer>();
let verified = peer.is_some_and(|peer| peer.is_verified_content());
let connection = request.extensions().get::<sousarc_logging::Connection>().copied();
```

接続には要求と独立した trace を割り当てる。TCP 受入、TLS の成否、最初の HTTP 到達、ストリーム破棄を各一度記録する。破棄から相手側の終了理由を推定できないため `close` は `unknown`。接続の受入中に Future が破棄された場合は `cancelled` と `unknown`。受入失敗の通知は `wrap` が登録し、TLS で処理済みのエラーを除外する。

Authority の受入は `connection.tls` と `connection.close`、Content の公開側は `client.tls` の各 stage に記録する。要求ごとの応答と本文は HTTP 側が計測する。ローカル試験は OpenSSL 3 で一時ディレクトリに試験証明書を作り、ループバックで両役割の接続を確認する。
