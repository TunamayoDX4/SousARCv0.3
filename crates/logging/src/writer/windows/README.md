# Windows のログ原本と監査鍵

## 配置と起動

- ローカル固定ドライブの NTFS を使う。ドライブ直下から各要素を検査する。UNC、デバイスパス、SUBST の配下、再解析ポイント、大文字小文字を区別するディレクトリ、短縮名による別名参照は拒否する。既存の上位ディレクトリには走査、属性と所有権の読取が必要。
- Windows の起動アカウントが `Layout::log()`、`Layout::data()` と管理対象の各項目を所有する。ディレクトリには実行ユーザーの SID だけにフルコントロールを許可する単一の ACE が必要。既設のファイルは同じ SID にフルコントロール、または読取・書込・削除を許可する単一の ACE を受け入れる。DACL の継承を保護したディレクトリの下で、所有者と許可先が連続して一致する場合は継承も受け入れる。
- 配備時は起動ユーザーを確認する。サービスと保守処理は同一の Windows ユーザーで実行する。本番で Authority と Content を分離する場合は役割別のアカウントと保護された配置を使う。管理者権限や同一アカウントによる外部の ACL・ファイル操作は信頼境界の外にある。
- 既設の ACL が広すぎる場合や所有者が異なる場合は、運用を停止し、管理者が保護領域の内容と所有者を確認する。稼働中の ACL 調整は避ける。Writer は既設の権限を修復しない。新規作成は保護された DACL と所有者を作成要求に含め、取得したハンドルで再検査してから使用する。
- `log/`、`log-state/`、`log-state/maintenance/`、`log-keys/` に排他用の空ファイル `.sousarc.lock` を置く。保守処理と Writer は同じファイルをロックする。ロック中は削除共有を禁止し、通常の列挙と保守容量の計算からこの名前を除く。停止中もファイルを残す。ロック競合だけを保守引渡しの条件とする。

## ファイルの操作と限界

親ハンドルから一要素ずつ開く。ファイルの実体はボリューム番号と NTFS のファイル参照番号で識別する。再解析属性、複数リンク、別所有者、危険な DACL、予約名、代替ストリーム指定、確認不能な実体は固定の失敗にする。追記ハンドルには `FILE_APPEND_DATA` を使い、同時書込と削除共有を拒否する。保守側の容量検査は属性だけを要求する。読取ハンドルを保持中の改名・削除は共有違反で失敗し得る。区画の再試行は共通 Writer が管理する。

同一ディレクトリ内の切替は開いた元ファイルに対する `FileRenameInfo` で行う。既存の同名ファイルを上書きしない。上書きを許すのは状態ディレクトリのロックを保持している場合の `segments.tmp` から `segments.json` への置換だけ。既存の宛先を検査してから置換するため、同一ユーザーの別プロセスもロック規約を守る必要がある。

作成、改名、削除は `FILE_WRITE_THROUGH` を指定し、共通コードのファイル同期に加えてディレクトリの `sync_all` も実行する。失敗は固定のエラーにする。同期失敗の時点で名前が切り替わっている場合があり、状態ファイルと実体を再照合する。Windows のディレクトリ同期と電源断後の名前の永続性は実機の検証対象。ボリューム全体の強制同期には管理者権限が必要になる。

- [NtCreateFile](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/nf-ntifs-ntcreatefile)
- [FILE_RENAME_INFORMATION](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/ns-ntifs-_file_rename_information)
- [CreateFileW の書込方式](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-createfilew)
- [FlushFileBuffers](https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-flushfilebuffers)

## 実機での確認

統合後に通常の Windows ユーザーで、NTFS の一時領域を指定した使い捨ての環境で実行する。通常のテストは空の試験項目だけに ACL の変更を加える。シンボリックリンクの試験にはリンク作成権限が必要。

```powershell
cargo test --locked -p sousarc-logging --features authority-audit --lib writer::fs::
cargo test --locked -p sousarc-logging --features authority-audit --lib writer::fs::tests::rejects_reparse_points_in_ancestors_and_leaves -- --ignored
```

1. 両役割でログ 6 本の作成、追記、再起動、ACL 変更時の拒否、保守ログの回収、ロック解放を確認する。二重起動と別プロセスでのロック競合を検査する。仮の試験用ファイルに限り、別所有者、別 SID の許可、継承元の変更、ジャンクション、ハードリンクを各階層に設けて起動が失敗することを確かめる。
2. Authority の監査鍵を作成して再起動する。保護された操作を確定し、鍵の欠落や権限変更があれば再生成せず縮退することを検査する。Content に鍵領域が存在する場合は配備検査で拒否する。
3. 保守プロセスの強制終了、書込途中の停止、片側の同期失敗、同名の保存世代、空き容量とユーザー割当の枯渇を試す。PostgreSQL と Fjall の業務結果は別に確認する。監査予約は両側の同期成功まで残し、再配送では ID を維持する。
4. 使い捨ての仮想マシンで、一時ファイルの同期直後、状態の置換直後、区画の改名直後、鍵の初回作成直後に電源を切る。再開後に区画、管理情報、鍵世代、予約を照合する。破損した末尾への追記、世代番号の再利用、鍵の自動再生成、未確認の削除を検出した場合は配布を保留する。

## 統合時の確認

`writer.rs` から `#[cfg(windows)] #[path = "writer/windows.rs"] pub(crate) mod fs;` として取り込む。共通 Writer、`record.rs`、`writer/health.rs`、`audit/keys.rs` の OS 条件を合わせる。Unix 固有の試験、`nix`、閲覧用の受渡しはそれぞれの対象 OS に限定する。

`windows-sys` 0.61.2 では `Win32_Foundation`、`Win32_Storage_FileSystem`、`Win32_Security`、`Win32_Security_Authorization`、`Win32_System_IO`、`Win32_System_Threading`、`Win32_System_SystemServices`、`Win32_System_WindowsProgramming`、`Wdk_Foundation`、`Wdk_Storage_FileSystem`、`Wdk_System_SystemServices` を使う。`LocalFree` は `Win32_Foundation` にあるため、この実装単独では `Win32_System_Memory` は不要。

以下は `check-log-output` の許可表への追加候補。ABI のオフセット検査、OS が返したハンドルの所有権移譲、隔離した試験用ファイルへの書込に限定する。統合側で個別の式をレビューする。

```tsv
fixture-io	crates/logging/src/writer/windows/tests.rs		fn put (file : & mut File , bytes : & [u8])	file . write_all (bytes)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (FILE_NAMES_INFORMATION , FileName)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (FILE_NAMES_INFORMATION , FileNameLength)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (FILE_RENAME_INFO , FileName)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (FILE_RENAME_INFO , FileNameLength)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (FILE_RENAME_INFO , RootDirectory)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (Name , length)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (Name , units)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (Rename , bytes)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (Rename , name)
ntfs-abi	crates/logging/src/writer/windows/native.rs		-	offset_of ! (Rename , root)
ntfs-abi	crates/logging/src/writer/windows/native.rs		fn names (dir : & File) -> Result < Vec < String > >	offset_of ! (Name , units)
ntfs-abi	crates/logging/src/writer/windows/security.rs		fn check_owner (file : & File , dir : bool , user : & User ,) -> Result < bool >	offset_of ! (ACCESS_ALLOWED_ACE , SidStart)
owned-windows-handle	crates/logging/src/writer/windows/native.rs		unsafe fn own (handle : HANDLE ,) -> Result < OwnedHandle >	OwnedHandle :: from_raw_handle (handle)
```
