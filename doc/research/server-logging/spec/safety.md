# 出力の禁止事項と機械検査

対象は両サーバー、共有ライブラリ、保守・配備・移行 CLI、ブラウザー、開発用の出力、子プロセス、テストと CI。現行の具体的な呼出元は[サーバーとライブラリ](server-output.md)、[ツールと Web](tool-output.md)を開く。全レベル、起動前・停止中・失敗中、標準出力・標準エラー・journal・JSONL と要約・TUI の履歴に次の規則を適用する。

## 値を渡す境界

| ログ・診断に渡さない値。値の一部や可逆な変換も含む | 許可する事実の例 |
| --- | --- |
| UUID、ログイン ID、表示名、原文メール、利用者・所有者・文書・委任・要求・資源の業務 ID、IP、利用者エージェント | 登録・変更などの操作と成否。[仮名](audit.md)は本人帰属を許す Authority の監査だけ |
| Cookie 全種、セッション、Authorization ほか生ヘッダー、OAuth のコード・state・トークン、PAT、認証器の種類・ID・応答・鍵・PIN、復旧コード、チャレンジ、証明書の中身 | 認証手続きと最終結果、固定の障害段階。拒否の細分で利用者の有無を区別しない |
| リクエスト・レスポンス本文、URL、クエリー、検索語、動的パス、外部サービスの応答、SQL、束縛値、DB キーや値、接続文字列 | 列挙した経路・メソッド、HTTP 状態、DB の種類と操作、所要時間、上限付きの件数 |
| `Debug`、下位エラーの `Display`、例外文と原因列、バックトレース、panic ペイロード、動的な設定値・引数、任意のバイト列と整形済み文字列 | 登録済みの診断コード、静的な原因と対処、許可項目に限定した手動の `Display` |

禁止値の事後マスキングに依存しない。既存の制御文字処理だけでは[値の開示を防げない](../../../../crates/startup/src/lib.rs#L140)。正規表現や試験値検索は漏洩を見つける補助として使う。[OWASP の除外対象と試験観点](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html#data-to-exclude)

## 書ける型を限定する

1. `sousarc-log-schema` は固定の分類、操作、診断辞書、検証済みの読取型を所有する。書込用の `sousarc-logging` は業務型・配置・起動クレートに依存せず、専用の `LogWrapper` を内部で組み立てる。外部へ公開する通常出力は概念上 `emit(LogWrapper) -> Result<EventRef, EmitFailure>` のみ。発行できない場合は依存先を作らない。永続監査は同じ検査を通して予約した ID から参照を発行する。
2. `LogWrapper` はフィールド非公開の具体型。`LogWrapper::db_operation`、`LogWrapper::http_response` 等は、役割付きコンテキスト、列挙値、専用 ID、範囲検査した時間・件数・状態だけを受け取る。`&str`、`String`、`Value`、任意の `Serialize`・`Debug`・`Display`、`format_args!`、汎用の `From<T>`、任意の map、内部構造体から作れる入口を公開しない。生の整数やバイト列を ID にする公開コンストラクターも設けない。
3. サーバー・認証・DB の各境界で、内部の型や固定のエラー種別を照合して列挙値を選ぶ。未知は `UNKNOWN_FAILURE`。`source()`、`downcast_ref` は型の判別だけに用い、原因列を持ち出さない。利用者型の受渡しは本人確認を行う認証処理内で完結する。仮名計算の入力も検証済みの UUID に限定し、書込 API に UUID や照合用の入力を渡せないようにする。
4. [監査モジュール](audit.md)を `sousarc-logging` 内の `authority-audit` 機能に分け、`sousarc-store` にだけ業務側の依存を持つ。`Store` 自体はログに依存しない。認証側の限定した確定関数だけが有効な鍵を持つ監査ハンドルを受け取れる。機能フラグの統合だけで権限を与えない。起動時の役割、鍵保管先、配備権限で制限する。
5. 書込型は `Deserialize` を持たない。Reader の復号型は `emit` に渡せない。未配送からの復元は監査モジュール内だけで行い、専用領域、役割、形式、世代、予約 ID と期限を検査する。通常行と要約は別の非公開型。[Serde のフィールド属性](https://serde.rs/field-attrs.html)で `skip_serializing_if = "Option::is_none"`、内部状態は `skip`。排他条件や要約には[手動の Serialize](https://serde.rs/impl-serialize.html)を使う。`flatten` と任意フィールドは使わない。API や DB の元の型にログ用 `Serialize` を兼任させない。
6. JSON は許可済みの型だけをシリアライズする。平文は `LogWrapperDiagnostic` 等だけを受ける関数で、固定テンプレートの手動 `Display` を呼ぶ。共通の業務型にはそのための整形を実装しない。`Debug` 自動派生に秘密が含まれる型は派生を外すか、必要な場合は値を出さない実装に限定する。ログ経路ではどちらも `Debug` を呼ばない。

## tracing を出力経路にしない

[クレート比較](technology.md)のとおり、スコープは tracing、配送は専用型の経路に分ける。両サーバーの入口だけが `tracing::subscriber::set_global_default` を一度呼び、空の Registry と専用 Layer だけを登録。既存の購読者がいる場合は意図しない出力の恐れがあるため本起動を止める。CLI・ライブラリは勝手に購読を開始しない。

- 発行元は `#[tracing::instrument(target = "sousarc::scope", skip_all)]` または共通の区間作成関数に限定する。`fields`、`ret`、`err`、`?`、`%`、任意の target、動的なフィールド、外部の親 ID は拒否する。業務の結果は型付き出力へ渡す。[instrument の既定と skip_all](https://docs.rs/tracing/0.1.44/tracing/attr.instrument.html)
- `Layer::enabled` は `is_span()`、固定 target、フィールド数ゼロをすべて要求する。`on_event`、`on_record` などから文字列を作らない。`Visit` が必要な検査では未許可フィールドを異常として数え、`record_debug` は値を整形しない。[既定の Visit の委譲](https://docs.rs/tracing/0.1.44/tracing/field/trait.Visit.html)に頼らない。Reader が使う Serde の Visitor とは別の役割を持つ。
- `fmt`、`EnvFilter`、`LogTracer`、`log` の logger、汎用アクセスログ、親 span の自動出力は登録しない。`RUST_LOG=trace` でも依存イベントを復活させない。SQLx は[既存の URI スキーム検査](../../../../crates/postgres/src/lib.rs#L48)を残し、接続オプションを生成して [disable_statement_logging](https://docs.rs/sqlx/0.8.6/sqlx/trait.ConnectOptions.html#method.disable_statement_logging) を適用しプールに渡す。通常 SQL と遅い SQL の両方を止める。依存クレートが直接 stderr を書く経路は購読設定の外なので[別途確認](server-output.md)する。

## 初期化前、異常時、業務表示

| 経路 | 変更と維持する動作 |
| --- | --- |
| サーバー・保守・配備ツール | `try_parse` 系で受け、実行名を固定し、環境値をヘルプに出さない。エラー構造体の `exit()`・`print()` は呼ばず、使用法・対処・終了値 0/1/2 を個別に試験。`main -> ExitCode` とし、エラーの自動 Debug を避ける。`--owner` は旧互換として入力のみ許可し、運用には非エコー入力／保護 FD を追加する |
| 起動 | [StartupError](../../../../crates/startup/src/lib.rs#L12) の任意の原因・対象・補足を出力不可にし、ビルド、配備、設定、ランタイム、DB、TLS、待受の順序に応じて固定診断を1回。初期化済みならファイルにも1件。起動失敗以外の通常運用で stderr に複写しない |
| パニック | 各実行入口の最初で [set_hook](https://doc.rust-lang.org/std/panic/fn.set_hook.html) を設定。既定フックへ渡さず、通常の writer・確保・ロックに依存しない固定バイトの緊急通知に限定。[既存の一時差し替え](../../../../crates/transport/src/runtime.rs#L28)を廃止し、起動処理中の捕捉済み障害は同じ事象の二重通知を抑制。タスクの捕捉側で安全な失敗を記録。TUI は端末復元も行う。強制終了・二重 panic・外部ランタイムの直接出力は別途検査 |
| 配布照合 | `--build-info` は[早期終了とバイト一致](../../../../crates/layout/src/runtime.rs#L40)を維持し、許可した版・役割・論理パス・検査値等だけを生成時と埋込み時に検証。可変ブランチ名やホスト固有のパスは配布用メタデータの生成時点で除外し、読取互換性と署名の再生成を検査する |
| 変換や復元 | 変換結果は親子間の専用パイプのみ。子の両出力は用途ごとに閉じるか上限付きで同時に排出し、再掲しない。復元失敗時は固定の「退避あり・再実行停止」とする。退避先の正確な場所は、所有者限定の配備取引記録を、管理者が別の確認操作で参照する。一般画面や操作履歴に含めない |
| 本来の機能 | 正規の HTTP・メール・ダウンロード・設定入力・編集画面・署名照合データの機能を維持する。未加工のエラー詳細を応答や Web 表示へ流さない。診断ヘッダーは現行の対象経路・固定値のみに限定。Web、FIDO2 実験画面、試験素材にも[目的別の許可範囲](tool-output.md)を適用する |

## 逸脱を失敗させる検査

| 検査 | 検出方法・必ず落とす変異 |
| --- | --- |
| 型検査 | 正常例と対で [compile_fail](https://doc.rust-lang.org/rustdoc/write-documentation/documentation-tests.html#attributes) を用意する。`emit("text")`、`emit(user)`、`emit(read_record)`、生エラーの診断、フィールドを直接作る式はコンパイル不能とする。安定版で失敗理由まで照合する場合は別のコンパイル試験でエラー種別を検査する |
| 構文検査 | 新設 `cargo xtask check-log-output` で追跡対象と生成・追加対象の Rust を [syn の Visit](https://docs.rs/syn/2.0.119/syn/visit/index.html)（`full,parsing,visit`）で走査。出力関数の引数が承認済みの具体型か、マクロ・属性・メソッド・直接 FD・別名参照・再公開・テスト・ビルド経路に禁止出力がないか調べる。読取不能・解析不能・未審査の生成コードやマクロ追加は検査失敗 |
| 許可表 | 実行対象・モジュール・関数・用途・受理型を固定する。実際に書く関数は JSONL、固定診断、機能用出力、端末復元など必要なものだけ。許可のない `println!`、`eprintln!`、`dbg!`、`write!` での直接出力、`tracing::event!`、`log!`、不完全な instrument や自動フィールドを拒否。内部の文字列組立と機能用 I/O は型と到達先を確認する。コメントや変数名に LogWrapper を含めても合格させない |
| 展開・依存 | [Clippy の禁止マクロ・メソッド](https://doc.rust-lang.org/clippy/lint_configuration.html#disallowed-macros)を併用し、別名・マクロ内の呼び出し・機能別構成を試す。構文検査だけで名前解決・外部依存・マクロ展開を保証できない。依存差分と実行時試験を必須とし、直接出力に到達する依存は設定、修正版、差替えのいずれかで閉じる |
| 実出力 | [受入試験](acceptance.md)の全経路を合成入力で実行する。機密がないこと、必要な事実が残ること、終了値と業務結果が正しいことを同時に検査。失敗報告自体にも入力・出力の原文を含めない |

最初の移行中は[現行2表](server-output.md)と[周辺ツール](tool-output.md)の各行に対応する既存箇所だけを期限付きで追跡し、新たな逸脱で即失敗とする。移行終了時にはその例外をゼロにする。実装者が自分の変更だけで例外を追加できないよう、共通担当が許可表、独立レビュー担当が拒否試験を管理する。
