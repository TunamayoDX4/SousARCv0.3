# JSONL の形式と関連付け

> このページは先行調査です。今回の実装分担には [ログ仕様の該当章](spec/contract.md) と [担当別指示](spec/work.md) を参照してください。

同時に複数の利用者が操作しても、[閲覧ツール](viewer.md)で 1 回の要求を選び、その中の処理と直接の失敗原因をたどれるようにする。[サーバーログの設計案](README.md)では、処理のまとまり、呼び出し関係、個々の出来事を分けて表現する。

## 1 行に記録する項目

UTF-8 の JSON オブジェクトを 1 行に 1 件保存する。以下はスキーマ第 1 版の案。識別子に利用者や業務データの値を含めず、[許可した項目](privacy.md)だけを記録する。

| 項目 | 付与条件と用途 |
| --- | --- |
| `schema_version`、`timestamp`、`service`、`level` | 全件。形式の版、UTC の発生時刻、`content` または `authority`、重大度 |
| `category`、`event`、`log_event_id` | 全件。元の分類、固定のイベント名、発生ごとに発行する一意の ID。複写時も変えない |
| `trace_id` | 一連の要求やジョブの単位。HTTP では問い合わせ ID と兼ねる。初期案の `http_id` を統合する |
| `span_id`、`parent_span_id` | 処理区間と呼び出し元。並行する内部要求や再試行は区間を分ける。先頭の区間に親はない |
| `connection_id` | 接続を実際に区別できる側で発行するローカルな ID。接続の再利用があるので要求 ID と区別する |
| `refs` | 原因や再試行など、関連が分かっているイベントへの参照。要素は `relation` と `log_event_id` の組 |
| `operation`、`outcome`、`code`、`stage`、`duration_ms` | 対象の操作、[結果](privacy.md#outcomes)、固定の診断コード、観測した段階、所要時間を該当時に付ける |
| `actor_hash`、`key_id` | Authority の本人照合が必要な監査記録に限定する。一般の運用ログやエラー要約には出さない |

`trace_id` と `span_id` は [OpenTelemetry のログモデル](https://opentelemetry.io/docs/specs/otel/logs/data-model/#field-traceid)を参考にした。内部の [`tracing::span::Id`](https://docs.rs/tracing/0.1.44/tracing/span/struct.Id.html) は購読処理の中で有効な値なので、プロセスや再起動をまたぐ識別子にはログ用の値を発行する。外部の収集サービスの導入や通信規格への準拠は前提にしない。

<a id="example"></a>
## 例　証明書の名前不一致から 502 まで

次の 2 行は Content の `conn_authority.log` と `access.log` に各 1 件出す案。値は説明用。後者の `refs` から原因の行へ戻れる。

```jsonl
{"schema_version":1,"timestamp":"2026-12-30T09:00:00.003Z","service":"content","level":"ERROR","category":"conn_authority","event":"upstream.failure","log_event_id":"a4ffce89-b35e-432c-92c0-cf12afc0cba6","trace_id":"4736085e-113c-40e3-a732-ffbddb5b18d4","span_id":"ce03a1e4df411982","parent_span_id":"32f117034e24c168","operation":"auth.options","outcome":"failure","stage":"server_certificate","code":"TLS_SERVER_NAME_MISMATCH","duration_ms":3}
{"schema_version":1,"timestamp":"2026-12-30T09:00:00.004Z","service":"content","level":"ERROR","category":"access","event":"http.response","log_event_id":"36c5c744-0fcb-4362-8d89-b1c72b4f4004","trace_id":"4736085e-113c-40e3-a732-ffbddb5b18d4","span_id":"32f117034e24c168","method":"GET","route":"auth.options","status":502,"duration_ms":4,"refs":[{"relation":"caused_by","log_event_id":"a4ffce89-b35e-432c-92c0-cf12afc0cba6"}]}
```

- 2 行は同じ `trace_id` を持つ。中継は HTTP 受付の子区間であり、二つの `log_event_id` は異なる。`error.log` に要約を出す場合は、対応する元の ID を使う。
- 接続段階で止まったため Authority には HTTP 要求が届いていない。受け付け側で接続エラーを観測できても、この `trace_id` を補わない。
- `refs` の関係には原因 `caused_by`、再試行 `retry_of`、復旧 `recovery_of`、その他の関連 `related_to` を想定する。過去のログ本文を保持せず、必要な参照だけを件数に上限を設けて引き継ぐ。離れたサーバーで相手のイベント ID が分からないときは `trace_id` で探す。

## 要求を処理する間の引き継ぎ

1. **入口で発行する。** Content は外部入力の `X-Request-ID` を採用せず、要求ごとにランダムな ID（例は UUID v4）を作る。API 応答の `X-Request-ID` と運用ログの `trace_id` に使う案。キャッシュされる静的素材には付けない。[W3C のプライバシー上の注意](https://www.w3.org/TR/trace-context/#privacy-considerations)も参照。
2. **ルーターの外側で計測する。** [Content](../../../crates/content/src/main.rs#L754) と [Authority](../../../crates/authority/src/main.rs#L277) で認可拒否や 404 も拾う。メソッド名と経路名を固定の許可リストに対応付ける。[汎用 API 経路](../../../crates/content/src/main.rs#L751)では既知の処理だけを分類し、不明なら `api`、未一致なら `unmatched` とする。生の URI を出さない。
3. **中継ごとに区間を分ける。** [全 5 経路](verification.md#outbound)で相互 TLS の内部要求に ID と呼び出し元の情報を渡す。Authority は信頼された経路で形式が正しい単一の値だけを採用する。欠落、重複、不正な値、旧版との混在では新規発行し、ID のために要求を拒否しない。
4. **非同期処理を明示的に関連付ける。** 要求の拡張領域で識別子を保持し、Future に [`Instrument`](https://docs.rs/tracing/0.1.44/tracing/struct.Span.html#in-asynchronous-code) を適用する。`Span::enter` のガードを `.await` をまたいで保持しない。別タスクにも必要な ID を渡す。親の INFO が無効でも ERROR の行から追えるようにする。
5. **独立した処理に切り替える。** 定期処理には専用の識別子を発行する。再配送などで元の処理との関連が必要な場合だけ、記録しておいた ID を参照する。並行処理の直前の行や、時刻が最も近い行を自動的に原因としない。

既存の文書操作の `request_id` は[外部入力](../../../crates/documents/src/mutations/external_edit.rs#L332)から[文書確定イベント](../../../crates/documents/src/mutations.rs#L886)に引き継がれる。文書の `request_id`・`event_id`、MCP の RPC ID、セッションやアカウントの値をログの関連付けに流用しない。逆にログ用の ID も認可、業務上の重複排除、キャッシュキーには使わない。
