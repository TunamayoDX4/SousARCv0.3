# 実装タスクと統合順

> 以下は初期実装時の担当別指示です。K04・K11〜K15 の閲覧用受渡し、許可付き複製と関連する移行手順は旧方式を対象にしています。 現行の [直接閲覧の仕様](../../../implement/logging-direct.md) と [運用手順](../../../implement/logging.md#view) を参照してください。

今回の成果は調査・設計・分担・レビュー。下記は**次の実装時**に各担当へ渡す指示である。調査時の担当と受入状況は[検証記録](verification.md)を参照。各担当は自分の変更に対応する試験を同じ成果に含める。

## 先行成果と開始順

| 段階 | 担当 | 統合前に確認すること |
| --- | --- | --- |
| 0 契約 | [K00 共通契約・統合](#k00) | 許可する型と項目、書込・監査・終了の境界、依存定義と拒否例が固定された |
| 1 基盤 | [K01 設定・起動](#k01) ・ [K02 書込・停止](#k02) ・ [K03 鍵・照会](#k03) ・ [K04 Reader](#k04) ・ [K05 逸脱検査](#k05) ・ [K06 Web・検証画面](#k06) | 安全な起動、出力、鍵・監査予約、Reader、漏洩検査、周辺診断を合成入力で独立に検証できた |
| 2 利用側 | [K07 DB](#k07) ・ [K08 認証・権限](#k08) ・ [K09 文書・画像](#k09) ・ [K10 配備診断](#k10) ・ [K11 TUI](#k11) | 両 DB、認証、文書・画像、配備・移行、TUI が基盤を使い、既存機能を維持した |
| 3 本体 | [K12 Authority](#k12) ・ [K13 Content](#k13) | 既存の危険な出力を置換し、両サーバーを別々に安全な入口から起動できた |
| 4 配布 | [K14 配布](#k14) | 各6本、署名・更新・復元、管理操作、読取用受渡し、対応版を確認できた |
| 5 統合 | [K15 結合検証](#k15) → [K16 独立レビュー](#k16) | 本番と同じ組合せで回帰試験し、独立したレビューで漏洩・欠落・誤帰属・運用上の残件を評価した |

同じ段階で編集範囲が重ならない担当を並行に置く。各段階の完了時、親は成果を検査・統合し確定 SHA を記録する。次の段階は原則その統合版から開始する。待ち時間を減らす場合でも各節の依存をすべて含む同一の検証済みコミットを基点にする。

## 共通指示

- 参照する調査基点は `3baee6554166d22441185fd2cb6553bdfbcf121c`。実装着手時の入力は親が指示書に記入する完全 SHA の `AGENTS.md`、`skills/orca-parallel-work/SKILL.md`、`doc/research/server-logging/spec/` 全体と対象コード。子の HEAD と指示が一致することを確認する。調査から差があれば現行コードを再確認し、契約への影響を親に返す。
- 必読は [README](README.md)、[出力契約](contract.md)、[禁止事項](safety.md)、[受入条件](acceptance.md)。各節の Q 番号は同表の行を指す。初期化前・破損・TRACE でも原文を出さない。Content の監査 ERROR は転記しない。上流不通で操作結果が取れなければ `unknown`。API は維持し、将来の運用 Web や未実装のアカウント操作そのものを追加しない。
- 専有範囲は各節のパスとその配下の付随試験。新規クレート名とパスは提案。共有インターフェース、全 `Cargo.toml`、`Cargo.lock`、仕様の正本、許可表の承認、統合版の Graphify 成果物、Run 台帳は親 K00 が管理する。追加依存や兄弟の範囲の変更は親に伝え、変更 SHA で受け取る。配備・署名・外部送信を本番で行わない。
- Graphify の根拠は実コードで検証する。コード・型・テスト等を変更した子ではその Worktree の `graphify update .` と差分確認を行い、親は子のグラフを手で結合せず統合版で再生成する。クレートの確認は Context7 と固定版ソースで行う。
- 最低限、編集した対象の整形・`git diff --check`、対応パッケージの `cargo test --locked -p <package>`、該当する拒否・統合試験を行う。未提供の相手は合成入力で試し、実体同士の照合を K15 に残す。完了時に Task、Dispatch、子の基点と成果の完全 SHA、パス、試験コマンド・結果、未確認事項と次に必要な判断を `worker_done` で一度報告する。

## 担当別指示

<a id="k00"></a>

### K00　共通契約と統合責任者

- 依存は承認した仕様版。`crates/log-schema/`、`crates/logging/src/{lib,context,record,diagnostic}.rs`、全依存宣言とロック、実装に必要な最小のクレート構成を所有する。`crates/log-reader/`、`crates/logs/` の初期ターゲットは用意後に K04・K11 へ引き渡す。[仮想ワークスペース](../../../../Cargo.toml#L1)のルート直下の `tests/` は Cargo に自動検出されない。新設 `crates/log-checks/` に検査用パッケージ `sousarc-log-checks`、共通の `src/lib.rs` と `tests/{safety,e2e}.rs` を用意し、K05・K15 へ渡す。実行物には含めない。他担当のモジュールの中身は変更しない。
- [Schema](schema.md)と[辞書](diagnostics.md)を型に反映。`LogContext`、`EventRef`、`RefSet`、`LogWrapper`、`LogWrapperDiagnostic`、発行結果、`Writer`、`AuditHandle`、権限拡大と縮小・監査だけの競合を含む保護操作の種別、秘匿区間、保守ログ引渡し型、終了通知、`Reader` 用の検証済みレコード、監査予約・配送先の版を固定する。先行段階では捕捉用の試験実装だけを許可し、実処理がないときに成功を返さない。
- 全担当へ型・依存機能・例と拒否例を渡す。Q01、Q04、Q05。準備後に `cargo tree` で通常・試験・機能別の依存と循環を検査する。

<a id="k01"></a>

### K01　設定・配置と安全な起動診断

- K00 後。`crates/{config,startup,transport}/` と `crates/layout/src/{paths,runtime}.rs`。設定と設定検査、論理パス、固定診断、panic 制御、両側で再利用する TLS 受入ラッパーを担当する。`crates/{authority,content}/src/startup_tests.rs` と同2クレートの `tests/startup.rs` の診断期待値もこの段階で同時に修正し、その後に K12・K13 へ移管する。
- [TOML](runtime.md) と [TLS の境界](technology.md) を K02・K10・K12・K13 に引き渡す。既存の `StartupError` 呼出しを段階移行できるよう受けても出さない互換境界を用意し、出力の禁止は初日から適用。[Authority の設定パス](../../../../crates/authority/src/startup_tests.rs#L76)と [TLS パス](../../../../crates/authority/src/startup_tests.rs#L263)、[Content](../../../../crates/content/src/startup_tests.rs#L32)の試験で固定の工程と対処、実パスの不在を検査。`crates/xtask/tests/preview_startup.rs` の [パスを期待する試験](../../../../crates/xtask/tests/preview_startup.rs#L668)も [StartupError の対象表示](../../../../crates/xtask/src/preview.rs#L150) に依存するため同時に移行し、K10 へ渡す。Q02〜Q03、Q06、Q09、Q16。

<a id="k02"></a>

### K02　JSONL 出力・監視と停止

- K00 後。`crates/logging/src/{writer,queue,rotation,health,subscriber,maintenance}` のファイルとサブモジュール。設定は K00 の値型を受け、配備の実パスと役割は起動側が与える。
- [書込・切替・権限・容量と保守ログ引渡し](runtime.md)、[エラー要約](contract.md)、[Layer](safety.md)を実装し、追記・同期の結果、再開位置、状態、停止ハンドルを K03・K04・K12・K13 へ渡す。Q01、Q02、Q04、Q05、Q11、Q12。書込先の片側だけが失敗する試験を含める。

<a id="k03"></a>

### K03　Authority の鍵・監査予約・本人照会

- K00 後。`crates/logging/src/audit.rs`、`crates/logging/src/audit/`。共通の `Store` 契約を読み、専用プレフィックス、比較条件、鍵ストア、対応表、未配送処理、認可済みの照会関数を実装する。CLI の引数や実際の認証入口は担当外。
- [監査保証](audit.md)に従い、予約を業務 Batch に追加する関数、失効用予備枠、世代競合と確定不明の戻り値、合成の ID 変更・削除を K08・K12 に渡す。Q02、Q07、Q09〜Q12。単体は試験用 Store と意図的な停止位置を用いる。

<a id="k04"></a>

### K04　JSONL の読込・検索

- K00 後。`crates/log-reader/`。入力元の権限検査、世代と行位置、復号、検索式、重複・衝突・関連参照、読取中断を実装。鍵やサーバーへの依存は追加しない。
- [読込契約](reader.md)（原本の矛盾検出を管理側でも再利用）と[検査例](fixtures.md)から、許可済みの結果、診断理由、未走査範囲、再開位置を K11 に渡す。Q02、Q04、Q05、Q13。実装済み writer なしでも開始できる。

<a id="k05"></a>

### K05　逸脱検査と合成データ

- K00 後。`crates/xtask/src/check_log_output.rs` と同名のサブディレクトリ、`clippy.toml` の検査規則、`crates/log-checks/src/`、`crates/log-checks/tests/safety.rs` とその試験データ。xtask への登録は K10、許可表の最終承認は K00。
- [検査規則](safety.md)と[出力監査](server-output.md)を基に、逸脱を混ぜる検査、出力捕捉器、禁止値と期待件数を全担当に渡す。`cargo test --locked -p sousarc-log-checks --test safety` で先に実行する。Q01〜Q03、Q14。例外の追加・温存を成功扱いしない。

<a id="k06"></a>

### K06　Web・ブラウザー・検証画面

- K00 後。`web/`、`src/static-doc/` と関連するブラウザー試験。[周辺監査](tool-output.md)の文書移動、応答の未知詳細、認証診断、コピーや保存、トレース出力を修正する。別ディレクトリの試験や旧モックは変更候補を K15 に渡す。
- 認証・編集・再取得・通知の挙動は維持する。Q02、Q03、Q14、Q15。[保守 CLI の E2E](../../../../web/tests/e2e/harness.ts#L440)は DB ごとの停止要否を維持し、K12 後の結合試験を K15 に渡す。対象パッケージの型検査・既存試験・ブラウザーの診断捕捉を実施する。将来の運用 Web は担当外。

<a id="k07"></a>

### K07　DB の観測

- K00・K01・K02 後。`crates/{fjall,postgres}/`、`crates/logging/src/storage.rs` と付随試験。`crates/store/` の契約は変更しない。[計測付き open](technology.md) と終了ハンドル、`Store` の計測ラッパー、SQL 出力抑止を担当する。
- 既存の `SharedStore` を維持し、K08・K12・K13 に確定結果と関連参照を渡す。Q02、Q05、Q07、Q11。隔離 PostgreSQL で通常無効の契約試験まで行う。配送処理の計測再帰がないことを検査する。

<a id="k08"></a>

### K08　認証・登録・外部権限

- K00・K02・K03 後。`crates/{auth,webauthn}/`。旧 PAT・OAuth 監査を除去し、[認証の確定箇所](sites.md)で保護対象の監査予約を追加。PAT 縮小と業務条件を保った失効、OAuth 同意の一回性、復旧の秘匿を検査する。認証器・復旧処理の詳細を出力しない。
- K12 に起動時の監査ハンドル受渡し、拒否時の制限、失効と更新の例外、確定後の結果を提供する。Q02、Q05、Q08〜Q11。K07 の新規 API を待たず既存 Store で試験可能。複数発行元とリプレイを含む。

<a id="k09"></a>

### K09　文書・画像・ジョブ・共通ライブラリ

- K00・K02 後。`crates/{documents,document-archive,images,lindera,mcp,model,search,ssdf}/`。既存 tracing と標準エラーの撤去、文書・画像変更、配送、再処理、保存の観測が対象。利用者向けの応答本文や業務上の ID は維持する。
- [文書・画像・ジョブの確定点](sites.md)に従い K12・K13 へ接続する。Q01、Q02、Q05、Q14、Q15。権限照会と資源変更の区別、応答後の確定、依存の直接出力を確認する。

<a id="k10"></a>

### K10　配備・保守・移行の出力対策

- K00・K01・K05 後。`crates/{installer,xtask,ssdf-migrate}/`（K05 専有分を除く。K01 後に `preview_startup.rs` の試験も引き継ぐ）、`crates/layout/src/` の K01 専有分以外、`scripts/`。対話画面、取引の退避情報、変換パイプ、Cargo・systemd・curl、ビルド情報の生成と検証、設定編集・ディレクトリ権限を担当する。
- [周辺監査](tool-output.md)の各行を処理し、K05 の検査をコマンドに登録する。xtask 自身の実パス出力は同じ変更で固定診断に置き換え、既存試験の期待値を更新する。K14 へ検査済みの既設更新・配布経路を引き渡す。Q01〜Q03、Q12、Q14、Q16。旧設定の読込と保守 CLI の終了値を検査する。

<a id="k11"></a>

### K11　独立バイナリ sousarc-logs

- K00・K04 後。`crates/logs/`。読取許可を確認し、[TUI](reader.md)のファイル選択、色と文字、全体・項目別検索、エラー詳細、参照移動・戻る、追従、端末復元を実装する。UI から生のログや入力文字列を診断へ出さない。
- K14 に CLI の定義、非 TTY の終了値、対応 OS と入力形式を引き渡す。Q02、Q04、Q13。疑似端末での中断・狭幅・日本語・復元まで確認し、画面部品だけの試験と分ける。

<a id="k12"></a>

### K12　Authority の起動・接続・確定結果

- K01〜K05・K07〜K09 後。`crates/authority/`。サーバーと CLI の既存出力を除去し、設定、稼働中の保守ログ引渡し、監査初期化、相互 TLS 受入、ルーター外側、外部認可、旧 MCP、ジョブ、停止を接続。非公開管理操作からの本人照会、鍵交代、監査用受渡しの入口も担当する。
- [役割ごとの計測点](sites.md)で初期化前から終了まで確認。K13 と別の Worktree で、内部ヘッダーの正常・不正・未指定を模擬して K15 へ渡す。Q01〜Q12、Q15。正常な確定と業務エラーを上流応答の有無に左右されず確認する。

<a id="k13"></a>

### K13　Content の公開入口・上流接続・応答

- K01・K02・K04・K05・K07・K09 後。`crates/content/`。旧 `AuditIdentity` の診断用収集を廃止し、公開 TLS・Axum、外部 ID の破棄、API の問い合わせ ID、5経路すべての送信・応答・本文、ローカル拒否、キャッシュとジョブ、停止を接続する。
- [中継の試験](sites.md)で HTTP 未成立、要求再利用、`QUERY`、旧 Authority、応答喪失を模擬して K15 へ渡す。Q01〜Q08、Q12、Q15。Authority の本人照合用鍵や UUID を使わず、監査エラーを転記しない。Content 側の読取用受渡しも担当する。

<a id="k14"></a>

### K14　配布・更新・互換性

- K10〜K13 後。K10 の統合完了後、その担当から `installer`・`xtask`・`layout` の配布関連ファイル、`scripts/` の配布試験を引き継ぐ。並行編集不可。署名・索引・アーカイブ・CLI の追加を[配布案](reader.md)に沿って行う。
- 新規、片側更新、明示選択、既設ツールを更新しない場合、対応版違反、復元を K15 に引き渡す。Q03、Q12〜Q14、Q16。旧インストーラが新しい索引を扱えない場合の停止手順を用意する。

<a id="k15"></a>

### K15　結合検証と運用引き継ぎ

- K00〜K14 後。`crates/log-checks/tests/e2e.rs` と専用の試験データ、`doc/implement/` の関連する実装手順、既存ツール表で担当外とした旧モックや試験報告の対策。K05 の捕捉器を使用し全 Q01〜Q16 と [work.md の「段階移行と切戻し」](work.md)を検証する。`cargo test --locked -p sousarc-log-checks --test e2e` と `cargo test --locked --workspace`、隔離 Postgres の保留試験、両 DB の保守 E2E を含める。発見した不具合のコードは各所有者に戻す。
- 親に条件別の検査表、差分、負荷測定、未対応の構成と切戻し試験結果を渡す。旧出力が残る構成では配布を許可しない。先行する文書を実装完了と扱わない。

<a id="k16"></a>

### K16　独立レビュー

- K15 後。修正を統合した版に対し、未参加の担当が読み取り専用で評価。権限・保持・失効、出力逸脱と故障、追跡と閲覧の3観点から設計と実際の動作を照合する。
- ファイルと行、入力と期待値、重大度、再現結果、必要な再試験を報告。未解消の出荷停止項目を親がゼロと確認し、修正後の完全 SHA で該当試験と全体試験を再度実行する。

## 段階移行と切戻し

1. **移行前**　実際の出力先、集約・転送設定、journal の権限・保持、バックアップを台帳に記録。従来の raw ログは閲覧を制限し、新形式へ自動取込みしない。既存の記録を一括消去せず、保全と既定の破棄手順に従う。
2. **事前修正**　直接出力、SQL、暗黙出力、危険な依存を先に修正し、禁止試験を通す。危険な旧 tracing が残る状態で購読・転送を有効にしない。旧経路への二重書込は行わない。試験用の未接続版を本番に配布しない。
3. **導入前検査**　保存日数・容量、秘密鍵とバックアップ、読み取り専用領域、OS 分離、署名、対応版、監査の停止手順を確認。検証済みの一時環境で Reader、Authority、Content の順で稼働させ、旧片側との互換も確認する。
4. **切替**　認証や設定を変更する処理を一時停止し、旧版の書込担当と転送先を停止。既存の DB を保存し、必要な領域だけを作成。Authority で保護の有効化・監査予約の照合・配送確認後、Content を切り替える。実利用者の操作を試験に使わない。旧版経由の期間は相関・監査の保証外として記録する。
5. **失敗時**　新規の保護操作を止め、失効経路を確保する。ログや旧鍵・対応表・未配送予約を保全し、実行物と設定を確認済みの組に戻す。旧版が新規の DB キーを消す可能性があれば旧版の書込みを許可しない。旧版の危険な診断経路を隔離し、監査の欠落を通知。修正版で照合・再配送してから保護操作を再開する。未配送分を含む DB に対し切替前のバックアップを無条件に上書きしない。

## Orca 指示書への切り出し

[orca-parallel-work の手順](../../../../skills/orca-parallel-work/SKILL.md)に従う。親が担当ごとに「共通指示」と該当1節を切り出し、基点と受入済み先行成果の完全 SHA、Task 名を追加する。実装は今回の設計とは異なる目的の Run とし、同じ実装を続ける間はその Run を使う。起動前に親が次の手順で指示書を作る。以下は実装開始時に使用する生成例で、Worker を起動しない。

```python
import re, subprocess, sys

def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()

def require(ok, message):
    if not ok:
        raise SystemExit(message)

task, *pairs = sys.argv[1:]
base = git("rev-parse", "--verify", "HEAD^{commit}")
require(re.fullmatch("[0-9a-f]{40}", base), "invalid base")
path = "doc/research/server-logging/spec/work.md"
body = git("show", f"{base}:{path}")
body = re.sub(r'(?m)^<a id="k\d\d"></a>\n\n', "", body)
common = body.split("## 共通指示\n", 1)[1].split("\n## 担当別指示", 1)[0]
sections = re.split(r"(?m)^### (?=K\d\d　)", body.split("\n## 段階移行", 1)[0])
by_id = {s[:3]: s for s in sections[1:]}
require(task in by_id, "unknown task")
chosen = by_id[task]
expected = set()
if task != "K00":
    deps = chosen.splitlines()[2].split(" 後。")[0]
    require(deps.startswith("- K") and " 後。" in chosen.splitlines()[2], "bad dependency list")
    for lo, hi in re.findall(r"K(\d\d)(?:〜K(\d\d))?", deps):
        expected.update(f"K{i:02d}" for i in range(int(lo), int(hi or lo) + 1))
    require(expected and expected <= by_id.keys(), "missing dependencies")
parents = {}
for pair in pairs:
    name, _, sha = pair.partition("=")
    require(name not in parents and re.fullmatch("[0-9a-f]{40}", sha), "bad input")
    subprocess.run(["git", "merge-base", "--is-ancestor", sha, base], check=True)
    parents[name] = sha
require(expected == parents.keys(), "expected " + ", ".join(sorted(expected)))
print("# " + chosen.splitlines()[0])
print("基点", base)
for name, sha in sorted(parents.items()):
    print("受入済み先行成果", name, sha)
print("リンクは doc/research/server-logging/spec/ からの相対位置。")
print("## 共通指示", common)
print("## 担当範囲\n", chosen.split("\n", 1)[1].strip())
if task == "K15":
    print("## 段階移行" + body.split("## 段階移行", 1)[1].split("## Orca 指示書", 1)[0])
print("\nPlacement: this machine (local), use an isolated child worktree.")
```

使用例は `python3 brief.py K03 "K00=$accepted_K00" > K03.md`。各節の明示した直接依存をすべて `K番号=統合済みの完全SHA` の形で渡す。生成時に依存の集合と基点の祖先であることを検査する。親が各 SHA と受入内容の対応も照合する。専用の `--spec-file` と `--worktree new-child`、`--base-branch` に完全 SHA を指定し、モデル・推論強度はプロジェクト設定に従う。起動結果の Run、Task、Dispatch、Worktree、基点、指定値と実効値、成果 SHA と受入結果を[台帳のひな形](../../../../skills/orca-parallel-work/references/briefs.md)で追跡する。契約変更時は親が仕様を更新し、参照 SHA と影響を該当する作業中の Dispatch に伝える。
