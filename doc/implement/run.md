# Web版を起動して「スプライト設定」を読む

リポジトリルートから操作する。RustとCargo、wasm32-unknown-unknownターゲット、wasm-pack、Node.js 24、npm、OpenSSLの開発ファイルと `req -addext` に対応するCLI、C/C++ツールチェーンとCMakeが必要。ブラウザはPasskeyに対応するものを使う。鍵ファイルを使う認証にはML-DSA-87対応のWebCryptoも必要になる。

検証に使った wasm-pack は 0.15.2。`wasm-pack --version` で確認し、同じ版を導入する場合は `cargo install wasm-pack --version 0.15.2 --locked` を実行する。

稼働中の環境を更新する場合は、[ビルド・配備・停止・再起動](deploy.md)の手順を使う。以下の URL は直下配備の例。ドメイン配下の特定のパスで使う場合は、[公開 URL と転送経路](public-url.md)を設定する。

## SSDF v9 への移行

正常な v9〜v15 を使う環境と新しい空の環境は移行不要。新規作成と本文保存は[関数対応の v10](function-cells.md#保存復元) を基本とし、[参照・輸出](document-references.md)には v11 以上、[表の検索と集計](table-functions.md)には v12 以上、[部分参照](reference-v13.md)には v13 以上、[本文関数・式言語3](body-functions.md)には v14 以上、[外部入力や表検索の式言語4](../research/v02-to-v03/v15.md)には v15 を適用する。保存済みの本文版を下げない。タイトルやタグだけの更新では本文の版を維持する。旧版では新しい形式で保存した本文を開けないため、[配備の更新](deploy.md)では両サーバーと Web の対応版を揃える。

v1〜v8 またはブロック形式の試験版 v9 が残る PostgreSQL 環境では、起動前に次を実施する。ブラウザーの旧下書きは[復旧時に版を確認](../../web/src/editor/session.ts#L248)し、必要なときだけ同じ [TypeScript 変換処理](../../web/src/migration/ssdfV9.ts) を読み込む。v10〜v15 で送信済みの下書きは元の要求 ID で再送する。保存形式、表の操作、検索は [SSDF v9 の表](table-v9.md) を参照。

1. Node.js 24 と Rust を用意し、リポジトリのルートでサーバー、Web、移行ツールをビルドする。DB 接続先は環境変数 `SOUSARC_DATABASE_URL` で渡す。自動初期化は行わない。既定の本文上限は展開後 128 MiB で、設定を変更している環境では各コマンドに `--max-bytes` でバイト数を指定する。
2. 書き込みなしの `check` を行い、変換件数と既存の表を調べる。削除済みや作業版の裏側にある原本も含めて `documents/body/` と `documents/working-body/` を対象にする。小規模な移行向けで、検査中は比較用の旧本文と変換済みの本文をメモリーに保持する。
3. 旧サーバーを停止して他の書き込みも止める。設定と DB のバックアップをアクセス制限した場所に保存する。別 DB に復元し、以下の検査・適用・検証を通してから移行先の DB でも実行する。件数・表のキー・文字・見出し・リンクを比較する。
4. 検証が通ったら v15 対応のサーバーと Web を一緒に起動する。以前のタブは再読み込みする。旧版のまま送信した未確定の作成・更新要求は元の要求 ID で受領記録を確認する。照合や変換の失敗時は端末の原本を保ったまま再試行できる。

```sh
cargo xtask dev-build
cargo build --locked -p sousarc-ssdf-migrate
target/debug/sousarc-ssdf-migrate check
# 書き込み停止、バックアップと復元試験の完了後に適用する
target/debug/sousarc-ssdf-migrate apply
target/debug/sousarc-ssdf-migrate verify
```

`apply` は全件を変換・検証してから、読み取った版・本文が一致することを条件に本文を一括更新する。確定後の読み戻しに続き、所有者別の検索索引を更新する。索引処理は別トランザクションで、失敗時は停止したまま原因を解消して `apply` を再実行できる。インライン形式の v9〜v15 は検査だけで本文を再保存しない。試験版 v9 は実セル直下の段落・ブロック画像を検出して変換する。段落のキーは廃止されるため、外部連携のノード一覧は再取得する。`verify` は旧版や試験版のセルが残っていれば失敗する。再適用で変換件数が0件になることも確認する。旧版に戻す場合は書き込み再開前に DB と設定と実行ファイルを同じ時点に戻し、旧サーバーを起動する。

このツールの接続先は PostgreSQL。JSON 単体の変換には `node scripts/upgrade-ssdf-v9.ts < old.json > new.json` を使える。未完成の下書きの文字列を保持するため、この処理だけでは保存時の全文検証を行わない。

## ビルドとローカル設定

開発用にビルドすると、両サーバーとWeb、初期設定、開発用のTLS証明書が `.sousarc/dev` に揃う。Gitの作業ツリーのルートで実行する。

```sh
rustup target add wasm32-unknown-unknown
cargo xtask dev-build
cargo xtask verify --dest .sousarc/dev
```

開発用CAは `.sousarc/dev/etc/sousarc/content/tls/public-ca.pem`。ブラウザーの開発用プロファイルでこのCAを信頼する。再ビルド時は同じ鍵と証明書を使う。別の配置先を使う場合は [ビルドと配備](deploy.md) を参照。

[設定のひな型](../../examples/local.toml)から、`etc/sousarc/authority/authority-server.toml` と `etc/sousarc/content/content-server.toml` を配備先に生成する。認証やメール配送を変更するときは前者を編集する。既定のFjallは `var/lib/sousarc/authority/db` と `var/lib/sousarc/content/db` に保存する。権威側をPostgreSQLに変更するには、権威側の `storage.driver` を `"postgresql"` に変更し、接続URLを環境変数 `SOUSARC_DATABASE_URL` に設定する。配信側のFjallも引き続き保全する。[設定の詳細](config.md)

中間生成物は通常 `target/` に置く。Orcaで中間生成物の保存先を変更する場合は、実行前に `export CARGO_BUILD_BUILD_DIR='/work/rust/targets/sousarc/{workspace-path-hash}'` を設定する。Windowsではハードリンクとアクセス制御リストに対応するNTFSを使う。[Cargoのビルド設定](https://doc.rust-lang.org/cargo/reference/config.html#buildbuild-dir)

Linux では初回配備とサーバーの再ビルドで `usr/bin/sousarc-logs` を自動で追加・更新する。`cargo xtask verify --with-logs --dest .sousarc/dev` で署名と対応するログ形式を確認できる。配備したユーザーは次のコマンドで開発用の原本を直接読める。同じ UID で両役割を動かす場合は、両方の監査原本も読める。

```sh
.sousarc/dev/usr/bin/sousarc-logs --root .sousarc/dev
```

旧配備の更新と旧公開物の回収は [ログの移行](logging.md#deploy) を参照。Windows で起動する場合は、配備前に [NTFS と所有者限定 ACL の条件](../../crates/logging/src/writer/windows/README.md) を確認する。

## 起動と登録

両サーバーを別々の端末で起動すると、ブラウザーから利用者を登録できる。Windowsでは実行ファイル名に `.exe` を付ける。メール配送の既定は無効。

```sh
.sousarc/dev/usr/bin/sousarc-authority-server serve --sousarc-root-dir=.sousarc/dev
.sousarc/dev/usr/bin/sousarc-content-server --sousarc-root-dir=.sousarc/dev
```

ブラウザで `https://localhost:8443/` を開き、「新規登録」に利用者 ID と表示名を入力する。パスキー、FIDO2 セキュリティキー、ML-DSA 鍵のいずれかを登録する。外付けキーを使う場合は「セキュリティキー（USB・NFC など）」を選び、OS またはブラウザーの案内に従う。ML-DSAでは暗号化した鍵ファイルを保存して選び直し、ログイン時にファイル用パスフレーズと認証用PINを入力する。登録時に表示される復旧コード8個を安全な場所に保管する。メールなしで登録した利用者は、認証器を紛失しても、未使用のコード1個で新しい認証器を登録できる。

YubiKey などを手元で試す場合は、[セキュリティキーの検証手順](../research/fido2/preflight.md)を参照。単体の検証画面と、一時 DB で動く本体の両方を利用できる。

### メール配送も試す場合

TOMLの既存の `[auth]` 節で `email_delivery_enabled` を `true` に変更し、次のSMTP設定を加える。下記は同じマシンで試す例。

```toml
email_delivery_enabled = true
smtp_host = "127.0.0.1"
smtp_port = 1025
smtp_tls = false
mail_from = "sousarc@localhost.test"
```

開発用受信箱を起動し、権威サーバーを再起動する。

```sh
python3 scripts/test-smtp.py --port 1025 --out "${XDG_RUNTIME_DIR:-/tmp}/sousarc-mail-$USER"
```

登録画面でメールアドレスも入力し、受信箱に届いた `.eml` をメール閲覧ソフトで開く。手続きを開始したブラウザで確認リンクを開くか、メールの確認値を入力してから認証器を登録する。外部SMTPサービスを使う場合は `smtp_tls = true` とし、サービスのホスト・ポート・送信元を指定する。認証が必要なら `smtp_username_env` と `smtp_password_env` に資格情報の環境変数名を指定する。

**既存環境を更新するとき**は、配送を継続する設置先で `email_delivery_enabled = true` を明示する。設定を省略すると、以前にSMTPの接続先を書いてあっても配送は停止する。メール確認済みの利用者は引き続きログインでき、新しく復旧手続きを始めるには配送の再開が必要になる。メールなしで登録した利用者は、配送を有効にした後も「メールなしで登録した方」からコードで復旧できる。

## 表示名を変更する・認証方法を追加する

ログイン後に利用者メニューの「オプション」を選ぶと、「ユーザオプション」の「プロフィール設定」が開く。ウィンドウを開いたまま文書を閲覧・編集できる。

- 表示名を変更するには、「プロフィール設定」で「表示名」を入力して「保存」を押す。保存すると利用者メニューにも新しい表示名が反映される。
- 認証方法を追加するには、「認証設定」の「ログイン認証方式」を開く。利用者メニューの「認証方法の追加」を選ぶと、この画面を直接開ける。登録済みの認証器で本人確認を済ませてから、新しいパスキー、FIDO2 セキュリティキー、ML-DSA 鍵のいずれかを登録する。外付けキーを使う場合は「セキュリティキー（USB・NFC など）」を選び、OS またはブラウザーの案内に従う。追加後は新旧どちらの認証器でもログインできる。[認証と復旧](auth.md)

外部アプリの接続を終了するには「認証設定」から「各種トークン・連携一覧」を開く。トークンの発行・再発行とHTTP・MCPの動作確認は「API設定」で行う。[外部連携を管理する](account-options.md)

## 所有者にサンプルを投入する

Fjall の使用中は権威プロセスをCtrl+Cで停止し、投入後に同じ設定で再起動する。PostgreSQLではサーバーを起動したまま投入できる。入力にはこのリポジトリのモックを使う。

登録したログイン ID は Authority の `var/lib/sousarc/authority/log-admin/owner` に UTF-8 で1行だけ用意する。実行ユーザーが所有する専用領域で、処理後はこのファイルだけを撤去する。旧スクリプト用の `--owner ID` は入力を受け付けるが、シェル履歴やプロセスの引数に ID が残る。Unix の Bash では次の例のように非表示で入力し、値を引数に渡さない。既存の依頼は上書きしない。

```bash
(
  set +x
  set -euC
  umask 077
  root=.sousarc/dev
  owner="$root/var/lib/sousarc/authority/log-admin/owner"
  test ! -e "$owner" && test ! -L "$owner" || exit 1
  IFS= read -rs -p 'ログイン ID を入力 ' login
  printf '\n'
  printf '%s\n' "$login" > "$owner"
  unset login
  trap 'rm -- "$owner"' EXIT
  "$root/usr/bin/sousarc-authority-server" seed-sprites --owner-file --sousarc-root-dir="$root"
)
```

画面を再読込し、WorkShop「SousARC」から「スプライト設定」を開く。「スプライトの文化」の下に教育・技術・通貨がある。検索語「受け取る」からは、通貨のページにある表のセクションへ移動できる。同じ所有者への再投入は二重登録を防ぐ。索引だけを作り直すときは同じ条件で `reindex --owner-file` を実行する。

別の所有者が既にサンプルを使っている場合は、`seed-sprites` に `--fresh-keys` を付けると、Book と Page の UUID を新しく発行して投入できる。既に投入済みの所有者には再投入しない。

## 文書や見出しへのリンクを使う

### 「基本」から検索して選ぶ

1. 「スプライトの生態」を編集し、本文にカーソルを置くか、リンクにしたい文字を選択する。「基本」から「内部リンク」を開く。
2. 「リンク先を検索」に「交換札」と入力して「スプライトの通貨」を選ぶ。検索欄を空にして一覧から選ぶこともできる。
3. ページの先頭に移動するには「文書全体」を選ぶ。節に移動するには「文書内を検索」に「仕組み」と入力し、見出し「交換札の仕組み」を選ぶ。クリックまたは Enter で挿入できる。
4. 保存して「閲覧に戻る」を選び、リンクを開く。文字を選んでいなければ、どちらも「スプライトの通貨」と表示される。

候補を選び直すには「リンク先の検索に戻る」を使う。取り消すには右上の「×」または Esc で閉じる。[検索方式と対象範囲](document-links.md#編集ツールからリンクを選ぶ)

### コピーしたリンクを貼り付ける

1. リンク元の文書を編集する。左のツリーでリンク先の文書を1回クリックし、Ctrl＋C（Mac は ⌘＋C）を押す。編集画面は開いたままになる。
2. 本文の段落で、リンクにしたい文字を選んで Ctrl＋V（Mac は ⌘＋V）を押す。文書の題名を使いたい場合はカーソルだけを置いて貼り付ける。
3. 特定の節へ移動するには、リンク先の本文見出しを右クリックし「見出しへのリンクをコピー」を選んで同様に貼り付ける。編集画面で追加した見出しは、保存後にコピーできる。
4. 保存して「閲覧に戻る」を選び、リンクをクリックする。指定した節が表示される。対象を別タブで編集中なら、その下書きの同じ節へ移動する。[詳しい操作と対象範囲](document-links.md)

## 文書をタブで読み比べる

今の文書を開いたまま別の文書を読むには、本文上部の「＋」で空のタブを追加し、左ナビの文書ツリーまたはタグ一覧で次の文書をダブルクリックする。タッチ画面では同じ行を2回続けてタップする。行にフォーカスしてEnterを押しても、操作中のタブに開く。同じ文書の別の節も、それぞれのタブで読み位置を保てる。

- **検索に戻る**　検索結果を選ぶと、本文の該当節が開く。「検索結果へ戻る」で、同じ語・範囲の結果をもう一度表示できる。
- **タブを切り替える・閉じる**　タブ名を選ぶか、タブにフォーカスして左右矢印で切り替える。Home・Endで先頭・末尾へ移動する。「×」またはDeleteで現在のタブを閉じると右隣、右端なら左隣が開く。最後の1枚を閉じると空のタブが残る。
- **本文を広く読む**　画面左下の🧭でナビを開閉する。デスクトップでは境界をドラッグするか、境界にフォーカスして左右矢印で幅を調整する。ダブルクリックすると初期幅に戻る。狭い画面は本文から始まり、ナビで文書を開くと全幅の本文に戻る。

### 左ナビで文書を選択して移動する

文書ツリーやタグ一覧の行を1回クリックまたはタップすると、本文を表示したまま行を選べる。選んだ行のタイトルには青い外枠が付き、本文に表示中の行は内枠で示す。行にフォーカスしてSpaceを押しても選択できる。前に選んだ行から画面上の範囲を選ぶにはShiftを押しながらクリックし、離れた行を追加・解除するにはCtrl（macOSでは⌘）を押しながらクリックする。

文書ツリーで選択した行の六点ノブをドラッグすると、選んだ文書がツリーに並んでいた順にまとまって移動する。親を選ぶと折りたたまれた子孫も一緒に移る。同じWorkShop内のPageは、異なる親やBookから同じ移動先に集められる。同じ親の下で並べ替える場合は、選択した行のノブにフォーカスしてAlt＋↑／↓を押す方法もある。

### 本文を左右・上下に並べる

2つの文書を同時に読むには、同じペインに2枚のタブを開き、片方のタブ名を本文の右端へドラッグする。分割位置の表示を確認して離すと、その文書が右側に開く。左端なら左側、上端・下端なら上下に並ぶ。分割後も、たとえば右側の本文だけを上下に分けられる。ペインに1枚だけあるタブをそのペイン自身の端へ落とすと、現在の配置を保つ。

| したいこと | 操作 |
| --- | --- |
| タブの順番を変える | タブ名をドラッグして、別のタブの左半分で離すとその前、右半分で離すとその後ろに入る。キーボードではタブにフォーカスしてAlt＋左右矢印を押す。 |
| 分割をまとめる | 別のペインのタブバーや本文中央へドラッグする。バーの余白と本文中央では末尾に入る。最後の1枚が移動したペインは閉じる。ドラッグ途中で取り消すにはEscapeを押す。 |
| ペインの幅や高さを変える | 本文どうしの境界をドラッグするか、境界にフォーカスして対応する向きの矢印キーを押す。境界をダブルクリックすると両側が等分される。 |
| 読みたい側で検索する | 対象の本文またはタブを選んでから、ヘッダーで検索する。その後、左ナビの行をダブルクリックすると、そのペインに文書が開く。 |

分割には、タブバーと余白に加えて各ペインの本文に全角約12字の幅と3行分の高さが必要になる。入れ子の分割で等分するとこの寸法を割る場合、境界は等分に最も近い位置で止まる。狭い画面や、分割が収まらない領域では、選択中のペインを全幅で読める。「表示ペイン」で切り替え、画面を広げると元の並びと分割比率に戻る。

同じブラウザタブを再読み込みすると、ログイン中の利用者を確認してタブの並び、ペインの配置と読み位置を復元する。選んだタブの本文は取得し直す。検索結果のタブを開くと、保存した検索語と範囲でもう一度検索する。ログアウト、セッション失効、利用者切替で閲覧タブの復元情報を削除する。削除済みの文書や閲覧権限を失った文書のタブは空になる。通信に失敗した場合は「再試行」で読み直せる。

## 子ページを作成・編集する

BookやPageの下に子ページを作ると、作成したページがすぐにツリーに追加され、同じペインの新しいタブで編集できる。

1. 親のBookまたはPageを開き、ヘッダの「子ページ作成」を選ぶ。ツリーから始める場合は、親の行のコンテキストメニューで「新規文書の作成」→「新規Pageの作成」を選ぶ。どちらも「新規Pageの作成」ダイアログが開く。
2. 「タイトル」を入力し、必要に応じて「ID（任意）」「一言要約」「概要」を入力する。作成を取りやめる場合は、「作成」を押す前にダイアログを閉じる。ページの保存や編集タブの追加は行われない。
3. 「作成」を押すと、入力した情報と初期状態の本文が親の下に保存される。文書IDを入力した場合はこの時点で確定する。親を開いたタブを残したまま、新しいタブに作成済みページの編集画面が開く。指定したIDは編集画面の「文書」タブで確認できる。

作成後は、ほかの保存済み文書と同じように本文やタイトルを編集し、「保存」で変更を反映する。表示タイトルと本文先頭の見出しは別々に編集できる。「閲覧に戻る」を選ぶと、そのタブで保存済みの文書を読める。既存のBook・Page・WorkShop Local Tag・Book Local Tagは、ヘッダの「編集」で現在のタブに開く。

文字を選んで「太字」「傍点」などを押すと、その場で閲覧時の書式を確認できる。「コードブロック」を挿入するとMarkdownが選ばれ、ブロック上部で言語を切り替えられる。本文のない文書には「本文を追加」で書き始められる。

### 画像を登録して本文に挿入する

1. 利用者メニュー「画像管理」から「画像をアップロード」を開き、PNG・JPEG・GIF・WebP のいずれかを登録する。
2. 子Pageの本文で「挿入」→「画像」から登録した画像を選ぶ。「ブロック画像」に切り替え、Alt と画像要素の説明を入力し、「サムネイルを利用」にチェックを入れて幅に `120px` を指定する。
3. 「挿入」→「保存」→「閲覧に戻る」の順に操作し、画像とキャプションを確認する。画像をクリックして原寸、ホイール拡縮、左ドラッグ、ホイールクリックを試す。
4. 画像が上下左右にはみ出すまで左クリックで拡大し、ドラッグ中に Esc を押す。表示位置が保たれ、ボタンを離しても拡大せず、次の左ドラッグで移動できることを確認する。待機中に Esc を押すと本文へ戻る。
5. Firefox では別のタブを開いておき、画像のドラッグ中に Ctrl+Tab でそちらに移る。移動先でマウスを動かしてから左ボタンを離し、元のタブに戻る。画像が切り替え前の位置で止まり、開き直さずにドラッグできることを確認する。

6. 段落の途中と表セルで画像を挿入し、既定のインライン配置、文字との下端揃え、本文で説明が隠れビューワに表示されることを確認する。段落では右クリックから配置を切り替え、取り消しと再保存を試す。セルでブロック画像が無効になることも確認する。

[画面例と操作](images.md) ・ [保存先と上限](config.md#画像の保存先と上限を変える)

### 枠とルビと色を試す

1. 子Pageの本文に「月影」と入力し、文字を選んで「挿入」→「折りたたみ」を開く。「夜の記録」と入力し、「初期状態を閉じる」をオンにして適用する。
2. 中の「月影」を選び直し、「挿入」→「囲み枠」で「重要」を選んで適用する。本文の一部だけを選んでも段落全体が入る。
3. 「月影」を選んで「基本」→「ルビ」で「つきかげ」を適用する。続いて「文字色」で `#36c`、「背景色」で `#fff0aa` を指定し、それぞれ「適用」を押す。
4. 保存して閲覧に戻る。「夜の記録」を押すと、重要枠の中に「月影」と読みが現れる。見出しの左の矢印でも配下を開閉できる。
5. 「つきかげ」で検索する。「月影」を含む抜粋から文書を開くと該当節が開く。枠の再設定や解除は、編集中に枠内を右クリックする。[画面例と操作の詳細](wysiwyg-v7.md)

### 表の見出しを設定してセルを結合する

「挿入」で「表を挿入」を選ぶと、先頭行を見出しにした2行2列の表ができる。表内をクリックして「テーブル編集」を開き、「ヘッダの位置」で「先頭行」「先頭列」「なし」を選ぶ。

1. 結合する範囲の始点をクリックし、Shiftを押しながら終点をクリックする。ドラッグや、セル内でのShift＋矢印キーでも範囲を選べる。見出し同士、または本文セル同士で長方形を選ぶ。
2. 選択範囲内で右クリックして「セル結合」を選ぶ。リボンでは「セルを結合」を押す。左上以外に値がある場合は確認が表示される。「結合する」を選ぶと左上の値だけが残る。「キャンセル」を選ぶと元の値をすべて保持する。
3. 結合セルを右クリックして「結合の解除」を選ぶか、リボンの「結合を解除」を押す。現在の値は左上に残り、ほかのセルは空になる。結合で消した値もまとめて戻すには、結合直後に「取り消し」を使う。

複数のセルを選ぶと、ドラッグでの移動や複製はできない。内容を別の場所に移すには「切り取り」、複製するには「コピー」を選び、貼り付け先で「貼り付け」を選ぶ。結合セルの一部だけが範囲に入っているときは、そのセル全体が収まるように選び直してからコピーや切り取りを行う。

ヘッダの位置を変更するとき、既存の見出し結合が新しい見出しと本文の境界をまたぐ場合は、該当セルが赤く表示される。赤いセルの結合を解除してから、もう一度ヘッダの位置を選ぶ。本文の結合だけが新しい境界をまたぐ場合は、その結合を解除して方向を変更する。この変更は1回の「取り消し」で戻せる。

### 選択した範囲の前後に行や列を増やす

表のセルを選ぶと、その上か下に1行、左か右に1列を増やせる。複数のセルを選んだ場合は選択範囲の外側に増える。

1. 選択範囲内で右クリックするか、Shift＋F10を押す。
2. 「行の操作」または「列の操作」を開く。上や左に入れるときは「挿入」、下や右に入れるときは「追加」を選ぶ。例えば、選択した範囲の下に空行を作るには「空の行を追加」を選ぶ。
3. 新しい行や列にカーソルが移ったら入力を始める。コピーした行や列を使う場合は、手順2で「クリップボードの行を追加」などを選ぶと、その内容が入る。

行や列を入れる位置に結合セルがまたがっていると、表は変わらず該当セルが強調される。結合を保つには、結合セル全体を選び直してから操作する。

### 表の中を移動してセル範囲を選び直す

別の範囲を選び直すときは、今の選択範囲の外からドラッグする。先にクリックして選択を解除する必要はない。

例として、結合していない4行4列の表を使う。「挿入」タブの「表を挿入」で作った表なら、右下のセルをクリックし、「テーブル編集」で「行を追加」と「列を追加」をそれぞれ2回押す。ここでは左からA～D列、見出しを含めて上から1～4行目と呼ぶ。

1. B2に「春」と入力し、Enterを押す。同じ列のB3に移るので、「夏」と入力する。Shift＋Enterを押すとB2の先頭に戻る。
2. B2の「春」の直後にカーソルを置き、Alt＋Enterを押して「桜」と入力する。B2の中で「春」と「桜」が2行に分かれる。
3. D2に「秋」と入力する。B2からC3までマウスの左ボタンでドラッグし、B2・C2・B3・C3の4セルが選択されたことを確認する。
4. D2の「秋」の上からD4まで一気にドラッグして離す。D2・D3・D4だけが選択され、元の4セルの内容は変わらない。
5. C3からB2まで逆向きにドラッグする。最初と同じ4セルを選んだ状態で、「基本」タブの「外部リンク」を開く。「外部リンク先」に例として `https://example.org/ref` を入力し、「リンクを適用」を押す。
6. 「保存」を押して「閲覧に戻る」を選び、ページを再読み込みする。B2とB3の文字にだけリンクが付き、C2とC3は空のまま、D2の「秋」にはリンクが付いていないことを確認する。

範囲の内側からドラッグすると、元の選択と内容が保たれる。選択中のセルで入力を始めるには、そのセルをクリックする。[表の外までドラッグしたときの動作](editor.md#マウスでのセルの選択)

### 端末下書きや保存結果を確認する

「端末に下書き保存済み」と表示された編集内容は、同じブラウザの同じ公開 URL で編集タブを再読み込みすると復元できる。[配置パスを変更](public-url.md#切替と切戻し)する前に、元の入口で下書きを保存しておく。編集タブを閉じた場合は、同じ文書の編集を開き、「この端末の別の下書き」から日時を選ぶ。

以前の作成画面に残した下書きは、作成用のタブを閉じた後も、同じ親の作成ダイアログで下書きの日時を選んで再開できる。初回保存の結果が不明な下書きは「保存を再試行」で確認する。すでに作成済みなら同じページが開く。ログアウトすると、その利用者の端末下書きを消去する。

編集中の「保存」で通信が切れた場合も「保存を再試行」で結果を確認できる。別のタブが先に保存していた場合は「最新版を確認」でタイトルと本文を読み、「自分の変更を最新版に適用」してから保存するか、「サーバーの最新版を使用」を選ぶ。自分と相手がどちらも本文を編集した場合、「自分の変更を最新版に適用」では自分の本文全体を採用する。

## 試験

ログの確認には [専用 TUI と本人照会](logging.md) を使う。開発時は `cargo xtask check-log-output` と `cargo test --locked -p sousarc-log-checks` で出力の逸脱と合成データの再掲を確認する。個別のサービスを起動した試験と隔離 DB の条件は [検証記録](logging-verification.md) を参照。

Rustの書式・静的検査と単体・契約試験、Webのビルド、型検査、単体試験をリポジトリルートから実行する。

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
cargo xtask dev-build web
npm --prefix web run typecheck:test
npm --prefix web test
```

SSDFを変更した場合は、WASM向けのコードも次のコマンドで検査する。

```sh
cargo clippy --locked -p sousarc-ssdf --target wasm32-unknown-unknown --lib -- -D warnings
cargo xtask test-wasm
```

### Webの型検査

初回と依存関係・SSDFの変更後は `cargo xtask dev-build web` で依存パッケージとWASM・型定義を更新する。`cargo xtask dev-build` でも同じ準備ができる。依存パッケージが導入済みで、`web/src/generated` の型定義が古い場合は `npm --prefix web run build:wasm` で再生成できる。

Webの実装やテストを変更したら `npm --prefix web run typecheck:test` を実行する。[テスト用設定](../../web/tsconfig.test.json)はアプリの `strict` と `noEmit` を継承し、ES2024で `src`、`tests`（単体・E2E・ブラウザー試験と補助コード）、Web直下の `*.config.ts`、SSDF移行スクリプト、依存先の型定義を検査する。通常のWebビルドは[アプリ用設定](../../web/tsconfig.json)でES2023の互換性も確認する。

`typecheck:test` では、戻り値の抜け、`override` の付け忘れ、未使用のローカル変数・引数、`switch` の意図しない次の分岐への移行も検査する。[E2Eの初期データ](../../web/tests/e2e/editor-library.ts#L47)だけが必要な場合は、[既存の試験例](../../web/tests/e2e/editor.spec.ts#L758)のように `async ({ page, library: _library }) => …` と書く。`library` を引数から外すと利用者登録とデータ投入が実行されない。

型検査の後に `npm --prefix web test` で単体試験を実行し、変更したブラウザー操作は該当するE2E試験で確認する。SSDFの変換や保存形式を変更した場合は `cargo xtask test-wasm` で往復変換も確認する。

### 公開HTTPSのE2Eを両方のDBで実行する

ブラウザーから公開HTTPS入口を通る試験を一通り実行すると、fjallとPostgreSQLの両プロジェクトを検証できる。初回起動と同じビルド環境に加え、Chromium・Firefox・WebKitの3ブラウザー、メール配送試験用の `python3`、PostgreSQL試験用の `psql` が必要。PostgreSQLは起動済みのUTF-8の試験DBを用意し、接続とスキーマの作成ができる利用者のURLを `SOUSARC_TEST_DATABASE_URL` に設定する。以下のURLは接続先に合わせて置き換える。

```sh
cargo xtask dev-build
(cd web && npx playwright install chromium firefox webkit)
export SOUSARC_TEST_DATABASE_URL='postgresql://sousarc@localhost/sousarc_test'
npm --prefix web run test:e2e
```

試験は `.sousarc/dev` から署名済みの実行ファイル、Web、ビルド情報と検証用の公開鍵を試験ごとに複製する。別の配備ルートを使う場合は `SOUSARC_ROOT_DIR` に絶対パスを設定する。一時ディレクトリ、ポート、開発用証明書、配送試験で使うSMTP受信箱は試験が用意する。PostgreSQLでは作成した試験専用スキーマを終了時に削除し、fjallでは一時DBを使う。片方だけ実行する場合は `npm --prefix web run test:e2e -- --project=fjall` または `npm --prefix web run test:e2e -- --project=postgresql` を使う。fjallだけならPostgreSQLの準備は不要。[Playwright設定](../../web/playwright.config.ts)・[試験用サーバーの起動処理](../../web/tests/e2e/harness.ts)

[公開CIMDを使うOAuth試験](verify-external-api.md#public-cimd)は、一時URLの自動配信か既存の公開URLを指定した場合に実行する。辞書を使う場合は[MCP検索の準備](verify-external-api.md#辞書を使うmcp検索を確認する)を参照。

### 画像挿入を試験する

上の HTTPS 試験と同じビルドと Chromium を使う。Fjall とリソースディレクトリだけなら次のコマンドで実行できる。S3 互換環境と大容量の試験は設定を指定した場合に実行する。

```sh
cargo test --locked -p sousarc-images -p sousarc-ssdf
cargo xtask test-wasm
npm --prefix web test
npm --prefix web run test:e2e -- inline-images.spec.ts images.spec.ts image-api.spec.ts table-v9.spec.ts --project=fjall
```

ビューワの操作とインライン画像の表示を調べる場合は、次の試験をリポジトリのルートから実行する。状態遷移は Node.js で、表示と入力は一時ページで確認する。インライン画像の表示試験では Chromium・Firefox・WebKit を使う。未導入のブラウザーはスキップされるため、実行結果の `skipped` を確認する。

```sh
node --test web/tests/viewer-machine.test.ts web/tests/image-viewer.test.ts web/tests/inline-image-view.test.ts
```

全構成では Playwright 用の `SOUSARC_TEST_DATABASE_URL` のほか、Rust 用の空の試験 DB または専用スキーマの URL を `SOUSARC_TEST_POSTGRES_URL` に設定する。検証には Moto の一時サーバーを使用した。Moto と boto3 のある環境で別端末から `moto_server -H 127.0.0.1 -p 19382` を起動し、次の操作を試験専用のシェルで行う。ここで使う鍵はローカルエミュレーターのダミー値である。

```sh
export SOUSARC_TEST_S3_ENDPOINT=http://127.0.0.1:19382
export AWS_ACCESS_KEY_ID=local-test AWS_SECRET_ACCESS_KEY=local-test
python3 - <<'PY'
import boto3, os
client = boto3.client("s3", endpoint_url=os.environ["SOUSARC_TEST_S3_ENDPOINT"], region_name="us-east-1")
client.create_bucket(Bucket="sousarc-test")
PY
cargo test --locked -p sousarc-images -- --include-ignored
SOUSARC_TEST_IMAGE_LIMITS=1 npm --prefix web run test:e2e -- inline-images.spec.ts images.spec.ts image-api.spec.ts table-v9.spec.ts
```

`SOUSARC_TEST_IMAGE_LIMITS=1` は、試験ごとに原本を合計256 MiB保存する。試験用の空き容量を確保する。Playwright は一時環境にユーザーを登録し、仮想認証器でログインする。試験後は一時サーバーを終了する。[インラインとブロックの切り替え](../../web/tests/e2e/inline-images.spec.ts#L142) ・ [表内の挿入](../../web/tests/e2e/table-v9.spec.ts#L208) ・ [画像の読み書きと削除](../../web/tests/e2e/images.spec.ts#L247) ・ [容量と認証の試験](../../web/tests/e2e/image-api.spec.ts#L28)

### SSDF v7 の編集と検索を試験する

上記のビルドとブラウザーの準備後、試験専用のPostgreSQLに `SOUSARC_TEST_DATABASE_URL` を設定して実行する。Fjallだけで試す場合は最後のコマンドに `--project=fjall` を加える。

```sh
cargo test --locked -p sousarc-ssdf -p sousarc-documents -p sousarc-search
cargo xtask test-wasm
npm --prefix web test
npm --prefix web run test:e2e -- v7-editor.spec.ts block-cursor.spec.ts
```

[新機能の試験](../../web/tests/e2e/v7-editor.spec.ts)は一時HTTPSサーバーの試験用アカウントで操作する。編集画面、閲覧画面、幅360pxでの色選択窓をPlaywrightの出力先に保存する。

### 文書と見出しのリンクを試験する

上記のビルドとブラウザーの準備を済ませてから実行する。1行目では検索から保存・再読み込み・移動までを一時HTTPS環境とFjallで調べる。PostgreSQLの試験用DBを設定したら、1行目に `--project=postgresql` を追加すると両方で実行できる。2行目は、検索の中断・再試行・狭い画面・選択復元を3ブラウザーで検査する。パスキー登録にはChromiumを使い、FirefoxとWebKitに渡すセッションは試験中のメモリ内だけに保持する。

```sh
npm --prefix web run test:e2e -- --project=fjall link-picker.spec.ts link-window.spec.ts editor.spec.ts:1231
(cd web && npx playwright test --config tests/e2e --browser=all --workers=1 link-window.spec.ts)
```

コピーと貼り付けも検査する場合は次の2行を実行する。1行目は一時HTTPS環境とFjallを使い、Chromiumで鍵ファイルの登録・再ログイン、リンクの保存、見出しへの移動、失敗時の挙動を確認する。2行目は認証を使わず、Chromium・Firefox・WebKitで編集画面の貼り付けを確認する。

```sh
npm --prefix web run test:e2e -- --project=fjall document-links.spec.ts link-guards.spec.ts
(cd web && npx playwright test --config tests/e2e --browser=all --workers=1 link-paste.spec.ts)
```

### PostgreSQLの個別試験とWASM往復を実行する

RustのPostgreSQL保存契約試験では、専用の空スキーマまたは空の試験DBのURLを `SOUSARC_TEST_POSTGRES_URL` に設定し、`cargo test --locked -p sousarc-postgres -- --ignored` を実行する。この試験は格納形式の版や制約を変更する。共通SSDFのWASM往復は `cargo xtask test-wasm` で検証できる。実行前にWebの依存パッケージをインストールし、SSDFと同じバージョンの `wasm-bindgen` CLIを用意する。

PostgreSQLで文書編集と通知を個別に試すには、以下の各コマンドに別々の空の試験スキーマを用意し、そのURLを `SOUSARC_TEST_POSTGRES_URL` に設定する。通知の試験は子プロセスを終了させ、同じDBに残ったイベントを別プロセスが再配送するまで待つ。

```sh
cargo test --locked -p sousarc-documents tests::editor::writer_contract_on_postgres -- --ignored --exact
cargo test --locked -p sousarc-documents hooks::tests::backends::postgres -- --ignored --exact
```

連携管理では、OAuthの更新と失効が同時に起きる場合と、DBを共有する複数の権威サーバーから短期MCP委任を管理する場合も検証できる。各コマンドに別々の空の試験スキーマを指定する。

```sh
cargo test --locked -p sousarc-auth postgres_migrated_oauth_family_revocation -- --ignored
cargo test --locked -p sousarc-authority postgres_delegation_management_across_issuers -- --ignored
```
