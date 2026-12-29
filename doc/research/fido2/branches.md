# ブランチ比較と統合手順

[事前調査の結論](README.md) ・ [実装箇所](integration.md) ・ [回帰試験](verification.md)

**FIDO2 のために先に取り込む必要のある別ブランチは見つからなかった。** 基点の認証実装を使い、進行中のエディタ改修とは独立して進められる。共有する登録画面と試験用の登録手順が主な接点になる。旧統合ブランチには同名の画面や依存定義の古い変更もあるため、一括での取り込みは勧めない。

## 比較した範囲

2026年12月28日 JST、調査開始時の `TunamayoDX4/SousARC-v0.3へのFIDO2物理セキュリティキーサポートの追加` の基点 `14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75` を以下 B とする。ローカル75参照と取得済みのリモート追跡2参照を調べた。調査用に新設した5本、他の作業ツリーの未コミット変更は含めない。外部への fetch、checkout、実マージは行っていない。

| B との関係 | 参照数 | 異なる先端数 | 仮想マージの結果 |
| --- | ---: | ---: | --- |
| 同じコミット | 6 | 1 | 本ブランチ、`master`、`origin/master`、`ribbon-2529-a1` から `a3`。 |
| 先端が B の祖先 | 21 | 17 | B に取り込み済み。別途マージする差分はない。 |
| B の先に進んでいる | 10 | 8 | 8件とも B から fast-forward 可能。 |
| 共通祖先から双方が分岐 | 40 | 40 | 6件は自動統合でき、結果のツリーはすべて B と同じ。34件は競合し、うち4件は共有グラフだけで競合。 |
| 合計 | **77** | **66** | B に含まれない48先端を試し、14件は競合なし、34件は競合あり。 |

「競合」は B と各先端を個別に組み合わせて Git が報告したパスである。過去の変更も含む。将来の FIDO2 実装の競合件数や、各先端同士の相互互換性を示す値ではない。

**今回の文書の統合確認**　B に調査書6ファイルと文書目次の変更だけを加えたツリーでも、同じ48先端を再確認した。競合したパスの集合は全件で変わらなかった。先行8先端との統合結果を各先端と比べると、差分はこの Markdown 7ファイルだけだった。

## 影響の大きい差分

### エディタ改修と試験の共通部分

`TunamayoDX4/エディタのデザイン改修`（`2c7f7c91c`）は B から13コミット先。変更22パスは `web/src/editor/` 10、Web 試験6、実装文書4、コードグラフ2。`function-selector-e2e`、`function-selector-review`、`ribbon-2529-b1` から `b4` と `c1` から `c3` を含め、先行10参照に認証本体、RP 設定、依存定義、認証試験の共通ファイルへの直接変更はない。

ただし、`2c7f7c91c:web/tests/e2e/ribbon-layout.spec.ts` 1–10行は `library` を経由する。そこで使う[試験の登録手順](../../../web/tests/e2e/editor-library.ts#L29-L53)は B と同一で、ラジオボタン「パスキー」を完全一致で探し、「認証器を登録」を押す。**従来の選択肢と操作順を維持し、外付け用を追加する。** 既存の[仮想認証器](../../../web/tests/e2e/auth-helpers.ts#L24-L32)を使う編集画面の試験も実行する。既存の共通手順すべてを外付け専用に変えると通常のパスキーの回帰を見落とす。

### 旧統合ブランチ

| 先端 | B 側 / 相手側だけのコミット数 | 競合パス数 | FIDO2 に関係する判断 |
| --- | ---: | ---: | --- |
| `ruschi/external-api-integration`（`f62acde`） | 636 / 54 | 121 | `Cargo.lock`、`crates/auth/Cargo.toml`、外部 API、OAuth、設定画面、試験環境等。相手の `Cargo.lock` 4353–4354行も `webauthn-rs` は 0.5.5。FIDO2 のための依存更新は得られない。 |
| `ruschi/relations-integration`（`7a36525`） | 636 / 70 | 132 | 上記の16コミット先。設定 UI、`api.ts`、外部 API 等の競合を含む。 |
| `ruschi/hops-integration`（`e0af6c9`） | 636 / 84 | 136 | さらに14コミット先。`editor-library.ts` も競合。上記3件は共通祖先 `9b250527` からの連続した履歴。 |
| `ruschi/window-widget-integrated`（`a565780`） | 700 / 19 | 36 | `Account.tsx`、`UserOptions.tsx`、設定 CSS、`editor-library.ts`、`options.spec.ts`、`ui.spec.ts`、認証文書が競合。 |
| `orca/tag-registration-integrated`（`ad5704f`） | 700 / 5 | 44 | 同じ共通祖先 `245ad79f` からの変更。上記の画面・試験・文書も競合。 |
| `codex/mockup-review-*` の4件 | 826 / 1–9 | 17–30 | 過去のモック。`64169e9` は `doc/README.md` も競合。現行の認証画面は `web/src/auth/` にある。 |

差分一覧だけで上書き対象を決めない。例えば `a565780:web/src/auth/UserOptions.tsx` 9–16行の旧画面は2分類で、B の[設定ナビゲーション、再認証、追加](../../../web/src/auth/UserOptions.tsx#L26-L35)と異なる。一方で `a565780` と `ad5704f` の `crates/auth/src/flows.rs`、`web/src/auth/AuthenticatorForms.tsx`、`web/tests/e2e/auth-helpers.ts` は共通祖先から変更があるものの、両先端の内容は B と一致した。

その他、`mcp-lazy-verifier` は設定ナビゲーションとトークン画面を変更し、外部 API 試験とグラフで競合する。`batch-8daa-b/d/e/f`、`verify-750b-a/b` は分岐しているが仮想マージ後に B との差分がなかった。関数実装の `bd3ea42` は B の第2親、リモート追跡の `848e872` も祖先である。

## 将来の統合順

1. 実装開始時に最新の基点と対象の先端を取り直す。今回、B にない48先端の共通祖先からの差分に `crates/auth/src/challenges.rs`、`records.rs`（同ディレクトリ）、`crates/auth/src/config.rs`、`crates/config/src/auth.rs`、`web/src/auth/passkey.ts`、`web/package.json`、`web/package-lock.json` の変更はなかった。
2. 先に [WebAuthn で許可する鍵と旧鍵の移行](rust.md)を確定する。保存型と HTTP 契約を維持し、登録・認証の両方に検証を入れる。依存ロックや設定の変更は必要性を個別に判断する。
3. [画面側の選択と取消し](integration.md#画面とブラウザー処理)を追加する。`Account.tsx`、`UserOptions.tsx`、`AuthenticatorForms.tsx`、共通の試験手順を同時に見直す。外部 API、復旧後の世代、編集開始時の登録まで回帰確認する。
4. ソースが競合したら先に解消し、統合先のコードで `graphify update .` を行う。共有グラフの JSON やレポートの行を手で結合しない。今回のように Markdown だけが変わる場合は更新しない。

## 再確認方法

Git 2.53.0 で参照名と先端 SHA を固定し、同一先端をまとめた。`git merge-tree --write-tree` の生成物は一時オブジェクト領域に置き、既存のオブジェクトは代替参照した。作業ツリー、インデックス、参照を変更せずに判定できる。以下はエディタ先端について同じ比較をする例で、オブジェクトを隔離する設定は省略した。

```sh
B=14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75
T=2c7f7c91c
git for-each-ref --format='%(objectname) %(refname:short)' refs/heads refs/remotes
git rev-list --left-right --count "$B...$T"
git merge-base "$B" "$T"
git diff --name-only "$B...$T"
git merge-tree --write-tree --name-only --no-messages "$B" "$T"
```

最後のコマンドの終了値0は自動統合可能、1は競合。出力の先頭は結果のツリー ID、それ以降が競合パスである。自動統合可能な場合は `git diff --name-only "$B" <結果のツリーID>` で実質的な差分も確認できる。

<details>
<summary>調査時の全77参照と先端別の結果</summary>

ローカルの `TunamayoDX4/` 接頭辞のみ省略した。先端が同じものを1行にまとめ、コミット数は B 側 / 相手側の順とした。競合欄の「—」は B に含まれているため試行不要のもの。

| 関係 | 参照名 | 先端 | コミット数 | 競合パス数 |
| --- | --- | --- | ---: | ---: |
| 同一 | `SousARC-v0.3へのFIDO2物理セキュリティキーサポートの追加`、`ribbon-2529-a1`、`ribbon-2529-a2`、`ribbon-2529-a3`、`master`、`origin/master` | `14c4a7e83f` | 0 / 0 | — |
| 祖先 | `SousARC-v0.2の文書機能の取り込み-関数の実装` | `bd3ea42ead` | 1 / 0 | — |
| 祖先 | `audit-engine-1666`、`audit-exports-1666`、`audit-links-1666` | `a103176873` | 22 / 0 | — |
| 祖先 | `body-current-8c23`、`body-legacy-8c23`、`body-outputs-8c23` | `7b902773cb` | 88 / 0 | — |
| 祖先 | `close-doc-019c` | `4976b940d3` | 2 / 0 | — |
| 祖先 | `close-inv-019c` | `29c1ad7ecc` | 3 / 0 | — |
| 祖先 | `read-mcp-editor-defc137` | `defc13736e` | 401 / 0 | — |
| 祖先 | `verify-750b-c` | `7b88d3739f` | 50 / 0 | — |
| 祖先 | `デプロイツールの改修-機能拡充や実行ファイル-ディレクトリ構成の調査-改修` | `a79e2e37d9` | 267 / 0 | — |
| 祖先 | `文書のダウンロード-アップロード機能` | `5994869f69` | 248 / 0 | — |
| 祖先 | `audit-6523-integration` | `4c856935d9` | 21 / 0 | — |
| 祖先 | `ruschi/browse-integration` | `46f4b4dbe7` | 603 / 0 | — |
| 祖先 | `ruschi/editor-ux-integration` | `2285288292` | 592 / 0 | — |
| 祖先 | `ruschi/master-merge-candidate` | `51415f15cf` | 588 / 0 | — |
| 祖先 | `ruschi/master-merge-integration` | `77dfe2551c` | 589 / 0 | — |
| 祖先 | `ruschi/settings-tree-integration` | `5ae0ddb380` | 622 / 0 | — |
| 祖先 | `ruschi/startup-diagnostics` | `7c6cecc7f2` | 577 / 0 | — |
| 祖先 | `origin/TunamayoDX4/SousARC-v0.2の文書機能の取り込み-関数の実装` | `848e87286f` | 236 / 0 | — |
| 先行 | `function-selector-e2e` | `c25a4f4e93` | 0 / 9 | 0 |
| 先行 | `function-selector-review` | `64cb037b30` | 0 / 8 | 0 |
| 先行 | `ribbon-2529-b1` | `9baa7c6f04` | 0 / 3 | 0 |
| 先行 | `ribbon-2529-b2` | `494d73a3b0` | 0 / 2 | 0 |
| 先行 | `ribbon-2529-b3` | `2aa4681dbc` | 0 / 3 | 0 |
| 先行 | `ribbon-2529-b4` | `6d16a6036f` | 0 / 3 | 0 |
| 先行 | `ribbon-2529-c1`、`ribbon-2529-c2`、`ribbon-2529-c3` | `ed5025864a` | 0 / 6 | 0 |
| 先行 | `エディタのデザイン改修` | `2c7f7c91c7` | 0 / 13 | 0 |
| 分岐 | `anchor-editor-be48` | `4c63d5cec5` | 98 / 2 | 5 |
| 分岐 | `anchor-reader-be48` | `3cac34efe4` | 98 / 2 | 4 |
| 分岐 | `batch-8daa-a` | `c451bbca08` | 63 / 1 | 4 |
| 分岐 | `batch-8daa-b` | `317e2cbfe7` | 63 / 1 | 0 |
| 分岐 | `batch-8daa-c` | `3cd9db448e` | 63 / 1 | 2 |
| 分岐 | `batch-8daa-d` | `88715e21e6` | 58 / 1 | 0 |
| 分岐 | `batch-8daa-e` | `adb60db744` | 58 / 1 | 0 |
| 分岐 | `batch-8daa-f` | `064ed3e0d5` | 60 / 1 | 0 |
| 分岐 | `body-editor-cf1a` | `40e629dc53` | 85 / 1 | 15 |
| 分岐 | `body-names-cf1a` | `f9a1c192fd` | 85 / 2 | 7 |
| 分岐 | `body-project-cf1a` | `32877faf8a` | 85 / 1 | 5 |
| 分岐 | `check-calc-2bce` | `293a3fcd45` | 32 / 2 | 5 |
| 分岐 | `check-links-2bce` | `a8e8fe7acf` | 32 / 2 | 7 |
| 分岐 | `check-web-2bce` | `8e66a4c573` | 32 / 2 | 2（グラフのみ） |
| 分岐 | `fix-cause-acc1` | `e9b4d270af` | 17 / 2 | 3 |
| 分岐 | `fix-state-acc1` | `550f4891e9` | 17 / 2 | 4 |
| 分岐 | `fix-usage-acc1` | `ab733867e2` | 17 / 2 | 2（グラフのみ） |
| 分岐 | `mcp-book-lock` | `fb39952f55` | 376 / 2 | 2（グラフのみ） |
| 分岐 | `mcp-lazy-verifier` | `fa2d687986` | 376 / 2 | 3 |
| 分岐 | `mcp-test-colors` | `6f0c7b86f9` | 376 / 2 | 2（グラフのみ） |
| 分岐 | `qa-v14-editor-5d39` | `75399e71e9` | 73 / 1 | 3 |
| 分岐 | `qa-v14-names-5d39` | `d195b02faa` | 73 / 1 | 1 |
| 分岐 | `qa-v14-refs-5d39` | `2d492c0f46` | 73 / 1 | 1 |
| 分岐 | `sa-input-962a` | `9147551acc` | 42 / 2 | 12 |
| 分岐 | `sa-links-962a` | `c47b9743aa` | 44 / 2 | 12 |
| 分岐 | `sa-tables-962a` | `36402bc93e` | 42 / 2 | 7 |
| 分岐 | `triage-cause-6523` | `b8a155ddbc` | 21 / 1 | 1 |
| 分岐 | `triage-render-6523` | `469eaef7df` | 21 / 1 | 1 |
| 分岐 | `triage-state-6523` | `2590cc9c6c` | 21 / 1 | 1 |
| 分岐 | `verify-750b-a` | `50c883f3e8` | 50 / 1 | 0 |
| 分岐 | `verify-750b-b` | `7af8540fe1` | 50 / 1 | 0 |
| 分岐 | `codex/mockup-review-baseline-20261113T122134Z` | `ed98c1f9ad` | 826 / 1 | 27 |
| 分岐 | `codex/mockup-review-integration-20261113T122134Z` | `64169e96b0` | 826 / 9 | 30 |
| 分岐 | `codex/mockup-review-preplatform-20261113T122134Z` | `2044e9687d` | 826 / 5 | 17 |
| 分岐 | `codex/mockup-review-researched-20261113T122134Z` | `3078f32af7` | 826 / 6 | 18 |
| 分岐 | `orca/tag-registration-integrated` | `ad5704f20b` | 700 / 5 | 44 |
| 分岐 | `ruschi/external-api-integration` | `f62acde1ad` | 636 / 54 | 121 |
| 分岐 | `ruschi/hops-integration` | `e0af6c9906` | 636 / 84 | 136 |
| 分岐 | `ruschi/relations-integration` | `7a365257a7` | 636 / 70 | 132 |
| 分岐 | `ruschi/window-widget-integrated` | `a565780968` | 700 / 19 | 36 |

</details>
