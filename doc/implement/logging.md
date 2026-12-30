# JSONL ログの設定と運用

障害を調べるときは [閲覧手順](#view) から始めます。本人からの問い合わせには [Authority の照会手順](#lookup) を使います。一般の閲覧者には原本、サービスの実行権限、照会用の鍵を渡しません。[導入・更新と切り戻し](#deploy) と [検証記録](logging-verification.md) も参照してください。

## 保存場所と分類

`ROOT` は配備ルートです。専用配備でのログは `ROOT/var/log/sousarc/authority/` と `ROOT/var/log/sousarc/content/` に分かれます。システム配備では `ROOT` は `/` です。起動するサービスごとに次の6本を作ります。

| Authority | Content | 記録する事実 |
| --- | --- | --- |
| `application.log` | `application.log` | 起動・停止、機能の準備、HTTP の結果、文書・画像・ジョブの操作 |
| `db.log` | `db.log` | DB の開始・終了、更新、遅延、比較条件の不成立、確定の成否。Content は連携用の保存処理を含む |
| `conn_content.log` | `conn_authority.log` | 接続、TLS、相手の検証、要求中継の段階と結果。接続単位と要求単位を区別する |
| `user_important_ops.log` | `user_important_ops.log` | 登録やプロフィール変更などの重要操作 |
| `user_security_ops.log` | `user_security_ops.log` | ログイン、認証器、復旧、セッション、外部アプリの認可・失効など |
| `error.log` | `error.log` | `ERROR` の抜粋。Authority は上の5分類、Content は先頭3分類から作成 |

1行1件の UTF-8 JSONL v1 で、末尾の LF を含めて最大 16,384 バイトです。ログの時刻は UTC です。抜粋は元と同じ `log_event_id` を持ち、仮名と鍵世代を含みません。Content の操作ログのエラーは各操作ログで確認します。Authority の `error.log` と両役割の操作ログは監査閲覧の許可が必要です。通常の運用権限では先頭3分類を `ERROR` で検索します。

正常な読み取り、DB の内部処理、接続の再利用ごとに一律に INFO を出すことは避けています。拒否、完了、結果不明、送信失敗は区別します。たとえば Content がプロフィール変更の応答を受け取っても、それだけで Authority による更新の確定を記録しません。復旧の受付はユーザーの有無や配送結果を推測させないように、各役割で受け付けた事実だけを記録します。

Authority での認証設定の取得、セッション確認、OAuth 公開情報の取得は `resource.operation` です。成功と未ログイン時のセッション確認は DEBUG にし、通常の 401 は `http.response` に残します。Content でも、`GET` または `HEAD` で `/api/v1/auth/me` を照会して Authority が 401 を返した場合は、状態確認を `access.check` の拒否件数に含めません。403 や保護された経路での拒否は引き続き記録します。`component.ready` は起動や機能の準備を調べるときに使います。

MCP の操作では、同じ要求に `access.check` が複数ある場合に `stage` と `outcome` を確認します。Content の `verify / success` に続く `dispatch / denied` は、入口の認証に成功したあとでツールに必要な権限がなかったことを示します。HTTP が 200 でもツールが失敗する場合があります。

## 設定

`etc/sousarc/authority/authority-server.toml` と `etc/sousarc/content/content-server.toml` で個別に設定します。省略した節と項目は役割に応じて補います。既に節がある場合は該当箇所を編集し、同じ節を追加しないでください。変更後は配備の検証と対象サービスの再起動が必要です。

```toml
# 両役割に共通する既定値
[logging]
level = "INFO"
db_level = "INFO"
connection_level = "INFO"
slow_db_ms = 500
segment_mib = 64
operational_cap_mib = 2048
audit_cap_mib = 4096
application_days = 30
db_days = 14
connection_days = 14
error_days = 90
audit_days = 210 # Content の既定値は 30

# 以下は Authority の設定ファイルだけに記載する
[logging.authority]
key_rotation_days = 30
deleted_lookup_days = 180
pre_delete_history_days = 30
```

- `level`、`db_level`、`connection_level` はそれぞれアプリケーション、DB、接続に適用します。`ERROR`、`WARN`、`INFO`、`DEBUG`、`TRACE` の順で、指定した段階までを出力します。操作監査はこの絞り込みから独立しています。Authority の `seed-sprites` と `reindex` は、`WARN` や `ERROR` を指定していても `job.run` の開始と終了を記録します。
- 日数は各1〜3,650日です。Authority は `audit_days >= deleted_lookup_days + pre_delete_history_days` を満たす必要があります。既定では削除前30日の事実を削除後180日間問い合わせられるよう、監査原本を210日保持します。保持を延ばしても、既に期限切れで消えた記録は戻りません。
- 遅延閾値は1〜600,000ミリ秒、1区画は1〜1,024 MiB です。容量上限は各1,048,576 MiB 以下、運用は1区画の4倍以上、監査は2倍以上です。日数と容量は両方確認してください。既定の監査容量で210日を確保できる平均は約19.5 MiB/日で、実運用には区画切替と繁忙時の余裕が必要です。
- 未知の設定項目、範囲外の値、Content の `[logging.authority]` は設定エラーです。[設定の読込](../../crates/config/src/logging.rs) と [既定値・制約](../../crates/log-schema/src/settings.rs) が基準です。

Authority の保守処理 `seed-sprites` と `reindex` には [`--owner-file`](../../crates/authority/LOGGING.md#保守閲覧) を使います。権限を制限した `var/lib/sousarc/authority/log-admin/owner` に対象のログイン ID を1つだけ入れ、処理後に撤去します。互換用の `--owner ID` は引数に ID が入るため、プロセス一覧やシェル履歴に残るおそれがあります。

### 保存容量を見積もる

各役割で、重要操作と認証操作の2ファイルの1日量に `audit_days` を掛けます。さらに切替時の余裕、繁忙日、再送分、設定変更前の区画を加味します。監査の上限は運用の上限とは別です。空のディスクでも設定した上限が先に効きます。

[両 DB の測定例](logging-verification.md#capacity-example) では、1秒に本人情報を9回取得しプロフィールを1回変更すると、Authority の監査は1日約40.9 MiB、210日で約8.38 GiBです。この比率が続くと、既定の4 GiBでは約80日で80%の警告、約100日で上限に達します。たとえば `audit_cap_mib = 12288` なら、この試算の210日分は上限の約70%です。Content の監査は同じ負荷で1日約30.3 MiB、既定の30日で約0.89 GiBです。見積もりにはログインなど別の操作も加えてください。監査先が満杯のときは業務に影響し得ます。[障害と停止](#障害と停止) も確認してください。

<a id="view"></a>
## 閲覧と相関

### 1. 管理者が読み取り範囲を指定する

Linux で原本から独立した絶対パスを用意します。たとえば Content 専用に `/srv/views/content-ops` を作り、所有者を Content 実行 UID、グループを閲覧者のグループにします。ディレクトリは 0750、`grant.json` は同じ所有者・グループで 0440 です。親を通過できること、閲覧者が変更できないこと、実行 UID がそのグループを設定できることを確認します。サービスごとに実行 UID を分ける場合は閲覧先も分けます。

[許可ファイルの例](../../crates/logging/src/writer/transfer/README.md#配置と権限) を元に、対象ファイルと期間を必要最小限に絞ります。開始時刻は含み、終了時刻は含みません。失効時刻は終了時刻以降にします。`audit: true` は監査ファイルの許可です。これを指定しても原本の `actor_hash` と `key_id` は受け渡しません。

### 2. サービスの実行 UID で受け渡しを起動する

`root` には配備の絶対パスを指定します。起動時の署名と設定の検査を経て、専用プロセスが前面で動きます。両サーバーの常駐プロセスは起動中でも停止中でも構いません。

```sh
root=/srv/sousarc
view=/srv/views/content-ops
"$root/usr/bin/sousarc-content-server" --sousarc-root-dir "$root" view-logs --view-root "$view"
```

Authority の場合は `sousarc-authority-server` を使用します。許可条件を適用する前に、同じ ID の原本、再配送、抜粋に矛盾がないかを検査します。`AUDIT_INTEGRITY` が出たら、見えている行だけで件数を確定しないでください。上限や異常時の動作は [受け渡しの制約](../../crates/logging/src/writer/transfer/README.md#上限と追従) にまとめています。

受け渡しプロセスと閲覧ツールは同じ契約の版を使います。公開先には [期限とファイルの対応を示す `.view.json`](../../crates/logging/src/writer/transfer/README.md#公開の有効期限と更新) が加わります。役割ごとの作業ディレクトリ `.authority` と `.content` は実行 UID 専用です。これらを手動で差し替えたり、ログだけを複写して管理情報と切り離したりしないでください。

### 3. 別の閲覧 UID で TUI を開く

```sh
/srv/sousarc/usr/bin/sousarc-logs --root /srv/views/content-ops --role content --file conn_authority.log
```

`--root` には `grant.json` がある閲覧用のディレクトリを指定します。`--role` と `--file` は初期選択です。端末が必要です。`--no-color` または `NO_COLOR` で単色表示にできます。

| 操作 | キーと確認点 |
| --- | --- |
| 障害の発生時刻・種類を探す | `/` で役割、ファイル、重大度、コード、期間などを設定。全体または項目指定で前方・部分・完全一致、正規表現を選択 |
| 原因と対処を読む | `Enter` で UTC 時刻、操作、段階、結果、コードの説明を確認。参照は左右で選び `Enter`、戻るには `Esc` |
| 同じ要求をたどる | `t` で `trace_id` の経過を表示。`span_id` と `parent_span_id`、明示した `refs` を確認 |
| 走査範囲を確認する | `i` で保留・破損・未走査の範囲を確認。`Esc` で中断、`n` で続きから再開。`f` で追従・休止 |
| 画面を閉じる | `?` で操作一覧、`q` または Ctrl+C で終了 |

たとえば Content で `HTTP_5XX` を見つけたら、詳細の `caused_by` と同じ要求の経過を開きます。`upstream.request` で `CONNECT_REFUSED` があれば、発生時刻と Authority の待受開始・停止の記録を照合します。接続失敗、中継失敗、公開側の 5xx は異なる観測です。原本と抜粋は同じ `log_event_id` で数え、1つの要求に由来する影響は `trace_id` で確認します。接続を複数の要求で再利用する場合は接続単位の記録も確認してください。

[読取処理](../../crates/log-reader/src/reader.rs) の1回の走査は最大 256 MiB または20万行、保持は4,096イベントまたは64 MiB です。件数は表示中の範囲内で同一 ID をまとめた数です。範囲外や未検査を「該当なし」とは判定できません。参照が未取得の場合、発生時刻が近い別の記録を代用しないでください。[全キー操作と制限](../../crates/logs/README.md)

追記だけの更新は、追従時に追加分を読み、同じイベントの選択と参照履歴を保ちます。静止中・休止中も公開期限を確認し、対象外になった行を一覧・詳細・経過から外します。再公開まで一時的に「未作成」と表示することがあります。新しい設定で保存日数を短くしても、既存区画の長い保持期間は短縮しません。

### 4. 失効と停止

権限を取り消す際は閲覧グループの通過権限を外し、受け渡しプロセスを停止します。正常終了時は公開領域を撤去します。異常終了時は所有者と実体を確認し、[撤去手順](../../crates/logging/src/writer/transfer/README.md#失効と停止) に従って残存物を回収します。既に読まれた情報や開かれたファイルは権限変更だけでは回収できません。再許可には新しい版と閲覧先を使います。

<a id="lookup"></a>
## 本人からの問い合わせ

障害の切り分けは、本人が任意に伝えた発生時刻と、応答にある場合は `X-Request-ID` を手掛かりにします。公開入口では外部が指定した相関値を採用せず、検証済みの内部経路でのみ相関を引き継ぎます。問い合わせ ID は本人確認の証拠には使えません。

本人照会は Linux の単一保存先で、管理者が承認した1件を対象とします。サービスを停止し、同じ DB と鍵を使う別の発行元も止まっていることを確認します。管理者と Authority 実行 UID の双方の作業が必要です。

1. 管理者が本人と操作者を確認し、許可する操作、対象、期間、理由、期限を定め、`etc/sousarc/log-approvals/authority/grant.json` に独立した承認を設定します。root 所有の保護された経路が必要です。開発者所有の配備ルートでは実行できません。
2. 非 root の Authority 実行 UID で `var/lib/sousarc/authority/log-admin/request.json` を 0600 で準備します。ID や UUID はコマンド引数、環境変数、画面出力に含めません。旧 ID の照会には閉じた割当て区間と `allow_history` が必要です。
3. 同じ実行 UID で `"$root/usr/bin/sousarc-authority-server" --sousarc-root-dir "$root" audit-lookup` を実行します。1承認で1回、同じ担当者は直近60秒で5件までです。結果は再認可を経て `log-admin/result.json` に作成されます。
4. 成功時だけ `timestamp`、`operation`、`outcome`、`code` の範囲で確認します。成功して `[]` なら検査済みの該当なしです。期限外、欠落、矛盾や権限失効は失敗です。依頼と結果を回収し、再使用防止用の `used/` は保持します。

本人照会は全監査原本を読みます。検索と原本の物理削除を保留する時間には、64 MiB ごとに1秒、最短30秒・最長180秒の上限をそれぞれ設けています。期限が近い承認では、全件確認できる前に開示できなくなることがあります。結果が不完全なときは、原本の欠落、保持期間、容量、読み取り速度、承認期限を確認してください。

鍵の定期交代・初回生成・手動交代は監査に記録します。手動交代や廃棄には照会とは別の承認を使い、同じ入口で `audit-keys` を実行します。[承認・依頼の完全な例と障害時の手順](../../crates/authority/LOGGING.md#本人照会と鍵管理)

Authority だけがログ専用の32バイト鍵で `User.Key` の UUID 16バイトを BLAKE3 keyed hash に入力します。本人を確定できた対象操作だけに仮名と鍵世代を付けます。同じ世代では仮名や時刻から操作を関連付けられるため、原本自体を機密として扱います。鍵、暗号化した対応表、ログ、バックアップのアクセスを分けてください。[v0.3 の公開 API](../../crates/auth/src/router.rs#L345) にログイン ID 変更、アカウント削除、認証器の個別削除はありません。旧割当ての保存・同名再登録・期限処理は合成した更新で検証しています。導入前に失われた対応は復元できません。

## 障害と停止

運用ログと監査ログはキューと容量枠を分けています。運用キューは4,096件・16 MiB のうち ERROR 用に256件・1 MiB を確保します。直接の監査観測は512件・4 MiB、受付待ちは最大100ミリ秒です。出力の欠落や同期失敗は固定診断と [状態カウンター](../../crates/logging/src/writer/health.rs) で確認できます。同じ理由の緊急通知は最初と継続中の60秒間隔に抑えます。

稼働中の書込担当は、保存できる場合に `log.health` を `application.log` にも集約します。`LOG_QUEUE_FULL` は受付できなかった試行数、キューの `LOG_DROPPED` は失った行数です。要約のある1イベントが2行分になる場合があります。DB に予約が残る再配送は欠落に含めません。回復の通知は `LOG_RECOVERED` です。同じ障害の継続中に件数を再掲するため、通知の数値を単純に合計しないでください。

通知自身の書き込みに失敗したときは `health_failures` を増やし、再帰的な通知や既存行の削除は行いません。書込担当の停止中・停止後にキューが直接の記録を拒否すると、発行元が固定の `LOG_DROPPED` を標準エラーに出します。生の例外・引数・HTTP 本文・SQL を収集するために別の購読先を追加しないでください。

| 通知・現象 | 最初に確認すること |
| --- | --- |
| 起動できない | 署名、設定、待受、実行 UID、保護ディレクトリの権限と二重起動を確認。初期化前の失敗は標準エラーの固定診断で確認する |
| `LOG_QUEUE_FULL`、`LOG_DROPPED` | 受付と書込の件数、遅いディスク、運用の容量不足を確認。欠落した範囲を記録し、復旧を確認する |
| `LOG_CAPACITY`、`AUDIT_BACKLOG` | 出力元と閲覧時のどちらで出たかを確認。保存先なら空き容量、保持設定と未配送の滞留を確認。閲覧時は許可期間や対象を絞る |
| `LOG_INVALID` | 破損した行や `log-state/maintenance/` の想定外の項目を保全する。検証済みの空ディレクトリなら容量に算入し、既存分の回収と通常出力を継続する。新しい保守の受け渡しは拒否する。容量や権限を確認できない場合は運用ログの書込にも影響する |
| `LOG_IO`、`LOG_ROTATION`、`AUDIT_INTEGRITY` | 書込みを止め、所有者、リンク、原本、区画管理情報とバックアップを保全する。不明な区画や途中行を削除して再開しない |
| `AUDIT_KEY_FAILED`、`AUDIT_UNAVAILABLE` | 付与や新規発行を止め、DB と該当世代の鍵を照合。既存鍵を上書きせず、失効・ログアウト経路を確保する |
| `DB_RESULT_UNKNOWN`、`AUDIT_EXPIRED` | DB の確定結果と未配送を照合。認証・付与を無条件で再実行せず、監査の欠落を通知する |
| `STOP_TIMEOUT` | 新しい受付を止めた状態で DB と未配送分を保全。次の起動で配送が完了したか、同じイベント ID で確認する |

Authority では保護対象の更新と監査の配送予約を同じ DB バッチで確定します。同じ配送先の予約と受領は順番に処理し、業務期限は延長しません。ファイルへの書込・同期の確認後に対応する予約を比較削除します。途中で停止すると同じ行を再送することがあります。新規発行と失効では監査障害時の扱いが異なります。失効は専用予備枠を使い、予約できない場合も失効を優先して欠落を記録します。直接観測と Content の記録には DB 予約による再配送保証がありません。[予約・再送と照会の契約](../../crates/logging/src/audit/README.md)

日付が UTC で変わるか区画サイズに達すると、たとえば `application.20261230.000001.log` のような閉鎖済み区画に切り替えます。外部の `logrotate` や `copytruncate` を適用しないでください。運用分は上限に達すると古い閉鎖済み区画から繰り上げて除去される場合があります。監査分には期限前の繰り上げ除去を行いません。監査容量の80%で警告します。期限は閲覧時にも検査し、物理削除は区画単位です。

<a id="deploy"></a>
## 導入、更新と切り戻し

1. **移行前**　ログ転送先、journal の読取権限と保持、バックアップを棚卸しします。旧版の診断に利用者情報が含まれる場合があります。保全と閲覧制限を行い、新形式の原本に追記したり、新しい転送先へ一括転送したりしないでください。
2. **準備**　Linux のサーバー同梱物は索引 v3 です。新規配備時は `usr/bin/sousarc-logs` と専用ビルド情報、一覧、署名が入ります。通常の更新は既設の閲覧ツールを維持します。ツールの追加・更新を伴う場合は `update --with-logs` を指定します。既設の全サービスがログ形式に対応する必要があります。[インストーラの操作](installer.md)
3. **切替**　書き込みを止め、Content、Authority の順に停止します。片側ずつ更新する場合は、最初の Authority 更新では閲覧ツールを選ばず、Content を更新するときに `--with-logs` を指定します。旧版のままの役割でディレクトリが欠けていれば中間の全体検証は失敗します。更新後に `verify --with-logs` を通し、Authority、Content の順に起動します。新旧混在中の相関や監査の完全性は保証されません。
4. **確認**　合成用の環境で登録、認証、変更、失効を行い、署名、両役割の6本、相関、保護対象の確定と配送を確認します。運用環境では本人確認用の実アカウントを動作試験に使いません。
5. **切り戻し**　新規の保護操作を停止し、実行物、署名と設定を確認済みの組に戻します。DB、未配送、鍵、原本、`log-state`、`log-admin`、別管理の承認台帳は保全します。旧版の DB 書込が新しい管理領域を壊す可能性があれば停止を継続します。失敗後の再配送と照会の整合性が確認できるまで、操作を再開しないでください。

区画管理にはファイルシステム上の実体を記録します。別のファイルシステムへのコピーやファイルを作り直す復元では照合に失敗する場合があります。管理情報を手で書き換えず、同じ実体を維持する復旧手順を隔離環境で事前検証してください。実行物の自動復元は、DB・原本の時点復旧や電源断後の復旧を保証しません。

## 実装を変更するとき

- 入口の [相関処理](../../crates/logging/src/context.rs) と [出力型](../../crates/logging/src/record.rs) を使います。ログや診断に引数、任意文字列、生の `Debug`・`Display` や下位エラーを渡しません。`instrument` は `skip_all` を基本とし、引数・戻り値・例外を暗黙に収集しません。
- [Authority](../../crates/authority/LOGGING.md)、[Content](../../crates/content/LOGGING.md)、[認証](../../crates/auth/README.md)、[文書・画像・ジョブ](../../crates/documents/LOGGING.md) の確定点を確認し、同じ事実を入口と業務処理の両方で成功として記録しないようにします。
- テストで文字列、本文、識別子や任意の構造体を比較するときは、真偽の検査か、[失敗時に値を表示しない比較マクロ](../../crates/test-assertions/src/lib.rs) を使います。対象クレートの `[dev-dependencies]` に `sousarc-test-assertions.workspace = true` を追加し、テストモジュール内で `use sousarc_test_assertions::assert_eq_redacted as assert_eq;` と明示できます。`assert_ne_redacted` も同様です。失敗文に変数を埋め込まないでください。
- `cargo xtask check-log-output`、`cargo test --locked -p sousarc-log-checks`、関連クレートの試験を実行します。許可表を変更する場合は個別の出力先と入力型を確認します。[分担仕様](../research/server-logging/spec/work.md) と [実装時の判断](../research/server-logging/spec/integration.md) に経緯があります。
- サーバーの書込と鍵管理には Linux・macOS・[Windows NTFS](../../crates/logging/src/writer/windows/README.md) の実装があります。閲覧用の受け渡し、TUI、ローカル承認付きの本人照会と鍵管理、配布索引 v3 は Linux 向けです。OS ごとの確認範囲は [検証記録](logging-verification.md) に示します。将来の Web 運用コンソールや外部向け照会 API は含みません。
