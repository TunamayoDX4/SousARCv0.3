# Orca Run 台帳

<a id="public-url-merge"></a>
## 指定パスへの配備のマージ前検証（2026年12月30日）

Run `run_0cbae51e3bbe`。比較元の `master` は `037186573526fbf90bfbd90e9de61643d86f79da`。6件の読取専用レビューを `05a8c8f7df53324795e600a6ce1cef54ec30ec46` から別々の作業ツリーで並行実施した。親は配布物による再現、修正、回帰試験、[統合結果の確認](verification.md#public-url-merge)とマージ判定を担当した。

| 調査範囲 | Task ／ Dispatch | 子作業ツリー | 調査結果と親の確認 |
| --- | --- | --- | --- |
| 設定・URL 検査 | `task_e3d0beddafe9` ／ `ctx_20dcbc8d9133` | `arc-audit-cfg-0cba` | 直下、省略、末尾のスラッシュ、複数階層と不正なパスを比較。空の DNS ラベル、ワイルドカード、正規化で内部のパスが消える入力を設定検査に追加 |
| HTTP 配信 | `task_5b82c6b00984` ／ `ctx_42686cce3dbf` | `arc-audit-http-0cba` | 模擬ルーターで15種類の配置を確認。親が実配信で文書と画像の HEAD、未知の外部 API への応答を再現して修正 |
| Web・Worker | `task_f7a4a6a399f9` ／ `ctx_d8543e205a0e` | `arc-audit-web-0cba` | 単体試験73件。API、辞書、参照、共有、画面遷移、保存領域を調査。親が実辞書とブラウザーによる確認を補った |
| 認証・認可 | `task_55bbe1223409` ／ `ctx_296660618cb9` | `arc-audit-auth-0cba` | 単体試験48件と模擬通信でオリジンと発行者の使い分けを確認。親が旧 MCP の空白2個での誤判定を再現し、OAuth と共通の処理に修正 |
| 文書・索引・転送 | `task_d41cf8195aaf` ／ `ctx_3279db3ef49e` | `arc-audit-data-0cba` | パスと文字検査を抽出した29件とソースで順引き、逆引き、重複排除、履歴、カーソルと転送を確認。親が両 DB で文書転送と一括出力を検証 |
| 配備・起動・手順書 | `task_20a726f6dbc5` ／ `ctx_c3bb29b0abc1` | `arc-audit-ops-0cba` | 設定の連動、単独検査、更新、切戻し、プレビューを調査。シェルの構文を確認。前段での OPTIONS、REST 画像 URI、貼り付け時の配置一致を手順書に追記 |

全員の指定値と実効値は agent が `codex`、model と effort が `null`。具体的なモデル名と推論強度は起動記録から特定できない。各 Dispatch の `input_accepted` と `worker_done`、子の HEAD と差分がないことを親が照合した。子コミットはない。

既存の調査文書4件は `1bbc0eb3e9006900ff6d06f5425edd99e41c8824` として独立して収録した。親が設定（`e1cbbbe`）、HEAD（`62751c3`）、外部 API（`9cdff23`）、Bearer 認証（`d1c1eff`）を順に修正した。多階層の試験を含む `77c69fa9ab28cf4d5f4b92653cc112aa21e8b33f` から通常用とシステム用をビルドし、プレビューの診断を確かめる試験を `3645af5c27c3b918ceece49851a955d298bd130c` で更新した。

<a id="public-url-implementation"></a>
## 指定パスでの公開に対応する実装と検証（2026年12月30日）

Run `run_77003194e4d6`。親が[公開 URL の共通仕様](public-url.md)、共有型、プレビュー、公開 API 検証コマンド、統合試験と採否を担当した。各段階の基点を固定し、検討3件、実装5件、独立検証4件をそれぞれ並行で進めた。12件とも起動時の指定・実効値は agent が `codex`、model と effort が `null`。具体的なモデル名・推論強度は起動記録では特定できない。各 Dispatch の `input_accepted` と `worker_done`、子の HEAD と未コミット差分がないことを照合した。

### 検討

[調査案](../research/public-url/README.md)を収録した `c9292332f01ede62c06d3f0cf5d953860c0c78a4` が共通基点。

| 担当 | Task ／ Dispatch | 子作業ツリー | 子コミット → 取込コミット | 受入結果 |
| --- | --- | --- | --- | --- |
| 設定・配備 | `task_faceb083a760` ／ `ctx_457b6b85d696` | `arc-url-reviewcfg-7700` | 読取専用 | 設定編集、起動検査、更新前検査の各経路で両設定を照合。既存の不一致を自動修復しない方針を採用 |
| 配信・認可 | `task_7300b24be007` ／ `ctx_e4a164e988d8` | `arc-url-reviewroute-7700` | 読取専用 | 完全一致の入口と末尾 `/` 付きの配信範囲を分離。検出3経路と REST 子経路のチャレンジを整理 |
| 文書・索引 | `task_e1c547cbb2d2` ／ `ctx_6aca8e593c67` | `arc-url-reviewdata-7700` | 読取専用 | 読取 URL の配置一致、索引・カーソルの区別、旧版へ戻す際の制約を採用 |

### 実装

親が設定と型を確定した `b1f1f6197f9495ac56d8eada8f0ac03c7b08412a` が共通基点。

| 担当 | Task ／ Dispatch | 子作業ツリー | 子コミット → 取込コミット | 受入結果 |
| --- | --- | --- | --- | --- |
| 文書・索引 | `task_4bc480ba3d72` ／ `ctx_323ab21f9fb5` | `arc-url-documents-7700` | `4e4d4c86e16a8a35e556746871ff0d947abd357f` → `e722546437fe2eae574d1c0fdde413233ec29037` | SSDF の URL 判定、リンク索引と転送、閲覧履歴を確認 |
| 権威・認可 | `task_96c84ab2a924` ／ `ctx_0707377520da` | `arc-url-auth-7700` | `06f5366ce341f6385f0f6f124e3ff8315b12229a` → `95b74113763ec82db13c8e96955db53e68f53cd0` | 確認メール、ログイン復帰、発行者、認可対象と連携解除を照合 |
| 配信 | `task_0c8bad9db8ad` ／ `ctx_e30567262bc9` | `arc-url-content-7700` | `bb0d7c4ad51d6e6999cb605d4ebe72171ddd2384` → `bc06ceb3bdc15e8a70e84358253b04ba09ff64f4` | 入口と経路の分離、内部転送、OAuth 検出、画像の取得先を照合 |
| 配備・更新 | `task_d7d0d4e483fc` ／ `ctx_b51063c603ac` | `arc-url-installer-7700` | `c957aac88da3c30108627d80d3934346be00f87a` → `8eb0d9da3c604d2dd76c9ccab3ab3e578ae20c2b` | 両 TOML の照合と設定エディタでの連動、単独検査、直下への復帰を確認 |
| Web | `task_9df93adb34de` ／ `ctx_1ea8d0e85708` | `arc-url-web-7700` | `75f0cb372d00897654168d4b6affbeb87ea66e8c` → `bbb069b257be76406580a149eca99db013da2f7a` | 相対アセット、API、Worker、リンクとブラウザー保存キーの使い分けを確認 |

### 独立検証

親が各実装と試験を統合した `46653a02d2e67f1f822216718f864935f179718e` が共通基点。

| 担当 | Task ／ Dispatch | 子作業ツリー | 子コミット → 取込コミット | 受入結果 |
| --- | --- | --- | --- | --- |
| 設定・認証の再検査 | `task_212caebc736a` ／ `ctx_a9d1bc4b3420` | `arc-url-qaconfig-7700` | 読取専用 | 両設定30例と単独14例を照合。認証情報なしの 401 のヘッダー変更を親が手順書に明記 |
| 文書・ブラウザーの再検査 | `task_ba81151652d2` ／ `ctx_bcd75dd01bea` | `arc-url-qadata-7700` | 読取専用 | 転送・索引とブラウザーの動作を確認。直下でホスト直後の `/` を省いた貼り付けの互換差を発見 |
| HTTPS 前段 | `task_11f89db37c7d` ／ `ctx_0e059d20c025` | `arc-url-qaproxy-7700` | `68158e1b80c0b78ef88b6f2f6fc33b2ae66bf1e9` → `262a7f84a6781b4c53c174b08584be79af2f6c5a` | 公開ポートと待受を分け、別サイトとの境界、Host、Origin、QUERY、3本の検出経路を検証 |
| 外部連携 | `task_5ebb06e40322` ／ `ctx_3c0566cf0182` | `arc-url-qaexternal-7700` | `3763611440c145ea0d2b2a20a3f6c40fc9a23d64` → `55c414b2771daf5989d9e612e24f1469bf92fd81` | REST・MCP の文書と画像を再取得。別配置向けのトークンを拒否し、公開 CIMD 試験を両配置に拡張 |

親が `b921c1f29d55bd31ffc1c327afea18038767dfae` で直下の貼り付け互換性を修正し、指定パスでの Book 検索が IPADIC を取得し、サーバー検索へ切り替わらないことを試験に加えた。`c585833ecbb53db85e3d248b5aea71b86c7975b7` で NEologd を使う場合の権威側の検索、下書きの分離、配備先を直下へ戻す試験を追加した。

全体試験では親が独立して旧版と比較し、参照の取得後に利用箇所が画面外へ移る現象を確認した。旧版でも再現したため、配置の変更と分けて `87af5654510a924cd3f9c5aeed4fbc9c20436b83` で表示位置を補正し、直下・指定パス両方の試験を追加した。[統合後の検証結果と残る確認事項](verification.md#public-url)を参照。

<a id="public-url"></a>
## ドメイン配下の指定パスでの公開に向けた調査（2026年12月30日）

Run `run_12df028df112`。共通基点は `037186573526fbf90bfbd90e9de61643d86f79da`。4件とも指定・実効の agent は `codex`、model と effort は `null` で、起動記録から具体値は特定できない。親が各 Dispatch の `input_accepted` と `worker_done`、子の HEAD と差分なしを確認した。読取専用のため子コミットはない。

| 担当 | Task ／ Dispatch | 子作業ツリー | 親が照合して採用した内容 |
| --- | --- | --- | --- |
| 配信と内部転送 | `task_d01a77ff25ae` ／ `ctx_df78957aaa7b` | `public-url-content` | [入口でのパス除去と転送先の維持](../research/public-url/impact.md#content) |
| Web | `task_8063c669708c` ／ `ctx_347bb94937fb` | `public-url-web` | [相対アセット、通信先、Worker](../research/public-url/impact.md#web) |
| 認証と外部連携 | `task_ba27ddf61acf` ／ `ctx_c5542689d583` | `public-url-auth` | [認証用オリジンと公開 URL の使い分け](../research/public-url/impact.md#auth)、[文書 URL の解決](../research/public-url/impact.md#links) |
| 配布と運用 | `task_4317428fd24c` ／ `ctx_3c76a424c9e2` | `public-url-deploy` | [両設定の検査と省略への復帰](../research/public-url/impact.md#config)、[更新・監視](../research/public-url/verification.md#deploy) |

親が[設定と実装順](../research/public-url/README.md)を整理し、他サービスとの衝突を避けるため [OAuth の issuer に配置パスを含める案](../research/public-url/impact.md#oauth)を選んだ。静的調査と計画のみ。対象サイトの前段設定と実装後の動作は未確認。

Graphify 0.9.61 のグラフ基点 `ab8b936a` と調査基点の差分は文書とグラフのみ。`https_read_path` の呼び出しは [外部 API](../../crates/documents/src/external.rs#L275) が `EXTRACTED`、[リンク索引](../../crates/documents/src/index/links.rs#L62) と [文書転送](../../crates/documents/src/mutations/portable/download.rs#L189) が `INFERRED`。3箇所ともソースで確認した。

<a id="installer"></a>
## インストーラと更新処理の分離（2026年12月30日）

Run `run_c733445e4a53`。親が `17f5876` からクレートを分割し、[受け渡し仕様](installer.md)と依存関係を確定した `2a0c78a23efd258b2ad2debe6eeb6eb9806e0d5a` を4件共通の基点にした。全 Dispatch の起動記録で指定値・実効値ともに agent は `codex`、model と effort は `null`。具体的なモデル名と推論強度は起動記録から特定できない。各子の `input_accepted` と完了報告、差分を照合した。

| 担当 | Task ／ Dispatch | 子作業ツリー | 子コミット → 取込コミット | 受入結果 |
| --- | --- | --- | --- | --- |
| アーカイブ | `task_15e39c00f26b` ／ `ctx_1f6b6e5e2bab` | `sai-archive-c733` | `5e18217eaed4db16871e638b1d62bf1508a0c8e8` → `204db09824fbf688b3d910ac9799a2a6eda522a4` | Release のツールと指定対象を梱包。既存出力とリンクの拒否を確認 |
| 索引と検証 | `task_9769597fc3c3` ／ `ctx_d330b896cc03` | `sai-bundle-c733` | `ffcd481f19fd4a819419672bbfd0299a423afa4a` → `cbcc8b087aa8ac1190700350189a1a681d9cd080` | v1 互換と v2 取込。異種環境、不正パス、欠損、改変の拒否を確認 |
| 共通 TUI | `task_650f838bdbc5` ／ `ctx_8c801761ac34` | `sai-menu-c733` | `270efabcee78eade740405fc8677869536a978fc` → `732617591ad227471a43e6000a9584efb427888d` | 作成、同梱物の選択、更新を統合。親がローカル新規展開のビルドと配備先入力を分離 |
| 隔離試験 | `task_85310259d6c7` ／ `ctx_9afed93e0078` | `sai-smoke-c733` | `acf5c8b5eb953e79e95d37596dd598cfc3504a26` → `4ec28f66a65818377c31449266d2e10eb1089549` | 4 GiB 制限下で実行。親が別ビルドからの更新と旧版・新版の検査用ファイルの分離を追加 |

親は `dc1e47d` で共通の配備・更新経路を統合した。`f7cf0a1` の配布物と `ab8b936` の試験手順で[受入試験](verification.md#installer)を完了した。

<a id="fido2-review"></a>
## FIDO2 物理セキュリティキーの統合前レビュー（2026年12月29日）

Run `run_4dc0aec21efb`。基点 `ab50bbdd17b5c82f1aae24ba681a05cefde4e471` と比較元 `14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75` を各担当が照合した。3担当とも Codex の既定設定で起動し、Orca の一覧では `gpt-6.3-astra`。推論強度の実効値は未確認。各担当は追跡ファイルを変更せず、親が完了報告と実装を照合した。

| 担当 | Task ／ Dispatch | 子作業ツリー | 受入結果 |
| --- | --- | --- | --- |
| Rust 認証 | `task_22c65d081bfc` ／ `ctx_e8d2e3afb036` | `fido-release-rust` | 鍵の制約、本人確認、確定処理、既存鍵の移行条件を照合。ログインと再認証で本人確認のない応答を拒否する試験を追加 |
| React・ブラウザー連携 | `task_09fd78f2773d` ／ `ctx_ead9bc6c79a0` | `fido-release-ui` | SSDF の WASM 生成後、型検査と単体827件成功。完了要求を送る時点の中止表示を修正し、追加・復旧時の除外対象を鍵 ID まで照合 |
| 事前検証器・静的モック | `task_43945b07418f` ／ `ctx_30f2e988c60e` | `fido-release-lab` | 静的モックの単体43件、ブラウザー58件、lint、ビルド成功。ログに残す項目、試験失敗時の出力、検証用サーバーの異常終了処理を修正 |

親が修正を `d27daa47ee5e1624e7174c915ebe39152a90d9a2` にまとめた。[修正と試験結果](../research/fido2/implementation.md#merge-check)

<a id="v15-close"></a>
## 文書・関数・参照の作業完了（2026年12月24日）

Run `run_019c5d029054`。基点 `29c1ad7ecc181017ecdafa493398b3a9822b0012`。両担当とも指定値・実効値は `codex`、`gpt-6.3-astra`、`high`。独立した子作業ツリーで進め、親が両方の `input_accepted` と `worker_done`、成果を照合して端末を解放した。

| 担当 | Task ／ Dispatch | 子作業ツリー | 受入結果 |
| --- | --- | --- | --- |
| 実装範囲と検証結果の整理 | `task_319c188762dd` ／ `ctx_78e3cab3e8bc` | `close-doc-019c` | [引き継ぎ資料](../research/v02-to-v03/handoff.md)のみ。親が `4976b940d3d296f0a32fb337b31ad52f256d9641` に進め、見出しとリンクを確認 |
| 過去の担当と受入記録の照合 | `task_5032ad055ccc` ／ `ctx_c53dd47752d3` | `close-inv-019c` | 読み取り専用。残っていた過去11 Run の子35件を特定。受入後に先端が進んだ8件は、親が追加差分を確認し、共有グラフ2ファイルだけと判定 |

親は Orca の親子関係と作業状態を照合した。未コミット差分のある14件は Graphify の生成物だけで、退避して内容を照合した。過去35件と今回2件を閉じ、この親の子が0件になったことを確認した。別途、親の試験用 `audit-6523-integration` も検証用スクリプトを退避して閉じた。ローカルブランチは保持した。[完了時の試験・グラフの照合](verification.md#v15-close)

<a id="v15-fixes"></a>
## v15 文書参照の修正（2026年12月23日）

Run `run_acc17fbb5119`。基点 `bb4ac29bb67a26e975730b9401f00e70583b1be6`。3担当とも別の子作業ツリー・スレッドを使用し、指定・実効は `codex`、`gpt-6.3-astra`、`high`。全件の `input_accepted` と `worker_done` を確認し、基点・変更範囲・回帰試験を照合して受け入れた。番号は[調査記録](../research/v02-to-v03/audit-v15/repair/README.md)に対応する。

| 変更の担当 | Task ／ Dispatch | 子作業ツリー | 成果コミット → 親への取込版 | 子のグラフ |
| --- | --- | --- | --- | --- |
| 4・8　Web の購読と通信失敗 | `task_aab687272331` ／ `ctx_039259306365` | `fix-state-acc1` | `9ad7454e0d22dc6976364e8211c04f2249def632` → `9d8b5be` | `550f489` |
| 5・6　参照元一覧の応答と移動 | `task_450704cd18d6` ／ `ctx_f7d524454ebe` | `fix-usage-acc1` | `2e73967c4915ac8c63a1768b4b347427befee023` → `40883fa` | `ab73386` |
| 2・7　式の原因保持、Book 検査・検索 | `task_3f202a932b60` ／ `ctx_abe1317beb9d` | `fix-cause-acc1` | `813d8cbe99147c4cd1bc39fa90f2d68add0fed05` → `a06f15a` | `e9b4d27` |

親は1・3の回帰試験と Web の表示・確定処理を先に追加し（`efa0910`、`0068aa6`）、診断担当の成果を取り込んでから SSDF の配置判定（`f40dfb3`）と抜粋（`a8a735c`）を修正した。統合後に、移動前の通信失敗が移動後の再検査を取り消す場合も修正した（`c4c5aa9`）。グラフは統合版から再生成した（`26b57eb`）。[統合後の試験](verification.md#v15-fixes) ・ [実サーバー試験](verification.md#v15-reference-e2e)

保存形式・式言語は現行のまま、計算入力を annotated の出典に追加する案は保留。外側の抜粋には内側の抜粋と目次を含めず、表示枠に入る処理とそこから必要になった依存を評価する。計算結果を別位置に再掲できるよう配置は評価後に判定し、深すぎる出力は Web の `evaluation.placementIssues[key]` に `limit` を返して表示値から除く。通常のブロック参照も下書きの配置に従い、同じキーで移動したときはその参照を再検査する。

認証・権限・秘密情報・環境設定・外部公開などセキュリティ上の判断が必要な操作は事前に中断し、判断・実施を利用者に引き渡す。

<a id="v15-repair"></a>
## v15 不具合の原因調査と修正の引き継ぎ（2026年12月23日）

Run `run_65233a4b1b8b`。基点は `4c856935d9166cb69adcde39d7223962e85c918f`。3担当とも指定・実効は `codex`、`gpt-6.3-astra`、`high`。各 `input_accepted` と `worker_done`、親コミット、担当 Markdown 1件のみの差分を照合し、受入後に端末を解放した。

| 責務・子 Worktree | Task ／ Dispatch | 成果コミット → 取込先 | 受入結果 |
| --- | --- | --- | --- |
| 抜粋と配置 `triage-render-6523` | `task_a0ad96955663` ／ `ctx_424e0268fd26` | `469eaef7df583605df65e5b85bfe9733eabae789` → `1b6c4af` | [抜粋と深さ](../research/v02-to-v03/audit-v15/repair/render.md)。目次の余分な取得、通常参照の49段も親が確認 |
| 診断と出典 `triage-cause-6523` | `task_a983101c4f3f` ／ `ctx_9138bd98d322` | `b8a155ddbc31f9c42fb4dda125fab4cd4eb00aef` → `f123bd0` | [原因の保持](../research/v02-to-v03/audit-v15/repair/cause.md)。親が両DBの検査・検索で順序差を確認 |
| Web の再計算 `triage-state-6523` | `task_8de8ef057737` ／ `ctx_7bbf5b6fd733` | `2590cc9c6cb80daf57d8fe27f02057b2afcc6572` → `66ebe85` | [購読の状態](../research/v02-to-v03/audit-v15/repair/state.md)。親が実画面の競合・通信失敗・待機を確認 |

親の `audit-6523-integration` は追加検証用。親が[一覧の2条件](../research/v02-to-v03/audit-v15/repair/usages.md)、[全体試験と追加観測](../research/v02-to-v03/audit-v15/repair/verification.md)、[次のスレッドに渡す説明](../research/v02-to-v03/audit-v15/repair/README.md)を集約した。この時点で追加検証を中断し、後続の [8件の修正](#v15-fixes)と[実サーバー試験](verification.md#v15-reference-e2e)に引き継いだ。

<a id="v15-remaining"></a>
## v15 残件の再調査（2026年12月23日）

Run `run_166689ff4c1e`。基点は全担当 `a103176873e9aded5be46e580e570f23e925fe4d`。指定・実効とも `codex`、`gpt-6.3-astra`、`high`。3件の `input_accepted`、`worker_done` と子 Worktree の HEAD・差分なしを照合した。読み取り専用の調査につき子の実装コミットはない。

| 担当と調査範囲 | 子 Worktree | Task ／ Dispatch | 親の確認結果 |
| --- | --- | --- | --- |
| 式の評価・表検索・入力の解決 | `audit-engine-1666` | `task_fbd455cd3280` ／ `ctx_db83ef40bb09` | [抜粋](../research/v02-to-v03/audit-v15/README.md#nested)、[深さ](../research/v02-to-v03/audit-v15/README.md#depth)、元の式の位置を再現 |
| 参照元・本文リンク・健全性・目次 | `audit-links-1666` | `task_fb1ed3b857ad` ／ `ctx_a61d09972587` | [修正先](../research/v02-to-v03/audit-v15/README.md#origin)、目次と一覧を実画面で再現。非表示行の扱いを論点に追加 |
| 一括取得・外部 API・転送 | `audit-exports-1666` | `task_c8964b922227` ／ `ctx_17b5fe2de18f` | 抜粋の再展開を ZIP・REST・MCP で再現。非表示列、出典と厳格中止時の照合を[判断事項](../research/v02-to-v03/audit-v15/README.md#仕様を決めてから扱う3点)に追加 |

親はビルド、既存試験、Rust・WASM の追加比較、新規登録と実画面での操作を担当した。[実行記録と再現用の入力](../research/v02-to-v03/audit-v15/verification.md)を参照。

<a id="v15-audit"></a>
## 関数・参照・本文リンクの再検証（2026年12月22日）

Run `run_2bce9564f097`。`1305dbc06804259eac003ea6dd6621b237122ab5` から3つの子 Worktree を作成した。各担当は別スレッドでソースを精査し、失敗の再現、修正、再試験を実施した。全件の `input_accepted` と `worker_done` を確認した。指定値、実効値はいずれも `codex`、`gpt-6.3-astra`、`high`。

| 担当 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| Web の関数編集・試算・再取得 | `check-web-2bce` | `task_66891f93cbff` ／ `ctx_4723d1f41fe5` | `301b78e48fb6f764a16b4219269f37494b954385` | `6e58ea5b2ecb5432dc5b6296264b2f72d292234b` |
| Book の本文リンク検査・個別修復 | `check-links-2bce` | `task_552afddc7560` ／ `ctx_175feac28fd3` | `b325412deaf073aaf810d97306902cdbf4d5838f` | `49fe95e87340e18b2a683a200115246eb4d8c77d` |
| Rust の式評価・表検索・参照解決 | `check-calc-2bce` | `task_f799b5b94b6d` ／ `ctx_a03f76037648` | `7c032fe3a23e4ac6019d474eefe5351a339b6d96` | `5c9df50f42ad592ab8c884237e4f682ea1d8eae4` |

親は転送・競合差分、外部 API、HTTPS 画面試験を担当した。統合時に再取得の実操作、リンクの出現順、WASM の多段参照、転送時に外部入力と独立した式が混在する場合を追加検証した。[検証記録](verification.md#v15-audit)の対象版は `0606fcd3343a6d43e313add94c5cf3745213ad70`。子のグラフは取り込まず、統合後に `a14798c967ae89dcf6287f9498309b6c46fc5c80` で再生成した。

<a id="v15"></a>
## 直接入力・本文リンク点検・表検索（2026年12月22日）

Run `run_962a81706161`。3件を別スレッド・別の子 Worktree に分け、起動時の `input_accepted` と完了報告を確認した。指定・実効値は全件 `codex`、`gpt-6.3-astra`、`high`。C3 は前回の引き継ぎ `971469a86f7bfb1f5e29b52ffad4cc6d960b6370` が基点。親で [SSDF v15 と式言語4](../research/v02-to-v03/v15.md)の共通仕様・保存版を確定し、A3・A4 と E5 の画面は `ad50cf40fa0b8f135996443773496e6ae1945175` から開始した。

| 担当 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| C3　内部リンク列挙、Book 検査、閲覧・修正位置 | `sa-links-962a` | `task_2022b7f5b837` ／ `ctx_3083e373b7bc` | `4ea9fc84b62f41b711c55b89583aad1e945b90a5` | `339f998330d022914813f172f53f09d69a2a49b1` |
| A3・A4　表の構文、照合と上限、入力支援、旧12例 | `sa-tables-962a` | `task_8feee03ac683` ／ `ctx_89784c90efc2` | `c7cdca2b175b2225dd7ecbf8994da02172da9ce2` | `a36b1372df5bfe6c45db7d1ac61d52eec3891fd0` |
| E5　Web での入力選択、試算、反映、解除、コピー | `sa-input-962a` | `task_fdccaba18e46` ／ `ctx_2acbf197d644` | `bbdddd4110c33c10582600a39037e53964726cd8` | `d5e5e85fb601498fd6f0d52fbda098da9704af07` |

親は E5 の式評価、参照解決、索引・外部編集・転送、外部 API と配置をまたぐ試験を担当した。統合後に参照の深さと再取得、ブロック取寄時の仮式を修正した。子のグラフは取り込まず、[統合試験](verification.md#v15)の版に転送・移行試験を加えて親で再生成した。

<a id="document-export-audit"></a>
## 一括出力の再検証と開発プレビューへの配備（2026年12月22日）

Run `run_750b248e8f13` の3件はすべて `7b88d3739fad0201cf4a0c48c8dbcc6776d88b5f` を基点とした。各子 Worktree で [出力契約](document-export.md) と前回の変更を照合し、部分試験を実施した。起動時の指定・実効値は全件とも `codex`、`gpt-6-astra`、`high`。全件で `input_accepted` と完了報告を確認した。

| 担当 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| SSDF の選択と原文・解決後の比較 | `verify-750b-a` | `task_3c53c808d4ed` ／ `ctx_9234e3dd9514` | `50c883f3e82f6dc485c4bdc087367a991ddbc7d9` | `5b4cf7268f794657d02a9aa4a215ee8b8ca944f5` |
| 権威側の許可・上限と解決指定 | `verify-750b-b` | `task_972719d16f88` ／ `ctx_ba2ac6cfd799` | `7af8540fe12fa0cfd78ae3d42bf7a35e1b245bad` | `32ac689076640d3b91e328b09ede788b3b6565cf` |
| Web の選択・未保存・キャンセルと PAT 画面 | `verify-750b-c` | `task_7fa536b619d0` ／ `ctx_c36f45a62799` | 変更なし | 関連単体62件と型検査の結果を受入 |

親は REST と MCP を担当し、解決指定がオブジェクトでも通ることを再現した。共通型の修正を担当 B に渡し、親で文書数上限の応答を修正した。子の2件は取込前後の差分が一致。複数の入口を照合する回帰試験を含む `1352cfdfd1d3526b639fc31b9da110e0ac7dd8a7` で[統合試験](verification.md#document-export-audit)を行い、グラフだけを更新した `a483e675e7e02599bfd017e0ddcb71fdd8388ba8` を配備対象にした。

<a id="document-export"></a>
## 文書の一括出力（2026年12月22日）

Run `run_8daac8225266` で6件のローカル子 Worktree を使用。全件 `input_accepted` と完了報告を確認した。起動時のエージェントは指定・実効とも `codex`、モデルと推論強度は両方とも既定値（`null`）。Worker 一覧で全件 `codex/gpt-6.3-astra` を確認し、推論強度の実効値は未確認。

- a・b・c は[共通仕様](document-export.md)と型を定めた `d88382fc6e3b487ff38f2a37f7a261e59036a62b` から開始。
- f は権限と外部入口を統合した `3cc2fbb150b5ae1b7eb824cd51625de37440f401`、d・e は SSDF と一括処理を統合した `cf01593a322578d1529d60de3c10c7c17e4e5d95` から開始。

| 担当 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| SSDFの選択範囲別の解決と閲覧用レンダリング | `batch-8daa-a` | `task_f74efa216c49` ／ `ctx_dc7ae6e893ec` | `c451bbca084c77d3731787d74f618ccc7862a26c` | `e9e0076efb5c542b42fb2cc5b5849bdc55bf531a` |
| 権威サーバー設定とPAT・OAuthの一括取得権限 | `batch-8daa-b` | `task_599cbfdf4189` ／ `ctx_01beeccfa4c9` | `317e2cbfe737616742d39d37504db75a88d44c2d` | `3cc2fbb150b5ae1b7eb824cd51625de37440f401` |
| 権威側の一括処理とZIP出力・再照合 | `batch-8daa-c` | `task_f407247bf569` ／ `ctx_81fe8014f757` | `3cd9db448e4830fdc28c801f9dadbb8d19802d79` | `cf01593a322578d1529d60de3c10c7c17e4e5d95` |
| REST・MCP単独読取りの解決済み既定と節・ノードの展開 | `batch-8daa-d` | `task_6348889f72c3` ／ `ctx_48d531cd7f72` | `88715e21e6ac5bc8c5e2127167be30f8faa7789b` | `5c96ff4274b8172094f03654d48cfddab47ed295` |
| WebのMarkdown一括出力画面と選択・ダウンロード | `batch-8daa-e` | `task_ca59536f6ce3` ／ `ctx_644bda634e8a` | `adb60db7444867cf84e9c34cf3f77763620005bd` | `398a441cd32ff24dd930e227f035cc3f35b5a5f7` |
| PATの権限切替、連携表示、HTTPとMCPの検証画面 | `batch-8daa-f` | `task_1fdad1c3c2ce` ／ `ctx_a1167d620f02` | `064ed3e0d58a5d9e42b0f720b8d28fca56bea1fa` | `8ace07618ab68188a53ac10970a29c2303d57e4f` |

親で配信サーバーの一括取得と再照合、Web の中継、OpenAPI、入力検査、画面の接続、経路を横断する試験を担当。子単独で未接続だった HTTP 検証用のスキーマも含め、`525f9364563bfbba8da5b04d42429262d9f9519a` で[統合試験](verification.md#document-export)を実施した。

<a id="body-functions-audit"></a>
## 本文関数の実機検証と修正（2026年12月22日）

Run `run_5d396f691439`。共通基点 `560de870ea42c19578cca95447b85bc117b26c11` からローカルの子 Worktree で3件を並行した。すべて起動記録は `input_accepted`、エージェントは指定・実効ともに `codex`。モデルと推論強度は既定値で、実効値はいずれも `null` のため未確認。3件とも完了報告を受け、再現試験と変更内容を確認して親へ取り込んだ。

| 担当と確認した内容 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| 名前付き値専任。セルと出力の依存関係、試算と確定の一致、保存する型名 | `qa-v14-names-5d39` | `task_023deda422ad` ／ `ctx_3852cae4f899` | `d195b02faafe5c69c21fa89a2ac32f31de0d355f` | `7f7e490d88ea12a35becb2e91da11bd2ad1e9916` |
| 文書間参照。出力単位の輸入、抜粋の取得範囲、エラーと出典 | `qa-v14-refs-5d39` | `task_4c1671aa6474` ／ `ctx_59b0ce652c89` | `2d492c0f462dd26130bd36016b891b9d834839d3` | `a01273ae34f814664523a6167f8e94b054ced906` |
| 編集画面。未確定の式、入力候補、削除の確認、やり直し後の選択 | `qa-v14-editor-5d39` | `task_7980c3dd8439` ／ `ctx_cd97264889b3` | `75399e71e9ab1af7079d2bdabcfed1d89bff9c4d` | `898985093ab575905f73451c8bc15c2a863d1d01` |

親は `87fa788340fc52d259c1dd93c158f88b82507328` で参照エラーの文言を修正し、編集・下書き復旧・REST と MCP の回帰試験を追加した。3ブラウザで検出した試算中のボタン移動は `16356c4b5c54e886372ced321b729192927061f3` で修正。子の生成物を除外し、統合後に親でコードグラフを再生成した。実環境の退避・更新と[統合試験](verification.md#body-functions-audit)は親が担当した。

<a id="body-functions"></a>
## 本文関数と名前付き出力（2026年12月22日）

Run `run_cf1a0ad75b4e`。親で[原稿、出力型、試算の契約](body-functions.md#共通の契約)を決め、共通基点 `24ef1334fec28abed0cee32f770f7e7d415c4168` からローカルの別 Worktree・別スレッドで3件を並行した。全件とも起動記録は `input_accepted`、指定と実効のエージェントは `codex`。モデルと推論強度は既定値を指定し、起動記録の実効値はどちらも `null` のため確認できない。3件とも完了通知を受領し、ソースと試験を確認して取り込んだ。

| 担当と確認した内容 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| 名前付き値専任。保存時に名前・キー・型を検査し、本文と関数セルの相互参照・循環・計算上限を確認 | `body-names-cf1a` | `task_308f4dcc88de` ／ `ctx_53ac104cf085` | `bbec81f64a2dbe160c052c1789d57c168a2833ce`、`f9a1c192fd26620fd0f28136cfe5a9018644d24d` | `97b3473686a4717e3c5f13e7e37ea8007db8d0f7`、`b359c0d12289f5fa59841b51874731a82f4aa49f` |
| 参照の展開。必要な出力の選択、画像の出所、参照を介した循環、原文と診断の対応を確認 | `body-project-cf1a` | `task_5bd013064019` ／ `ctx_71282c14d469` | `32877faf8ae545de298e40adea46d465c468d513` | `b57ee3c098b1f44ee035017cf505c57b93d8ebdc` |
| WYSIWYG。本文への挿入、未確定の試算、改名・配置変更、セルでの再利用、コピーと取り消しを確認 | `body-editor-cf1a` | `task_401973baf8ee` ／ `ctx_1311d554ae39` | `40e629dc536a4a5c17ee0a64ff6b35bbb4943b3a` | `5d597a96d9ec46bc86aa0f45c18404d6f67bafef` |

親で v14 の読書き、WASM、閲覧・検索と健全性、外部 API、出力単位の輸出と輸入を統合。子で見つかった v13 固定の検査を更新し、候補の値・節・直接の利用先と、複数出力からの選択を画面で確認した。子の生成グラフは取り込まず、[統合版の検証](verification.md#body-functions)後に親で再生成した。

<a id="anchor-navigation"></a>
## 見出しリンクと部分参照の移動（2026年12月22日）

Run `run_be48c1547671`。親で[通常リンク、原文、挿入位置の区別](document-links.md#移動)とタブへの受け渡しを決め、両担当を共通の基点 `1203b56a5b12987744ad55697343466e55e3061d` から起動した。ローカルの別 Worktree・別スレッドで実行し、両方とも指定と実効は `codex`、`gpt-6.2-sol`、`high` で一致した。

| 担当と受入条件 | 子 Worktree | Task ／ Dispatch | 受入コミット | 親への取込版 |
| --- | --- | --- | --- | --- |
| 編集中の原文と表示位置の照合。通常リンクで段落を開かず、選択・履歴を維持 | `anchor-editor-be48` | `task_ec879f00038b` ／ `ctx_5c08dfaf4d3b` | `5d68832419ddcda65c2072f0dc0808a565f632bd` | `df49451492f79f31c3c870541954d408002790d5` |
| 閲覧中の要素の探索。該当する節・表が消えていれば通知し、検査の位置を別に照合 | `anchor-reader-be48` | `task_b0b1433de698` ／ `ctx_8f890d0789c4` | `ce45b8d7025864962e7861682d92f5d4ef24aee4` | `cb7b1ab422b39ebb96ba8affff7fb6b66d7ddae3` |

閲覧担当からの照会を受け、見出し・表の検索は通常リンクと同じ移動先として扱い、本文検索・参照挿入位置・検査には通常リンクの消失通知を出さない方針を確認した。親は同じキーへの[画面試験](../../web/tests/e2e/reference-partial.spec.ts#L451)、通知文と既存試験の照合、コード地図の再生成を担当。[統合版の検証結果](verification.md#anchor-navigation)。

<a id="reference-audit"></a>
## 部分参照の再検査と修正（2026年12月21日）

Run `run_6a4e746f8c38`。1巡目は `300369d78434e3db3379667c208ad67610061462` から3件、2巡目は1巡目の統合版 `00138f5263a236f1bccbc043b45ca1c9bdfe784f` から2件を並行して調査した。全件ともローカルの別スレッド、別 Worktree で完了。起動記録の指定・実効ともに `codex`、`gpt-6.3-astra`、`high`。Worktree ID は `ad7a6911-a6fc-4ba9-bcdf-7c045e2e8410::/work/orca/workspaces/sousarc-v0.3/` に表の名前を続ける。

| 巡 | 担当 | 子 Worktree | Task | Dispatch | 親で再現した失敗 |
| --- | --- | --- | --- | --- | --- |
| 1 | Book 検査 | `qa-inspect-6a4e` | `task_9c72d9a8f009` | `ctx_4e417b708c18` | 1件 |
| 1 | 挿入、端点と改行 | `qa-editor-6a4e` | `task_e47fcb9aa78c` | `ctx_4d4acbdb4b8e` | 6件 |
| 1 | 参照の解決と式 | `qa-resolve-6a4e` | `task_b81d7a22b621` | `ctx_68f5d4c281a4` | 6件 |
| 2 | 外部出力と展開検索 | `qa-export-6a4e` | `task_3f3a27078221` | `ctx_99c31b2508eb` | 3件 |
| 2 | 転送とマージ | `qa-transfer-6a4e` | `task_6f85f1d950de` | `ctx_82f78c23a23e` | 2件 |

<details>
<summary>子の受入版と親への取込版（親での取込順）</summary>

各担当の再現試験を先に取り込み、親で修正前の失敗を確認した。子の生成したコード地図は取り込まず、各巡の統合後に親で再生成した。

| 担当 | 子のコミット | 親のコミット |
| --- | --- | --- |
| Book 検査 | `7ecf540543be52c1909e5096645618b41ca1874c` | `64495e1e63dbae0599b6d779c789a2c09065fbcb` |
| Book 検査 | `b30ade960c25471d05f388189d5df08a6d8b9a1e` | `508025b77f0518f9511c6873510b6537aa1a6d9a` |
| 挿入、端点と改行 | `2aa949d80c3c6d8f490d59c89ca2611c631c15ec` | `745794132691ab7f2c4b99902665665588076b15` |
| 挿入、端点と改行 | `cbe6c949f3d0972a75168f93364caa6713be5de5` | `2f5f876331b3c70cb9010f990354c3ed11a6e1a2` |
| 挿入、端点と改行 | `560ff5cc6ad63896e4884933fc443e0a0eb12e1f` | `ae0d94270bf1f7f9c4fa87a8dc311c3c09395493` |
| 挿入、端点と改行 | `848cdc10ca48fe0b062df1009ebecb583f972fd1` | `17ccff1c962a01096372a7d06deb02f81521e41a` |
| 参照の解決と式 | `d885474c2b3cf2c97a01bb436f493724b2bb4ad7` | `2d0859d7626a07ab433601d7145a43eacc988865` |
| 参照の解決と式 | `bead7b8391fcc9b60d2dc90a0ca7a44cdf777cea` | `fe0b5cd7c532199407f0a95b865cd5b20345147d` |
| 参照の解決と式 | `e9ae5294ad3e77c22caeb23f709ae1e92d9c157d` | `ed589d7c166c6d54ced2e29dc8fbd4abad7a1ce9` |
| 参照の解決と式 | `aef8457e089bba733a9941646986ebe47d0b58fa` | `685c216728c64dee453c74208096908ac3471a5b` |
| 参照の解決と式 | `8e67dc0c09834deedea4e02c9df202d0f596d68f` | `e6dade28c6fd71cb3c9f7b7b2a2af143db655c50` |
| 参照の解決と式 | `20e16d31e1d6e5d355cdde802a4d1160e7365dfc` | `34d93bf24ba7ec2706abce6824c41ddf9052b21f` |
| 参照の解決と式 | `aced17a9341bed2857f975d005aede12e3604553` | `084e5b1232464e9472666cbbccfaf61fd99a8258` |
| 参照の解決と式 | `e5ce26228e009521dd05a2fef6cc718b22097238` | `362471ec09bf9c39db12e0eea84a497266ff8b25` |
| 外部出力と展開検索 | `aa212a3c61ebbf810eac5b25c278a9f2622bc7ec` | `cdba0db2b61c2fb15f83cc85e5d5705fd2840d78` |
| 外部出力と展開検索 | `144542a18508535b1cc2470c0cd5229d847c197c` | `367feb45469a4b81d54dfa980875f572f6dde090` |
| 外部出力と展開検索 | `5de77293a3d79773875e9aa502ff0f08bce30958` | `06250485d809d4744b2fac987d51c8a94cd612c4` |
| 転送とマージ | `385e06cc99a0ccb92d2272f5ef7851aa989eb4f0` | `12dc508ca4606ab2d2d394c6cb78ad17769a4743` |
| 転送とマージ | `e0545a448f4af46f2859eae47fb7d90ae4c41eb2` | `d27b3ebcbea5fdea7528fc9664fbe85408b7ed77` |

</details>

親は画面操作、外部取得失敗時の式、出典への移動、抜粋の改行、転送時の SSDF 走査、署名・配備と全体検証を担当した。試験の待ち合わせも親で調整した。[統合版 `ba93ab7fd96523f6e920b6d64d1e473e757d3191` の結果と再検証手順](verification.md#reference-audit)。

<a id="reference-v13"></a>
## 部分参照、参照元と Book 一括検査（2026年12月21日）

Run `run_e56116d99d82`。親の基点は `461a56a90f325c14caf50c70f8f04bcf43bd06ad`。全12件ともローカルの独立したスレッドと子 Worktree を使用。起動記録の指定値と実効値はすべて一致し、エージェントは `codex`、モデルと推論強度は表のとおり。Worktree ID は `ad7a6911-a6fc-4ba9-bcdf-7c045e2e8410::/work/orca/workspaces/sousarc-v0.3/` に各行の名前を続ける。

親は[保存と表示の契約](reference-v13.md)と共通型、式の入力インターフェースを先に確定した。表と文字範囲を取り込んだ後、親で原文の展開、表関数、検索と WASM の共通経路をつないだ。保存・検査・編集の各担当にその版を渡し、画面と独立した回帰試験を順に統合した。

| 担当・子 Worktree | Task / Dispatch | 指定・実効モデルと推論強度 | 基点 | 子の受入版 | 親への取込版 |
| --- | --- | --- | --- | --- | --- |
| 表の行・矩形と実セル `ref-grid-e561` | `task_b90ffe75e1e1` / `ctx_a8d4a533a8be` | `gpt-6.3-astra` / high | `3e08e5da7de20a3de8a727bf25c4e13668c24fe1` | `513cf1c1936dc2240d912394be3923350363b019` | `38348b07921647e6a6910fb7045e9dd04ba17ff9` |
| 参照元照会 `ref-usages-e561` | `task_63a6d97712c8` / `ctx_2a5fce93c0c8` | `gpt-6.3-astra` / high | `3e08e5da7de20a3de8a727bf25c4e13668c24fe1` | `94d826b18277326eb4afc3c5566ae093f7bd3a50` | `f0b288e28f486db8847ba83aa0d54543d7f6c2d3` |
| 本文範囲の照合と抽出 `ref-range-e561` | `task_dd852613ebd4` / `ctx_54ff7302c97c` | `gpt-6.3-astra` / xhigh | `3e08e5da7de20a3de8a727bf25c4e13668c24fe1` | `96400f09c7da1c2f09b12addd27d667332272a45` | `4a2b0c57a18ff4ef7d5ba010f885756cbb62c137` |
| 式の入力と見出し検索 `ref-formula-e561` | `task_bb9dbc5fa51d` / `ctx_9ce457774070` | `gpt-6.3-astra` / xhigh | `45418d31fab8b3e1a9f5ab922cf0c2e42e177e49` | `c4031eedd9e66cf6a87990424d7641a4486d2e87` | `24ef81274cda96edbd99b59d3c033f8ca92631bd` |
| 保存・複製・転送 `ref-storage-e561` | `task_b104084590d7` / `ctx_d4c3fd350116` | `gpt-6.3-astra` / high | `9c52c71f6edd2ed9af798d306c561f63010cb031` | `e2c980ca3801aaaf2abeb61365ab8ff742cdf331` | `6dd87d208a5fbd6d6471602dd3bb1e5c6c123931` |
| Book 一括検査 `ref-health-e561` | `task_b2e2d4070f46` / `ctx_ac4727af550a` | `gpt-6.3-astra` / high | `8631df40eefa44f2248862b13ad959a794a04f80` | `8fea199f0b2ea9713bd41640005c6d2f6d835326` | `d0887a73c9fae3a96e18ebaf5010aea686460ab6` |
| 編集と範囲の追従 `ref-editor-e561` | `task_58609619bbdf` / `ctx_5fc3e2198f42` | `gpt-6.3-astra` / xhigh | `9c52c71f6edd2ed9af798d306c561f63010cb031` | `9e95d7bfaea7e91e99924205fdfe4794a60aef9e` | `12c1363916ffc4018b1628602215a1fc97a56e10` |
| 照会・検査の表示と移動 `ref-inspector-e561` | `task_c69ffdd4a979` / `ctx_f8f4c65b92e6` | `gpt-6.2-sol` / high | `12c1363916ffc4018b1628602215a1fc97a56e10` | `65958d83bfccb708d6ca6631ca9b153f16828f39` | `19f56c98706c8643fd820a5e52b674a2d263dcc7` |
| 原文と表の範囲選択 `ref-picker-e561` | `task_240dfd33e0ab` / `ctx_666ec77e3a91` | `gpt-6.2-sol` / high | `12c1363916ffc4018b1628602215a1fc97a56e10` | `6ad287b764b4b9c5420c285ab0e8f9dd19f3de98` | `118ece4bb7993530b2c8329ed47bc704f2628134` |
| 表示・試算・取得版の共有 `ref-viewer-e561` | `task_d26ec38abfdf` / `ctx_e431bbaf94a6` | `gpt-6.3-astra` / xhigh | `6dd87d208a5fbd6d6471602dd3bb1e5c6c123931` | `d2b8b0731aa8a6d56fb278d1a6572eac6a6fbbd0` | `b63cdc45805d29cf2a60bc80d5837ddc0ed85773` |
| 式を使う展開と検索の検証 `ref-audit-e561` | `task_213b91e80898` / `ctx_02166f62d6b1` | `gpt-6.3-astra` / high | `19f56c98706c8643fd820a5e52b674a2d263dcc7` | `1faed209df85fc5ca7d65c1b91c7895d1722cfa8` | `d1b8cdfaf1fd98add311d764b909b9091714f035` |
| 貼り付け・履歴の検証 `ref-roundtrip-e561` | `task_e8d332f49b8e` / `ctx_6b2a4b37b377` | `gpt-6.2-sol` / high | `118ece4bb7993530b2c8329ed47bc704f2628134` | `5e82d83ca7aef2385c743936b44856d76cc9fb53` | `05f5af402d15642c29905d6cf66bdac97f985500` |

親では編集画面の参照元と文中表示を組み合わせ、原文の関数セルへの移動と、読み取り専用の原文だけを全選択する操作を修正した。子の地図は取り込まず、統合したソースと試験から親の地図を生成。[保存・表示・転送・両ストレージでの検証記録](verification.md#reference-v13)

<a id="table-function-review"></a>
## 表関数の不具合調査と配備試験（2026年12月21日）

Run `run_a87f95c73e22`。共通の基点は `0a4758161ebe58a3dd1d1e00fec46f5b37331ca8`。調査・再現・修正案と回帰試験を次の3つのローカルスレッドに分けた。起動応答は全件で指定値・実効値とも `codex`。モデル・推論強度の欄はともに `null` で具体名の報告なし。Worktree ID は `ad7a6911-a6fc-4ba9-bcdf-7c045e2e8410::/work/orca/workspaces/sousarc-v0.3/` に各行の名前を続ける。

| 担当・子 Worktree | Task / Dispatch | 子の受入版 | 親への取込版 |
| --- | --- | --- | --- |
| Rust の評価順・エラー・処理量 `fxcheck-eval-a87f` | `task_de614672c543` / `ctx_03956daf148c` | `31f7fba52cc5bdfe0609d7c9b5a5a31227d4d99c` | `67cb6f14c6dc3bf8fb1583579faa4064bd3daa34` |
| 保存・取り消し・競合 `fxcheck-store-a87f` | `task_0775c44c66b6` / `ctx_a780f7ac6eb5` | `599b1697d2155fc8c152b864133b1155888cbd73` | `7904ed46e468595b40cc6ffb3167bc761c1b372d` |
| 式の編集・表の切替 `fxcheck-ui-a87f` | `task_d312233300c5` / `ctx_7b8836bc6598` | `f68823b035e9fecc9fda4ef63abbf531cb937013` | `fef5866bda3d8ba4dc2f0108b7c557a7d15dc67b` |

親ではまず試験だけを基点で実行し、13例を再現した。統合後、再読込した下書きでの編集継続（`a5cac5e`）、旧アプリからの復旧と本文版だけが変わる取り消し（`6c6c539`）を修正。試験用ファイルの実行権限を統一し（`4753c5a`）、統合後のソースから地図を再生成した（`fceb38b`）。さらに Web の配布ファイルを分割し（`7aa64a1`）、両構成で署名済みの配備物を更新した。親が担当した HTTPS 配備、テストユーザーでの文書作成、旧版からの更新、独立計算との照合と回帰試験の結果は[検証記録](verification.md#table-function-review)を参照。

<a id="table-functions"></a>
## 表関数の調査、実装と検証（2026年12月21日）

Run `run_db7273c5cbef`。各子は別のローカルスレッドと Worktree を使用。起動応答6件の指定値・実効値はともに `codex`。モデル・推論強度はそれぞれ `null` で具体名の報告なし。Worktree ID は `ad7a6911-a6fc-4ba9-bcdf-7c045e2e8410::/work/orca/workspaces/sousarc-v0.3/` に表の名前を続ける。

1. 旧版の [`tbllookup` と先頭列の一意検索](../research/v02-to-v03/functions.md#条件でセルを探す場合の移行案)、[SSDF と結合表](../research/v02-to-v03/ssdf.md#表関数と表構造)、入力画面の制約を調査。表と式の指定、保存例、言語版の契約を固定した `7f02cad0093338e1d5a4e902ed6c6a92fe8c97f4`
2. 親が型検査、未一致時の分岐、表と座標の選択、直接走査の実装を用意した `0a2d11eef2923a03bd2f773b4fc0856a8935c038`
3. 互換性、集計、検索、入力支援の順に取り込んだ `7ccbe67b552e821411ad4ef2247602b419416fe0`

| 担当・子 Worktree | Task / Dispatch | 基点 | 子の受入版 | 親への取込版 |
| --- | --- | --- | --- | --- |
| 保存・復旧・外部更新 `fx2-compat-db72` | `task_0a79d95caec0` / `ctx_2358227c8c90` | 1 | `b92d99a492fdd65bf2d009a5aa41d7cc8bbcac8c` | `f199d13bfaf5f6ba12e282e8a27b4f1a991d52db` |
| 範囲集計 `fx2-summary-db72` | `task_950a4104e63e` / `ctx_e58db42cd22d` | 2 | `bc5778930b64a9ee0f55a2b4bd3577c8f924556c` | `08beab009b9e57f0d3a4c0259a8c4c883106c078` |
| 行・列の索引 `fx2-lookup-db72` | `task_d7344b72be7b` / `ctx_75b4b374fa0d` | 2 | `f4df240a0d434139d59b82ec2fdb385bbe177e78` | `535fe500cc35cf49f96bd316fa945000afbd06f7` |
| 入力支援 `fx2-picker-db72` | `task_ac5e0003cbea` / `ctx_3eb90162bcc6` | 1 | `c6646b8245c17e743930daa2aa4cf6c75d66abbb` | `7ccbe67b552e821411ad4ef2247602b419416fe0` |
| 評価と上限の独立検証 `fx2-audit-db72` | `task_745dc44ffa65` / `ctx_505ac36b9f27` | 3 | 読取専用 | 親で再現、`6bb9bf0ff26255573cd647743db05cfc4ba5fb8b` で修正 |
| 版・転送の独立検証 `fx2-wire-db72` | `task_e896721eeff0` / `ctx_d7e59ab7db74` | 3 | 読取専用 | 追加の修正指摘なし |

親は WASM プレビュー、明示的な表の輸出だけを受け取る試験、[直接走査との照合と測定](table-function-cost.md)、検索語のセル選択、REST・MCP と Book 転送を統合した。評価と上限の指摘は `.inner()` のエスケープ後の出力量と同一範囲のエラー反復の2件。[検証記録](verification.md#table-functions)に再現条件と結果を記載。

<a id="reference-review"></a>
## 文書参照の並行レビューと修正（2026年12月21日）

Run `run_79257b96ab51`。親が再現条件を整理し、共通の解決器に出力の種類と残量を指定する API を先に追加した。子の起動応答 5 件は指定値・実効値とも `codex`、モデル・推論強度の欄はどちらも `null`（既定値、具体名は未報告）。各子はローカルの別スレッド、別 Worktree で作業した。Worktree ID は `ad7a6911-a6fc-4ba9-bcdf-7c045e2e8410::/work/orca/workspaces/sousarc-v0.3/` に表の名前を続けたもの。

1. 前回の実装と検証記録の統合後 `090637e37024eb1ebe078288f9a18cd85e2bb10f`
2. 出力ごとに必要な依存先を選び、検索位置と表示用の画像キーを分離した後 `de17ff3c17764cf31bf7fe20ea798f90895ed267`

| 担当・子 Worktree | Task / Dispatch | 基点 | 子の受入版 | 親への取込版 |
| --- | --- | --- | --- | --- |
| 輸出の競合解決 `rev-editor-7925` | `task_faf84da21372` / `ctx_6189afbb5d98` | 1 | `3f81de7c6f166fe35b2842884c10e43302ab1bc3` | `455c4deebcba10a19cf9da620e9522ef66e5757e` |
| 目次の除外と原文セルの検索 `rev-search-7925` | `task_74ce8adb0ab9` / `ctx_3a49e9cbac98` | 2 | `b039072d9f0317a9a03c7310d745cb031b4455ae` | `3ab3834cbb9cc9b27f2d475117acddec9fc4bbe4` |
| 参照失効と原文の再利用 `rev-web-7925` | `task_4cde92e34204` / `ctx_dff3a745039e` | 1 | `73e100c01b6c4486a994601d84b00c92543bcef8` | `0bd02ed4282e9a469a0b2875d017a9c52fb88555` |
| 生成サイズ・深さ・循環の判定 `rev-engine-7925` | `task_3bcffb1d360e` / `ctx_f9b7c71f99ba` | 2 | `c7c9e275e37493210f5f2096c204defe152a8132` | `f5bc831d08b78f25ff62ff28733313d821ab9cc9` |
| REST・MCP の取得上限と折りたたみ `rev-server-7925` | `task_e450894a8ba6` / `ctx_fae328b4f314` | 2 | `3edba19a0007f2f59598c66540300e4bbd702f31` | `41bfe760b272062433026d060603c5403d9dae77` |

親は[プレビュー](../../web/src/reader/DocumentContent.tsx#L9)の評価範囲（`3c08ebc`）、[REST・MCP の比較試験](../../web/tests/e2e/external-api.spec.ts#L980)（`6ed40bf`）、[閲覧時の一括取得](../../crates/documents/src/api/reference_sources.rs#L217)（`aff1c0b`）を担当した。子の地図のコミットは取り込まず、親で統合後のソースから再生成した（`907ed35`）。[発見した問題と統合検証](verification.md#reference-review)

<a id="document-references"></a>
## 文書参照・目次・スニペット（2026年12月21日）

Run `run_50c3b5a7a07d`。親が[表示・原文・権限の契約](document-references.md)と Rust / WASM の共通解決器、統合試験を担当した。子の起動応答で全9件の指定値と実効値を照合した。双方ともエージェントは `codex`、モデルと推論強度は既定のまま（どちらの欄も `null`）。具体的なモデル名・推論強度は未報告。

1. SSDF と Web の共有型 `99cfdb663568a633d65cc473654bba482465ad5f`
2. 原文の検証と権限付き取得の統合後 `a7455aacc54e73fd8e7cde75de067ecef0c1149f`
3. Rust 解決器と WASM の統合後 `117d7406e62e4352450307a2a6b059605b7b41d5`
4. 保存・検索・出力を合わせたブラウザー検証後 `66b02b8c7c8ebf7ffd5bb727b7e7ce907460a9e7`

| 担当・子 Worktree | Task / Dispatch | 基点 | 子の受入版 | 親への取込版 |
| --- | --- | --- | --- | --- |
| SSDF v11、輸出先の検証、本文の原文往復 `ref-schema-50c3` | `task_4790d714a790` / `ctx_20013f27d083` | 1 | `e1821ca66c65460f5e5eb3ee123ada3f2aef287e` | `51c9a35640d47bfcf1e18cf681c4f8d31c924259` |
| セッション専用一括取得と版の照合 `ref-sources-50c3` | `task_7098083dbfd5` / `ctx_335f971a01b9` | 1 | `1435a354ee2af36df68bd854304336be38f8dadf` | `a7455aacc54e73fd8e7cde75de067ecef0c1149f` |
| ビューワの Worker と原文保持 `ref-viewer-50c3` | `task_22905dfc0325` / `ctx_0334526dc25b` | 1 | `ac8ba4fe6c15227c6030d2144af387cdf1d90989` | `b4a1ba651c8a4465edd4c3d712205b03618110a2` |
| 参照タブとプレビュー、保存・再編集 `ref-editor-50c3` | `task_91629d53c13b` / `ctx_42ba5044dc55` | 1 | `56e15b500261d5801c8c71153a2d2a32d5d52156` | `da5e771afe2da78d1fe134e0df26fac4e8337a06` |
| 保存・転送・複製と降版の防止 `ref-persist-50c3` | `task_1a760fd569c8` / `ctx_e078af4572e5` | 2 | `a96d7303cdf75d2683882d10356dcbafda81cfed` | `4679414d6dae142427e9c75f28cd90a021eb0966` |
| 展開検索、Book と委任の境界 `ref-search-50c3` | `task_cda1efc183ea` / `ctx_f681ad8dcf87` | 3 | `0be960168eaf41264789973dfd3d29459a8c9c10` | `9129d8e82e869b984d929f35d203b815b432b0b3` |
| REST・MCP の読み取りと画像の出所 `ref-external-50c3` | `task_98d07a3b7f7a` / `ctx_3be7c7990baa` | 3 | `18a284cb31b3e927a908bf91c3084869bd7a7a6e` | `34223b4c951605ce4abd9dc381a71a3eb3075e27` |
| 連続挿入時の選択保持と見出しへの再移動 `ref-interaction-50c3` | `task_f6b57c799006` / `ctx_2e15c529abc7` | 4 | `80880ff86f7b0d18213ec9f009faa9e301176de7` | `769fa8ce8e4f3075be6d81e8fa9d2dddfe054232` |
| Rust・WASM 両方の処理時間とサイズ `ref-measure-50c3` | `task_b452977b7f3a` / `ctx_f18c77216499` | 4 | `ea4895132488893923602ebff359acf02482c56f` | `983688978e6fbf17bc3e2f2277687c3d858bf464` |

親では各基点からのコード差分を照合し、子ごとの Graphify 出力は除外した。統合後に下書き依存の再計算、上限到達時の部分表示、参照元の節への移動、展開検索の挿入キーと抜粋、公開仕様を整えた。[統合試験の結果](verification.md#document-references) ・ [処理時間と転送量](reference-cost.md)

<a id="function-cells"></a>
## 関数セルと SSDF v10 の安定性調査（2026年12月21日）

Run `run_358a66606140`。親は実装中の差分を含む共通基点 `5096127b55f42f865326b2d98e6d0d6ceddd88b4` をローカルに用意した。調査は3つの子 Worktree に分け、修正は同じ担当領域の子 Worktree で別の Task として実施した。起動時は全件で Codex の既定設定を指定した。起動応答のエージェントは Codex で、モデルと推論強度の実効値は未報告。

| 担当・子 Worktree | 調査の Task / Dispatch | 修正の Task / Dispatch | 受入内容 |
| --- | --- | --- | --- |
| 式の評価 `fx-engine-5096` | `task_cebc5fad4ff7` / `ctx_9a29ba82579e` | 親で修正 | 計算量・出力の上限、参照先のエラーとプレビューの一致 |
| 保存・復元 `fx-persist-5096` | `task_fcc6be9e191f` / `ctx_cdc45181974a` | `task_cf454d8ae559` / `ctx_b734644c0111` | `9f9373dd60029f4f4ac360c4e4194762dbb22e90` の転送時の版と本文の保持 |
| 編集操作 `fx-editor-5096` | `task_70a90b929ba6` / `ctx_e876b1eab0b2` | `task_53dc9df9cdcf` / `ctx_28ffb6ecd4a5` | `2b3777d7176094333dd3c2adfd2b223c232e39d6` の表の移動と URL 貼り付け |

親は共通基点からの差分を確認して取り込み、評価器、セル選択、参照先の候補、旧形式の上書きを防ぐ画面を整えた。本体と回帰試験を `3719c4631f7f40a4d77d39dd1fb9e03cde5a87a6`、並行試験時のポート競合への対処を `18e41af744536290dd43eee677668cb8a271a8ba` にまとめた。子の生成物は取り込まず、[統合した版で保存・転送・再計算を検証](verification.md#function-cells)した。

<a id="document-transfer"></a>
## 文書のダウンロード・アップロード（2026年12月20日）

Run `run_b1893bc34901`。親が [転送形式と Rust・Web の共通契約](document-transfer.md)、共通型と依存ロックを `68089a07911ddf4d2426f260e533549d41352d3b` に定めた。全担当の子 Worktree でこの基点からのコミットを確認した。起動時の指定と実効値は全件で一致し、エージェントは Codex、推論強度は high。下表のモデルも指定・実効ともに同じ。

| 担当 | Task | Dispatch | 子 Worktree | モデル | 受入コミット | 親の取り込み |
| --- | --- | --- | --- | --- | --- | --- |
| 形式・検証 | `task_607f8d29ed9d` | `ctx_4062c888bd95` | `doc-xfer-codec-b189` | `gpt-6.3-astra` | `33db98339dfff5573db76d37f8bf83851adeb627` | `d5f2ab7` |
| 構造マージ | `task_664a8b9809e5` | `ctx_447ed35fef2e` | `doc-xfer-merge-b189` | `gpt-6.3-astra` | `dea318f1eb6a90e1896e33fdd4b6db67a6a56456` | `16a0ab2` |
| 画像転送 | `task_1caf2e41e832` | `ctx_cc528b36b162` | `doc-xfer-images-b189` | `gpt-6.3-astra` | `cfda9e56e7027f4c4097ad27f2ed783947ae8e4f` | `43c1870` |
| Web 画面 | `task_6051e6128f23` | `ctx_abc4ddd155f3` | `doc-xfer-web-b189` | `gpt-6.3-astra` | `4afd186ebe67e7f27d905bffca891f5a0e6aba3a` | `66ea3ab` |
| 中継 | `task_e61dea7f9b3f` | `ctx_10e8b806396e` | `doc-xfer-proxy-b189` | `gpt-6.2-sol` | `46676e18877f2b346393c2e1ea863f517f38b816` | `bac09e5` |
| ブラウザー試験 | `task_c924f931053c` | `ctx_becb0190d096` | `doc-xfer-e2e-b189` | `gpt-6.3-astra` | `46861475013c4b667c98db70679232589918ef2d` | `14afd94` |

親は SSDF の画像・リンク参照の再対応と上限処理を `f3719a2`、収集・候補照合・プレビュー・一括確定を `d6ba405`、Web 連携と試験の調整を `f57ede48e8946dcaf7a7d368ec9572dc8ec5f50b` に統合した。形式とマージの単体試験、画像の予約・回収試験、実ファイルを使った2種類のデータベースでの往復、既存メニューの挙動を [統合した版で検証](verification.md#document-transfer)した。

<a id="xtask-safety"></a>
## 設定値の保持とメニューの遷移（2026年12月20日）

Run `run_babfad6b1676`。前回の正常終了画面と終了メニューを含む `59b9b01494bc475a4603765bfe02d8ac70606e7b` で2担当が調査した。親はSMTP設定の消失を疑似端末で再現し、[修正方針](xtask-design.md#対話操作の安全性)と共通の表示判定を `708966c128c3705ac271ce4b24f7346b5945cfbf` に定めた。この版から3担当が独立して実装した。全件ともローカルの子Worktreeを使用し、起動応答の指定値と実効値はともに `codex`。モデルと推論強度はどちらも指定・実効ともに `null` で、個別の値は未確認。

| 担当 | Task | Dispatch | 子 Worktree | 基点 | 子コミット | 親の取り込み・対応 |
| --- | --- | --- | --- | --- | --- | --- |
| 表示と保存の調査 | `task_1846f149f000` | `ctx_14afa59c03a5` | `xs-display-review` | `59b9b01` | 読み取りのみ | `708966c`、`fe77b04` |
| 画面遷移と再試行の調査 | `task_e95d6544af42` | `ctx_b87c0fddbb65` | `xs-state-review` | `59b9b01` | 読み取りのみ | `fe77b04`、`c0fafa5` |
| 全階層のメニュー | `task_f066c4fdb367` | `ctx_7351a9e32066` | `xs-menu` | `708966c` | `1f688e11e56469ef452a88734df4250eb6aeeb72` | `57358e5` |
| 設定生成とTLSの項目 | `task_432286e75764` | `ctx_9ee054a7c8fd` | `xs-wizard` | `708966c` | `55f287893c8ef42f9fd774c287d62076185a0ecf` | `4ae319e` |
| 設定検査・起動検査の警告 | `task_375c37e0332a` | `ctx_7b6b7d207db4` | `xs-checks` | `708966c` | `5005a0275637d5722ff3d44d7b0664143a741718` | `47e5de3` |

親が設定エディタ、下書き、保存と再試行を担当した。メニューと設定生成の選択を共通化し、設定エディタ・検証・プレビューの診断に同じ表示判定を適用した。子のグラフは取り込まず、[統合版の検証](verification.md#xtask-safety)後に親で更新した。

<a id="xtask-settings"></a>
## ビルド・展開・設定編集と検証メニュー（2026年12月20日）

Run `run_c6ea08491462`。親は `580c257` の[配置仕様](deployment-layout.md)を調べ、[変更時の約束](xtask-design.md)と、署名付きビルド情報・設定エディタの共通型を定めた。ローカルの子 Worktree 8件のうち6件が実装、2件が統合後の独立レビューを担当した。起動票の指定値・実効値は全件で `codex`。モデルと推論強度は指定・実効とも `null` で、実際の値は未確認。

| 担当 | Task | Dispatch | 子 Worktree | 基点 | 子コミット | 親の取り込み・指摘への対応 |
| --- | --- | --- | --- | --- | --- | --- |
| 設定型とサーバーの検証規則 | `task_5b282041859a` | `ctx_0e69f9585789` | `xa-schema-1219` | `102c1d3` | `ae1b3f8b4fc67b3c765c68603920bced00906b1d` | `4324c16` |
| 単独コンパイルとWASM | `task_e89057536e11` | `ctx_eec0d36c8428` | `xa-compile-1219` | `102c1d3` | `140d042e0b3861a0491ccef30298adc289d7a31c` | `cf40220` |
| 設定の下書きとTOML保持 | `task_a6f736f73ad2` | `ctx_0bd5faac20fd` | `xa-draft-1219` | `b9df0a4` | `e3ac4d991101a7abf61434f9835683625e62b415` | `32476b6` |
| 項目の編集と保存確認 | `task_32a3500abc36` | `ctx_28a10683d057` | `xa-editor-1219` | `b9df0a4` | `0157e9e092b06925a9c0bb0213bb71f4fe9f6cc0` | `2fca12f` |
| 起動前と稼働状況の検査 | `task_2be4fa2b44c5` | `ctx_5c6b7a9a010f` | `xa-checks-1219` | `4324c16` | `0975fbf1eaf5c0da5d411525b451e2eb3e449315` | `a0f5ede` |
| 設定と配備物の一括適用 | `task_edab4ad237df` | `ctx_970f0a244464` | `xa-publish-1219` | `4324c16` | `4e03801dc23f342e65322f0ef40619d5e2b2638b` | `ce49bd6` |
| 設定・互換性のレビュー | `task_e8bebde2b681` | `ctx_dc24a699ef71` | `xa-cfgreview-1219` | `43faa4a` | 読み取りのみ | `37bdf79`、`d744793`、`761f014` |
| コンパイル・配備・検証のレビュー | `task_d586c7c8d77b` | `ctx_67460492e806` | `xa-deployreview-1219` | `43faa4a` | 読み取りのみ | `3db9e19`、`02afb3c` |

親は `43faa4a` でメニューと設定・配備を接続した。レビュー後に、0を許す設定、保守操作の互換性、環境変数名、復元失敗時の処理、Webのプロファイル継承、TLS追加、任意辞書、非対応端末の動作を修正した。子のグラフは取り込まず、親でソースの統合後に更新した。[統合試験の結果](verification.md#xtask-settings)

<a id="deployment-layout"></a>
## 配備ルートの統一とサービス別ビルド（2026年12月19日）

Run `run_6173456d6fe8`。親は `1f7804f` から[ビルドと配置の仕様](deployment-layout.md)を定め、ローカルの独立した子 Worktree 10件の成果を取り込んだ。起動票は全件で指定と実効値が一致した。エージェントは `codex`、モデルと推論強度は `null` で個別の値は未確認。

- 共有の配置型を定めた `bfe2136` から、コンパイル・設定・署名・権限を並行して実装した。
- 起動時の共通検証を含む `64d4c79` から両サービスとブラウザー試験、配置と更新を統合した `70cb49d` からメニューとプレビューを分担した。
- 統合後の `f9fa11e` から[移行試行](deployment-migration.md)を一度実施した。親は専用ディレクトリと隔離コンテナでの[検証](verification.md#deployment-layout)を担当した。

| 担当 | Task | Dispatch | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| 個別・一括コンパイルとJSONの埋め込み | `task_7e0c4c99aade` | `ctx_30aee0b89947` | `sousarc-fhs-compile` | `5dd63b0ba1ee92dbe26e34b2f1916255b5b9f37e` | `877cfd7` |
| 設定と開発用TLSの生成 | `task_f5cb1d9b1eb9` | `ctx_b7e2e280eb82` | `sousarc-fhs-config` | `8d2fc7b17760450262fe9b4fc35a78776726c59f`、`13350fa86148e27a26c4a947c1e86d16125553aa` | `1a7c1e3`、`5c398e9` |
| 鍵の生成・署名・検証 | `task_e3ec710e04ac` | `ctx_19e1906d2a52` | `sousarc-fhs-sign` | `449f1d3c26906462c19a39fcc58f3ba81b9ed458` | `29f002d` |
| 所有者とモード | `task_4e47c44882c8` | `ctx_ec7fc4974c6c` | `sousarc-fhs-permissions` | `ab12a936b74cc676a2f3549b171c09b5ce4823c9` | `7509a42` |
| Authorityと画像の保存先 | `task_ec961ec00183` | `ctx_f6c5c1bc1af5` | `sousarc-fhs-authority` | `b543a78e513d36b9a608bb6f1fecb7c8cfa4fcea`、`bb4a02d18e4e1fa522932cb98b7b05a2886e86c7` | `9e8a22b`、`cb71e44` |
| Content・Web・ハンドルの保存先 | `task_add061de58d8` | `ctx_2454ee3d8c43` | `sousarc-fhs-content` | `a8bcc009986336ddca97ff6d712fec31113be991` | `fafd973` |
| ブラウザー試験の隔離配備 | `task_1433e2de654a` | `ctx_ebd4c9857664` | `sousarc-fhs-e2e` | `1e56b81555af44adc271700aa06addf72b78d3d3` | `5123cc7` |
| コマンドと対話メニュー | `task_1fccbc82cb27` | `ctx_99aaed7b044b` | `sousarc-fhs-ui` | `b76d5e2069e97ff88eac39b75d7a74b6438f0a25` | `ce9c77e` |
| プレビューの起動・更新・復元 | `task_4167241b9180` | `ctx_5f65ad36aadd` | `sousarc-fhs-preview` | `ed73d98db4bfe6d030be9df9658f5cfdf952209d` | `78a2033` |
| 隔離コピーでの旧プレビュー移行試行 | `task_ac92e9c4b4f6` | `ctx_3a86ef79756f` | `sousarc-fhs-migration` | `530571030fea60694c96965de135ba895bccc77a` | `67c1218` |

<a id="mcp-warnings-cimd"></a>
## 検証時の警告と公開CIMDの試験（2026年12月19日）

Run `run_a601f4399b06`。基点 `74840e17339d81146a42a80db180b320d06d9c37` からローカルの子 Worktree を3つ作り、並行で実装と試験を行った。3件ともエージェントは `codex`。各行のモデル・推論強度は指定と実効値が一致した。

| 担当 | Task ・ Dispatch | 子 Worktree | モデル・強度 | 子の成果版 | 親の取り込み版 |
| --- | --- | --- | --- | --- | --- |
| Book検索の一時プロジェクトに Cargo.lock をコピー | `task_218d3b9c68c7` ・ `ctx_1bd4c5ec8915` | `mcp-book-lock` | `gpt-6.2-sol` high | `56c67ee733d4f8dd428f31644f491a5a4055fd52` | `69b5ef415dc90ee04dd6a96a1cbcd198f952bba0` |
| Playwrightの色設定の競合解消 | `task_c539752ecda8` ・ `ctx_2a19506667eb` | `mcp-test-colors` | `gpt-6.2-sol` high | `009e3bff4ac48258da09cff08cdbea9d81f79e4a` | `73299b9a9836ddc267c826b557e21c9960d27cf2` |
| API検証画面の遅延読み込みと再試行 | `task_d6440ac3008d` ・ `ctx_5a5760ca6ac4` | `mcp-lazy-verifier` | `gpt-6.3-astra` high | `cfd6519a8a4a49c478cdad5bb9132537ecfa2ec7` | `732db05d864cd93659a39a80162dd8d73089e3a3` |

親は3件を取り込み、wasm-pack を更新してWebを再ビルドした。CSSの再読み込み後のスタイル確認を `fc7dc91`、[公開CIMDの配信とOAuth試験](verify-external-api.md#public-cimd)を `d45243b` で追加し、配信確認の待ち時間を `c416fcb` で調整した。統合版でオフライン検索、実ワーカーの警告、遅延読み込みとOAuthを検証した。グラフを再生成し（`08e0c8a`）、待ち時間の調整後も構造は同じことを確認した。[検証結果](verification.md#mcp-warnings-cimd)

<a id="document-api-implementation"></a>
## 文書の補足情報と画像の REST・MCP 統合（2026年12月19日）

Run `run_a99ca56e0496`。親が[共通契約](document-api-contract.md)、mTLS クライアント、画像サービスの配線、OpenAPI、検証 CLI、資料、統合と通し試験を担当した。各行のモデル・推論強度は起動時の指定と実効値が一致した。すべてローカルの独立した子 Worktree で、エージェントは `codex`。

| 組 | 基点 | 親が確定した内容 |
| --- | --- | --- |
| A〜C | `6b66519cfb1e276c81a5b5e0d0ba0a926de3901f` | 読み取り契約と共有する型 |
| D〜F | `a6b07236c605e39ffa04963286ef9767f17a7b42` | 最初の3件、権威側の共用サービス、配信側の画像クライアント |
| G〜I | `19ccc1309d615c02fb3f796655a1454aa64342b7` | REST と MCP の通信・表示・認可の統合 |

| 担当 | Task ・ Dispatch | 子 Worktree | モデル・強度 | 子の成果版 | 親の取り込み版 |
| --- | --- | --- | --- | --- | --- |
| A SSDF の本文・選択範囲・注釈 | `task_386fb9bc91be` ・ `ctx_cc5c931574af` | `annot-ssdf` | `gpt-6.3-astra` high | `792ef39b985581c23aca68b4fd52386e32976abb` | `bbcfe34221b1cbe6f731e89f6d89368173f3f704` |
| B PAT と OAuth の明示許可 | `task_9f0b45bf8d8a` ・ `ctx_34e74cf69616` | `annot-grant` | `gpt-6.2-sol` high | `7d03a60616542367fa0d26067951a520529d6c2a` | `9cbb976be0cf3baf6ca9ceb75d3dd8272d983ff5` |
| C 画像台帳・保存先・縮小変換 | `task_855f02fb8174` ・ `ctx_acfa240b5442` | `annot-images` | `gpt-6.2-sol` high | `93e439c1f04ec5b888dc8305d13fa551d359f909` | `cc15465c7679a2ff0ba24ea0b890b8522d562fe8` |
| D 権威サーバーの認可と読取時の再照合 | `task_d96ef12ef7e2` ・ `ctx_0a16709127e3` | `annot-docauth` | `gpt-6.3-astra` high | `04522f87982f3492a1efe5ff1836e40183f7eb4a` | `dcd6681154bb8067b9f438d2a2159e0a1c5f416d` |
| E REST と MCP の共通の文書取得 | `task_4b00fefba9c3` ・ `ctx_201225f5101e` | `annot-projection` | `gpt-6.2-sol` high | `95b53d247a4c0fcb4d385ac3fedde945efa5b08f` | `7e2439bccf181e6a2e7155dfbb405f6f76114f4c` |
| F MCP 通信・ツール・応答上限 | `task_7bd296e30aed` ・ `ctx_1e36616bf19e` | `annot-protocol` | `gpt-6.3-astra` high | `8b55512bb352ad6f3613992f843f857432803b7e` | `19ccc1309d615c02fb3f796655a1454aa64342b7` |
| G 権限画面と HTTP・MCP 検証画面 | `task_3f917ea6bba3` ・ `ctx_ed41e39cb16f` | `annot-web` | `gpt-6.3-astra` high | `76798ce0e59bd9de706adea903b6399d58abd462` | `4667a470ada9d32a9158619a91d105f4ebff1707` |
| H 公開 HTTPS の結合試験 | `task_c409c0d9f23e` ・ `ctx_3fc28ab8cebd` | `annot-e2e` | `gpt-6.3-astra` high | `e4bdc78ee8d6ef0f891b6f545f52357dc805b63f` | `5c89c1864cad1f271ed6e4e80fb95da17c030bb8` |
| I サーバー統合の独立レビュー | `task_c6e6fb912af5` ・ `ctx_42cf89537701` | `annot-read-review` | `gpt-6.3-astra` high | 読み取りのみ | 下記の4件を採用 |

親は I の指摘を試験で再現し、色の前後のインラインコードを `530814e`、MCP 引数の型を `dc3bdcc`、委任対象削除とセッション更新時の失効を `b3b358e` で修正した。削除時の実通信を `0f91876`、OAuth の画像権限を `4e7122d`、3ブラウザーでのプレビュー破棄を `df3fc24` で試験に加えた。親が統合したソースからグラフを再生成した（`9d38f40`）。[最終検証の結果](verification.md#document-resource-checks)

<a id="document-api-research"></a>
## 表・装飾・画像の API と MCP の調査（2026年12月19日）

Run `run_e67d56f1aad4`。3件ともローカルの子 Worktree を `defc13736e24845a80075bf6dd353fcb7592f04e` から作成し、読み取り専用で調査した。指定・実効ともエージェントは `codex`、モデルと推論強度は `null` で個別の値は未確認。子コミットはない。

| 調査対象 | Task | Dispatch | 子 Worktree | 親での照合 |
| --- | --- | --- | --- | --- |
| v0.2 画像取得 | `task_266aee607671` | `ctx_50b3e12ffb2d` | `read-mcp-legacy-defc137` | [旧版の参照コミットと取得手順](image-resources-v02.md)をソースと照合 |
| v0.3 WYSIWYG・SSDF | `task_8475d1d4c9ce` | `ctx_ee2c51d0a7bb` | `read-mcp-editor-defc137` | 保存型、出力、表・色・画像の既存テストで照合 |
| v0.3 外部 API・MCP | `task_d5fab6336b4b` | `ctx_36dc71ed1f38` | `read-mcp-api-defc137` | ルート、認可、形式変換、REST と MCP の比較試験で照合 |

親が3件を受け入れ、[現状と試験結果](document-api-review.md)、[実装前の統合案](document-api-extension.md)に整理した。

## インラインセルと画像の配置（2026年12月18日）

Run `run_2d8bd85d0456`。親が[表と画像の保存契約](table-v9.md)と共有型を `dd38e1c1e517012d47ade8d4fe3196500769d26e` で確定し、先頭の8担当を並行して開始した。モデル・表示・変換を統合した `660cf1c3db4ca13976e0a8bad33730bfb2397b59` を基点に、後続の3担当が入力、書式、画像操作を分担した。各担当の起動票で、指定値と実効値はともにエージェント `codex`、モデルと推論強度は `null`。全件ローカルの独立した子 Worktree で実行し、11件とも完了した。

| 担当 | Task | Dispatch | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| 旧形式と試験版 v9 の変換 | `task_99446fdd4909` | `ctx_d8104430b444` | `inline9-upgrade` | `f837d0e7a31e2600477066a04d7990bc28647814` | `a63b232c3` |
| Rust の型・検証・WASM | `task_27768c3bc5c7` | `ctx_fd9dd3f7fd32` | `inline9-rust` | `77a0421ea34b5f76f1b25edd15034fb045ab33c5` | `610c3c814` |
| 外部編集と出力・REST・MCP | `task_2ae71cd95284` | `ctx_4f2484729912` | `inline9-output` | `010294909a8664adc458dd01f8b5d63c895d15e9` | `3e9072e77` |
| Web の表モデル・変換・キー管理 | `task_9b70aa8f75ff` | `ctx_d1e7bbacac5d` | `inline9-model` | `de72f659ec01baf38736b18ee3c7b9154fcf9d5b` | `ebcb36113` |
| 既存試験のセル形式更新 | `task_dcf503960fee` | `ctx_6cc8b4d3c4ef` | `inline9-fixtures` | `6bd4f997920e8ed18c924fa2d9b8076af85220c1` | `09ab5c72c` |
| 挿入・配置変更・表のブラウザー試験 | `task_7f3a98a3e929` | `ctx_5102b61cf456` | `inline9-browser` | `5834f96062137a76275434f3573c4491259c964c` | `fe6750d6c` |
| 閲覧と編集の画像表示 | `task_4f3801d0f6c4` | `ctx_3bc094b87baa` | `inline9-reader` | `95c6fc99b98b8ba68e4effafa8d261a3e2ca6bef` | `660cf1c3d` |
| 検索断片・索引・キャッシュ | `task_8da69d16c401` | `ctx_35ab6d860151` | `inline9-search` | `49da1cd56fd8c78f7074752757cc813d12bfdd41` | `b69e0a578` |
| キー入力・セル移動・画像の選択と削除 | `task_a27151d92a06` | `ctx_7f20397f0960` | `inline9-input` | `350026c906fc023770b44e847a82e605f0b1a619` | `4faa661a9` |
| 書式・リンク・貼り付け | `task_171fdcc9eb93` | `ctx_cfb4c47798bc` | `inline9-format` | `c86dde609dd5f865512108a6e54ff3807c03e0ab` | `49e57d09e` |
| 画像挿入・配置の切り替え・右クリック | `task_b8e1139c6d66` | `ctx_3188163cd30c` | `inline9-images` | `f7d5a5b01aefa88086a1fab6dd448b368384ead0` | `6b56fbe4a` |

親は移行 CLI、端末下書きと保存要求の受領照合、本文要約・表の検証、ブラウザーの回帰試験と配備を担当した。統合後の確認結果は[検証記録](verification.md#インラインセルと画像の配置2026年12月18日)に記載した。

## SSDF v9 の表と移行（2026年12月18日）

Run `run_d0780f1f3b1c`。親が[表の保存契約](table-v9.md)と Web の共有型を `ac0a9e0f593a9e347caecbf7501a578a12d629b0` で確定し、最初の10件を並行で開始した。表モデルを取り込んだ `18e339e8088023da2883cf9829faec4c6b7991af` を下の3件の基点にした。全件ローカルの独立した子 Worktree で実行した。起動票の指定値・実効値はいずれもエージェント `codex`、モデル・推論強度はともに `null`。個別のモデル ID は記録されていない。

| 担当 | Task | Dispatch | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| SSDF v9 本体と検証 | `task_1524a6c35ce6` | `ctx_e62d8c6ff66e` | `table9-ssdf` | `4b697c4ac951b10a7f7c469f9f11abdb9a68c0b7` | `561080a58` |
| SSDF v9 共通変換・サンプル | `task_ceb08b690628` | `ctx_fc333226f3ec` | `table9-upgrade` | `ded2065841a3859b00b36bf164204a051b98c5bc` | `e2e2b98b1` |
| Web の表モデル・変換・行列操作 | `task_f7a19a4e6800` | `ctx_732753f26a9b` | `table9-model` | `02617ffab7454aa5e717d483aaab96b952385ddf` | `18e339e80` |
| SSDF v9 外部投影・部分木・出力 | `task_982643082cc9` | `ctx_8b1231d44657` | `table9-output` | `e79d1a260e479d32268971a5d391c1de914022c5` | `b500680ad` |
| v9 Rust契約とWASM往復のテスト | `task_4c53f8123dda` | `ctx_8834276d8429` | `table9-contract` | `e32c90faf1ac8043f7d40a39e643ead795926e18` | `fa8dd5100` |
| v9 REST 部分編集と OpenAPI | `task_de6fdcdadc19` | `ctx_41741c710af1` | `table9-api` | `95cf2918356f39f2a974fbfd7c278a934ae275af` | `ccf5a3e66` |
| 表の詳細設定・閲覧・右クリック | `task_afcf43b829fd` | `ctx_779f457f5224` | `table9-widget` | `2aed8f1da788900ab0a794107d3ddf3b94698bb1` | `34635f728` |
| 表メタデータ検索・結果・索引 | `task_f85c040a03de` | `ctx_ee7024e3cafa` | `table9-search` | `01adf957df9e5db1c6c436397cd9a22f44978047` | `ffe75f6b1` |
| 表の設定・セル内段落画像・検索のブラウザー試験 | `task_8e9039743f35` | `ctx_deaa01f24b92` | `table9-browser` | `920e1e65442eb704f3767da6acb15c5d5e6b2cca` | `8c178d4c2` |
| 既存E2Eのv9本文・表移行回帰を更新 | `task_2a4e1626346e` | `ctx_b24e837b4e73` | `table9-e2e` | `cd8679e8eea5dbdf2c3ed98bde5dc1f9e55d9723` | `eca744a89` |
| セル内の段落と画像・移動・削除 | `task_03a3acf34b5e` | `ctx_d955836b2204` | `table9-input` | `fb975bd339cfdd3b8307edd7c8aabbfe3fa8acb9` | `2e00cb12e` |
| セル範囲選択と書式・リンク貼付 | `task_6d36990db7b2` | `ctx_a6b72b4464a6` | `table9-selection` | `2a5a45f72361ca56b77b826669c24f1a33f04af4` | `575a066db` |
| Web既存の編集・閲覧試験の移行 | `task_d825fd5815b9` | `ctx_987305fd1d5d` | `table9-fixtures` | `a2a5ddc4ea8e2a70a2727fa1e9828aae7c656fdb` | `2a628d202` |

親は PostgreSQL 移行、保存要求の照合、端末下書きの復元、依存関係と全体の検証を担当した。子の単体試験で残った旧型への参照、選択範囲、結合セルの余白、メニュー、段落追加で変わった表示要素を統合後に確認し、実装と試験を修正した。検証したソースは `58a14c2904e478de4836864447c2065f754b8f05`。子のグラフは取り込まず、統合版から再生成した。[検証結果](verification.md#ssdf-v9-の表と移行2026年12月18日)に試験・移行・復旧の確認事項を記載した。

## 画像ビューワの操作と中断（2026年12月18日）

Run ID `run_d3f0d6f19145`。親が `cf472e7` の挙動を調べ、[状態と操作の型](../../web/src/images/viewerState.ts)を決めた `9a853b18a0ffd773d57ef9250a21354e7f442921` からローカルの子 Worktree を作成。4件とも起動記録の指定・実効エージェントは `codex`。モデルと推論強度の指定値・実効値は `null`。

| 担当 | Task ID | Dispatch ID | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| 状態遷移と表示位置の計算 | task_1ddb7c68c4ed | ctx_be0f6f6f0062 | viewer-fix-core | 9f59e99bc20dc288a4a7b1cc5553b55603a0d6bd | adabb36 |
| 入力、ポインター捕捉、描画 | task_9a6d5037875f | ctx_75f83a165c7b | viewer-fix-binding | b3e81b74f2b6051f61dabc8c960190ad92625de3 | 8c180fd |
| 状態遷移の単体試験 | task_c8402bc69322 | ctx_15bdf582d10b | viewer-fix-unit | bc5f39feccd9118dccf6f1716bc3f659ce7f3275 | ab9bdf8 |
| Firefox・Chromium 回帰試験 | task_ffec945ac7e2 | ctx_04cd605552f1 | viewer-fix-browser | d4ff90b204665157526186702ec940f54d00b7be | d46598c |

親は4件の完了通知をコミットと照合して取り込み、ポインターの捕捉失敗、通知の欠落、ドラッグ中に画像が削除された場合の試験を追加した。統合版 `6d366d3` の[検証記録](verification.md#画像ビューワの操作と中断2026年12月18日)に、Firefox でのタブ切り替えと保存済み文書での確認を記載した。

## 文書ビューの画像ボタン（2026年12月18日）

Run ID `run_b8b01828aad4`。基点 `ee9ed9f967e162bd243ffd78d947118ce8e4cc5d` からローカルの子 Worktree で並行作業した。両担当とも起動記録の指定・実効エージェントは `codex`、モデルと推論強度は既定設定で実効値の記載なし。

| 担当 | Task ID | Dispatch ID | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| 画像とボタンの寸法・装飾 | task_4c4c4b1e05ae | ctx_7a5e5c2d1693 | reader-trigger | fcde3d309c4f0317211248ca0c41e996ae653dd9 | de1d270 |
| 閲覧画面の回帰試験 | task_fd91ae3fcb6c | ctx_a058a873efce | reader-trigger-test | f04854007d121886de8d900f88635d13012b6219 | b6a15dc |

親が変更前後を同じ試験で比較し、画面例を加えた `2fa14de` で[統合後の検証](verification.md#文書ビューの画像ボタン2026年12月18日)を行った。

## 画像挿入とSSDF v8（2026年12月17日）

Run ID `run_5d2fa4957c2b`。v0.3 の `a54f2d90b970b7cd3c1fcccc29381110ccac19a5` と v0.2 の `e83d23b56a26c438b2436c1d40a625e4568b19c7` を照合した。[SSDF・画像 API・部品の契約](images.md)と依存関係を確定した `0320c26bc01f892860348373b63b222be170d512` から、各担当の Worktree を作成した。

| 担当 | Task ID | Dispatch ID | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| 配信と設定 | task_b4b37ebca7e0 | ctx_f99a2255d95f | image8-proxy | 2d575cacf57c6beb117a87580e308e01bfb24735 | 327a3f0 |
| SSDF と外部出力 | task_a24f7dd37c13 | ctx_0c78fb675ac0 | image8-ssdf | 503b2dfec08dce9f8d2e3cd55ffca496ddc939ce | 40eb363 |
| 閲覧とビューワ | task_4d3e2a05feee | ctx_c4cc027f405b | image8-viewer | 56f4ff6005edb8d41c3210d5a085e1e19085c24a | 11cbacc |
| Chromium 試験 | task_34c3a5a5841e | ctx_8a907be7468d | image8-qa | 6914e3357f11199e93a23d437bb47912e536b067 | 24a26c4 |
| 保存先と画像検査 | task_cc953acc39a2 | ctx_b5239643422c | image8-storage | cb9eac087366d309cc20d394e974f4d66b7bd21c | 2e2e5da |
| 本文への挿入と編集 | task_4ce1ff4289e6 | ctx_8b49295f811a | image8-editor | 40ec5f7d4e35dfbcf9e7759a89e751e9423bc8ba | 69fb8af |
| 画像管理とアップロード | task_cad84958e6ad | ctx_0a96e4a2743b | image8-library | 616c8390ae8928e82d2423d642b5301c611ff6d0 | 1ec3e7f |

全7件で起動記録上の指定・実効エージェントは `codex`。モデルと推論強度はともに指定・実効値が `null`。親は完了通知とコミットを照合して取り込み、画像 API、容量の予約・回収、文書保存時の参照権限を `f1bb48623020784f2260fd32ce29e2d0405e1a66` で実装した。送信中止と再送、縦横比、遅延読み込み、統合試験を `5c1c462e9690e46cdf08802752aed78545b74a17` に反映。グラフは `d7d1927` で更新した。[統合後の検証](verification.md#画像挿入とssdf-v82026年12月17日)

## 折りたたみ・囲み枠・ルビ・色（2026年12月17日）

Run ID `run_3a5a0d98b830`。v0.3 の `bc4960058a3a114290742e7ceb2376503613aed6` から開始し、v0.2 の `e83d23b56a26c438b2436c1d40a625e4568b19c7` を参照した。[本文・部品の共通契約](wysiwyg-v7.md)を決めた `d56cbf12ca3bc1a76f8a84602d9e762c6ea46659` が6件に共通の基点。分担時の契約はこの版、確定した仕様は現行の文書に記載している。

| 担当 | Task ID | Dispatch ID | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| SSDFと外部編集 | task_a1adbda26c72 | ctx_41a93f6acbc2 | wysiwyg7-ssdf | 827a89a3164931cf328c218a20c9d4e98c1e749e | d674566 |
| 枠と見出し開閉 | task_160bd7bebd48 | ctx_3cd3cb7412f4 | wysiwyg7-frames | 5e146d4fa4bdbff11a339559661cb1d72620d2b3 | 3336400 |
| ルビと色の編集 | task_0d9efd11edec | ctx_668186735b75 | wysiwyg7-inline | 790b4bb53c9e63cadefb7a7f6b4b2b5804c96dc1 | 8010d1c |
| カラーピッカー | task_b4b4b23c60af | ctx_f3739a3e4fa3 | wysiwyg7-picker | 9c8b03f4bd3e34027b9097fd31aa8670925cc22f | eeb4bfa |
| 閲覧と移動 | task_d878125f837b | ctx_a2779fad1742 | wysiwyg7-reader | a33ae9d506c3128b27aa2e56424b5e7534842e96 | 8567f37 |
| ブラウザー試験 | task_102069a88942 | ctx_52fb0b3a5cd4 | wysiwyg7-browser | 30d1cd31df9202eedb052b382ba0d6784ea95f32 | a7316e4 |

全件とも指定・実効エージェントは `codex`。モデルと推論強度は指定・実効値がいずれも `null` で、実際のモデル名と強度は未確認。各担当の完了通知とコミットを照合して親に取り込んだ。

親が検索・抜粋、編集画面、保存形式との変換、リボン、設定窓、右クリック、OpenAPIを統合した版は `65160712b5636093650a6ddc71c237bb124b6656`。枠内外の余白操作と試験を `edfb8764b6c48be5061717f2c8769001728cc9cf` に追加した。グラフの更新は `8330c61` と `e7755a3`。[検証結果](verification.md#折りたたみ囲み枠ルビ色2026年12月17日)

## 内部リンクの検索と選択（2026年12月17日）

Run ID `run_d5e1664375b7`。v0.3 の `b3399fa` と v0.2 の `e83d23b` を比較した。親が[操作仕様](document-links.md#編集ツールからリンクを選ぶ)と[部品の引数](../../web/src/editor/linkPicker.ts)を定めた `6141470136392c78e96d8f6a70c5f06b9315e6ff` を全 Task の基点とした。指示書は各 Dispatch の brief に記録した。

| Task | Task ID | Dispatch ID | 子 Worktree | 子コミット | 親への取り込み |
| --- | --- | --- | --- | --- | --- |
| link-search | task_e90e8ab009df | ctx_b5960efc8c54 | picker-link-search | c0f822998b267600bbbb7650713a12b9ea9042e7 | 761cef3 |
| link-outline | task_36a5ec7cc19a | ctx_86fb4fe0d85f | picker-link-outline | 9b6cce536068be1ab169de433afc466ffcb7bfbb | a099024 |
| link-editor | task_14e2b25a4f23 | ctx_4a35586fdc0b | picker-link-editor | 34ea6262085e644b732062c6cde972cb4f6bc603 | 1092c3b |
| link-browser-qa | task_8c1320d1ce4c | ctx_689b41c0a5e4 | picker-link-browser-qa | 6eb7f77b063bf281a5ce8ec3580ca64836b540de | 156102f |

4件とも起動結果の指定・実効エージェントは `codex`。モデルと推論強度は指定値・実効値ともに `null` で、実際のモデル名と強度は未確認。各担当から文書検索、見出しの抽出とツリー、本文への適用、ブラウザー試験を受領した。

親がウィンドウとツールバーを接続し、選択復元、正規表現の空白、1文字リンクの修復、Esc、狭い画面での表示を調整して `986b05a` に統合した。両ストレージと複数セルの試験を `d550e60` で追加し、`750e039` でグラフを更新した。[検証結果](verification.md#内部リンクの検索と選択2026年12月17日)

## 文書と見出しへのリンク（2026年12月17日）

Run ID `run_91ab8f572cbd`。調査の基点は `19b8204789f783de24dc7a48fb67210f0f707ea9`。親が3件の調査結果を確認し、[操作と受け渡し](document-links.md)と共通処理・単体試験を `07ab7d092c62a4b4781a607116e270aa6e2d9442` で確定した。グラフを更新した `f6efb703d6e41b29329b0aa3d14734a88c49a86c` を実装とブラウザー試験の共通基点とした。

| Task（指示書） | Task ID | Dispatch ID | 子Worktree | 指定モデル・強度 | 実効モデル・強度 |
| --- | --- | --- | --- | --- | --- |
| research-reader | task_1ac6c1752f73 | ctx_aae6ebc33a7e | links-research-reader | gpt-6.2-sol high | gpt-6.2-sol high |
| research-editor | task_e498a02f619e | ctx_527f59f710d2 | links-research-editor | gpt-6.2-sol high | gpt-6.2-sol high |
| research-qa | task_aba759514739 | ctx_40783dae73ba | links-research-qa | gpt-6.2-sol high | gpt-6.2-sol high |
| reader-copy | task_9dfeaf476acd | ctx_4c8bec8d85e2 | links-reader-copy | gpt-6.2-sol high | gpt-6.2-sol high |
| editor-copy | task_b32007e639c2 | ctx_048ab3127823 | links-editor-copy | gpt-6.2-sol high | gpt-6.2-sol high |
| editor-paste | task_1e705fd3421c | ctx_162f23de3a84 | links-editor-paste | gpt-6.2-sol xhigh | gpt-6.2-sol xhigh |
| reader-navigation | task_1ab37c3ae94b | ctx_45085ab25d89 | links-reader-navigation | gpt-6.2-sol high | gpt-6.2-sol high |
| browser-qa | task_2e998793f2ea | ctx_60f7476f80a8 | links-browser-qa | gpt-6.2-sol high | gpt-6.2-sol high |

| Task | 担当 | 調査・採用した子コミット | 親での統合 |
| --- | --- | --- | --- |
| research-reader | ツリーの選択・本文見出しの判定、アドレス・表示タブ・読み位置の経路を調査 | 調査済み | 共通仕様へ反映 |
| research-editor | v0.2 の e83d23b と比較し、HTML・書式なし・結合セルの保護と非同期処理を調査 | 調査済み | 共通仕様へ反映 |
| research-qa | Fjall と HTTPS、ML-DSA-87 による登録・再ログイン、ブラウザー試験環境を調査 | 調査済み | 共通仕様へ反映 |
| reader-copy | 明示選択、閲覧メニュー、コピー通知と代替表示 | 2414a9bc8a49350de752708f0ae0a4a14d7ddd14 | dcc10aa |
| editor-copy | 保存済みの節の判定、編集メニュー、編集中のスクロール、設定パネルから本文への切り替え | 789a495e20a73504d9fe41898d3f79aab677cf93 | 663db1c |
| editor-paste | 貼り付けの優先順、範囲・セル・履歴・応答の失効 | 57ec330f0e4b31b88cdac8441eae8ffab333579f | bbcbd9a |
| reader-navigation | 直接アクセス、ハッシュ変更、既存の閲覧・編集タブへの移動 | 5b0ff70b2c13337b86e1a241e29462b71fd10a5b | dd7996b |
| browser-qa | 鍵ファイル認証、コピー・貼り付け・移動・保存の Chromium 試験 | edcfe9c5f4cf9a4f660579146b4fe85d32290cf4 | 1e3e27f |

指示書は各 Dispatch の brief に記録した。親が共通 API、タブの有効状態、統合後の実装と検証、操作手順、グラフを担当した。本文を隠す「文書」タブを開いている場合も移動先が見えるように、editor-copy に Toolbar の変更を追加で依頼した。親が [操作の競合と失敗時の試験](../../web/tests/e2e/link-guards.spec.ts) と [3ブラウザーの試験](../../web/tests/e2e/link-paste.spec.ts) を追加した。手動コピー後の選択復元とツリーの読み上げ案内を修正した `f0d201f` を検証し、`3afe056` でグラフとレポートを更新した。[検証結果](verification.md#文書と見出しへのリンク2026年12月17日)

## 初期実装

Run ID `run_5df772feee60`

| Task | Task ID | Dispatch ID | 子Worktree | 基点 | 指定 | 実効 | 状態 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| research-store | task_df12fa018a4b | ctx_e7432e74ab89 | v3-research-store | 9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| research-auth | task_86c5863de30d | ctx_5a63eced0972 | v3-research-auth | 9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d | gpt-6.2-astra high | gpt-6.2-astra high | succeeded |
| research-fixture | task_4d1325f74bb7 | ctx_e0f409405d3b | v3-research-fixture | 9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d | gpt-6.1-terra high | gpt-6.1-terra high | succeeded |
| design-auth | task_5e0b0caa4a17 | ctx_78506b936d91 | v3-design-auth | 428999e2ceda1ef867a71f28f5d6f4d44a33991f | gpt-6.2-astra xhigh | gpt-6.2-astra xhigh | succeeded |
| ssdf | task_16faacb2f29f | ctx_6e57464247c7 | v3-ssdf | daf6fe2eac6a420e3e83d60b3400e525f4778f69 | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| tls-fixtures | task_0312558cd414 | ctx_31821fde2ff8 | v3-tls-fixtures | daf6fe2eac6a420e3e83d60b3400e525f4778f69 | gpt-6.1-terra high | gpt-6.1-terra high | succeeded |
| db-fjall | task_905bffa8f0ef | ctx_a0b67d4ca236 | v3-db-fjall | daf6fe2eac6a420e3e83d60b3400e525f4778f69 | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| db-postgres | task_e8143956050c | ctx_f7355e21aade | v3-db-postgres | daf6fe2eac6a420e3e83d60b3400e525f4778f69 | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| auth-backend | task_c09b1d2f6fa3 | ctx_4d1fce1c11b3 | v3-auth-backend | 0c206b978bf0c32e178bb14d399d02b812fe9a1d | gpt-6.2-sol xhigh | gpt-6.2-sol xhigh | succeeded |
| auth-browser | task_e4dd5021163b | ctx_5a22fbef1d65 | v3-auth-browser | 0c206b978bf0c32e178bb14d399d02b812fe9a1d | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| reader-ui | task_34f238b61ae7 | ctx_08441dba09ca | v3-reader-ui | 684ca3131aac927c1e83e80c8dab6610afc8d728 | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| documents | task_8ee3ea3ace8d | ctx_25501e6bc749 | v3-documents | b38c9d9535afb9f6888a8e6c6c178d82ba67307e | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| browser-qa | task_7e9c81d4319d | ctx_6a48fec367da | v3-browser-qa | b38c9d9535afb9f6888a8e6c6c178d82ba67307e | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| account-design | task_36e8a1ba4ea6 | ctx_06092c4b2f62 | v3-account-design | 11e4aaefd4dc93e71c9876a5231ab120cfdc8c3e | gpt-6.2-astra high | gpt-6.2-astra high | succeeded |
| integration-review | task_6d3a47426d06 | ctx_f4ecf273f131 | v3-integration-review | 1379cb5880e9c02834fb0d423a8b3fe1b33b44ba | gpt-6.2-astra xhigh | gpt-6.2-astra xhigh | succeeded |
| deadline-store | task_78a4dbcc42aa | ctx_ea85e84209de | v3-deadline-store | 8fdd290f52df76523e77732d2186ddbb32f525dc | gpt-6.2-astra high | gpt-6.2-astra high | succeeded |
| key-confirmation | task_a0f3c9eae562 | ctx_dbf35912a14a | v3-key-confirmation | 8fdd290f52df76523e77732d2186ddbb32f525dc | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| recovery-resume | task_8f6109597f20 | ctx_851a978ba403 | v3-recovery-resume | 8fdd290f52df76523e77732d2186ddbb32f525dc | gpt-6.2-sol high | gpt-6.2-sol high | succeeded |
| auth-backend メール修正 | task_f82c54e63ca1 | ctx_837e7da838e1 | v3-auth-backend | 15a65a0c685e199ade7782bc1e890f37fed82798 | 元の認証Workerを継続 | gpt-6.2-sol | succeeded |

## 統合の記録

事前調査3件の報告を照合して調査結果を確定し、設計文書をコミットした後に実装を開始した。基点・調査対象と判断は[事前調査](research.md)、統合後の再現方法と受入結果は[検証結果](verification.md)に記載した。

| 担当 | 子Worktreeの成果 | 統合ブランチへの採用 |
| --- | --- | --- |
| research-store・research-auth・research-fixture | 調査報告 | 428999e |
| design-auth | 36fb813 | cb9e917 |
| ssdf | 716174d | 1840dda |
| tls-fixtures | 1db62d2 | 4897913 |
| db-fjall | b852872 | f237037 |
| db-postgres | d6389da | 5510b6c |
| auth-backend | 15a65a0 | cc7278b |
| auth-browser | b64ca57 | 24a3e11 |
| reader-ui | a16293d | cfc148b |
| documents | b0ff376 | 52f7301 |
| browser-qa | ee4f083 | c2b9a28 |
| account-design | 6260c88 | da86ff1 |
| auth-backend メール修正 | 8129cd1 | 3effa23 |
| integration-review | 設計・実装のレビュー7件 | d305f5d |
| deadline-store | 9b6cb54 | d934c26 |
| key-confirmation | 8dd6ae9 | 9e614a5 |
| recovery-resume | 66c0926 | fa019e4 |

## メール配送の既定値と復旧条件

Run ID `run_934e39811d37`。登録時のメール確認要否を復旧時にも適用する[認証契約](auth.md)を確定し、`bba61676006a87f5247aa4f6a78e3b192614ae6e` を基点に3つの子Worktreeへ分担した。

| 担当 | Task ID | Dispatch ID | 子Worktree | 指定・実効モデル | 成果 → 統合コミット |
| --- | --- | --- | --- | --- | --- |
| 認証・永続化互換 | task_7276043ed622 | ctx_af470b5112ea | v3-mail-auth | gpt-6.2-sol xhigh | ad2eadd → 519e568 |
| 登録・復旧画面 | task_b8ff2f5c677e | ctx_237a9cbd03d4 | v3-mail-ui | gpt-6.2-sol high | 5e2b5d8 → 73dfbe2 |
| 両DBのブラウザ結合試験 | task_b855ca792931 | ctx_fb0329918a85 | v3-mail-e2e | gpt-6.2-sol high | 0e62dd0 → 255bba1 |
| 無効時のSMTP設定読み飛ばし | task_819e76086364 | ctx_484c794f5593 | v3-mail-auth（ad2eaddから継続） | 同じ認証Workerを継続 | 4cd6c84 → 6d7eef5 |

親はサンプルTOMLと起動手順を更新し、統合版でSMTPなしの登録・復旧、両DBでの設定切替、旧版の保存データからの更新を検証した。[検証結果](verification.md)

## 閲覧タブの移動とペイン分割

Run ID `run_aaebb14ffabd`。閲覧タブの実装を `fc8b4c2` にまとめ、配置と寸法計算を確定した `d414f43b500590dba3f89a961b7a73b20fe2ee9d` からOrcaで3つの子Worktreeを作成した。モデルと推論強度には各端末の既定値を使った。外部Codexは3端末とも指示が下書きに残った。元のDispatchを停止し、同じ指示書と子Worktreeを使ってセッション内の3担当が実装と試験を引き継いだ。

| 担当 | Orca Task / Dispatch | 子Worktree | 成果 → 統合コミット |
| --- | --- | --- | --- |
| ドラッグとタブバー | task_11751cc955f2 / ctx_9e4f78d39159 | v3-pane-drag | 58f02d0 → 8049de8 |
| 分割表示と境界 | task_c7fe9356e93c / ctx_1094c045a2cc | v3-pane-split | ef55c9a → c7d038c |
| ブラウザ操作試験 | task_a288fd387230 / ctx_8b1a3dc2377b | v3-pane-qa | 63e5f54 → e5b435e |

親が閲覧・保存・所有者切替への接続を担当した。結合試験で見つかった本文のスクロールバー幅を最小寸法に反映し、調整した分割比率と各タブの読み位置を再読み込み後にも照合した。[検証結果](verification.md)

## ビューアからの作成とWYSIWYG編集

Run ID `run_6c8e967c7c4f`。新しいビューアヘッダを `f152614` にまとめ、編集の共有型・保存契約を確定した `1b7b088ed88b5354ef9e727714b5155f29ab104e` から7つのOrca子Worktreeを作成した。モデルと推論強度はプロジェクトの既定値を使った。外部Codex端末が表示した実効値は `gpt-6.2-astra`・`xhigh`。端末に残った指示の下書きを確認して元のDispatchを停止し、同じ指示書と子Worktreeで作業を引き継いだ。

| 担当 | Task / Dispatch | 子Worktree | 引き継ぎ先と成果 |
| --- | --- | --- | --- |
| 権威サーバー・作業版と索引 | task_07a0cf4dc5d3 / ctx_b2af41e58180 | v3-writer-store | セッション内の担当。5ca5256 → d7b0934 |
| コミット後の通知と再配送 | task_4534e5dd23e3 / ctx_ce5c8c29ecbb | v3-writer-hooks | 外部Codexの非対話実行。5e46217・633d480 → cd9dcd8・dc80062 |
| SSDFと編集用WASM | task_a514bffba4a7 / ctx_ea84c0af87c9 | v3-writer-ssdf | セッション内の担当。6460110・96f2284・b820c8a → 870cffc・a9c7bcb・9a052ef |
| ProseMirror・文書構造と書式 | task_1ff81d0b57dd / ctx_d4499eaad9d4 | v3-writer-prose | 外部Codexの非対話実行。014ef64 → ed40323 |
| CodeMirror・閲覧時の彩色 | task_c8379bf4e53d / ctx_ceb6a0e7fc8a | v3-writer-code | 親が子Worktreeで実装。0f90527 → 5aac0f0 |
| ビューアのフック・タブ・再取得 | task_46658d44fdea / ctx_da7b47847419 | v3-writer-reader | 外部Codexの非対話実行。b1b008b → 1f22bb7 |
| 実ブラウザの受入試験 | task_0e7e17c94915 / ctx_d07d5a3f6906 | v3-writer-qa | 外部Codexの非対話実行。6d603e2 → b53e6e3 |

親の作業ツリーで、端末下書きと認証終了時の消去、明示保存、競合時の版の選択、編集画面の組み込みを並行して実装した。統合時に、7本文の実WASM・ProseMirror往復、作業版を保存する両DBのHTTPS入口、通知の処理中にプロセスが終了した後の再配送を照合した。[編集の契約](editor.md)・[検証結果](verification.md)

## 文書ツリーの並べ替え

Run ID `run_314d14c6230c`。兄弟順の共有型を確定した `9603d450173a22b3ed40697140c109367f65ff89` を基点に、権威側とナビの操作を分担した。モデルと推論強度は既定値を使用し、各端末で `gpt-6.2-astra`・`xhigh` を確認した。

| 担当 | Task / Dispatch | 子Worktree | 成果 → 統合 |
| --- | --- | --- | --- |
| カタログ・読み取り順・変更API | task_8acac2f0b02f / ctx_0b7635b3989f | v3-sibling-order-store | 5f7b219 → 38b182d |
| ノブ・ドラッグ・キー操作 | task_f477fd78323a / ctx_6d4541fff32f | v3-sibling-order-nav | a9b2016 → e921d36 |
| ナビ端の自動スクロール | task_a0edd4f88ced / ctx_2c9502e0ea24 | v3-sibling-order-nav | 8f13cf3 → dd2e98d |

親は旧クライアント向けの応答形式、並べ替え後の一覧の再取得、作成直後の表示、両DBのブラウザ試験を統合した。[通信契約](README.md#文書apiと表示)・[検証結果](verification.md#文書ツリーの並べ替え)

## Pageの階層移動

Run ID `run_88c7bde88b09`。移動元と移動先の親・版、挿入位置、ID競合と一時停止するタグの応答を `c90eee72053239bc6f1aed7b42ad4e87fc39a06a` で定めた。各Workerは既定設定で起動し、端末で `gpt-6.2-astra`・`xhigh` を確認した。

| 担当 | Task / Dispatch | 子Worktree | 成果 → 統合 |
| --- | --- | --- | --- |
| 親と兄弟順の保存、競合・再起動試験 | task_fb3ec66b9892 / ctx_24b69097b095 | v3-page-move-store | fb8cd5a → c649e47 |
| ドロップ位置の判定・フォーカス・展開 | task_cc01a532d7c3 / ctx_52ab2870a09d | v3-page-move-ui | cb2cfed → a190f8a |
| ドラッグ開始後のツリー更新 | task_b0f9b120d659 / ctx_8ddfb3d8be2d | v3-page-move-ui | 66d39dd → 7cdd2f0 |
| 両DBのブラウザ試験 | task_79fa3846ad96 / ctx_79f517e5b127 | v3-page-move-e2e | 3e4d5af → 60a34c9 |

親は `324c319` で末尾への移動に `anchor_key: null` の明示を求める契約を確定し、保存担当に引き継いだ。閲覧中の子孫のアドレス、下書きの復元、およびコンソールへの診断出力は親で統合した。[操作とAPI](README.md#文書apiと表示)・[検証結果](verification.md#文書ツリーの並べ替え)

## 文書ツリーと文書ビューのコンテキストメニュー

Run ID `run_fd046dce577a`。親がメニュー項目と名前付きMessagePackの契約を `82af0bbc340c97a2a669c7d833fa09324f4c70ac` で確定し、同じ基点から3つの子Worktreeに分担した。各Workerは既定設定で起動し、端末では GPT-6.2-Astra xhigh を確認した。

| 担当 | Task / Dispatch | 子Worktree | 成果 → 統合 |
| --- | --- | --- | --- |
| 子DOM・画面端の配置・キーボード操作 | task_bdeabe8b24a5 / ctx_d8bad0e8c7ec | v3-context-menu | 22a7bea → 659d76e |
| Reader・タブ・作成と復元のダイアログ | task_581d189dfe8f / ctx_edf3043ad05b | v3-context-reader | 14154fb → 3e0403c、6e12df2 → f95bb6b |
| 権威DBの文書操作・削除マーク・再送 | task_e682d6af322b / ctx_875c4fadfdaf | v3-context-store | d1e70db → af2e91d |

親は本文リンクの付け替え、文書ヘッダの操作権限、HTMLの区切り線を統合した。保存処理とReaderの受け渡しは両DBに対するHTTPS試験で検証する。[操作とAPI](README.md#文書ツリーのコンテキストメニュー)・[統合試験](../../web/tests/e2e/library-menu.spec.ts)

## 要約・概要

Run `run_34ec9a6332ca` の共通基点は `63893976413f77fac9a09cc9cf0ae2fb5b4a735f`。[要約・概要の契約](document-descriptions.md)で幅・API・検索表示を固定した。モデルと推論強度は各Workerの起動結果で指定値と実効値の一致を確認した。

| 担当 | Task / Dispatch | 子Worktree | モデル | 成果 → 統合 |
| --- | --- | --- | --- | --- |
| 共通解析・WASM | task_1c8495c690ec / ctx_762738adb8df | desc-markdown | gpt-6.2-astra high | bfd4254 → 0774d67 |
| 保存・移行・複製 | task_36de17e591a8 / ctx_5f6133bdc395 | desc-persistence | gpt-6.2-astra high | 0a32b7f → 1dead95 |
| 編集・閲覧・下書き | task_2461a761697d / ctx_beed23a662a1 | desc-web | gpt-6.2-sol high | f6e3c51 → f017698 |

親側で検索索引・既存DBの再構築と両DBのブラウザ試験を統合した。表示配置と解析エラーの仕上げは統合ツリーで行った。

## Window型Widgetとユーザオプション・Page作成

Run `run_57b9717506d7`。既存の未コミット変更を隔離した基点は `e0addcfe2ebadbcfcf206b98d24650d8016361c7`。既存のデプロイ出力は基点に含めていない。機能の設計は[WindowWidget の設計契約](window-widget.md)を参照。

初回はOrcaが端末に貼り付けた指示の送信を確認できず、対象Dispatchを停止した。同じTask・子Worktreeで非対話Codexに引き継ぎ、後続TaskもOrcaで管理した。

| 子Worktree | Task / 初回Dispatch | 基点 | 指定・実効モデル | 受入コミットまたは成果 |
| --- | --- | --- | --- | --- |
| widget-contract | task_64dcac6f17e2 / ctx_8fa6513c0f3c | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Astra high | `6d202ebad5b603181ab864533629d7b34363ed0a` |
| widget-frame | task_789b78197b9c / ctx_bc8e60d357f0 | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Sol high | `bb93be653f8fbdc925284fc3c477eb1d005877a8` |
| widget-profile-api | task_c9bb3e72ea15 / ctx_62dde7864f1c | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Sol high | `42f777eeb4ca9b8a4022734c484755fe5f279f32` |
| widget-qa-inventory | task_027e29578cd7 / ctx_7807696a0844 | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.1-Terra medium | 既存試験と旧下書きの回帰条件を照合 |
| widget-page-tests | task_34360351e891 / ctx_53300cca641e | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Sol high | `52ae29511b8cac96023e074dd63babd7cd18f114` |
| widget-manuals | task_1a81897f2f5f / 非対話 | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Sol medium | `70a337a0d65ace6cbfe88c77eb5694ff08570d0a` |
| widget-options-tests | task_f2e423237336 / 非対話 | `e0addcfe2ebadbcfcf206b98d24650d8016361c7` | GPT-6.2-Sol high | `416068d4926d8179e85f088a223021e463f7ae25` |
| widget-account-ui | task_28c7215ad8fe / 非対話 | `cf9fc497dca3f39fd44a2613248762094cd6213d` | GPT-6.2-Sol high | `a5196ff0e541f87cbb387912a47a91de8cb05684` |
| widget-page-ui | task_a54f9f07dd1b / 非対話 | `cf9fc497dca3f39fd44a2613248762094cd6213d` | GPT-6.2-Sol high | `38c0cc104adc4a4c696cfdc2a111bfc313e78a71` |
| widget-design-review | task_d749901daf8f / 非対話 | `8b4492eb9ae4aa025de59bc4f5e34a0e98a99955` | GPT-6.2-Astra high | `715b680f43999a6db01698ae8abdfdf9db4a5a28` |
| widget-results | task_296e0aa62ef2 / 非対話 | `5c4848525385d92e8d1014929274b3d7c42b405d` | GPT-6.1-Terra medium | 下記の両DBの結果を照合 |

統合した実装の検証SHAは `5c4848525385d92e8d1014929274b3d7c42b405d`。共通枠とPage作成の端末では非対話Workerの検証後にセッションが終了したため、親が子Worktreeの差分と試験出力を確認してコミットした。Astraの画面レビューを受け、390×480で背景を操作できる設定窓の高さと、タッチで押せる作成ボタンの寸法を調整した。

- Web単体試験101件、Rustワークスペース試験82件、独立したPostgreSQLデータベースでの追加契約試験5件が成功した。
- ChromiumのリポジトリE2EはFjallとPostgreSQLで各72件が成功した。HTTPSプロフィールAPIと画面寸法の一時プローブを各DBで2件実行し、合計148件が成功した。初回に両DBで見つかった認証方式選択後の閉じる操作も再実行で通過した。
- 本番Webビルド（WASM・TypeScript・Vite）とRustビルドが成功した。Graphifyは2,665ノード、6,918エッジに更新された。ルートのワークスペース宣言 `Cargo.toml` は更新前と同様にノードが0件で、実装シンボルは抽出された。

## エディタのタグ登録

Run `run_6705ef0d08d6`。調査の基点は `245ad79f7ca94053b78fa3621909562a13f0694a`。既存のWindowWidgetとPage作成画面を含む作業コピーから、実装用の基点 `cf44568d90df80e151cb63ab6fe49e20900a9338` を作成した。参照したv0.2の版は `e83d23b56a26c438b2436c1d40a625e4568b19c7`。

| 担当 | 子Worktree | Task / Dispatch | 指定・実効モデル | 成果 |
| --- | --- | --- | --- | --- |
| v0.2の操作調査 | tag-v2-survey | task_0bc1e9fb4744 / ctx_51a62cd286b8 | gpt-6.1-terra medium | v0.2のチップ、展開、選択操作を照合 |
| 保存・配置の設計 | tag-editor-design | task_6162a48a4c65 / ctx_8cab65b437d0 | gpt-6.2-astra high | タグ定義の作成と文書への付与の保存時点を決定 |
| 保存処理・WASM | editor-tags-backend | task_2969edc01518 / ctx_8b78d6a43321 | gpt-6.1-sol high | `113ff56d` |
| 編集下書き | editor-tags-session | task_5eec9b77480f / ctx_24d195523116 | gpt-6.1-sol high | `c875ed28` |
| タグウィジェット | editor-tags-widgets | task_510b3fe56879 / ctx_76c444722178 | gpt-6.1-sol high | `5b87a908` |

親で表示幅の測定と編集タブへの接続を仕上げた。追加のUI調整用Dispatch `ctx_eabeaa732ad0` は開始を確認できず停止した。統合検証版は `ad5704f20b0332b52b13f45c0116139bcc3205a1`。FjallとPostgreSQLで、編集、階層移動、文書メニューを含むブラウザー試験が各36件通過した。[タグの操作仕様](editor.md#bookpageのタグ)

## 汎用検索・関係グラフ（2026年12月3日）

Run `run_f534e205c843`。親が検索要求・認可境界を決め、関係ごとの重みと最強経路の仕様を確定した。各子Worktreeで担当範囲を実装し、親は権威・コンテンツ・ブラウザ間の接続と検証を担当した。指定と実効モデルは下表のとおりで、推論強度は全件 high。[検索API](search.md)・[辞書と順位の比較](lindera.md)

| 子Worktree | Task / Dispatch | 基点 | モデル | 成果 |
| --- | --- | --- | --- | --- |
| search-engine | `task_6c6c0de2ce86` / `ctx_db584724bc3c` | `301c365` | gpt-6.2-astra | `23eb151` |
| search-read | `task_9a2429c700b6` / `ctx_0ba53eed8e4f` | `301c365` | gpt-6.2-sol | `6303e9c` |
| search-dictionary | `task_273fefd49124` / `ctx_eed7a883ad84` | `301c365` | gpt-6.2-sol | `b9eca54` |
| search-browser | `task_3c5366670d3d` / `ctx_07b175812bda` | `301c365` | gpt-6.2-sol | `70c08cd` |
| search-widget | `task_acab85ea51de` / `ctx_a0ef6570efad` | `301c365` | gpt-6.2-astra | `c62be87` |
| search-mcp | `task_e26916a02cc3` / `ctx_1fd202f362e0` | `301c365` | gpt-6.2-sol | `32f7e7f` |
| search-fixtures | `task_06ee92de2a54` / `ctx_3cc96598b2f2` | `301c365` | gpt-6.1-terra | `2be03e3` |
| search-relations | `task_8a2577764ab5` / `ctx_6a30d9cbc039` | `d7cae5b` | gpt-6.2-astra | `35137e2` |
| search-projection | `task_012e962a8048` / `ctx_b03ee3f5fc1d` | `960b97a` | gpt-6.2-sol | `0c89694` |
| search-editor-search | `task_2d4a5a5a2138` / `ctx_9175a4c231f2` | `d7cae5b` | gpt-6.2-sol | `e876fc5` |
| search-mirror | `task_da62b5b6fa64` / `ctx_4f20e7c2df98` | `9d79994` | gpt-6.2-sol | `6c06159` |
| search-fixtures（実辞書の追試） | `task_2120037222e3` / `ctx_21822a40ae53` | `2be03e3` | gpt-6.1-terra | `2cdad04` |

統合後に親2段と直接リンクの比較、範囲外の中間文書、MCP委任の失効、両DBの公開入口、2辞書でのBook検索を照合した。WASMとネイティブで経路係数に丸め差が出たため、対数・指数の実装を揃えて完全一致を再確認した。タグ付与の一括読出しにはDB側にも件数上限を適用した。Graphify 0.9.61でコードグラフを再生成し、検索経路の関数とソース位置を照合した。ルートのCargo.tomlは既存の抽出器で0ノードとなるため、依存解決はCargoのロック付きビルドでも確認した。

## 左ナビの選択と文書ツリーの一括移動（2026年12月3日）

Run `run_6a7e4dd020c0`。設計と受入データの基点は `ddb9ceec5676396c7fe2571e87da621f1c75e140`、並行実装の基点は共有契約を含む `417e7df09173cfbf4be528f45728b2f5ecddcd9f`。統合レビューとログ照合は `8ef8201844413b9e58056c66c6c486933d0ec4a5` を参照した。[選択と一括移動の契約](tree-selection.md)

| 担当 | 子Worktree | Task / 初回Dispatch | 指定・実効モデル | 成果 → 統合 |
| --- | --- | --- | --- | --- |
| 設計と共有契約 | v3-tree-selection-design | `task_5ce018a1ea12` / `ctx_52038035e08f` | GPT-6.2-Astra high | `cbb9772` → `417e7df` |
| JSON受入データ | v3-tree-selection-fixtures | `task_07af09bc3dd7` / `ctx_a429d4b3b5da` | GPT-6.1-Terra medium | `e25384a` → `56aa3ba` |
| 画面と操作 | v3-tree-selection-web | `task_c2737cc0a371` / 非対話 | GPT-6.2-Sol high | `527afbc` → `9204499` |
| 移動API・保存・WASM | v3-tree-selection-store | `task_748bfd96928d` / 非対話 | GPT-6.2-Sol high | `83c6437` → `1fb6aa3` |
| 統合レビュー | v3-tree-selection-review | `task_e4fbc97010d7` / 非対話 | GPT-6.2-Astra high | 行への操作説明の関連付けを指摘し、親が `2df3309` で反映 |
| 試験ログの照合 | v3-tree-selection-results | `task_78765bce8081` / 非対話 | GPT-6.1-Terra medium | JSONの4例と両DBの成否、Web・Rust・WASMのログを照合 |

最初の2件はOrca端末の入力欄に指示が残ったため、停止を確認してから同じ子Worktreeとモデルを `codex exec` で起動した。画面・保存担当も構造化チャットのDispatch割り当てを受け付けなかったため、Orcaが作成した子Worktreeで非対話実行した。各実行のモデルと推論強度は記録で照合した。画面担当は検証後にプロセスが終了し、親が差分を確認して子Worktreeにコミットを作成した。Taskの受け入れは6件ともOrcaに記録した。

- Chromiumのブラウザ試験はFjallとPostgreSQLで各88件が通過した。回帰試験は実行が終了した時点で成功ログのあった139件を照合し、残りのPostgreSQL試験11件を再実行した。操作説明の反映後は、`d724f96320660565214e571c9d75cae9dbb4e448` で関連するブラウザ試験28件が通過した。タッチ操作はChromiumのタッチエミュレーションで確認した。
- Web単体試験124件、Rustワークスペース試験148件、WASM往復および本番ビルドが成功した。Rustの既定除外11件のうち、この機能のPostgreSQL保存試験は保存担当の一時DBで個別に実行し、再オープン後の状態まで確認した。
- Graphify 0.9.61で3,707ノードと9,604エッジを生成し、選択・ドロップ位置・保存のソース位置を照合した。ルートの `Cargo.toml` は従来どおり抽出器がノードを生成しなかった。

## 本文編集ツールバーとSSDF v3（2026年12月3日）

Run `run_32242af1e15c`。設計の基点は `181df3241b8de2e9b78e51d57cf44ecb27e4d027`、並行実装の基点は4タブの有効条件を確定した `8dfd951ab713f2f1b11332c70ac12880633bcd99`。親がRustの保存形式と両DBの結合試験を担当した。[タブ定義と保存形式](editor.md#本文編集のリボン)

| 担当・子Worktree | Task / Dispatch | 指定・実効モデル | 成果 |
| --- | --- | --- | --- |
| 共有契約・toolbar-contract | `task_bdd153a4ae41` / `ctx_ab5a64fcc905`、訂正 `task_33f9139edcc6` / `ctx_c96c135fc97d` | GPT-6.2-Astra max（訂正は同じWorker） | `ea7e240`、`8dfd951` |
| ツールバー・toolbar-ui | `task_d36aa53f3a52` / `ctx_2141ffa5d6aa` | GPT-6.2-Sol high | `8053109` → `a392870` |
| 本文書式・toolbar-marks | `task_cd5e6ee0b887` / `ctx_c2790eba3606` | GPT-6.2-Sol high | `e1817c2` → `7419fb4` |
| JSONと追加例・toolbar-config | `task_dd0b24b56b7b` / `ctx_fe27de17001f` | GPT-6.1-Terra high | `c774963` → `93db016` |
| 統合レビュー・toolbar-audit | `task_fb48863323c6` / `ctx_d2287b2d5fc6` | GPT-6.2-Sol xhigh | `a392870b969697be5d6e878345d511f599016cbb` を検証 |

レビューで再現した追加タブのEndキー試験を `3712112` で修正し、表から出た際に戻り先タブが画面外に残るケースを `f7ff88b` で修正した。結合試験で文書情報を展開すると本文がフッターのボタンに重なることを確認し、`ca36b34` で上下余白をスクロール領域の内側に移した。

## 文書の外部API

Run ID `run_73eb976fe3ce`。SSDF v4の作業状態を `65b5312` に保存し、HTTP・MCPの共通契約 `6ec2e0c` から10担当で実装した。親が公開ルーターとMCP通信を統合し、別の子Worktreeで文書操作とOAuthの監査を行った。各子Worktreeの名前は `extapi-担当ID`。モデルと推論強度は起動時の指定と実効値が一致した。

| 担当（ID） | Task | Dispatch | 基点 | モデル・強度 | 成果 |
| --- | --- | --- | --- | --- | --- |
| 個人トークン（auth） | task_155d6df7ee55 | ctx_3f8813afd840 | 6ec2e0c | gpt-6.2-astra high | ba1156c |
| 権威側の取得（docs） | task_f28d6768da20 | ctx_5e268a6e89b3 | 6ec2e0c | gpt-6.2-sol high | 2b547d7 |
| SSDFノードと出力（ssdf） | task_8fa84317a8fe | ctx_d32b69e4c289 | 6ec2e0c | gpt-6.2-sol high | 277c23b |
| 検索順位・ノード（search） | task_423d838fdbb0 | ctx_19e5a313d23a | 6ec2e0c | gpt-6.2-sol high | 8578c2d |
| 原子的な編集（write） | task_192610abd413 | ctx_acf6069985c8 | 6ec2e0c | gpt-6.2-astra high | 9504bd6 |
| ハンドルと配信（content） | task_f17727de7b4c | ctx_b9f789e33c63 | 6ec2e0c | gpt-6.2-astra high | 536b38d |
| OAuthとCIMD（oauth） | task_f820da1df16b | ctx_f033cb4879da | 6ec2e0c | gpt-6.2-astra high | 0a4d100 |
| オプション画面（web） | task_3af59d59e26c | ctx_f425f6fe5d10 | 6ec2e0c | gpt-6.2-sol high | 54226b7 |
| HTTPS検証CLI（cli） | task_f5e5dd96a8e7 | ctx_ec9eba9cc62a | 6ec2e0c | gpt-6.2-sol high | 6fa5ee2 |
| 両DBの結合試験（e2e） | task_6e0797987aa4 | ctx_a16b47ceae7a | 6ec2e0c | gpt-6.2-sol high | 77ec162 |
| 文書API監査（audit） | task_7f4a1668b6de | ctx_0f344c573a94 | b7054e9 | gpt-6.2-astra high | 文書操作の監査報告 |
| 認可・通信の監査（oauth-audit） | task_fcdc860d18ec | ctx_6d57cd92be27 | 326b87c | gpt-6.2-astra high | 認可・通信の監査報告 |
| 同時再送の修正（pg-review） | task_c1bccf1c8376 | ctx_8669b9dc825c | 326b87c | gpt-6.2-sol high | 440d974 |
| 読み取り中の失効（read-guards） | task_e16b9992027a | ctx_32386504b3bd | e9f2fc8 | gpt-6.2-astra high | 2dcb701 |
| 書き込み応答の上限（receipts） | task_29d9e83bd191 | ctx_c44ebca9c589 | e9f2fc8 | gpt-6.2-sol high | e774be8 |
| CIMDの権限・キャッシュ（oauth-policy） | task_b0c9e7937471 | ctx_3db0081f9e55 | e9f2fc8 | gpt-6.2-astra high | 017bafe |
| 所有者による接続解除（oauth-account） | task_534c891cecb4 | ctx_de172d1807d1 | e9f2fc8 | gpt-6.2-astra high | a3615f8 |
| トークン一覧のページング（pat-pages） | task_be1078e2c81b | ctx_88280ae3d858 | e9f2fc8 | gpt-6.2-sol high | c2dc9d0 |

両監査の指摘を受けて、取得結果を返す時点での資格情報・期限・カタログ世代の照合、外部応答のサイズ検証、Book委任時のWorkshop識別子の除外、CIMDの権限・期限・戻り先の検証を追加した。公開MCPの本文上限は128 KiB。PostgreSQLで同じPage作成要求が同時に届いた場合も、版を照合して同じ保存結果を返す。検証の再現手順は[公開HTTPS入口の検証](verify-external-api.md)を参照。

統合後の検証ではRustのワークスペース試験224件、Web単体試験152件、Fjall・PostgreSQLの公開HTTPSブラウザー試験58件が成功した。通常は個別に起動するPostgreSQL契約試験7件と実辞書試験2件、Chromiumでのネイティブ検索とWASM検索の一致も確認した。公開CIMDは両DBで初回取得から接続解除まで実行した。Rustの整形チェック、Clippyの警告をエラーとして扱うチェック、Webの本番ビルドも通過した。

## 外部APIからの文書の周辺関係取得

Run ID `run_d86b67df2459`。外部APIの統合コミット `f62acde` に共通の関係種別、明示リンク型と通信契約を追加し、`14d7525` から6つの子Worktreeに分担した。担当ごとのブランチは `ruschi/relnav-担当ID`、統合先は `ruschi/relations-integration`。指定したモデルと推論強度は全担当で起動時の実効値と一致した。

| 担当（ID） | Task | Dispatch | モデル・強度 | 成果 |
| --- | --- | --- | --- | --- |
| SSDF v5と編集・下書き（ssdf） | task_412434028a18 | ctx_55e0911cc3d9 | gpt-6.2-sol high | a23c626 |
| 版照合と明示リンク更新（writes） | task_ce4bee681b99 | ctx_b837851a2d0a | gpt-6.2-astra high | 85d82d2 |
| ローカルリンクの索引（index） | task_88d1a8e9af06 | ctx_9b56d556b269 | gpt-6.2-astra high | c8e821c |
| 権威側の関係取得（reads） | task_190d4629e63f | ctx_1cdbe516eb91 | gpt-6.2-astra high | 163dd78 |
| ハンドル・REST・MCP（content） | task_15f51d8488b0 | ctx_6ce107ba2f51 | gpt-6.2-sol high | 25b1de9 |
| 公開HTTPSの結合試験（e2e） | task_9209d7cb9ac8 | ctx_aaf4ad5faf0b | gpt-6.2-sol high | 63c808c |

親はOpenAPI、利用例、HTTPS検証CLIを更新した。タイトル・タグ・概要のみの更新では、保存済みSSDFの本体を展開せずに本文の索引を保持する。公開APIでのタグを介した往復、可視範囲、リンクの両方向、ハンドルの再利用の例は[周辺関係の取得](external-api.md#周辺関係の取得)を参照。

統合後、Rustのワークスペース試験245件、専用PostgreSQLの契約試験7件、実辞書を使う試験2件、Web単体試験154件が通過した。Rust・WASM・ProseMirror間では既存の7本文、結合表、v5の明示リンクを往復し、保存要求のバイト一致を確認した。Rustの整形とClippy、Webの本番ビルドも通過した。

公開HTTPSでは外部API、オプション画面、エディタの3スイートをFjallとPostgreSQLで実行した。初回に、上下分割のレイアウトが確定する前にスクロール量を測る画面試験が1件失敗した。サイズ変更後にスクロール可能になるまで待つ形に直し、全72件が通過した。両DBで配信サーバーの再起動後もリンク元とリンク先が同じハンドルで取得できた。

主作業ツリーに今回の差分を適用し、ソースと文書が統合ブランチと一致することを照合した。Graphifyは各作業ツリーで更新し、両方で5,286ノードと13,714辺が一致した。ルートの `Cargo.toml` はワークスペース設定のみで、抽出シンボルは0件だった。

## 複数ホップの周辺関係取得

Run `run_5bc330e95b3f` では、HTTP検証画面を含む版 `e3be4a3` を基点とし、整数と範囲の共通型を `d3098ad` で確定した。統合ブランチは `ruschi/hops-integration`。親が担当した設定の読み込みと生成は `6a71c83`。子worktreeは表の担当名に対応し、各Workerの指定モデル・推論強度は起動時の実効値と一致した。

| 担当・子worktree | Task | Dispatch | モデル・強度 | 成果コミット |
| --- | --- | --- | --- | --- |
| 権威サーバーの探索・カーソル（hops-authority） | task_ce1303fc7ea5 | ctx_9d444cce88bc | gpt-6.2-astra high | 8316d46 |
| REST・MCP（hops-public） | task_5ad98694cc3b | ctx_73ef38812ac1 | gpt-6.2-sol high | 0dfa05b |
| HTTP検証画面・OpenAPI・文書（hops-webdocs） | task_94ff1e7ee681 | ctx_a95c0a27d938 | gpt-6.2-sol medium | 378fb9b |

FjallとPostgreSQLの専用インスタンスで、範囲指定・循環と近道・不可視の中継先・祖先と子孫のページ送り・設定上限2と12を検証した。初回の通し試験では、先頭が `-` の有効なハンドルを検証CLIがオプションとして扱う不具合を検出した。引数処理と回帰試験を `e498038` で追加し、外部APIとHTTP検証画面の全32件が再実行で通過した。

Rustのワークスペース試験258件、追加のPostgreSQL契約試験7件と辞書試験2件、Web単体試験157件が通過した。Rustの整形とClippy、Webの本番ビルドも確認した。[REST・MCPの指定例](external-api.md#距離を指定する) · [設定上限の変更](config.md#周辺関係の探索距離を変更する)

## ユーザオプションのツリーと連携管理

Run `run_4a8337078455`。既存の作業ツリーを記録した `3c2ceb7` に、連携管理APIと検証方式の契約を追加した。3つの外部Codex Workerは共通の基点 `73236498a16eccd1aa9532c1ef0ec5af747bffa5` から別々の子worktreeで実装した。指定と実効のモデル・推論強度は各担当で一致し、3件とも完了した。

| 担当・子worktree | Task / Dispatch | モデル・強度 | 成果 → 統合 |
| --- | --- | --- | --- |
| アカウントの連携レコードと失効・settings-tree-data | task_f800e6042098 / ctx_04107a43a96b | gpt-6.2-astra high | f35f6b9・db6744d → 6f298ab・29f88cb |
| 設定ツリーとPATの権限・settings-tree-screen | task_52daf399f154 / ctx_3badb6db0f56 | gpt-6.2-astra high | a3f973d・f5a845c → 1ce11dc・48fe86e |
| HTTP・MCP検証・settings-tree-verifier | task_1f0e2a4c76de / ctx_4ad3d7f69715 | gpt-6.2-sol high | 22994f1 → 0ad8133 |

親がTOML設定と配信、MCPのツール一覧のページ送り、PostgreSQLでのOAuth失効試験、両DBのHTTPS受入試験を統合した。実装版は `3c92f5b`。390px幅の画面でも設定ウィンドウを操作でき、ダイアログ本体の表示幅・スクロール幅はともに372pxだった。[操作と保存仕様](account-options.md)

Rustのワークスペース試験264件、専用スキーマでの追加PostgreSQL試験9件、Web単体試験163件が通過した。FjallとPostgreSQLを使ったブラウザー試験は246件が通過し、公開OAuthクライアントのメタデータURLを必要とする2件は未設定のためスキップした。実際のHTTP・MCPリクエスト、新旧PATの切り替え、確認後に連携が増えた場合の全件失効を両DBで確認した。Graphifyは5,679ノード・15,199エッジに更新した。ワークスペースルートの `Cargo.toml` は定義ノードが0件で、追加したRust・TypeScript・試験ファイルのノードを確認した。

## MCPの文書索引と閲覧セッション

Run `run_ea7cb071d0af`。SousARC v0.2の見出し索引と既存のv0.3外部APIを調査し、主作業ツリーを記録した `dfae641` から `ruschi/browse-integration` を作成した。9つの外部Codex Workerが共通契約 `10460d4e63aea223bb7bf5f319fb25b3636b2c68` を基点に子worktreeで実装を完了した。各Workerの実効モデル・推論強度は起動時の指定に一致した。

| 担当・子worktree | Task / Dispatch | モデル・強度 | 成果 → 統合 |
| --- | --- | --- | --- |
| rmcpのStreamable HTTPと短期委任・browse-sdk | task_9991dd6005cc / ctx_762858bdaad9 | gpt-6.2-astra high | 675ab0e → c54a2a9 |
| SSDFの見出しと平文出力・browse-outline | task_3b1d74961d7e / ctx_dc8ccdbe8d9b | gpt-6.2-sol high | b903c91 → 883527f |
| PATの命名・発行・セッション権限・browse-grants | task_6c2bd7d651b5 / ctx_461791929067 | gpt-6.2-sol high | 7ad0199 → 493e962 |
| 権威側の現在地・履歴・期限管理・browse-sessions | task_5d88724d16b6 / ctx_1ed8d1ef383b | gpt-6.2-astra high | e50bb06 → 4bf53fd |
| 検索範囲と直属の子Page・browse-scope | task_79818b788361 / ctx_75640b00f0c6 | gpt-6.2-sol high | 34a20dd → 11d4847 |
| 公開RESTの閲覧セッション・browse-gateway | task_0387a4053f70 / ctx_2255f55ba97b | gpt-6.2-astra high | 39c689a → a16db45 |
| MCPのツールと出力形式・browse-tools | task_d0476a34fb28 / ctx_ec4198f57acb | gpt-6.2-astra high | 53774da → 1d8f4b9 |
| 発行画面・HTTP/MCP検証画面・browse-web | task_db7b92e49812 / ctx_12f37559d9a8 | gpt-6.2-sol high | 6977f29 → a5149de |
| 公開HTTPSの受入試験・browse-https | task_475ccbadea35 / ctx_5add1c292115 | gpt-6.2-astra high | 41d3231 → 2ee3ee8 |

親がRESTとMCPの読み取り処理、公開Hostの引き渡し、OpenAPIと利用手順を統合した。MCPの整形に成功した時点で閲覧期限を更新し、混合出力では実際に読んだ文書のUUID・ハンドル・版を返す。索引は該当する見出しを数えながら1ページ分のタイトルとリンクだけを確保し、見出しUUIDでの節取得は一致した節で探索を終える。実装版は `d8e4f70`。[文書索引と閲覧セッション](browsing.md) · [外部API定義](external-api.openapi.json)

統合版でRustのワークスペース試験295件、専用PostgreSQLの契約試験10件、実辞書を使う試験2件、Web単体試験167件が通過した。Rustの整形・Clippy、Webの本番ビルド、Rust・WASM・ProseMirror間の往復を確認した。FjallとPostgreSQLの公開HTTPS試験は全260件のうち258件が通過した。公開OAuthクライアントのメタデータURLが未設定のため、CIMD試験2件をスキップした。索引のメモリ使用量を抑えた版でも、閲覧セッションと索引の公開HTTPS試験10件を両DBで再実行した。

主作業ツリーで差分適用前に既存ファイルを基点と照合し、適用後に今回のソース・文書が統合ブランチと一致することを確認した。両worktreeで個別に更新したGraphifyのノード6,190件と辺16,572件が一致した。ルートの `Cargo.toml` はワークスペース設定のみで抽出シンボルは0件だった。

## 文書編集の改行・本文メニュー・リボン

Run `run_ba5ed4a6b51f`。既存の編集機能を含む `46f4b4d` と主作業ツリーの対象ファイルを照合し、`ruschi/editor-ux-integration` で改行・行列操作・リボンの共通仕様を確定した。各担当は共通の基点 `38d3b14bdb17261230f797eaa16f9c7a158eb039` から専用の子worktreeで作業した。下表のモデルと推論強度は指定と実効値が一致した。

| 担当・子worktree | Task / Dispatch | モデル・強度 | 成果 → 統合 |
| --- | --- | --- | --- |
| SSDF・閲覧・改行の往復（editor-ux-breaks） | task_04c9ebb5d8a4 / ctx_c2634c19c9e7 | gpt-6.2-astra high | 5d4b4bf → 4b87aa6 |
| Enter・Markdown入力（editor-ux-input） | task_e3cc796f1eea / ctx_d1ae30845ab9 | gpt-6.2-astra high | d97786e → 9af18e4 |
| 本文メニュー・クリップボード（editor-ux-menu） | task_0ac30263ea1a / ctx_3ae39759ba4a | gpt-6.2-astra high | 178da15 → 7de420e |
| 表のハイライト・行列操作（editor-ux-table） | task_9f72f57c19d8 / ctx_e944f92e59a3 | gpt-6.2-astra high | ff1ae35 → 740cc70 |
| 打消・リボンのキー操作（editor-ux-ribbon） | task_66e2091f725f / ctx_aef3f1c5d50f | gpt-6.2-sol high | 9f2868e → ec6ff1c |

親が切り取り前のヘッダ境界検査を `11d1a9b` で共有し、本文への接続とブラウザ試験を `1c9da90` で追加した。`188aca5` では最後の行を切り取った表への右クリック貼り付けと、ブロック全体の選択からEnterで続きを書く操作を確認した。[編集の仕様とキー割り当て](editor.md#本文の入力とコピー)

統合版でWeb単体206件、SSDFのRust試験45件、Fjall・PostgreSQLを使った編集画面とコンテキストメニューのブラウザ試験78件が通過した。書式付き範囲の内側と外側を右クリックした場合の選択も両DBで確認した。型検査、本番ビルド、既存7本文・結合表・v5リンクのRust・WASM・ProseMirror間の往復が通過した。主作業ツリーでも本番ビルドと新規5操作のブラウザ試験を両DBで実行した。

## ローカルmasterへの統合（2026年12月9日）

Run `run_defa6b10cb65`。比較元のmasterは `9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d`。実装ブランチの189コミットと、`ruschi/editor-ux-integration` の先端 `228528829213ba8743589ce178fb1471e1c4d99f` までの追加44コミットを引き継いだ。親が新しいworktreeで作業元と全パス・内容・実行属性を照合し、MCP機能試験の追加1件と既存ファイルの変更13件を保存した。Graphifyの共有2ファイルは統合後のソースから生成した。

4つの外部Codex Workerが、それぞれ独立したスレッド・子worktreeで、共通の基点 `4eb1e50a1b72db1e4e87cc251d9739597af61892` から作業した。モデルと推論強度の指定値と実効値は全Dispatchで一致した。

| 担当・子worktree | Task / Dispatch | モデル・強度 | 受け入れた成果 |
| --- | --- | --- | --- |
| 差分・文書 `master-merge-audit` | `task_5145c373ad0d` / `ctx_c89126d182f3` | `gpt-6.2-sol` high | `bddf35fd47b3ed82b2a95df0962f15782382e8fe`。機能別の差分、試験手順、設定、公開APIとOpenAPIを照合し、文書10ファイルを修正した。 |
| Rust・保存 `master-merge-rust` | `task_964706dcd047` / `ctx_0f40e1156b45` | `gpt-6.2-astra` high | 共通基点でRust 296件、個別のPostgreSQL契約10件、実辞書3件が成功。旧SSDFの往復、両サーバーのreleaseビルドも確認した。 |
| Web・WASM・モック `master-merge-web` | `task_e240838d0595` / `ctx_51702908481c` | `gpt-6.2-sol` high | 共通基点でWeb単体213件、WASMの往復、辞書あり・なしのBook検索、モックの単体43件・ブラウザー58件が成功した。 |
| 公開HTTPS `master-merge-e2e` | `task_103229db884a` / `ctx_11d1f948a252` | `gpt-6.2-astra` high | 共通基点でMCP、外部API、編集を両DBから検証した。重点46件のうち42件成功。専用メタデータURLを使う公開CIMDの4件は条件付き。 |

親が受け入れた文書修正を統合し、同じソースSHAから両サーバーとWebをビルドして全試験を実行した。機能ごとの変更と参照先は[実装の概要](README.md)、統合版の件数と条件は[検証結果](verification.md)に記録した。

## 本文編集の水平線・ブロック境界・右クリックメニュー（2026年12月13日）

Run ID `run_e791bc5378b4`。親作業先は `doc-view_improvement`、開始時点は `d7aaeea7ce6edc59bb4e597ff77836b205822b29`。[共通仕様](wysiwyg-v6.md)と共通の型を先に確定した。子作業先はすべてローカルで、指定・実効は起動時の記録を照合した。

| Task | Task ID | Dispatch ID | 子Worktree | 基点 | 指定 | 実効 | 成果コミット |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ssdf-rule | task_e63d4fab7e11 | ctx_adcb15329e01 | wy6-ssdf-rule | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.3-astra high | gpt-6.3-astra high | 785db878d3bafcd867a3783191e5bb9ac36b4323 |
| editor-rule | task_8b5aec7cc578 | ctx_a4ccc20624dc | wy6-editor-rule | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.2-sol high | gpt-6.2-sol high | bf94a33652b0aaaf6a1e946f85c09036e3a051e9 |
| menu-core | task_77d37853ce41 | ctx_112882d868a4 | wy6-menu-core | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.2-sol high | gpt-6.2-sol high | e0cf04e8bf402aa36e089004e969f2bc77c53251 |
| reader-menu | task_cce8ed738594 | ctx_cce5decbc902 | wy6-reader-menu | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.3-astra high | gpt-6.3-astra high | fd73ca2da5c6846339c10a4f716b6ac0e62dc1e5 |
| code-block | task_d23705f122fa | ctx_a76da035cb01 | wy6-code-block | 6b94d226975bd64804af1e9e8d4cfb7ed17088e4 | gpt-6.2-sol high | gpt-6.2-sol high | 2c910e0f366721096263295d810f88fb38a68317 |
| block-cursor | task_b5b165805e96 | ctx_f123c49933ce | wy6-block-cursor | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.3-astra high | gpt-6.3-astra high | 67afdd069d6aa355e68a311fabeb514778204c85 |
| inline-edit | task_7bf3baab4107 | ctx_68ab75725fc3 | wy6-inline-edit | d0bf8331bc3570bcfa91b0e52023bbc6a1a0c118 | gpt-6.3-astra high | gpt-6.3-astra high | a65bfbc9d05c09051ecac3047612f7f4764f0c10 |
| browser-qa | task_b60cdbd89986 | ctx_d5cc45584a5c | wy6-browser-qa | ea8b0bfbfd8ffaedeabd6f4ab288133cdc82606e | gpt-6.2-sol high | gpt-6.2-sol high | 161cc99d0e7b7e12ca746cdf662a57811c916178 |

親は保存形式と編集コマンドの境界、編集対象の照合、削除確認、両DBでの再読込試験と統合を担当した。子の成果を取り込んでから、旧版の本文全置換では元の契約を維持し、v6の本文を保存した後は版を維持するよう調整した。入力イベントの重複防止は行内要素・段落で共用し、水平線のやり直し後は選択を線の直後に戻す。DOM更新後もメニューを継承するよう子要素の指定にセレクターを追加した。[検証結果](verification.md)

## WYSIWYGのTab操作（2026年12月14日）

Run ID `run_f201a74c3a2f`。親の `doc-view_improvement` で[操作仕様](editor.md#tabとshifttab)を確定した。全担当の基点は `92b5d21786820601dc163123b8561f31bb366523`。ローカルで独立した子Worktreeを作成し、起動時の指定と実効値を照合した。

| 担当・子Worktree | Task | Dispatch | 指定 | 実効 | 受け入れた成果 |
| --- | --- | --- | --- | --- | --- |
| 本文・表・リスト `wy-tab-pm` | task_fd53895e0f4a | ctx_475a108358ca | gpt-6.2-sol high | gpt-6.2-sol high | b3c56d43f7504578eec3bc5374ad67af1d995f7c |
| コードの入力・閲覧 `wy-tab-cm` | task_bd6fbed619b0 | ctx_16b13170b65b | gpt-6.3-astra high | gpt-6.3-astra high | 1873b1c645130715b8f2b38a1c450e35a3efe1b4 |
| ブラウザー試験 `wy-tab-e2e` | task_f5c672ac89b5 | ctx_5b08f728dabe | gpt-6.2-sol high | gpt-6.2-sol high | 3ba8e24e662b75dc444c02b432b3e2b38dc04a8c |

親は実画面で下書きの破棄ボタンへフォーカスが移る問題を再現した。仮統合時にProseMirror自身がEscを処理済みにすることを確認し、本文担当と退出の判定を修正した。統合後は読み上げ用の説明を追加し、設定幅2での編集・閲覧、両DBでの下書き復元と保存、3種類のブラウザーでの操作を検証した。[検証結果](verification.md)

## WYSIWYGのブロック末尾（2026年12月14日）

Run ID `run_7343d4a1c49d`。親が[ブロック末尾の操作仕様](wysiwyg-v6.md#ブロック末尾のカーソル)を確定した。Aは `df58177373d6fc7fecf02e00ea36a67b945f94ce` から開始した。親がAの結果を確認し、選択位置を求める共通処理を統合した `1721dd3a48f67d0027f2c22ac5dcf221f5d57101` からBとCを並行して開始した。

| 担当・ローカル子Worktree | Task | Dispatch | 成果コミット |
| --- | --- | --- | --- |
| A 設定と移動先の判定 `wy-end-core` | task_f2b7b52d5abb | ctx_898c4ac862bd | 1721dd3a48f67d0027f2c22ac5dcf221f5d57101 |
| B 入力と履歴 `wy-end-input` | task_58fef1e09089 | ctx_c7290ab63d14 | 3dfb04878faec0c738ccbc6e1b1f93fccfc02256 |
| C ブラウザー試験 `wy-end-browser` | task_7566e5ecb800 | ctx_89de178c2c43 | 80a997edf270b6dfdeb302d819ed37bbf3c9f89d |

全担当の起動時に指定と実効値を照合した。エージェントはどちらも Codex。モデルと推論強度は指定せず、起動結果の実効値は両方とも未記載だった。

親は変更前の画面で連続削除を再現し、保存と再読み込みの試験を追加した。仮統合で、水平線の後ろにコードだけのリストを挿入すると元のカーソルもリスト末尾へ移ることが分かった。Bが元の境界に戻す処理と回帰試験を追加した。C単独ではBの処理が必要な3件が失敗し、統合後に全13件の成功を確認した。Cの採用版は `7be394c`。各子で生成したグラフは統合版のソースから親が再生成した。[検証結果](verification.md)

## SSDFのリスト編集（2026年12月14日）

Run ID `run_106282afe900`。前回のBackspace変更を含む `7b1e0c26c9d259d3cacc6c70bbcc73498f27f32a` でA〜Cが並行調査した。親は[リストの操作仕様](editor.md#改行と削除)を `85ff5dbc1a05d79a8ed125116c1b6e8df7ab4b86` にまとめた。Dがその版で回帰試験を作り、親が共通処理とSSDFの出力試験を実装した。E〜Gは共通処理を含む `ee35a856b6f2a8754f7c6a1369c9e90213412d3c` から並行して作業した。

| 担当・ローカル子Worktree | Task | Dispatch | 調査結果または成果コミット |
|---|---|---|---|
| A 保存と出力 `wy-list-ssdf` | task_fd4b83b5ddfb | ctx_d72281545632 | 既存のSSDFで子項目を保持できることを確認 |
| B 入力経路 `wy-list-keys` | task_b4e82f649d26 | ctx_c57497913735 | 異種リストの結合と空の子リストへのTabの問題を再現 |
| C 試験調査 `wy-list-cases` | task_e3caad7d14d1 | ctx_58d9ee18eef0 | 旧仕様に依存する単体4件と保存試験1件を特定 |
| D 木構造の試験 `wy-list-tree` | task_e92f2fff73aa | ctx_44414f999d98 | `874c697645d93b22d41b198201b82b7408a939d2` |
| E 改行と削除 `wy-list-input` | task_1b32bdf8329d | ctx_f1ad529eee8c | `366031afce35732f32c1b4090c873a8dc266cb67` |
| F 深さ変更と貼り付け `wy-list-tab` | task_3be84bad9744 | ctx_e0fcfbdc6835 | `17b962b1c150f08e0e7aa742c4b986cbd266ff4b` |
| G 連続操作とブラウザー `wy-list-matrix` | task_d03eb19ae10f | ctx_6bdb9676eada | `b3fee31148db403c74f6fb03e1cbdc5d7d75ba44` |

全担当で指定・実効エージェントはCodex。モデルと推論強度は既定設定を使用し、起動結果の実効値は未記載だった。Dの試験を統合した `214d0406f5a68be1e95279a4ff1ebad1e07d0671` で、先頭からの同種の昇格では外側のキーを保持すると決め、Gに連絡した。親はやり直し時のカーソル復元、保存後の照合、グラフの再生成を担当した。全担当の結果を[統合版で検証](verification.md)した。

## WYSIWYGの表編集メニュー（2026年12月16日）

Run `run_d685129f1891`。前回の表内移動とハイライトを含む作業状態を統合用のWorktreeに保存し、親が[表の操作仕様](editor.md#右クリックメニューと表の操作)と前後を指定する型を確定した。全担当がローカルの子Worktreeで基点 `bed754e2a95f6e0540914b6d9df2c4a6367cc949` から並行して作業した。

| 担当・子Worktree | Task | Dispatch | 成果コミット |
| --- | --- | --- | --- |
| A 表メニュー `wy-table-menu` | `task_687cd9bd94dc` | `ctx_f7e110bc996d` | `f265eb61cab3628b468642e42419ff9d35d0112d` |
| B 選択位置と表操作 `wy-table-edit` | `task_36e6b7d0aff8` | `ctx_ee4e4a47053b` | `fbeb1c99a01ba90d1eff8a966280cffc2439251d` |
| C ブラウザー試験 `wy-table-browser` | `task_579606f08267` | `ctx_184b8052b706` | `d8d4a7b2ee49a786e8ec3a64b1090108db018e34` |

3担当ともCodexの既定設定で起動した。起動応答ではモデルと推論強度の実効値は未記載で、稼働中の一覧では全員 `codex/gpt-6.3-astra` と表示された。

親がB、A、Cの順に統合した。表題や表全体からの追加でも結合セルが伸びる場合があったため、リボンとメニューで行・列を作る処理を共用し、結合をまたぐ操作を中止する試験を加えた。統合版 `c364f3aeecbaf1892587c2030eed3efe4b7b0523` で[検証](verification.md#wysiwygの表編集メニュー2026年12月16日)し、各作業先のソースからコードグラフを再生成した。

## WYSIWYGのセル範囲のドラッグ（2026年12月16日）

Run `run_579a0069e482`。親が実際のマウス操作で移動と複製を再現し、選択と試験の調査結果を照合した。前回の表編集メニューを含む版に[セル範囲の操作仕様](editor.md#右クリックメニューと表の操作)を加え、基点 `30340aae103829d3bc6952ae378c23b985de20ed` から各担当がローカルの子Worktreeで並行作業した。

| 担当・子Worktree | Task | Dispatch | 成果コミット |
| --- | --- | --- | --- |
| A ドラッグ制御 `wy-drag-guard` | `task_5e21fad33242` | `ctx_8ffbf5716ee6` | `f48c307aa9512d698175bd6f06d348907e44d167` |
| B 単体試験 `wy-drag-unit` | `task_6c26bf9cf1db` | `ctx_53e6e25db3a7` | `b0d8ae519de55941916d9cb8c524c461f0d71b8c` |
| C マウス操作試験 `wy-drag-mouse` | `task_5bd3e2ec2e5e` | `ctx_76b06a97eff5` | `036df31cf2af229ddd0cc251855479f000a9f200` |

全担当ともCodexの既定設定を使用した。起動応答にはモデルと推論強度の実効値がなく、稼働中の一覧では3名とも `codex/gpt-6.3-astra` と表示された。

親はB、C、Aの順に統合した。編集欄の外でボタンを離す場合の試験を追加し、編集欄がフォーカスを失ったときとポインター操作が中断されたときにも選択の制限を解除した。統合版 `c02cebc` で[検証](verification.md#wysiwygのセル範囲のドラッグ2026年12月16日)し、各作業先のコードグラフを再生成した。

## WYSIWYGの座標とセルの再選択（2026年12月16日）

Run `run_3850f913af0e`。親が前回のドラッグ制御までを含む版で再選択の失敗を再現し、[選択範囲の仕様](editor.md#右クリックメニューと表の操作)を確定した。セルの特定、選択範囲に含まれる結合セルの判定、選択文字の表示矩形の判定を共有し、基点 `5bd6c7d3aa5f4b34ffcf06bdae72d7f1ad5bde6a` から4担当がローカルの子Worktreeで並行作業した。

| 担当・子Worktree | Task | Dispatch | Codexモデル | 成果コミット |
| --- | --- | --- | --- | --- |
| A セルのドラッグとスクロール `wy-coord-gesture` | `task_49e8e3f94a33` | `ctx_e37fc997a019` | `gpt-6.3-astra` | `66d63835fa99abc16df3059b8f01557b06940d0c` |
| B 書式とリンク `wy-coord-marks` | `task_5502cae4843d` | `ctx_357e47645066` | `gpt-6.2-sol` | `ebd01d1767954b53982bf93cd4c91acf3bd58406` |
| C 文字選択とコードの折り返し `wy-coord-text` | `task_ac261173f0e2` | `ctx_3083b2ab1597` | `gpt-6.2-sol` | `f0e3db262ce1f727e869b9734bc034bfeb954cdc` |
| D ブロックの余白 `wy-coord-gaps` | `task_0562801cd68a` | `ctx_7bc2c37a03e3` | `gpt-6.2-sol` | `99d808ea70ac8d571bde7cb642dcc18b9453ba64` |

推論強度は全員 `high`。起動結果でエージェント・モデル・推論強度の指定値と実効値が一致した。親はB、D、C、Aの順にコードと試験を統合した。コードブロックから表へ移ったときのフォーカス、ブラウザーの選択変更通知より先に開いたメニュー、横並びの余白、選択セルの判定の重複を修正した。統合版 `f94e018ad703ea438e9ab90daa293e8d55ba301d` で[再選択から保存までを検証](verification.md#wysiwygの座標とセルの再選択2026年12月16日)した。各作業先でソースからコードグラフを更新した。
