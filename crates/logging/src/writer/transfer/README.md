# JSONL 閲覧用受渡し

Linux の専用プロセスで `sousarc-logging` の `log-view` を有効にする。
CLI の設定・配備検査を通過した後、対象の役割の設定と
`Layout::log()`、`Layout::data()` を渡す。呼出例は [transfer.rs](../transfer.rs)。
停止中も稼働中も同じ入口を使う。原本は読取専用で開く。
CLI は返された `Code` を `LogWrapperDiagnostic` に変換して失敗を通知する。

```rust
use sousarc_logging::{Code, LoggingSettings, Service, writer::transfer::serve_view};
use std::path::Path;

async fn publish(
  service: Service,
  settings: LoggingSettings,
  log: &Path,
  data: &Path,
  view: &Path,
) -> Result<(), Code> {
  serve_view(service, settings, log, data, view).await
}
```

## 配置と権限

管理者は閲覧グループごとに専用の絶対パスを用意する。実行 UID は
原本ディレクトリ、`log-state`、受渡先の所有者と一致させる。
原本は 0700/0600、受渡先は 0750、`grant.json` は 0440。
受渡先の GID に閲覧グループを指定し、実行 UID がその GID を
設定できるようにする。個人用は 0700/0400。親ディレクトリの
検索権と管理者による保護も確認する。原本・データと交差しない
場所を使い、専用ルート内の更新権限を受渡しプロセスに限定する。

同一配備で両役割の実行 UID が同じ場合は両方を一つの許可に
含められる。実行 UID が異なる配備では役割ごとに専用ルートを
分ける。閲覧者は別 UID で受渡先の読取・検索だけを行う。
必要な Linux 機能はディレクトリ FD、`flock`、`renameat2` の
`RENAME_NOREPLACE` と `RENAME_EXCHANGE`。これらをサポートする
ローカルファイルシステムを使う。

管理者が起動前に作る `grant.json` の例。期日は実際の許可に合わせる。

```json
{
  "version": 1,
  "revision": 1,
  "audit": false,
  "expires": "2027-02-01T00:00:00.000Z",
  "start": "2027-01-01T00:00:00.000Z",
  "end": "2027-02-01T00:00:00.000Z",
  "inputs": [
    {"service": "content", "files": ["application.log", "conn_authority.log", "error.log"]}
  ],
  "fields": "all"
}
```

期間は UTC の開始を含み終了を含まない。失効時刻は終了以降にする。
監査ファイルと Authority の `error.log` は `audit: true` が必要。
表示項目を絞る場合も対象行の v1 必須項目を許可する。
変更時は版を進め、新しい許可でプロセスと閲覧を開始する。

## 読取と公開

各役割で `log-state/segments.json` を原本の実体・長さ・世代と照合する。
閉鎖・改名の間は同一実体の固定名を受け付ける。追記は取得時の
終端まで読み、LF 未到達の末尾を保留する。変更のあった実体だけ
既読部分を再照合し、新しい行を復号する。原本の全項目を比較し、
権限外の記録先にある同一 ID の写しも照合する。衝突した ID は
隔離し、`AUDIT_INTEGRITY` を固定診断で通知する。残った行は
時刻・保持期限・項目で絞り、仮名と対応する鍵世代を除去する。
参照は同じ役割の公開対象にある ID に限る。

出力は `var/log/sousarc/<service>/` 内の許可された固定名。
世代を作成順にまとめ、完成したディレクトリを一括で切り替える。
既存の同名ディレクトリを使い回す場合は管理者が事前に片付ける。
追従中に Reader が実体の差し替えを検出した場合は、許可を再確認して
再走査する。役割間の取得時点は独立する。

1役割あたり最大16,384区画、20万行、256 MiB、抽出候補4,096 ID。
原本と出力のための入力バイト数の2倍に行ごとに256バイトを加えた
見積りを64 MiB以内に制限する。照合用に読む権限外の写しも容量に含む。
上限に達した場合は `LOG_CAPACITY` で公開を止める。
変更のない間は定期的に許可と実体を再確認する。

## 失効と停止

SIGTERM、SIGINT、SIGHUP では自分の公開領域を撤去して正常終了する。
許可の変更・失効・確認不能は `AUDIT_LOOKUP_DENIED`、不正な行は
`LOG_INVALID`、世代の欠落や逆行は `LOG_ROTATION`、管理情報の
不整合は `AUDIT_INTEGRITY`、OS やファイル操作の失敗は `LOG_IO`。
許可の変更時や異常終了後は管理者がまず閲覧グループの検索権を
外し、プロセスの停止を確認する。専用ルート内で対象役割の公開
ディレクトリと作業ディレクトリ（`.authority` または `.content`）の
所有者・実体を確認して撤去する。既に読まれた内容と既存の FD は
OS の権限変更だけでは回収できない。
