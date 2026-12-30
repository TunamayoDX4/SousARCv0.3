# サーバーとライブラリの出力経路

調査基点は `3baee6554166d22441185fd2cb6553bdfbcf121c`。対象は `crates/` 配下の Rust コード 306 ファイル（installer・xtask・ssdf-migrate を除く）。両サーバー、管理 CLI、共通ライブラリの静的調査と未実装の移行仕様を示す。[新規計測点](sites.md)と[周辺ツールの監査](tool-output.md)を併読する。

**現行の本番コードには標準出力 3、標準エラー 15、未購読の `tracing` 12 の計 30 箇所がある。** うち標準エラー 4 箇所は監査 JSON。両サーバーとも [役割別のログディレクトリ](../../../../crates/layout/src/paths.rs#L66)を[起動時に検査](../../../../crates/layout/src/runtime.rs#L160)する。そこへの診断の書き込みは見当たらない。[旧版の実測](../verification.md)は限定した要求への観測結果。

## 現行の明示出力と移行先

表の行番号は出力箇所。移行先と確認方法は実装時の案。機密性の「あり」は禁止値を直接渡す経路、「可能」は入力やエラーに依存する経路、「なし」は固定文言等に限る経路を指す。`tracing` の欄は購読した場合の内容を示す。

### 起動・CLI・共通診断

| 現行の出力元 | 出力内容と機密性 | 移行先・検証 |
| --- | --- | --- |
| [layout/src/runtime.rs L41](../../../../crates/layout/src/runtime.rs#L41) 標準出力 | `--build-info` で埋め込み文字列をそのまま返し、配備検証やランタイム起動前に終了。可能。[ビルド情報](../../../../crates/layout/src/info.rs#L57)にはブランチ名、配置先、[固定の論理パス](../../../../crates/layout/src/paths.rs#L41)も含む | CLI の機械可読出力を維持。埋め込み時に許可項目・安全な値を検証し、異常時は固定診断で失敗。両役割で正常時のバイト一致、欠落時の空の stdout、終了値を確認 |
| [authority/src/main.rs L307](../../../../crates/authority/src/main.rs#L307)・[authority/src/main.rs L319](../../../../crates/authority/src/main.rs#L319) 標準出力 | `seed-sprites` の文書確認、`reindex` の索引更新。あり。[所有者検索](../../../../crates/auth/src/lib.rs#L174)後の `user.id` は[ログイン ID](../../../../crates/auth/src/flows.rs#L387) | 操作別の固定成功文に置換。対象所有者を操作者として扱わない。成功、未登録、処理失敗で終了値と ID の不在を確認 |
| [authority/src/main.rs L117](../../../../crates/authority/src/main.rs#L117) 標準エラー | `StartupError` に変換できない `anyhow::Error` を `Debug` で表示。あり。管理 CLI の[投入時の題名](../../../../crates/documents/src/seed.rs#L249)・[競合キー](../../../../crates/documents/src/seed.rs#L335)・[索引再構築時の文書キー](../../../../crates/documents/src/index.rs#L438)などの文脈が届き得る | 操作ごとの固定診断と失敗終了。破損レコード・競合・DB 障害を注入し、原因列とバックトレースの不在を確認 |
| [authority/src/main.rs L286](../../../../crates/authority/src/main.rs#L286)・[content/src/main.rs L611](../../../../crates/content/src/main.rs#L611) 標準エラー | HTTPS の待受アドレスとポート。可能。実際のソケットから取得する環境情報。 | 各 `application.log` に待受準備の成否。ポート自動割当でもアドレスを出さず、待受失敗と区別 |
| [content/src/main.rs L613](../../../../crates/content/src/main.rs#L613)・[content/src/main.rs L615](../../../../crates/content/src/main.rs#L615) 標準エラー | 公開 URL 設定時は `url.base()` と末尾のスラッシュ（可能。ホスト・配置パス）。未設定時は固定のルート案内（なし） | `application.log` に`public.root` または `public.prefix` だけを記録。ルートと複数階層で各 1 件、URL 原文なしを確認 |
| [startup/src/lib.rs L85](../../../../crates/startup/src/lib.rs#L85) 標準エラー | `report` は起動失敗、工程・位置・原因・修正・補足を表示し終了値 1。可能。設定ファイルや対象の実パス、待受先を含む | 固定の日本語診断を 1 回。初期化後は該当分類の ERROR を記録。配備・設定・TLS・DB・待受失敗で各 1 回と終了値を照合 |
| [startup/src/lib.rs L93](../../../../crates/startup/src/lib.rs#L93) 標準エラー | `warn` は同じ形式の起動警告。可能。[Content の辞書ミラー](../../../../crates/content/src/search_dictionary.rs#L46)で設定と辞書のパス、Authority への中継案内を出して続行 | `application.log` に固定の WARN。辞書破損で警告 1 件と中継継続、辞書未指定で警告なしを確認 |

`report` の呼び出しは、配備・ランタイム・実行失敗の順で Authority [98](../../../../crates/authority/src/main.rs#L98)・[104](../../../../crates/authority/src/main.rs#L104)・[115](../../../../crates/authority/src/main.rs#L115)、Content [461](../../../../crates/content/src/main.rs#L461)・[465](../../../../crates/content/src/main.rs#L465)・[469](../../../../crates/content/src/main.rs#L469)。`warn` は [Content の 1 箇所](../../../../crates/content/src/search_dictionary.rs#L55)。[表示処理](../../../../crates/startup/src/lib.rs#L100)は[制御文字のエスケープ](../../../../crates/startup/src/lib.rs#L140)だけでは値を隠せない。[TOML 診断](../../../../crates/transport/src/settings.rs#L28)の固定文・[設定名の許可リスト](../../../../crates/transport/src/settings.rs#L133)、[I/O 分類](../../../../crates/startup/src/lib.rs#L153)、[SQL の型・コード判定](../../../../crates/postgres/src/lib.rs#L72)は活用し、[配備ルート](../../../../crates/layout/src/runtime.rs#L26)、[TLS ファイル](../../../../crates/transport/src/tls.rs#L33)、[DB パス](../../../../crates/fjall/src/lib.rs#L48)、[待受先](../../../../crates/startup/src/lib.rs#L200)の実値と任意の `cause`・`repair`・`note` はそのまま出さない。

### 監査 JSON

4 箇所とも `eprintln!` でイベント名と時刻を含む JSON を標準エラーに出す。トークン本体の直接出力はないが、検証済みの識別子も禁止対象。

| 現行の出力元 | 出力内容と機密性 | 移行先・検証 |
| --- | --- | --- |
| [content/src/external.rs L147](../../../../crates/content/src/external.rs#L147) `external_document_response` | [外部ルートの middleware](../../../../crates/content/src/external.rs#L124)がチャネル・一致した経路・メソッド・状態と任意の利用者 UUID・委任 ID を出す。あり。[principal 取得後](../../../../crates/content/src/external/authority.rs#L337)に監査用の `OnceLock` を埋める | 監査専用の `AuditIdentity` と受け渡しを削除し、業務用の principal は維持。通常の応答は `application.log`、対象操作の受付・中継は該当監査へ。上流の確定結果が分からなければ `unknown`。成功・未認証・404・405 で固定経路、未知メソッドの分類と利用者・委任 ID の不在を確認 |
| [authority/src/external.rs L265](../../../../crates/authority/src/external.rs#L265) `external_api` | [認可処理](../../../../crates/authority/src/external.rs#L204)でチャネルの資源・メソッド・動作・文書 UUID・状態、認証済みなら利用者キー・委任・[対象の種別とキー](../../../../crates/model/src/external.rs#L63)。あり。未認証でもパス断片が `action` に入り、文書 UUID を取得し得る。セッションの対象外は早期 404 | 認可結果は `user_security_ops.log`、文書・画像の確定は `application.log` の `resource.operation` と照合。REST・MCP・セッションの許可、拒否、早期終了を分け、経路の自由文字列と委任・対象・文書 ID を除く |
| [auth/src/external/management.rs L111](../../../../crates/auth/src/external/management.rs#L111) `personal_api_token` | 操作、[利用者キー・委任 ID・対象](../../../../crates/auth/src/external/management.rs#L175)、読み書き・セッション・画像・一括出力の権限、状態。あり。発行・一括出力権限変更・失効の確定後 | Authority の `user_security_ops.log`。発行・変更・失効を各 1 件、競合再試行と API のトークン返却を分けて検証 |
| [auth/src/oauth.rs L93](../../../../crates/auth/src/oauth.rs#L93) `oauth` | 操作、利用者キー、任意の接頭辞付き委任 ID と対象。あり。同意拒否でも利用者キーが残る。HTTP 状態は含まない | Authority の `user_security_ops.log`。同意・発行・更新・失効・再使用検出を区別。拒否と失効の成否、未確定時の扱いを確認 |

PAT の呼び出しは [発行](../../../../crates/auth/src/external/management.rs#L208)・[一括出力権限](../../../../crates/auth/src/external/management.rs#L269)・[失効](../../../../crates/auth/src/external/management.rs#L393)。OAuth は [同意](../../../../crates/auth/src/oauth/consent.rs#L329)・[拒否](../../../../crates/auth/src/oauth/consent.rs#L337)・[所有者による失効](../../../../crates/auth/src/oauth/management.rs#L163)・[発行](../../../../crates/auth/src/oauth/tokens.rs#L287)・[コード再使用](../../../../crates/auth/src/oauth/tokens.rs#L327)・[更新トークン再使用](../../../../crates/auth/src/oauth/tokens.rs#L418)・[更新](../../../../crates/auth/src/oauth/tokens.rs#L464)・[失効](../../../../crates/auth/src/oauth/tokens.rs#L517) の 8 箇所。再使用時は失効の `success` と要求の `denied` を区別する。[同意応答](../../../../crates/auth/src/oauth/consent.rs#L335)や[発行応答](../../../../crates/auth/src/external/management.rs#L209)の秘密値は監査項目から外す。

### 定期処理と画像の標準エラー

| 現行の出力元 | 出力内容と機密性 | 移行先・検証 |
| --- | --- | --- |
| [content/src/external/handles.rs L114](../../../../crates/content/src/external/handles.rs#L114) | 期限切れハンドルの回収失敗と `{e}`。あり。[DB 走査・復号・確定](../../../../crates/content/src/external/handles.rs#L138)由来の生エラー | Content の `application.log` に回収失敗。DB 障害は `db.log` の原因を参照。破損値・確定失敗と 60 秒後の再実行を確認 |
| [images/src/lib.rs L101](../../../../crates/images/src/lib.rs#L101) | 未完了画像の復旧処理全体の再試行と `{error}`。あり。[ジョブ走査・復号](../../../../crates/images/src/catalog.rs#L373)の生エラー | Authority の `application.log` に復旧失敗。走査失敗・不正な行と個別処理の失敗を区別し、次の周期で再試行 |
| [images/src/catalog.rs L282](../../../../crates/images/src/catalog.rs#L282) | 論理削除の確定後、物理削除等の失敗と `{e}`。あり。[ストレージ・利用量更新](../../../../crates/images/src/catalog.rs#L317)由来の生エラー | 同じく `application.log` に後処理の WARN。削除の成功応答を保ち、回収の再試行と照合 |
| [images/src/catalog.rs L389](../../../../crates/images/src/catalog.rs#L389) | 個別ジョブの取消・回収失敗と `{e}`。あり。生エラーを出し、次のジョブへ進む | 同じく `application.log` に個別の WARN。複数ジョブのうち 1 件だけ失敗させ、全体の失敗との重複なしと後続の処理を確認 |

### 文書ライブラリの未購読イベント

[Authority が文書フックと閲覧整理を開始](../../../../crates/authority/src/main.rs#L218)する。組み込みの `sousarc.trace.v1` は業務イベントの配送先。コールバックが成功すると[待ち行列から削除](../../../../crates/documents/src/hooks/delivery.rs#L239)されるため、現状では後で購読しても過去分を取り戻せない。

| 現行の出力元 | イベントと機密性 | Authority での移行先・検証 |
| --- | --- | --- |
| [documents/src/api.rs L133](../../../../crates/documents/src/api.rs#L133) ERROR | 汎用 API エラーを 500 に変換する際の `%error`。あり。[文書レコード復号](../../../../crates/documents/src/catalog.rs#L123)等の生エラー | `application.log` に固定の文書処理失敗。破損レコードで 500 と安全な原因を確認 |
| [documents/src/external.rs L187](../../../../crates/documents/src/external.rs#L187) ERROR | 外部閲覧失敗。なし。引数を捨てて固定文と 500 | 同じく固定コードを維持。外部読み取り障害で応答を維持し、認可拒否と区別 |
| [documents/src/external/browsing/storage.rs L210](../../../../crates/documents/src/external/browsing/storage.rs#L210) ERROR | 定期閲覧セッション整理の `%error`。あり。[期限キーの処理・復号](../../../../crates/documents/src/external/browsing/storage.rs#L155)等の生エラー | `application.log` に整理失敗。初回の[起動失敗](../../../../crates/authority/src/main.rs#L226)と稼働中の再試行を分けて確認 |
| [documents/src/mutations/portable.rs L75](../../../../crates/documents/src/mutations/portable.rs#L75) ERROR | 文書転送の未分類失敗で `%err` と 500。あり。生エラー。既知の画像エラーは早期に返す | `application.log` に固定の転送失敗。画像形式違反・上限・競合の応答を保ち、障害時だけ ERROR |
| [documents/src/mutations/portable/upload.rs L32](../../../../crates/documents/src/mutations/portable/upload.rs#L32) DEBUG | アーカイブ読込失敗の `%e`。あり。生エラーを出し、容量超過と不正形式に分岐 | `application.log` に失敗分類のみ。破損入力・上限超過で本文の不在と各応答を確認 |
| [documents/src/mutations/portable/download.rs L89](../../../../crates/documents/src/mutations/portable/download.rs#L89) WARN | アーカイブ書込失敗の `%e`。あり。生エラー。上限超過は先に返す | `application.log` に符号化失敗の固定コード。書込障害と上限超過を分けて検証 |
| [documents/src/hooks.rs L62](../../../../crates/documents/src/hooks.rs#L62) INFO | 文書確定通知。あり。[業務イベント](../../../../crates/documents/src/hooks.rs#L35)のイベント・要求 ID、所有者、工房、文書、親、版、種別、操作を渡す | `application.log` に固定の通知種別と配送成否。新規作成・更新・再配送で業務 ID とログ用 ID の分離を確認 |
| [documents/src/hooks/delivery.rs L75](../../../../crates/documents/src/hooks/delivery.rs#L75) WARN | 配送タスクの終了異常。なし。固定文のみ | `application.log` に停止分類。タスクの異常終了とキャンセルで生の `JoinError` が出ないことを確認 |
| [documents/src/hooks/delivery.rs L95](../../../../crates/documents/src/hooks/delivery.rs#L95) WARN | 配送レコードの復号失敗。あり。所有者・文書・版を含む [DB キー](../../../../crates/documents/src/hooks.rs#L115) を `%key` で渡す | `application.log` に不正レコードの分類。壊れた先頭行でキーを隠し、他の文書の配送を確認 |
| [documents/src/hooks/delivery.rs L125](../../../../crates/documents/src/hooks/delivery.rs#L125) WARN | 未処理の配送を走査できない。なし。固定文のみ | `application.log` に走査失敗。DB 障害時に `db.log` の原因を参照し、復旧後の再開を確認 |
| [documents/src/hooks/delivery.rs L142](../../../../crates/documents/src/hooks/delivery.rs#L142) WARN | 配送処理の失敗で `queue_key` を出して中断。あり。上記と同じ DB キー | `application.log` に配送失敗。確定失敗時に後続行を進めず、キーを隠すことを確認 |
| [documents/src/hooks/delivery.rs L234](../../../../crates/documents/src/hooks/delivery.rs#L234) WARN | コールバック失敗時の再試行案内。あり。業務の `event_id`。待機時間の保存はこの出力の後 | `application.log` に再試行の結果。保存成功と失敗を区別し、再起動後も業務 ID を出さず既知のログ ID だけを参照 |

## 暗黙の出力経路

### 引数・終了処理・パニック

- [Authority の main](../../../../crates/authority/src/main.rs#L81) と [Content の main](../../../../crates/content/src/main.rs#L453) は `ExitCode` を返す。内部の `run` は [Authority](../../../../crates/authority/src/main.rs#L123) が `anyhow::Result`、[Content](../../../../crates/content/src/main.rs#L473) が `Result<(), StartupError>`。両方とも失敗を明示的に処理する。対照的に [WebAuthn の例](../../../../crates/webauthn/examples/preflight.rs#L311) は `main` が `Result` を返すため、失敗時に標準エラーへ `Debug` が出る。本番の入口は `ExitCode` を維持する。[Rust の Termination](https://doc.rust-lang.org/std/process/trait.Termination.html)
- [Authority の引数解析](../../../../crates/authority/src/main.rs#L82)・[Content の引数解析](../../../../crates/content/src/main.rs#L454)の `Args::parse()` と [Authority のサブコマンド欠落](../../../../crates/authority/src/main.rs#L83)の [`.exit()`](../../../../crates/authority/src/main.rs#L89) は Clap が直接出力して終了する。ヘルプは stdout・0、用法エラーは stderr・2。未知の引数、実行名、`--owner`、[共通の配置ルート](../../../../crates/layout/src/lib.rs#L19)の環境値が表示され得る。`try_parse()` と固定のエラー分類を使い、ヘルプは固定の実行名と `hide_env_values(true)` で生成する。既知の廃止オプション名は固定文で案内する。`--help`、未知の引数、引数不足を試し、実行名と環境値の試験文字列が両出力に現れないことと終了値を確認する。Clap 4.6.10 の `clap_builder/src/derive.rs:31`、`error/mod.rs:222`、`output/help_template.rs:770` を確認した。[Clap の環境値の非表示](https://docs.rs/clap/4.6.10/clap/builder/struct.Arg.html#method.hide_env_values)
- `anyhow` の `{}` と `to_string()` は最外層、`{:#}` は原因列、`{:?}` は原因列と取得済みのバックトレースを含み得る。最外層も動的な値を持つ。[辞書の原因列](../../../../crates/authority/src/config.rs#L151)や[中継の型判定](../../../../crates/content/src/auth_gateway.rs#L22)のように分類に使い、文字列化した原因を出力しない。[anyhow 1.0.105](https://docs.rs/anyhow/1.0.105/anyhow/struct.Error.html#display-representations)
- [ランタイム初期化](../../../../crates/transport/src/runtime.rs#L9)は `TOKIO_WORKER_THREADS` を先に検証し、[構築中だけ](../../../../crates/transport/src/runtime.rs#L28)空のフックに差し替えて `catch_unwind` 後に戻す。以後は既定のフックがペイロード、位置、設定次第でバックトレースを stderr に出し得る。Tokio のタスクが `JoinError` になってもフックは捕捉前に走る。Tokio 1.54.1 の `runtime/task/harness.rs:525` を確認した。[set_hook](https://doc.rust-lang.org/std/panic/fn.set_hook.html)・[catch_unwind](https://doc.rust-lang.org/std/panic/fn.catch_unwind.html)
- 移行時は両 `main` の冒頭で固定文だけのフックを登録し、構築中の二重診断を避ける。ペイロード・位置・スレッド名・バックトレースを出さず、既定フックへ委譲しない。フック内では通常のロックやログ書込に依存しない。構築失敗は既存の診断で 1 回、稼働中は安全な通知と捕捉側の障害記録を照合する。二重パニック・スタック枯渇・強制終了は別に検証する。

### 依存クレートと購読の境界

両バイナリの通常依存に `tracing 0.1.44` の `log` 機能と `log 0.4.35` がある。`log-always` は無効。`tracing-subscriber` はロックファイルにない。アプリ内の subscriber・logger 登録は 0 件で、`RUST_LOG` だけでは既存イベントは出ない。未購読時の `log` への転送も既定の logger では破棄される。導入時に `tracing-log` 付きの `try_init` を使うと逆方向の転送も有効になり得る。[tracing](https://docs.rs/tracing/0.1.44/tracing/#emitting-log-records)・[log](https://docs.rs/log/0.4.35/log/)・[SubscriberBuilder](https://docs.rs/tracing-subscriber/0.3.23/tracing_subscriber/fmt/struct.SubscriberBuilder.html#method.try_init)

| 依存の確認箇所 | 現行の条件と移行時の対策 |
| --- | --- |
| SQLx 0.8.6 `sqlx-core/src/connection.rs:194`・`logger.rs:104` | [Authority のプール接続](../../../../crates/postgres/src/lib.rs#L67)は既定の通常 DEBUG・遅い SQL の WARN を抑止していない。`sqlx::query` に要約や SQL 本文が渡り得る。接続設定で両方を無効化し、DB 操作は専用型に限定する。[ConnectOptions](https://docs.rs/sqlx/0.8.6/sqlx/trait.ConnectOptions.html#method.disable_statement_logging) |
| Fjall 3.1.13 `src/recovery.rs:23,144,228`・`file.rs:21` | 両側で `log` に保存先・ジャーナルパス・生エラーが渡り得る。ドライバーの出力は受けず、[共通の保存処理](../../../../crates/fjall/src/lib.rs#L177)で型から分類する |
| Axum 0.8.9 `axum-core 0.5.6/src/macros.rs:12`、RMCP 3.12.1 `src/service.rs:1664,1717,1721`・`transport/streamable_http_server/tower.rs:1619` | 拒否の応答本文、RPC ID・要求・結果・エラー・メッセージを記録し得る。両側で依存のイベントとスパンを除外。拒否・不正 JSON・MCP の応答を TRACE で検査 |
| reqwest 0.12.28 `src/connect.rs:929,1996,2019`・`error.rs:15`、rustls 0.23.46 `src/server/hs.rs:442` | 接続先・URL 付きエラー、通信の詳細出力を有効にすると送受信バイトも対象。詳細出力は既定で無効。Authority の通常依存では rustls の `logging` が有効、Content 単独では無効。両側で TLS の詳細と鍵記録を無効にし、[構成](../../../../crates/transport/src/tls.rs#L163)と中継失敗は固定分類にする。[reqwest の設定](https://docs.rs/reqwest/0.12.28/reqwest/struct.ClientBuilder.html#method.connection_verbose) |
| zip 4.6.1 `src/write.rs:1651` | [一括出力](../../../../crates/documents/src/external/batch/output.rs#L147)は `finish()` を呼ぶが、未終了の `ZipWriter` の破棄時に最終化が失敗すると stderr に `Debug` を直接書く。現行はメモリ上の `Cursor`。失敗の到達性は未検証。依存の更新・差し替えを検討し、途中失敗と破棄時の stderr を検査 |
| Tokio 1.54.1 `runtime/scheduler/multi_thread/worker.rs:525`、rayon-core 1.13.0 `src/unwind.rs:26` | ワーカーの異常時に固定文を直接 stderr に出して abort する経路がある。Tokio はデバッグアサーション有効時。アプリのフックだけで全出力を制御できるとは限らない。異常終了は子プロセスで検証 |

上記は依存の代表例。TOML のパーサーの `debug` と ASN.1 の `debug`・`trace` は通常依存で無効。x509-parser 0.16.0 の `src/signature_algorithm.rs:60` はデバッグビルドで未知の署名アルゴリズムの識別子を stderr に出し得る。利用経路は未確認。依存の更新や機能の統合時は、アプリ側の許可リストに加えて直接出力も再確認する。

### HTTP 応答は診断と分ける

[認証 API](../../../../crates/auth/src/router.rs#L37)・[OAuth](../../../../crates/auth/src/oauth.rs#L239)・[画像](../../../../crates/images/src/api.rs#L41)は状態と固定のエラー名を返す。画像の `self.to_string()` も [`Internal` の表示](../../../../crates/images/src/lib.rs#L235)は固定。Content の [認証 API の 502 診断ヘッダー](../../../../crates/content/src/main.rs#L370)は [原因の分類](../../../../crates/content/src/auth_gateway.rs#L8)だけを返す。これらを端末やファイル出力に数えない。

一方、[上流のエラー名](../../../../crates/content/src/external/authority.rs#L178)は文字種と長さだけを検査する。[MCP の診断](../../../../crates/content/src/mcp/presentation.rs#L395)には応答の内容も入る。[内部 principal](../../../../crates/authority/src/external.rs#L105)、[Cookie と認証ヘッダーの中継](../../../../crates/content/src/main.rs#L327)、[本文の転送](../../../../crates/content/src/main.rs#L431)も通信上のデータ。応答からログに取り込む情報は固定分類・状態に限る。[SSDF の JS 例外](../../../../crates/ssdf/src/wasm.rs#L80)も [WASM 専用](../../../../crates/ssdf/src/lib.rs#L13)の返却経路。

## 集計と再現方法

対象の列挙と候補の検索はリポジトリルートから行う。集計は Tree-sitter の Rust 構文木でコメント・文字列・文字リテラルを除き、マクロ引数内を含めて一致ごとに数えた。行数や実行回数とは異なる。

```sh
git ls-files 'crates/**/*.rs' | rg -v '^crates/(installer|xtask|ssdf-migrate)/'
rg -n -g '*.rs' -g '!crates/{installer,xtask,ssdf-migrate}/**' \
  '\b(e?print(ln)?|dbg|write(ln)?|log|trace|debug|info|warn|error|event|span|instrument)\s*!|\b(stdout|stderr|tracing|log|subscriber|logger)\b|\b(report|warn|audit|exit|set_hook|take_hook|set_global_default|with_default|set_logger|set_boxed_logger|try_init|init)\s*\(|#\[(tracing::)?instrument|\bfn main\b' crates
rg -n -g '*.rs' -g '!crates/{installer,xtask,ssdf-migrate}/**' \
  '\b(panic|unreachable|unimplemented|todo|(debug_)?assert(_eq|_ne)?)\s*!|\.\s*(unwrap|expect)(_err)?\s*\(|\b(panic_any|catch_unwind|resume_unwind|source|chain|context|with_context|downcast_ref|to_string)\s*(::<[^>]*>)?\s*\(|\b(Debug|Display)\b' crates
for role in authority content; do
  cargo tree --locked --offline -p "sousarc-$role" -e normal -f '{p} {f}' --prefix none | sort -u
done
```

- ファイルは本番 `src` 199、テスト専用 103、例 3、ビルド 1。テストは `/tests/`・ファイル名の `tests`・[テスト配下から参照する補助ファイル](../../../../crates/documents/src/tests_portable.rs#L11)と、各ファイル内の `#[cfg(test)]`・`#[cfg(all(test, …))]`・`#[test]`・`#[tokio::test]` の対象項目。[保存契約の試験用関数](../../../../crates/store/src/lib.rs#L79)も [開発依存の機能](../../../../crates/fjall/Cargo.toml#L14)としてテストに算入した。本番列は共通コードを 1 回数え、対象 OS・機能別の到達性を絞らない。
- `print!`・`println!`・`eprintln!` は本番 1・2・13、テスト 0・0・5、例 0・6・3、ビルド 0・2・0。`dbg!`・`eprint!`・直接の `log` マクロ・`#[instrument]` は 0。`tracing` は ERROR 4・WARN 6・INFO 1・DEBUG 1。標準エラーへの `writeln!` は本番 2。残る本番の `write!` 23 と `writeln!` 5 は [表示の組立](../../../../crates/startup/src/lib.rs#L101)、[MCP の文字列](../../../../crates/content/src/mcp/listings.rs#L74)、[索引](../../../../crates/documents/src/index.rs#L32)、[添付名](../../../../crates/documents/src/mutations/portable/download.rs#L124)、[SSDF の描画](../../../../crates/ssdf/src/document/external/render/table.rs#L68)等。テストの `write!` 2 は [URL の組立](../../../../crates/documents/src/tests.rs#L199)。
- 本番の `fn fmt` は 6 件。[画像データ](../../../../crates/images/src/reading.rs#L27)の `Debug` は画像本体を省くが、[画像の計画](../../../../crates/images/src/catalog/transfer.rs#L34)はキーと警告を含む。関数名と開き括弧で拾う `source` 11 件・`chain` 19 件には同名の定義やイテレータも含む。原因の参照と出力を区別した。[文書の参照検査](../../../../crates/documents/src/api/reference_health/scan.rs#L244)の `report` もページ内の診断を組み立てる処理。
- 集計は構文上の候補。添字アクセス、算術、ロック、標準出力や標準エラーへの書込失敗、マクロ展開で生じるパニックや依存内部の全経路を網羅しない。クレートの挙動は Context7 でライブラリを解決し、版を指定して照会した上で、公式資料と `Cargo.lock` に対応する配布ソースで照合した。配布ソースの行番号は各クレート内の位置。

| パニックに関係する構文 | 本番 | テスト | 例 | ビルド |
| --- | ---: | ---: | ---: | ---: |
| `.unwrap()` / `.expect()` | 43 / 137 | 4,032 / 90 | 29 / 0 | 0 / 0 |
| `.unwrap_err()` / `.expect_err()` | 0 / 0 | 63 / 2 | 0 / 0 | 0 / 0 |
| `panic!` / `unreachable!` | 0 / 26 | 39 / 7 | 0 / 0 | 0 / 0 |
| `assert!` / `assert_eq!` / `assert_ne!` | 1 / 0 / 0 | 1,817 / 3,715 / 66 | 5 / 10 / 0 | 0 / 0 |
| `debug_assert!` / `debug_assert_eq!` / `debug_assert_ne!` | 2 / 2 / 0 | 0 / 0 / 0 | 0 / 0 / 0 | 0 / 0 / 0 |
| 合計 | 211 | 9,831 | 44 | 0 |

`todo!`・`unimplemented!`・`panic_any`・`resume_unwind` は 0。SSDF に `expect` 109 と `unreachable!` 24 が集中する。固定の前提を置く [CLI](../../../../crates/authority/src/main.rs#L108)や [SMTP 設定](../../../../crates/auth/src/config.rs#L100)と、[Cookie 構築](../../../../crates/auth/src/router.rs#L131)、[応答ヘッダー](../../../../crates/content/src/main.rs#L429)、[キャッシュのロック](../../../../crates/content/src/search_cache.rs#L69)、[編集対象の添字](../../../../crates/documents/src/mutations/external_edit/tree.rs#L181)、[SSDF の親ノード](../../../../crates/ssdf/src/document/external/fragment.rs#L45)を区別する。外部入力・保存データ・I/O から失敗し得る箇所は型付きの失敗に変換し、不変条件違反は安全なフックで扱う。件数は到達可能な障害の数を示さない。

### テスト・例・ビルドの明示出力

| 出力元 | 現行の用途・機密性と扱い |
| --- | --- |
| [lindera/tests/support/mod.rs L25](../../../../crates/lindera/tests/support/mod.rs#L25)・[lindera/tests/dictionary.rs L36](../../../../crates/lindera/tests/dictionary.rs#L36) | stderr に辞書名・指紋・読込時間、試験文のトークンの `Debug`。試験データ限定。実入力を渡さず手動試験を維持 |
| [lindera/tests/relevance.rs L273](../../../../crates/lindera/tests/relevance.rs#L273)・[lindera/tests/relevance.rs L282](../../../../crates/lindera/tests/relevance.rs#L282)・[lindera/tests/relevance.rs L322](../../../../crates/lindera/tests/relevance.rs#L322) | stderr に試験検索語・順位・文書とアンカー・時間、集計、見出し。検索語は機密になり得る。専用の試験コーパスでのみ維持 |
| [documents/src/hooks/tests/process.rs L98](../../../../crates/documents/src/hooks/tests/process.rs#L98) | 一時ファイルへの試験イベント JSON。所有者・文書等を含む。配送の副作用を照合する試験用に維持し、実データを使わない。[子の stdout](../../../../crates/documents/src/hooks/tests/process.rs#L52)は破棄 |
| [authority/src/startup_tests.rs L362](../../../../crates/authority/src/startup_tests.rs#L362)・[content/tests/startup.rs L15](../../../../crates/content/tests/startup.rs#L15) | 子プロセスで共通の `report` を呼び、失敗終了と環境値の不在を確認。試験用の診断経路を維持 |
| [webauthn/examples/preflight.rs L86](../../../../crates/webauthn/examples/preflight.rs#L86)・[webauthn/examples/preflight.rs L240](../../../../crates/webauthn/examples/preflight.rs#L240)・[webauthn/examples/preflight.rs L326](../../../../crates/webauthn/examples/preflight.rs#L326) | stderr は固定の拒否分類と状態。stdout は登録・検証結果とローカルの URL。証明や鍵の直接出力はない。試験専用の案内を維持し、`main` の生エラーは固定分類へ |
| [ssdf/examples/reference_cost.rs L128](../../../../crates/ssdf/examples/reference_cost.rs#L128)・[ssdf/examples/reference_cost.rs L203](../../../../crates/ssdf/examples/reference_cost.rs#L203)・[ssdf/examples/reference_cost.rs L212](../../../../crates/ssdf/examples/reference_cost.rs#L212) | stderr は測定見出しと件数・サイズ・時間。stdout は `--web` 時の試験文書と参照データ。専用の固定入力で出力形式を確認 |
| [ssdf/examples/table_function_cost.rs L118](../../../../crates/ssdf/examples/table_function_cost.rs#L118)・[ssdf/examples/table_function_cost.rs L130](../../../../crates/ssdf/examples/table_function_cost.rs#L130)・[ssdf/examples/table_function_cost.rs L144](../../../../crates/ssdf/examples/table_function_cost.rs#L144) | stdout は `--web` の試験本文・計算結果、通常の測定値と見出し。試験文書専用の形式を維持 |
| [ssdf/build.rs L2](../../../../crates/ssdf/build.rs#L2)・[ssdf/build.rs L10](../../../../crates/ssdf/build.rs#L10) | stdout に Cargo の再実行条件と条件付きの WASM リンク設定。機密なし。ビルド指示を維持 |

## 実装順と受入条件

1. **共通出力担当**が [イベント形式](contract.md)の `trace_id`・`span_id`・`parent_span_id`・`log_event_id`・`connection_id`・`refs` を引き継ぐ `LogWrapper` 専用型を定義する。固定の操作・段階・原因と [`outcome`](contract.md) の `success`・`denied`・`failure`・`unknown` を使う。接続 ID は観測できた側で発行し、業務 ID を流用しない。認証済みの本人を照合する Authority の監査だけに `User.key` 由来の `actor_hash` と `key_id` を組で許可する。
2. **各出力元の担当**が旧出力を置換してから、両サーバーの入口で購読を有効にする。初期化前と出力障害時も固定診断に限定し、標準出力・標準エラー・journal を含む全経路で生のユーザー情報、認証情報、本文、DB 情報、生エラーを禁止する。汎用の `Debug`・`Display`・`Serialize` は渡さない。[`#[instrument(skip_all)]`](https://docs.rs/tracing/0.1.44/tracing/attr.instrument.html) と明示項目を使い、戻り値・エラーの自動記録を避ける。外部のイベント・親スパン・`log` 転送を既定で拒否し、許可した型と項目を出力直前にも検査する。
3. **振り分け担当**が各役割に `application.log`（HTTP・公開側接続を含む）、`db.log`、内部接続の `conn_content.log`（Authority）または `conn_authority.log`（Content）、`user_important_ops.log`、`user_security_ops.log`、`error.log` の 6 ファイルを固定する。ERROR 抜粋は Authority の全 5 種と Content のアプリ・DB・内部接続の 3 種。元の `log_event_id` を維持し、仮名・鍵世代を抜粋から除く。
4. **統合試験担当**が [Authority の CLI](../../../../crates/authority/tests/startup.rs#L8)・[Content の CLI](../../../../crates/content/tests/startup.rs#L74)・[起動時の入力検査](../../../../crates/content/src/startup_tests.rs#L15)を拡張する。引数、環境、パス、利用者、委任、ヘッダー、本文、DB、例外に異なる試験文字列を入れる。通常と TRACE、`RUST_LOG`・`RUST_BACKTRACE`・`RUST_LIB_BACKTRACE` 有効時に両プロセスの全出力を採取し、禁止値の不在、期待行の存在、重複、終了値を確認する。異常な出力先、パニック、再試行、認可拒否、片側だけの更新も試す。

**調整事項**　`--build-info` は固定の論理パスを含む配備メタデータを CLI の契約として維持する前提。自由入力のブランチ名・配置先を安全に制約できない場合は、生成側と検証側で形式変更を同時に決める。[起動診断のパスを期待する既存テスト](../../../../crates/content/src/startup_tests.rs#L32)は固定の設定名・工程を検査する形に改める。管理 CLI の監査対象、監査保存失敗時の操作継続、旧 JSON を読む収集側の移行は共通設計で確定する。上記の実プロセス試験は未実施。
