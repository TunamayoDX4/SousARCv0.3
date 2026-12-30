# 調査、実測、設計の検証記録

2026年12月30日。対象コードは `3baee6554166d22441185fd2cb6553bdfbcf121c`。調査したコミットと、検討結果を統合した文書の版を区別する。本番サービス、実利用者、実鍵は使っていない。

## 作業分担の台帳

[orca-parallel-work](../../../../skills/orca-parallel-work/SKILL.md) の Run `run_d3dbcdd938ff`。全員このマシン上の独立した子 Worktree・専用の外部 Codex Worker を使い、指定した完全 SHA からの起動と入力受領を確認した。全行で指定と実効の `agent/model/effort` は `codex/null/null → codex/null/null`。モデルと推論強度は指定を省略し、具体的な実効値は起動結果に記載がない。子 Worktree の欄は固有のディレクトリ名。

### フェーズ1〜6

親は調査範囲、共通の禁止項目、各6本、抜粋の非対称性と識別子、フェーズ4の tracing、フェーズ5の書込側、比較試験を担当した。下表は全員が共通の調査基点から独立して作業した結果。子の成果は親が差分と根拠を確認し、各1ファイルを取り込んだ。成果 SHA は個別調査の版。現行の合意は統合後の [README](README.md) 以下とする。

| 担当・成果 | Task / Dispatch | 子 Worktree | 子の成果 SHA | 受入 |
| --- | --- | --- | --- | --- |
| [サーバー・共通ライブラリの出力](server-output.md) | `task_2d5bd5c4d859` / `ctx_f3de96385b13` | `logspec-outputs` | `dafe9b5992a21c1ce68842645ef09ad8f8dd42ef` | 照合・統合済み |
| [配備・周辺ツール・Web・試験](tool-output.md) | `task_249db54e203b` / `ctx_38638df9523d` | `logspec-edges` | `b47cb31298e85f86f84b17af2699f5b9c46d6303` | 照合・統合済み |
| [計測点・確定条件](sites.md) | `task_2da2786ebd25` / `ctx_da8af1f80d86` | `logspec-sites` | `4f15c8c05e78e4f03b962102a6b6367e8a191bcd` | 照合・統合済み |
| [読込・TUI・配布](reader.md) | `task_9ad28b5c2a60` / `ctx_41220024dba1` | `logspec-reader` | `027fe6a98fee7d22ee8ec6b08f9dc3f2da4b8294` | 照合・統合済み |

### フェーズ7〜9

- 既存の出力を直す担当と、事実を観測する担当を[各ソースの所有者](work.md)へまとめ直した。分類・鍵・予約・配布・閲覧の境界は親が統合。現行の設計案にあった独立のアクセスログを除き、HTTP と公開 TLS はアプリへ。`error.log` は許可した項目を組み立てる。
- 文書・画像にはアカウントと同等の本人照会要件がないため、アプリで仮名なしに統一。委任したアカウントを実行者とみなす案も除外した。未実装の削除・ログイン ID 変更を既存機能として分担しない。
- 業務の確定と中継の成否、プールと実接続の成功、送信側の接続完了と受信側の認証を分離。フィールド、型、[拒否例](fixtures.md)、[実装試験](acceptance.md)を共通化した。各担当の成果受領後の変更は統合版を次のレビューの共通基点とする。

## 現行の調査と再現

- Graphify 0.9.61 で [graph.json](../../../../graphify-out/graph.json) と[報告](../../../../graphify-out/GRAPH_REPORT.md#L9)を確認。14,192ノード・39,505辺。生成時の `3645af5c27c3b918ceece49851a955d298bd130c` から調査基点まで、対象の Rust、Web、試験、マニフェストに差分なし。`graphify query` で候補を絞り、`graphify explain` とソースで照合した。
- [AuthorityFile](../../../../crates/config/src/server.rs#L21) → [validate_common](../../../../crates/config/src/server.rs#L368) は EXTRACTED。[lookup_user](../../../../crates/auth/src/lib.rs#L174) → [account_key の呼出し](../../../../crates/auth/src/lib.rs#L182) は INFERRED で、ソースで確認。[audit_result](../../../../crates/content/src/external.rs#L130) の所属は EXTRACTED。AMBIGUOUS や辺の欠落を確定根拠に使っていない。新設予定の型は該当ノードがなく、シェルの出力継承や起動時の副作用もソースを直接確認した。
- `git ls-files 'crates/*.rs'` で374ファイル。内訳は[サーバー側306ファイル](server-output.md)と[ツール側68ファイル](tool-output.md)。前者の本番出力は標準出力3、標準エラー15、未購読 tracing 12。後者の通常コードは出力マクロ候補38行、書込マクロ候補11行。前者は構文上の箇所、後者は候補行数であり合算しない。外部依存の全分岐・全 OS での実行到達性を立証した件数ではない。
- [CLI 再現試験](acceptance.md#cli)で両サーバーとも `--help` に実行名と設定した環境値、不正引数に実行名と入力値が出た。対象4ケースすべてが修正後の期待値に対して失敗した。試験入力は合成のみ。

### 既存テスト

Rust 1.100.0、隔離した `CARGO_TARGET_DIR` で以下を実行。通常210件合格、3件保留。さらに専用のローカル PostgreSQL 18 を一時起動し保留3件も合格。合計 **213件合格**。業務・保存処理の基準値であり、新規のログ実装を検証した件数には含めない。

```sh
cargo test --locked --offline -j 6 \
  -p sousarc-authority -p sousarc-content -p sousarc-auth \
  -p sousarc-config -p sousarc-postgres -p sousarc-fjall \
  -p sousarc-transport -p sousarc-startup -p sousarc-store
```

外部接続のない一時クラスタを所有者専用ソケットで使用。`SOUSARC_TEST_POSTGRES_URL` を各パッケージ専用の空のテスト DB に設定し、`cargo test --locked --offline -p sousarc-<対象> -- --ignored` を postgres、authority、auth に実施。`postgres_store_contract`、`mcp::tests::postgres_delegation_management_across_issuers`、`oauth::tests::management_tests::postgres_migrated_oauth_family_revocation` に成功し、クラスタは停止した。

## 仕様を選ぶための隔離試験

次は本体の外で使い捨ての小さな Rust プログラムで試した結果。方式比較と判断の根拠として条件を示す。製品の完全なスキーマ、配備権限、回復手順、非同期処理全体を試したものではない。

| 検査 | 操作と実測 | 反映した判断 |
| --- | --- | --- |
| スパンの分離 | [選定版](technology.md)と `RUST_LOG=trace` を使用。Tokio 4スレッド、512並行要求と各1子タスク。1回1,024行と1,024スパン。4つの単体試験を10回実行しすべて成功、標準エラーは空。対象外 target・同名 target のイベント、秘密を持つ Debug が出力されないことを検査 | 送信する型と tracing を分離し、明示的な ID を引き渡す |
| 振り分け・時刻・容量 | 2役割×5分類×5レベル。ERROR 要約は5件と3件、ID は元と同一、仮名と世代なし。UTC ミリ秒24桁、容量1のチャネルで満杯・閉鎖・残った1件の排出を確認 | [契約](contract.md)と[キュー](runtime.md)を分離する |
| 型の拒否 | 専用型1引数の `emit` に `&str` を渡した例を `cargo check --offline --locked` でコンパイルし E0308 を確認 | 型の検査を必須にし、直接出力を別の検査で止める |
| 鍵交代 | `Uuid::as_bytes()` と2種類の合成32バイト鍵で [BLAKE3 の期待値](audit.md)を生成し、再計算と世代間の相違を確認 | 正規化と世代別の検査データを固定する |
| appender の失敗経路 | tracing-appender 0.2.5 の `non_blocking` に、書込成功・2回目の flush だけが合成マーカーを持つエラーを返す `Write` を接続。空のキューで guard を破棄し stderr に合成マーカーが出ることを確認 | 独自の安全な通知と配送完了判定を持つ |
| JSONL と辞書 | [記載の Python](fixtures.md)を jsonschema 4.26.0 で実行。`15 10 5 31`。72コードの一致と、許容される行長の上端も確認 | 実装前から発行側と読取側の契約を同じ例で試せる |
| 出力捕捉器 | [試験部品](acceptance.md)で正常入力と34件の混入・採取漏れ・必要行の欠落を検査。すべて期待どおり | 文字列検査と行・許可型検査の両方を使う |

### ループバックでの TLS 実測

既存の [server_tls と client_tls](../../../../crates/transport/src/tls.rs#L163) を利用し、一時 CA、127.0.0.1 用サーバー証明書、試験クライアント証明書で TLS 1.3 を構成した。専用の axum-server に `map` と `accept_error_handler`、reqwest の `connector_layer` に成功・失敗を数えるラッパーを設置。プロキシを無効化し、HTTP/1.1 で各本文を読み切った。名前不一致用のホストはプログラム内でループバックに解決し、外部に接続しなかった。

| ケース（各10回、表は1回分の増分） | 送信コネクタ成功 / 失敗 | 受入成功 / 失敗 | 受付失敗通知 | HTTP 到達 |
| --- | --- | --- | --- | --- |
| 同じクライアントで順次5要求 | 1 / 0 | 1 / 0 | 0 | 5 |
| 証明書の対象名と違うホストで1要求 | 0 / 1 | 0 / 1 | 1 | 0 |
| クライアント証明書を持たない別クライアントで1要求 | 1 / 0 | 0 / 1 | 1 | 0 |

10回とも同じ結果。最後のケースはクライアント側のコネクタが完了しても HTTP 要求は失敗した。受入拒否を acceptor と失敗通知で二重計上しない。[TLS の計測責任](technology.md)に反映済み。実運用の原因や全プロトコルでの観測順を断定しない。

## この段階で未実施の確認

アプリケーションへの実装・実配備、ログの長期保持・容量試算、実際の権限と失効、クラッシュからの監査配送、配布署名と更新、ブラウザー、journal、TUI の実機試験は[後続の受入条件](acceptance.md)。閲覧者の認可・本人確認、容量と保持の運用判断は[仕様入口](README.md)を参照。
