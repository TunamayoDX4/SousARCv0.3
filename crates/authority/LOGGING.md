# Authority の起動と管理操作

実行入口は `sousarc-authority-server`。いずれも
`--sousarc-root-dir ROOT` で配備を指定する。通常は `/`。
`--build-info` は従来の埋込情報を検証してそのまま出力する。
通常の操作は `ServerArgs::initialize` による実行物・署名・配備の
照合を経る。用法エラーは 2、起動または操作失敗は 1、成功は 0。

## 起動と停止

`serve` では検証した `AuthorityFile.logging` と
`layout.log()`、`layout.data()` で `Writer::open(Service::Authority, ...)`
を取得し、`writer.logger().install()` を一度実行する。
設定値を確定できない場合は起動診断を出して終了する。
初期化後の失敗は `service.start` にも記録する。
起動処理の実装は [server.rs](src/server.rs) にある。

発行元の識別は待受確保後のホスト名と実際の待受アドレスを使う。
`ObservedTls::new` に Authority の証明書・秘密鍵・クライアント CA を渡し、
`axum_server::from_tcp` の受入を包む。DB と認証は次の順で接続する。

```rust
let logger = writer.logger();
let opened = sousarc_fjall::open_observed(&layout.db(), &logger).await?;
let audit = AuditHandle::open(
  opened.store.clone(), logger.clone(), &layout.data(),
).await?;
let auth = Auth::from_prepared_authority_observed(
  opened.store.clone(), prepared, &issuer, logger.clone(), audit.clone(),
).await?;
let app = sousarc_transport::observation::wrap(app, logger.clone(), "");
```

PostgreSQL は `sousarc_postgres::open_observed` を使う。
監査と認証には同一の Store と Logger の clone を渡す。
配送先が利用不能な場合は監査側の縮退規則に従う。
文書・画像・認証・OAuth・旧 MCP・外部 API の全経路を組み立て、
外側で要求と本文を計測する。内部の `oneshot` は子区間になる。
外部認可の `external.authorize` は下流処理の前に確定する。
復旧開始と復旧メールの受付は `observation::wrap` が一度だけ記録する。
障害の集約は別の定期処理で行う。

SIGTERM と SIGINT では受付と定期処理を止め、要求を排出する。
画像サービスの参照解放と `auth.wait_for_commits()` を待ち、
監査 worker に停止を通知して `audit.drain_until` を実行する。
`opened.shutdown.close`、`service.stop`、`writer.shutdown` の順で閉じる。
停止猶予は 30 秒で、最後の 5 秒を writer に確保する。

## 保守

```sh
sousarc-authority-server --sousarc-root-dir ROOT seed-sprites --owner-file
sousarc-authority-server --sousarc-root-dir ROOT reindex --owner-file
```

保守は `AuthorityFile::read_for_maintenance` と `Writer::maintenance` を使う。
`--owner-file` は `layout.data()/log-admin/owner` の UTF-8 で
ログイン ID 一つを受ける。末尾の LF は省略できる。保護ファイルは処理後に撤去する。
`seed-sprites` の `--fresh-keys` と併用できる。旧 `--owner ID` は互換用で、
プロセスの引数や履歴に ID が残る。必ず一方の入力方法だけを指定する。
保守の標準出力は完了の固定文のみ。保守ログの引渡しに失敗した場合は
固定診断を通知し、業務結果を保つ。

稼働中は `log-state/maintenance/` を介して `job.run` の開始・終端と
DB 観測を渡す。区画への収録順は引渡し順に左右されるため、同じ
`trace_id` と `stage` で対応付ける。保守用の許可範囲に合わせて
再索引処理の DB 観測は独立した区間になる。Fjall の DB 排他は
稼働中の別プロセスからの保守を拒否する。

## ログの直接閲覧

Linux では `sousarc-logs --root ROOT --role authority --file conn_content.log` で
配備先の接続ログを開く。起動中も停止中も、権限のある UNIX ユーザーが
`layout.log()` の原本を読む。旧 `view-logs` と `--view-root` は用法エラー（2）。

[役割単位の委任](../../doc/implement/logging.md#delegation) は監査を含む6種類と
保存世代に及ぶ。Authority の `error.log` には監査の要約もある。
原本には仮名と鍵世代があり、Reader と TUI は両項目を検索・表示から除外する。
原本は機密情報として扱い、配置ユーザーの許可なく持ち出さない。
エンドユーザーや外部の第三者に提供しない。読取権限で本人照会や鍵操作を
承認することはできない。

## 本人照会と鍵管理

Linux の単一保存先専用。管理者はサーバーを停止し、同じ DB・鍵を
使う別の発行元も停止したことを確認する。実行主体は配備で指定した
非 root の Authority 実行 UID。管理者は操作者本人と権限を確認し、
認可した担当者にだけ管理処理を実行させる。サービス UID を共有する
人同士の識別は、管理者が認証した操作者と承認の対応で行う。
両コマンドとも `Writer::open` の排他取得後に承認・DB・監査へ進む。

| 場所 | 管理主体とモード |
| --- | --- |
| `ROOT/etc/sousarc/log-approvals/authority/` | root 所有 0750。全祖先も root 所有でグループ・その他に書込権なし |
| 上記の `grant.json` | root 所有 0440。専用グループに Authority 実行 UID の読取を許可 |
| `layout.data()/log-admin/` とその `used/` | Authority 実行 UID 所有 0700 |
| `log-admin/request.json` | Authority 実行 UID 所有 0600。処理する依頼を一件だけ置く |
| `log-admin/result.json` | Authority 実行 UID 所有 0600。照会成功時のみ新規作成 |

管理者は承認台帳と依頼を別々に管理し、保護された管理端末や専用の
ファイル受渡しで内容を作成する。個人情報をコマンド行・環境・
履歴・標準出力に含めない。JSON は各 8 KiB 以内。リンク、権限違反、
不正な形式、重複項目、未知の項目、承認の不一致は拒否する。
既存の結果を処理してから次の依頼を置く。承認の変更・失効時は
管理者が `grant.json` を置き換えるか撤去する。

### 本人照会の例

管理者は本人確認、同意、対象 UUID とログイン ID の有効区間を確認し、
担当者・理由・操作・範囲・期限を一件の承認に束ねる。以下は合成値。
`expires` は UTC の Unix 秒で、その時刻から失効する。
`operator_uid` は実行 UID に合わせる。

```json
{
  "version": 1,
  "operator_uid": 1001,
  "operator_verified": true,
  "allow_lookup": true,
  "allow_keys": false,
  "subject_verified": true,
  "consent": true,
  "request": {
    "id": "11111111-1111-4111-8111-111111111111",
    "operator": "22222222-2222-4222-8222-222222222222",
    "expires": 1798848000,
    "action": {
      "type": "lookup",
      "subject": "33333333-3333-4333-8333-333333333333",
      "login": "example",
      "from": "2026-12-29T00:00:00.000Z",
      "to": "2026-12-29T23:59:59.999Z",
      "at": "2026-12-29T12:00:00.000Z",
      "operations": ["login.finish", "account.profile"],
      "purpose": "access_request"
    }
  }
}
```

依頼元は `request.json` に `request` の中身だけを置く。
対象は本人一人。目的は `access_request` または `incident`。
現行 ID の区間は両端を含み、`from ≤ at ≤ to ≤ 現在`。認可した区間の開始を
`Identity.since` に、区間内の確認時点を `Subject.at` に渡す。
操作は `Operation::allows_actor` の範囲から重複なく指定する。

削除・改名前の ID では、管理者が旧所有者を確認し、承認の
`allow_history` を true にする。省略時は許可しない。承認と依頼の両方の
`action` に、暗号化対応表に保存された元の割当期間を
`"assignment": {"since":"2026-12-28T00:00:00.000Z","until":"2026-12-30T00:00:00.000Z"}`
の形で加える。`since ≤ at < until ≤ 現在` の時点で旧 ID と UUID を照合し、
現時点の同名の利用者に読み替えない。承認した検索期間 `[from, to]` は
別に指定できるので、削除時刻ちょうどの削除記録も検索できる。
削除後は削除前の保証期間と照会期限も検証する。v0.3 に ID 変更と削除の
公開 API はなく、この経路は合成バッチで検証する。旧版で既に消えた
割当ては復元できない。

```sh
sousarc-authority-server --sousarc-root-dir ROOT audit-lookup
```

`AuditHandle::lookup_for_release` は照会開始と結果を永続予約し、承認の
一回限りの消費と担当者ごとの頻度を検査する。管理側は再認可ごとに
台帳を開き直し、現行 ID なら `sousarc_auth::lookup_user` の正本と照合する。
各ページをメモリに集め、監査の排出後、公開直前に
`LocalDisclosure::release` で承認、本人との対応、鍵の世代、欠落、
保持期限と区画の保留を再確認する。結果は `timestamp`、`operation`、
`outcome`、`code` だけの配列。検査済みの該当なしは `[]`。
期限外・不完全・失効・未確定は失敗として扱う。
管理者は成功時だけ結果を権限のある担当者に渡し、依頼と結果を撤去する。
異常終了後は `.result` と `result.json` の残存を確認し、開示を保留する。

### 鍵管理の例

新しい承認 ID と期限を用い、`allow_keys` を true、`allow_lookup`、
`subject_verified`、`consent` を false にする。操作者の確認は共通。
依頼の `action` は操作を一つだけ指定する。

```json
{"type":"rotate","reason":"manual"}
```

漏洩時は `reason` を `emergency` にする。旧鍵を復元対象から除外したことを
確認してから、廃棄を別の承認で依頼する。

```json
{"type":"discard","restore_before":"2026-01-01T00:00:00.000Z"}
```

```sh
sousarc-authority-server --sousarc-root-dir ROOT audit-keys
```

鍵操作の前に `used/` に承認 ID の消費記録を排他作成して同期する。
その後の失敗や結果不明でも消費記録を維持する。復元時は DB・鍵・
消費記録を一緒に照合する。結果が不明な場合は再実行を保留し、
監査予約と鍵管理情報を先に確認する。

## K15 の検証

以下は初期実装の検証記録。閲覧用受渡しは旧方式。

```sh
cargo test --locked -p sousarc-authority
cargo test --locked -p sousarc-authority startup_tests::integration::
cargo test --locked -p sousarc-authority admin::local::
cargo test --locked -p sousarc-authority maintenance_handoff_postgres -- --ignored
cargo test --locked -p sousarc-authority postgres_delegation_management_across_issuers -- --ignored
```

Linux の mTLS 試験は OpenSSL 3 と一時証明書、ループバックを使う。
内部ヘッダーの正常・重複・不正・未指定と証明書なしを試し、復旧二経路の
秘匿、SIGTERM と SIGINT、DB 閉鎖を検査する。PostgreSQL の二試験は
それぞれ別の空 DB を `SOUSARC_TEST_POSTGRES_URL` で指定する。
台帳試験は一時ディレクトリに独立した依頼と承認を用意する。
本番の root 所有とサービス UID の分離は署名済み試験配備で別途確認する。
統合時は Content からの内部通信、旧設定の配備検証、保守の実行結果、
権限を剥奪した後の受渡しと本人照会を照合する。

直接閲覧の検証は [現行の受入条件](../../doc/implement/logging-direct.md) に従う。
役割別の読取拒否と本人照会の独立した承認を確認する。

K05 の承認対象は `src/cli.rs` の `Notice::publish` に限定した固定表示、
`src/main.rs` の `StartupError::report`、`src/admin/local.rs` の
`write_facts` に限定した保護ファイル出力。試験用のファイル作成、
合成 HTTP 入力のパイプと既存のランタイム子プロセス終了も承認表で確認する。
