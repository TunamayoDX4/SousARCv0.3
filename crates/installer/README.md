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

`Layout::logging_directories()` は親から順に `log-state`、`log-state/maintenance`、Authority の `log-keys`、`log-admin`、`log-admin/used` を返す。署名対象の論理パスは既存の `Paths` を使う。旧配備の更新前の読込は欠けた管理ディレクトリを許容する。新規展開では実行時領域と一緒に作成する。更新では配備ロック下で既存の所有者と権限を検査し、欠けたディレクトリだけを作成する。配置後と `verify` は全管理ディレクトリを検査する。Unix の管理領域は役割の実行ユーザーとグループ、ディレクトリ 0700、通常ファイル 0600 を要求する。リンクと特殊ファイルを拒否する。専用ルートでは両役割が同じ UID になるため、運用時の分離には個別の実行アカウントが必要。

ログ自体の新規配備は 0700/0600。Linux の `layout.log()` だけは、役割の実行 UID を保ったまま専用の非ゼロ GID と 2750 にした場合、同じ GID の 0640 のファイルも許す。既存の 0600 も有効。Writer、配備検査、Reader は `sousarc-log-access` で FD の実体、所有者、権限、リンクと ACL を確認する。拡張アクセス ACL、デフォルト ACL、複数ハードリンク、特殊ファイルを拒否する。更新・検証で既存の所有権やモードは変更しない。

`distribution::SourcePlan::update`、`stage_local`、`Pending::install` を通るローカル更新と、検証済み準備物の更新は同じ検査を使う。ログ、管理情報、保守引渡し、鍵と DB は成果物の入替・復元の対象外。既設更新で作った管理領域は復元時も残す。ログや鍵の初回作成、排他、予約の回収はサーバーが行う。

復元失敗時は管理者が配備先の親に残った所有者専用の `.deploy.*` 内の `recovery.json` と `previous` を確認する。記録は退避元と退避先の対応を示す。コンパイルの復元失敗では出力のステージに同じ記録が残る。プレビューの退避はワークスペース内の `target/xtask/preview-backups` にある。秘密のある記録を通常の診断に転記しない。

## Linux のログ閲覧ツール

```sh
cargo xtask build logs --out OUT
cargo xtask installer all --out sousarc.tar.gz
tar -xzf sousarc.tar.gz
cd sousarc-installer
./sousarc-installer deploy authority --dest DIR --sha256 HEX
./sousarc-installer update authority --dest DIR --sha256 HEX
./sousarc-installer verify --dest DIR --with-logs
DIR/usr/bin/sousarc-logs --version
DIR/usr/bin/sousarc-logs --root DIR --role authority --file application.log
```

Linux では対象を省略した `cargo xtask build` と対話メニューの初期選択に両サーバー、WASM、閲覧ツールが含まれる。`build logs --out OUT` は閲覧ツールだけを `OUT/bin/sousarc-logs` に作る。既定は Release で、単体ビルドでは `--debug` も選べる。Linux 以外では明示した `logs` を拒否し、従来のビルド対象と配布形式を使う。

専用ルートには通常の `installer` アーカイブを検証して展開し、同梱の `payload` を使う。アーカイブと索引の SHA-256 は信頼できる別経路で受け取る。旧インストーラで索引 v3 を開けないときは作業を停止し、同じ配布版のインストーラを検証してから初めに戻る。索引の書き換えや実行ファイルの手動コピーは避ける。

`cargo xtask prepare all --release --out PAYLOAD` はシステム用で、配備先は `/` に限る。管理者は信頼できる `xtask` で `deploy --dest / --from PAYLOAD --sha256 HEX` を実行する。更新時は `update` に切り替える。

Linux のサーバー同梱物は索引 v3 を使う。役割数とサーバーのプロファイルにかかわらず `logs: true` は Release の閲覧ツール1本を表す。Web 単独の開発ビルドは v2。索引 v1・v2 の読取は継続する。準備物には `usr/bin/sousarc-logs` と `usr/share/sousarc/info/build-info-logs.json` の組を含める。管理者は準備物を実行せず、索引のパスと SHA-256、実行ファイルのハッシュ、ビルド情報の形式・版・対象・対応 JSONL 版・プロファイルを照合する。

Linux の v3 配布物では、新規配備時に `usr/bin/sousarc-logs` を配置する。通常の `update`、サーバーを含む `dev-build` とプレビューは、対象サーバーと一緒に閲覧ツールを追加・更新する。`deploy` で役割を追加するときは既設の閲覧ツールを保持する。`dev-build web` は閲覧ツールに触れない。

更新後の全サーバーがビルド情報の `log_schema_version` で JSONL v1 への対応を宣言していれば閲覧ツールを導入できる。片側ずつ通常更新する場合は、最後の未対応サーバーを更新した時点で自動的に導入する。閲覧ツールの導入を必須にするには `update --with-logs` を使う。未対応サーバーが残る場合や閲覧ツールを含まない旧索引の場合は、配備を変更する前に失敗する。

配備時に共通署名鍵で `manifest-logs.json` と `manifest-logs.json.sig` を同じ info ディレクトリに作る。署名入力は `sousarc-logs-manifest-v1`、NUL、一覧の原文の順。対象は閲覧ツールと専用ビルド情報の2件。実行ファイルは 0755、情報・一覧・署名は 0644。システム用は root 所有。検証は4ファイルの部分欠損・改変・権限違反を拒否する。通常の `verify` は全4ファイルがない場合を閲覧ツール未導入として扱う。導入済みの配備では `verify --with-logs --dest DIR` を使う。4ファイルが全て失われた場合も失敗し、配備は変更しない。

上の例は Authority だけを配備した場合。最後のコマンドは原本の読取権限を持つ UNIX ユーザーが対話端末で実行する。閲覧者は配備ルートを指定し、OS から読める役割の原本を開く。署名の検証は配備側で行う。委任は監査を含む6種類と保存世代を対象とする。原本には仮名と鍵世代が含まれ得るため外部提供は禁止。[役割ごとの委任と切り戻し](../../doc/implement/logging.md#delegation) ・ [旧公開物の回収](../../doc/implement/logging.md#retire-view)

## 配布 API と出力検査

`sousarc_layout::LogsPaths::managed(root)` は配置する4ファイルを返す。生成側は `LogsBuildInfo::generate(binary, BuildInfo::NATIVE_TARGET)` の結果を `LogsPaths::BUILD_INFO` に保存し、`distribution::bundle::write_v3(root, servers, web, mode)` で索引を作る。インストーラは `signature::stage_keys` の後で `signature::sign_logs(existing, stage)` を呼ぶ。`signature::verify_logs(root)` は公開鍵で署名と内容を照合し、検証済みの `LogsBuildInfo` を返す。権限とサーバーの対応版は配備処理で合わせて検査する。

- `diagnostic::parse` は定義済みヘルプ、`Diagnostic::report` は固定の失敗診断、`Progress::send` は固定進捗と検証済みの SHA-256 を担当する。`distribution::report` は検証後の役割・版・コミット・プロファイル・対象を照合用に出力する。
- `checks::Report::finish` と `write_warnings` は検査結果とプレビューの警告、`tui::run`・`bracketed_paste`・`RestoreTerminal::restore` は端末操作、`Failure::show_logs` は同じ固定診断の再表示を担当する。`interactive::configure` と `config::generate` は行入力の質問と選択肢を表示する。
- `xtask::main` は `check_log_output::Report` の相対ソース位置と固定原因を表示する。既存の `layout::runtime` の `--build-info` は署名照合用のバイト列。試験のファイル書込と子出力の捕捉は一時ルート内の合成入力用。
- 出力の許可表は統合担当が管理する。Linux は隔離した模擬 systemd・curl・Cargo と一時配備で確認する。実機の ACL、実サービスの journal、権限分離した運用配備は統合試験で確認する。
