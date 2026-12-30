# JSONL v1 の契約と関連ログのたどり方

一つの出来事に一つの `log_event_id` を付ける。要求全体は `trace_id`、処理区間は `span_id`、原因などの明示的な関係は `refs` でたどる。これらはすべてログ専用で、業務データの識別子や認証の証拠には使わない。

## 保存先と転記規則

`<配備ルート>/var/log/sousarc/authority/` と `<配備ルート>/var/log/sousarc/content/` に各6本を置く。先頭の `/` は[配備ツリー内の論理パス](../../../../crates/layout/src/paths.rs#L5)。実パスは [Layout::log()](../../../../crates/layout/src/paths.rs#L137) で解決する。各ファイル名の `.log` を除いた部分が `category` になる。`error` は転記先だけに使う。

| 用途 | Authority の稼働中ファイル名（案） | Content の稼働中ファイル名（案） | `error.log` にも記録する ERROR |
| --- | --- | --- | --- |
| 障害の要約 | `error.log` | `error.log` | 再転記しない |
| 起動、停止、機能準備、HTTP、公開側 TLS、定期処理 | `application.log` | `application.log` | 両方 |
| DB 初期化、接続・終了、検索・更新 | `db.log` | `db.log` | 両方 |
| 相互 TLS、内部中継、切断 | `conn_content.log` | `conn_authority.log` | 両方 |
| アカウント登録、プロフィール変更など | `user_important_ops.log` | `user_important_ops.log` | Authority のみ |
| 認証、復旧、権限操作など | `user_security_ops.log` | `user_security_ops.log` | Authority のみ |

- 通常行は `projection=full` で1か所に出す。`ERROR` のうち上表に該当するものだけ `projection=error` を同じサーバーの `error.log` に1行追加する。**許可項目だけで要約専用の型を構築する。**
- 要約は下記の共通必須項目のうち `projection` だけを変え、`code` と、元にある場合の `parent_span_id`・`outcome` だけを加える。元の時刻、分類、ID を保つ。監査の仮名、鍵世代、操作詳細、参照先を複写しない。Content の監査行を意図的にアプリへ二重転送しない。記録装置自体の故障は別事象 `log.health` とする。
- 二つの分類に関わる場合は観測した事実ごとに分ける。例として DB 接続の成立は `db.open`、DB を利用する機能の準備完了は `component.ready`。別 ID とし、後者から前者に `related_to` を張る。転記と再配送は同じ ID で集計時に1件。接続失敗と 502 応答は別 ID で、影響を受けた要求数は `trace_id` の異なり数で数える。
- `ERROR` は起動不能・内部通信不成立・保存不能など運用対応が必要な障害。正規の Content としての条件を満たさず相互 TLS を完了できない場合も内部接続障害とする。`WARN` は回復可能な遅延や再試行、`INFO` は通常の結果や想定内の拒否、`DEBUG` は個別 DB 操作等、`TRACE` は処理段階。401 や入力不備を一律 ERROR にしない。秘密の禁止は全段階で同じ。

## 1行の形式

[JSON Lines](https://jsonlines.org/) のうち、UTF-8、BOM なし、単一のオブジェクト、末尾の LF を含め **16,384 バイト以内** に限定する。空行、重複キー、未知フィールド、`null`、実改行を含む値、自由記述、入れ子の任意マップは不可。任意項目は値がなければ省く。仕様の機械検査用に[JSON Schema と試験データ](fixtures.md)を用意した。

| 項目 | 型・条件 |
| --- | --- |
| `schema_version`、`timestamp` | 必須。整数 `1`、UTC の発生時刻 `YYYY-MM-DDTHH:mm:ss.sssZ`。キュー投入前に確定し、再配送でも不変 |
| `service`、`level`、`category`、`projection`、`event` | 必須。`authority` / `content`、上記大文字5段階、元分類、通常行／要約、固定イベント名 |
| `log_event_id`、`trace_id`、`span_id` | 必須。前二つは各16バイト、後者は8バイト。独立に生成する非零乱数を小文字16進で32桁／16桁。ハイフンなし |
| `parent_span_id`、`connection_id` | 親が存在すればその8バイト ID。接続を実測できた側だけ16バイトのローカル ID。いずれも非零、小文字16進 |
| `refs` | `{relation,log_event_id}` の配列。1〜8件。同一の組・自己参照は不可。参照なしなら項目ごと省略 |
| `outcome` | 結果がある場合に必須。`success`（完了）、`denied`（規則による拒否）、`failure`（処理不能）、`unknown`（相手側の結果を確定できない）。処理途中の観測には付けない |
| `operation`、`stage`、`code` | 登録済みの操作・段階・診断コード。WARN、ERROR および `failure` は必ず `code` を持つ。メッセージは[コード表](diagnostics.md)から表示 |
| `method`、`route`、`status` | HTTP 観測時。固定メソッド（`QUERY` を含む）・固定経路名・取得済みの状態 100〜599。未知のメソッドは `OTHER`。生の URI は禁止 |
| `driver`、`duration_ms`、`count`、`attempt` | `fjall` / `postgresql`、単調時計による経過ミリ秒（端数切捨て）、件数、試行番号（1始まり）。非負整数、上限は [Schema](schema.md) の通り。集約値は上限で飽和 |
| `actor_hash`、`key_id` | [本人帰属できる Authority 監査行](audit.md)だけ。64桁の小文字16進と非零16桁の公開世代を必ず対で出す |
| `previous_key_id`、`next_key_id`、`reason` | Authority の鍵交代の通常行に限定。公開世代と `initial / scheduled / manual / emergency`。初回は旧世代なし、失敗時は未有効の新世代を出さない |

### 初期のイベントと記録責任

[現行の計測点](sites.md)に対して、下表の型を使い分ける。`event` は記録の種類、`operation` はその中で実行した処理。新設・廃止時は共通担当が型、コード表、Schema、正常例と拒否例、閲覧説明を同じ変更で更新する。

| 分類 | `event` | 通常行の規則 |
| --- | --- | --- |
| application | `service.start`、`service.stop`、`component.ready`、`job.run`、`log.health` | 起動・停止の段階、機能の準備結果、回収・再配送などの処理結果、出力障害や欠落件数 |
| application | `http.response`、`http.body`、`client.tls` | 後述の秘匿対象を除く。応答生成には method、route、status、duration_ms。本文転送終了・中断は別結果。公開 TLS は Content のみ |
| application | `resource.operation` | 許可した operation と outcome 必須。文書・画像の確定、閲覧やハンドル操作、認証設定・セッション・OAuth 公開情報の照会など。本人や資源の識別子は残さない |
| db | `db.open`、`db.pool`、`db.operation`、`db.close` | driver 必須。操作には operation、所要時間。作成・更新・削除を伴う確定は INFO、通常の個別読取は DEBUG。比較不一致・期限到達で `false` のときは `outcome=denied`、`DB_NOT_APPLIED` とし、業務成功や DB 障害と扱わない |
| conn_content / conn_authority | `connection.tls`、`connection.close`、`upstream.request`、`upstream.body` | 秘匿対象の要求・本文は発行しない。接続を確認した段階だけを記録。上流要求と本文の結果は Content 側。相手の HTTP エラーは受信成功と状態コードを記録 |
| user_important_ops | `account.operation` | operation と outcome が必要。Authority は登録確定・表示名更新、Content は対応する経路の中継結果。ID 変更と削除は対象機能追加時 |
| user_security_ops | `security.operation` | operation と outcome が必要。認証・再認証・復旧・認証器・PAT・OAuth・外部権限など。Content で確定結果を判定できないときは `unknown` |
| user_security_ops | `key.rotation`、`audit.lookup` | Authority 限定。交代の理由と結果、照会の成否と件数。対象者・照会者の生識別子や検索語は載せない |

[全コードと運用時の確認先](diagnostics.md)から代表例を挙げる。表示は日本語の静的辞書から引く。コードの意味を後から流用しない。

| コード | 意味 | 確認先 |
| --- | --- | --- |
| `TLS_SERVER_NAME_MISMATCH` | Content が Authority の証明書の名前を検証できなかった | 配備設定の `content.authority_url` と証明書の SAN を管理側で照合 |
| `CONNECT_REFUSED` | 接続先で TCP 接続が拒否された | Authority の稼働・待受・ポート |
| `HTTP_5XX` | エラー応答を生成した | 同じ要求の `caused_by` と上流の HTTP 状態。これだけで TLS 障害とは判断しない |
| `DB_UNAVAILABLE` | 永続化層を利用できない | DB の稼働・接続枠・容量。確定不明なら同一操作を盲目的に再実行しない |
| `AUDIT_UNAVAILABLE` | 保護対象の監査予約または保存に問題がある | 鍵世代、未配送件数、保存先の権限・容量を確認 |
| `LOG_IO` | ログの作成・書込・同期に失敗した | 該当役割の記録先と縮退通知を確認 |

## 非同期処理とサーバー間の伝搬

1. **発行する。** Content はルーターの外側で公開入力の `X-Request-ID`、内部用ヘッダー、`traceparent` 等を捨てる。ルートの新しい `trace_id` と `span_id` を作り、要求 extensions に格納する。認可前の拒否、404、405、413 でも同じ扱い。非キャッシュの API 応答だけ `X-Request-ID` を上書きし問い合わせ ID とする。共有キャッシュ、静的ファイル、リダイレクト先 URL へは渡さない。秘匿対象は下の規則を優先する。
2. **上流に渡す。** [通常](../../../../crates/content/src/main.rs#L361)・[キャッシュ照合](../../../../crates/content/src/main.rs#L239)・[辞書 HEAD](../../../../crates/content/src/search_dictionary.rs#L99)・[外部 JSON](../../../../crates/content/src/external/authority.rs#L137)・[画像](../../../../crates/content/src/external/authority.rs#L209)の各送信で子 span を新設。転送ヘッダーを選別した後に `X-SousARC-Trace-Id` と `X-SousARC-Parent-Span-Id` を各1値、現在の trace と送信 span で設定する。外部サービスや OAuth の外向き通信には付けない。
3. **受ける。** Authority は相互 TLS 検証済みの Content 専用経路だけで両値が単一、規定長、小文字16進、非零なら継承し、受信側の新しい子 span を切る。片方欠落、重複、結合値、不正、旧版、信頼不明では両方を捨てて新規ルートとする。ID の不備だけで本来の要求を拒否しない。接続認証自体に失敗した場合は要求を通さない。HTTP 到達前の TLS は独自の trace とし、近い時刻から結ばない。
4. **並行処理を分離する。** `LogContext` は所有する ID と明示的な参照だけを持つ。子タスクは生成時に親 ID をコピーし新規 span を持つ。非同期は [Instrument](https://docs.rs/tracing/0.1.44/tracing/struct.Span.html#in-asynchronous-code) を Future ごとに適用し、`enter()` のガードを `.await` 越しに保持しない。フィルターや再起動に依存する `tracing::span::Id` は永続化しない。定期ジョブは別 trace。接続再利用でも要求は毎回別 trace。
5. **必要な因果だけ渡す。** 記録処理が返す `EventRef` はイベント ID のみ。`RefSet` に直接原因 `caused_by`、直前の試行 `retry_of`、復旧対象 `recovery_of`、他の既知の関連 `related_to` の順で重複を除いて最大8件、同順位は呼出元の指定順で保持する。兄弟で共有する「直前のログ」や過去の本文は持たない。伝播するのは実際に受け取った参照のみ。前の試行 ID が取れなければ省略し、サーバー間では trace を用いる。永続再配送の同一結果は新規 ID を発行しない。

文書の [request_id](../../../../crates/documents/src/mutations/external_edit.rs#L332)、文書イベント ID、RPC ID、アカウント、Cookie、鍵世代を相関 ID に流用しない。ログ用 ID も認可・キャッシュ・業務上の重複排除には使わない。[W3C Trace Context のプライバシー上の考慮](https://www.w3.org/TR/trace-context/#privacy-considerations)を参照した独自の内部規約である。

## 復旧要求を秘匿する例外

[復旧メールの不一致](../../../../crates/auth/src/flows.rs#L650)は即時 202 となり、[一致時だけ送信を待つ](../../../../crates/auth/src/flows.rs#L675)。[処理基盤の失敗](../../../../crates/auth/src/router.rs#L59)は 503 になり得る。個別の状態や処理時間から存在を推定できるため、`recovery.start` と `recovery.email` では以下を両役割の通常規則より優先する。

- ルート判定時に出力制限を設定し、抽出失敗、上流、DB、SMTP、子タスク、本文の終了、TRACE、要約、タイムアウトまで保持する。外部ヘッダーから制限の解除を許さない。経路の識別は[既存の定義](../../../../crates/auth/src/router.rs#L347)に合わせ、本文を解析し直さない。
- 到達した役割ごとに、本人照合前の入口で `security.operation`、該当 operation、`stage=start`、`level=INFO`、`outcome=unknown` を1件だけ記録する。個別行は必須項目とこの3項目（operation、stage、outcome）のみ。両側は独立の新規ルートとし、この要求に限って内部相関ヘッダーの付与・継承と公開の問い合わせ ID を省く。仮名、存在有無、結果の詳細、件数、所要時間、参照、接続 ID を出さない。
- この処理に属する個別の `http.response`、`http.body`、上流送信・本文、DB、メールは発行しない。実接続の観測を要求と結び付けない。送信・処理基盤の障害は定期処理の別 trace に集約し、`job.run` の `auth.recovery.summary` と固定コードで通知。特定の1要求に対応する時刻・件数・状態別の内訳は示さない。
- 復旧証明の検証と置換は、別経路で本人を確認した後に[監査の確定条件](audit.md)に従う。本規則はログ上の推測を減らす。実際の HTTP 応答・所要時間の相違そのものを解消する場合は、別途認証 API の変更を検討する。
