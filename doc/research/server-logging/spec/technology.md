# 採用クレートと実装境界

調査時点は2026年12月30日、基点は `3baee6554166d22441185fd2cb6553bdfbcf121c`。Context7 のライブラリ解決・概念別照会、公式資料、`Cargo.lock` と対象版の配布ソース、[隔離試験](verification.md)を照合した。Context7 が別版を返した場合は固定版のコードで確認した。以下は次の実装での選定案。今回、ワークスペースの依存関係は変更していない。

## 記録、相関、複数ファイル

| 候補と版 | 判断の根拠 | 初版の使い方 |
| --- | --- | --- |
| [tracing 0.1.44](../../../../Cargo.lock#L4825)、[tracing-core 0.1.36](../../../../Cargo.lock#L4848) | [instrument](https://docs.rs/tracing/0.1.44/tracing/attr.instrument.html) は引数を記録できる。[Instrument](https://docs.rs/tracing/0.1.44/tracing/trait.Instrument.html) は Future の実行ごとにスコープを出入りする | [既存の文書クレート](../../../../crates/documents/Cargo.toml#L28)ほか必要箇所で `attributes` を明示し、`skip_all`。ID・結果は[専用型](safety.md)で渡す |
| [tracing-subscriber 0.3.23](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/layer/trait.Layer.html)（追加） | Layer は購読時の選別やスパンの状態を扱う。[Registry の ID は再利用される](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/registry/struct.Registry.html) | 既定機能を無効化し `std,registry` のみを指定。スパンを選別する Layer を1つ登録し、永続的な ID は別に生成する |
| [Span::follows_from](https://docs.rs/tracing/0.1.44/tracing/struct.Span.html#method.follows_from) | 親子以外のスパン間の因果を表せる。記録した行を後で検索するには発行元、保存期間、イベント単位の ID が必要 | 生存中の区間の補助に限る。ファイル間の因果は `EventRef` と上限付き `RefSet` を[共通契約](contract.md)どおり保存 |
| [MakeWriterExt](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/fmt/writer/trait.MakeWriterExt.html)、複数の fmt Layer | `and` で同じ出力を複数の writer に渡せる。メタデータやレベルによる選別も可能。要約で残す項目の選別や監査確定の保証は別途必要 | 内容と権限が異なる通常行とエラー要約を型から別々に組み立てる。各ファイルを選ぶ処理は [1 枚の表](contract.md)に集約する |
| [tracing-appender 0.2.5](https://docs.rs/tracing-appender/0.2.5/tracing_appender/non_blocking/struct.NonBlockingBuilder.html)（比較） | 容量超過時は破棄か送信側の待機を選べる。`WorkerGuard` 終了時の flush 失敗で下位エラーが stderr に出た。`src/worker.rs:81–88`、`src/non_blocking.rs:282–300` に未通知の I/O 失敗や直接出力がある | [rolling Builder](https://docs.rs/tracing-appender/0.2.5/tracing_appender/rolling/struct.Builder.html) の時刻・ファイル数による管理も比較した。固定名、容量・保持の併用、監査の同期完了通知、障害時の出力制御が必要なので初版では導入しない |
| [Tokio 1.54.1](../../../../Cargo.lock#L4645)、標準ライブラリ | [有界 mpsc](https://docs.rs/tokio/1.54.1/tokio/sync/mpsc/struct.Sender.html#method.try_send) は満杯と閉鎖を区別できる。件数以外の上限とディスクの結果は別途管理する | 専用スレッド、件数とバイト数の事前予約、同期完了の通知、[ローテーション・排出](runtime.md)。非同期ランタイムのワーカーで同期ファイル I/O を行わない |

`cargo tree --locked --offline -p sousarc-content -e normal -f '{p} {f}' --prefix none` と Authority の同等コマンドで機能を確認する。ワークスペース全体と単独ビルドでは依存機能が異なる。[依存の出力監査](server-output.md)を両方で行い、配布版で購読者や logger が追加されていないことを確認する。

## JSONL と保存データ

| 構成 | 選定 |
| --- | --- |
| [Serde](https://serde.rs/field-attrs.html) 1.0.229 と [serde_json](../../../../Cargo.lock#L3668) 1.0.154 | 既存構成を継続。専用型を [to_vec](https://docs.rs/serde_json/latest/serde_json/fn.to_vec.html) で1件ずつコンパクトに生成し、サイズを検査して LF を付ける。生成途中の断片、`to_string_pretty`、任意の Value や自由文を出力しない |
| [JSON Schema 2020-12](https://json-schema.org/draft/2020-12) | [検査用 Schema](schema.md)を共通の契約試験に用いる。Rust の実行時は型と検証関数で制約を課す。行境界や重複キーを失う汎用 map の復号を先行させない |
| [time 0.3.55](../../../../Cargo.lock#L4597) | `formatting,parsing,macros`。UTC 変換後、[固定の書式](https://time-rs.github.io/book/api/format-description.html)で小数3桁。端数を切り捨てる。期間計測は単調時計を使う。時計の補正や別ホストの時差から原因を推定しない |
| [getrandom 0.3.4](../../../../Cargo.lock#L1491)、[uuid 1.29.3](../../../../Cargo.lock#L5011)、[blake3 1.8.9](../../../../Cargo.lock#L386) | OS 乱数を ID と秘密鍵の用途ごとに独立に取得。UUID 解析は本人照合の入力正規化に限定。[keyed_hash による仮名化](audit.md)は Authority のみ |
| [SQLx 0.8.6](../../../../Cargo.lock#L4292)、Fjall 3.1.13 | 既存の比較付き [Batch](../../../../crates/store/src/lib.rs#L12) を監査予約に使う。DB 自身のトレースは遮断し、[両実装の確定境界](sites.md)で計測 |
| serde-jsonlines、simd-json、regex、Ratatui ほか | [Reader の版・機能比較と実装案](reader.md)のとおり、`BufRead` で上限を守ってから Serde で復号。UI と検索処理を分離。ファイル監視の初版は FD と実体の照合で行う |

## TLS と接続の境界

**Content の接続完了、Authority の相互 TLS 検証完了、HTTP 応答は別々の事実である。** 受信側が HTTP へ進む前に拒否すると、同じ内部ヘッダーで相関できない。これは[実測](verification.md)でも確認した。

| 位置 | 実装案と誤集計の防止 |
| --- | --- |
| [Authority](../../../../crates/authority/src/main.rs#L190) と [Content](../../../../crates/content/src/main.rs#L606) の受入 | [axum-server 0.9.2 の Server::map](https://docs.rs/axum-server/0.9.2/axum_server/struct.Server.html#method.map) で既存の RustlsAcceptor を包む。`accept` 呼出しでローカル接続 ID、開始時刻と trace を生成。返された Future で TLS 成否を1度だけ確定し、成功時は返却する service に接続 ID を持たせて要求 extensions に渡す。終了はストリーム寿命を観測した場合のみ。公開側の TLS 失敗は `client.tls`、内部受入は `connection.tls` |
| 受付前の失敗 | [accept_error_handler](https://docs.rs/axum-server/0.9.2/axum_server/struct.Server.html#method.accept_error_handler) は受付ループ・サービス準備・acceptor 内の失敗でも呼ばれる（`src/server.rs:382–424`）。記録済みの acceptor エラーを識別する内側の型を設けて二重計上を防ぎ、未記録のものだけを処理。通知から値を表示せず、証拠がないときは段階を不明とする |
| [Content の内部 HTTPS クライアント](../../../../crates/content/src/main.rs#L485) | [reqwest 0.12.28 の connector_layer](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html#method.connector_layer) に [Tower Service](https://docs.rs/tower/0.5.3/tower/trait.Service.html) を包む Layer を渡す。`poll_ready` と戻り型を維持し、新規コネクタの呼出し・完了・失敗だけを計測。`connect_timeout` はその外側にある。Future 破棄は `unknown`、要求側で確認できたタイムアウトは要求側の結果とする。接続プールの再利用で接続成功を再発行しない |
| 証明書・エラー | [既存の TLS 1.3 設定](../../../../crates/transport/src/tls.rs#L163)と [Content の認証 API 分類](../../../../crates/content/src/auth_gateway.rs#L22)を維持。[rustls 0.23.46 の証明書エラー型](https://docs.rs/rustls/0.23.46/rustls/enum.CertificateError.html)や I/O の種別で判定できたときのみ詳細コードを採用。判別不能なら `TLS_ERROR` 等の上位分類へ。下位エラーの文言・証明書・相手 IP は保存しない |
| 5つの中継経路 | `upstream.request` は送信単位で1つ。`upstream.body` は本文を読んだときだけ別結果とする。接続と送信を1対1に結びつけない。送信層から実接続 ID や切断が取得できない場合は省略を明示し、コネクタの戻りから相手の認証完了や切断を推定しない |

新規接続の内部で DNS・TCP・証明書検証の全段階に時刻が取れるとは限らない。初版では確実に取れる開始、検証の完了もしくは失敗段階、HTTP の開始、観測可能な終了を記録する。再利用時の接続追跡や各ハンドシェイクメッセージの列挙を目的に、TLS 検証の緩和や平文のダンプを導入しない。

## 既存の Store に文脈を渡す方法

現行は[文字列の DB キーと値を受ける Store](../../../../crates/store/src/lib.rs#L25)を共有する。秘密を含む引数はログ基盤へ渡さない。呼出しの多いこの境界だけは次の規約で計測し、各呼出元への変更を抑える。

1. 各入口が `LogContext` を明示的に渡し、要求・ジョブごとの Future へ [Tokio の LocalKey::scope](https://docs.rs/tokio/1.54.1/tokio/task/struct.LocalKey.html#method.scope) で同じ値の読み取り専用コピーを束縛する。ストア側は `try_with` で親のコピーを取得し、呼び出し単位の子 span を作る。外側にスコープがなければ関連なしの新規ルート。スレッドローカルな直前値やグローバルな現在ユーザーを使わない。`spawn` は渡された文脈で再度 scope し、`spawn_blocking` はコピーした値をクロージャに渡す。
2. [Authority の open](../../../../crates/authority/src/config.rs#L40) と [Content のハンドル DB](../../../../crates/content/src/main.rs#L554) で、計測付き open の結果を `SharedStore` と終了ハンドル、取得できた `EventRef` に分ける。アプリが `component.ready` で参照するのはこの ID。従来の移行用 open も診断禁止規則を守る。実装は既存の Store を包んで各操作の終端を一度計測し、ドライバーの比較・期限・確定段階だけを同一操作用の小さな状態に記録する。`commit` から `commit_before`、走査の内部呼出しを再計上しない。
3. DB 障害を返すときは既存のエラー判別を維持し、必要な呼出元にだけ型付きの `EventRef` を渡す。成功時の `bool` や既存のレコード形式を ID で置き換えない。途中で呼出元が消える書込は最終結果を作業側で一度だけ確定し、外側の中断と区別する。配送処理の DB 操作は通常の件数と障害に限定し、監査予約を再帰生成しない。
4. [PgPoolOptions::after_connect](https://docs.rs/sqlx/0.8.6/sqlx/pool/struct.PoolOptions.html#method.after_connect) で新規の実接続成立を観測し、取得・返却は `db.pool`、初期化成功は `db.open`、[Pool::close().await](https://docs.rs/sqlx/0.8.6/sqlx/struct.Pool.html#method.close) 完了は `db.close` とする。個々の物理切断を確認できないときはプール閉鎖の記録に限定。Fjall は使用中のハンドルを解放して同期・終了を確認できた範囲を記録する。いずれも終了待ち超過を閉鎖成功にしない。
5. `Batch` でレコードの作成・更新・削除を区別するには、ドライバー内で既知の比較条件と確定した書込みだけを用いる。比較なしの上書きや複合変更は `commit_before` と合計件数に留める。ログ用に追加の行読み出しを行わない。個別のキーや値を渡さず、一操作の終端を重複発行しない。

`security.operation` の復旧メールや本人を照合できない経路では、DB 操作の有無、件数、SMTP の成否を同じ要求 ID に付けると利用者の存在を推定できる。機密区間を子タスクへ引き継ぎ、成功した下位処理の個別記録は TRACE でも出さず、失敗は要求との参照を外した定期集計に限定する。`http.response` は受付結果を記録し、補助処理と別の事実にする。時刻・件数からの推定可能性は残るため、[閲覧権限と期間](runtime.md)も制限する。
