# 配備ツールのログ設定と出力

## 起動と操作

単体版は `sousarc-installer`、ワークスペース版は `cargo xtask` を使う。両入口は最初に `sousarc_startup::install_panic_hook()` を呼び、同期処理を `catch_startup_panic` で囲む。配備ツールの診断は CLI で完結する。

```rust
use sousarc_installer::diagnostic::{Diagnostic, Stage};
use std::process::ExitCode;

fn report(result: anyhow::Result<()>) -> ExitCode {
  match result {
    Ok(()) => ExitCode::SUCCESS,
    Err(error) => Diagnostic::new(Stage::Verify, &error).report(),
  }
}
```

`diagnostic::parse` は定義済みのコマンド名で引数を読み、ヘルプを標準出力へ送る。用法エラーは終了値 2、操作失敗は 1、成功は 0。作業中のエラーは `diagnostic::stage(result, task.stage())` を介してメニューに渡す。画面と L キーは同じ固定診断を使う。復元に失敗した場合は `RollbackFailed` で再試行を止める。進捗は `Progress::Updated.send()?` のように送る。

子プロセスは `child::command("openssl")` から作り、環境を明示する。Linux のユーザーセッションは `child::systemd("systemctl")` を使う。標準入出力を閉じた状態から、必要な応答だけを `child::capture(&mut command, 8192)?` で読む。Cargo の複数行は xtask の `compile::artifacts::run_artifacts` で行単位に制限する。子の標準エラーと Cargo の診断は破棄する。

## 設定と既設更新

```sh
cargo xtask config create --dest DIR --defaults
cargo xtask config edit DIR
cargo xtask check config DIR
sousarc-installer update authority --dest DIR --from PAYLOAD --sha256 HEX
sousarc-installer verify --dest DIR
sousarc-installer check startup --dest DIR
```

新規設定は `sousarc_config::validate` が返す役割別の `Inspection.logging` を TOML に変換する。既設の省略項目はサーバーの既定値を使う。編集では各役割の「ログ」欄を開き、レベル・容量・日数を設定する。監査の保持日数は Authority が 210 日、Content が 30 日。鍵交代と削除前後の照会期間は Authority 専用。保存前に役割別の設定と文書上限、公開 URL を再検証する。未知項目の削除は確認を要する。

`Layout::logging_directories()` は親から順に `log-state`、`log-state/maintenance`、Authority の `log-keys` を返す。署名対象の論理パスは既存の `Paths` を使う。旧配備の更新前の読込は欠けた管理ディレクトリを許容する。新規展開では実行時領域と一緒に作成する。更新では配備ロック下で既存の所有者と権限を検査し、欠けたディレクトリだけを作成する。配置後と `verify` は全管理ディレクトリを検査する。Unix では役割の実行ユーザーとグループ、ディレクトリ 0700、通常ファイル 0600 を要求する。リンクと特殊ファイルを拒否する。専用ルートでは両役割が同じ UID になるため、運用時の分離には個別の実行アカウントが必要。

`distribution::SourcePlan::update`、`stage_local`、`Pending::install` を通るローカル更新と、検証済み準備物の更新は同じ検査を使う。ログ、管理情報、保守引渡し、鍵と DB は成果物の入替・復元の対象外。既設更新で作った管理領域は復元時も残す。ログや鍵の初回作成、排他、予約の回収はサーバーが行う。

復元失敗時は管理者が配備先の親に残った所有者専用の `.deploy.*` 内の `recovery.json` と `previous` を確認する。記録は退避元と退避先の対応を示す。コンパイルの復元失敗では出力のステージに同じ記録が残る。プレビューの退避はワークスペース内の `target/xtask/preview-backups` にある。秘密のある記録を通常の診断に転記しない。

## K14 の接続と出力検査

- 署名配布では既存の `distribution::bundle`、`SourcePlan`、`Pending::install` を通す。新しい成果物の種類と署名対象は K14 で追加する。既存配備のログ領域を一括入替する操作は避ける。
- `diagnostic::parse` は定義済みヘルプ、`Diagnostic::report` は固定の失敗診断、`Progress::send` は固定進捗と検証済みの SHA-256 を担当する。`distribution::report` は検証後の役割・版・コミット・プロファイル・対象を照合用に出力する。
- `checks::Report::finish` と `write_warnings` は検査結果とプレビューの警告、`tui::run`・`bracketed_paste`・`RestoreTerminal::restore` は端末操作、`Failure::show_logs` は同じ固定診断の再表示を担当する。`interactive::configure` と `config::generate` は行入力の質問と選択肢を表示する。
- `xtask::main` は `check_log_output::Report` の相対ソース位置と固定原因を表示する。既存の `layout::runtime` の `--build-info` は署名照合用のバイト列。試験のファイル書込と子出力の捕捉は一時ルート内の合成入力用。
- 出力の許可表は統合担当が管理する。Linux は隔離した模擬 systemd・curl・Cargo と一時配備で確認する。実機の ACL、実サービスの journal、権限分離した運用配備は統合試験で確認する。
