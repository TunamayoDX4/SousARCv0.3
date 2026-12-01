# Orca Run 台帳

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
