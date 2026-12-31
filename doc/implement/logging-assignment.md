# ログ機構の実装と独立監査の分担記録

## 直接閲覧への変更

Orca Run `run_7e040d2f6e48`。親が [共通仕様](logging-direct.md) とログ専用の権限検査を確定し、依存関係とロックファイル、出力許可表、システム配備試験、結合後の修正と [再検証](logging-verification.md#direct-check)、コードグラフを担当した。後続の TUI と結合試験は Reader の成果を親に取り込んでから開始した。

8件ともローカルの別 Worktree と専用の Task・Dispatch を使った。起動記録の指定・実効エージェントは Codex、モデルと推論強度はいずれも既定（記録値は `null`）。各基点が成果・受入の祖先であること、成果と受入の差分が一致し、受入が親の履歴にあることを確認した。

### A　Authority の旧閲覧コマンドを削除

- `arc-log-direct-a-6e48` · Task `task_5674cdc450a0` · Dispatch `ctx_a9a66ab84165`
- 基点 `80dab8a0f1632b1bc8ac9179f5ede706ade7c003`
- 成果 `bf713a9a22c453f8faf85cf32e96c39d4baa2632` → 受入 `41cef6c1fdd1753e631d8994d55e1946cc4b11eb`

### B　Content の旧閲覧コマンドを削除

- `arc-log-direct-b-6e48` · Task `task_e969f53f4713` · Dispatch `ctx_d52c72308417`
- 基点 `80dab8a0f1632b1bc8ac9179f5ede706ade7c003`
- 成果 `e7d10c4d889f9bdb6ce200ff49ba94698c0b2737` → 受入 `1c3878753c57234b975efb6d982c85e2e41c8f46`

### C　共通のログ書き込みと保守処理

- `arc-log-direct-c-6e48` · Task `task_629135333619` · Dispatch `ctx_b7c4dce1ae88`
- 基点 `faa0afc391e459b0fd65a159a56513b364ad4040`
- 成果 `db65d195ff05014851b06f82d252b05632b4efb9` → 受入 `bbcdbad8a60396bf0665d72139267560f64edb87`

### D　配備と更新の権限検査

- `arc-log-direct-d-6e48` · Task `task_cfb0012aaedc` · Dispatch `ctx_f42984f4fa7d`
- 基点 `6e4513defc20220bf9a105d48776af69b5da0e37`
- 成果 `bbea5d3024af43e4f1d8a1b8ded6dd76cbca1746` → 受入 `0351ab88bc3018de07881305d8f3bfd82970afa9`

### E　原本の読み取りと走査範囲

- `arc-log-direct-e-6e48` · Task `task_0f91acff17a8` · Dispatch `ctx_aa252b093180`
- 基点 `faa0afc391e459b0fd65a159a56513b364ad4040`
- 成果 `82de2d520fa4bce6bc5a0c90309014a00dfef296` → 受入 `6292c9e3333d75d171fa0fa4225d945673d36760`

### F　TUI と疑似端末試験

- `arc-log-direct-f-6e48` · Task `task_c2ee99e43270` · Dispatch `ctx_ff3cf5faee5e`
- 基点 `97de1bec76d5614c5ac623fb0f1ee7a2079e1d74`
- 成果 `b67088a1bc2cda508963d4bf777f99c4bed8fc26` → 受入 `066b90d6b41e2b50dd42e3193524eb485bceb087`

### G　Writer との結合と別 UID 試験

- `arc-log-direct-g-6e48` · Task `task_25590b78fdf7` · Dispatch `ctx_2ec5767e584b`
- 基点 `97de1bec76d5614c5ac623fb0f1ee7a2079e1d74`
- 成果 `673af086a9c0e37cd717840d2992a138df985ba1` → 受入 `74e2c02fb5ac259e27400f722a371e7c63099186`

### H　運用文書と移行手順

- `arc-log-direct-h-6e48` · Task `task_5ac89bb68e01` · Dispatch `ctx_3e1d0522e8a0`
- 基点 `80dab8a0f1632b1bc8ac9179f5ede706ade7c003`
- 成果 `8a2682d493948eaa7cc8e756bbcd78c85a61a61b` → 受入 `6732e5180e0fa5f3dfb6c3cf72efb60182ea9fbc`

## 変更前の実装と監査

実装の Orca Run は `run_6e7030615e3e`。仕様は `23918149557b229ae0aa2b879bd8af96aab9e591` の [担当別指示](../research/server-logging/spec/work.md)、実装判断は [受け渡し](../research/server-logging/spec/integration.md)、判定根拠は [試験記録](logging-verification.md) にまとめた。各担当はローカルの独立した子作業場所で作業した。モデルと推論強度は全件で指定値・実効値ともプロジェクト既定（agent は codex、model と effort は null）。起動記録に具体的なモデル名はない。

親が K00 の型・公開 API・依存とロックファイルを先に確定し、K15 の実サーバー結合、回帰修正、共有許可表の検査、配備試験、資料とグラフの更新を担当した。子の成果と受入版はそれぞれレビュー対象のコミットと、親の履歴に取り込んだコミットを表す。受入後に見つけた修正や追加試験は [検証記録](logging-verification.md) を参照。

K00 の受け渡し版は `55a453eb34ecc60cfeea66d66f23783ccc88ba35`。Authority と Content は [配置と安全な診断](../../crates/authority/LOGGING.md) および [公開要求と中継](../../crates/content/LOGGING.md) の境界で分けた。画面と読み取り権限、サーバーの原本と配布物は独立に検証した。

親は全27件の Task と Dispatch の重複がないことを照合した。実装24件については、各基点が子の成果と親の受入コミットの双方の祖先となり、各受入コミットが統合版 `c27c6e123d4161c06889d885a40bc8a0578552c3` の祖先になっていることを確認した。残り3件は読み取り専用の独立監査。最後に親がブラウザー試験のログを横断して認証照会の誤分類を修正し、[統合後の確認](logging-verification.md#統合後の確認) を行った。

## [K01 設定・起動診断の保護・TLS 観測の共通化](../research/server-logging/spec/work.md#k01)

- `logimpl-startup` · Task `task_8430d22188a2` · Dispatch `ctx_901a548efceb`
- 基点 `55a453eb34ecc60cfeea66d66f23783ccc88ba35`
- 成果 `e0201eb89c055a8f3a48283ec6b4ab862bf1cb6e` → 受入 `f507b343dd4d2a2cc36a282024b60b0c5aff2781`

## [K02 JSONL の書込み・切替・同期・保守中継](../research/server-logging/spec/work.md#k02)

- `logimpl-writer` · Task `task_ba9ad603ccfa` · Dispatch `ctx_c45abb8a14c0`
- 基点 `55a453eb34ecc60cfeea66d66f23783ccc88ba35`
- 成果 `0698ce7edec142144a61aa6f88ac762f08ab5da5` → 受入 `6375479f6676799c56c7be8039865b1f85c74aed`

## [K03 鍵と本人照会、業務更新と同時に確定する監査予約](../research/server-logging/spec/work.md#k03)

- `logimpl-audit` · Task `task_43bb3ab654f7` · Dispatch `ctx_5dd2b9e8e8ee`
- 基点 `55a453eb34ecc60cfeea66d66f23783ccc88ba35`
- 成果 `c6e98f058ec169cc06bd533321999e993b35ff0c` → 受入 `763dd52dc518d161c9487d43a8980bafe13a6737`

## [K04 権限を分離した JSONL 読込・検索・参照と受渡し](../research/server-logging/spec/work.md#k04)

- `logimpl-reader` · Task `task_c8d3b466be0b` · Dispatch `ctx_669ab1be5daf`
- 基点 `3511b1bbca93acf9928a5790777dc510d2b6a87b`
- 成果 `783bcb854d88ceacfd4ae1d1ef0aa2f236486499` → 受入 `5b110f7e799becbeda9c255e64dec348ddad2b9a`

## [K05 出力逸脱の構文検査・機密混入試験](../research/server-logging/spec/work.md#k05)

- `logimpl-guard` · Task `task_19c7ec1cdbc4` · Dispatch `ctx_cc185ebd8f35`
- 基点 `0f7d9e95766443bb68b79c1fcc5275aa3f5d2f23`
- 成果 `74f0221a134cb7b3008004c25c0e090d6e0a8858` → 受入 `ef6c3f5d5221c5e3b1b43ba480b51a2699e3e30a`

## [K06 ブラウザーと E2E の出力対策](../research/server-logging/spec/work.md#k06)

- `logimpl-web` · Task `task_cea9e58a0974` · Dispatch `ctx_c567fef8b7ca`
- 基点 `23918149557b229ae0aa2b879bd8af96aab9e591`
- 成果 `22e9da1e166db21221d2bcf8026a686dc953dadd` → 受入 `a9de82e61520eb6aa655d6b7160d0bb34929faec`

## [K07 Fjall・PostgreSQL 観測と SQL 出力の抑止](../research/server-logging/spec/work.md#k07)

- `logimpl-storage` · Task `task_a585a8ea5802` · Dispatch `ctx_a264756798ff`
- 基点 `55a453eb34ecc60cfeea66d66f23783ccc88ba35`
- 成果 `9027be1e6c1d92e51c2af450a209e7ba578f1d85` → 受入 `0d06c9b13a889c7bbf015b3a5d4b79d2a54d9572`

## [K08 Authority 認証・登録・権限付与と失効の永続監査](../research/server-logging/spec/work.md#k08)

- `logimpl-auth` · Task `task_1bd9265e95d2` · Dispatch `ctx_544048622f99`
- 基点 `10eab52bbe98a2dd00f475fa4b51206af4c2c1fc`
- 成果 `ec8ecce75a0713016c5aeb746bf30587a785fb57` → 受入 `2f3499d6cda162feb7485ce2d66870d4e8f9a732`

## [K09 文書・画像・ジョブ・共通ライブラリの安全な計測](../research/server-logging/spec/work.md#k09)

- `logimpl-resources` · Task `task_76a58ecf9df5` · Dispatch `ctx_cd8ffb225cba`
- 基点 `55a453eb34ecc60cfeea66d66f23783ccc88ba35`
- 成果 `b39d50086b032d7cf5fd28c689ca9dcb01459fc0` → 受入 `55220c0c4ad4b0efca11322cfc81ea294ce49489`

## [K10 配備とビルドの出力、更新時のログ権限と設定編集](../research/server-logging/spec/work.md#k10)

- `logimpl-tools` · Task `task_fbd038aa10e3` · Dispatch `ctx_1673f78349f0`
- 基点 `045e6f4b732ee5669d101986f584f30794fabaeb`
- 成果 `6906342218588438a1894961c4bc37a45df6102c` → 受入 `53f89af0dbf4df9826901d424ba3d64c1d862109`

## [K10 追加監査　配備検査 Report の型による情報制限](../research/server-logging/spec/work.md#k10)

- `logimpl-checks` · Task `task_ac5ed8a2a37e` · Dispatch `ctx_5b44089841c5`
- 基点 `52fe7e9aeebf57398f0dbca1f87999c8428b1a7a`
- 成果 `39a632e37a042725ecc810654d810124528c3e7b` → 受入 `4cf472aa987f4c2d9eab0fd96f09bf603716d4ce`

## [K06・K09 検索・辞書の試験補助と合成データを使う計測](../research/server-logging/spec/work.md#k06)

- `logimpl-bench` · Task `task_0983eb1a4069` · Dispatch `ctx_96e2402b8b17`
- 基点 `f05695cf4d22017050b52172c0186a0bcfb83271`
- 成果 `29e74cdd2e87bfdebf49afd2e96c85d7ada9833b` → 受入 `68d38cdaef744cfdb6b574941cbdae9d6118392c`

## [K11 Ratatui 専用ログ閲覧バイナリと実端末試験](../research/server-logging/spec/work.md#k11)

- `logimpl-tui` · Task `task_8e9b510662b6` · Dispatch `ctx_6280ac1b1493`
- 基点 `e2f62ff1c9cc833585890ce158ec04abf79ef545`
- 成果 `deb4eb8795733ce769bc4f28a63bdadf86037e8c` → 受入 `5ac8706ec4c485f501f5a5fd255fd148bca50336`

## [K04 閲覧用プロセスでの原本照合と許可に基づく抽出](../research/server-logging/spec/work.md#k04)

- `logimpl-view` · Task `task_6831ac52e4d5` · Dispatch `ctx_53b359676142`
- 基点 `0c02da8d82bc2c691749f7f6bb4dfbb9929ebff2`
- 成果 `982dcd154bdbf68e7234415d6909fef6aa321a66` → 受入 `bd07266e765d92bf4f47cd67f1bc97a5ac01b7f2`

## [K12 Authority のサーバー統合と保守・本人照会・鍵管理の入口](../research/server-logging/spec/work.md#k12)

- `logimpl-authority` · Task `task_2c4565aad70a` · Dispatch `ctx_e86cad8f87ae`
- 基点 `52fe7e9aeebf57398f0dbca1f87999c8428b1a7a`
- 成果 `1b169f57a301d3c2538b58a11455f7d0d99273c6` → 受入 `0ec4fa39f2f3b30d2366e0f17cc88e08a338013f`

## [K13 Content の公開入口・上流接続・応答と停止](../research/server-logging/spec/work.md#k13)

- `logimpl-content` · Task `task_9ac6d970fe75` · Dispatch `ctx_adc15f549db1`
- 基点 `4b9cb5c4969d53920b5c238ce4a27e3a5b1353b4`
- 成果 `6f0316c6bea117d79bc995f14330dfb04c4b0252` → 受入 `92530fff3dd080624cf2247cbb58cc22ec9e6302`

## [K14 ログ閲覧バイナリのビルドと署名・配備・更新の互換性](../research/server-logging/spec/work.md#k14)

- `logimpl-package` · Task `task_24e7390af76b` · Dispatch `ctx_413610c16322`
- 基点 `43a8a032ac47240b11f57701adbb529b9a0367fd`
- 成果 `97342f0a7679cbfbdf2648e25bb3c3c481e9da10` → 受入 `c7280f793c267de270a1e721f29390c70b49655c`

## [K15 Windows のログ原本・鍵を守るファイル操作](../research/server-logging/spec/work.md#k15)

- `logimpl-windows` · Task `task_8b68c9c47eb0` · Dispatch `ctx_3aa3af235987`
- 基点 `0a6afd15b013c74f822e6c105154e3950be4dea1`
- 成果 `855d3e8502d0247b96fa472ad5b5ab33fd6bcbfa` → 受入 `df00f820aa9389b587681ab9dc18c4bcf765d14c`

## [K15 閲覧用受渡しの大容量原本と再開の検証・修正](../research/server-logging/spec/work.md#k15)

- `logimpl-bigview` · Task `task_e8bdee89b66b` · Dispatch `ctx_070f2469c163`
- 基点 `29d3e678b3015ebad9cdf7c694230d24d86e99ea`
- 成果 `0d23e01ccc3baedf0d870343c742ad51b1bc15a7` → 受入 `4f6fbcbe788f3224217f6c6cd826e74bf00a15d0`

## [K15 Authority の本人照会と長期保存の両立](../research/server-logging/spec/work.md#k15)

- `logimpl-biglookup` · Task `task_d53783b139ed` · Dispatch `ctx_fd0b08e154d8`
- 基点 `e2a45c9cb39c96781880b37dd5367eb183ae21e5`
- 成果 `e6483040f503d3f128d2183d635f85b85b20ba86` → 受入 `ccb1d21de703fc9f20bcaffa937e2b94771c0843`

## [K15 長期運用での狭い閲覧許可と全原本照合](../research/server-logging/spec/work.md#k15)

- `logimpl-viewhistory` · Task `task_ec1a0b9ee166` · Dispatch `ctx_592df88baa4b`
- 基点 `4f6fbcbe788f3224217f6c6cd826e74bf00a15d0`
- 成果 `24ed8b122ee86acd12d4b35e00f01cbbd765ec68` → 受入 `bc5692eb3b28ac5f017b36ede39331afefb7ef0a`

## [K16 独立監査 Authority の認証・照会・保持と失効](../research/server-logging/spec/work.md#k16)

- `logimpl-audit_auth` · Task `task_6da0736b45ba` · Dispatch `ctx_92bc9638974d`
- 基点 `82a34015a9e75c49372c76048fc08b36a643a317`
- 読み取り専用。成果は独立監査の報告。

## [K16 独立監査 Content の接続・相関・秘匿と出力範囲](../research/server-logging/spec/work.md#k16)

- `logimpl-audit_content` · Task `task_168733b1d121` · Dispatch `ctx_7467b08360d5`
- 基点 `82a34015a9e75c49372c76048fc08b36a643a317`
- 読み取り専用。成果は独立監査の報告。

## [K16 独立監査 共通書込・出力制約・閲覧境界と配布](../research/server-logging/spec/work.md#k16)

- `logimpl-audit_all` · Task `task_938834c32416` · Dispatch `ctx_5830a55d4d1a`
- 基点 `82a34015a9e75c49372c76048fc08b36a643a317`
- 読み取り専用。成果は独立監査の報告。

## [K15 閲覧の保存期限と追従時の公開更新を Reader・TUI に反映](../research/server-logging/spec/work.md#k15)

- `logimpl-refresh` · Task `task_bffafc2f6643` · Dispatch `ctx_e5e5f0559b07`
- 基点 `018cbb3a5f72dabf14f5cde65ce437478979ab83`
- 成果 `470e0ec5cc5edcd938388f9957c2786554f6fa4e` → 受入 `6e01cda495343489feba3eb5bf8386a34b69ab8a`

## [K05 出力構文検査の戻り型と名前解決、比較失敗の診断を強化](../research/server-logging/spec/work.md#k05)

- `logimpl-scopeguard` · Task `task_5d6cb7cb34b8` · Dispatch `ctx_ad22356091c5`
- 基点 `018cbb3a5f72dabf14f5cde65ce437478979ab83`
- 成果 `b15499438b2958d2f8a5db0c5014ed035215c4fc` → 受入 `99a9b0d5eb91d7f44a7935d6c93880a06a002a93`

## [K15 保守の必須開始・終了と受け渡し領域の障害分離](../research/server-logging/spec/work.md#k15)

- `logimpl-maintfix` · Task `task_f7ba939c5d72` · Dispatch `ctx_55cf0be45322`
- 基点 `018cbb3a5f72dabf14f5cde65ce437478979ab83`
- 成果 `1e4ace1fae00c414a2356bdce4d5bd60562f40da` → 受入 `00043e6bd668b024820f7798599d3b805e0f5965`

## ローリング追加後の統合検証

Orca Run `run_a5a7ceb7adfb`。先頭6件の基点は `0f2f147bf29c10f82513b7ecf48274a88c86f2c9`。最後の保持期間の独立レビューは、本人照会と鍵管理の修正を受け入れた `06197aac6bafd405e9abbd86d90e1dfbffde54ca` から実施した。各起動結果の指定値と実効値を照合した。全7件でエージェントはいずれも `codex`、モデルと推論強度は指定・実効ともに `null` で、具体的な値は通知されていない。

| 担当 | 子 Worktree | Task | Dispatch | 子の成果 → 親の受入 |
| --- | --- | --- | --- | --- |
| Authority の認証と管理操作の監査 | `logverify-auth-adfb` | `task_b2a27b3355c5` | `ctx_2a063ad16f10` | 指摘を親が照合 |
| Content の公開入口と中継の監査 | `logverify-content-adfb` | `task_06f8b5ac94ab` | `ctx_e2e3660d2114` | 指摘を親が照合 |
| フィルタ・設定・ローリングの監査 | `logverify-config-adfb` | `task_2b4526d69007` | `ctx_55d850d2cbb6` | 指摘を親が照合 |
| 認証拒否と旧 MCP | `logverify-fixauth-adfb` | `task_ff2db5a92d58` | `ctx_bb1ce003fec3` | `8060f9fb6bad620bfaa292befe71b35fe9b915f1` → `a1a71acd25063155308777bf2572a8dd095598fa` |
| 画像権限・展開上限・キャッシュ | `logverify-fixcontent-adfb` | `task_efec9e7b7445` | `ctx_510468068edf` | `2f5cb06597311f59cacd0a86d774800b4c3130ad` → `b6978b97ae22c7b9155523763e55720785e8f2e0` |
| 本人照会・鍵管理 | `logverify-fixadmin-adfb` | `task_550939817e55` | `ctx_ebb69dcacbf2` | `d9b4617c90ac8de46a4d0804e576de7ebad5e8c7` → `06197aac6bafd405e9abbd86d90e1dfbffde54ca` |
| 保持期間と開示条件の独立レビュー | `logverify-review-adfb` | `task_1e4ab249c0b5` | `ctx_a9f38f7afad8` | 指摘を親が照合 |

親が設定読込・混在レベルのブラウザー試験、画像と MCP の応答境界、監査保持・未配送と複数発行元の整合性、出力許可表を担当した。統合後の試験と観測範囲は [検証記録](logging-verification.md#release-check) を参照。
