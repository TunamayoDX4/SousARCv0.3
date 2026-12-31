# 実装時の受け渡し

> 以下は初期実装時の判断です。閲覧用の許可ファイル、複製、公開期限の管理、サーバーの旧閲覧コマンドは廃止されました。保守の引渡しと本人照会の承認は引き続き使用します。 現行の [直接閲覧の仕様](../../../implement/logging-direct.md) と [運用手順](../../../implement/logging.md#view) を参照してください。

[担当別指示](work.md)の分担で進める。共有実装の正本は [log-schema](../../../../crates/log-schema/src/lib.rs) と [logging](../../../../crates/logging/src/lib.rs)。型名と呼出しは実コードに合わせる。検証の前提と試験入力は [共通契約](contract.md) と [受入条件](acceptance.md) に従う。

## K00 から各担当へ

- 各サーバーと計測対象は `sousarc_logging` から型を読む。`sousarc-log-schema` の全公開型を再公開する。列挙型の名前と文字列は [labels.rs](../../../../crates/log-schema/src/labels.rs) で固定した。設定・起動診断と Reader は共通のスキーマだけを使える。
- `Logger::new(service, settings, Arc<dyn Sink>)` を writer 内で一度呼ぶ。実行入口で `logger.install()` を呼んだ後は `Logger::global()` で取得できる。ライブラリ内やテストでグローバルを変更しない。試験では捕捉用の Sink と明示的なスコープを使う。[並行試験](../../../../crates/logging/tests/context.rs)を参照。
- 入口で `logger.root()?`、mTLS 検証済みの内部受信時のみ `logger.from_verified_peer(headers)?` を使う。公開入力の `strip_trace_headers`、Content 送信用の子で `ctx.inject(headers)`、キャッシュ対象外 API の応答だけに `ctx.inquiry_header(headers)`。接続は `Connection::new()` で発行し extensions 等で実測した場合だけ伝える。乱数取得失敗時に既定 ID を使わない。
- `ctx.clone().scope(future).await` 内は `LogContext::current()` で取得する。新規 spawn には `tokio::spawn(LogContext::bind(future))`、独立したジョブや明示した子は `ctx.child()?.scope(future)` 等。同期クロージャへは取得済みの値を渡す。未計測の独立処理なら `LogContext::current_or_root()` で補える。ログ用のランダム ID を業務の ID として扱わない。
- 復旧入口2経路はヘッダー継承より前に `logger.recovery(op).await?` を一度だけ呼ぶ。これが入口行を発行し、個別出力とヘッダーを抑止する文脈を返す。業務全体へ継承する。障害時はその文脈で `ctx.recovery_failed()` を呼び、別の定期処理で `logger.flush_recovery_failures()` する。認証前の存在判定など DB だけが秘匿対象の場合は `ctx.quiet_db()`。外部から発行制限を解除させない。
- `ctx.event(Event::JobRun, Level::Warn).operation(Operation::HookDelivery).outcome(Outcome::Failure).code(Code::HookFailed).emit()` のように型で構築する。`duration` は Duration、`status` は http::StatusCode、`attempt` は NonZeroU16。通常運用は `emit()`、予約外の監査行は `observe().await`。成功時に返る EventRef だけを `reference(Relation::CausedBy, cause)` 等で関連付ける。失敗は発行元から生の例外を出さない。
- 共通の `Record::from_line` は LF を含むバイト列を受け、`check_source` は役割と固定ファイル名を検証する。`Record::summary` は要約対象だけを選び許可項目から生成する。事前に全列で照合した後、閲覧用に `without_actor` を使う。Record 自体を emit に渡すことはできない。

## 先行担当が決める契約

| 担当 | 確定させる API と後続 |
| --- | --- |
| K01 | `LoggingSettings::for_service` と `validate` を利用する TOML 入力、起動の固定診断とパニック通知、両サーバー向け TLS 受入ラッパー。接続は共通の Connection を使う |
| K02 | `writer::Writer` が単独と保守の起動、Logger 取得、停止と監査同期を担当。`Sink` の3メソッドは Prepared の検証・エンコード済みの情報のみ使う。再配送では同じ ID を保つ。`subscriber::install` は空スパン専用。サブモジュールは writer/・subscriber/ 配下に置く |
| K03 | `audit::AuditHandle` が Authority のみで開く。認証側から比較条件・期限を保つ Batch 確定関数を呼べるようにする。鍵、管理情報、定期処理、照会・削除連携も担当。`LogWrapper::build` から非公開処理で正本を作り、`Prepared::from_record` を通す。予約後に `event_ref`、配送は `logger.deliver(item).await` が成功した場合だけ受領とする。試験用 Sink でも同じ規約を検査 |
| K04 | 閲覧側の許可、ファイル・検索と照合、運用・監査閲覧用の受渡しを閉じた API に集約する。本人照会は K03 が認可と検索対象を管理する |
| K05 | `xtask` に `check_log_output::check(root: &std::path::Path) -> anyhow::Result<()>` を提供。出力・失敗を検証する捕捉器は log-checks に置く |
| K07 | `storage` で DB 操作の終端と比較結果を担当する。既存 API の互換を維持し、サーバーの明示的な計測付き open でのみ Logger を受け渡す。監査専用の DB アクセスを毎件 INFO にしない |
| K08・K09 | 業務結果の確定を担当する。HTTP 終端と重複させない。K12・K13 は外側の起動・停止・通信と入口の拒否を担当し、実装済みの内側の計測を確認してから接続する |

K01、K02、K03、K07、K09 は共通型が揃えば相手の未実装の API を仮定せずに進められる。先に受け入れたコミットを統合した後で利用側を起動し、実装版の使用例で接続する。K06 は Rust API を使わず、K05 は構文とバイト列、K04 はスキーマだけに依存する。初期の空モジュールやキャプチャだけの状態は配布対象外とする。

## 受け渡しの補足

- K09 は文書ダウンロードと画像原本のポーリング・中断を観測するため、両クレートから既存の `futures-util` に直接依存する。旧版の文書イベントを置換したコミットを取り込むときに `sousarc-documents` の `tracing` 直接依存を外す。資源本体の取得と HTTP 転送はそれぞれが観測した終端を記録する。
- K12・K13 はサーバーで使う完成済みの Router を `sousarc_transport::observation::wrap(app, logger.clone(), mount)` で囲む。Authority の mount は空文字列、Content は末尾の / を含まない公開パス。K01 で mTLS 受入後に作る TlsPeer::is_verified_content だけを信頼起点にする。Connection は接続の識別に使う。正常な TCP と HTTP 到達は TRACE、通常切断と公開 TLS 成功は DEBUG、相互 TLS 成功は INFO。wrap がヘッダーの処理、復旧2経路の唯一の行、要求文脈、応答・入出力本文を担当する。業務の成否は含めない。内側で公開要求の直接の原因を得たら `observation::caused_by(event_ref)`。同じ要求内で `observation::causes()` の結果を監査の refs に渡せる。正常な HTTP 応答は DEBUG、通常の本文終了は TRACE とし、4xx は INFO、429 は WARN、5xx は ERROR。生の値や転送先の応答内容を記録しない。
- K00 が K10 のうち移行処理とスクリプトを担当した。SMTP 試験の合成メールの保存には専用の所有者ディレクトリ（0700）を作る。K06 は Web E2E の maildir を明示的に 0700 で作る。起動待ちは従来どおりループバックへの接続で確認する。

## 読取、受渡しとサーバーの接続

> 旧方式の記録です。例中のパスと API は `7f49036` 時点のものです。

- K11 は Linux の `sousarc-logs --root /absolute/view` から `sousarc_log_reader::Permission::open` を利用する。当時の使用例 `crates/log-reader/src/permission.rs` と拒否試験 `crates/log-reader/tests/permission.rs` の通り、画面の表示・再表示や検索の直前、追従または休止中にも `permit.current()` を再確認する。確認不能時は即時に結果と履歴を破棄する。生の原本を指定する引数や権限を増やす引数は設けない。
- 許可は 8 KiB 以内の `<view>/grant.json`。所有者は受渡先ルートと同じ。ルートは 0750 または 0700、許可と抽出ファイルは 0440 または 0400。グループには読取・ディレクトリの検索だけを許す。配備できる管理者が対象の閲覧グループごとに新しい専用ルートを作り、画面から変更できないようにする。専用ルートを自分で作る開発者の確認では管理者と閲覧者を OS で分離できない。
- 形式は `{"version":1,"revision":1,"audit":false,"expires":"2027-01-01T00:00:00.000Z","start":"2026-12-20T00:00:00.000Z","end":"2026-12-31T00:00:00.000Z","inputs":[{"service":"content","files":["application.log","conn_authority.log","error.log"]}],"fields":"all"}`。時刻は実際の許可に合わせる。開始を含み終了と失効は含まない。Authority の入力番号は1、Content は2。両方を同じ配備の範囲で同時に指定できる。`fields` は仮名・鍵世代を除く全表示項目を表す `"all"` または追加許可する任意項目の名前の配列。必須見出しは残す。付与内容の変更時には版を進め、閲覧し直す。
- K00 が管理側の共通処理と受渡しを実装する。抽出時点ごとに各ファイルの通常行と世代をまとめて照合し `var/log/sousarc/<service>/` に同じ分類の固定名で配置する。管理情報の日付逆行やファイル順を UI に露出させない。別途の追従入力で世代の作成順を提供できない場合は Reader の未確認表示を維持し、再照合上限に達したら再走査する。
- K07 の `sousarc_fjall::open_observed(path, &logger).await` と `sousarc_postgres::open_observed(url, &logger).await` は `storage::Opened { store, shutdown, event }` を返す。監査専用の DB 入出力を `storage::internal(future)` で包む。確定結果不明時に `storage::DbFailure` を無視して成功を再発行しない。

- K10 のうちビルド情報の公開制約と模擬コンパイラーの出力調整を K00 で実装済み。K10 は子プロセスの環境とストリーム、ビルドエラーの扱いを引き継ぐ。

- K02・K03 の実装は [writer](../../../../crates/logging/src/writer.rs) と [監査の接続例](../../../../crates/logging/src/audit/README.md) を参照。K08 は Authority 実行時の `AuditHandle` 受け渡しを用意する。監査が未設定のまま保護操作を成功にするサーバー起動経路を残さない。業務バッチとの混在時は DB の1回の通常確定として観測し、配送確認等の監査専用アクセスは通常 DEBUG、故障や遅延を通知する。保護対象の確定結果が不明な場合は保留し、受領記録を照合する。識別情報の推測につながる検索・本人照会は quiet_db を維持する。

## 閲覧用受渡しの担当

> 旧コマンドと旧機能の分担記録です。現在の両サーバーは `view-logs` と `--view-root` を用法エラー（2）にします。

- K00 の読取・受渡し共通処理のうち、発行側の監査と配置を別の担当に分ける。両サーバーのビルドでは `sousarc-logging` の `log-view` を有効にした。入口は `sousarc_logging::writer::transfer::serve_view(service: Service, settings: LoggingSettings, log: &Path, data: &Path, view: &Path) -> Result<(), Code>`（async）。このコマンドは閲覧専用の別プロセス。通常の Writer や DB を開かず、停止中・稼働中の原本を読める権限で起動する。TUI 側からは管理側に接続できない。Linux を対象とし、未対応 OS は安全に拒否する。
- K12 は `sousarc-authority-server --sousarc-root-dir ROOT view-logs --view-root /absolute/view` を追加。K13 は従来どおり引数なしでサーバーを起動し、`sousarc-content-server --sousarc-root-dir ROOT view-logs --view-root /absolute/view` の場合だけ受渡しを行う。どちらも配備を検証し、設定の logging、`layout.log()` と `layout.data()` を渡す。未実装期間はサーバー担当が CLI の定義と引数の診断だけを準備してもよい。統合時には接続と実体試験を行う。
- 受渡しプロセスは許可が生きている間だけ前面で継続。固定名での安全な読取、保持期限の検査、衝突・仮名・範囲外の参照の除去を行う。同名の既存ファイルを上書きしない。SIGTERM、Ctrl+C、期限切れ、許可の変更、整合性を保証できないときは自分の公開を止める。端末側は範囲を拡張できない。OS の失効操作と異常終了後の片付けは配備の手順にも記す。

## Authority のローカル管理操作

現行 ID では `Identity.since` に承認済みの本人確認区間の開始を渡す。登録時刻より後の開始も許可し、検索開始と基準時点はその区間内に制限する。記録済みの UUID または ID と矛盾する場合は、旧版の未登録アカウントとして扱わない。過去の割当てには元の両端の一致が必要。

K12 の本人照会は [監査の接続例](../../../../crates/logging/src/audit/README.md) の `lookup_for_release` と `LocalDisclosure::release` を使う。本人照会・鍵操作で専用の管理権限と期限付き承認を検証し、サーバー停止中に `Writer::open` が成功してから監査 DB に接続する。排他未取得の CLI が `AuditHandle::open` で稼働中サーバーの配送先所有世代を奪わないようにする。既設の保守コマンドには `Writer::maintenance` を使う。K13 が参照する文書等の配線は [文書・画像・MCP の記録](../../../../crates/documents/LOGGING.md) の通り。Content は上流通信と公開結果、MCP は RPC とツールの結果を担当する。

[認証と永続監査](../../../../crates/auth/README.md) の接続を使う。起動時に認証と監査が参照する Store と Logger の同一性を検査する。本人照会の対象が現存する場合は承認台帳、本人確認済みの対象 UUID、`sousarc_auth::lookup_user` の `User.key` と ID が一致することを毎回検査する。旧版で割当て開始時刻が残っていない場合は承認した検索開始時点を含む本人確認済みの区間を使う。削除・改名前の照会には独立した `allow_history` 権限、Authority 管理下の暗号化対応表と承認された割当て区間の両端を使う。一括照合、HTTP 公開、閲覧ツールからの照会は設けない。

## K15 の OS 別のサーバー起動

[既存の起動対象](../../../implement/run.md)を維持するため、ログの書込と Authority の鍵保管は共通のキュー、保存形式、監査、固定診断を使い、ディレクトリ操作だけを分ける。Linux と macOS は `crates/logging/src/writer/fs.rs`、Windows は同じ API の `crates/logging/src/writer/windows.rs` を `writer::fs` として使う。後者では再解析ポイント、ACL 不備、別所有者、複数リンク、確認不能な実体、排他できない場所への書込みを拒否する。通常のログ配置に権限を緩める代替経路を設けない。閲覧用受渡し、TUI、承認台帳を使うローカル管理と配布索引 v3 は Linux 向け。実機での ACL、排他、電源断と再開の試験をクロスビルドと区別する。

## 結合試験後の決定

- **CLI 入力**　保守で対象アカウントが必要な場合は `--owner-file` で保護した固定ファイルを読み込む。[既存スクリプトとの互換性](safety.md#初期化前異常時業務表示) のため `--owner ID` は入力だけ受け付ける。この2つは併用できない。Authority の管理領域 `log-admin/used` を作成・検査し、Content ではこの領域を拒否する。手順は [起動と保守](../../../implement/run.md) を参照。
- **監査の競合**　同一配送先のハンドル内では業務の予約と受領の比較削除を直列にする。待機後に世代と時刻を再取得し、業務期限を保持する。ファイルの同期までこのロックを保持しない。DB で他の発行元との比較条件も確認する。[16人の同時認証](../../../../crates/log-checks/tests/e2e/concurrent.rs) と [確定・受領時の再起動](../../../../crates/log-checks/tests/e2e/restart.rs) を両 DB で試験する。
- **本人照会**　ローカルは未配送の予約を先に取得し、両方の監査原本を固定する。全行を検証して対象 ID を選び、再読で期間外・別人を含む同じ ID の全コピーを照合する。検索と物理削除の保留はそれぞれ監査容量に応じて30〜180秒。承認、照会可能期間、鍵の期限をこの時間で延長しない。複数配送先については [独自 Archive の要件](../../../../crates/logging/src/audit/README.md) を参照。
- **長期保存と TUI**　サーバー側の原本全体の照合、許可範囲に該当する全コピーの作業量、TUI で一度に保持するイベントの上限を分ける。長期履歴は区間の指紋を検査し、許可外にある衝突も公開前に隔離する。既存の公開分の期限も監視する。当時の原本の照合と受け渡しは `crates/logging/src/writer/transfer/README.md`、TUI は `crates/logs/README.md`（`7f49036`）を参照。
- **逸脱検査**　親が出力箇所の許可表を個別審査する。専用コマンドと通常のワークスペース試験に同じ構文検査を組み込み、テスト専用の出力も対象とする。[検証記録](../../../implement/logging-verification.md) と [担当と受入コミット](../../../implement/logging-assignment.md) を参照。
- **公開時の保持期限**　閲覧専用の管理情報を役割ごとの `.view.json` としてログと一緒に交換する。旧表示は静止・休止中も実体と期限で判定する。許可の同一性と全ファイルの既読部分を照合できた場合だけ追加分から継続する。開始・終了と撤去は 当時の `crates/logging/src/writer/transfer/README.md` の「公開の有効期限と更新」に従う。
- **保守と書込障害**　`admin.seed`、`admin.reindex` の開始と終了は通常の段階設定によらず記録する。保守の隔離、出力障害の固定通知、保存可能な場合の `log.health` と再帰防止は [障害と停止](../../../implement/logging.md#障害と停止) を参照。
- **比較の失敗**　テストで任意の値を比較する場合は、真偽を検査するか、開発時だけ [比較用のマクロ](../../../../crates/test-assertions/src/lib.rs) を明示的に読み込む。診断は固定し、`Debug` や動的な失敗文で値を再掲しない。マクロ定義の変更は [検査の許可表](../../../../crates/xtask/src/check_log_output/approved.tsv) で再審査する。
- **認証の照会**　`auth.options`、`auth.me`、`oauth.discovery` は [許可された資源操作](schema.md) に含める。Authority での判定は [認証の確定と失敗](../../../../crates/auth/README.md#確定と失敗) の段階に従う。未ログインの 401 を HTTP の応答で観測し、機能の起動件数に含めない。Content は [状態確認に対する中継先の 401](../../../../crates/content/src/operations.rs#L299) と保護対象での権限拒否を区別する。
- **MCP での二つの判定**　入口の認証と個別ツールの実行権限が異なる場合がある。[ツール使用の拒否](../../../../crates/content/src/mcp.rs#L142) は `access.check` の `dispatch`、入口の認証は `verify` として同じ要求に残す。[実ログと TUI の照合](../../../implement/logging-verification.md#ブラウザー操作と12ファイルの照合) で確認した。
