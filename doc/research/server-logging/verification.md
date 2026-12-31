# サーバーログの実測と受入試験案

> このページは先行調査です。今回の実装分担には [ログ仕様の該当章](spec/verification.md) と [担当別指示](spec/work.md) を参照してください。

2026年12月30日（JST）にローカルの一時環境で、配布版の出力と初期の試作を確認した。実運用環境の設定・ログ・証明書は使っていない。[改訂後の設計案](README.md)の本体への組み込みと[受入試験](#acceptance)は未実施。

## 1. 現行の配布版で観測した結果

対象ソースは `de02d28`。手元の配布版は `77c69fa`、ビルド情報の `dirty=false`。この 2 版の `Cargo.toml`、`Cargo.lock`、`crates/` の差分は `crates/xtask/tests/preview_startup.rs` のみ。試験に関わるサーバー実装と依存バージョンは同じ。

Linux x86_64 の Release 版を新規配備し、Fjall と試験専用の証明書を使用した。公開パスは `/sousarcv3`。両方のプロセスで `RUST_LOG=trace` を指定し、標準出力と標準エラーをそれぞれ別ファイルに取り込んだ。待受開始後に要求を 1 件ずつ送り、出力の増分とプロセス終了後の全行を確認した。

| 入力・条件 | HTTP 応答 | Content の追加出力 | Authority の追加出力 |
| --- | --- | --- | --- |
| Content 経由で `GET /sousarcv3/api/v1/auth/options` | 200 | なし | なし |
| 同じく Cookie なしで `GET /sousarcv3/api/v1/auth/me` | 401 | なし | なし |
| 配置パスなしで `GET /api/v1/auth/options` | 404 | なし | なし |
| `GET /sousarcv3/api/v1/external/unknown` | 404 | `external_document_response` 1 行 | なし |
| 試験用の相互 TLS で Authority に直接 `GET /internal/external/rest/principal`、Bearer なし | 401 | 経由せず | `external_api` 1 行 |
| Authority 証明書は `DNS:localhost`、Content の接続先ホストだけ `127.0.0.1` に変更して認証 options | 502、`server_certificate` | なし | なし |
| 接続先を戻して Authority を停止し、同じ認証 options | 502、`refused` | なし | 停止中 |

上の 502 の分類は応答の `X-SousARC-Upstream-Error` から取得した。起動時には待受の案内があり、監査の 2 行は標準エラーで確認した。標準出力は両方とも空、配備先の `var/log/sousarc/` に作成されたファイルも 0 件だった。対象経路と入力を限定した試験であり、すべての障害時の動作を網羅するものではない。

### 再確認する手順

1. [新規配備の手順](../../implement/installer.md#2-サーバーで確認して展開する)に従い、空の試験用ルートに両サーバーを配備する。`--internal-tls generate --public-https generate` で新しい証明書を用意する。運用中のルートは使わない。
2. [公開パスの設定](../../implement/public-url.md)を両方に反映する。今回の値は `content.listen = "127.0.0.1:28443"`、`content.public_url = "https://localhost:28443/sousarcv3"`、`auth.public_origin = "https://localhost:28443"`、`auth.public_path = "/sousarcv3"`、`authority.listen = "127.0.0.1:29443"`、`content.authority_url = "https://localhost:29443"`。
3. [通常起動](../../implement/deploy.md#起動する)のコマンドごとに標準出力と標準エラーを分ける。HTTPS は `content/tls/public-ca.pem`、相互 TLS は[既存の接続確認手順](../../implement/deploy.md#auth-gateway)と試験用の鍵を使う。証明書検証を有効にしたまま、上の表の順に応答と出力を比較する。接続先の設定を変えるたびに試験用 Content を再起動する。

### 現行ソースの既存テスト

`cargo test --locked --offline -p sousarc-content -p sousarc-authority -p sousarc-transport` で Content 99 件、Authority 21 件、通信共通部 8 件が成功。通常は除外される [PostgreSQL の 1 件](../../../crates/authority/src/mcp/tests.rs#L601) も、専用の一時 DB を作成して個別に実行し、成功した。計 129 件。新しいログの受入試験は含まない。

## 2. 依存関係と実装上の注意

両バイナリの通常依存を以下で確認した。

```sh
for package in sousarc-content sousarc-authority; do
  cargo tree --locked --offline -p "$package" -e normal -f '{p} {f}' --prefix none |
    grep -E '^(tracing[^ ]*|tower-http|log|axum-server|uuid) ' | sort -u
done
```

- `tracing 0.1.44` と `log 0.4.35` はどちらの依存にも含まれる。サーバー自身の [Content](../../../crates/content/Cargo.toml#L10)・[Authority](../../../crates/authority/Cargo.toml#L10) の直接依存に `tracing-subscriber` はなく、ワークスペースのロックファイルにもない。[既定の subscriber](https://docs.rs/tracing/latest/tracing/dispatcher/index.html) はイベントを処理しない。今回は `tracing` の `log` 機能も有効だが、アプリ側で `log` の出力先を登録する処理も見つからなかった。
- `tower-http 0.6.11` の `trace`、`request-id` は現行の両バイナリで無効。試作では比較のためにだけ有効にした。ログ用の識別子に UUID v4 を採用する場合は [ワークスペースの uuid](../../../Cargo.toml#L17) に `v4` を明示し、他の依存から偶然有効になる機能に頼らない。
- `axum-server 0.9.2` は [`accept_error_handler`](https://docs.rs/axum-server/latest/axum_server/struct.Server.html#method.accept_error_handler) を備える。現在の [Content](../../../crates/content/src/main.rs#L606) と [Authority](../../../crates/authority/src/main.rs#L190) は未登録。接続の受け付け中に観測できたエラーだけが対象になる。

<a id="outbound"></a>
### 中継の計測が必要な 5 か所

| 呼び出し元 | 確認する内容 |
| --- | --- |
| [通常のプロキシ](../../../crates/content/src/main.rs#L361) | 認証・文書・OAuth・[旧 MCP](../../../crates/content/src/mcp.rs#L21) など。送信エラーを応答に変換する前に分類する |
| [検索キャッシュの版照合](../../../crates/content/src/main.rs#L235) | キャッシュ利用時も Authority に照会する。再取得に進んだ場合は同じ ID で個々の要求を区別する |
| [検索辞書の HEAD](../../../crates/content/src/search_dictionary.rs#L91) | ローカルの辞書を返す前の認可。上流の拒否と通信失敗を区別する |
| [外部 API の JSON 送信](../../../crates/content/src/external/authority.rs#L120) | [権限の照会](../../../crates/content/src/external/authority.rs#L214)と続く処理に同じ ID を渡す。REST、MCP、ブラウザーセッションを含む |
| [外部 API の画像取得](../../../crates/content/src/external/authority.rs#L197) | JSON 送信を経由しない。応答ヘッダー取得後の読み込み失敗も対象にする |

これらの送信で同じ分類処理を使う。公開側の [認証 API 専用ヘッダー](../../../crates/content/src/main.rs#L375) を他の経路に広げない。[応答本文の取得失敗](../../../crates/content/src/main.rs#L423)や[外部 API のサイズ検査](../../../crates/content/src/external/authority.rs#L151)も 502 になり得るため、送信エラーと区別する。

## 3. 導入案の小規模試作

リポジトリ外の一時 Rust プログラムで、ログの出力と ID の伝達を試した。Axum 0.8.9、Tower HTTP 0.6.11、tracing 0.1.44、tracing-subscriber 0.3.23、axum-server 0.9.2、reqwest 0.12.28、rustls 0.23.46 を使用した。Tower HTTP の一般資料には別版の説明もあるため、0.6.11 のソースと実行結果で照合した。

以下は試作時の出力設定。最終的な JSONL 形式や機密情報の保護は含んでいない。`tracing-subscriber` は既定機能を無効にし、`fmt`、`json`、`registry`、`std` を有効にした。運用用イベントとスパンで `target: "sousarc::ops"` を明示する。[Targets](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/filter/targets/struct.Targets.html) は前方一致なので、この接頭辞の下では安全な項目だけを使う。出力先の絞り込みだけでは、指定したターゲット内の秘密値は除去できない。

```rust
use tracing::{Level, level_filters::LevelFilter};
use tracing_subscriber::{filter::Targets, prelude::*};

fn init_log(level: Level) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let filter = Targets::new()
        .with_default(LevelFilter::OFF)
        .with_target("sousarc::ops", level);
    let layer = tracing_subscriber::fmt::layer()
        .json()
        .with_current_span(true)
        .with_span_list(false)
        .with_writer(std::io::stderr)
        .with_filter(filter);
    tracing_subscriber::registry().with(layer).try_init()?;
    Ok(())
}
```

| 試験 | 観測結果 |
| --- | --- |
| 既定の `TraceLayer::new_for_http()` で DEBUG イベントを有効にする | 合成した URI の動的パスと `?code=…&state=…` が開始・応答の両方に出た。ヘッダー出力を有効にしなくても発生した |
| 外部から指定した `X-Request-ID` に `SetRequestIdLayer` を適用する | 元の値がそのまま残った。外部 ID を捨てる処理が別途必要 |
| 固定の経路名、UUID、専用ターゲット、JSON 標準エラー出力を使う。2 個のルーターに 64 件を並行送信し、別に未一致の 404 を 1 件送る | 10 回実行。各回 64 組で ID は一致し、異なる要求との混同なし。404 にも ID が付いた。入力の ID は採用せず、不正な値や重複も検査した |
| 上と同じ試作で、本文・パス・クエリ・Cookie・Bearer・別ターゲットのエラーと所有者欄に識別用の文字列を入れる | `RUST_LOG=trace` でも試験文字列は運用ログに出なかった。既存の監査出力や全エラー経路を検証した結果ではない |
| 同一プロセスで 2 個のループバック HTTPS サーバーを起動し、内部を [SousARC の相互 TLS](../../../crates/transport/src/tls.rs#L163) で結ぶ | 32 件の並行通信を 10 回実施。計 320 件で、クライアントが受け取った ID と両サーバーのログの ID が一致した |
| 名前不一致と、別の試験用 CA を指定した発行元不明を発生させる | [既存の分類](../../../crates/content/src/auth_gateway.rs#L22)は両方 `server_certificate`。エラーの型から `name_mismatch` と `unknown_issuer` を区別できた。両方で Authority 側には HTTP 要求がなく、接続エラーだけが出た。WARN 以上に絞ってもエラー行に明示した ID は残った |

最後の試験では、Content 相当のクライアントが検証に失敗した。別途、公開 HTTPS に対する curl の名前不一致では、クライアントが拒否しても受信側の接続エラー通知を観測できない例があった。**TLS の詳細は検証した側で記録する。** 接続エラー通知だけで相手の拒否理由を推測しない。

<a id="routing"></a>
### 用途別のファイルへの振り分け

初期案では Content に `access`、`connection`、`upstream`、`db`、`server` を置き、Authority には `upstream` を除く 4 種類を置いた。ファイル名は `ops/access.2026-12-30.jsonl` など。同じ種類のファイルに追記し、WARN 以上を標準エラーにも送った。これは複数出力と保存上限の検証であり、[改訂後のファイル名](files.md)や監査ログの保存保証は検証していない。

Linux の一時ディレクトリで `tracing 0.1.44`、`tracing-subscriber 0.3.23`、`tracing-appender 0.2.5` を使用した。2 つの役割を別プロセスで起動し、各 8 スレッドから合計 128 要求分ずつの模擬イベントを発行した。DB や HTTP の実処理を計測した試験ではない。

| 確認項目 | 結果 |
| --- | --- |
| 種類別の出力 | 1 組の起動で Content 5 ファイル 388 行、Authority 4 ファイル 258 行。全行を JSON として読み、役割・種類・要求 ID の一致を確認 |
| 標準エラーと除外 | Content の警告・エラー 3 行、Authority の警告 1 行を複写。対象外のターゲット、似た名前の `db_raw`、無効な詳細レベルの試験文字列は出力されなかった |
| 再起動と保存上限 | 同日再起動で当日のファイルに追記。過去の DB ファイル 6 個を置き、上限 4 で起動すると当日分込みで 4 個、同日再起動で 3 個になった。別の接頭辞のファイルは残った |
| 初回作成 | 保存上限を設定して未作成のディレクトリを指定すると、起動時に一覧取得エラーが出た。先に専用ディレクトリを作成して解消した。ディレクトリ 0700、各ファイル 0600 を確認 |

<a id="acceptance"></a>
## 4. 本体に組み込むときの受入条件

以下は未実施。試作では実データ、実際の Nginx、ログ収集システム、性能上限を検証していない。

- **起動と更新**　`--build-info` の出力、管理 CLI の終了値、[起動失敗時の診断が 1 回だけ出ること](../../../crates/authority/src/startup_tests.rs#L371)、監査すべき操作の網羅性を確認する。旧監査 JSON の識別子を含む項目を安全な値に移行し、収集側の変更点を明示する。片側のみ更新しても API が使える。
- **要求と中継**　直下と複数階層の公開パス、成功・未認証・認可拒否・404・405・413・5xx、キャッシュ、辞書、画像、REST、MCP の全経路で照合する。上流の HTTP エラーを接続失敗と誤分類しない。公開応答の診断は[既存テスト](../../../crates/content/src/auth_gateway.rs#L87)を維持する。
- **TLS**　名前・発行元・期限・用途・クライアント証明書・接続拒否・タイムアウトを区別する。[起動検査の既存分類](../../../crates/transport/src/tls/verify.rs#L72)と食い違いがないことを確認する。HTTP 未成立の接続に相手の要求 ID を補わない。
- **機密性**　本文、動的部分、OAuth、セッション、認証・復旧、資格情報、エラーに異なる試験文字列を入れる。通常時と TRACE を含む詳細設定で両プロセスの全ファイル、標準出力、標準エラー、代替出力を検査し、改行・制御文字・長い入力による偽のログ行も防ぐ。監査用の識別子を一般の運用ログに複写しない。
- **ストリーミング**　[本文の中継](../../../crates/content/src/main.rs#L431)やダウンロードで、応答生成と転送終了を別に確認する。HEAD、途中切断、読み取り失敗で二重記録や全量バッファリングが発生しない。
- **運用負荷**　出力無効時と有効時の処理量、p95 応答時間、毎秒の行数とバイト数を比較する。遅い出力先、連続 502、収集停止、正常終了を試す。同期書き込みの影響が大きければ、容量を制限したキューと欠落数の通知、終了時の排出を検証する。監査行を運用ログの間引き対象にしない。
- **識別子と参照**　利用者が指定した同じ `request_id` で並行要求を送り、別々の `trace_id` が付くことを確認する。1 要求内の複数中継、再試行、別タスク、停止後の再配送、エラー要約の重複を [ID の仕様](events.md)と照合する。
- **監査の成否**　[証明に失敗しても DB を更新する処理](../../../crates/auth/src/challenges.rs#L611)や、状態変更後に応答を受け取れない場合を試す。未認証の利用者に操作を帰属させず、競合時にも最終結果を二重計上しない。
- **仮名化と鍵交代**　同じ利用者でも世代をまたぐと仮名が変わり、許可された照会だけが旧世代と一致することを確認する。自動・手動交代、再起動、鍵の読込・交代失敗、期限切れ、鍵の破棄、退会後を試す。鍵や原文がログに残らないことを確認する。
- **出力経路**　[Content の機密値を含む入力](../../../crates/content/src/startup_tests.rs#L15)と[Authority の子プロセス検証](../../../crates/authority/src/startup_tests.rs#L365)を参考に、管理コマンド、依存クレート、パニック、初期化前の診断も検査する。許可されていないフィールドを検出し、必要なイベント自体が消えていないことも確認する。
- **保全と配備**　日付切替、同日再起動、容量不足、権限異常、キュー飽和、停止シグナル、異常終了、インストーラによる更新を試す。監査に必要な記録の再配送と、無関係なファイルが削除されないことを確認する。
- **閲覧**　[専用 TUI](viewer.md)でファイル横断・項目別検索、原因の参照、同一イベントの集約を試す。異なる権限、旧版、未知コード、破損行、書き込み途中、制御文字、巨大ファイル、参照切れ・循環、検索中断で情報漏洩や操作不能が起きないことを確認する。
