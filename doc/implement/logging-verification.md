# ログ機構の検証記録

対象は [SousARC v0.3 のログ運用](logging.md)。[仕様の受入表](../research/server-logging/spec/acceptance.md) の項目ごとに、何を観測したか、再確認には何が必要かを記録する。調査時のコミットは `23918149557b229ae0aa2b879bd8af96aab9e591`。工程と受け渡しは [分担記録](logging-assignment.md) を参照。

## 検証の境界

- Linux の一時配備に署名した実行ファイルを置き、合成データで両サーバー、保守、閲覧用プロセス、TUI を起動した。開発用の同一 UID と、隔離コンテナの管理者、サービス、閲覧者を分けた構成の両方を調べた。実運用のアカウント、鍵、DB、ストレージは使用していない。
- Fjall は試験ごとの一時ディレクトリ、PostgreSQL 18 はループバックの専用クラスタに接続した。直接 DB を使う Rust 試験では、一件ごとに空の DB を作成し、終了後に削除した。ブラウザー試験は専用の DB で実行した。S3 互換試験はローカルの Moto を使用した。
- 標準出力、標準エラー、プロセス終了値、現在と切替後の JSONL、保守の引き継ぎ、閲覧用の複写、照会結果を区別する。成功行と失敗行の両方を期待し、欠落や二重記録も検出する。CI では本文を含む比較結果、スクリーンショット、ブラウザーのトレースを収集しない。
- 時刻と容量の境界は合成した時刻と小さい試験枠でも再現した。書込・同期の故障はテスト用の入出力と子プロセスの途中終了で検証した。実機の電源断、実際のディスク障害、長期稼働での寿命は別の試験になる。

## 項目ごとの根拠

| 項目 | 試験・確認箇所 | 観測した結果 |
| --- | --- | --- |
| Q01 出力の制約 | [構文検査](../../crates/xtask/src/check_log_output/) と [違反を埋め込む試験](../../crates/log-checks/tests/safety.rs) | 直接出力、別名、入れ子、計測属性、承認済み呼出しの変更を検出した。未登録ファイルも対象に含め、違反の位置と固定の種類だけを表示する。 |
| Q02 機密混入 | [合成値と捕捉器](../../crates/log-checks/src/) と [両役割の結合試験](../../crates/log-checks/tests/e2e.rs) | 入力の種類ごとに値を変えた。断片、変換後の値、JSON のキーを含む意図的な混入と、空の出力を検出した。成功時、拒否時、停止後の実際の出力も照合した。 |
| Q03 起動と CLI | [Authority](../../crates/authority/tests/startup.rs)、[Content](../../crates/content/tests/startup.rs)、[保守の引き継ぎ](../../crates/authority/src/startup_tests/integration.rs) | ヘルプ・ビルド情報、引数誤り、署名・設定異常、二重起動を区別した。稼働中の保守は Fjall の排他失敗と PostgreSQL の更新成功を別々に確認した。所有者を保護ファイルから取得し、標準出力と診断に再掲しない。 |
| Q04 形式と分類 | [JSONL v1](../../crates/log-schema/tests/wire.rs)、[実ファイルへの書込](../../crates/logging/tests/writer.rs)、[表示結果](../../crates/log-reader/tests/reader.rs) | 各役割6本、両役割で5分類×5段階の通常50行と抜粋8行。ERROR は物理18行、論理10件。Content の操作監査は転記せず、Authority の抜粋から仮名と世代を除去した。 |
| Q05 相関 | [要求ごとの試験](../../crates/logging/tests/context.rs)、[公開境界](../../crates/transport/src/observation/tests.rs)、[ブラウザーと原本の突合](../../web/tests/e2e/logging.spec.ts) | 並行する512要求で親子関係を照合した。外部からの偽装値は採用せず、相互 TLS の検証済み経路だけを継承した。再利用した接続上でも要求を区別し、参照は受理したイベントだけに限定した。 |
| Q06 接続・中継 | [相手証明書](../../crates/transport/src/tls/verify/tests.rs)、[中継](../../crates/content/src/logging_tests.rs)、[認証経路](../../crates/content/src/auth_gateway.rs) | TLS での拒否と要求後の失敗を分離した。上流503の受信、送信後の応答喪失、本文の切断、キャッシュ再検証、ローカル拒否で成功を誤って確定しない。 |
| Q07 DB | [共通契約](../../crates/store/src/)、[Fjall](../../crates/fjall/src/)、[PostgreSQL](../../crates/postgres/src/) | 2方式で確定・不成立・期限切れを区別した。応答喪失の模擬では結果不明を記録し、予約の成功とは別の ID にした。SQL、キー、接続先の値を出力しない。 |
| Q08 認証 | [認証の確定点](../../crates/auth/README.md)、[観測試験](../../crates/auth/src/tests.rs#L2302)、[実要求](../../web/tests/e2e/logging.spec.ts) | 登録、認証、再認証、失効、認証器、PAT、OAuth の再使用、MCP と外部権限を検査した。復旧の受付は個別結果と時間を記録せず、成功した変更は Authority の確定結果で判定した。 |
| Q09 仮名と鍵 | [監査試験](../../crates/logging/src/audit/tests.rs)、[同時確定](../../crates/log-checks/tests/e2e/concurrent.rs) | UUID の同値・不正値と固定ベクトル、別世代での変化、交代中の確定、鍵喪失、権限異常、時計逆行を検査した。各 DB で異なる利用者16人の認証を同時に確定し、16の異なる仮名と ID を照合した。 |
| Q10 本人照会 | [割当てと照会](../../crates/logging/src/audit/tests.rs)、[配送待ちの結合試験](../../crates/log-checks/tests/e2e/audit.rs)、[承認と失効](../../crates/authority/src/admin/local/tests.rs) | 同名再登録、期限、別人、未配送、開示直前の失効を確認した。ID 変更と削除の旧割当ては合成バッチで試験した。v0.3 にはこの2操作の公開 API がない。 |
| Q11 監査の永続性 | [実 DB と子プロセス](../../crates/log-checks/tests/e2e/restart.rs)、[書込中断](../../crates/logging/src/writer/storage/tests/interruption.rs)、[故障注入](../../crates/logging/src/writer/storage/tests.rs) | 業務確定の直前・直後と同期受領の比較削除前・後で終了した。確定前は成功なし、確定後は同じ ID で再配送した。途中の行は閉じた区画に保存し、抜粋の同期前に停止しても再送時に同じ ID を使った。 |
| Q12 容量と停止 | [キュー](../../crates/logging/src/writer/queue/tests.rs)、[保存先](../../crates/logging/src/writer/storage/tests.rs)、[監視](../../crates/logging/src/writer/health.rs) | ERROR の予備枠、監査の待機、満杯、短い書込、同期失敗、改名の中断、日次切替、停止猶予を検査した。未失効の監査原本を容量不足で消さず、失敗した出力先と健康な出力先を区別した。 |
| Q13 閲覧 | [原本の突合](../../crates/logging/tests/transfer.rs)、[Reader](../../crates/log-reader/tests/)、[疑似端末](../../crates/logs/tests/pty.py)、[別 UID](../../web/tests/logging.permissions.ts) | 編集できない閲覧権限での検索16通り、色と色なし、詳細・参照、権限変更、途中行・不正行、4,097件目の再開、幅変更と中断後の端末復元を確認した。仮名だけが異なる衝突も除去前に検出した。 |
| Q14 周辺の診断 | [移行](../../crates/ssdf-migrate/)、[配備と検査](../../crates/installer/)、[開発用ツール](../../crates/xtask/)、[Web](../../web/tests/) | 例外、偽の子プロセス、署名エラー、ブラウザー試験、検索試験と測定出力を確認した。変換結果と明示的なビルド情報は用途に応じた検査を経て返す。ホストの journal や外部 CI の既存記録はこの試験の範囲外。 |
| Q15 文書・画像・ジョブ | [記録箇所](../../crates/documents/LOGGING.md)、[画像](../../crates/images/)、[中継の境界](../../crates/content/src/logging_tests.rs) | 変更の確定とクライアントへの配送、認可と資源操作を区別した。再送、編集競合、切断、回収、配送再試行、RPC の失敗も検査した。 |
| Q16 配布と移行 | [署名と互換性](../../crates/installer/README.md)、[インストーラ](../../scripts/test-installer.sh)、[システム配備](../../scripts/test-system-deployment.sh) | 新規、旧設定、片側更新、ツールの明示更新、署名と権限の異常、実行物の復元を検査した。未対応の役割が残る構成でのツール追加を拒否した。 |

## 結合時に見つけて修正した点

- **並列の認証と監査**　配送先の共通カウンターを同時に更新すると、関係のない利用者の予約が再試行を使い切った。修正前は16件のうち Fjall で2件、PostgreSQL で4件だけ確定した。同期済みのファイルを書き直さず受領の比較削除をやり直し、同じハンドルの予約と比較削除を順番に処理した。各 DB で7回ずつ、16件確定、重複なし、未配送0件を確認した。待機中のキャンセルと期限切れ、鍵交代の競合も別途試験した。
- **停止後の排他**　同時起動した子プロセスに複製された FD が残る間に再起動すると、ロックが残る場合があった。所有者が FD を閉じる前に明示解除し、再現試験で修正前の120回中7回の失敗に対し、修正後は240回中0回だった。
- **履歴が多い本人照会**　全原本の累計に適用していた保持上限を、未配送と照合候補に適用した。先に未配送を読み、固定した全原本を検査し、対象の ID の全コピーを比較する。再走査で別の行の参照を最上位の ID と誤認しないよう、JSON の項目順とエスケープを変えた試験も追加した。保持上限や制限時間を超えると開示しない。
- **保護された管理操作**　起動手順とブラウザー試験では所有者のログイン ID を保護ファイルに移した。旧スクリプト用の入力と保護ファイルを同時に指定した場合も、引数を診断に再掲しない。本人照会では旧割当ての範囲と承認を検査し、結果を引き渡す直前にも再検査した。
- **受け渡しと検索の上限**　原本の検査、閲覧許可の範囲と Reader の画面に保持する件数を分離した。64 MiB での切替、期間外・許可外にある同一 ID の衝突、4,096件での中断と続きの取得を試験した。上限と実測の詳細は [受け渡しの検証](../../crates/logging/src/writer/transfer/README.md) を参照。
- **走査中の追記**　閲覧用ファイルを組み立てる途中に追記されると、次の更新時刻を現在分の失効と判定し、公開に失敗する場合があった。走査開始後の行を次の更新に回し、現在分の有効期限を独立に確認するよう変更した。[走査中の追記を再現する試験](../../crates/logging/src/writer/transfer/source/tests.rs) を修正後に31回繰り返した。全回で追記は次回の更新に含まれた。
- **平常時の出力量**　[実要求の試験](../../web/tests/e2e/logging.spec.ts) を既定設定と TRACE の2通りで実行する。既定設定では通常の本人情報取得に INFO を追加せず、DEBUG と TRACE を出さない。接続確立は要求ごとの件数と分ける。遅延の警告は対象外とし、登録や変更などの監査と失敗の出力をどちらの設定でも確認する。

## 独立監査と再検証

独立した3担当が `82a34015a9e75c49372c76048fc08b36a643a317` を読み取った。Authority は既存試験84件、Content は142件、共通機構・配布・閲覧は106件が成功した。担当間で一部重複する。Authority と Content の担当は既存の合成試験と仕様の照合を行い、指摘箇所の再現・修正・統合は親が担当した。

- **Content の分類**　[画像・ツリー操作](../../crates/content/src/logging_tests.rs) のメタデータ更新、削除、並べ替え、ページ移動で操作行がなかった。上限の大きい編集経路だけを使って分類していたため、メソッドと経路を別に判定するようにした。4経路とも正常中継なら操作が1件、応答ヘッダー受領で結果不明。上限超過なら拒否1件、上流送信0件。画像一覧と誤った経路の判定も修正した。
- **Authority の本人照会**　開始時の DB 障害が WARN、原本読取の障害が INFO で終わっていた。[照会試験](../../crates/logging/src/audit/tests.rs) と [管理 CLI の実ファイル試験](../../crates/authority/src/admin/local/tests.rs) で両障害を ERROR として識別した。承認拒否は WARN、保存期間外は INFO。ERROR の原本に対応する抜粋は同じ ID で、対象の仮名や参照は含まない。
- **受け付け終了後の欠落**　[別プロセスでの試験](../../crates/logging/src/writer/storage/tests.rs) で排出中と終了後に拒否された観測が無通知だった。発行元で固定通知を行い、同じ分類の連続拒否は集約する。再配送される予約は欠落に数えない。修正後に20回連続で成功した。
- **書き込み経路の状態**　標準エラーとカウンターに加え、通常の書込担当が通知をまとめて `log.health` を記録する。[キュー](../../crates/logging/src/writer/queue/tests.rs) の2件の拒否に対して、要約を含む3行の欠落を区別した。[故障時](../../crates/logging/src/writer/storage/tests.rs) は通常行・抜粋・回復を突き合わせ、容量がない場合に二次通知や通知目的の削除をしないことを確認した。
- **保守時の出力**　[Authority の保守](../../crates/authority/src/startup_tests/integration.rs) で、出力段階を制限すると `seed-sprites` 3回で6件のうち1件、稼働中の `reindex` で2件のうち1件しか残らなかった。開始と終了だけを例外にし、単独時の成功・失敗と稼働中の Fjall・PostgreSQL の各結果を確認した。失敗時には終了と同じ ID の抜粋が1件ある。
- **保守の受け渡し領域**　[異常項目の試験](../../crates/logging/tests/maintenance.rs) で、空の子ディレクトリがあると通常行と抜粋を両方失っていた。安全に大きさを数えられる場合に限って、異常の通知、通常行と抜粋、既存の引き渡しの回収を両立した。リンク、他人が書ける子、内容のある子は拒否する。Windows では通常の一覧から除くロックファイルも含めて空を判定する。[Windows の試験](../../crates/logging/src/writer/windows/tests.rs) はクロスビルドのみ。
- **並行試験の起動**　全機能試験で合成 CLI の正常系が1回失敗した。[捕捉器](../../crates/log-checks/src/process.rs) で作成直後の実行ファイルを書込用に開き、起動前の `ETXTBSY` で同じ失敗を再現した。この場合に限り、捕捉期限内で再試行する。起動後の終了値や出力は検査を1回だけ行う。修正後の捕捉と構文検査は20回連続で成功した。
- **期限切れの再表示と追従**　[公開範囲の検査](../../crates/log-reader/src/publication.rs) を [受け渡し](../../crates/logging/tests/transfer.rs) と [TUI](../../crates/logs/tests/pty.rs) で共用する。修正前は公開が2件から1件に変わった後も旧詳細を開けた。署名した `1dc14ac` の Content と TUI を使い、保存30日の区画を用意した後、設定を1日に短縮。30日境界まで約5.5秒の合成行を3つの疑似端末で開き、別の行を追記した。5回とも追従画面は選択を維持し、期限後は静止・休止・追従の全画面で残った行を表示した。画面を開き直しても旧行は現れず、終了後は公開領域と作業領域が消えた。保持2件のとき時刻順に2・3・1が届く試験では3と2を保持した。
- **構文検査と比較値**　[構文検査](../../crates/xtask/src/check_log_output/) は `main` の戻り型とその別名、モジュール・ブロック単位の名前解決、比較値と動的な失敗文を検査する。強化直後の `99a9b0d` で検査対象は4,269箇所。漏洩の実測数ではない。比較をテスト専用の [2マクロ](../../crates/test-assertions/src/lib.rs) に集約し、個別の比較は真偽でも検査した。変更前後で199ファイル、8,998式を照合し、表記に差が残った7式を個別に確認した。23パッケージの試験用依存だけに追加し、通常・ビルド時の依存に含まれないことを検証した。[合成試験](../../crates/log-checks/tests/comparison.rs) では比較の両辺を順に1回ずつ評価し、意図した失敗時に位置は残し両辺を再掲しなかった。検査は構文解析であり、型やマクロ展開を全て証明するものではない。実出力の捕捉試験も継続する。
- **認証の照会と起動時の準備**　`45f4672` でブラウザー試験56件の原本と抜粋10,796行を調べたところ、認証に関する照会246件が `component.ready` に入っていた。このうち222件は未ログイン時のセッション確認が追加で出す INFO だった。`6b9acfb` で [認証設定・セッション・OAuth 公開情報の照会](../../crates/auth/src/observation.rs#L211) を `resource.operation` に分類し、[JSONL 仕様](../research/server-logging/spec/schema.md) と [許可する操作の検査](../../crates/log-schema/tests/wire.rs) を合わせた。[認証の回帰試験](../../crates/auth/src/tests.rs#L2311) と Fjall の[ブラウザー試験](../../web/tests/e2e/logging.spec.ts#L138)の既定・詳細設定は、修正前にいずれも誤分類で失敗した。HTTP の 401 は残し、成功と未ログイン時のセッション判定は DEBUG、429 は WARN、503 は ERROR にした。
- **未ログイン時の Content の監査行**　`6b9acfb` で未ログインのまま `GET /api/v1/auth/me` を100回実行すると、Content は HTTP 応答に加え、利用者の権限を拒否したとする `access.check` を100件（38,600バイト）出していた。`3187cc2` で [中継時に決めた操作](../../crates/content/src/main.rs#L430) を [拒否の判定](../../crates/content/src/operations.rs#L299) に引き継いだ。[Rust](../../crates/content/src/logging_tests.rs#L929) と [ブラウザー](../../web/tests/e2e/logging.spec.ts#L141) の試験が修正前に失敗し、修正後は成功した。除外はこの経路の GET・HEAD で Authority から受け取った 401 に限る。403、別メソッド、似た経路、別の保護対象での拒否は除外しない。
- **MCP の認証成功と個別ツールの拒否**　`3187cc2` の [権限の異なる利用者を含む試験](../../web/tests/e2e/mcp-functional.spec.ts#L22) を両 DB で各3回実行した。6回とも同じ要求・スパンの `access.check` に、認証の成功とセッション操作の拒否が同じ `verify` で出た。`c27c6e1` で [入口の判定](../../crates/mcp/src/transport.rs#L265) は `verify` のまま、[ツールの権限不足](../../crates/content/src/mcp.rs#L142) は [Authority の扱い](../../crates/authority/src/external.rs#L229) に合わせ `dispatch` にした。[回帰試験](../../crates/content/src/logging_tests.rs#L745) ではセッション操作と文書の一括取得について、HTTP 200 内のツールエラーと監査2件を照合した。

## 統合後の確認

検証したコードは `c27c6e123d4161c06889d885a40bc8a0578552c3`。署名する配布物とブラウザー試験は、この版の作業コピーから作成した。以下の数は試験スイートごとの結果で、同じシナリオの再実行や共通の試験を含む。

| 対象 | 確認した結果 |
| --- | --- |
| Rust | 通常と全機能・詳細診断の2回とも1,353件成功、失敗0件、個別条件付き25件。書式と `check-log-output` が成功。既定と全機能の全ターゲットの Clippy は警告なし。ログ関連の6クレートの Rustdoc も警告をエラーにして生成できた。 |
| 個別条件付き25件の内訳 | 専用 PostgreSQL 16件、Moto 1件、実辞書3件、長期履歴の本人照会2件と閲覧2件を別途実行し、24件成功。残りは [通知の再起動試験](../../crates/documents/src/hooks/tests/process.rs) が起動する子プロセス専用の `delivery_worker`。単独では実行しない。 |
| 機能の選択 | `sousarc-logging` で既定機能なし、`log-view`、`authority-audit`、全機能を確認。Reader と組み合わせた試験も成功。 |
| Web と検索 | テストの型検査、単体839件、FIDO2 の5件、WebAssembly のビルド・試験とブラウザーでの書籍検索2回が成功。両 DB で IPADIC を使う公開 URL と MCP の試験が計34件、IPADIC NEologd を使うサーバー側の検索が計4件成功。 |
| ブラウザー全体 | Chromium で2ワーカー、計908件中899件成功、失敗0件、スキップ9件。Fjall は450件成功、4件スキップ。PostgreSQL は449件成功、5件スキップ。外部公開を使う [CIMD](../../web/tests/e2e/oauth-cimd.spec.ts#L32) が両 DB 各4件、[Chromium・Fjall に限定した文書リンク](../../web/tests/e2e/document-links.spec.ts#L194) が PostgreSQL で1件。試験用サーバーの一時データはメモリー上に置き、DB はそれぞれの実装を利用した。 |
| 署名と導入 | Linux の個別配備とシステム配備で `authority`、`content`、`all`、アーカイブの検証、インストーラとシステム配備の試験が成功。準備・実行後に署名元の作業コピーに差分なし。 |
| 片側ずつの更新 | `2391814` で導入し、未対応の役割が残る更新での `--with-logs` を拒否することを確認。今回、先に Authority を更新したときは新形式33行、Content を先に更新したときは22行。接続や再試行によって行数は変動する。新旧の組で登録、認証、プロフィール更新、再起動を試し、相手での確定を推測せずに記録した。どちらも残りの役割と閲覧ツールを更新後に `verify --with-logs` が成功した。 |
| 管理と閲覧 | 別 UID の管理者・サービス・閲覧者で本人照会、鍵交代、公開の停止と作業領域の撤去を確認。署名したプログラムで期限と追従の試験を再度5回行い、3画面とも毎回失効した行を除外した。[閲覧側](../../crates/logs/README.md) と [提供側](../../crates/logging/src/writer/transfer/README.md) に記載した許可例でも、Content の接続エラーの詳細と端末の復元を確認した。 |
| 他の対象 OS | `x86_64-pc-windows-gnu` と `x86_64-apple-darwin` で全機能・全ターゲットの `cargo check` が成功。Windows 向けは `sousarc-logging` の単体試験実行物も生成。どちらも実行していない。 |

### ブラウザー操作と12ファイルの照合

修正後のログ専用試験を既定・詳細の2設定、Fjall と PostgreSQL で各3回実行し、12件とも成功した。[既定のレポーター](../../web/tests/e2e/reporter.ts) の標準出力は試験番号と状態の12行だけで、標準エラーは空だった。同じ設定とレポーターを隔離した作業コピーで使い、試験名、子プロセスの両出力と例外に同じ合成値を入れて意図的に失敗させた。2件とも番号と失敗状態だけを出し、標準エラーは空で、合成値は出力先にも残らなかった。どちらも出力先のファイルは `.last-run.json` だけだった。

これとは別に両 DB 各28件を選び、認証と復旧、接続不能、PAT、公開 API、MCP、文書転送、画像、ログ検査のシナリオで出力を照合した。テスト用データの置き場をメモリー上の一時領域に分けて実行した56件がすべて成功した。2組のサーバーを使う文書転送もあるので、両役割の組は58組となる。

[試験環境](../../web/tests/e2e/harness.ts) の一時コピーで終了処理を追加した。詳細診断の環境変数を指定して標準出力・標準エラーの有無と終了状態を検査し、Content、Authority の順に停止した後、試験データを片付ける前に以下を集計した。集計結果に生の行、仮名、相関 ID や本人の属性は保存しなかった。通常のブラウザー試験では [ログ専用ケース](../../web/tests/e2e/logging.spec.ts) がこのうち主要な照合を行う。

| 確認事項 | 検査と結果 |
| --- | --- |
| 対象範囲 | 58組 × 2役割 × 6本の696ファイル。58組とも両サーバーの終了値は0。標準出力・標準エラーを検出した組は0。 |
| 形式と保存先 | 全10,454行を [`Record::from_line`](../../crates/log-schema/src/record.rs#L133) で検証し、[役割とファイル名](../../crates/log-schema/src/record.rs#L187)、再エンコードとのバイト一致を確認した。Content とエラー抜粋の仮名・鍵世代は0件。 |
| 件数と相関 | イベント10,123件、抜粋331件。重複や同じ ID の衝突は0件。[抜粋の再生成](../../crates/log-schema/src/record.rs#L233) で欠落・余分な抜粋は0件。両役割に現れた trace は組ごとの合計996件、明示した参照529件はすべて対応先が存在した。 |
| 重大度 | Authority で ERROR 232件、WARN 4件、INFO 6,820件、DEBUG 246件、TRACE 72件。Content で順に99件、24件、2,368件、134件、124件。既定・詳細設定と故障を含む試験の合算で、平常時の発生率には使わない。 |
| 修正後の分類 | 認証の照会を `component.ready` に記録した行は0件。詳細設定でセッション確認30件と認証設定2件を `resource.operation` の DEBUG として確認した。正常な認証済みの取得8件を並行実行したケースでも、既定設定で取得のたびに新しい INFO は出なかった。 |

Authority の ERROR は毎回 [4種類の TLS 拒否試験](../../web/tests/e2e/harness.ts#L458) に対応した。Content の ERROR は接続拒否33件、上流要求の失敗33件（`auth.me` 28件、`auth.options` 2件、`search.snapshot` 3件）、HTTP 5xx が33件。[並行起動時の確認](../../web/tests/e2e/harness.ts#L434) と [Authority 停止中の試験](../../web/tests/e2e/auth-unavailable.spec.ts#L5) を含む。WARN は不完全な検索結果4件、MCP の RPC 失敗16件、本文転送の中断8件だった。

別の実行で同じ56件を再検査した。[仕様書の機械照合](../research/server-logging/spec/fixtures.md#機械照合) は正常例15行、固有イベント10件、要約5件、拒否例42件で期待値と一致した。さらに、この検査の `check` と `check_group` を実際に生成した696ファイルに適用した。全10,371行（原本10,049件、抜粋322件）は JSON Schema と Rust の両方を通った。明示した参照526件はすべて原本と対応し、標準出力・標準エラーは空だった。接続や再試行の件数は試験ごとに変わるため、同じ試験で生成した原本と抜粋を組にして照合した。

Fjall と PostgreSQL で、未ログインのセッション照会100回を既定と TRACE でそれぞれ再測定した。4組とも要求ごとに異なる照会番号が返り、両役割で各100件の `http.response` に 401 が残った。この要求に対する Content の監査行は全組0件。既定の INFO は両役割とも HTTP 応答だけで、TRACE 設定ではさらに Authority の `resource.operation` と Content の `upstream.request` が各100件ずつ DEBUG に残った。

上記56件の `access.check` は Authority で2,392件、Content で284件。`external.authorize` は順に1,184件と28件だった。これらの3,888件について、各サーバーの組ごとに `trace_id`、`span_id`、役割、操作、段階の5項目がすべて同じ行を数えた。修正前の同じ試験では、両 DB で1組ずつ Content の認証成功とツールの拒否が重なった。今回の集計では0組だった。1回の公開要求から複数の内部要求が生じるため、同一 trace の行数を利用者が行った操作の件数とみなさない。

MCP の変更後に両 DB 各3回で、Content の同じ要求・スパンに属する `verify / success` と `dispatch / denied` の2件を読み取り、イベント ID が異なることを確認した。試験用の閲覧先に仮名・鍵世代のない2件だけを渡し、署名版 TUI を疑似端末で起動した。6回とも `t` で経過を開き、一覧に戻って両方の詳細で工程と結果を確認し、終了後の端末状態が起動前と一致した。

### ブラウザー試験の時間切れと再確認

- `45f4672` の全体試験では、PostgreSQL で [文書の移動](../../web/tests/e2e/tree-move.spec.ts#L415) が240秒で時間切れになった。他の898件は成功、9件は条件付きでスキップした。この試験を単独で6回繰り返してすべて成功した。
- `6b9acfb` の追加試験では、Fjall で [登録メールの画面](../../web/tests/e2e/recovery-resume.spec.ts#L19) と再試行時の [復旧コードの表示](../../web/tests/e2e/recovery-resume.spec.ts#L29) を待つ検査が各1回、既定の5秒を超えた。ビルドと試験の並行中にホストの I/O 待ちも増えていたが、因果関係は確定していない。
- 待ち時間の設定は変更せず、この2件を両 DB で各4回ずつ実行した。一時データをメモリー上に置いた試験で16件、I/O 待ちが落ち着いてから通常のディスクで再確認した試験でも16件が成功した。後者では192ファイルの1,629行を照合し、参照89件の未解決は0件だった。`6b9acfb` の全体試験でも899件成功、9件スキップ、失敗0件だった。
- `3187cc2` の全体試験は898件成功、9件スキップ、1件が時間切れだった。Fjall 設定の [文書ツリーと下書き](../../web/tests/e2e/reader-actions.spec.ts#L281) が [文書タブのクリック](../../web/tests/e2e/reader-actions.spec.ts#L71) を待って240秒に達した。これは Reader を Vite で単独起動し、[API 応答を試験側が返す](../../web/tests/e2e/reader-actions.spec.ts#L30) ケース。`c27c6e1` で待ち時間を変えずに単独で両プロジェクト各6回、計12回成功した。全体実行時に起きた原因は未確定。
- `c27c6e1` の全体試験では、文書移動、登録手続きの再開、文書ツリーと下書きの3件とも、Fjall と PostgreSQL の両方で成功した。

### 旧版で作成したアカウントと切り戻し

片側ずつの更新試験とは別に、Fjall と PostgreSQL のそれぞれで、旧版での登録から停止中の切り戻し、再開、世代をまたぐ照会まで実行した。これは手動で組み合わせた結合試験で、通常の `cargo test` には含まれない。以下は合成データ専用の再確認手順。

1. [試験サーバーの準備](../../web/tests/e2e/harness.ts) を使い、`2391814` の署名済み配備で利用者を1人登録して本人情報を確認する。サービスを停止し、同じ設定と DB で両サーバーと閲覧ツールを更新する。更新前後で各版のインストーラによる検証を通す。
2. 同じブラウザーセッションで本人情報の一致とプロフィール変更の成功を確認する。Content、Authority の順に停止し、正常終了と標準出力・標準エラーの無出力を確認する。設定と永続領域の構成・権限・ファイルの実体を記録し、ローカル DB 以外のファイルは内容も比較する。
3. 停止したまま以前の `usr` を元の位置に戻し、旧版の `verify` を実行する。更新後の DB に旧版を接続して書き込ませない。設定・永続領域の照合結果に変化がないことを確認する。新版の `usr` を再度配置し、`verify --with-logs` と同じ照合を行う。
4. 新版の再開後にもう一度プロフィールを変更する。前後2件の操作は両役割で同じ要求ごとに対応し、異なる要求には異なる ID が付いた。Authority の2件は成功で仮名が同じ、Content は2件とも結果不明で仮名なし。事前に指定した外部 ID と平文の利用者情報は6本ずつのログのどこにも現れなかった。
5. [別 UID の試験](../../web/tests/logging.permissions.sh) と同じ権限構成で、停止中に `audit-keys` で手動交代する。再開して3回目の変更を行い、世代と仮名の両方が変わることを確認する。再び停止し、別の承認で3件の期間と `account.profile` だけを指定し、`audit-lookup` を実行する。両 DB で時刻・操作・成否・コードだけを含む3件が期待値とバイト単位で一致した。結果は実行 UID 所有の0600で、閲覧 UID は読めなかった。

管理 CLI は外部接続のない使い捨てコンテナから実行した。PostgreSQL の管理処理には試験クラスタの Unix ソケットを接続した。実際の切り戻しでは、複数のマウントを含むシステム領域を丸ごと置き換えない。[運用手順](logging.md#deploy) に従い、署名・設定・実行物だけを配備方式に合わせて扱う。旧版での書き込み再開や DB の時点復元を検証した結果ではない。

### 実装と試験を対応させる箇所

- [Authority の出力初期化](../../crates/authority/src/main.rs#L204) と [監査の開始](../../crates/authority/src/server.rs#L213)、[Content の出力初期化](../../crates/content/src/server.rs#L58) を起点に、[相関情報](../../crates/logging/src/context.rs#L67) と [出力型](../../crates/logging/src/record.rs#L62) までたどれる。[両役割の実ファイル試験](../../crates/log-checks/tests/e2e.rs#L147) と [ブラウザー試験](../../web/tests/e2e/logging.spec.ts#L129) で書込結果を、[Reader の検索](../../crates/log-reader/src/reader.rs#L491) と [端末試験](../../crates/logs/tests/pty.rs) で閲覧結果を検査した。
- [出力検査](../../crates/xtask/src/check_log_output.rs#L28) の[許可条件](../../crates/xtask/src/check_log_output/approval.rs#L21)は、パス・モジュール・関数シグネチャ・構文上の式の組み合わせで決まる。検査器の一時コピーで許可に一致した組のダイジェストだけを数え、[許可表](../../crates/xtask/src/check_log_output/approved.tsv) と突き合わせた。71用途、136ファイル、769組のうち試験用入出力 `fixture-io` は399組。計804回の一致で769組がすべて使われた。同じ関数内の同一式は複数回一致し得る。件数には試験データや業務上のファイル操作も含み、ログの行数や出力先の数を表すものではない。
- `graphify update .` 後は18,088ノード、48,738辺、586コミュニティ。辺の内訳は `EXTRACTED` が46,543、`INFERRED` が2,195、参照先のない辺は0。調査時の版に対して追加・変更した Rust ファイル405本はすべてグラフ内にファイルの記録があった。推定の関連を実行時の到達や網羅性の根拠には使わない。

## ローリング追加時の検証

対象は `87e9068a3fed6c57a4743bc34ec5ef52f3bcfa23`。[切替間隔と保持数の設定](logging.md#rolling) を両役割で検証した。上の統合時の数値とは別の試験である。

| 確認項目 | 結果 |
| --- | --- |
| [設定](../../crates/config/src/tests.rs) と [対話編集](../../crates/installer/src/settings/draft/tests.rs) | 旧設定、片方の項目だけの指定、両役割の独立した変更を確認した。ゼロ秒、負の保持数、範囲外の整数、配列や未知の項目を拒否した。 |
| [原本の切替と削除](../../crates/logging/src/writer/storage/tests/rolling.rs) | UTC の境界、サイズ超過、出力のない時間帯、停止時の最終診断、再起動時の保持数変更を検査した。削除中の中断、同名ファイルとの衝突、時計の逆行、照会中の保留も再現した。監査原本を保護したまま、古いエラー抜粋だけを削除できた。 |
| [閲覧用の複写](../../crates/logging/src/writer/transfer/source/tests.rs) | 公開直前の切替と、改名から次の管理情報の保存までの間を再現した。古い複写を公開せずに再照合した。3回とも切り替わって照合できない場合は公開を中止した。 |
| [追記との競合](../../crates/logging/src/writer/transfer/source/rows.rs) | 追記中のファイルが伸びる場合と、長さに先立って変更時刻が進む場合を検査した。読み取り開始時の終端まで照合し、同じ長さのまま内容を変更した場合は公開を拒否した。閉鎖済みの同名ファイルは変更時刻だけが変わった場合も拒否した。 |

初回の並行試験で切替中に閲覧が停止し、切替を再照合するように変更した後にも追記中の停止を1回観測した。両方の修正を含む上記の版で、次の確認を行った。

- Linux の署名検証済みの一時配備で、切替間隔と保持数を Authority は1秒・2本、Content は2秒・3本に設定した。両サーバーと各役割の `view-logs` を同時に起動し、通常の24組と要求間隔を短くした24組で、計6,107回の未認証の HTTPS 要求を送った。全48組で、両役割のアプリケーションログの現行ファイルと保持分を合わせた内容が閲覧用の複写とバイト単位で一致した。
- 各役割の保持数を1本に減らして再起動すると、切替済みの最新の1本だけが残った。別の一時配備では、既存の上限超過分4,096本を起動時に削除できた。
- 切替と閲覧の回帰試験18件を各30回、無通信時の切替と閲覧先からの削除を確認する結合試験を50回実行し、すべて成功した。
- Rust のワークスペース試験は通常構成と全機能構成でそれぞれ1,369件成功、失敗0件、対象外25件。対象外のうち PostgreSQL 18 を使う16件と大量の履歴を扱う4件は別途成功した。途中の版で一度失敗したインストーラの `fake_systemctl_observes_only_show_and_selected_units` は単独での再実行と最終版の両構成で成功した。初回の失敗原因は特定できていない。
- `cargo fmt`、`cargo xtask check-log-output`、両構成の Clippy を通した。設定・起動・ログの関連4クレートでは Windows GNU と macOS 向けの `cargo check` も通した。実行試験は Linux で行った。

Linux で切替と閲覧の回帰試験を再実行するには、リポジトリのルートで次のコマンドを使う。

```sh
cargo test --locked -p sousarc-logging --all-features --lib writer::storage::tests::rolling
cargo test --locked -p sousarc-logging --all-features --lib writer::transfer::source::tests
cargo test --locked -p sousarc-logging --all-features --test transfer idle_ticks_roll_real_jsonl_and_withdraw_the_old_generation
```

<a id="release-check"></a>
## master 取り込み前の再検証

[分担記録](logging-assignment.md#ローリング追加後の統合検証) の7件を受け、`0f2f147` から修正した。ソースの統合版は `f97f6fe035b8d6ce3bd2ffbc54d59e6814174b77`。Graphify の更新後、同じソースの `3f9a8dd2f5517fe14f358a58dbcc611770e7c42a` から Linux 用に一時配備を作り、`cargo xtask verify --with-logs` で署名、構成と権限を確認した。

### 記録箇所と出力量

[JSONL のイベント21種類](../../crates/log-schema/src/labels.rs#L220) すべてでサーバーまたは共通処理に記録箇所を確認した。これはイベントの種類を基準にした照合で、分岐網羅率を示す値ではない。[HTTP 応答](../../crates/transport/src/observation.rs#L81) は成功を DEBUG、通常の 4xx を INFO、429 を WARN、5xx を ERROR とする。正常な本文処理の詳細と [TLS の途中経過](../../crates/transport/src/accept.rs#L146) は TRACE で調べられる。記録内容の具体例は次のとおり。

| 対象 | 修正と検査 |
| --- | --- |
| Authority の認証 | [保護経路](../../crates/authority/src/main.rs#L315) の拒否には `access.check` を1件残す。公開セッション確認の未ログインは HTTP 401 を残し、認証の詳細は DEBUG とした。[旧 MCP](../../crates/authority/src/mcp/tests.rs#L353) は資格確認を1回にまとめ、ローカルの障害と上流の障害、資格確認と Book の閲覧判定を区別した。 |
| Authority の管理操作 | [正本の再読込](../../crates/authority/src/admin/local/tests.rs#L324) の障害は ERROR、承認拒否は WARN。公開失敗、鍵承認の再使用、結果の上書き拒否を検査した。障害の抜粋には原本と同じイベント ID を使い、本人の仮名を載せない。 |
| Content の権限と上限 | 画像ツールは入口での認証成功と実行権限の拒否を別の段階で記録する。[文書展開](../../crates/content/src/external/tests/resolution/budget.rs#L92) の上限による部分応答は HTTP 200 でも要求ごとに WARN 1件。[MCP の整形上限](../../crates/content/src/mcp/tests/resources.rs#L381) は `body / LIMIT_EXCEEDED` を1件残し、閲覧期限を延長しない。 |
| Content の中継 | [検索版の変更・再利用](../../crates/content/src/logging_tests.rs#L793) は DEBUG。復号失敗や読取失敗は WARN とした。[不正な画像応答](../../crates/content/src/external/images/tests.rs) は同じ原因を二重に記録せず、公開側の 502 と原因を対応付けた。 |

### 設定と保持

- [設定の読込試験](../../crates/config/src/tests.rs#L35) では既定値、部分指定、役割ごとの変更と不正値を確認した。設定編集とサーバーの双方で `logging`、`logging.rolling`、`logging.authority` に名前付きの表を要求する。先頭に `logging = ["TRACE"]` を置いた場合の誤受理を修正した。
- [ブラウザー試験](../../web/tests/e2e/logging.spec.ts#L118) は既定、全分類 TRACE、[分類別の混在](../../web/tests/e2e/harness.ts#L338) を検査する。混在時のアプリケーション・DB・接続は Authority が DEBUG・INFO・TRACE、Content が TRACE・WARN・DEBUG。出るべき行と抑制される行、監査、相関、エラー抜粋、合成の機密値とファイル権限を両役割の計12ファイルで照合する。通常の成功したセッション確認で、要求ごとに INFO の操作行を増やさない。
- [監査の保持](../../crates/logging/src/audit/tests.rs#L1922) は365日から210日に短縮し、220日後に旧記録だけの照会、新期間だけの照会、両期間をまたぐ照会を分けて試験した。延長後に期限切れを復活させず、[配送待ちの旧記録](../../crates/logging/src/writer/storage/tests/rolling.rs#L393) の期限は再起動後も維持する。独立レビューで指摘された [発行元の設定不一致](../../crates/logging/src/audit/tests.rs#L2043) と [旧予約の破損](../../crates/logging/src/audit/tests.rs#L2112) は修正前に2件とも失敗した。修正後は未同期の発行元の権限付与と配送を止め、破損の可能性がある期間は「不完全」と判定した。
- 署名済みの両サーバーで Authority を1秒・2本、Content を2秒・3本とし、未ログインの HTTPS 要求を Fjall で65回、PostgreSQL で56回送った。初回の固定秒数での判定は失敗した。時系列で確認すると、切替の途中で新旧のファイルが一時的に並び、同期が遅れる場合もあった。再試験では両役割の `application.log` の切替済みファイルが指定数に達した後、当初の世代がすべて消えたことを確認した。安定した一覧で指定数、各行の JSON、役割とモード 0600 を照合し、保持数を1に下げて再起動した後は両役割とも切替済み1本だった。[監査原本の保護と削除中断の試験](../../crates/logging/src/writer/storage/tests/rolling.rs#L245) も通過した。

### 統合試験

- Rust のワークスペースは通常と全機能で各1,379件成功、失敗0件、既定の除外25件。全機能では `RUST_LOG=trace`、`RUST_BACKTRACE=full`、`RUST_LIB_BACKTRACE=1` を併用した。ログ単体の機能指定なしは34件成功。`cargo fmt`、`cargo xtask check-log-output`、通常と全機能の Clippy も通過した。初回の出力検査で検出した比較診断は秘匿用マクロに変更し、テストの書き込みと型付き中継の変更は呼出し単位で許可表と照合した。
- 除外分のうち PostgreSQL 16件、長期履歴と大量照会4件、実辞書2件、ローカルの Moto 1件を別途実行した。辞書の順位・遅延比較1件は変更前のリリースビルドで実行した。以上はすべて成功。残る1件は [配信再開の親試験](../../crates/documents/src/hooks/tests/process.rs#L17) が子プロセスとして起動する。
- Web の型検査、単体839件、FIDO2 の5件が成功した。Windows GNU と macOS のログスキーマ、設定、ログ機構、起動処理は全機能で `cargo check` を通した。macOS 向けの C 依存は Zig で検査した。実行試験は Linux に限る。
- 途中の版で分類別設定のブラウザー試験が1回失敗した。既定の報告には失敗の種類が残らず、同じ設定を各 DB で4回ずつ再実行すると8件とも成功した。統合後、ローリング負荷試験との同時実行では18件中17件成功、1件が [サーバー終了の検査](../../web/tests/e2e/harness.ts#L523) で失敗した。どちらも原因は特定できていない。
- 待ち時間や検査条件を変えず、他の負荷試験と分けて両 DB・3設定・各3回を再実行した。18件すべて成功した。内容を保存せずに子プロセスの終了コードと時間を測り、36プロセスすべて終了コード0、標準出力・標準エラーともに空だった。停止通知からプロセス終了までの最長は Authority 13ミリ秒、Content 145ミリ秒。[Authority](../../crates/authority/src/startup_tests/integration.rs#L384) と [Content](../../crates/content/src/startup_tests.rs#L436) の SIGINT・SIGTERM 試験も各4回成功した。高負荷時の所要時間を保証する値ではない。
- [権限分離試験](../../web/tests/logging.permissions.ts#L76) では一時配備の署名済み TUI を使い、隔離したコンテナで本人照会と読取専用の閲覧を確かめた。

## 計測方法と読み方

### 原本と TUI

- **本人照会**　Linux の隔離した Release 試験で、別の仮名に属する合成行を繰り返し、同じ DB・鍵・ファイルを再度開いた。4,193,929,216バイト分の追加行では常に全項目を2回復号すると30秒で打ち切られた。修正後は同じ9,177,088行の追加で再起動9.3秒、照会25.0秒。容量枠を8 GiB に増やし、8,387,858,432バイト、18,354,176行を追加した場合はそれぞれ19.5秒と52.7秒。どちらも対象の2件だけを返した。繰り返しのない20万件超の ID と過大な開示候補には別の [統合用試験](../../crates/logging/src/audit/tests.rs) を使った。読み取り速度と照合候補数の影響があるため、想定する実機と保存量で確認する。
- **閲覧用の受け渡し**　`bc5692e` で2種類の原本に許可期間外の繰り返し行を計6,439,235,726バイト、14,155,163行追加した。許可した1件の提供まで47.872秒で、追記の反映まで12.117秒。古い行と衝突する ID の追加分を除外し、再走査中に許可の版を変更すると1ミリ秒未満で旧版の提供を終了した。ローカル試験の一例であり、失効時の応答時間を保証する値ではない。
- **閲覧**　Linux の疑似端末（120桁×20行）で `c27c6e1` の署名済み Release の `sousarc-logs` を5回起動した。許可済みのファイルに同一イベントの199,995行（95,797,605バイト）と他の3行を格納した。中央値は「読込中」まで1.33ミリ秒、199,998行・2件の初回表示まで1.403秒。TLS の診断コードでの再検索は1.403秒で、2行・1件を表示した。別の5回では中断の通知まで50.4ミリ秒、再開から全行表示まで1.353秒。最大常駐量は2試験を通じて11,436 KiB 以下。重複の多い入力での走査費用を測った値で、異なる ID の件数による表示上限は別に確認した。
- **書込待ち**　`c63a679` の隔離した Release 試験で受付時と取り出し時を単調時計で計測した。運用と監査の直接観測を交互に各100件投入し、スナップショットで排出を確認する操作を各50回、3セット実行した。キュー待ちの p99 は運用409〜773 µs、監査68〜409 µs。満杯、監査の受付待ち超過、欠落、書込失敗はなかった。DB の予約と同期確認を含む利用者の待ち時間は次の実サーバー測定で確認する。

<a id="capacity-example"></a>
### 業務処理

旧版と変更版の Release を交互に起動した。Chromium で認証後、50回の予備実行を経て認証済みの本人情報取得9回とプロフィール変更1回の順で1,000要求を直列に送った。各 DB、各版を5回ずつ実行した。応答本文を読み終えるまでの時間は種類別に4,500件、500件を合わせて近順位法で求めた。CPU は両サーバーのプロセス時間の差、メモリーは各プロセスの `VmHWM`、容量は両役割の JSONL の実増分を使用した。これらは試行ごとの中央値。1日量は同じ比率で毎秒10要求を24時間続ける場合の試算で、実際の使用量は操作比率、障害、出力段階に依存する。

ビルドと他の結合試験を止めて測定した。旧版 `2391814` と変更版 `c27c6e1` で合計20回、20,000要求すべて成功した。時間の単位はミリ秒。応答時間の3値は p50 / p95 / p99 の順。

| DB | 版 | 本人情報取得 | プロフィール変更 | 1,000要求の経過時間 |
| --- | --- | --- | --- | ---: |
| Fjall | 旧版 | 0.5 / 0.7 / 0.8 | 1.5 / 1.7 / 2.7 | 645 |
| Fjall | 変更版 | 0.6 / 0.8 / 0.9 | 1.7 / 2.0 / 3.8 | 769 |
| PostgreSQL | 旧版 | 0.6 / 0.8 / 1.0 | 0.9 / 1.1 / 1.3 | 670 |
| PostgreSQL | 変更版 | 0.8 / 1.0 / 1.1 | 1.4 / 1.7 / 1.9 | 847 |

| DB | 役割 | CPU ミリ秒 旧→新 | 最大常駐 KiB 旧→新 | 変更版の増分 バイト | 運用 MiB/日 | 監査 MiB/日 |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Fjall | Authority | 70→150 | 90,832→94,488 | 92,100 | 35.02 | 40.87 |
| Fjall | Content | 60→90 | 15,724→17,784 | 36,800 | 0 | 30.32 |
| PostgreSQL | Authority | 100→250 | 91,388→94,688 | 92,600 | 35.43 | 40.87 |
| PostgreSQL | Content | 70→90 | 15,784→17,752 | 36,800 | 0 | 30.32 |

1,000要求の所要時間は Fjall で19.2%、PostgreSQL で26.4%増えた。プロフィール変更の最大応答時間は Fjall が4.3→27.1ミリ秒、PostgreSQL が1.4→2.5ミリ秒だった。単一クライアントによる直列測定なので、同時利用時の処理能力はこの値から算出できない。

変更版の各回で、100回の変更に対し両役割で `account.operation` が各100件、Authority で `db.operation` が100件。プロフィール変更の重複・欠落、WARN と ERROR は各0件。既定の段階では通常の取得900回に新しい INFO は出なかった。監査の増分は Authority 49,600バイト、Content 36,800バイト。Authority で同じ割合を210日維持する場合は `49,600 × 864 × 210` バイトで約8.38 GiBになり、[容量設定](logging.md#保存容量を見積もる) に余裕が必要。CPU 時間には、最後の応答後に書き込みを待つ間の処理も含めた。更新の追加コストは DB ごとに異なる。

並行ビルドや他の結合試験が動作中に行った予備測定では、Fjall の変更処理の p99 が旧版8.9ミリ秒、変更版 `c63a679` で164.3ミリ秒となり、DB の遅延警告も観測した。最長は約2.83秒だった。単独の測定値だけで混雑時の遅延を判断しない。

## 再検証の入口

リポジトリのルートで実行する。`check-log-output` は Git の追跡ファイルとローカルで追加された Rust ファイルを照合する。読取りや解析に失敗した場合も失敗とする。通常のワークスペース試験でもこの検査を実行する。隔離した作業コピーで未登録の Rust ソースに `eprintln!` を追加し、その時だけ検査が失敗することと、合成値が試験診断に含まれないことを確認した。失敗時は機密を保護するため、入力や捕捉内容を丸ごと印字しない。

```sh
cargo fmt --all -- --check
cargo xtask check-log-output
cargo test --locked -p sousarc-log-checks
cargo test --locked --workspace
RUST_LOG=trace RUST_BACKTRACE=full RUST_LIB_BACKTRACE=1 \
  cargo test --locked --workspace --all-features
cargo clippy --locked --workspace --all-features --all-targets --no-deps -- -D warnings
cargo test --locked -p sousarc-logging --features authority-audit --lib \
  large_local_lookup -- --ignored --test-threads=1
cargo test --locked -p sousarc-logging --features log-view --test transfer \
  -- --ignored --test-threads=1
```

- 大容量試験には一時ディレクトリの空きと高速なストレージを確保する。原本の生成も含む。PostgreSQL と S3 を使う保留試験の一覧は `cargo test --locked --workspace -- --ignored --list` で確認し、専用の空 DB とローカルの試験用エンドポイントを用意して対象を1件ずつ `--ignored --exact` で実行する。子プロセス専用のテストは親から呼び出す。実行環境の変数を表示しない。
- Web は [起動と検証](run.md) の手順を参照。`npm --prefix web run typecheck:test`、`npm --prefix web test`、`npm --prefix web run fido2:test`、`cargo xtask test-wasm` と両 DB の `test:e2e` を組み合わせる。別 UID での試験は署名済みの一時配備を `SOUSARC_ROOT_DIR` に、その配備の閲覧ツールを `SOUSARC_TEST_LOG_TUI` に指定し、`npm --prefix web run test:log-permissions` を実行する。Docker を使用する。
- ブラウザーでログの分類・相関・秘匿を再確認する場合は、試験専用の配備と DB を使い、`SOUSARC_ROOT_DIR` に署名済みの一時配備、`SOUSARC_TEST_DATABASE_URL` に試験用 PostgreSQL の接続先を設定する。次のコマンドで、Fjall と PostgreSQL で既定・全分類 TRACE・分類別の混在の3設定を3回ずつ、計18件確認できる。

```sh
npm --silent --prefix web run test:e2e -- logging.spec.ts --workers=1 --repeat-each=3
```

- インストーラの検証は [配備手順](installer.md) と [更新・切り戻し](logging.md#deploy) を参照。`verify --with-logs` は対応版、署名、ファイルの欠損や権限を検査する。原本の完全性と照会範囲については、別途監査の再送、権限と保持期限を検査する。

## 再現上の制限と出荷前の確認

- サーバー書込と鍵保管の Windows・macOS 版はクロスコンパイルで確認した。Windows の NTFS、ACL・所有者と再解析ポイント、macOS のアクセス制御、両環境での排他・切替・再起動は実機で検証する必要がある。macOS はコンパイル検査まで。Linux 向けの閲覧用受け渡し・ローカル管理と TUI を他の OS で利用できるとは判定していない。
- 実際の複数配送先をまたぐ照会、障害復旧時の別ファイルシステムへの原本復元、バックアップの破棄、既存 journal の処理は運用先ごとに確認する。Linux のローカル照会は単一配送先専用。対応表の区間、承認・保持、原本、未配送の整合が取れない場合は開示しない。
- 外部に公開する CIMD トンネル、実際の SMTP や S3 サービス、実物の認証器は使用していない。公開・実配備・実ユーザーの本人照会を伴う構成は別途検証する。性能の合格基準は運用先の利用規模、応答時間と保存量から決める。
- Graphify の抽出では、ワークスペースだけを定義するルートの `Cargo.toml` は従来から0ノードになる。`cargo metadata --locked --no-deps --format-version 1` で28パッケージを確認した。テスト用の比較マクロはファイルのノードだけなので、[定義](../../crates/test-assertions/src/lib.rs#L6) と [認識条件の試験](../../crates/log-checks/tests/safety.rs#L428) を直接照合した。
