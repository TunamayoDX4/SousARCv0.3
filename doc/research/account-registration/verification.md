# 現行版の実測と実装後の受入試験

[調査の要点](README.md) ・ [設定と配備](policy.md) ・ [招待の管理](invitations.md) ・ [一般登録](registration.md)

<a id="baseline"></a>
## 現行版で確認したこと

調査基準は `f43a685e87e37496fd4930ce659de4f3cf8f8848` です。実装の追加はありません。以下は**新しい設定を解釈しない現行版**での結果です。

### 設定の検査だけでは登録停止を判定できない

[ひな型](../../../examples/local.toml#L34-L43)のコピーに対して、基準版の `sousarc-installer check config <一時ファイル> --role authority` を実行しました。全ケースで検査前後の入力ファイルは同一でした。

| 試験用の入力 | 終了値 | 結果 |
| --- | --- | --- |
| 元のひな型 | 0 | 正常 |
| `[auth.registration]` で `mode = "closed"`、`invitation_ttl_days = 7` | 0 | 正常扱い |
| 同じ節で `mode = "mistyped"`、寿命 0 | 0 | 正常扱い |
| 節名を `[auth.registraton]` と誤記 | 0 | 正常扱い |
| メール配送を有効にして有効なテスト用 SMTP 設定と `closed` を指定 | 0 | 正常扱い |
| 比較用に既存の `[auth.api_verifier]` に未知項目を追加 | 1 | 設定を拒否 |

[設定検査の入口](../../../crates/installer/src/checks.rs#L212-L232)は[サーバーと共通の設定型](../../../crates/config/src/server.rs#L510-L526)を使います。現行の [AuthConfigInput](../../../crates/config/src/auth.rs#L31-L97) は `registration` を認識せず、SMTP 関連の余剰項目として受け取れます。旧版で検査が通っても有効化の証拠にはなりません。

### 実働する Authority による登録試験

基準版の一時コピーで `cargo xtask dev-build authority --dest <一時ルート>` を実行し、署名付きの Authority をローカルの空きポートで起動しました。Fjall、開発用の相互 TLS、同一 Origin と CSRF ヘッダー、既存の[鍵ファイル生成](../../../web/src/auth/keyFile.ts#L44-L70)と[署名処理](../../../web/src/auth/keyFile.ts#L113-L119)を使い、ケースごとに別の試験用 ID と鍵を作成しました。メールは[ループバック専用の受信箱](../../../scripts/test-smtp.py#L98-L118)で受けています。

| 開始時の設定案 | 配送 | 途中の操作 | コードなしの結果 |
| --- | --- | --- | --- |
| 節なし、`invite_only`、`closed` の各 1 件 | なし | なし | 3 件とも登録成功 |
| 節なし | なし | 認証器の登録開始後に `closed` を追記し、同じ DB で再起動 | 以前のチャレンジで登録成功 |
| 節なし、`invite_only`、`closed` の各 1 件 | あり | なし | 各 1 通を受信し、3 件とも登録成功 |
| `invite_only` | あり | メール受信後、確認前に `closed` へ書き換え、同じ DB で再起動 | 以前の確認値で登録成功 |

全 8 件で `register/start` が 202、配送時の `register/email` が 200、`credentials/start` が 200、`credentials/finish` が **201** でした。復旧コード 8 個の返却と `/me` の 200、登録した ID の一致まで確認しました。配送なしの 3 設定では `/options` にモードはなく、`invitation_code` を試しに含めた登録開始は一律 400 `invalid_request` でした。[既存の入力型](../../../crates/auth/src/router.rs#L244-L251)は未知項目を拒否します。

ここから分かるのは、旧版が残ると制限を保証できないことと、開始処理だけの変更では再起動をまたぐ手続きが残ることです。案内表示や HTTP の疎通確認に加え、実際の登録拒否を確認する必要があります。

### 既存テストの実行結果

基準版の一時コピーで対象を絞り、**122 件成功、失敗 0 件**でした。PostgreSQL は一時的に初期化した専用の空 DB をローカルの Unix ソケットで使いました。

| 対象 | 成功 | 実行範囲 |
| --- | ---: | --- |
| 認証 | 23 | [メール配送失敗](../../../crates/auth/src/tests.rs#L691-L724)、[旧手続き](../../../crates/auth/src/tests.rs#L1398-L1444)、[ID・鍵の競合](../../../crates/auth/src/tests.rs#L2048-L2132)、[登録監査](../../../crates/auth/src/tests.rs#L2361-L2392)等 |
| 設定 | 17 | [既定値・不正な設定と診断](../../../crates/config/src/tests.rs#L663-L717)等 |
| Fjall | 13 | [一括更新・期限・再起動](../../../crates/fjall/src/tests.rs#L57-L98)等 |
| PostgreSQL | 3 | [保存契約、書込待ち、競合、ロールバック](../../../crates/postgres/tests/postgres.rs#L41-L87)等 |
| インストーラ | 44 | ひな型生成、エディタの下書き、[更新時の設定保持・検査](../../../crates/installer/src/settings/operations.rs#L275-L365)等 |
| Web 認証 | 22 | [公開設定、遅延応答、登録開始、確認再開](../../../web/tests/auth-unit.test.ts#L17-L219)等 |

同じ範囲を再確認する場合は以下を使います。PostgreSQL の試験は DB の格納形式と制約を変更するため、[試験専用の空 DB の指定](../../implement/run.md#L361-L365)が必要です。

```sh
cargo test --offline --locked -p sousarc-auth -p sousarc-config -p sousarc-fjall --lib -- --test-threads=3 --skip oauth:: --skip external_tests::
cargo test --offline --locked -p sousarc-installer --lib -- settings::operations::tests:: config::tests:: settings::draft::tests:: --test-threads=3
cargo test --offline --locked -p sousarc-postgres --test postgres -- --include-ignored --test-threads=1
node --test web/tests/auth-unit.test.ts
```

<a id="acceptance"></a>
## 実装後に確認すること

以下は未実施の受入試験です。新機能、実ブラウザー、実機の認証器、ダッシュボード管理者の認証は今回の実測に含みません。

| 観点 | 操作と合格条件 |
| --- | --- |
| 互換性 | 旧ファイルのまま通常・7 日で起動。節ありでモード欠落、誤記、配列、日数 0・負数・範囲外は検査と起動の両方で拒否。設定エディタは無関係な項目を保つ |
| モード | 通常はコードなしで成功し発行不可。招待は有効なコードのみ成功し、抑止は発行・登録とも不可。画面を経由しない要求や配置パス付きの経路でも一致する |
| 有効期限 | 7 日で A を発行し、2 日に変更して B を発行。A は元の期限、B は新しい期限。期限直前とちょうどの時刻、[DB の書込待ち中の期限到達](../../../crates/store/src/lib.rs#L137-L167)を両 DB で確認 |
| モードの往復 | 通常 → 招待 → 通常、招待 → 抑止 → 招待を、開始後・メール確認前・認証器の登録開始後に行う。旧手続きは拒否し、未使用・期限内・未無効化のコードだけ新しい手続きで使える。日数変更だけなら継続可能 |
| 同時完了 | **同じコード、異なる ID・鍵・ブラウザー**で同時に登録。成功 1 件、アカウント・セッション・使用記録・登録成功監査も各 1 件。[認証器 ID と公開鍵の両索引](../../../crates/auth/src/challenges.rs#L103-L115)は成功した側だけに残る。Fjall は同一プロセス内、共有 PostgreSQL は別々の Authority から確認 |
| 個別無効化 | 2 コードの一方だけを通常・招待・抑止の各モードで無効化。もう一方の期限と状態を維持。登録と無効化の競合では先に確定した片方だけが有効 |
| 副作用 | 無効なコードや抑止で確認メール・新規手続き・認証器を発行しない。SMTP 障害、中断、証明失敗、ID・鍵重複、監査予約失敗ではアカウントと招待消費を残さない |
| 管理権限 | 一般セッション、Content、未認証、別 Origin、失効した管理者、使い回した再認証で発行・無効化不可。発行確定前にモードや寿命が変わったら古い条件で発行しない |
| 再開と応答消失 | [再読込・メール応答消失](../../../web/tests/e2e/recovery-resume.spec.ts#L33-L103)、完了応答消失、中継失敗の 502、確定不明の 503、管理側の発行応答消失を再現。別タブのログインを登録成功と誤認せず、無条件で再送・再発行しない。使用済みコードを復活させない |
| 既存利用者 | 3 モードそれぞれでログイン、再認証、鍵追加、復旧と鍵置換、管理者初回登録に招待不要。メール配送の有無、パスキー・外付けキー・鍵ファイルで確認 |
| 秘密の管理 | 入力コードと照合用ダイジェストが一覧、URL、メール、ブラウザー保存領域、[両サーバーのログ](../../../web/tests/e2e/logging.spec.ts#L31-L52)に出ない。平文は発行成功時だけ表示され、DB に残らない |
| 配備 | 旧版混在、設定不一致、ポリシー破損・欠損、旧成果物への自動復元、バックアップ復元で意図せず通常に戻らず、使用済みコードも復活しない |

## 調査の分担と根拠

Orca の Run `run_a6e3e8558d41` で 3 つの子 Worktree を並行使用しました。すべて同じ基準版で完了し、親が報告とソースを照合しました。

| 担当 | Worktree | Task / Dispatch | 照合した成果 |
| --- | --- | --- | --- |
| 認証処理 | `signup-research-flow` | `task_4f2d1a6ce74b` / `ctx_dffcde8a5f22` | 登録の確定点、メール有無、競合、既存認証との区別 |
| 設定・配備 | `signup-research-config` | `task_f08027ead940` / `ctx_a6ff85abca78` | 設定の読込、検査、編集、更新と切り戻し |
| 一般 Web | `signup-research-web` | `task_62ca87b82a66` / `ctx_165221f96b4b` | 入力、公開経路、手続き再開、エラーと試験箇所 |
| 親 | 本調査の作業ツリー | 同 Run の取りまとめ | 管理画面との分担、保存と監査、実働する基準版の比較試験、要件と提案の整理 |

Graphify 0.9.61 の `query` と `explain` で、[登録画面から startRegistration](../../../web/src/auth/Account.tsx#L643-L651) と [credentials_finish から stage_credential](../../../crates/auth/src/challenges.rs#L627-L635) は `EXTRACTED`、[stage_credential から account_key](../../../crates/auth/src/challenges.rs#L753-L758) は `INFERRED` と確認し、各呼出しを実コードで照合しました。招待専用のノードと Web から Rust への直接の経路は得られず、HTTP ルート・保存キーをソースで追跡しました。更新時にルートの [Cargo.toml](../../../Cargo.toml#L1-L9) はノード 0 件と報告されたため、原文と Cargo のメタデータでワークスペース 30 パッケージを確認しました。
