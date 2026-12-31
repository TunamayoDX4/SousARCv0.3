# Authority の永続監査

`sousarc-logging` の `authority-audit` 機能を Authority の実行入口で有効にする。共有型は `sousarc_logging::audit` から使う。設定は `Logger` に渡した `LoggingSettings` を参照する。監査行、鍵、照会を受け渡す範囲は Authority の認証処理と非公開管理経路に限る。

## 起動と停止

`data` は Authority の `layout.data()`。その直下に `log-keys` を作り、実効 UID、ディレクトリ 0700、鍵 0600、通常ファイル、リンク数を確認する。初回の鍵作成と世代の有効化は DB の監査領域と鍵ストアの両方が空の場合に限る。既存の業務 DB に監査を導入する場合もこの条件を確認する。鍵の退避と復元は配備側で管理する。

```no_run
use sousarc_logging::{Logger, audit::AuditHandle, Code};
use sousarc_store::SharedStore;
use tokio::{sync::watch, time::Instant};

async fn serve(
  store: SharedStore, logger: Logger, data: &std::path::Path,
) -> Result<(), Code> {
  let audit = AuditHandle::open(store, logger, data).await?;
  let (stop, signal) = watch::channel(false);
  let worker = audit.clone();
  let task = tokio::spawn(async move { worker.run(signal).await });
  // audit.clone() を認証側に渡す。ここで受付と業務処理を行う。
  // 停止時は先に新規の受付を止め、更新の確定を待つ。
  let deadline = Instant::now() + std::time::Duration::from_secs(5);
  stop.send_replace(true);
  tokio::time::timeout_at(deadline, task).await
    .map_err(|_| Code::StopTimeout)?.map_err(|_| Code::InternalError)?;
  audit.drain_until(deadline).await?;
  // 配送完了後に DB を閉じ、最後に writer を停止する。
  Ok(())
}
```

`open` は役割不一致でエラーを返す。鍵や監査 DB の初期化に失敗したときは固定通知を出し、失効を受け付けるハンドルを返す。初期化時の状態は `destination()` と `maintain().await` で検査できる。`run` は起動時と確定後の通知、定期走査、毎時の保守を処理する。同期受領に失敗した予約は最大60秒の指数バックオフで再試行する。`deliver_once` は最大32件を処理する。期限超過や破損は欠落として記録する。

複数発行元では同一 DB、同じ鍵ストア、各保存先に割り当てた永続的な `DestinationId` を `open_with` に渡す。各 ID は初回に `DestinationId::generate()` で発行し、以後は配備側で保管して再利用する。旧担当の受付・配送を終了してから後任を開く。鍵ストアの `KeyStore::lock` は配備単位の排他と中断時の解放を保証する。鍵の読取、生成、隔離、削除は信頼済みの保管実装に限る。通常構成は Unix のローカル鍵ストアを使う。

鍵管理権限を確認してから `rotate(Reason::Manual)` または `rotate(Reason::Emergency)` を呼ぶ。緊急時は旧世代を先に停止する。旧鍵の廃棄には復元対象から除外済みの期限を `discard_retired(restore_before)` に渡す。保持期限と未配送を検査してから廃棄する。復元時には鍵と DB の対応、保護鍵の nonce 台帳、承認の消費済み記録、保持期限を照合してから受付を再開する。

## 認証側で業務バッチを確定する

`User.key` を正本から取得し、本人確認済みの実行者に限って `Uuid` に変換する。登録は新しいアカウントの確定時に使う。本人確認に必要な版、資格、権限、期限の条件を元の `Batch` に入れる。割当てや資格の値を作る処理は監査の再試行の外側で一度だけ行う。

```no_run
use sousarc_logging::{Code, LogContext, Operation, audit::{AuditHandle, Change, Commit, VerifiedUser}};
use sousarc_store::Batch;

async fn issue(
  audit: &AuditHandle, ctx: &LogContext, batch: Batch,
  user_key: &str, expires_at: u64,
) -> Result<Commit, Code> {
  let key = uuid::Uuid::parse_str(user_key).map_err(|_| Code::AuditIntegrity)?;
  let user = VerifiedUser::new(key)?;
  audit.commit(ctx, batch, Some(expires_at), Change::Grant(Operation::PatIssue, user)).await
}
```

- `Applied(reference)` は業務と予約が同時に確定した。成功行を再度発行せず、関連行には返された参照を使う。
- `AppliedWithGap` は失効が確定し、個別の予約が欠落した。失効を成功として扱う。監査側の障害は固定通知で確認する。
- `NotApplied` は元の比較条件または業務期限が不成立。呼出し元の既存の競合処理に戻す。
- `Unknown` は確定応答の喪失。別 ID で `DB_RESULT_UNKNOWN` を観測する。業務側の受領記録で照合し、再実行を保留する。
- `Err(code)` は監査を含む確定処理の障害。利用不能として扱う。監査条件だけの競合は同じ論理 ID で最大3回試す。

同一の配送先のハンドルでは業務の予約と同期後の比較削除を順番に行う。異なる利用者が同じ件数・容量のカウンターを更新するだけで再試行を使い切らないための制御で、ファイルの書込みや同期中はこのロックを保持しない。待機後に時刻・世代・残量を再取得し、元の業務期限と条件をそのまま検査する。別のハンドル、鍵交代、保守との競合には DB の比較条件を使う。

`commit_with` で `RefSet` と一括失効の件数も指定できる。期限は Unix 秒で排他的。`Change::Grant` は権限追加・発行・本人の変更を扱う。`PatUpdate` で縮小だけを行うときは `Change::Revoke` を使い、同値なら業務側で照合だけ行う。`Change::Token` は OAuth のコード交換・更新を扱い、本人帰属を付けない。機械的な失効や再使用検知には `Change::Revoke(op, None)` を使う。再使用による失効成功と交換拒否は別行にする。

`Change::Register(user, login)` は割当ての開始も記録する。`Change::Rename(identity, next)` と `Change::Delete(identity)` は正本の ID、検証済みの UUID、割当て開始時刻を持つ `Identity` を受け取る。業務側は旧 ID と版の比較、変更後の書込、必要な失効を同じバッチにまとめる。これらは将来の操作を接続するための入口。既存アカウントの開始時点が不明な場合、管理側で確認できた範囲に照会を限定する。

## 本人照会

`audit.lookup` の開始は `unknown`、検索の完了は `success` と件数を記録する。
期間外は INFO、承認拒否・回数制限は WARN で、それぞれ `denied` とする。
DB、鍵、原本の読み取りや照合ができない場合は ERROR とし、
対象の識別子を含めず同じ ID の抜粋を `error.log` に残す。
検索の完了だけでは、最終検査を通って結果が開示されたとは判断できない。

管理 CLI が照合済みページを集めてからファイルを公開する場合は
`lookup_for_release` を使う。戻り値の `LocalDisclosure` は予約の配送と
ファイル準備の間も原本の保留を維持する。`release` が同じ承認・対象、
監査状態、対応表の期限、鍵、欠落、保留を再検証し、成功時だけ同期的に
公開処理を呼ぶ。失効した一時結果は呼出側で破棄する。
現行と閉鎖済み割当ての入力条件は [Authority の管理手順](../../../authority/LOGGING.md) に従う。

現行 ID では `Identity.since` を承認済みの本人確認区間の開始とする。基準時点はその開始以降かつ現在以前、検索開始はその区間内に限る。対応表があれば現在の UUID と ID が同じ割当てで、元の開始時点以降であることを検査する。対応表に UUID も ID も残っていない既存アカウントだけは、毎回の正本と台帳の検査に基づく。過去の割当てには元の開始と終了の一致が必要。

`Authorizer::permits` は本人確認済みの依頼、担当者、理由、登録区間、時点、対象期間、許可操作、期限の全欄を管理台帳と正本で照合する。失効や再登録を各呼出しで検出する。`Archive::read` は指定した保存先の所有世代を確認し、保留した区画の通常行を `Visit` に渡す。区画の未確認、途中停止、欠落、失効、保留期限切れの場合はエラーを返す。

```no_run
use sousarc_logging::{Code, LogContext, Record, audit::{Archive, AuditHandle, Authorizer, Lookup, LookupResult}};

async fn inspect(
  audit: &AuditHandle, ctx: &LogContext, query: &Lookup<'_>,
  auth: &dyn Authorizer, archive: &dyn Archive,
  show: impl FnMut(&[Record]) -> Result<(), Code> + Send,
) -> Result<LookupResult, Code> {
  audit.lookup(ctx, query, auth, archive, show).await
}
```

照会は承認1件につき1回、担当者ごとに直近60秒で5件まで。開始を予約した後に各配送先の未配送を先に読み、次にファイルを読む。元の行を全項目で照合してから仮名・参照・件数を除去する。結果予約と再認可を経たページだけを最大100件ずつ管理側に渡す。対象期間は両端を含み、ID の有効区間は終了を含まない。`Empty` は検査済みの該当なし、`Outside` は対象期間外、`Incomplete` は記録不完全を表す。管理端末では非エコー入力または保護済み FD を使う。

ローカル配備の本人照会には `audit.lookup_local(ctx, query, auth, &writer, show).await` を使用する。通常サーバーを停止してから `Writer::open` で排他を確保し、同じ writer の Logger で DB と監査を開始する。稼働中の所有世代を更新しないように、管理 CLI が排他を取得できない間は `AuditHandle::open` を呼ばない。鍵交代も同じ手順を使う。運用上の別の保守操作は `Writer::maintenance` で中継できる。

`lookup_local` と `lookup_for_release` は、未配送の予約を取得してから同じ writer の監査原本を一度だけ固定する。1行ずつ16 KiB以内の通常行として検証し、期間・操作・鍵世代・仮名が一致した行を保持する。次に同じ区画の先頭に戻り、固定した終端まで全行の最上位の `log_event_id` を再読する。両走査の全バイトを指紋で照合する。対象 ID の全コピーを、期間外や別人の行、別分類、未配送の予約も含めて全項目で照合する。同じ行の再配送は1件にまとめる。両走査の内容が変わった場合や、対象外の行も含めて読取り・検証に失敗した場合は開示しない。

照合用に保持する異なる ID は、未配送の予約と原本の候補を合わせて20万件・元の行長で64 MiBまで。原本の総量がこれを超えても、全区画を検査できれば少数の対象を照会できる。検索と監査原本の保留には開始時の監査容量からそれぞれ算出した制限時間を使う。64 MiB ごとに1秒（端数切上げ）、最短30秒、最長180秒で、4 GiB なら64秒。各ページの開示直前と `release` で、保留の有効性、承認と論理期限を確認する。容量を増やしても承認の期限は延びない。対象を絞っても原本全体の読取り時間はかかる。上限超過・時間切れ・対象 ID の衝突・別の保存先がある場合は記録不完全となる。

複数の保存先では `lookup` に `Archive` を渡す。独自の `Archive` の検索は30秒が上限。各保存先を1回だけ読み、対象 ID の全コピーを照合できるよう、期間外や別人の原本も `Visit` に渡す。再走査を前提にできないため、この経路では未配送の予約と全保存先から受け取った異なる ID が合計20万件・64 MiBまで。全保存先の所有世代・区画・終端を検証し、`Archive::check_lease` で全ての保留を再確認する。

大容量の合成試験は Linux または macOS で `cargo test --locked -p sousarc-logging --features authority-audit --lib audit::tests::large_local_lookup -- --ignored --test-threads=1` を実行する。専用の一時ディレクトリに20万行・64 MiBを超える監査原本を生成する。対象の2件だけが仮名なしで返ることと、対象が上限を超える場合に1件も開示せず `AuditBacklog` を記録することを確認する。
