# インストーラと配備処理の境界

## 作成

`cargo xtask installer [all|authority|content] --out FILE [--debug|--system]` は、新しい tar.gz を1個作る。通常は本番 Release、--debug は開発用 Debug、--system は Linux の / 用 Release。インストーラ自体は常に Release。tar の直下は sousarc-installer/、その中に実行可能な sousarc-installer（Windows は .exe）と payload/ を収める。出力に設定、署名鍵、証明書、DBは含めない。作成時にアーカイブと索引の SHA-256 を区別して表示する。

## 配備

`sousarc-installer deploy|update [all|authority|content] --dest DIR [--from DIR] [--sha256 HEX] [--interactive]`。--from は payload/ 自体を指し、省略時は実行ファイルに隣接する payload/ を使う。--sha256 は索引の検査用。引数なしは TUI。設定・検証は payload がなくても利用できる。新規展開の対象省略時は全同梱対象、更新では同梱と既設の共通対象。明示した対象が不足するときは失敗する。通常の更新は自動再起動しない。システム用の旧 prepare は従来の完全一致を維持する。

## 実装の契約

- xtask の compile::stage(workspace: &Path, stage: &Path, plan: &Plan<'_>) -> Result<()> は配置先を受け取らない。Plan は既存の型。通常の build.destination は "."、system は "/"。installer の build.command は "prepare" として既存の BuildInfo 読取互換を保つ。ローカルの deploy/update/dev-build/preview は従来の command を残す。
- sousarc_installer::distribution::bundle の write(root: &Path, roles: &[Role]) -> Result<String> は従来の v1。新設する pub fn write_v2(root: &Path, servers: &[(Role,bool)], web: Option<bool>, mode: Mode) -> Result<String> は v2 の索引を作りダイジェストを返す。bool は Release の意味。索引名は sousarc-bundle.json。サーバーは Authority、Content の順で含まれるものだけ。web は Content の Web。dev-build のみサーバーだけ又は Web だけがある。バイナリと JSON、Web 一式を列挙し、他のパスを許可しない。
- bundle::import(root: &Path, stage: &Path, expected: Option<&str>) -> Result<Contents> は root から専用空ディレクトリ stage に全体を検証コピー。Contents は pub(super) struct、pub fields は version: u32, servers: Vec<(Role,bool)>, web: Option<bool>, mode: Mode, digest: String。v1 も同じ戻り値で System。Linux の nofollow と単一リンク検査を維持。システム配備は Linux 限定。選択した対象のみ親側で公開する。
- 共通 UI の pub fn menu::run(root: &Path, standalone: bool, command: clap::Command, perform: impl FnMut(&crate::Task, &mut crate::Submission) -> anyhow::Result<crate::tui::Flow>) -> anyhow::Result<()> を両方から利用。root は xtask の workspace 又は単体版の実行ファイルの親。コマンド一覧は command の定義に従う。単体では deploy/update の options.from が None のとき隣の payload。共通 Task と InstallerArgs は lib.rs、コンパイル指定は request.rs。呼出元が処理し、UI は Cargo を実行しない。
- xtask の archive::create(workspace: &Path, args: &sousarc_installer::InstallerArgs) -> anyhow::Result<()> が配布物を作る。xtask の共通ロックは呼出元が取得する。ローカル配備は一時 payload を作り、圧縮を省いて同じ import を呼ぶ。
