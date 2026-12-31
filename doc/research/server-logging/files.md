# 用途別のログと保存方法

> 以下は初期の設計案です。現在の Linux 配備では役割別ログだけを専用 GID と 2750/0640 で委任できます。 [現行の運用手順](../../implement/logging.md#view) を参照してください。
>
> 初期の実装分担は [ログ仕様の該当章](spec/runtime.md) と [担当別指示](spec/work.md) に記録しています。

HTTP の応答、TLS 接続、DB 操作、利用者の操作結果は、それぞれ別の段階で確定する。障害を調べるときに必要な記録だけを選べるように、[サーバーログの設計案](README.md)では役割と用途ごとにファイルを分ける。以下は実装前の案で、[初期の試作](verification.md#routing)とはファイル名や出力項目が異なる。

## 保存先と記録する内容

[配備ルートの定義](../../../crates/layout/src/paths.rs#L66)に合わせて、`<配備ルート>/var/log/sousarc/authority/` と `<配備ルート>/var/log/sousarc/content/` に置く。稼働中のファイル名は固定し、拡張子が `.log` でも中身は UTF-8 の JSONL とする。接続ごと、利用者ごとにファイルを増やさない。

| ファイル | Authority | Content |
| --- | --- | --- |
| `error.log` | 運用上の対応が必要な失敗の要約 | 同左 |
| `application.log` | 起動、停止、設定読込、DB の準備完了、文書・画像の定期処理 | 起動、停止、Web 待受、内部通信用の設定、ハンドルの整理 |
| `db.log` | Fjall または PostgreSQL の初期化、操作、遅延、失敗 | 外部連携に使う Fjall の初期化、操作、遅延、失敗 |
| `conn_content.log` | 内部接続の受け付けと相互 TLS の検証結果 | 作成しない |
| `conn_authority.log` | 作成しない | Authority への接続、各中継の所要時間、応答または失敗した段階 |
| `user_important_ops.log` | アカウント登録や重要な状態変更の確定結果 | 対応する要求の受付・中継と観測できた結果 |
| `user_security_ops.log` | 認証・再認証、認証器、復旧、PAT、OAuth の操作結果 | 対応する要求の受付・中継と観測できた結果 |

各サーバーで上記 6 種類を基本とする。Content は認証情報を解析して利用者を特定せず、[Authority が記録する確定結果](privacy.md#outcomes)と `trace_id` で照合する。

**追加を提案するファイル**

| ファイル | 対象 | 調査に使う項目 |
| --- | --- | --- |
| `access.log` | 両方 | API ごとにメソッド、固定の経路名、HTTP 状態、応答生成までの時間、`trace_id`。認可拒否、未一致の経路も含める |
| `conn_client.log` | Content | ブラウザーや前段のプロキシから受けた接続、公開側 TLS の失敗。HTTP 要求の前に止まった場合も記録できる |

HTTP では一つの接続上で複数の要求を処理できる。追加ファイルを採用しない場合も、応答と接続のイベントは区別し、どのファイルで検索できるかを決める。

## 重大度とエラーの集約

`level` は運用上の重大度、`outcome` は操作の結果を表す。例えば未ログインの `/auth/me` が返す 401 は通常の観測値であり、認証用 DB が利用不能な場合とは区別する。

| レベル | 記録例 |
| --- | --- |
| `ERROR` | 起動不能、DB 障害、証明書検証の失敗で中継不能、監査記録を保存できない状態 |
| `WARN` | 処理の遅延、回復可能な再試行の増加、同種の接続拒否の集計 |
| `INFO` | 起動完了、通常の応答、認証の成功や通常の拒否 |
| `DEBUG` | DB 操作種別、件数、処理時間、再試行の経過 |
| `TRACE` | 一時的に有効にする個々の処理段階。禁止項目は他のレベルと共通 |

`error.log` には元の `log_event_id` を引き継いだ安全な要約を出す。時刻、サーバー、コード、操作、結果、必要な関連 ID に限定し、監査用の仮名や生の例外を複写しない。読み手は同一イベントの複写を 1 件として数える。原因のイベントとその結果として返した 5xx は別々に記録し、障害件数の集計単位を決めておく。

原案では Authority は残り 5 種類、Content はアプリケーション・DB・内部接続の 3 種類が集約対象。両サーバーとも監査処理自体の障害を見落とさないため、**すべての種類から安全に要約できる ERROR を集める**案を推奨する。通常のログイン拒否や、未認証の相手からの接続失敗を一律に重大障害にしない。

## 接続と中継の計測

- Content 起動時の [HTTPS クライアントの構築](../../../crates/content/src/main.rs#L485)は、設定と証明書を読み込む処理。実際に Authority へ接続できた時点とは区別する。
- DNS、TCP、TLS、サーバー証明書、クライアント証明書、HTTP の送受信を、実際に観測できた範囲で分類する。TLS は検証した側で原因を残す。未検証の相手を正規の Content と断定しない。[受け付け時のエラー通知](https://docs.rs/axum-server/latest/axum_server/struct.Server.html#method.accept_error_handler)だけで全過程の取得は保証できない。
- 接続できなかった場合、上流が HTTP 503 を返した場合、ヘッダー取得後の[本文転送](../../../crates/content/src/main.rs#L431)が失敗した場合を分ける。転送失敗時は応答生成済みの状態を保持し、判別できない原因は不明とする。
- 一つの要求から複数の中継が発生した場合、[処理ごとの識別子](events.md)を付ける。処理が重なるため、遅延の調査では時間を単純に合計しない。

<a id="db"></a>
## DB ログに何を残すか

| 計測箇所 | 方針 |
| --- | --- |
| Content の [HandleStore::open](../../../crates/content/src/external/handles.rs#L100) | ローカルの Fjall を開く処理。定期回収など HTTP 外で発生した操作にはジョブ名を付ける |
| Authority の [Database::open](../../../crates/authority/src/config.rs#L39) | 選択したドライバーと初期化の成否を記録する。[PostgreSQL のプール接続](../../../crates/postgres/src/lib.rs#L48)とテーブル初期化を区別する |
| [共通の Store](../../../crates/store/src/lib.rs#L30) | `get`、`scan`、`scan_limited`、`scan_before`、`commit_before` の呼び出しを計測する。ラッパーを置くなら各実装にそのまま委譲し、既定メソッドへの置き換えや二重計測を避ける |

通常は開始時の DB 初期化、失敗、しきい値を超えた遅い操作を記録する。通常の読み書きが大量に出ると障害箇所が埋もれるので、全件記録は DB の詳細レベルを一時的に有効にしたときに限る。記録項目はドライバー、操作名、所要時間、結果分類、要求に属する場合の `trace_id`。SQL 本文、バインド値、キー、接続文字列、エラー全文は出さない。

[Fjall](../../../crates/fjall/src/lib.rs#L176) は組み込み DB であり、ネットワーク接続は発生しない。[PostgreSQL](../../../crates/postgres/src/lib.rs#L314) もプールを使うため、DB 操作回数と実接続数は異なる。共通層で測る時間は呼び出し全体。接続待ちや SQL 実行の内訳にはドライバー側の追加計測が必要になる。[確定結果の false](../../../crates/store/src/lib.rs#L70) は期限到達や比較不一致を含むため、DB エラーと区別する。

## 出力先の初期化と障害時の動作

1. [`--build-info`](../../../crates/layout/src/runtime.rs#L40) の分岐を先に処理する。通常の Content 起動と Authority の `serve` で、各バイナリが一度だけ出力先を登録する。初期化前の障害は [StartupError](../../../crates/startup/src/lib.rs#L84) の日本語診断を安全な項目に絞って一度だけ出す。
2. `tracing` と `tracing-subscriber` を使い、許可した出力元に限って通常は INFO 以上を記録する。カテゴリごとに詳細度を変更できるようにし、監査の記録条件は独立させる。外部クレートも含めた一括の詳細出力を避ける。
3. [フィルターと複数の出力先](https://docs.rs/tracing-subscriber/latest/tracing_subscriber/fmt/writer/trait.MakeWriterExt.html)で同じ安全な行を複数箇所に出せる。監査行から項目を絞った要約を作る場合は、振り分け前に専用の型へ変換する。標準エラーや [journal](../../../crates/xtask/src/preview/systemd.rs#L38) にも同じ禁止項目を適用する。
4. 通常のログを非同期に出す場合はキューに上限を設け、欠落件数と書き込み失敗を別々に監視する。`tracing-appender` は[既定で満杯時に破棄する](https://docs.rs/tracing-appender/latest/tracing_appender/non_blocking/struct.NonBlockingBuilder.html#method.lossy)。[WorkerGuard](https://docs.rs/tracing-appender/latest/tracing_appender/non_blocking/index.html) を正常終了まで保持し、停止時に残りを書き出す。障害通知は失敗した出力先に再送せず、標準エラーなどに回数を抑えて出す。

### 保存を保証する操作

重要な状態変更の記録を必ず残す場合は、業務更新と監査イベントの保存を同じ DB 更新で確定し、後から JSONL へ書き出す案がある。再配送時は同じ `log_event_id` を使い、読込時の二重集計を防ぐ。これは [Transactional Outbox](https://docs.aws.amazon.com/prescriptive-guidance/latest/cloud-design-patterns/transactional-outbox.html) の考え方で、SousARC にも[文書更新と配送予約を同じバッチに入れる例](../../../crates/documents/src/hooks.rs#L101)がある。監査用の保存内容・完了条件は別途定義する。

状態変更のない拒否、DB 自体の停止、監査記録の保存に失敗した場合は個別に扱う。操作を中止する範囲と、縮退して通知する範囲は未決定。ファイル追記だけでは異常終了時の保存や改ざん検知を保証できない。

### 保存期間、容量、権限

- **保存期間の例**として、アクセス・接続・DB は 14 日、アプリケーションは 30 日、エラーは 90 日、監査 2 種は 180 日を検討した。いずれも未決定。参照先の保存期限が先に切れる場合を考慮し、[仮名化鍵の保持](privacy.md#keys)とも整合させる。
- UTC 日次で切り替え、種類ごとに保存期間と容量上限を設定する案。固定の現行名を維持する方式は要検証。[日付入りファイルの生成](https://docs.rs/tracing-appender/latest/tracing_appender/rolling/fn.daily.html)と[ファイル数の上限](https://docs.rs/tracing-appender/latest/tracing_appender/rolling/struct.Builder.html#method.max_log_files)だけでは日数や総容量を保証できない。削除対象は管理下の正規のログ名に限り、リンクや無関係なバックアップをたどらない。
- Unix では[配備時の規則](../../../crates/installer/src/permissions.rs#L288)と[起動時の umask](../../../crates/layout/src/runtime.rs#L44)を踏まえ、ディレクトリ 0700、ファイル 0600 を基本にする。[専用ディレクトリへの配備](../../../crates/installer/src/permissions/unix.rs#L44)では両サービスが同じ利用者で動き得る。ファイル分割だけで閲覧権限は分かれないため、OS の権限や閲覧用の受け渡し方法を定める。

## 方式を選んだ理由

| 方式 | 判断 |
| --- | --- |
| 各所で `eprintln!` を追加 | 起動時の診断には標準エラーを使える。通常の処理では、個別の出力を増やすと並行する要求の関連付けや機密情報の保護が難しくなる |
| `tracing` と Axum のミドルウェア | 第一候補。既存の依存関係を生かし、許可した項目と ID の扱いを両サーバーで共有できる |
| Tower HTTP の汎用レイヤー | 既定の [トレース](https://docs.rs/tower-http/latest/src/tower_http/trace/make_span.rs.html)は URI を含み、[要求 ID 層](https://docs.rs/tower-http/latest/tower_http/request_id/index.html)は既存値を保持する。採用時は両方の挙動を変更し、[5xx で応答・失敗の両コールバックが走る](https://docs.rs/tower-http/0.6.11/tower_http/trace/index.html#on_response)場合の二重記録も防ぐ |
| 外部の分散トレース基盤 | 複数ホストのログ照合や遅延分析で必要になった時点で検討する。最初の導入に外部サービスは必要ない |
