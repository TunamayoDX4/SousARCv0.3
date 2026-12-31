# 受入試験と完了判定

> 以下は初期実装の受入条件です。Q13 の閲覧権限と失効は当時の方式を対象にしています。現在の受入条件には役割別の OS 権限、既存世代と新規世代、表示中の権限変更を含めます。 現行の [直接閲覧の仕様](../../../implement/logging-direct.md) と [運用手順](../../../implement/logging.md#view) を参照してください。

この表は今後の実装を受け入れる条件。実施済みの検証は[調査・検証記録](verification.md)に分けた。特に [CLI の4ケース](#cli) は現行版で失敗を再現する。対策前に失敗することと、修正後に成功することの両方を保存する。

## 試験環境

- 所有者だけが使える一時ルート、使い捨ての相互 TLS 証明書、隔離した空の Fjall と PostgreSQL、偽の SMTP・外部サービス・子プロセスを使う。本番の利用者、鍵、ログ、接続先、journal を入力しない。現在時刻・乱数・I/O 故障・送達確認・停止位置は試験用の差替え点を設ける。
- サーバー単独、両サーバー、ワークスペース全体、配布用 Release で依存機能の差を確認する。通常設定と TRACE、`RUST_LOG=trace`、`RUST_BACKTRACE=full`、`RUST_LIB_BACKTRACE=1` の組み合わせを含める。新規・更新・片側旧版を分ける。
- 期待イベントは発行元で定義し、試験時だけ安全な連番と期待する事実の対応表を保つ。製品にテスト用の任意文字列フィールドを追加しない。ファイルの存在だけで合格させず、必要な行数、時刻、分類、成否、事象間の参照を照合する。

## 試験表

| ID | 入力・操作 | 合格条件 |
| --- | --- | --- |
| Q01 型と直接出力 | [禁止パターン](safety.md)を一つずつ混ぜた小さなクレートと正常例。別名マクロ、属性不足、`ret`、生エラー、公開コンストラクター、元型の `Serialize` も含む | 正常例だけが通る。違反を未検知、違反と無関係のビルド失敗、パス除外による見逃しは失敗 |
| Q02 機密 | 下記の合成値を1用途ずつ投入。成功・拒否・DB 競合・例外・接続エラー・異常終了・復旧・保持世代を横断 | 禁止キー、合成値、可逆表現、生エラーを全出力から検出しない。試験値の意図的な混入、空の出力、期待行の欠落をすべて検出 |
| Q03 CLI・起動 | ヘルプ・不正引数・設定・`--build-info`・保守 CLI、ランタイム構築の異常、認可失敗、panic、出力先の切断 | 用法エラー2、起動失敗1、成功0を維持。失敗診断は固定で1回、ビルド情報正常時はバイト一致・ログ初期化なし。所有者指定を出力しない。通常サーバーの作成不能・二重起動は安全に停止。稼働中の保守 CLI は PostgreSQL で成功0かつ更新1回、Fjall で DB 排他失敗1かつ更新0回。どちらも開始1・終端1、CLI からの競合追記0を検査 |
| Q04 形式と振り分け | [検査例](fixtures.md)、両役割×5分類×5段階をフィルターなしで生成。各役割の固定名に追記後、再配送と古い世代を読込 | 各6本、通常50行＋要約8行。ERROR のみ抜き出すと18行・10件。Content 監査の転記、抜粋の仮名、重複キー、未知項目、時刻不正、余分な改行を拒否。監査用は通常レベル絞り込みから独立 |
| Q05 相関 | 512要求の子処理を並列実行。外部偽 ID、ヘッダー重複・欠落・不正、HTTP のみの失敗、古い片側、同一接続、多重化、再試行、独立ジョブ、キュー拒否 | 外部値は採用しない。有効な内部経路だけ trace を継承。要求間の混線、親の自己参照、時刻による補完なし。上限8件の順序、存在しない参照、非同期の中断を検査 |
| Q06 TLS・中継 | [5経路](sites.md)の成功と早期拒否、接続拒否・DNS・期限・名前不一致・証明書欠落・タイムアウト・上流503・本文切断・HEAD・413・キャッシュ破棄を実行 | 接続試行と要求を別計数。相手の確認前に本人・成功を推定しない。上流503は受信成功と状態、502時の失敗段階は [A](fixtures.md)に従う。既存の認証 API 用診断ヘッダーを維持し公開外に拡張しない |
| Q07 保存 | 2方式の `verify_contract`、非適用・読取専用・期限切れ・競合・遅延・再起動・接続切断・確定応答喪失 | `true` の確定、`false` の不成立、確定不明を分離。SQL、キー、接続先が出ない。プール返却を切断と数えない。遅延閾値の直前と一致を検査 |
| Q08 認証 | 登録・メール確認・証明失敗と消費・本人確定、再認証、復旧202の一致／不一致・遅延・SMTP 失敗、PAT 一括出力の拡大／縮小／同値と鍵欠落、認証器、プロフィール、空のログアウト、PAT 再発行、OAuth 更新と再使用、一括失効、旧 MCP と外部権限 | [確定点](sites.md)ごとに事実が一度。202・200・送信失敗を根拠に本人や変更を断定しない。正当な Authority 原本だけに仮名の対。委任利用、未照合、単なる照会、否認、Content に仮名なし。復旧の秘匿経路は両役割とも受付1件以外に要求に結び付く結果・時間・下位処理なし |
| Q09 仮名・鍵 | [合成ベクトル](audit.md)、UUID の大文字・小文字、nil、不正、同時交代、期限の直前／一致、時計の巻戻り、生成失敗、鍵片側欠落、緊急停止、複数発行元、確定待ち中の交代・期限到達・容量競合、消費済み OAuth 同意の再検証、復元 | 同じ鍵・同一 UUID は同値、別世代は別値。手動・定期・初回の記録が1回ずつ。再起動で世代を戻さず、失効済み鍵を使わない。監査側だけの競合を認証拒否にせず一回限りの同意を消費し直さない。鍵や検索語は全ログ・CLI・エラーに出ない |
| Q10 本人照会 | ID 変更・削除の合成バッチ、同名再登録、削除前30日ちょうどの記録、削除後180日の直前／一致、保持期間変更、認可不足、照会中の権限失効・期限到達・再登録、複数鍵と配送待ち、配送先欠落・予約削除と区画切替が重なる全順序 | 既定で最古の保証行が期限直前まで検索可能、期限一致で不可。時点で区別できない同名者には開示しない。照会の開始・結果予約を照合し、開示直前に本人と権限を再確認。対象外を除き、欠落や未走査を0件と表示しない。未実装 API は追加時に別途 E2E を実施 |
| Q11 監査の永続性 | 確定直前、確定直後、通常行の途中、要約直後、同期後の予約削除前でプロセスを強制停止。ファイルだけ満杯、監査条件だけ連続競合、失効用予備枠の枯渇、DB 不通も試す | 確定前の成功0、確定後は同じ ID で再配送。重複しても1事実。鍵なしの発行を止め、失効は可能な限り完遂。予約不能の欠落を記録。DB 未確定の観測 ID と予約 ID を区別し、確定待ちの成功を二重発行しない。未配送と期限超過の警報、再開時の破損区画保全を確認 |
| Q12 容量・停止 | 件数・バイト上限の直前と超過、キュー閉鎖、停止直前の確定、短い書込と途中失敗、flush・同期・改名失敗、ディスク満杯、時計逆行、UTC 日替わり、SIGTERM・SIGINT | ERROR 枠と監査枠を維持。健康な出力先は継続し、緊急通知は同一理由で初回と60秒ごと。欠落、滞留、再開を区別。未完区画を閉じ再送分を別区画で読める。上書き・無限再試行・再帰ログなし。停止猶予内の排出またはタイムアウト通知 |
| Q13 閲覧・権限 | [Reader・TUI 試験](reader.md)の16検索組合せ、参照のループ・衝突、幅変更、不正文字、16,384／16,385バイト、巨大な未完行、複数回の連続切替、仮名だけが違う同一 ID、別人の混入と途中失効、リンク・FIFO、非 TTY | 管理側が仮名除去前に矛盾を隔離。中間世代を全て読み、不明な入力を引用せず次の行に進む。権限外を追加しても結果・件数・参照は不変。検索の中断・再開、5色と色なし、原因と対処、端末復元を確認。上限で未検査を表示 |
| Q14 周辺の出力 | [ツール・Web](tool-output.md)の全表について偽の子プロセス、例外、復元中断、画面再表示、変換用パイプ、ブラウザー、CI の故意の失敗を試す | 診断は固定値。許可した本来の機能出力は同一、パスや本文の再掲なし。権限のない journal、スクリーンショット、試験の差分出力や添付に漏れない |
| Q15 文書・画像・ジョブ | 文書変更・搬入出、再送、取り消し、画像の論理削除・回収、切断後の保存、配送再試行、閲覧延長、RPC 内のエラー | 確定と配送を分離し、再送で変更を二重に数えない。拒否と正常完了を1件ずつ照合。文書・画像の操作記録はアプリのみ、認可はセキュリティ。個別の所有者や対象 ID は全て不在 |
| Q16 配布と移行 | 新規、旧設定、片側更新、権限変更、署名不正、ロールバック、既存ファイル、鍵と DB、残存予約、旧 journal、OS 別の所有者と権限を検証 | 実行物の検証と対応版判定が成立。ログ・鍵・予約を消さず、専用ルートでの同一 UID を権限分離と誤認しない。更新中も生の旧出力を集約先に取り込まない |

<a id="cli"></a>
## 現行の再現と修正後に使う CLI 試験

以下を一時ファイル `check_cli.py` に取り出し、Unix で `python3 check_cli.py <両サーバーのバイナリを置いたディレクトリ>` を実行する。`--help` と不正引数のみを使いサーバーは起動しない。標準出力には役割、ケース、終了値、実行名・ルート環境値・不正引数の検出フラグ、判定だけが出る。基点では両方で help が `0 1 1 0 fail`、invalid が `2 1 0 1 fail`、試験全体の終了値は1。修正後は全フラグ0、終了値0を期待する。

```python
import subprocess, sys
from pathlib import Path

def check(bindir):
    failed = 0
    for role in ("authority", "content"):
        exe = bindir / f"sousarc-{role}-server"
        for kind, arg, status in (("help", "--help", 0),
                                  ("invalid", "--SYNTHETIC_BAD_ARG", 2)):
            env = {"SOUSARC_ROOT_DIR": "/SYNTHETIC_ROOT",
                   "RUST_BACKTRACE": "full", "RUST_LIB_BACKTRACE": "1",
                   "RUST_LOG": "trace", "LANG": "C", "NO_COLOR": "1"}
            p = subprocess.run(["SYNTHETIC_PROGRAM", arg], executable=str(exe),
                               env=env, capture_output=True, timeout=5)
            markers = (b"SYNTHETIC_PROGRAM", b"SYNTHETIC_ROOT", b"SYNTHETIC_BAD_ARG")
            found = [int(m in p.stdout or m in p.stderr) for m in markers]
            streams = (bool(p.stdout), bool(p.stderr))
            ok = (p.returncode == status and streams == (status == 0, status != 0)
                  and not any(found))
            failed += int(not ok)
            print(role, kind, p.returncode, *found, "ok" if ok else "fail")
    return int(failed != 0)

if __name__ == "__main__":
    sys.exit(check(Path(sys.argv[1]).resolve()))
```

## 禁止値と期待イベントの両方を検出する試験部品

Q02 では UUID、ID、表示名、メール、Cookie、セッション、Authorization、OAuth、PAT、認証器、復旧コード、本文、SQL、DB キー・接続先、鍵、原因列、パスに**別々の合成値**を仕込む。有効形式の値、任意文字列、改行や制御文字、非 UTF-8、長い値、日常的な文字列も用いる。実行ごとに展開前後の既知値を付け替える。先頭だけ・途中だけが再掲される場合に備え、十分に識別できる部分列も別の検出値に含める。

以下は小さな合成試験向けの Python 部品。環境に応じて `expected_streams` に両役割の全稼働ファイルと世代、標準出力・標準エラー、隔離した journal、子プロセス、TUI の端末記録、ブラウザー診断、CI の結果を列挙する。採取失敗を空の値で補わない。テスト専用の簡略行は検出器の自己検査に限る。

```python
from base64 import b64encode, urlsafe_b64encode
from json import dumps
from urllib.parse import quote

def variants(value):
    raw = value if isinstance(value, bytes) else value.encode("utf-8")
    yield raw
    yield raw.hex().encode()
    yield raw.hex().upper().encode()
    yield b64encode(raw)
    yield urlsafe_b64encode(raw).rstrip(b"=")
    yield quote(raw, safe="").encode()
    if isinstance(value, bytes):
        return
    for ascii_only in (True, False):
        yield dumps(value, ensure_ascii=ascii_only)[1:-1].encode()

def check_capture(captured, expected_streams, secrets, required):
    if set(captured) != set(expected_streams):
        raise AssertionError("capture-set")
    for data in captured.values():
        for secret in secrets:
            if any(p and p in data for p in variants(secret)):
                raise AssertionError("forbidden-value")
    for stream, token, count in required:
        if captured[stream].count(token) != count:
            raise AssertionError("expected-count")

if __name__ == "__main__":
    value = "CANARY_17_a+あ/\r\n\x1b"
    secrets = [value, b"CANARY_18_\xff\x00\x80"]
    streams = {"stdout", "stderr", "db", "journal"}
    rules = [("db", b'"event":"db.open"', 1)]
    clean = {k: b"" for k in streams}
    clean["db"] = b'{"event":"db.open"}\n'
    check_capture(clean, streams, secrets, rules)
    cases = [dict(clean, db=b""), {k:v for k,v in clean.items() if k != "stderr"}]
    for payload in {p for item in secrets for p in variants(item)}:
        for stream in sorted(streams):
            cases.append({**clean, stream: clean[stream] + payload})
    for i, data in enumerate(cases):
        try:
            check_capture(data, streams, secrets, rules)
        except AssertionError:
            continue
        raise AssertionError(i)
    print("negative cases", len(cases))
```

この検出器は既知の変換の例を調べる。任意の変換、周辺の文字列も含めた Base64、部分切り出しには見逃しがあり得る。実際の JSONL は [Schema 試験](fixtures.md)で全キー・型・組み合わせも照合し、デコードした値を検査する。原本、許可する診断、機能専用のパイプや非公開の業務保存領域には別々の期待値を使う。試験で故意に混ぜた値を含む入力を CI にアップロードしない。

## リリース判定

Q01〜Q16 を対象の OS・形式・導入経路ごとに記録する。漏洩、本人の誤帰属、監査必須操作の無記録の成功、分類外の転記、権限外の閲覧、無言の欠落、既存の復旧・失効の破壊は出荷を止める。未試験の構成を対応済みとして公開しない。性能は同じ合成負荷で導入前後の p50・p95・p99、キュー待ち、CPU、常駐メモリー、1日当たりの予測量、TUI 初回表示と中断時間を測る。業務 SLA と容量の合否値は想定配備先で負荷試験前に確定する。
