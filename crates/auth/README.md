# Authority の認証と永続監査

Authority の実行入口では、認証設定の検査後、受付開始前に監査を接続する。発行元登録は待受の確保後に行う。監査の鍵・配送・本人照会は [監査の接続例](../logging/src/audit/README.md) を参照する。

## K12 の接続例

```rust
use sousarc_auth::{Auth, PreparedAuth};
use sousarc_logging::{Logger, audit::AuditHandle};
use sousarc_store::SharedStore;
use std::path::Path;

async fn prepare(
  store: SharedStore,
  config: PreparedAuth,
  issuer: &str,
  logger: Logger,
  data: &Path,
) -> anyhow::Result<(Auth, AuditHandle)> {
  let audit = AuditHandle::open(store.clone(), logger.clone(), data)
    .await
    .map_err(|code| anyhow::anyhow!(code.as_str()))?;
  let auth = Auth::from_prepared_authority_observed(
    store, config, issuer, logger, audit.clone(),
  ).await?;
  Ok((auth, audit))
}
```

- `store` は Authority の計測付き open で得た `SharedStore`。監査と認証の両方に **同じ Store と Logger の clone** を渡す。`AuditHandle::belongs_to` で両方の同一性を発行元登録前に検査する。Logger の役割は Authority に限定する。複数発行元は共有 DB・鍵ストアと保存先別の永続 ID で `open_with` を使う。発行元の識別子には既存の listener identity を維持する。
- `AuditHandle::open` の失敗は起動失敗。ハンドルが返った後の鍵・予約障害では権限追加を拒否し、失効を受け付ける。配送先の状態を点検し、`audit.run(signal)` を保存先ごとに一つ起動する。鍵不足時の通知と欠落記録は監査側が担当する。
- `auth.router()` を `/api/v1/auth` に、`auth.oauth_router()` を既存の OAuth 経路に接続し、完成した Router を `sousarc_transport::observation::wrap(app, logger.clone(), "")` で囲む。管理経路と MCP には同じ `auth.clone()` を使う。HTTP 終端、公開側の拒否、内部要求の認可判定、MCP 発行前の入力・対象検査は外側が担当する。認証側の `AccessCheck` は資格・セッションの検査結果、`DelegationIssue` は実際の発行結果を表す。
- 復旧開始と復旧メールは外側で `logger.recovery(op)` を一度だけ呼び、その制限付き文脈の中で処理する。認証側は同じ文脈を継承する。単独の Router では入口を補う。障害時は `recovery_failed()` で集約し、独立した定期処理から `logger.flush_recovery_failures()` を呼ぶ。SMTP、DB、子処理の結果を復旧要求に結び付けない。
- 停止時は受付を止め、要求を排出してから `auth.wait_for_commits().await` を停止期限内に実行する。提出済みの保護バッチは要求が切断されても子タスクで結果を確定する。続いて監査 worker を停止して `audit.drain_until(deadline)` を実行し、DB と writer を順に閉じる。
- 既存の `Auth::new`、`Auth::for_authority`、`Auth::from_prepared_authority` は互換用の初期化。監査がない場合は本番ビルドで保護操作を利用不能にする。権限の削除は継続する。非計測の業務試験はクレート内の `#[cfg(test)]` 専用コンストラクタを使う。Authority の MCP 試験でも、使い捨て DB、所有者専用の鍵ディレクトリ、捕捉用 Sink で監査付き初期化を使う。

## 確定と失敗

認証設定の取得・セッション確認・OAuth の公開情報取得は `application.log` の `resource.operation` に分類する。成功とセッション確認時の未ログイン判定は DEBUG にし、通常の 401 は HTTP 境界で観測する。レート制限は WARN、サービス障害は ERROR を維持する。`component.ready` は起動時の準備状況に使う。

[observation.rs](src/observation.rs) は抽出前の操作分類、確定済みの判定、取り消し時の観測を管理する。公開応答は既存の形式を維持する。権限発行は業務バッチと監査予約が同時に確定した場合だけ成功する。監査側だけの競合は `AuditHandle` 内で再試行し、既存の業務比較条件と排他的な Unix 秒の期限を維持する。

| 確定点 | 監査と応答 |
| --- | --- |
| 登録・プロフィール・ログイン・再認証・復旧証明・認証器追加と置換 | 登録時は `Change::Register` で割当てを記録する。本人証明と正本の照合を通過した場合だけ `User.key` から `VerifiedUser` を作る。不正な UUID は利用不能。失敗時のチャレンジ消費は拒否か障害として記録する。 |
| PAT 発行・再発行・一括出力権限 | 拡大は `Grant`、縮小は `Revoke`、同値は比較だけを行い `unchanged` とする。再発行は旧権限を維持する。 |
| OAuth 同意・コード交換・更新 | 同意は対象検査後に一度だけ消費する。コード発行は本人に帰属させる。交換と更新は `Token` で本人帰属を省く。再使用は実際の失効と交換拒否を区別し、予約参照が得られた場合だけ拒否行に付ける。 |
| ログアウト・失効・連携一括失効 | ログアウトは有効なセッションと正本を照合できた場合だけ本人に帰属させる。空の要求や既に失効した資格は `unchanged`。一括失効は同じバッチで一件と合計数を予約する。クライアント失効、再使用、委任利用、照会には本人帰属を付けない。 |
| 監査不能・競合・応答喪失 | `Applied` と `AppliedWithGap` は確定済み。後者は失効だけに許される。`NotApplied` は業務の再検証へ戻す。`Unknown` は別 ID の `DB_RESULT_UNKNOWN` を監査側が記録する。503 を返し、同じ業務更新を再送せず予約と業務上の受領記録を照合する。 |

[監査付き試験](src/observation_tests.rs) は専用の一時鍵・DB で予約、配送、固定項目、秘密値の不在を確認する。PostgreSQL の試験は独立した空のデータベースを一件ごとに用意して `SOUSARC_TEST_POSTGRES_URL` を設定し、`cargo test --locked -p sousarc-auth postgres_audited_consent_and_replay -- --ignored` を実行する。
