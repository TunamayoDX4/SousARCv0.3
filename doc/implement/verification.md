# Web版の検証結果

[OAuth（CIMD）と認可画面の検証結果](../research/oauth-cimd/implementation.md) に、公開文書を取得した場合と試験データを使用した場合の結果を記録した。

ログ機能の実装後に行った [両 DB、出力の検査、TUI、配備と切り戻し、監査結果](logging-verification.md) を別に記録した。以下の各節は検証時点の版に対応する。

<a id="public-url-merge"></a>
## 複数階層への配備とマージ前の再検証（2026年12月30日）

[公開 URL の設定手順](public-url.md)に従い、単一階層、複数階層、ドメイン直下を同じ配布物で確認した。アプリの要求が意図せず直下へ移る例、配置パスが二重に付く例は見つからなかった。OAuth の検出3経路は仕様どおりオリジン直下から到達できる。[Orca の6担当と確認範囲](orca.md#public-url-merge)

### 配置パスと通信先

| 確認点 | 結果 |
| --- | --- |
| 公開例と深い階層 | Chromium の接続を試験用プロキシでループバックに限定し、`www.tmdx4-lab.jp:443` の `/sousarcv3`、`/apps/Arc-1.2_~/sousarcv3`、`/groups/lab/apps/api/v1/external` を Fjall と PostgreSQL で開いた。6通りとも 308 から 200 に移り、JS 5件、CSS 1件、WASM 1件を取得。再読込、発行者検出、パスキー登録、見出しへの移動を含む各21種類のパスのうち想定外は0件 |
| 直結・HTTPS 前段 | [入口](../../web/tests/e2e/public-url.spec.ts)で省略、直下明示、末尾のスラッシュ、親階層、同名の区間、途中の `.well-known` を確認。[別ポートの HTTPS 前段](../../web/tests/e2e/public-proxy.spec.ts)では隣接サイトとの分離、Host、Origin、認可サーバーと保護対象の検出、QUERY、旧 MCP を照合 |
| 画像・外部 API | [公開パス自体が `/api/v1/external` の試験](../../web/tests/e2e/public-resources.spec.ts)で同名の区間が重なっても REST 画像 URI をそのまま取得でき、MCP と内容が一致。[画像 URI の生成](../../crates/content/src/external/images.rs#L95)、[読取 URL の解析](../../crates/ssdf/src/document.rs#L212)、[リンクの配置一致](../../web/src/reader/linkService.ts#L21)を確認 |
| 辞書・Worker | IPADIC を両サービスに設定した追加38件が成功。1階層と3階層の検索でスナップショットと辞書9ファイルを取得し、サーバーへの切替なし。IPADIC-NEologd を権威だけに設定した4件は権威側で検索。別途、実辞書でブラウザー Worker とネイティブの出力が一致 |
| 編集・転送・復元 | 一時コピーで既存の試験を3階層に変更。文書の転送、参照、リンクと一括出力は27件成功、Fjall 専用の PostgreSQL 分1件は対象外。一括出力には Chromium、Firefox、WebKit を使用。6階層ではメール確認、再ログイン、文書とタブの復元、狭い画面を含む18件に成功し、配置外の通信は0件 |

### 調査で見つかった不具合と修正

- [公開ホストと RP ID](../../crates/config/src/public_url.rs#L7)には証明書の発行時と同じ DNS ラベル検査を適用した。[内部接続先](../../crates/config/src/server.rs#L219)の `/apps/..`、空のユーザー情報、ポート `0` は設定読込時に拒否する。配布版の `check config` は正常18通り、異常47通りを想定どおりに判定した。`check startup` はローカル証明書で確認できる正常17通りと異常47通りで一致した。
- [文書ダウンロード](../../crates/documents/src/mutations/portable/sessions.rs#L112)は HEAD で取得権を消費していた。修正後は HEAD を2回送った後も最初の GET が 200、次の GET が 404。ファイル名とサイズが GET と一致し、未認証の HEAD は 401。画像と辞書の HEAD でも [Content がサイズを保持](../../crates/content/src/main.rs#L384)する。
- [外部 API の未知の経路](../../crates/content/src/main.rs#L703)を汎用プロキシに渡すと、GET で空の 404、QUERY で 405 になっていた。修正後はどちらも JSON の `not_found` と 404 を返す。既知の検索経路の OPTIONS は 204。
- [Bearer の判定](../../crates/model/src/external.rs#L9)を共通化した。旧 MCP では半角空白を2個入れたときの応答が 401 から 200 に変わった。OAuth は [Rust のトークン交換試験](../../crates/auth/src/oauth/tests.rs#L681)で、空白1個と2個で同じ許可を参照できることを確認した。

HTTP の修正前後は、直下、`/apps/Arc-1.2_~/sousarcv3`、`/api/v1/external` と両 DB を組み合わせ、同じ6通りで比較した。実装前からある不具合も含む。

### 検証した版と範囲

- `77c69fa9ab28cf4d5f4b92653cc112aa21e8b33f` から Linux x86_64 の通常用とシステム用を Release ビルドした。両方でサーバー2本、ビルド情報3件、Web 143件の計148ファイルすべてが配布索引のハッシュと一致し、ビルド情報はすべて `dirty=false`。以後の差分はプレビューの試験、コードグラフ、文書のみ。
- [配備試験](../../scripts/test-installer.sh)はネットワークを切ったメモリ4 GiB のコンテナで実施。新規導入、直前の配布版 `87af565` と旧 `master` `0371865` からの更新に成功した。設定、鍵、DB を保持し、片側だけの変更を拒否。両側を合わせて `/apps/arc` で起動し、直下に戻して再起動した。配置先を6階層に変えた一時コピーでも旧 `master` からの更新に成功した。
- Rust は `3645af5c27c3b918ceece49851a955d298bd130c` で `cargo fmt --all -- --check`、ワークスペースの全機能を有効にしたテスト1,070件、全ターゲットの Clippy（`--no-deps -- -D warnings`）が成功。通常は除外する16件のうち、専用 PostgreSQL 11件、S3 互換ストレージ1件、辞書3件を別途実行して成功。残る1件は通知再起動試験の子プロセスとして実行した。
- Web はテストの型検査と単体試験836件、`cargo xtask test-wasm` が成功。Playwright は904件中895件が成功（Fjall 448件、PostgreSQL 447件）。失敗、再試行ともに0件。ローカルの S3 互換ストレージと画像上限の試験を有効にした。対象外の9件は、公開 CIMD が必要な8件と、Fjall 専用シナリオの PostgreSQL 分1件。上記の辞書・多階層の追加実行はこの件数に加算していない。
- コードグラフを更新し、追加検証で変更したコードと試験24ファイルを確認した。ルートの `Cargo.toml` は Graphify ではノードが生成されない。Cargo のメタデータでワークスペースの全22パッケージを確認し、22件のパッケージ別マニフェストをグラフでも照合した。

実サイト、公開証明書、実際の前段設定は未確認。外部公開する CIMD やトンネルは使用していない。[再試験の手順と前回の結果](#public-url)も参照。

<a id="public-url"></a>
## 指定パスでの公開と直下への切戻し（2026年12月30日）

[公開 URL の設定手順](public-url.md)に従い、`87af5654510a924cd3f9c5aeed4fbc9c20436b83` の Release 版を検証した。権威・配信・Web のビルド情報はすべて同じコミットで `dirty=false`。[Orca の分担と受入記録](orca.md#public-url-implementation)

### 指定パスでの動作

| 確認点 | 結果 |
| --- | --- |
| 公開 URL の例 | Chromium の試験用プロキシで `www.tmdx4-lab.jp:443` への接続をループバックの Content だけに転送した。Fjall・PostgreSQL ともに `/sousarcv3` から 308 が1回で `/sousarcv3/` が 200。JS 5件、CSS 1件、WASM 1件を同じ配置から取得。初回は 200、再読込では 304 も確認。パスキー登録、発行者の検出、クエリと断片付きの文書の表示までに観測した21種類のパスのうち、想定外は0件 |
| 入口・前段 | [同じ Web での直結試験](../../web/tests/e2e/public-url.spec.ts)で省略、直下明示、指定パスの末尾 `/` 有無、複数階層を確認。存在しない JS と配置外の要求は 404。[別ポートの HTTPS 前段](../../web/tests/e2e/public-proxy.spec.ts)では同居サイトとの分離、Host、Origin、QUERY の本文、再ログイン、旧 MCP と3本の検出経路を照合 |
| 検索 | 両 DB で辞書なし、IPADIC、IPADIC-NEologd の6件が成功。IPADIC は配置先のスナップショットと辞書9ファイルを取得し、サーバー検索への切替なし。NEologd は権威で処理。別途、実辞書でブラウザーの Worker とネイティブの検索結果が一致 |
| 閲覧・編集 | [下書き](../../web/tests/e2e/draft-store.spec.ts)の復元候補と削除を直下・2種類の指定パスで確認。単独試験用のページにも `publicPath.ts` を配信するように修正した。直下でホスト直後の `/` を省いた URL の貼り付けも Chromium で再検証した |
| 参照の表示位置 | 旧版でも起きていた、参照の取得後に選択箇所が画面外へ移る現象を直下と指定パスで再現した。[フォーカスが残っている参照](../../web/src/references/ReferenceView.tsx#L141)だけ表示位置を補正し、[取得完了後に10か所を順番に確認](../../web/tests/e2e/reference-usages.spec.ts#L19)する試験を両配置で実施 |
| 文書の移送と参照 | 既存試験の入力 URL と監視先を一時的に `/sousarcv3` に合わせて27件成功。鍵ファイルによる再ログイン、リンクの貼り付け、転送先での表・式の再計算、参照元と利用箇所、Chromium・Firefox・WebKit での一括出力を確認。Fjall 専用の鍵ファイルとリンクのシナリオは、別途 PostgreSQL でも直下と指定パスで成功 |
| リンク索引の移行 | 旧版 `c9292332` で同じ本文に直下の URL、指定パスの URL、`sarcdoc:` を保存し、両 DB で旧版の直下 → 更新版の指定パス → 更新版の直下を実行。旧形式6から[形式7](../../crates/documents/src/index.rs#L402)に再構築した後も本文と版番号は一致。順引き・逆引きを1段と2段で照合し、その時点の基点に合う URL と `sarcdoc:` だけが解決された |
| 外部 API | [REST と MCP](../../web/tests/e2e/public-resources.spec.ts) で同じ文書と画像を再取得。誤った Host と Origin、別配置の読取 URL を拒否。`verify-external-api --public-url` でも配信を経由して確認 |
| OAuth | [ログインと同意](../../crates/auth/src/oauth/tests.rs#L476)、[コード・更新・アクセスの対象照合](../../crates/auth/src/oauth/tests.rs#L590)は試験用クライアント情報で実行。実配信でも発行者、各 endpoint、MCP と REST の 401、別配置を指定した交換・更新要求の拒否を確認 |
| 新規配備・更新 | [隔離試験](../../scripts/test-installer.sh)で通常版とシステム版を検査。通常版は旧版からの更新も実施。片側だけの指定では設定検査・起動検査・非対話更新を拒否。両設定をそろえた再更新で原文を保持し、指定パスで起動。両キーの削除後に元の TOML のハッシュと一致し、同一配布物で直下への復帰に成功。統合時には v1 準備物でも[権限と相互 TLS](../../scripts/test-system-deployment.sh)を確認 |

### 全体試験と再検証

最終版の Playwright は890件中881件成功（Fjall 441件、PostgreSQL 440件）、失敗・再試行ともに0件。除外9件の内訳は公開 CIMD が必要な8件と、Fjall 専用シナリオの PostgreSQL 分1件。ローカルの S3 互換ストレージと画像サイズ上限の試験も有効にした。途中の並行実行で時間切れになった参照元表示と認証器追加後のログインは、最終版で各3回の単独実行も成功した。

署名済みの配備先を `SOUSARC_ROOT_DIR` に指定する。PostgreSQL は試験専用の接続先を `SOUSARC_TEST_DATABASE_URL` に設定する。実辞書で試すときは [Authority・Content の両方に同じ辞書を指定する](verify-external-api.md#辞書を使うmcp検索を確認する)。

```sh
npm --prefix web run test:e2e -- public-url.spec.ts public-proxy.spec.ts public-resources.spec.ts draft-store.spec.ts reference-usages.spec.ts oauth-cimd.spec.ts
# 全体試験。S3 の試験には SOUSARC_TEST_S3_ENDPOINT にテスト用のループバック URL を設定する。
SOUSARC_TEST_IMAGE_LIMITS=1 npm --prefix web run test:e2e -- --workers=4 --retries=1
scripts/test-installer.sh normal.tar.gz system.tar.gz
scripts/test-installer.sh previous.tar.gz system.tar.gz normal.tar.gz
```

- `cargo test --locked --workspace` と全機能有効時の各回で1,065件成功、失敗0件、既定の除外16件。除外のうち PostgreSQL 11件、ローカル S3 互換ストレージ1件、実辞書3件は個別に成功。残り1件は親試験から起動する子プロセス。
- Rust の書式検査と Clippy、`cargo xtask test-wasm`、ShellCheck、Web の型検査、Web 単体836件が成功。
- Linux x86_64 用の通常版は31,857,469バイト、システム版は31,857,445バイト。両アーカイブ、索引、各148ファイルのハッシュを照合し、同梱物がツール、索引、サーバー2本、ビルド情報3件と Web 143件だけであることを確認した。通常版のインストーラが要求する最大の glibc シンボル版は 2.39。
- `x86_64-pc-windows-gnu` と `x86_64-apple-darwin` 向けに installer、xtask、config、startup、transport、model、ssdf の `cargo check --all-targets` が成功。macOS 用 C 依存には Zig を使用。両 OS の実機での動作は未確認。
- Graphify 0.9.61 で14,181ノード、39,474辺を再生成。ルートの `Cargo.toml` は従来どおり0ノードのため、22パッケージを `cargo metadata` で照合した。グラフ対象外の設定例、OpenAPI、HTML は原文と生成物を直接確認した。

検証はローカルと隔離コンテナで実施した。実サイトの証明書・前段設定・ネットワーク経路は未確認。外部に公開する CIMD は指定せず、トンネルも開いていない。[公開 CIMD による外部クライアントの同意から失効まで](../../web/tests/e2e/oauth-cimd.spec.ts#L32)は別途確認が必要。

<a id="installer"></a>
## インストーラの作成、隔離配備と更新（2026年12月30日）

[インストーラ](installer.md)の統合版 `f7cf0a163cd5ca2830bf88b2d7c84ea6937fa322` を、変更のない作業ツリーでビルドした。Rust 1.100.0、`x86_64-unknown-linux-gnu`。通常用とシステム用の両方でサーバーと Web は Release。ビルド情報の Git コミットを照合し、両方で `dirty=false` を確認した。配備・更新試験の変更は `ab8b936` まで含む。[Orca の作業記録](orca.md#installer)

| 確認点 | 結果 |
| --- | --- |
| 作成物 | 通常用 32,638,660 バイト、システム用 32,638,767 バイト。展開前に両方の SHA-256 を照合。ツールは 8,123,992 バイト。v2 索引の147ファイルはサーバー2本、ビルド情報3件、Web 142件（WASM 2件を含む）。全件のパス・ハッシュと実行属性を別途照合。設定・DB・証明書・秘密鍵の混入なし |
| 実行時の依存 | 展開場所とは別の作業ディレクトリで `PATH=/nonexistent` とし、証明書を発行せず `deploy`、`update`、`verify`、設定の作成・検査が成功。`strace -f -e execve` で配備・更新とも単体ツールの起動だけを観測。インストーラの要求する最大の glibc シンボル版は 2.39 |
| 隔離試験 | [試験スクリプト](../../scripts/test-installer.sh)を実行。Docker の `postgres:18-trixie`（glibc 2.41）、メモリ 4 GiB、スワップなし、ネットワークなし、Git・Cargo・rustc・Node.js・npm・wasm-pack・GCC・make なし。通常用は一般ユーザー、システム用はコンテナの `/` に管理者で配備。cgroup 全体のピークは通常用 528,531,456 バイト、システム用 527,253,504 バイト。小規模な起動試験であり本番負荷の測定は含まない |
| 差し替え | 開発中に生成した同じ v0.3.0 の別ビルドから統合版にも更新。Authority だけを更新して Content と Web が旧版のまま残り、続いて Content と Web が新版に変わることを確認。全対象の再適用も実行。コンテナのピークは 630,939,648 バイト。旧版と新版のビルド情報を別々に復元するよう試験を修正して再実行した |
| 保持と拒否 | ローカル変更を加えた設定、TLS、署名鍵、画像、初回起動でできた両サービスの DB をハッシュで照合。誤った索引ハッシュ、指定対象外のファイルの改変、既設の改変を拒否。配布物がない状態の `verify` も確認 |
| 実起動 | 各更新の前後で署名、設定、SSDF 版、起動条件を検査。更新前と全更新後に両サーバーを起動し、HTTPS で画面の 200 と未認証 `/api/v1/auth/me` の 401 を確認。サーバーの `--build-info` は配備先の JSON とバイト一致 |
| TUI | 疑似端末で Authority 版を作成。展開先と異なるディレクトリから同梱 TUI で新規展開し、アップデート中に待受ポートを 9443 から 9444 に編集。保存後の TOML と署名を検査。xtask 側ではローカルビルドが完了してから配備先を入力し、新規展開に成功 |
| 旧準備物 | `prepare` から生成した Authority・Content・両方の v1 を [Linux システム配備試験](../../scripts/test-system-deployment.sh)に渡し、権限、署名付き更新、既定ルートの起動、相互 TLS を確認 |

再試験はビルド機に Docker と `postgres:18-trixie` イメージを準備し、空の出力先を指定する。3引数目を使う場合、通常用の最初のファイルには更新前の別ビルドを指定する。

```sh
cargo xtask installer all --out normal.tar.gz
cargo xtask installer all --system --out system.tar.gz
scripts/test-installer.sh normal.tar.gz system.tar.gz
scripts/test-installer.sh previous.tar.gz system.tar.gz normal.tar.gz
```

- `RUST_TEST_THREADS=4 cargo test --offline --locked --workspace --all-features --no-fail-fast -j 6` で1,038件成功、失敗0件、既定の除外16件。初回は別ビルドの並行実行中に xtask の起動先が見つからない失敗と模擬 systemctl の失敗があり、実行ファイルの再ビルドと試験時間を分けて再実行した。既定の試験スレッド数でも xtask・単体版・layout の250件を再実行して成功した。
- `cargo fmt --all -- --check`、両クレートの全ターゲットの Clippy（`-D warnings`）、ShellCheck が成功。Windows GNU と macOS の x86_64 向けは全ターゲットの `cargo check` が成功。macOS の C 依存には Zig を使用。両 OS での実行、実際の運用サーバーや実サービスの操作は未実施。
- Graphify 0.9.61 でコードと試験を再抽出。14,054 ノード、39,005 辺。再実行後もルートの `Cargo.toml` は従来どおり0ノードだった。ワークスペース内の22パッケージと単体版の lib・bin、xtask からの依存は `cargo metadata` と各マニフェストで確認した。

<a id="v15-close"></a>
## 文書・関数・参照の完了時の確認（2026年12月24日）

[6段階の実装と修正8件](../research/v02-to-v03/handoff.md)の完了にあたり、`29c1ad7` で再検査した。製品と試験は修正統合版 `c4c5aa9` と同一。今回の [Orca の分担](orca.md#v15-close)で更新したのは文書のみ。

| 対象 | 結果 |
| --- | --- |
| Rust | `cargo test --offline --locked --workspace --all-features --no-fail-fast -j 6` の再実行で1,011件成功、失敗0件、既定の除外16件。`cargo fmt --all -- --check` も成功 |
| Web | `web/` で `npm run typecheck:test` と `npm test` が成功。823件成功、失敗・除外0件 |
| WASM | `CARGO_NET_OFFLINE=true cargo xtask test-wasm` で、SSDF v10〜v15 の式と参照を含む Rust・WASM・エディタ間の往復と保存要求のバイト一致を確認 |

Rust 初回は1,010件成功、1件失敗。[xtask の試験で一時実行ファイルを起動する箇所](../../crates/xtask/src/compile/tests.rs#L90)が `Text file busy` で停止した。`compile::tests::stage_authority_only_and_web_only` を単独で実行し、続けて同じ条件で全体を再実行すると両方成功した。原因は未確定。製品・試験コードや判定条件は変更していない。[文書参照の実サーバー試験](#v15-reference-e2e)と [Fjall の追試](../research/v02-to-v03/audit-v15/repair/fjall-timing.md)は先行作業の結果。

### コードグラフの照合

Graphify 0.9.61 で `graphify update .` を2回実行した。ローカルの質問履歴は実行中だけ退避して戻した。両回とも構造に変更はなく、[レポート](../../graphify-out/GRAPH_REPORT.md)と [JSON](../../graphify-out/graph.json) は実行前とバイト単位で一致した。グラフの基点は `c4c5aa9`。統合前の master `6e05b35` から追加・変更された Rust、TypeScript、JavaScript のソースと試験367ファイルはすべて `source_file` に現れ、`src/static-doc/` も59ファイル収録している。

13,735ノード、38,239本の関係のうち、抽出した関係は36,320本、推定した関係は1,919本。ルートの [Cargo.toml](../../Cargo.toml) はワークスペースの定義で、再実行しても抽出ノードが0件という既知の警告が残った。依存関係の確認にはマニフェストも参照する。

<a id="v15-fixes"></a>
## 文書参照の8件を修正（2026年12月23日）

[中断時の調査](../research/v02-to-v03/audit-v15/repair/verification.md)を受け、`bb4ac29` から[Orca の3担当と親](orca.md#v15-fixes)で修正した。製品と試験の統合版は `c4c5aa94a715bd383773d22253beef41fcc4eb66`。番号は[調査時の受入条件](../research/v02-to-v03/audit-v15/repair/README.md#修正の順序と完了条件)と同じ。

| 番号 | 回帰試験と確認した結果 |
| --- | --- |
| 1 | [抜粋の7例](../../crates/ssdf/src/document/resolution/tests/excerpts.rs#L32)で、式が選んだ C の本文を残し、C のスニペット・目次から D への要求は0件。通常輸入と併用すると順序によらず輸入側だけに D の本文または取得不能の診断が出る。9列目は先頭から計算に必要なときだけ読み、結果は16。残りの行数、節ごとの字数、省略記号を使い切った表と、次の節で表を再掲する場合も確認した。 |
| 2 | [元の式の判定](../../crates/ssdf/src/document/resolution/tests/partial/inputs/causes.rs#L28)と [Book の検査](../../crates/documents/src/api/reference_health/tests/causes.rs#L60)で、通常輸入と直接入力の両方が同じ文書・原式を指し、修復後は検出0件。利用側の演算で生じた失敗は利用側を指す。 |
| 3 | [WASM の参照・表示・試算](../../crates/ssdf/tests/wasm.cjs#L727)で48段成功、49段でその配置だけ上限。引用とリスト項目、通常参照と選択式、浅い再掲と深い再掲の入れ替えを確認した。独立した出力42を維持し、[失敗した配置での確定](../../web/src/editor/bodyFunctions.ts#L47)を止める。 |
| 4・8 | [購読と要求](../../web/tests/reference-client.test.ts#L120)の17件で外部競合時の自文書目次、送信前の購読、移動前の失敗、遅着、終了などを確認。追加の Chromium 試験でも外部応答待ちの間に目次が表示され、409・500の後も未保存の見出し変更に追従した。 |
| 5 | [139,731文字の文書名を10か所に使う例](../../crates/documents/src/api/reference_usages/tests/capacity.rs#L40)で全10件を取得。保存した題名は維持し、一覧だけを先頭256文字と「…」にした。 |
| 6 | [107文書・54,784個の解除済み ID](../../crates/documents/src/api/reference_usages/tests/capacity.rs#L89)で利用箇所と輸出候補の応答がそれぞれ4 MiB 以内。最後の ID を指定した絞り込みと候補末尾の集計が一致した。 |
| 7 | [健全性と検索の比較](../../crates/documents/src/api/reference_health/tests/causes.rs#L182)で、節の順序を反転し通常参照と式を比較した。17段では未検査1文書・原文検索1件・展開検索0件、16段では順に0・1・1。 |

### 統合版の実行結果

- `cargo test --offline --locked --workspace --all-features --no-fail-fast -j 7` は1,011件成功、失敗0件。既定で除外される16件は専用 PostgreSQL、辞書、画像ストレージ、補助プロセス、手動の性能比較を含み、今回の成功数に含めていない。
- `cargo fmt --all -- --check` と `cargo clippy --offline --locked -p sousarc-ssdf -p sousarc-documents --tests --all-features -- -D warnings` が成功。`CARGO_NET_OFFLINE=true cargo xtask test-wasm` で参照・式、エディタとの往復、保存要求のバイト一致を確認した。
- `web/` で `npm run typecheck:test`、`npm test`（823件成功、失敗・除外0件）、`CARGO_NET_OFFLINE=true npm run build` が成功。WASM は既定の release と `SOUSARC_WASM_PROFILE=debug` の両方でビルドした。
- 別に、ループバック上の一時的な Vite ページで Chromium の実 Worker と両ビルドの WASM を使用した。参照先と一覧の通信を試験用応答に置き換え、4・8の条件で待機していた抜粋が C までを読み、D を要求しないことを確認。参照元画面で候補の前後移動、選択の維持、名前検索、409から新しい版の再取得も確認した。release では抜粋から選択式を連ね、参照16段で末尾を表示し、17段では16件を取得した時点で要求が止まった。この観測は Web 単体試験の件数に含めていない。
- [コードグラフ](../../graphify-out/GRAPH_REPORT.md)は `graphify update .` で再生成し、変更したコード・試験48ファイルを収録。13,735ノード、36,320本の EXTRACTED 関係と1,919本の INFERRED 関係を確認した。ルートの `Cargo.toml` は基点と同様に0ノードで、再実行後も警告が残る。自動で読み込まれるローカルの質問履歴は生成時のみ読み込み対象から外し、元の場所に戻した。

<a id="v15-auth"></a>
### 試験用証明書とユーザー認証の確認

利用者の指定で、`c8da044` の別コピーから `cargo xtask dev-build --dest` で試験専用の配備先を作り、`cargo xtask verify` で両サービスと Web の版を照合した。localhost 用の Web、権威サーバー、クライアントの各証明書を対応する CA で検証した。さらに [E2E の起動処理](../../web/tests/e2e/harness.ts#L279)で試験ごとに証明書を発行し、HTTPS とサービス間の相互 TLS の起動確認を通した。

Chromium 159.0.8154.6 で、[既存の鍵ファイルによる登録・再ログイン手順](../../web/tests/e2e/document-links.spec.ts#L40)だけを一時的に取り出して実行した。Fjall と一時 PostgreSQL の双方で、試験用ユーザーの ML-DSA-87 鍵ファイル作成、保存したファイルの確認、登録、ログアウト、再ログインに成功した。`/api/v1/auth/me` はログアウト後401、再ログイン後200、再読み込み後200、終了前のログアウト後401。ブラウザーの証明書の扱いは[既存の試験設定](../../web/playwright.config.ts#L14)に合わせ、OS の信頼設定には変更を加えていない。

ユーザー鍵、試験ごとの証明書、アカウントと DB は試験終了時に破棄し、サーバーを停止した。試験用の配備物とその開発用証明書は Git 管理外の専用ディレクトリに残した。文書参照試験の[既定の登録方式](../../web/tests/e2e/editor-library.ts#L29)はパスキーのまま。

<a id="v15-reference-e2e"></a>
### 文書参照の実サーバー試験（2026年12月24日）

**再実行を含めて全72枠が成功し、除外は0件。** PostgreSQL の初回36件と、他の試験を並行させずに再実行した Fjall の36件を、事前に列挙した DB・ファイル・試験名と照合した。欠落も重複もなかった。

実行時の HEAD は `fcef90f`。`cargo xtask verify` で前回の試験用配備物が両サービス・Web とも `c8da044` であることを確認した。この2版の `crates/` と `web/` に差分はない。試験専用の配備先を `SOUSARC_ROOT_DIR` に指定し、[通常の E2E 手順](run.md#公開httpsのe2eを両方のdbで実行する)で一時環境を起動。Fjall とローカルの一時 PostgreSQL を並行して各1ワーカーで実行した。

| 対象 | Fjall 初回成功 | PostgreSQL 初回成功 |
| --- | ---: | ---: |
| [文書参照・目次・出典](../../web/tests/e2e/document-references.spec.ts#L12) | 11 / 11 | 11 / 11 |
| [部分参照・計算・検索・編集](../../web/tests/e2e/reference-partial.spec.ts#L29) | 22 / 23 | 23 / 23 |
| [参照元と輸出候補](../../web/tests/e2e/reference-usages.spec.ts#L19) | 2 / 2 | 2 / 2 |
| 合計 | 35 / 36 | 36 / 36 |

初回は71件成功、1件失敗、除外0件。[Fjall の展開検索から文中参照を開く例](../../web/tests/e2e/reference-partial.spec.ts#L295)で、検索結果から開いた参照が表示領域に入った後も「取得中…」のまま、[Leader の表示確認](../../web/tests/e2e/reference-partial.spec.ts#L314)が5秒で時間切れになった。同じ試験は単独で3回、Fjall 全体の再実行で1回成功した。製品コード、試験、待ち時間は変更していない。初回の遅延の原因は特定できていない。

[Fjall の時間切れの追試](../research/v02-to-v03/audit-v15/repair/fjall-timing.md)では、遅延を加えない対象試験51回で時間切れは0件。区間計測では画面内の通知から `Leader` の表示まで中央値96ミリ秒、並行実行時の最大は約1.24秒。最長の回は参照先の本文取得と版照合が時間の92%を占めた。いずれかの要求を意図的に保留すると同じ症状を再現できた。初回の原因は未確定。

再実行する場合は、上記の環境を用意し `web/` から次のコマンドを使う。各 DB の全件実行は先頭2行、時間切れになった例の単独確認は最後の行。

```sh
npm run test:e2e -- --project=fjall --workers=1 document-references.spec.ts reference-partial.spec.ts reference-usages.spec.ts
npm run test:e2e -- --project=postgresql --workers=1 document-references.spec.ts reference-partial.spec.ts reference-usages.spec.ts
npm run test:e2e -- --project=fjall --workers=1 reference-partial.spec.ts:295 --repeat-each=3
```

**ML-DSA-87 による追加確認**　Chromium で各 DB 5件、計10件成功。試験コードの一時コピーで、登録処理だけを[鍵ファイルの登録・ログアウト・再ログイン](../../web/tests/e2e/document-links.spec.ts#L40)に差し替えた。対象3ファイルとサーバーの起動処理は元と同一。以下の5例は既存の72枠にも含まれるため、追加確認を合計に加えていない。

- [編集中の競合と取得失敗](../../web/tests/e2e/document-references.spec.ts#L202)の2例で、409後も自文書目次が未保存の見出しに追従し、500後も別の折りたたみを開くと外部目次を取得できた。
- [通常輸入と直接入力](../../web/tests/e2e/reference-partial.spec.ts#L341)が同じ原式を指し、利用側と出力キーが同じ別文書の式 `1 / 0` を編集画面で開けた。
- [参照元の2例](../../web/tests/e2e/reference-usages.spec.ts#L19)で、139,731文字の題名を保持したまま10か所を挿入キーで開けた。輸出候補と利用箇所のページ移動、解除済み ID の検索、版変更時の再取得も確認した。

試験後は両サービスと一時 PostgreSQL を停止し、試験ごとの証明書・ユーザー鍵・DB を破棄した。前回用意した試験専用の配備物とその開発用証明書は維持した。

<a id="v15-audit"></a>
## 関数・参照・本文リンクの再検証（2026年12月22日）

[初回実装](#v15)後の `1305dbc` から、[Orca の3担当](orca.md#v15-audit)と親でソース確認、再現、修正、再検査を行った。対象は E5・C3・A3・A4 と、これらを使う編集・転送・外部 API。修正後の製品コードと試験は `0606fcd3343a6d43e313add94c5cf3745213ad70`。

### 見つけた問題と回帰試験

| 対象 | 再現と修正後の確認 |
| --- | --- |
| 外部入力の選択 | 入力だけを変更しても改行が CRLF から LF に変わる、同一の式を挿入するとフォーカスが外れる、保存後に項目順だけの違いが変更扱いになる問題を修正。[式原文](../../web/src/editor/FormulaDialog.tsx#L24)と[入力の比較](../../web/src/editor/equal.ts#L2)を確認した。範囲を照合できないときは[入力の確定](../../web/src/editor/FormulaInput.tsx#L84)を無効にする。[ダイアログの試験](../../web/tests/formula-picker.test.ts#L26)と[保存中の入力変更](../../web/tests/editor-session.test.ts#L1952)を追加した。 |
| 再取得 | 外部入力付きの関数を選んでも「再取得」を押せなかった。[ツールバーの判定](../../web/src/editor/Toolbar.tsx#L410)を直し、[セルと文中関数からの操作](../../web/tests/e2e/formula-input.spec.ts#L55)で元の値が24→25→26、合計に1を加えた表示が73→74→75と追従した。保存ボタンは無効のまま、保存済み本文も同一。 |
| 参照の深さと検索 | [選択したブロック](../../crates/ssdf/src/document/resolution/project.rs#L475)を介すと49段目まで表示された。入れ子の深さと検索除外を引き継ぎ、[48段まで成功し49段で制限](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L451)される。`result()` でも[出典を表示しながら検索からは除外](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L405)した。 |
| 正規表現・集計と外部セルの連鎖 | Rust 開発版のスタック不足を[式の解析・評価の分離](../../crates/ssdf/src/document/formula.rs#L1247)などで解消した。[多段の検索と集計](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L498)と[参照を拒否された表の隣の出力](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L534)を検証。別途、非最適化 WASM では1文書に16式を連ねると15文書目で異常終了した。[SSDF の非最適化 WASM に限りスタックを2 MiB](../../crates/ssdf/build.rs#L1)とした。[17文書の試験](../../crates/ssdf/tests/wasm.cjs#L726)で展開上限を診断し、独立した式は3を返した。 |
| 本文リンク | 小さな不正リンクのある本文で検査枠を使い切り、後続ページのリンク切れを見逃した。[実際の展開量](../../crates/ssdf/src/document/external/links.rs#L22)を数え、[検出は1→2件、未検査は2→1文書](../../crates/documents/src/api/reference_health/tests.rs#L1007)。複数の不正指定に非 v7 の UUID が混在するときも検出する。 |
| 訪問上限と個別修復 | 参照先とリンク先が同じ場合と、文書全体のリンクがアンカー付きのリンクに先行する場合で上限判定が変わった。[同じ利用文書から同じ宛先への訪問を1回にまとめ](../../crates/documents/src/api/reference_health/scan.rs#L65)、[2,048回の境界](../../crates/documents/src/api/reference_health/tests.rs#L1061)で未確認0件。[未保存の編集を含む下書き](../../web/tests/reference-inspection.test.ts#L225)で同じ URL の2個目だけを修正し、Undo も確認した。 |
| 転送・競合 | 競合する式の入力先だけを変えると差分が空だった。[入力の指定も差分に含め](../../crates/document-archive/src/merge/body.rs#L215)、[3配置で両側の選択](../../crates/document-archive/src/merge/tests.rs#L783)を照合。プレビューで直接入力の4か所が未解決と表示されたため、[式と入力の指定を確認できるようにした](../../web/src/reader/DocumentBlocks.tsx#L90)。初回修正で独立した式まで隠れたので、直接入力のある式だけに限定。[同じ文書内の独立した計算](../../web/tests/linked-inputs.test.ts#L95)と[適用前の取得0件、複製後の参照先](../../web/tests/e2e/document-transfer.spec.ts#L489)を再検証した。 |

### 実行環境と結果

- `https://localhost:8443` の稼働版は SSDF v14。ログイン画面から登録画面への遷移だけを確認し、登録・更新は行わなかった。v15 は専用のディレクトリに `cargo xtask dev-build --dest` で構築し、`cargo xtask verify --dest` で両サーバーと Web の版と署名を検証した。画面試験はローカル HTTPS で一時ユーザーと試験用データを使用した。
- Rust ワークスペース992件成功。通常対象外16件のうち、空の PostgreSQL データベースを個別に使う11件、Lindera 辞書・検索・計測3件、ローカルの Moto による S3 互換試験1件も成功。残る [delivery_worker](../../crates/documents/src/hooks/tests/process.rs#L17) は再起動試験が子プロセスとして実行した。手動の計測は実行を確認し、速度の比較評価は行っていない。
- SSDF、documents、document-archive、ssdf-migrate の全機能有効時に502件成功。書式、4クレートの Clippy、WASM 向け Clippy、`cargo xtask test-wasm` が成功。多段の式を Chromium・Firefox・WebKit で開発版とリリース版の WASM に渡し、全6通りで同じ診断と独立した計算結果を確認した。
- Web の型検査2種と単体798件が成功。転送の確認画面を幅720pxで開き、入力先の詳細を開閉して横にはみ出さないことを確認した。
- 画面試験は Fjall・PostgreSQL 各112件、計224件成功。実サーバーを使う10ファイルは一時領域に複製し、元の試験との一致を確認した。`5c9df50` で204件成功後、WASM と転送表示の再修正を含む `0606fcd` で再実行した。この版では150件成功の時点でプロセスが終了シグナルを受けたため、PostgreSQL の残り4ファイル62件を再実行した。元の `web` から実行した Vite の3ファイル20件を合わせ、`--list` とプロジェクト名・ファイル名・試験名を照合した。重複8件、漏れ0件、失敗0件。
- `graphify update .` で13,571ノード、37,744辺。重複 ID、接続先のない辺、以前の収録ファイルの欠落は各0件。ルートの `Cargo.toml` はワークスペース定義のみのため従来と同じ0ノードの警告が出た。CSS はソースと画面で確認した。

[初回と共通の実行手順](#再実行)を使い、全機能有効時の検査には `-p sousarc-document-archive` を加える。通常対象外の試験には[試験用サービス](run.md)と[辞書2種](lindera.md#検索比較の再現)を用いる。

<a id="v15"></a>
## 式への直接入力・本文リンク検査・旧表検索（2026年12月22日）

[前回の引き継ぎ](../research/v02-to-v03/handoff.md)で挙げた4件を[3担当と親](orca.md#v15)で実装した。`44137d74880614ec3414a9ba4b498d7f575a0fa0` を専用の一時ディレクトリへ `cargo xtask dev-build --dest` で構築し、`cargo xtask verify --dest` で両サーバーと Web の版・署名を照合した。既存の開発環境には配備していない。`dbc49e7` で転送・移行試験と版のコメントを追加した。

### 確認した動作

| 対象 | 結果 |
| --- | --- |
| E5　外部入力 | [輸出した合計を関数セルに渡す](../../web/tests/e2e/formula-input.spec.ts#L83)と72＋1で73。式を変えず実セルに切り替えると24＋1で25。取り消し、やり直し、解除、取寄の文字範囲の照合、表の配置制約、同一領域の出力ごとに別の入力を保存する操作を確認 |
| E5　参照と再計算 | [参照元と健全性](../../web/tests/e2e/reference-partial.spec.ts#L502)から式を開ける。[REST・MCP](../../web/tests/e2e/external-api.spec.ts#L1399)では元の値を更新し、単独・一括の閲覧と展開検索で73→74を照合。輸出解除後は診断を返し、独立した表を表示。読み取り拒否、型の明示変換、循環、画像の出所も[Rust で検査](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L57) |
| E5　転送と移行 | [Book 転送](../../web/tests/e2e/document-transfer.spec.ts#L489)のプレビューで追加取得0件。輸入先と取寄先を複製先に付け替え、文中範囲を再照合した。複製先だけの変更で数値と装飾付き実セルが更新される。[v9〜v15 の混在](../../crates/ssdf-migrate/src/tests.rs#L93)では旧試作の v9 を変換し、v15 の保存バイトを維持。[部分編集](../../crates/documents/src/mutations/external_edit/tests.rs#L1680)でも必要なときに v15 に更新 |
| C3　本文リンク | [同じ段落の切れたリンク2個](../../web/tests/e2e/reference-partial.spec.ts#L531)を2個目から修正し、保存後に再検査すると2→1→0件。同じキーを使う正当な取寄を維持。[対象と未確認の扱い](document-links.md#book-で本文リンクを点検する) |
| A3・A4　検索 | [v0.2 の12例](../../crates/ssdf/tests/wasm.cjs#L541)が関数セル、インライン関数、ブロック関数ですべて一致。[入力画面](../../web/tests/e2e/table-functions.spec.ts#L328)で不正な正規表現は確定できず、`row_name` と正規表現を組み合わせると18。保存・再読込後も先頭行は見出し。[直接入力を検索語にした試験](../../crates/ssdf/tests/wasm.cjs#L711)でも一致 |

### 統合時の修正と検証範囲

- 深い参照でデバッグ版のスタックがあふれたため、[外部入力と行名検索](../../crates/ssdf/src/document/formula.rs#L1139)の処理を分けた。上限を変えず、[式の依存が連なる試験](../../crates/ssdf/src/document/resolution/tests/partial.rs#L405)と[ブロックを16段まで読み、17段目で止める試験](../../crates/ssdf/src/document/resolution/tests/partial/inputs.rs#L372)が成功。表や節の取寄を試算するときは [`selected().blocks()` を使う](../../web/src/editor/bodyFunctionDraft.ts#L16)ように修正した。
- Rust ワークスペースは985件成功、通常対象外16件。うち PostgreSQL 専用11件は試験ごとに空の DB を作り全件成功。残る5件は辞書・性能測定3件、S3 互換環境1件、他試験が起動する補助プロセス1件。SSDF、documents、ssdf-migrate の全機能有効時は463件成功。移行試験を拡張後に同パッケージの3件を再実行。書式検査、3パッケージの Clippy、Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致も確認した。
- Web の型検査と単体793件が成功。画面試験は Fjall と PostgreSQL の構成で重複を除き各111件、計222件成功。仮サーバーの一時データをメモリー上に置くためテストを作業ツリー内に複製した。複製先で Vite を起動した3ファイルの20件中18件が失敗したため、同じ3ファイルを元のディレクトリで再実行し20件すべての成功を確認した。失敗した18件はすべてこの中に含む。試験用 PostgreSQL は終了時に停止した。
- `graphify update .` 後は13,550ノード、37,645辺。変更した Rust、TypeScript、CJS とクレートの Cargo.toml を収録した。更新前に収録されたファイルの欠落と接続先のない辺は0件。ルートの Cargo.toml はワークスペース定義のみで、従来と同じ0ノードの警告が出る。

### 再実行

リポジトリのルートで実行する。画面試験は[試験用サービスの準備](run.md#公開httpsのe2eを両方のdbで実行する)に従い、`SOUSARC_ROOT_DIR` に検証済みのビルド先、`SOUSARC_TEST_DATABASE_URL` に試験用の空の PostgreSQL を指定する。Vite を起動する試験も元の `web` から実行できる。

```sh
cargo test --workspace --locked --no-fail-fast -- --test-threads=3
cargo test --locked -p sousarc-ssdf -p sousarc-documents -p sousarc-ssdf-migrate --all-features -- --test-threads=3
cargo xtask test-wasm
npm --prefix web run typecheck:test
npm --prefix web test
npm --prefix web run test:e2e -- --project=fjall --project=postgresql --fully-parallel --workers=3 \
  body-functions.spec.ts function-cells.spec.ts formula-input.spec.ts table-functions.spec.ts \
  document-references.spec.ts document-transfer.spec.ts reference-editor.spec.ts reference-conflict.spec.ts \
  reference-partial.spec.ts external-api.spec.ts
npm --prefix web run test:e2e -- --project=fjall --project=postgresql --workers=2 \
  function-clipboard.spec.ts reference-picker.spec.ts reference-lifecycle.spec.ts
```

<a id="document-export-audit"></a>
## 文書の一括出力の再検証と修正（2026年12月22日）

[使い方と許可設定](document-export.md) ・ [Orca の分担](orca.md#document-export-audit) ・ [初回の統合試験](#document-export)

### 修正した2件

| 症状 | 修正と確認 |
| --- | --- |
| 文字列を指定する `resolution` に `{"source":null}` を渡すと Web・REST が HTTP 200 を返し、MCP も受理した | [共通の解決指定](../../crates/model/src/external/batch.rs#L18)で文字列だけを読み、`source` と `resolved` に限定。[Web と内部処理](../../crates/documents/src/external/tests/exports.rs#L51)で配列・数値・真偽値・null・不明な文字列も拒否。省略時の解決済みと単独読取りのクエリー指定を維持した |
| 個別指定が257件のとき REST が HTTP 400 を返し、Web と OpenAPI の 413 に一致しなかった | [対象の検査](../../crates/content/src/external/batch.rs#L25)を修正。[256件はハンドル照会に進み、257件は照会前に拒否](../../crates/content/src/external/tests/batch.rs#L118)。[Web と REST で型違いは 400、件数超過は 413、MCP はいずれも引数エラー -32602](../../web/tests/e2e/external-api.spec.ts#L1313)を確認した |

### 統合試験

- [SSDF の各ノード](../../crates/ssdf/tests/external.rs#L819)を選択し、式や参照のない複合原稿では平文・注釈付き出力が原文と解決済みで一致した。[委任範囲を変える試験](../../web/tests/e2e/external-api.spec.ts#L1272)では同じ利用者の広い範囲で展開した直後でも、狭い範囲の出力に対象外の情報が混ざらなかった。許可範囲外の文書を含む要求では、原文、解決済みのどちらも文書を一部だけ返すことはなかった。
- `cargo test --workspace --locked --no-fail-fast -- --test-threads=3` で967件成功。通常対象外の16件のうち PostgreSQL 専用11件は個別の空 DB で実行してすべて成功。残る5件は辞書・性能測定3件、S3 互換環境1件、別試験から起動する補助プロセス1件。SSDF 全機能有効時の246件、書式、変更対象の Clippy、`cargo xtask test-wasm` の保存往復も成功した。
- Web の単体779件と型検査が成功。Playwright は最初の23件が成功した後、ディスク待ちを減らすため中断。試験コードを変更せずに作業ツリー内へ複製し、仮サーバーの一時データをメモリー上に配置して全件を再実行した。Fjall と PostgreSQL で各77件、計154件成功。各 DB の内訳は ZIP 6件、PAT の切替1件、外部 API 20件、API 検証画面19件、MCP 4件、閲覧5件、画像6件、連携7件、復元用転送9件。ZIP は Chromium・Firefox・WebKit で保存して確認した。
- `graphify update .` 後は13,381ノード、37,039辺。変更したコードと試験の6ファイルを収録。前回収録したファイルの欠落と接続先のない辺は0件。ルートの `Cargo.toml` は前回と同じく0ノードの警告が出た。

### 開発プレビューでの確認

1. `https://localhost:8443/` の更新前の稼働版は `85d361b`。両サービスを停止して配備ルートと PostgreSQL を非公開の領域に退避し、停止時点のダンプを隔離した PostgreSQL 18 に復元できた。既存の配備先を `cargo xtask update --dest "$root"` で更新し、元の作業ツリーからプレビューを起動した。権威・配信・Web とも `a483e675e7e02599bfd017e0ddcb71fdd8388ba8` の未コミット差分なし、SSDF 14。既存の文書は移行していない。
2. サーバーの一括出力を一時的に有効化。Chromium の仮想パスキーで専用利用者を新規登録し、ログアウト後に再ログインした。専用の Workshop・Book に[本文関数の原稿](../../crates/ssdf/tests/fixtures/body-functions.json)と[利用側の原稿](../../crates/ssdf/tests/fixtures/linked-inputs.json)を保存した。本文関数の数値出力を輸出し、別ページの本文と表で輸入すると合計72と加算後73になった。
3. 同じ PAT で一括出力を許可・解除・再許可した。REST と MCP の単独読取り・一括読取りの Markdown、重複しない題名、節とノード、指定順、原文 SSDF を照合。Web で保存した解決済み ZIP 4ファイルと原文 ZIP 7ファイルは CRC が正常で、全3文書の Markdown と原文 JSON が REST と一致した。解決指定の型違いと257件の拒否も再確認した。
4. 試験文書の輸出を外すと通常は `missing_export`、厳格指定は HTTP 422 と MCP のツールエラーになった。輸出を戻すと厳格指定でも正常に読めた。
5. 設定を元に戻して再起動した。許可済み PAT でも一括取得は HTTP 403、MCP の一覧と Web メニューから一括出力が消え、単独取得は解決済みのまま。試験用 PAT を失効させ、REST と MCP の HTTP 401、有効な PAT が0件、ログアウト後の未認証を確認した。専用利用者と試験文書は開発用 DB に残した。
6. 両サービスの稼働プロセスと配備した実行ファイルを照合した。設定・証明書・鍵は退避時と一致。開発用 CA で HTTPS を確認し、配信中の Web 全142ファイルが検証済みの配備物とバイト単位で一致した。

<a id="document-export"></a>
## 文書の一括出力と閲覧形式の既定値（2026年12月22日）

[操作と出力形式](document-export.md) ・ [Orca の分担と取込版](orca.md#document-export) ・ [REST と MCP の例](external-api.md#文書の一括取得)

統合版 `525f9364563bfbba8da5b04d42429262d9f9519a` を専用ディレクトリに `cargo xtask dev-build --dest` で作成し、両サーバーと Web の署名・版を `cargo xtask verify --dest` で確認した。この時点では既存の開発環境を更新していない。[再検証後の配備結果](#document-export-audit)を参照。

| 確認したこと | 結果 |
| --- | --- |
| [閲覧と構造取得](../../crates/content/src/external/resolution.rs#L8) | 文書・節・ノードに解決済みの既定を適用。原文指定と存在しない選択は依存文書の取得0件。[節外の計算入力・画像の出所・現在地の更新条件](../../crates/content/src/external/tests/resolution/selection.rs#L44)も照合した |
| [Web の ZIP](../../web/tests/e2e/document-export.spec.ts#L59) | Chromium・Firefox・WebKit で保存した ZIP を開き、CRC・ファイル名・順序・版・本文・原文 JSON を確認。未保存の子ページ、キャンセル、参照切れ、設定無効時のメニューも試験した |
| [REST と MCP](../../web/tests/e2e/external-api.spec.ts#L1252) | 同じ PAT の許可を切り替え、単独取得と一括取得の Markdown が一致。文中に72、依存セルに73。輸出を外すと通常は診断、厳格指定は文書を返さず HTTP 422 または MCP のツールエラーになった |
| [権限と再照合](../../crates/documents/src/external/tests/exports.rs#L464) | 権限外の対象、処理中の改版・失効、同一利用者の重複実行を検査。配信側の応答準備後にも世代を再確認。サーバー全体の無効化と [PAT ごとの許可・解除](../../web/tests/e2e/batch-export-permissions.spec.ts#L8)はどちらも単独読取りを維持した |

- `cargo test --workspace --locked --no-fail-fast -- --test-threads=3` は **964件成功**。通常対象外の16件のうち、PostgreSQL 専用11件は各試験に空の DB を用意して全件成功。残りは辞書・性能測定3件、S3 互換環境1件、ほかの試験から起動する補助プロセス1件。SSDF の全機能有効時も245件成功。整形検査、変更対象の Clippy、`cargo xtask test-wasm` での保存往復も成功した。
- Web は型検査と **単体779件成功**。通し試験は Fjall と PostgreSQL で各77件、**合計154件成功**。各 DB で一括出力画面6件、PAT 権限画面1件、外部 API 18件、API 検証画面19件、MCP 4件、閲覧5件、画像6件、連携7件、メール設定2件、復元用転送9件を確認した。
- 試験用コピーでは一時ファイルの置き場をメモリ上に移し、テスト用のビルドと証明書には実リポジトリを指定した。公開 HTTPS の CLI 試験2件はコピー先で Cargo の `xtask` 設定を読めなかったため、元のリポジトリから再実行して成功した。重複実行は件数に含めていない。
- `graphify update .` の結果は13,374ノード、37,019辺。変更した Rust・TypeScript・TSX 106ファイルを収録し、以前の収録ファイルの脱落と接続先のない辺は0件。パッケージを持たないルートの `Cargo.toml` は基点と同じく0ノードの警告が出た。

<a id="body-functions-audit"></a>
## 本文関数の実機検証と修正（2026年12月22日）

[操作と保存形式](body-functions.md) ・ [Orca の分担と取込版](orca.md#body-functions-audit) ・ [初回実装の検証](#body-functions)

**`https://localhost:8443/` に SSDF 14 を適用した。** 配備版は `85d361bc41e32184beb7913200ddc8d0b0051d9b`。原典サーバー、配信サーバー、Web の3点で同じコミット、作業ツリーの未反映差分なし。8443 から取得した WASM に[試験原稿](../../crates/ssdf/tests/fixtures/body-functions.json)を渡し、本文の合計72、再利用セル73、ブロック74と一覧3件を確認。領域と出力を改名し、出力順を入れ替え、表の24を25にすると73、74、75と一覧3件になった。変更前の保存要求は Rust が生成した MessagePack とバイト単位で一致した。

### 再現した問題と確認結果

| 見つけた問題 | 修正後の確認 |
| --- | --- |
| 数値の出力を文字列に変える試算で、型の不一致が循環と表示された。試算と確定で出力のサイズ上限の判定も違った | [試算中の型](../../crates/ssdf/src/document/formula.rs#L395)を依存先の評価前に検査。[上限と誤循環](../../crates/ssdf/src/document/formula/body_tests.rs#L305)と[画面での型変更](../../web/tests/e2e/body-functions.spec.ts#L290)を確認。利用側の式は保存後も残り、数値に戻すと再計算できた |
| 出力の型名にオブジェクトを渡しても受理された | [型名の読取](../../crates/ssdf/src/document/body_function.rs#L56)を式と共通化し、[JSON と MessagePack](../../crates/ssdf/tests/v14_names.rs#L12)で不正なオブジェクトと数値を拒否 |
| 型違いの式や空欄から別の出力へ移れず、名前を入力する前には候補が古い型のままだった | [入力中の式を出力キーごとに保持](../../web/src/editor/bodyFunctionDraft.ts#L13)。元の出力を修正してから未確定の式に戻れる。仮の値を確定させず、[入力候補](../../web/tests/v14-audit-editor.test.ts#L62)には編集した型を使用 |
| 出力の削除を断ると編集中のダイアログが閉じた。配置変更をやり直すと別の場所が選択された | [変更が適用されたかを確認](../../web/src/editor/bodyFunctions.ts#L74)し、[削除を断って再編集・再確定](../../web/tests/e2e/body-functions.spec.ts#L319)。[やり直し](../../web/src/editor/identity.ts#L231)では[対象の関数を再選択](../../web/tests/e2e/body-functions.spec.ts#L73) |
| 輸入する一覧の計算に失敗しても「挿入」が押せた。抜粋の表示範囲外の出力からも文書を取得した | [単独出力の失敗をプレビューに返し](../../crates/ssdf/src/document/resolution/project.rs#L862)、[参照エラーの表示](../../web/src/references/ReferenceView.tsx#L63)をセルと本文関数に共通化。[正常な一覧に切り替えると挿入可能](../../web/tests/e2e/body-functions.spec.ts#L239)。[抜粋の上限](../../crates/ssdf/src/document/resolution/snippet.rs#L235)は出力ごとに確認し、[不要な依存先を要求しない](../../crates/ssdf/src/document/resolution/tests/partial/body_functions.rs#L483) |
| Firefox でキャンセルを押しても編集画面が残った。試算完了時に確定・キャンセルが約73〜83ピクセル移動していた | [2列表示時の高さ](../../web/src/editor/formulaDialog.css#L85)を画面内に収め、結果は内部でスクロール。[ボタンの位置](../../web/tests/e2e/body-functions.spec.ts#L368)は Chromium、Firefox、WebKit のいずれも変化なし。Firefox ではキャンセル後に一覧を輸出する操作を8回連続で確認 |

[下書き復旧](../../web/tests/editor-session.test.ts#L1903)では、旧版から新しい本文を上書きする操作を止め、輸出だけの変更は統合できた。保存要求の応答を受け取れず、その後に取り消した場合も、同じ要求を再送し、次の保存で v14 を維持した。[REST と MCP](../../web/tests/e2e/external-api.spec.ts#L1185)では入力変更・改名を部分編集し、再送と配信サーバー再起動を挟んで原稿のキー、展開結果、検索で返る領域を照合した。

### 適用と試験の範囲

- 既存の開発用配備 `ba93ab7` は SSDF 13。稼働中の2サービスの実行ファイルと作業ディレクトリを確認し、別ディレクトリでビルド・署名検証と主要30件を終了してから停止した。配備ルート全体と PostgreSQL のダンプを非公開ディレクトリに退避。復元用の SQL を出力できることも検査した。
- `xtask update --dest` の前後に、停止状態で設定・鍵・保存領域の内容と権限、PostgreSQL ダンプから復元したスキーマとデータを比較し、差分なし。`verify`、`check startup`、`check ssdf` が成功。18時02分56秒に停止し、18時03分12秒までに両サービスの起動を確認した。
- ローカル CA で HTTPS を検証した。トップと認証設定は HTTP 200、未ログインでの本人情報・健全性・参照元は HTTP 401。配信された143ファイル、32,583,556バイトが配備物と独立ビルドの双方に一致。WASM 2件の Content-Type は `application/wasm`。3ブラウザでログイン画面を確認した。
- 稼働中の利用者の文書は操作していない。`check ssdf` が調べるのは配備物の版で、既存文書の全件検査は行っていない。ログイン後の操作には[配備物と公開検証鍵だけをコピー](../../web/tests/e2e/harness.ts#L40)し、試験ごとに別の利用者・保存領域を用意した。
- Rust はワークスペース935件成功。通常対象外の16件中、PostgreSQL 専用11件を個別の空 DB で実行して成功した。残る5件は辞書 ZIP 用3件、S3 互換環境用1件、他の試験から起動する補助プロセス1件。SSDF の全機能を有効にした234件、WASM とエディタの往復、ワークスペースの書式、SSDF・文書・転送の Clippy、Web 本体と試験の型検査、Web 単体767件も成功。
- 配備物を使う試験は **158件成功**。Fjall と PostgreSQL で各79件。内訳は本文関数24件、関数セルと表計算32件、文書間参照70件、外部 API 32件。試験用コピーで一時領域をメモリ上に置いたため、Cargo の設定を必要とする[公開 HTTPS の CLI 試験](../../web/tests/e2e/external-api.spec.ts#L130)だけは初回に `xtask` が見つからず、元の作業ツリーから両方の保存方式で再実行して成功した。再実行は重複計上していない。
- これに加え、Vite を使うクリップボードと参照の操作が20件成功。Firefox と WebKit では、Chromium で登録した試験用アカウントを使って本文関数の9操作をそれぞれ再実行し、Fjall で18件成功した。
- `graphify update .` 後は13,073ノード、36,178辺。変更した Rust・TypeScript 23ファイルを収録し、基点から収録漏れになったファイルと接続先のない辺はともに0件。仮想ワークスペースの `Cargo.toml` は従来どおり0ノード。`graphify explain` は [switchOutput の呼出し](../../web/src/editor/BodyFormulaDialog.tsx#L77)と[単独出力の抽出](../../crates/ssdf/src/document/resolution.rs#L503)を EXTRACTED とした。CSS は抽出対象外なので、ボタンの移動はブラウザで実測した。

<a id="body-functions"></a>
## 本文関数と名前付き出力（2026年12月22日）

[操作と保存形式](body-functions.md) ・ [Orca の分担と取込版](orca.md#body-functions) ・ [当初の計画と残件](../research/v02-to-v03/remaining.md#本文関数と別文書の計算入力)

統合版 `8a5cc5f1742f7b19023fb5821e5845c1c683108d` を一時ディレクトリに `cargo xtask dev-build --dest` で作成し、`cargo xtask verify --dest` で両サーバーと Web の版、署名、配備物を照合。既存の稼働環境は更新していない。試験用 PostgreSQL はローカルに独立して作成し、終了後に停止した。

| 確認した操作 | 結果 |
| --- | --- |
| [本文に合計を挿入](../../web/tests/e2e/body-functions.spec.ts#L31)し、取消・再適用・保存・再読込 | 通常の `1 + 2` は文字のまま。年齢24を25に変えると72から73に更新。箇条書きと基準セルが必要な式のインライン挿入は確定できない |
| [本文 → セル → 本文](../../web/tests/e2e/body-functions.spec.ts#L73)と[複数出力の並べ替え](../../web/tests/e2e/body-functions.spec.ts#L113) | 72、73、74が改名・配置変更後も維持され、表の更新で73、74、75に変化。循環を検出し、セルで箇条書きの選択を抑止 |
| [複数出力を個別に輸出](../../web/tests/e2e/body-functions.spec.ts#L163)し、[外部入力を試算](../../web/tests/e2e/body-functions.spec.ts#L188) | 指定した一覧だけを表示。輸出解除後は古い結果を表示せず、同じ定義を復旧すると再計算。出力単位の[型違い・閲覧拒否・消失](../../crates/ssdf/tests/body_function_contract.rs)も確認 |
| [健全性検査から編集](../../web/tests/e2e/body-functions.spec.ts#L221)し、[数値と一覧を別文書へ輸入](../../web/tests/e2e/body-functions.spec.ts#L239) | 壊れた出力を直接開いて修正し、他の出力は保持。ブロックの数値は文中、一覧はブロックとして挿入。利用側は v13 のまま |
| [文書の複製](../../crates/documents/src/tests_library.rs#L1123)と[転送のマージ](../../crates/document-archive/src/merge/tests.rs#L735) | 同梱原稿への輸入を複製先に向け、関数領域・出力・輸出の識別子を保持。並べ替えと別箇所の改名は統合し、同じブロックの競合には原文を表示 |

### 実行した試験

- Rust は `cargo test --locked --workspace --no-fail-fast -- --test-threads=1` で928件成功、通常は対象外の16件のうち PostgreSQL 用11件も別々の空 DB で成功。残る5件は辞書 ZIP を要する3件、S3 互換ストレージ1件、別の試験から起動する補助プロセス1件。SSDF の全機能有効時は227件成功し、通常試験との重複がある。変更した Rust パッケージの整形と SSDF・文書・文書アーカイブの Clippy が成功。
- [WASM](../../crates/ssdf/tests/wasm.cjs) と [エディタ](../../web/tests/editor-wire.ts) の往復で v14 原稿と保存要求のバイト列が一致。外部文書の合計を入力として再計算した。Web 本体とテストの型検査が成功し、単体試験は756件成功。
- 画面試験は **136件成功**。各設定で新規7件、既存の関数セル・表計算・参照51件、Vite を使うクリップボードと参照の試験10件。新規は Chromium を使用。既存の試験には Firefox と WebKit の操作も含む。配備物を使う試験は作業用コピーの一時ファイル出力先をメモリ上の領域に変更。Vite の試験は作業用コピーからの WASM 読込が許可範囲外になったため元の作業ディレクトリから再実行した。途中で中断した回や再実行は件数に含めない。

```sh
npm --prefix web run typecheck:test
(cd web && node --test --test-concurrency=3 tests/*.test.ts)
npm --prefix web run test:e2e -- --fully-parallel --workers=4 \
  body-functions.spec.ts function-cells.spec.ts table-functions.spec.ts \
  reference-partial.spec.ts reference-editor.spec.ts document-references.spec.ts reference-conflict.spec.ts
npm --prefix web run test:e2e -- --workers=2 function-clipboard.spec.ts reference-lifecycle.spec.ts reference-picker.spec.ts
```

再実行時は検証済みビルドのディレクトリを `SOUSARC_ROOT_DIR`、試験専用 PostgreSQL の URL を `SOUSARC_TEST_DATABASE_URL` に設定する。

### ソースとの照合

`graphify update .` 後は13,028ノード、36,042辺。変更した Rust・TypeScript・JavaScript の92ファイルをすべて収録。実装前の `0b940ca` から失われた収録ファイルと接続先のない辺はいずれも0件。ルートの仮想ワークスペース用 `Cargo.toml` は従来どおり0ノードで、CSS は収録対象外。

`graphify explain` で [仮原稿の構築と試算](../../web/src/editor/BodyFormulaDialog.tsx#L54)、[式の評価から名前付き出力を読む呼出し](../../crates/ssdf/src/document/formula.rs#L1121)が EXTRACTED として確認できた。[検査の走査](../../crates/ssdf/src/document/external.rs#L534)から内部の `walk` への辺は INFERRED なので、関数セルと本文出力をそれぞれ列挙する箇所をソースとブラウザーで確認した。

<a id="anchor-navigation"></a>
## 見出しリンクと参照元への移動（2026年12月22日）

[操作ガイド](document-links.md#移動) ・ [修正前の再現手順](../research/v02-to-v03/verification.md#消した見出しへの移動) ・ [Orca の分担と取込版](orca.md#anchor-navigation)

見出しを段落に戻すと、元のキーが段落に残る。部分参照のために段落やセルも探索していたため、古い見出しリンクがその段落に一致し、見出しの消失を通知できなかった。[移動の目的と戻り先](../../web/src/reader/documentLink.ts#L4)を分け、[閲覧](../../web/src/reader/readerAnchors.ts#L5)と[編集中の下書き](../../web/src/editor/blockFrames.ts#L264)で目的に合う要素を照合する。SSDF、保存済みのキー、URL 形式は変更していない。

### 同じキーを使った回帰試験

移動要求の受け渡しだけを変更した `1203b56` で、以下の3件とも Fjall で消失通知が出ないことを確認した。修正後は Fjall と PostgreSQL の両方で成功した。

| 操作 | 修正後の結果 |
| --- | --- |
| [編集中に見出しを消し、同じ URL を開く](../../web/tests/e2e/link-guards.spec.ts#L94) | 見出しや表が見つからないことを通知する。元に戻すと通知が消え、再読み込み後も見出しに移動できる |
| [旧 URL と輸入した文中のリンクを閲覧する](../../web/tests/e2e/reference-partial.spec.ts#L451) | どちらも通知を出し、段落の折りたたみを閉じたままにする。挿入位置に戻り、「元を開く」を選ぶと同じキーの段落を表示する |
| [参照元の編集タブがすでに開いている状態で移動する](../../web/tests/e2e/reference-partial.spec.ts#L479) | 通常リンクは下書きで見出しの消失を通知し、「元を開く」では該当する段落を展開する |

### 検証範囲と再実行

一時ディレクトリで `dev-build` と `verify` が成功し、Web と両サーバーの版はすべて `45b4cea25e98b4cb4fa9fa00d6bcb008eda31ecc` と一致した。稼働環境への配備は行っていない。

- Web の型検査と試験コードの型検査が成功し、単体試験は **744件** 成功、スキップなし。
- リンク、目次、部分参照、検索、健全性検査などの画面試験は **78件** 成功（Fjall 39件、PostgreSQL 39件）。
- 追加の画面試験は Fjall 設定で **32件** 成功。下書き復元とタグ検索では、修正前の `9a6db68` から試験用の WASM 代替処理に `rangeBasis` がなく編集画面を読み込めなかった。`f5ab444` で[通信データの変換だけを差し替える](../../web/tests/e2e/reader-fixture.ts)ようにし、同じ製品ビルドを使用して再確認した。画面試験の計 **110件** に途中中断分や個別の再実行は含めていない。

リポジトリのルートで実行する。試験専用の PostgreSQL 接続先を `SOUSARC_TEST_DATABASE_URL` に設定し、Chromium、Firefox、WebKit を用意する。

```sh
export SOUSARC_ROOT_DIR="$(mktemp -d)/build"
cargo xtask dev-build --dest "$SOUSARC_ROOT_DIR"
cargo xtask verify --dest "$SOUSARC_ROOT_DIR"
npm --prefix web run typecheck:test
(cd web && node --test --test-concurrency=3 tests/*.test.ts)
npm --prefix web run test:e2e -- --fully-parallel --workers=4 \
  link-guards.spec.ts link-picker.spec.ts reference-partial.spec.ts \
  document-references.spec.ts reference-editor.spec.ts v7-editor.spec.ts:108
npm --prefix web run test:e2e -- --project=fjall --workers=1 --timeout=65000 \
  document-links.spec.ts editor-tag-search.spec.ts reader-actions.spec.ts \
  link-window.spec.ts link-paste.spec.ts reference-lifecycle.spec.ts \
  reference-picker.spec.ts reference-conflict.spec.ts
```

`graphify update .` 後に変更した Web の22ファイルすべてが地図に含まれ、参照先のない辺は0件。ルートの `Cargo.toml` は仮想ワークスペースのため、引き続きノードが抽出されない。画面でどの要素が開くかは上記の操作試験で確認した。

<a id="reference-audit"></a>
## 部分参照の再検査と配備（2026年12月21日）

[操作ガイド](document-references.md) ・ [保存と照会の仕様](reference-v13.md) ・ [Orca の分担と取込版](orca.md#reference-audit)

`300369d` から2巡に分けて調査した。親で修正前の失敗を確認した回帰試験は **22件**。各担当の18件に、親が追加した画面試験3件と改行の試験1件を合わせた数。途中で一度通った試験も、変更を統合してから再実行した。

### 再現した問題と修正

| 入力や操作 | 修正前に確認した現象 | 修正後の確認 |
| --- | --- | --- |
| Book 内に、展開後 16 MiB を超え、ほかから参照されない式を持つ文書を保存 | 一括検査で計算エラーを見落とし、未確認が2文書になった | [直接検査と依存先の制限を分離](../../crates/documents/src/api/reference_health/scan.rs#L141)。[同じ入力](../../crates/documents/src/api/reference_health/tests.rs#L584)で計算エラー1件、未確認1文書。別の Book からの展開には上限が残る |
| 段落・通常セルの太字の途中に挿入、または輸出の端にある参照を変更 | プレビューで原文キーが重複したり、輸出範囲の端点を失ったりした | [挿入前の状態からプレビューを作成](../../web/src/editor/referenceActions.ts#L137)。確定後も両側の装飾と輸出範囲を保持。変更と削除を区別 |
| 空のテキスト、ルビ、異なる改行を含む範囲を選択 | 「この行」が隣の行まで広がり、CRLF では抜粋と検索から次の行が消えた | [選択](../../web/src/references/rangeTarget.ts#L117)と[抜粋](../../crates/ssdf/src/document/resolution/snippet.rs#L455)で CR、LF、CRLF、行・段落区切りを照合。CRLF は改行保持の有無にかかわらず1文字分 |
| 表の行や一部の列を抜粋 | 表示用のキーと原文のキーが一致すると循環扱いになった。9列目のエラーが出たり、別の段落が欠けたりした | [原文のキーで循環を判定](../../crates/ssdf/src/document/resolution/project.rs#L464)。[表示対象の行と列](../../crates/ssdf/src/document/resolution/snippet.rs#L19)を参照探索と表示で共用。表示する式が範囲外の入力を読む場合も確認 |
| 輸出種別の変更、複数の入力の計算失敗 | 挿入できない種類に変更した先の依存文書まで取得し、異なる計算エラーが同じ理由になった | [挿入先と輸出の種類を照合](../../crates/ssdf/src/document/resolution.rs#L386)。[入力ごとに元のエラーを保持](../../crates/ssdf/src/document/resolution/inline.rs#L78) |
| [版照合に HTTP 409 を返す](../../web/tests/e2e/reference-partial.spec.ts#L367) | 無関係な `6 * 7` まで計算エラーになった | [古い値を破棄して原文で再計算](../../web/src/functions/useFormulaResults.ts#L58)。独立した式は42を表示し、参照に依存する式は再取得後に73へ復帰。単一セルの試算では失敗を表示 |
| [再起動後の閲覧](../../web/tests/e2e/reference-partial.spec.ts#L340)と[編集画面の参照タブ](../../web/tests/e2e/reference-partial.spec.ts#L386)から「元を開く」 | 折りたたみ内の元段落や通常セルが画面に入らなかった | [範囲の親キー](../../crates/ssdf/src/document/resolution/inline.rs#L284)を閲覧と[編集](../../web/src/editor/RichTextEditor.tsx#L170)で利用。セル全体は表、旧形式は節や表への移動を維持 |
| 日本語の間に装飾した「24」を輸入、取消線のセルを連続挿入、色付き太字を出力 | Markdown や annotated で装飾記号が露出した | [記号が衝突する境界だけ既存の HTML 表現を使用](../../crates/ssdf/src/document/external/render.rs#L140)。[再描画した装飾、検索の挿入キーと出典](../../crates/ssdf/tests/linked_projection.rs#L242)を確認 |
| 転送時に手元の原文を保持、または複製した文書を元の UUID に戻す | 同梱元で失効していた取寄が以前の原文に再接続した | [同梱元と反映予定の本文を照合](../../crates/documents/src/mutations/portable/preview/ranges.rs#L57)し、[該当する取寄だけを再選択に戻す](../../crates/ssdf/src/document.rs#L1109)。[置換・マージ・複製](../../crates/documents/src/tests_portable/body.rs#L501)でプレビューと保存結果が一致 |

### コードと配備の照合

- 統合版は `ba93ab7fd96523f6e920b6d64d1e473e757d3191`。`graphify update .` 後は12,726ノード、35,093辺。変更した Rust・TypeScript の30ファイルを収録し、基点に収録されていたファイルの欠落も、接続先のない辺も0件。ルートの仮想ワークスペース用 `Cargo.toml` は従来どおり0ノード。
- `graphify explain 'prepareReference()'` と `graphify explain 'markdown_mark()'` は [プレビュー作成](../../web/src/editor/referenceActions.ts#L146)と [Markdown 描画](../../crates/ssdf/src/document/external/render.rs#L546)の呼出関係を EXTRACTED として示した。`prevent_revival()` から `parse_key()` への辺は INFERRED のため[呼出箇所](../../crates/documents/src/mutations/portable/preview/ranges.rs#L89)を照合した。画面からの移動はグラフだけで経路を確定できず、DOM と画面試験でも確認した。
- 既存の `https://localhost:8443` は `253aa66` で、再起動だけでは参照元・健全性の QUERY がどちらも HTTP 405 のままだった。旧版、設定とデータを退避し、`xtask update` で原典・配信サーバーと Web を更新。初回は DB 比較コマンドの出力先指定漏れで旧版に復帰した。`pg_restore -f -` で比較し直し、再適用した。停止中の設定・鍵・データと PostgreSQL ダンプの内容は更新前後で一致した。
- `xtask verify`、`xtask check startup`、`xtask preview start` と `restart` を実行。8443 と 9443 の両プロセスが入れ替わり、起動時と再起動後ともトップと認証設定は HTTP 200、未ログインの利用者情報・参照元・健全性は HTTP 401。ローカル CA で HTTPS を検証し、全143ファイル（32,018,987バイト）が配備物および独立ビルドと一致。WASM 2件は `application/wasm`。Chromium・Firefox・WebKit でログイン画面を確認した。
- 既存の利用者データには試験文書を追加していない。ログイン後の操作は、8443 の署名済み配備物と公開検証鍵を[試験ごとの専用環境へコピー](../../web/tests/e2e/harness.ts#L40)し、別のユーザーとストレージで実施した。

### 統合版の試験

| 対象 | 成功 | 確認方法 |
| --- | ---: | --- |
| Rust ワークスペース | 898 | `cargo test --offline --locked --workspace --no-fail-fast -- --test-threads=1` |
| PostgreSQL 専用 | 11 | 一時クラスタに試験ごとに空の DB を作成 |
| 辞書・検索 | 3 | IPADIC と NEologd の実辞書。検索順位と応答時間の比較は release ビルド |
| 画像ストレージ | 1 | ローカルの Moto で S3 互換ストレージに切り替え、原本の読み出しを確認 |
| Web | 739 | `web` で `node --test --test-concurrency=1 tests/*.test.ts` |
| ブラウザー内の検索 Worker | 1 | `node --test tests/book-search.browser.ts` |
| 参照選択ダイアログ | 4 | `reference-picker.spec.ts`。ストレージ共通 |
| Fjall | 68 | 部分参照17、文書転送9、参照・競合・外部取得など23、関数セル・表関数・貼り付け19 |
| PostgreSQL | 68 | Fjall と同じ画面試験を専用の一時 DB で実行 |

合計 **1,793件**。個別の再実行、子 Worktree での試験は加算していない。Rust の既定除外16件のうち15件を上表で個別実行し、残る1件は通知の再起動試験が起動する子プロセス用。画面試験のうち外部 API は [表関数の部分編集以降の4件](../../web/tests/e2e/external-api.spec.ts#L980)を選択し、REST と MCP の展開、出典と検索を確認した。

件数の外で `cargo fmt --all --check`、`cargo check --offline --locked --workspace --all-targets --all-features`、同じ対象の Clippy と `wasm32-unknown-unknown` 向け SSDF の Clippy（ともに `-D warnings`）、SSDF の全機能試験201件、Web の本体とテストの型検査に合格した。`cargo xtask test-wasm` で Rust → WASM → ProseMirror → WASM の保存要求がバイト単位で一致した。

1巡目の Fjall では、容量を超えた参照と小さな参照を同時に開く試験が、取得中のまま5秒の表示待ちを超えた。変更前の単独実行では2回とも成功した。[版照合の HTTP 200 を確認してから画面を検査](../../web/tests/e2e/document-references.spec.ts#L162)するように分け、2並列の再試験と両ストレージの統合試験で確認した。表示待ちの上限は変更していない。

<a id="reference-v13"></a>
## 部分参照、参照元と Book 一括検査（2026年12月21日）

[操作ガイド](document-references.md) ・ [保存と照会の仕様](reference-v13.md) ・ [Orca の分担と統合順](orca.md#reference-v13)

基点 `461a56a` から、C1・C2 と D1〜D4 を統合。試験用の専用ディレクトリで `cargo xtask dev-build` を実行し、`xtask verify` で両サーバー・Web の署名とビルド情報が `634e26b6da44c8ff8b552fa2de08554f9b006470` に揃うことを確認した。既存の配備先には適用していない。

### 実際に確かめた動作

- [段落と表で同じ合計を利用](reference-v13/reader.png)。入力を 24 から 25 に変更して保存し再取得すると、段落と通常セルの表示が 72 から 73 に変わり、隣の式の値も 73 から 74 に変わった。輸出を解除すると旧値は消え、同じ ID の復旧後に再計算できた。
- [参照元](reference-v13/usages.png)では段落と通常セルへの挿入を「1文書・2か所」と数え、2番目の利用箇所を直接開けた。[健全性](reference-v13/health.png)では他から参照されていないゼロ除算も検出し、直接編集と再検査ができた。別文書での計算失敗では利用箇所と元の式の両方へ移動できる。
- 行は列追加に追従し、矩形は実セルの順序と結合を維持する。[格子試験](../../crates/ssdf/src/document/grid_target/tests.rs)で範囲の内外への挿入と分割を検証。画面では[個別行スニペットの範囲拡大の確認](../../web/tests/e2e/reference-picker.spec.ts)と[元表で計算した結果の行・矩形の保存](../../web/tests/e2e/reference-partial.spec.ts)を確認した。
- 本文の範囲は、端の外側の加筆を除外し、書記素・ルビ・画像を途中で切らない。取寄の照合が失敗したときは旧表示を消し、作者が再選択するまで確定できない。段落とセルの間の貼り付け、Undo・Redo、輸出の修復は[編集履歴の試験](../../web/tests/reference-roundtrip.test.ts)で確認した。
- [展開検索から折りたたみ内の参照への移動](../../web/tests/e2e/reference-partial.spec.ts#L294)、[REST と MCP での Markdown・出典・検索結果](../../web/tests/e2e/external-api.spec.ts#L1151)、[文中取寄を含む Book の転送](../../web/tests/e2e/document-transfer.spec.ts#L448)を照合した。転送前に参照先の取得は発生せず、コピー後は新しい文書の照合値を使った。

### 統合後の試験

| 試験 | 成功 | 確認方法 |
| --- | ---: | --- |
| Rust ワークスペース | 885 | `cargo test --locked --offline --workspace --no-fail-fast -- --test-threads=1` |
| PostgreSQL 専用の Rust 試験 | 11 | 既定で除外される試験のうち、個別の空の DB を用意して実行したもの |
| Web | 733 | `web` で `node --test --test-concurrency=1 tests/*.test.ts` |
| ブラウザー内での検索 Worker | 1 | `web` で `node --test tests/book-search.browser.ts` |
| 参照選択ダイアログ | 4 | ブラウザー上の独立した画面試験。両ストレージに共通 |
| Fjall | 59 | 部分参照と転送 17、参照・競合・外部取得など 23、関数セル・表関数・貼り付け 19 |
| PostgreSQL | 59 | 同じシナリオを専用のローカル DB で検証 |

合計 **1,752件**。再実行、画面記録用の実行、子担当の個別試験は重複計上していない。関連するブラウザー試験を選び、Rust の既定除外16件のうち実辞書3件と S3 互換ストレージ1件は実行していない。残る1件は再起動試験が起動する子プロセス用。並行試験中に Firefox の画像ビューアを開くボタンの表示待ちがタイムアウトしたため、Web 全体は直列で再検証した。並行していた画面試験のプロセスが途中終了したため、両構成で対象を3組に分けて実行し、PostgreSQL の参照・外部取得などの23件は最後に単一ワーカーで再実行した。

件数の外で `cargo fmt --all --check`、全機能を有効にしたワークスペースと WASM の Clippy、SSDF の全機能試験191件、Web の本体とテストの型検査を通した。Rust → WASM → ProseMirror → WASM の往復で v13 の保存要求もバイト単位で一致した。コード地図は `5450285` で 12,687 ノード、34,958 辺。変更した Rust・TypeScript のソースと試験をすべて収録した。ルートの仮想ワークスペース用 `Cargo.toml` は基点と同じく抽出ノードが0件だった。

<a id="table-function-review"></a>
## 表関数の不具合調査と配備後の再検証（2026年12月21日）

[操作と式の例](table-functions.md) ・ [実際の検索画面](table-functions/lookup.png) ・ [入港明細と13個の結果](table-functions/reader.png) ・ [並行作業の内訳](orca.md#table-function-review) ・ [初回実装時の試験](#table-functions)

基点 `0a47581` に回帰試験だけを適用して、評価器5例、入力支援5例、保存3例の失敗を確認した。入力支援の親テストは重複計上していない。統合後には、再起動後の編集と修正前のアプリからの更新も試した。機能の修正とコード地図を含む `fceb38b` に続き、Web の配布ファイルを分割した `7aa64a13476d8a600c6120a5051cf3137f964735` を配備した。

**2,247件成功、失敗0件**。初回実装時の結果、同じ試験の再実行、ビルドと下記の追加照合は合計に含めていない。

| 試験 | 成功 | 範囲 |
| --- | ---: | --- |
| Rust ワークスペース | 827 | 全20パッケージ。既定で除外される16件は次の行と注記を参照 |
| 環境を用意して追加した Rust 試験 | 15 | PostgreSQL の専用 DB で11件、ローカル S3 互換ストレージで1件、実辞書で3件（リリース版の順位・速度比較を含む） |
| Web | 688 | Node の試験687件と、ブラウザー内の本番用検索 Worker の試験1件 |
| Fjall でのブラウザー試験 | 359 | 全361件中、公開 CIMD の2件を除く。表関数8件を含む |
| PostgreSQL でのブラウザー試験 | 358 | 全361件中、公開 CIMD の2件と Fjall 専用の1件を除く。表関数8件を含む |

Rust の残り1件は[再起動試験の子プロセス](../../crates/documents/src/hooks/tests/process.rs#L66)として実行した。ブラウザー試験では外部公開する URL やトンネルを設けず、[公開 CIMD](../../web/tests/e2e/oauth-cimd.spec.ts#L11)を省いた。[文書リンクと鍵ファイル](../../web/tests/e2e/document-links.spec.ts#L192)は指定構成の Chromium と Fjall で成功した。配備試験で使う[模擬実行ファイル](../../web/tests/e2e/harness-layout.spec.ts#L51)の初期権限を明示し、`umask 077` と `022` の両方で各10件成功した。

### Rust と Web の確認手順

リポジトリ直下で実行した。既定で除外される PostgreSQL の Rust 試験には各々別の空の DB を渡した。

```sh
cargo fmt --all --check
cargo check --locked --offline --workspace --all-targets --all-features
cargo clippy --locked --offline --workspace --all-targets --all-features -- -D warnings
cargo clippy --locked --offline -p sousarc-ssdf --target wasm32-unknown-unknown --lib --all-features -- -D warnings
cargo test --locked --offline --workspace --no-fail-fast -- --test-threads=1
cargo test --locked --offline --workspace --release --all-features --no-fail-fast -- --test-threads=1
cargo test --locked --offline --release -p sousarc-ssdf --all-features --no-fail-fast -- --test-threads=1
cargo xtask test-wasm
npm --prefix web run typecheck:test
(cd web && node --test --test-concurrency=4 tests/*.test.ts)
(cd web && node --test tests/book-search.browser.ts)
```

全機能を有効にしたリリース構成でもワークスペースは827件成功、16件除外。配備ツールの試験でログに出る `error: test failure` は、当時のビルド失敗を模擬する試験（現行の[更新試験](../../crates/xtask/tests/update.rs)も参照）によるもの。この試験も両構成で成功した。SSDF 単体のリリース試験は156件成功。Rust → WASM → ProseMirror → WASM で保存要求のバイト列が一致した。`cargo metadata` と `cargo tree -e features` でワークスペース構成と配布版の依存を確認した。両環境の WASM で `evaluate_functions` と `preview_function` を確認し、`measure_functions` は計測用ビルドにだけ存在した。

Web の配布ファイルを分割する前（`fceb38b`）は各構成3ワーカーで全件実行した。分割後（`7aa64a1`）の一括試験ではブラウザーと Rust のプロセスが途中終了したため、その記録を集計から外した。Rust は先頭から、ブラウザーは各構成を6組に分けて全件実行し直した。 両構成とも `--list` の361件と照合し、漏れ・重複は0件。分割前後で試験名と成否・除外の内訳は一致した。

ブラウザー試験は[試験用サービスの準備](run.md#公開httpsのe2eを両方のdbで実行する)に従い、構成ごとに別のシェルで実行した。`project` に `fjall` または `postgresql` を、`SOUSARC_ROOT_DIR` にそれぞれの[配備済みルート](../../web/tests/e2e/harness.ts#L250)を指定した。出力先の `results` は試験専用の一時ディレクトリとする。

```sh
npm --prefix web run test:e2e -- --project="$project" --list
for part in 1 2 3 4 5 6; do
  npm --prefix web run test:e2e -- --project="$project" --workers=2 \
    --shard="$part/6" --output "$results/$project-$part"
done
```

### 再現した症状と修正

| 症状 | 修正と確認方法 |
| --- | --- |
| 検索・集計が失敗した後、同じ参照先を深い位置から読むと、16段の上限より手前のエラーを返す場合がある | [依存先の深さ](../../crates/ssdf/src/document/formula.rs#L614)を失敗時も保持し、循環の再利用はそのループを抜けてから行う。[検索の失敗と循環の両端](../../crates/ssdf/tests/table_lookup.rs#L371)、[集計の失敗](../../crates/ssdf/tests/table_aggregate.rs#L311)を確認。 |
| 同じ範囲の循環や深さ超過を繰り返すと、無関係な式まで処理上限に達する | [読んだ範囲と次に確認する実セル](../../crates/ssdf/src/document/formula/aggregate.rs#L55)を評価中だけ記録する。[同じエラーを399回](../../crates/ssdf/tests/table_aggregate.rs#L336)出しても最後の `1 + 2` は `3`。[集計の再入](../../crates/ssdf/src/document/formula/differential_tests.rs#L163)では先に読んだ部分の深さも検査する。 |
| 表の切替で取り出し方・検索語の参照先・集計方法が消え、文字列の改行が空白になる。CRLF の後ろでは選択位置がずれる | [表に依存する位置だけを初期化](../../web/src/editor/FormulaPicker.tsx#L344)。文字列に[複数行の入力欄](../../web/src/editor/FormulaPicker.tsx#L153)を使い、[式の編集開始時](../../web/src/editor/FormulaDialog.tsx#L20)に改行を LF にそろえた。[5例の画面試験](../../web/tests/formula-picker.test.ts#L73)と実際に保存した式で照合した。 |
| 初めて v12 を保存中に取り消し、保存が拒否されると、旧形式の下書きで競合先の式を消せる | 取り消した時点の版を端末の保留記録に残す。[拒否時](../../web/src/editor/session.ts#L715)はその版に戻し、[受理時](../../web/tests/editor-session.test.ts#L1558)は v12 を保つ。[再読込後に数字を再編集してから再試行](../../web/tests/e2e/table-functions.spec.ts#L109)しても、HTTP 409 後の上書きを防ぎ、最新版の 24 と合計 72 が残る。 |
| 修正前のアプリで作った保留記録には元の版がなく、再送が拒否された後に新しい表関数が消える | [競合時の判定](../../web/src/editor/session.ts#L768)で編集開始時の版と双方の言語2の式を確認する。基点が v12 より前で、変更した本文に言語2がなく、最新版に言語2があるときは全文の適用を止める。[既存 v12 の編集とローカルの新しい式](../../web/tests/editor-session.test.ts#L1742)は適用できる。 |
| 保存中に本文版だけを取り消すと、端末では保存予定の版が同じため、再読込後に取り消しが消える | [版の差だけでも保留記録を更新](../../web/src/editor/session.ts#L566)し、[取り消しとやり直しのたびに再読込](../../web/tests/editor-session.test.ts#L1753)して確認した。 |

### HTTPS での操作と更新

8443 は既存のサーバーが使用中だった。ループバック上に Fjall（`https://localhost:18443`）と PostgreSQL（`https://localhost:28443`）を分けた。原典サーバーとの通信に相互 TLS を使い、両方で `cargo xtask verify` と `cargo xtask check startup` を実行。検証用 CA のルート証明書を使って HTTPS のサーバー証明書を検証し、配信された各141ファイルと配備物の全バイトを照合した。2個の WASM の Content-Type は各環境で `application/wasm`。

1. Chromium の仮想認証器でテストユーザーのパスキーを登録した。ログアウトと再ログインを経て、画面から WorkShop「灯台日誌」、Book「冬の港」、Page「入港記録と集計」を作った。「確認表」と「入港明細」を追加して一度 v10 で保存した。
2. 「青波」「青波丸」「白帆」「かもめ」「千鳥」の個数を順に `12`、`8`、`未定`、`-2`、空欄とした。前方一致で「青波」を一意指定すると重複、結果列全体に自身を含めると循環で確定できない。完全一致、前方一致の先頭、未一致時の代替、6種の集計、横方向の検索、矩形、行、直前までの計13式を確定。保存本文は v12、各式は言語2だった。
3. 青波の個数を `12` から `15` に変更すると、未保存の合計は 18 → 21、平均は 6 → 7、矩形合計は 20 → 23、直前までは 97 → 116。数値3件と空欄以外4件は変わらない。取り消し、やり直し、保存、再読込、閲覧、再ログインの各段階で全13件を照合した。
4. 「白」と「帆」の間にセル内改行を入れ、検索語にも同じ改行を入力すると「未定」が返った。船名に「丸」を足すと、未一致時の代替「欠航」「未確認」が2行で表示された。保存された式の `\n`、プレビュー、閲覧画面で確認した。両構成の閲覧画面の画像も一致した。
5. Fjall では基点で作成した文書を `cargo xtask update` で `a5cac5e` に更新し、同じユーザーで再ログインして保存本文と13件の表示を照合した。両構成を最終版に更新した際も、停止中に設定とデータディレクトリを比較し、PostgreSQL はデータのダンプも比較した。
6. 別の一時環境で旧アプリの初回保存を中断し、取り消した下書きを残したまま Web 版を切り替えた。別の更新でサーバーに追加した式が `a5cac5e` では競合の適用と保存後に0個になった。最後に `0a47581` のサーバーを停止し、`cargo xtask update --release` で `7aa64a1` へ更新して再起動した。再送の HTTP 409 後、手元の値 16 を保って上書きを止め、最新版を選ぶとサーバーの本文が元のまま読めた。

Fjall では途中で一度、検証用サーバーが終了してプレビューが「再計算できません」になった。両構成ともサーバーの起動からブラウザー操作後の HTTPS 応答確認までを一緒に管理してやり直し、全手順が成功した。検証後は一時サーバーと専用の PostgreSQL を停止し、テストユーザー、文書、証明書を含む検証用の一時環境を削除した。既存の 8443・9443 のプロセスは維持した。

### Web 更新時の転送量

機能修正後の初期 JavaScript が 500.95 kB になったため、[ビルド設定](../../web/bookSearch.vite.config.ts#L7)で React 関連のモジュールを分けた。500 kB の警告しきい値は維持した。分割前後のアプリをそれぞれ同一オリジンで続けて開き、Chromium、Firefox、WebKit のログイン画面で JavaScript の `transferSize` を合計した。3ブラウザーの結果が一致した。

| 対象 | 分割前 | 分割後 |
| --- | ---: | ---: |
| キャッシュのない初回 | 501,252 バイト（1ファイル） | 501,583 バイト（3ファイル） |
| 前の版のキャッシュが有効なまま更新 | 501,252 バイト | 282,454 バイト |

分割後は初回に2リクエストと331バイトが増える。更新時の比較では、基点にも同じ分割を適用してから機能修正版を開いた。React と共通の実行コードのファイル名・内容が変わらず、両方とも転送量が0だった。分割を初めて導入する更新や、キャッシュが失効した場合は初回相当になる。どの構成でもログイン画面では文書エディターを読み込まなかった。

### 計算結果とコード地図の照合

- 配布用 WASM に対して、固定シード `0x57556191` で作った 180 個の 3 × 3 表に各80式を適用した。JavaScript で別に求めた14,400個の値との差は0件。さらに7,200個の変形入力のうち6,383個が構文エラーになった。通常入力から抽出した1,108式と解釈できた変形817式で、プレビューと確定評価の結果が一致した。
- 計測用 WASM では、固定シード `0x07840256` で36セルの依存関係を2,000通り作り、正順・逆順・並べ替えの3通りで評価した。セル参照、検索、1セルの矩形集計を組み合わせ、独立した再帰計算・直接走査・索引利用の結果が全216,000件で一致した。正常値68,148件、循環90,633件、深さ超過9,864件、ゼロ除算47,355件。これらの一時検査は通常の試験数に含めない。
- 検索対象にも式を置き、集計範囲が重なるときの評価順を追加で調べた。固定シード `0x34cc8902` で作った 6 × 6 の式と、ランダムな順にそれらを参照する36式を組み合わせ、1,200通りを縦方向・横方向で試した。独立計算・直接走査・索引利用は172,800件で一致した。正常値51,642件、循環97,141件、ゼロ除算16,662件、深さ超過5,992件、重複1,337件、未一致26件。
- 両環境で配備した SSDF の WASM は同一だった（SHA-256 `c3a8ef2d5997d35ead7d76267ca82258fbd620e4498d9004eb188ab90700d5c1`）。そのファイルの `evaluate_functions` で直前の2組を再計算し、全388,800件の戻り値とエラー情報が計測用 WASM の結果と一致した。
- [9条件の比較](table-function-cost.md#再現方法)も再実行した。Rust と WASM で同じ方式の結果と処理量が一致した。50行の末尾の検索と同じ列の集計を各400式で試すと、どちらも走査数が20,000から50になった。400行を1回だけ検索する条件では両方式とも400件を調べ、索引の構築時間が加わった。
- Graphify 0.9.61 の `update`、`query`、`path`、`explain` と [graph.json](../../graphify-out/graph.json) を照合した。11,985ノード、32,829辺のうち `EXTRACTED` 31,141、`INFERRED` 1,688、`AMBIGUOUS` 0。ノード ID の重複・辺の参照先欠落は0件。
- `EXTRACTED` の [式ダイアログ](../../web/src/editor/FormulaDialog.tsx#L7) → [入力支援](../../web/src/editor/FormulaPicker.tsx#L3) → [式の生成](../../web/src/functions/tableExpressions.ts) は import 関係。[通常評価](../../crates/ssdf/src/document/formula.rs#L163)と[プレビュー](../../crates/ssdf/src/document/formula.rs#L231)が同じ評価器を呼び、[競合判定](../../web/src/editor/session.ts#L777)が[言語別の式の有無](../../web/src/functions/values.ts#L24)を調べることをソースで確認した。
- 変更した Rust・TypeScript 16ファイルは地図に含まれた。`7aa64a1` で再度 `graphify update .` を実行した。Vite 設定はファイルを示す1ノードのみで、ノードと辺に変更がなく地図の基点は `4753c5a` のまま。ルートの [Cargo.toml](../../Cargo.toml) は再抽出しても0ノード。CSS など54ファイルは分類対象外。[CSS](../../web/src/editor/formulaDialog.css)、[WASM の入口](../../crates/ssdf/src/wasm.rs#L177)、[エディターの復元](../../web/src/editor/DocumentEditor.tsx#L222)はソースと動作で確認した。

<a id="table-functions"></a>
## 表の検索と集計（2026年12月21日）

[操作と式の例](table-functions.md) ・ [SSDF の版と格子の調査](../research/v02-to-v03/ssdf.md#表関数と表構造) ・ [並行作業と受入版](orca.md#table-functions) ・ [索引の比較](table-function-cost.md)

本体と入力画面は `f278153`、Book 転送の試験は `efddaa3`、参照表示試験のキャッシュを分けた版は `977903c601a9cbc6b11fa5cfb187e2f2d5db8165`。テスト用のローカル環境を使い、以下の合計は **1,643件成功**。再試行、重複した部分試験、旧版調査、負荷計測とビルドは件数から除いた。

| 範囲 | 成功 | 確認した内容 |
| --- | ---: | --- |
| Rust ワークスペース | 822 | SSDF、保存、転送、検索、外部編集、移行を含む。既定で除外される16件は次の行と注記を参照 |
| 追加の Rust 試験 | 13 | 専用の一時 PostgreSQL で11件、実辞書で2件。PostgreSQL のストア契約には個別の空のデータベースを使用 |
| Web 単体とブラウザー内の検索 Worker | 674 | 673件と本番ビルドの Worker 1件。[共通試料から式を生成](../../web/tests/table-expressions.test.ts#L26)し、旧下書きの復旧、競合、コピー、参照の破棄を含めて確認 |
| ブラウザーの結合試験 | 134 | Fjall・PostgreSQL 各67件。各構成で表関数7、従来の関数とコピー11、文書参照19、Book などの転送8、外部 API 操作19、REST・MCP の取得・検索3。Chromium に加えて一部を Firefox・WebKit で実施 |

既定で除外される試験のうち、ローカル S3 互換ストレージの切替、辞書の順位・速度比較、再起動試験から呼ぶ子プロセスの3件は単独実行していない。通常の並行実行時に `xtask` の試験用実行ファイルが使用中となり、ワークスペース全体を直列で再確認した。Web の参照表示と画像表示で初期描画の待機が切れたため、[参照表示の Vite キャッシュ](../../web/tests/reference-view.test.ts#L47)を分離した。標準の並行実行に加え、関係する3ファイルの同時実行40件も成功。Book 転送の試験では[参照元の取得応答](../../web/tests/e2e/document-transfer.spec.ts#L38)を待って文書キーと HTTP 状態を確認してから表示値を検査する。

### 結果と境界

- 使い方に載せた検索と集計の10例、および外部 API の式の例を、配布用の評価器と同じ WASM のプレビューに渡した。現在行の左側を表す範囲は `sum` の引数に使った。11例すべてで式言語2と期待した値が返り、計測用の関数が通常ビルドに含まれないことも確認した。
- [共通の v12 文書](../../crates/ssdf/tests/fixtures/table-functions.json)には言語1と2が混在する。[式を含む本文](../../crates/ssdf/tests/table_functions.rs#L12)と[プレビュー](../../crates/ssdf/tests/wasm.cjs#L463)で、文字列中の関数名、未対応の言語版、未一致と一致先が空の場合、未使用の代替式、循環を区別した。`cargo xtask test-wasm` で Rust → WASM → ProseMirror → WASM の[保存要求のバイト一致](../../web/tests/editor-wire.ts#L31)を確認した。
- [疎な格子の直接走査との照合](../../crates/ssdf/src/document/formula/differential_tests.rs#L88)で、4 × 5 の全150矩形を6種の集計で比較。検索は2方向・12語・完全一致と前方一致・先頭と一意・実行順を変えて3,936式を比較した。異なる検索語の結果や診断、出力量が一致した。
- 独立レビューで、文字列を `.inner()` にした際のエスケープ後の出力が1 MiB を越える例と、同じ集計範囲のエラーが無関係な式の処理量を使い切る例を再現した。`6bb9bf0` で[表示用インライン列の実サイズ](../../crates/ssdf/tests/table_lookup.rs#L304)と[入力エラーを再利用するときの依存深度](../../crates/ssdf/tests/table_aggregate.rs#L272)を検査するよう修正した。
- [下書きの別表と未一致](../../web/tests/e2e/table-functions.spec.ts#L44)、[検索語セルの変更](../../web/tests/e2e/table-functions.spec.ts#L200)、[挿入後の番号・見出し名・直前まで](../../web/tests/e2e/table-functions.spec.ts#L224)、[狭い画面での選択](../../web/tests/e2e/table-functions.spec.ts#L302)を確認。行・列を入れた後、番号は固定され、名前と現在位置による式は新しい格子を使った。
- [v11 から v12 の表を輸入](../../crates/ssdf/src/document/resolution/tests.rs#L236)し、元文書の未輸出の入力表を使った計算結果を確認した。[転送後](../../web/tests/e2e/document-transfer.spec.ts#L378)、複製先だけで18を40に変えると、輸入結果は24、40、合計94に変わり、元の本文は維持された。別文書を式から指定する機能は[明示的な表の輸出に絞る試験](../../crates/ssdf/src/document/formula/exported_table_tests.rs#L53)まで。
- [外部の部分編集](../../crates/documents/src/mutations/external_edit/tests.rs#L1497)で v12 へ昇版し、言語2の式を除いた後も本文版を保つ。[REST と MCP](../../web/tests/e2e/external-api.spec.ts#L980)では v11 での上書きを拒否し、展開結果の Markdown と「未登録」の検索位置が両経路で一致した。
- Graphify 0.9.61 で再抽出し、追加した Rust・TypeScript の17ファイルを確認。ノードの参照先に欠落なし。ルート `Cargo.toml` は既存グラフと再実行の両方で0ノードだった。ワークスペース定義、SSDF の試料と OpenAPI の JSON、スタイルはソースと試験で確認した。

### 実行手順

下のブラウザー試験には専用の `SOUSARC_TEST_DATABASE_URL` と、インストール済みの3ブラウザーを使う。通常の単体試験とは別に、既定で除外される PostgreSQL 試験は使い捨ての `SOUSARC_TEST_POSTGRES_URL` で個別に、実辞書の試験は `SOUSARC_TEST_SEARCH_DICTIONARIES` と `SOUSARC_LINDERA_FIXTURES` を用意して実行した。

```sh
cargo fmt --all --check
cargo clippy --locked -p sousarc-ssdf --all-targets --all-features -- -D warnings
cargo test --locked --workspace --no-fail-fast -- --test-threads=1
cargo xtask test-wasm
npm --prefix web run typecheck:test
npm --prefix web test
d=$(mktemp -d)
cargo xtask dev-build --dest "$d/staged"
(cd web && node --test tests/book-search.browser.ts)
export SOUSARC_ROOT_DIR="$d/staged"
npm --prefix web run test:e2e -- --workers=3 \
  table-functions.spec.ts function-cells.spec.ts function-clipboard.spec.ts document-references.spec.ts reference-conflict.spec.ts reference-editor.spec.ts reference-lifecycle.spec.ts
npm --prefix web run test:e2e -- --workers=2 document-transfer.spec.ts external-api-options.spec.ts
npm --prefix web run test:e2e -- --workers=2 external-api.spec.ts \
  -g '表関数|展開指定でだけ|折りたたみの外'
```

<a id="reference-review"></a>
## 文書参照のレビューと再検証（2026年12月21日）

調査開始時点は `090637e`。修正後の製品コードは `aff1c0b`、コード地図を含めて両サーバーと Web をビルドした版は `907ed35`。[使い方](document-references.md) ・ [並行作業の記録](orca.md#reference-review) ・ [転送量と上限](reference-cost.md#レビュー後の再計測)

### 発見した問題と対応

| 問題と再現条件 | 修正と確認 |
| --- | --- |
| 同時編集で別の輸出の追加・改名が消える、または解除が取り消される | [輸出 ID ごとに三者比較](../../web/src/editor/session.ts#L158)し、異なる変更がぶつかった ID だけ選択を求める。[競合後に再保存・再読込](../../web/tests/e2e/reference-conflict.spec.ts#L59)して結果を確認。 |
| 輸出のプレビューで、範囲外の表を使う式に「参照先の表がありません」と出る。節の中の輸入も見えない | [文書全体で評価して選択範囲だけを描く](../../web/src/reader/DocumentContent.tsx#L9)。[表の計算結果 49 と節内の輸入](../../web/tests/e2e/reference-editor.spec.ts#L84)を確認。 |
| 変更ダイアログで閲覧を拒否されても、背後の参照に題名や本文が残る | [版の変更・閲覧拒否を同じ画面内で伝達](../../web/src/references/client.ts#L75)。[依存する表示と候補の破棄](../../web/tests/e2e/reference-lifecycle.spec.ts#L99)、後着応答の拒否、再取得を確認。 |
| スニペットの検索語を 1 文字変更すると、原文の取得回数が増える | 同じ文書を選択中は Worker を保持する。[変換確定と行数変更](../../web/tests/e2e/reference-lifecycle.spec.ts#L114)では版を照合し、本文を取り直さない。 |
| 多数の目次・抜粋で表示キー、見出し一覧や出典が出力量に入らない | [生成後のサイズで計量](../../crates/ssdf/src/document/resolution/project.rs#L553)。[16 MiB の上限](reference-cost.md#上限付近での確認)と、失敗した枝の後にも小さな参照を表示できることを確認。 |
| A → B → C の参照で、C が B の見出しだけを抜粋しても循環と判定する | [本文をたどるかを区別](../../crates/ssdf/src/document/resolution.rs#L370)。[見出しは成功し、本文を再帰する枝は停止](../../crates/ssdf/src/document/resolution/tests.rs#L849)。 |
| 同じ引用の入れ子でも WASM とサーバーで深さの判定が 1 段ずれる | ルート節直下を 1 段目にそろえ、[構造の深さ 48 で成功、49 で制限](../../crates/ssdf/src/document/resolution/tests.rs#L891)。 |
| 展開検索で目次のためだけに 1 MiB 超の文書を取得し、利用側の一致を失う | [検索専用の出力指定](../../crates/documents/src/search/projection/bodies.rs#L181)で目次を探索から外す。[直下・入れ子とも取得 0 回、検索完了](../../crates/documents/src/tests_search_resolved.rs#L200)。 |
| 関数セルが複製した画像の検索結果に、原文から取得できない表示用キーが入る | [検索位置と画像の出所を分離](../../crates/ssdf/src/document/resolution/project.rs#L49)。[検索結果のキーで原文のセルを取得](../../crates/documents/src/tests_search_resolved.rs#L313)できることを確認。 |
| 展開した annotated で折りたたみ内の本文を省いても、出典・診断が残る | [出力条件を依存探索の前に指定](../../crates/content/src/external/resolution.rs#L14)。[REST・MCP で開閉の両条件](../../web/tests/e2e/external-api.spec.ts#L980)を比較した。 |
| サーバー側の外部取得で、残量を超えた文書も転送してから破棄していた | [版と残量を指定する依存先専用の読み取り](../../crates/content/src/external/snapshot.rs#L145)を追加。[9 MiB の文書 4 件を含む試験](../../crates/content/src/external/tests/resolution/budget.rs#L89)で、キャッシュの有無によらず後続の小さな文書を取得できた。 |
| ブラウザーの一括取得が 413 になると、小さな文書まで表示できない | [残量指定時は文書ごとに超過を返す](../../crates/documents/src/api/reference_sources.rs#L215)。[容量超過と閲覧拒否の区別](../../web/tests/e2e/reference-lifecycle.spec.ts#L87)と、[同じ要求の他の文書の表示](../../web/tests/e2e/document-references.spec.ts#L133)を確認。 |

### 二冊の本で試す

1. 「設定資料集」の「人物設定」に水先案内人の名前を記し、節を「案内人の紹介」として輸出する。「物語本編」の第一章に自文書の目次とその輸入を挿入する。
2. 第二章に「港の地図帳」の目次、別の表を使って計算する点検表の取寄、見出し検索語「岬 白灯台」のスニペットを挿入する。灯油缶は 24 本、荷札は 49 枚。本文には参照の指定だけが残る。
3. 原文の人名を一時的に変えて「再取得」を押す。第一章の保存内容は同一で、画面の名前が変わる。原文を戻してもう一度「再取得」を押す。目次・元文書・出典からの移動と挿入位置への復帰も確認する。
4. 「物語本編」で「青葉」を部分一致で検索する。通常は 0 件、展開時は第一章だけ。「設定資料集」では原文の式 `12 * 2` が通常検索で、表示値 `24` が展開検索で見つかる。「物語本編」の `24` は展開時に第二章だけが該当する。
5. REST と MCP で原文、展開した Markdown、出典と診断を伴う annotated を比較する。「物語本編」限定の読取権限では設定資料の本文・題名・識別子を出さない。確認用トークンを失効し、再要求が 401 になることを確かめる。

### 統合後の確認

| 対象 | 実行結果 |
| --- | --- |
| Rust | `cargo test --workspace --locked --offline --no-fail-fast` で 789 件成功。既定で除外される 16 件のうち、PostgreSQL 11 件、S3 互換ストレージ 1 件、実辞書 3 件を個別に実行して全件成功。残る [通知の子プロセス](../../crates/documents/src/hooks/tests/process.rs) は再起動試験から起動した。整形と全ターゲットの Clippy も成功。 |
| Web・WASM | `npm --prefix web test` で 659 件成功。型検査と、実辞書の有無を変えた [Book 内検索](../../web/tests/book-search.browser.ts) も成功した。`cargo xtask test-wasm` で SSDF v11 の輸出・参照を含む Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致を確認した。 |
| ブラウザー | `npm --prefix web run test:e2e` を保存先ごとに 3 ワーカーで実行。PostgreSQL 348 件、Fjall は再試行を含め 349 件の成功を試験名で照合した。公開 URL が必要な [OAuth CIMD](../../web/tests/e2e/oauth-cimd.spec.ts#L11) 4 件と、[Fjall 専用の文書リンク試験](../../web/tests/e2e/document-links.spec.ts#L194)の PostgreSQL 側 1 件を除外した。 |
| 配備用成果物 | 両サーバーと Web の署名・ハッシュ・権限、SSDF v11 の一致を確認した。原文の一括取得、版照合、REST の展開、展開検索を [同じデータで計測](reference-cost.md#レビュー後の再計測)した。 |
| 二冊の本 | 上の手順を隔離した PostgreSQL と Chromium で実行。保存した鍵で再ログインし、本文の表示・再取得、通常検索と展開検索、REST と MCP の結果を照合した。幅 390px と 768px では目次・取寄した表・抜粋までスクロールし、参照タブからスニペットの条件変更、プレビューとキャンセルを確認した。 |

Fjall の初回は [タグ付き Book の転送](../../web/tests/e2e/document-transfer.spec.ts#L206)で、転送先の作成画面が「処理中」のまま 5 秒を超えた。原因は特定できなかった。判定を変えずに単独で 3 回と、全件の再実行で成功した。再実行中にローカルの S3 互換サービスが停止し、[画像の登録試験](../../web/tests/e2e/images.spec.ts#L247) 1 件が失敗した。サービスと試験用バケットを作り直して同じ試験の成功を確認した。

<a id="document-references"></a>
## 文書参照・目次・スニペットと SSDF v11（2026年12月21日）

製品コード `7c50be64d1c4b72966cb111a292863853524ea2c`、転送試験の追加 `86309c717272f7d18689290be975bd4634beb884`。[使い方と仕様](document-references.md) ・ [Orca 分担](orca.md#document-references) ・ [Rust・WASM・HTTPS の負荷](reference-cost.md)

| 対象 | 確認したこと |
| --- | --- |
| [保存形式](../../crates/ssdf/src/document/v11_tests.rs)と[編集](../../web/tests/editor-references.test.ts#L50) | v9・v10 の読み取り、v11 の往復、永続キー・明示リンク・輸出の保持、上限、不正な参照、降版拒否。[保存中の取り消しと再送](../../web/tests/editor-session.test.ts#L1264)でも元の要求を維持した。 |
| [共通の解決器](../../crates/ssdf/src/document/resolution/tests.rs#L50) | 同じ入力で表示用データとサーバー出力を照合。元の表の計算結果、画像の出所、同じ範囲の複数回利用、循環、上限、見出し経路、表と抜粋の省略を確認。長い経路が深さの上限に達しても短い経路では末尾まで読めた。 |
| [参照タブ](../../web/tests/e2e/reference-editor.spec.ts#L54)と[閲覧画面](../../web/tests/e2e/document-references.spec.ts#L12) | 輸出の追加・変更・解除、輸入・取寄・目次・スニペットの挿入・再編集、キャンセル、取り消し、隣接する参照の選択、元文書の更新・再取得、削除後の同名再作成を確認した。Chromium、Firefox、WebKit で別文書の目次と出典をたどった。 |
| [原文の取得](../../crates/documents/src/api/reference_sources/tests.rs#L224) | 同じ参照先の読み取りを集約。自文書の見出し変更時に外部取得は増えなかった。閲覧不能と削除は同じ応答。版・権限の変化を検知して古い取得結果を破棄した。 |
| [転送](../../web/tests/e2e/document-transfer.spec.ts#L367) | Book を別 WorkShop に取り込んだ。プレビュー中の参照 API 呼び出しは 0 件。文書 ID をコピー先に付け替え、輸出 ID・本文キー・関数の式を維持し、取り込み後に新しい参照先から読み直した。 |
| [検索](../../crates/documents/src/tests_search_resolved.rs#L59)・[REST と MCP](../../web/tests/e2e/external-api.spec.ts#L972) | 別の Book の語は明示展開時に利用側の節と挿入位置でヒットし、委任範囲外の語はヒットしなかった。関数セルは原文検索と表示値検索を区別。Markdown と annotated の本文・出典・診断、[元文書ごとの画像リンクと版の再照合](../../crates/content/src/external/tests/resolution.rs#L235)を確認した。 |

### 実行結果

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --offline --locked -- -D warnings` に成功。`cargo test --workspace --locked --offline --no-fail-fast` は **774 件成功**。途中の並列試験では一時実行ファイルの使用中エラーが出たため、`RUST_TEST_THREADS=3` で再実行した。既定の除外 16 件のうち PostgreSQL 11 件、ローカル S3 互換サーバー 1 件、実辞書 3 件を別途実行し、15 件すべて成功した。残る 1 件は[再起動試験から呼ばれる子プロセス](../../crates/documents/src/hooks/tests/process.rs#L17)。
- `npm --prefix web run typecheck:test` と `npm --prefix web test` で **645 件成功**。Book 検索の Worker は IPADIC あり・なしの 2 条件でネイティブの結果と一致した。`cargo xtask test-wasm` で Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致を確認した。
- `cargo xtask dev-build --release` と `cargo xtask verify` で両サーバーと Web の署名および SSDF 対応版 11 を確認。旧形式の変換処理は必要な下書きの復旧時に読み込む。初期 JavaScript は 506.56 kB から 496.92 kB（gzip 155.81 kB）になった。[OpenAPI](external-api.openapi.json)の 54 スキーマと SSDF の入力例・拒否例を JSON Schema 2020-12 で検証した。
- Playwright は release 版で、Fjall と PostgreSQL の各構成で 342 件を対象にした。追加の [Book 転送試験](../../web/tests/e2e/document-transfer.spec.ts#L367)を各構成で 1 件ずつ実行し、合計 **681 件成功、失敗 0 件**。ローカルの S3 互換サーバーを使う試験と、[32 MiB の画像 8 件で合計 256 MiB に達する試験](../../web/tests/e2e/image-api.spec.ts#L54)も含む。

| 保存先 | 一式で成功 | 追加の転送試験で成功 | 成功の合計 | スキップ |
| --- | ---: | ---: | ---: | ---: |
| Fjall | 340 | 1 | **341** | 2 |
| PostgreSQL | 339 | 1 | **340** | 3 |

[公開 URL または一時トンネルが必要な OAuth CIMD 試験](../../web/tests/e2e/oauth-cimd.spec.ts#L11)を各構成で 2 件ずつスキップした。PostgreSQL の残り 1 件は [Chromium と Fjall 専用の文書リンク試験](../../web/tests/e2e/document-links.spec.ts#L194)で、Fjall では成功した。

### コード地図

Graphify 0.9.61 で転送試験まで含めて `graphify update .` を実行し、[レポート](../../graphify-out/GRAPH_REPORT.md#summary)とコードを照合した。11,604 ノード、31,801 辺（EXTRACTED 30,155、INFERRED 1,646、AMBIGUOUS 0）、374 コミュニティ。接続先が欠けた辺はない。変更前の `660cfc7` と比べてノードの出所が 36 ファイル増えた。ルートの [Cargo.toml](../../Cargo.toml#L1) は仮想ワークスペースのため抽出ノードが 0 件。CSS など分類外の 54 ファイルは地図から追えない。画面の動作は上記のブラウザー試験で確認した。

<a id="function-cells"></a>
## 関数セルと SSDF v10（2026年12月21日）

統合コード `18e41af744536290dd43eee677668cb8a271a8ba`。[式の入力・保存形式](function-cells.md) ・ [Orca 分担](orca.md#function-cells)

| 対象 | 確認したこと |
| --- | --- |
| [式の評価](../../crates/ssdf/tests/functions.rs) | 結合位置が列によって異なる500行の表で、修正前は413件の参照に成功。結合元を列範囲と行で索引化し、500件すべて成功した。幅1〜1,000列の結合も各座標を照合した。出力上限に達したときはプレビューと本文で同じエラーを示し、そのセルを参照する式にもエラーが伝わる。 |
| [編集操作](../../web/tests/e2e/function-cells.spec.ts) | 同じ文書の別表をキーで参照し、表示名や ID の変更後も再計算できる。取り消しとやり直し、数値変換エラーの解消、画像・ルビ・リンクの表示、端末下書きの復元を確認した。 |
| [移動と貼り付け](../../web/tests/e2e/function-clipboard.spec.ts) | 計算中でも同じ画面で表を移動すると式とキーを保つ。通常のコピーに式を含めない。URL の貼り付けで式が消えるときはメニューとキーボードの両方で確認する。 |
| [文書の取り込み](../../crates/documents/src/tests_portable/body.rs) | v10 に v9 を上書きする要求を拒否する。タイトル・タグだけの更新では保存時の本文とリンクを保持し、新規追加・本文変更では v10 を使う。 |
| Rust | `cargo test --locked --workspace --no-fail-fast` で721件成功、失敗0件、既定の除外16件。PostgreSQL 用11件、S3 互換ストレージ用1件、実辞書を使う3件を追加で実行し、15件成功。残る1件は[再起動試験](../../crates/documents/src/hooks/tests/process.rs)が子プロセスとして実行した。SSDF のリリース版92件、整形と全ターゲットの Clippy も成功した。 |
| Web と WASM | `npm --prefix web test` で621件成功。型検査、リリースビルド、Book 内検索のブラウザー試験、署名と SSDF 対応版の照合も成功した。`cargo xtask test-wasm` で Rust → WASM → ProseMirror → WASM の往復と保存要求のバイト一致を確認した。縦横の結合位置を変えた32パターンで、別表の計算16,139件とプレビュー32件も照合した。 |
| ブラウザー | `npm --prefix web run test:e2e` を構成ごとに2ワーカーで実行した。Fjall 327件、PostgreSQL 326件が成功し、失敗は0件。関数セルとクリップボードは両構成で各11件成功した。公開 URL が必要な OAuth CIMD 4件と Fjall 専用の文書リンク試験の PostgreSQL 側1件をスキップした。 |

幅390pxの Chromium でも別表のセル選択、式の挿入、確定とキャンセルを確認した。4 KiB を超える式や循環参照は確定できず、式の前後の空白と改行は保存・再編集後も残った。

並行実行で HTTPS の待受ポートが競合したため、[試験環境の初回起動](../../web/tests/e2e/harness.ts)で該当するエラーを検知した場合に限り、環境を作り直す。配信サーバーと権威サーバーのポートを順に使用中にした試験では3回目で起動した。終了後に試験用スキーマが残らないことと、[その他の起動エラーで再試行しないこと](../../web/tests/harness-start.test.ts)も確認した。

### ローカルでの再起動と転送

`https://localhost:8443` と専用の PostgreSQL 18 を使った。Chromium の仮想認証器で試験用利用者を登録し、v9 で作成した Page を v10 対応版で開いた。タイトルだけを保存した時点では v9 の本文と一致した。

1. 「単価表」に紅茶240、珈琲350を入れた。「注文表」の単価列は別表の「単価」を見出し名で参照し、数量列は3、2とした。金額列の式 `cell_offset(0, -2).number() * cell_offset(0, -1).number()` は720、700を返した。保存後の4つの関数セルにはキー、型、式だけがあった。
2. 紅茶の単価を「確認中」にすると、紅茶の単価と金額だけがエラーになった。250に直し、端末の下書きから復元して保存した。サーバーを再起動して再ログインすると750、700を表示し、同じ式を再編集できた。
3. v9 のファイルでは「アップロード側を採用」が無効になり、API でも HTTP 400 を確認した。「別名で追加」では元の文書を保持したまま v10 のページができた。v10 のファイルを別アカウントに取り込み、注文表を単価表より前にドラッグして保存した。再読込後に紅茶を300に変えると金額は900になった。

<a id="document-transfer"></a>
## 文書のダウンロード・アップロード（2026年12月20日）

統合コード `f57ede48e8946dcaf7a7d368ec9572dc8ec5f50b`。[操作方法と実装方針](document-transfer.md) ・ [Orca 分担](orca.md#document-transfer)

| 対象 | 実行内容と結果 |
| --- | --- |
| ファイル形式、マージ、保存、認証、中継 | `cargo test --locked --workspace --no-fail-fast` で698件成功、失敗0件、既定の除外16件。[形式の11件](../../crates/document-archive/src/codec/tests.rs)と[マージの14件](../../crates/document-archive/src/merge/tests.rs)、[保存と失効の3件](../../crates/documents/src/tests_portable.rs)、[画像転送の8件](../../crates/images/src/catalog/transfer/tests.rs)を含む。 |
| PostgreSQL 18 | 上記の除外のうち PostgreSQL 用11件を使い捨てデータベースに分離して追加実行し全件成功。通知処理のプロセス再起動、文書の移動や複製、画像容量、保存契約を含む。 |
| Web と SSDF | `npm --prefix web run typecheck:test`、`npm --prefix web test` の602件、`cargo xtask dev-build` が成功。`cargo xtask test-wasm` で既存7本文、結合表、リンク、装飾と画像の Rust → WASM → ProseMirror → WASM 往復と保存要求のバイト一致を確認した。 |
| [文書転送 E2E](../../web/tests/e2e/document-transfer.spec.ts) | Chromium で `npm --prefix web run test:e2e -- document-transfer.spec.ts --workers=2` を実行。Fjall 6件と PostgreSQL 6件の計12件成功。 |
| メニューの回帰試験 | `reader-actions.spec.ts` と `context-menu.spec.ts` の24件、`library-menu.spec.ts` の5件が Fjall プロジェクトで成功。 |
| 静的検査 | `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-targets --no-deps -- -D warnings` と `git diff --check` が成功。 |

### 実ファイルで確認した内容

[試験環境](../../web/tests/e2e/harness.ts#L172)でコンテンツ提供サーバーと権威サーバーを分けて起動し、HTTPS の localhost の空きポートを使用した。ブラウザー試験のデータは既存の8443番の環境から分離した。

- 別 WorkShop に移した Book を WYSIWYG で編集し、再ダウンロードした。元の Book で別の見出しと同一段落を編集して競合を発生させ、見出しは元の編集、段落はアップロード側を選んだ。再送と再読み込みでも変更が重複しないことを確認した。
- 子孫 Page と Book タグの維持、Workshop タグの除外・Book タグ化・反映、Global タグの再利用、Page と Tag の単独追加を確認した。
- 別環境の別所有者へ画像入り Page を移し、表と折りたたみを含む全参照と原本バイト列を比較した。プレビューでは画像取得要求が発生しなかった。
- 旧 ZIP の拒否、取り消したプランの失効、同名で別の来歴を持つ Book の別名追加と表示 ID の連番化を確認した。

S3 互換ストレージの切替と辞書データを使う既存3件は未実施。通知用の子プロセスは再起動試験から実行し、単独では実行していない。画像の実ブラウザー試験にはローカルストレージを使用した。

### マージ前の再検証

既存の Global タグが Book の直後に収録されると、後続の Page と別階層の既存 Page で表示 ID が重複するケースを[回帰試験](../../crates/documents/src/tests_portable.rs#L307)で再現した。`d4aae44` で[既存 Book を選んだ時点](../../crates/documents/src/mutations/portable/preview/placement.rs#L324)で使用済み ID を確保するよう修正した。追加する Page に連番が付き、既存の文書を変更せずに適用できた。

修正後に Rust の通常試験699件、隔離した PostgreSQL の追加試験11件、文書転送のブラウザー試験12件が成功した。書式、Clippy、開発ビルドと差分の空白検査も成功した。

### コード地図

`graphify update .` で10,748ノードと29,026辺に更新した。変更した Rust・TypeScript・TSX・クレートのマニフェストを収録し、参照先が欠けた辺は0件。独立した `[package]` がないルートの仮想ワークスペース `Cargo.toml` は既存と同じ0ノードの警告が出た。CSS は解析対象外のため表示と操作をブラウザー試験で確かめた。

<a id="xtask-safety"></a>
## xtask の設定値の保持と画面遷移（2026年12月20日）

[分担と基点](orca.md#xtask-safety) ・ [編集手順](config.md#エディタで確認して保存する) ・ [メニューと再試行](deploy.md#メニューで操作する)

統合コード `08f23e8` で `cargo test --frozen --workspace --no-fail-fast` は **584件成功、失敗0件、既定の除外16件**。除外は専用PostgreSQL、S3、辞書の実データなどを使う試験で、今回は実施していない。`cargo test --frozen -p xtask -- --test-threads=1` は単体127件、プレビュー10件、設定CLI 3件、更新12件の計152件成功。`cargo fmt --all -- --check`、`cargo clippy --frozen --workspace --all-targets --no-deps -- -D warnings`、`git diff --check` も成功した。

| 確認対象 | 結果 |
| --- | --- |
| [表示の判定](../../crates/installer/src/display.rs#L8)と[起動検査](../../crates/installer/src/checks.rs#L116) | 署名付きの一時配備に架空の接続URLとSMTP・S3の変数名を設定した。設定検査と起動構成検査で5項目の設定キーと警告を確認し、CLI・TUIに架空の認証情報が出ないことを確認した。設定の構文・型エラー、TLS・辞書のパス、未知キー、動的な保存先名の表示も検査した。 |
| [エディタ](../../crates/installer/src/settings/editor.rs#L629) | 疑似端末でSMTPの2項目を開いてEnterで戻り保存。修正前は消失し、修正後は元のTOMLとバイト単位で一致した。単体試験で、非表示の保存先・プレフィックス、入力の取消、拒否した貼り付け、Ctrl+Uによる消去と保存先削除後の選択も確認した。 |
| [メニュー](../../crates/installer/src/menu/choices.rs#L14)と[選択処理](../../crates/installer/src/tui/selection.rs#L5) | 項目の順序を反転しても終了、起動検査、対象、プロファイル、TLS項目の対応が変わらない。疑似端末でAuthorityのReleaseコンパイルと設定の作成を実行し、正常終了画面からホーム復帰、再検査、引数一覧、終了まで操作できた。 |
| [再試行](../../crates/xtask/src/main.rs#L245) | 保存先を一時的にロックして失敗させ、解放後のEnterで承認済みの設定を保存した。元ファイルを外部で変更した場合は上書きしなかった。署名付きの一時配備の更新では、最初のコンパイルを失敗させ、元の設定の保持、再試行後のポートだけの変更、Releaseの継承と署名の再検証を確認した。 |

試験はLinux上で一時ディレクトリと架空の設定を使用した。運用中の配備と実際のsystemdユニットは操作していない。[コードグラフ](../../graphify-out/GRAPH_REPORT.md)では変更したRustファイル31件を全て確認し、参照先の欠落は0件。既知のルート `Cargo.toml` の0ノード警告は下記のとおり。

<a id="xtask-settings"></a>
## ビルド・展開・設定編集と起動前検査（2026年12月20日）

基点は `580c257`、統合コードは `9c4e28d`。[操作手順](deploy.md#メニューで操作する)・[設定の扱い](config.md#エディタで確認して保存する)・[分担とレビュー](orca.md#xtask-settings)

**Rust の通常試験は555件成功、失敗0件、既定で除外される試験16件。** このうち xtask は単体98件、プレビュー10件、設定 CLI 3件、更新12件の計123件。xtask は直列でも再実行して全件成功した。コンパイル失敗時の保全試験は、意図的にエラーを起こす一時プロジェクトを使用する。

| 対象 | 実施内容と結果 |
| --- | --- |
| 一括試験 | `cargo test --frozen --workspace --no-fail-fast`、`cargo test --frozen -p xtask -- --test-threads=1`、`cargo fmt --all -- --check`、`cargo clippy --frozen --workspace --all-targets --no-deps -- -D warnings` が成功 |
| 個別試験 | 既定で除外されるうち、専用 PostgreSQL 18 で11件、ローカルの S3 互換ストレージで1件、実辞書を使う3件が成功。残る1件は通知の再起動試験から起動される子プロセス用 |
| [コンパイル](../../crates/xtask/src/compile/standalone.rs) | 隔離したチェックアウトで `cargo xtask build all --out DIR` を Release と `--debug` で実行。両サーバー、SSDF・Lindera の WASM、テスト・補助実行ファイル39本を各出力先で確認。開発環境、設定、鍵、署名は作成されなかった |
| Web と SSDF | Web 試験の型検査と単体試験590件が成功。`cargo xtask test-wasm` で Rust、WASM、ProseMirror 間の往復と保存要求の一致を確認 |
| [設定の編集](../../crates/installer/src/settings/editor/tests.rs) | 疑似端末で配備用と直下の両形式を作成・編集。共通上限、IPv6 とポート、DB 種別、環境変数名、検証方式の有効・無効、欠落項目の補完、厳格な節の未知キーに対する警告・削除の同意・中止・保存、許容するキーとコメントの保持を確認 |
| [新規展開と更新](../../crates/xtask/tests/update.rs) | 新規展開の取消時は保存先が作成されず、更新の取消時は元の配備が不変。TUI で Authority だけを Debug 展開し、両サービスのある別の環境では共通上限を更新。Release 展開の更新では鍵・証明書・設定・データのハッシュが一致。両サーバーが Release で Web が Debug のときも個別に引き継ぎ、明示的な `--release` で Web を Release に変更できた |
| 互換性 | `580c257` から作った署名付きの配備でビルド情報 v1 を検証できた。SSDF の対応版は不明と判定。更新後は v2 の両サーバーと Web が SSDF 9 に一致し、設定・鍵・証明書を保持 |
| [Linux システム配備](../../scripts/test-system-deployment.sh) | ネットワークなしの使い捨てコンテナで Authority の展開、Content の追加、両サービスの更新を実行。TLS 配置前に起動構成検査が失敗し、配置と更新後に成功。権限、署名、改変拒否、HTTPS で画面 200・未認証 API 401 を確認 |
| [systemd](../../crates/installer/src/checks/systemd.rs) | 模擬コマンドでユーザー用・システム用のユニットの状態と、指定対象への `show` だけを実行することを確認。ホストの実ユニットは操作していない |
| Windows | Linux 上で対象用の OpenSSL を一時ディレクトリに作成し、変更した9クレートで `cargo check --target x86_64-pc-windows-gnu --all-targets` が成功。Windows 実機での動作と ACL は未検証 |

[コードグラフ](../../graphify-out/GRAPH_REPORT.md)を再生成し、変更したコードと各クレートのマニフェストが収録され、辺の参照先に欠落がないことを確認した。ルートの `Cargo.toml` に対する0ノードの警告は、独立した `[package]` を持たない仮想ワークスペースを Graphify がノードにしないため。基点でも同様だった。

これより前の記録で開発配備に使った `cargo xtask build` は、現在の `cargo xtask dev-build` に相当する。

<a id="deployment-layout"></a>
## サービス別のビルドと配備（2026年12月19日）

[配備と更新の手順](deploy.md) ・ [ディレクトリとビルド情報](deployment-layout.md) ・ [移行試行](deployment-migration.md) ・ [Orca の分担](orca.md#deployment-layout)

基点は `1f7804f`。リリース版の更新とブラウザー試験には `2155fa7` の署名済み配備を使用した。既存のサービスの停止、入れ替え、ホストの `/` への適用は行っていない。

実際の分割ビルドでは、まず Authority のみをリリース版で作成した。次に Content と Web をデバッグ版で同じルートに追加し、既存の実行ファイル・JSON・マニフェスト・署名鍵・開発用 TLS が変わらないことを確認した。続けて `807b28c` で対象もプロファイルも指定せずに `update` を実行したところ、3つの成果物のコミットは揃い、各プロファイルが維持された。

| 検証対象 | 結果 |
| --- | --- |
| Rust | `cargo test --locked --workspace` は486件成功、通常対象外16件。うち PostgreSQL とローカルの S3 互換ストレージを使う12件、実辞書を使う3件を別途実行して成功。残る1件は通知の実プロセス再開試験から起動する子プロセス用。書式検査と全ターゲットの Clippy（警告をエラーとして扱う）も成功 |
| Web・WASM | Node.js 590件成功。テストの型検査、リリース版 Web ビルド、`cargo xtask test-wasm`、WASM 向け Clippy が成功 |
| [個別・一括ビルドと更新](../../crates/xtask/tests/update.rs) | 両サービスのコンパイル対象、Web とサーバーの分割、共通鍵・初期設定の再利用、プロファイルの保持、同じ配備先への並行操作の拒否を検証。専用ルートの実リリース更新では、設定・鍵・原本領域と共通アセットに置いた確認用ファイルの SHA-256 が更新前後で一致 |
| 起動時の検証 | 両実行ファイルとも `--build-info` と配備した JSON が完全一致。ルート移設後、環境変数と明示引数の優先順、TLS での通信を検査。JSON、署名、マニフェスト、Web の改変をそれぞれ DB 初期化前に拒否。ビルド情報を名前付きパイプに差し替えた場合も読み込みを拒否 |
| [Linux のシステム配備](../../scripts/test-system-deployment.sh) | ネットワークなしの使い捨てコンテナで Authority 単独、Content 追加、両方の更新を実施。権限、設定と署名鍵の保持、変更した準備物の拒否、誤った実行ユーザーでの起動拒否を確認。既定の `/` で HTTPS が画面 200、未認証 API 401 を返し、Fjall のディレクトリは 0700、ファイルは 0600 |
| [プレビュー](../../crates/xtask/tests/preview_startup.rs) | systemd と HTTPS 応答を模した隔離試験10件成功。異なるルートのユニットの保護、プロファイルの維持、起動・応答確認の失敗時の復元を確認。実際の systemd ユニットは操作していない |
| Windows | `x86_64-pc-windows-gnu` 向けに `xtask`、`sousarc-layout`、`sousarc-authority`、`sousarc-content` の `cargo check --all-targets` が成功。Windows 上の実行と ACL は未検証 |

### ブラウザーによる再確認

**全体試験は605件成功、失敗0件、スキップ5件。** [両 DB のブラウザー試験](run.md#公開httpsのe2eを両方のdbで実行する) で `SOUSARC_TEST_IMAGE_LIMITS=1` を設定し、S3 互換の試験にはローカルの Moto を使用した。スキップは[公開 CIMD](verify-external-api.md#public-cimd) の4件と、[Fjall に限定したリンク操作](../../web/tests/e2e/document-links.spec.ts#L192) の PostgreSQL 分。外部への公開は行っていない。

別途、移設した配備ルートで TLS のホスト名と CA を検証しながら画面とアセットを取得し、`frontend` の全134ファイルとバイト単位で一致することを確認した。以下の再試験と辞書を使った試験は全体試験の件数に含めていない。

- [ログアウト後に文書を開く試験](../../web/tests/e2e/ui.spec.ts#L274) は、画面遷移前にログイン欄が表示されることを確認する。別タブからのログアウト中に文書 API が 401 を返す場合、認証切れ処理が再読み込みを先に行い、通知が失われることも確認した。[下書き消去の完了待ち](../../web/src/auth/Account.tsx#L199) を共有する修正後、[再現試験](../../web/tests/e2e/editor.spec.ts#L2476) と既存の2件を両 DB で5回ずつ実行し、30件成功した。
- [実辞書を使う検索](verify-external-api.md#辞書を使うmcp検索を確認する) は IPADIC と IPADIC-NEologd を Authority と Content の両方に配置。Fjall と PostgreSQL で MCP・REST の検索結果とブラウザー表示を照合し、4通りで各2件、計8件成功した。

<a id="mcp-warnings-cimd"></a>
## API検証画面の分割・試験環境の警告・公開CIMD（2026年12月19日）

基点は `74840e1`、試験コードの最終版は `c416fcb`。[再現手順](verify-external-api.md#public-cimd) ・ [Orcaの分担と統合](orca.md#mcp-warnings-cimd)

**E2Eは合計603件成功、失敗0件、対象外1件。** 通常実行は598件中593件成功、5件スキップ。スキップのうち公開CIMDの4件は、画像権限ありの4件と拒否の確認2件を加えた別実行で10件すべて成功した。残る1件は[ChromiumとFjallに限定したリンク試験](../../web/tests/e2e/document-links.spec.ts#L194)のPostgreSQL分。以下の個別試験と再実行はこの合計に加算していない。

| 対象 | 変更と確認結果 |
| --- | --- |
| [API検証の遅延読み込み](../../web/src/auth/ApiTokenOptions.tsx#L185) | API設定で検証欄を表示するときにJSとCSSを取得する。Viteの初期JSは512.13 kBから483.26 kB、gzip後は160.49 kBから151.34 kBに減少。検証用JSは29.64 kB、CSSは0.33 kBに分離した。500 kBの警告しきい値は変更していない。 |
| [読み込み中の画面操作](../../web/tests/e2e/external-api-options.spec.ts#L654) | 未表示時と検証方式が無効な場合のリクエストを確認。読み込み中の開き直しとPATの引き継ぎ、JS・CSSそれぞれの取得失敗と再試行を、両DBでChromium・Firefox・WebKitに切り替えて追加確認した。3操作 × 3ブラウザー × 2DBの18件が成功し、入力、見出しへのフォーカス、CSSの適用を確認した。 |
| [Book検索](../../web/tests/book-search.browser.ts#L63) | 一時Cargoプロジェクトにルートの `Cargo.lock` をコピー。依存取得済みの環境でオンラインとオフライン、IPADICの有無を組み合わせた4件に成功した。コピー直後の内容は元と同一。Cargoが一時プロジェクト用に調整した後も、外部依存は辞書なし33件、あり126件ともルートと版が一致し、`pin-project-lite` は0.2.18。ルートのロックファイルに変更はない。 |
| [Playwrightの色設定](../../web/playwright.config.ts#L5) | `NO_COLOR` が空でないときに試験プロセス内で `FORCE_COLOR=0` にそろえ、ワーカーへ競合する変数を渡さない。未指定・`NO_COLOR=1`・`FORCE_COLOR=1` をnpm経由と直接起動で試し、6条件で色設定の警告が消え、明示した色設定が反映された。Node.jsの警告全体を隠す設定は加えていない。 |
| wasm-pack | 検証環境のツールを0.15.0から0.15.2に更新。WebとWASMを再ビルドし、更新通知が出ないことを確認した。 |

### 公開HTTPSを使ったOAuth

前回未確認だった公開CIMDの取得を、製品と同じ[権威サーバーの取得処理](../../crates/auth/src/oauth/cimd.rs#L422)で検証した。試験ごとにローカルHTTPSの権威・配信サーバーを起動した。公開したのは試験用のクライアント情報だけで、認可コードの受信先はループバックに置いた。`/etc/hosts`、製品側の証明書検証や接続先制限には変更を加えていない。

- [自動配信](../../web/tests/e2e/cimd-tunnel.ts#L65)では両DBで1つの一時URLを共有する。DBごとに起動した試作では2件が公開確認の時間切れになった。一時URLが応答するまで約1分かかった回があり、配信開始を90秒まで確認するようにした。試験終了後にトンネルの停止を確認した。
- [正常系8件](../../web/tests/e2e/oauth-cimd.spec.ts#L40)はREST・MCP × 文書のみ・画像付き × Fjall・PostgreSQL。公開情報の取得、同意、PKCE、別リソースへのアクセス拒否、画像原本の一致、更新での権限縮小、旧トークンと画像URIの拒否、接続解除を確認した。既存の公開URLを指定する方式でも同じ8件に成功した。
- [拒否の確認2件](../../web/tests/e2e/oauth-cimd.spec.ts#L20)では各DBで未登録の戻り先に `invalid_client`、許可外の書き込み要求に `invalid_scope` が返った。どちらもHTTP 400でリダイレクトしなかった。
- 補助処理だけの試験では、公開情報以外のパスとPOSTの404、配信遅延からの復帰、内容の不一致・接続プロセス終了時の後片付けを確認した。設定の競合と実行ファイルの不足は試験開始前に検出した。

### 回帰試験と残った警告

Rustは通常419件が成功。通常除外のうちPostgreSQL 11件、Moto 1件、辞書3件を個別に実行して成功した。残る1件は親試験が起動する子プロセス。書式検査、ネイティブ・WASM向けClippy、WASMの往復変換、Webの型検査と単体590件も成功した。MCP検索とRESTの照合はIPADICとIPADIC-NEologdを両DBで試し、4件成功した。

- Node.js 24.22.1で[下書きの試験](../../web/tests/e2e/draft-store.spec.ts#L14)が `stripTypeScriptTypes` の実験的API警告を出した。今回の変更対象から外した。
- `cargo install wasm-pack --version 0.15.2 --locked` の実行時だけ、ツールの配布用ロックファイルにある `pin-project-lite 0.2.17` が取り下げ済みとの警告が出た。更新後のプロジェクトのビルドでは出ていない。
- Graphify 0.9.61で変更した7ファイルの反映を確認。8,477ノード・23,460辺（抽出22,161、推論1,299）、参照切れ0件。仮想ワークスペースのルート `Cargo.toml` は再抽出後も従来と同じく0ノードで、内容はファイルで確認した。

<a id="document-resource-checks"></a>
## 文書の指定色・折りたたみと画像の取得（2026年12月19日）

[読み取り契約と通信例](document-api-contract.md) ・ [再現手順](verify-external-api.md#両方のストレージでブラウザー試験を再現する) ・ [Orca の担当と取り込み版](orca.md#document-api-implementation)

変更版の権威サーバーとコンテンツ提供サーバーを試験ごとの HTTPS ポートで起動した。データは専用の Fjall と PostgreSQL に分離した。ソースと試験の最終版は `df3fc242`。

**ブラウザー全592件のうち587件成功、失敗0件、スキップ5件。** 公開 CIMD の URL を必要とする4件と、[Fjall 限定のリンク試験](../../web/tests/e2e/document-links.spec.ts#L194)の PostgreSQL 分1件を除外した。以下の個別検証や再実行には全体試験と重なるものがある。

| 確認対象 | 結果 |
| --- | --- |
| 文書の読み取り | [同じ文書を REST と MCP で取得](../../web/tests/e2e/document-resources.spec.ts#L90)し、結合表、文字色と背景色の重なり、節・現在地・葉の選択を照合した。`annotated` の既定で省いた本文・画像はリンクにも現れず、キーで一段、`expand_collapses` で全段を取得できた。旧形式の出力と検索も確認した。 |
| 画像の権限と応答上限 | [両 MCP 版での PAT 試験](../../web/tests/e2e/document-resources.spec.ts#L232)で権限の有無、別 Book、版変更、挿入の解除、画像と Book の削除、失効を確認した。JSON-RPC の ID を含めて [8 MiB ちょうどと 1 バイト超過](../../web/tests/e2e/document-resources.spec.ts#L394)を区別できた。 |
| MCP クライアント | 公式 TypeScript SDK `@modelcontextprotocol/sdk` 1.32.3 を一時環境に導入し、2025-11-25 で接続した。両 DB × ローカル保存・S3 互換保存（Moto）の4組で、空の一覧、文書内リンク、`resources/read`、`asset_get` を確認した。原本と縮小版の MIME と復号したバイト列がそれぞれ REST と一致した。 |
| OpenAPI | [OpenAPI 3.2.0](external-api.openapi.json) の27パス・32操作・42スキーマを検査した。上記4組で、既定・全展開とリンク・ノードと画像情報なしの3種類の実応答を `AnnotatedDocument` と照合した。 |
| 通信例 | [読み取り契約](document-api-contract.md)の REST 3要求と MCP 4要求を取り出し、ハンドルと版を試験データの値に置き換えて両 DB で実行した。Markdown を含む初回の応答全体と、画像の `resource_link` が例に一致した。 |
| ブラウザーの検証画面 | [Chromium・Firefox・WebKit の試験](../../web/tests/e2e/external-api-options.spec.ts#L735)を両 DB で2回ずつ実施し、12件成功。表示画像をデコードし、方式・ツールの切替、トークンの消去、画面を閉じる操作で画像が消え、対応する Blob URL が破棄されることを確認した。 |
| Rust・WASM | 通常419件成功。通常除外の16件のうち PostgreSQL 11件、Moto 1件、辞書3件も個別に成功した。残りは親試験が起動する通知用子プロセス。書式検査、全ターゲットと SSDF の WASM 向け Clippy（警告をエラー扱い）、WASM 往復変換も成功した。 |
| Web・検索 | Web ビルド、テストを含む型検査、単体試験590件、辞書を使う MCP 試験8件、ブラウザーの Book 検索とネイティブ検索の照合に成功した。Vite の 500 kB を超えるチャンクの警告は変更前から出ている。 |

### 変更前に発行した PAT で読み続けられるか

Fjall と PostgreSQL の両方で、次の更新試験に成功した。試験中にデータの書き換えやトークン移行用のコマンドは必要なかった。

1. 拡張前の `defc137` で権威・コンテンツ提供の両サーバーを起動し、画像と入れ子の折りたたみを含む文書を保存した。読み取りと閲覧セッションを許可した PAT を発行し、ハンドルと各形式の応答を記録した。
2. 両サーバーを停止し、同じ DB、画像保存先、公開オリジンで `df3fc24` に切り替えた。旧 PAT とハンドルをそのまま使い、REST の既定出力・Markdown・HTML・平文・JSON・SSDF がすべて更新前とバイト単位で一致した。MCP の既定の `get_document` の結果も一致した。
3. 旧 PAT で `annotated` の画像参照は見えるが、リンクが付かず、MCP の画像機能も公開されないことを確認した。画像権限を明示して PAT を再発行すると原本が取得できた。新しいリンクを旧 PAT で使うと原本・縮小版の両方が HTTP 404 になり、旧 PAT での本文取得は引き続き成功した。

### 開発用 localhost:8443 での再起動と認証後の試験

既存の PostgreSQL と設定を維持し、`4b43976` からビルドした権威サーバー、コンテンツ提供サーバー、Web を配備した。再起動後、開発用 CA で HTTPS を検証し、`/` とアセットの計132ファイルがビルド結果と一致した。MCP の保護リソースメタデータは更新前の `documents:read` に加え `images:read` を返した。認証なしの `initialize` は HTTP 401 と `invalid_token` を返した。

Chromium 159.0.8154.6 で試験利用者を新規登録し、ログアウト後に鍵ファイルと PIN で再ログインした。専用の WorkShop と Book に[画像・結合表・入れ子を含む試験文書](../../web/tests/e2e/document-resource-fixture.ts#L37)を保存し、既存の試験をこの環境向けに調整して実行した。

- REST と MCP で、折りたたみの省略・一段展開・全展開、文字色と背景色、節と閲覧セッション、検索を照合した。旧形式で内側の本文も取得できた。期待する版が違う場合、REST は HTTP 409 を返した。
- MCP 2025-11-25 と 2025-06-18 で、画像権限がある場合に空の `resources/list` と文書内リンクを確認した。`resources/read` と `asset_get` の原本・縮小版は REST とバイト単位で一致した。文書読み取りのみの PAT では画像リンクが付かず、原本・縮小版の URL はともに HTTP 404 となった。
- [API 設定画面](../../web/tests/e2e/external-api-options.spec.ts#L788)から画像権限付き PAT を発行し、HTTP と MCP の画像プレビュー、切替時の破棄、PAT の失効を確認した。別途発行した3件では失効前に HTTP 200 だった文書取得が失効後に HTTP 401 となり、MCP も HTTP 401 になった。試験利用者の有効な PAT が0件であることを確認してログアウトした。

### OAuth の検証範囲

以下は `df3fc242` 時点の記録。公開HTTPSからの取得は[後続の検証](#mcp-warnings-cimd)で確認した。

- 公開 CIMD の URL は未指定。別途、[既存の認証試験](../../crates/auth/src/oauth/tests.rs#L106)と同じ方法でクライアント情報をキャッシュした試験専用の権威サーバーを一時的に作った。[OAuth のブラウザー試験](../../web/tests/e2e/oauth-cimd.spec.ts#L44)は REST・MCP × 両 DB × 画像権限あり・なしの8件に成功した。同意、PKCE、コード交換、画像の読取後に更新で権限を文書だけに絞る操作、旧画像リンクの拒否、失効を確認した。公開 HTTPS からの CIMD 取得は未検証。試験用のキャッシュ設定は製品に含めていない。

### 実装との対応

[SSDF の選択と出力](../../crates/ssdf/src/external/annotated.rs#L92)を [REST と MCP 共通の処理](../../crates/content/src/external/annotated.rs#L131)から呼び出す。[リンク候補の照会](../../crates/content/src/external/images.rs#L104)と画像取得は、[権威側の文書・版・挿入位置の照合](../../crates/documents/src/external/images.rs#L117)を共有する。[画像サービス](../../crates/images/src/reading.rs#L90)が返したデータを [MCP のリソースまたは画像ブロック](../../crates/content/src/mcp/images.rs#L35)へ変換する。

Graphify 0.9.61 で再生成し、変更した Rust・TypeScript 82ファイルを確認した。8,466ノード、23,441辺（抽出22,143、推論1,298）、参照切れ0件。ルートの仮想ワークスペース用 `Cargo.toml` は再実行しても抽出ノードが0件で、グラフ外にある。上記の処理はソースで確認した。

## RustのClippy警告と起動診断（2026年12月18日）

Rust 1.100.0（x86_64 Linux）で、修正前の `39e13e4` にあった警告22件を解消した。[検証手順](run.md#試験)に沿って、ワークスペースの全ターゲットとSSDFのWASMライブラリの両方で、警告をエラーとして扱うClippy検査に成功した。

- `result_large_err` 20件は共通の [StartupError](../../crates/startup/src/lib.rs#L12) に起因した。設定ファイル・行列・設定項目・対象を必要時だけ確保する `StartupLocation` に分けた。`size_of` で測定した `StartupError` と `Result<(), StartupError>` はともに184バイトから96バイトになった。5種類の任意項目の有無を組み合わせた32通りで、変更前後の診断文が一致した。
- `enum_variant_names` 1件は [Inline::Image](../../crates/ssdf/src/document.rs#L395) に改名し、保存時の型名を `inline_image` と明示した。`needless_borrow` 1件は[表の試験](../../crates/ssdf/tests/tables.rs#L253)で余分な参照を削除した。
- Rustの通常試験は373件成功。通常除外の16件のうちPostgreSQL 11件、MotoでのS3保存先切り替え1件、辞書関連3件も個別に成功した。残る通知試験の子プロセスは親試験から実行した。
- WASM往復変換、Webビルド、テストを含む型検査、Web単体試験584件に成功。インライン画像と表のE2E試験はFjallとPostgreSQLで各5件成功した。

## Webのテスト全体の型検査（2026年12月18日）

[検証手順](run.md#webの型検査)に `npm --prefix web run typecheck:test` を追加した。Git管理下のTypeScript 281ファイル（アプリ175、テスト103、設定2、移行スクリプト1）がすべて検査対象に入ることを確認した。WASMを再生成した状態で、修正前に6ファイルで再現した24件は修正後に0件となった。アプリの型検査とWebビルドも成功した。

- 通信モックの引数、MCPの版、保存結果の照会、削除・復元コマンド、DOM要素の型を修正した。テスト内で明示的に指定していた `any` と `null as never` を解消。型の不一致を検証する[不正入力の試験](../../web/tests/editor-model.test.ts#L657)では `@ts-expect-error` を維持した。
- Web単体試験584件、Book検索のブラウザー試験1件、Fjallの関連E2E試験3件（登録・閲覧・隔離・復旧、削除・復元、表示幅）が成功。`cargo xtask test-wasm` で本文・画像・表の往復変換と保存要求のバイト一致を確認した。

### 追加の型検査

上記24件の修正後に、[テスト用設定](../../web/tsconfig.test.json#L6)で次の5項目を有効にした。アプリ29件とテスト39件の指摘をすべて解消し、今後も `typecheck:test` で検査する。通常のビルド条件は維持した。

| 検査項目 | アプリ | テスト | 対応 |
| --- | ---: | ---: | --- |
| `noUnusedParameters` | 0 | 34 | [利用者登録とデータ投入](../../web/tests/e2e/editor-library.ts#L47)が必要なため、準備だけに使う引数を `library: _library` とした。 |
| `noImplicitReturns` | 18 | 4 | 値がない場合は `undefined`、[文書の子ノードを引き続き調べる場合](../../web/src/editor/blockFrames.ts#L109)は `true` を明示した。 |
| `noImplicitOverride` | 9 | 0 | [表の範囲選択](../../web/src/editor/tableSelection.ts#L29)で基底クラスのメンバーを上書きする箇所に `override` を追加した。 |
| `noUnusedLocals` | 2 | 1 | 未使用の `Slice`、`Workshop`、`pageDialog` のインポートを削除した。 |
| `noFallthroughCasesInSwitch` | 0 | 0 | 変更不要。 |

修正後にWebビルド、281ファイルの型検査、単体試験584件、Book検索のブラウザー試験1件、WASM往復試験が成功した。E2Eは `library` の受け取り方を変更した7ファイル34か所を対象に、[下書きの版と受領状態](../../web/tests/e2e/editor.spec.ts#L1061)や[ツリー移動の条件](../../web/tests/e2e/tree-move.spec.ts#L106)を変えるケースを含めてFjallで40件すべて成功した。

## インラインセルと画像の配置（2026年12月18日）

実装 `fcc5b55` の[保存仕様](table-v9.md#インライン画像とブロック画像)と[画像の操作](images.md#本文に挿入する)を確認した。担当と統合順は [Orca Run 台帳](orca.md#インラインセルと画像の配置2026年12月18日)にある。

| 範囲 | 確認結果 |
| --- | --- |
| Rust | `cargo fmt --all -- --check` と `cargo test --locked --workspace --no-fail-fast` が成功。371件成功、16件除外。うち PostgreSQL の11件と Moto を使う S3 保存先切り替え1件も個別に成功。残りは通知プロセスの子テスト、辞書素材を要する2件、手動ベンチマーク。 |
| Web・WASM | `npm --prefix web test` は584件成功。`cargo xtask test-wasm` で既存7本文、結合表、明示リンク、段落・セルのインライン画像とブロック画像を Rust → WASM → ProseMirror → WASM で往復し、保存要求のバイト列も一致した。アプリと変更した試験の型検査が成功。対象外の試験まで含む追加の厳密検査では、基点にもある型エラー24件が残る。 |
| 操作と表示 | [配置変更](../../web/tests/e2e/inline-images.spec.ts#L142)、[表セルでの挿入と保存](../../web/tests/e2e/table-v9.spec.ts#L208)、[ブラウザー下書きの復元](../../web/tests/e2e/editor.spec.ts#L1060)を両 DB で確認した。v1 と試験版 v9 のどちらも、受領済み・未受領を照会し、自動で再送しない。Chromium・Firefox・WebKit で原寸・縮小・下端揃え・画像選択・削除後の代替表示を確認した。並行実行時に Firefox で表示待ちが1度タイムアウトしたため、試験用サーバーのキャッシュを分離して再試験した。 |
| ブラウザー全体 | 一括実行が途中で終了したため、追加した下書き試験を含め、DB ごとに全件を再実行した。Fjall は284件成功・3件スキップ、PostgreSQL は283件成功・4件スキップ。うち S3 の2件をローカルの Moto で再実行して成功。計574件中569件成功、失敗0件。外部 CIMD 4件と Fjall のみで行うリンク試験の PostgreSQL 分1件は対象外。 |

### localhost:8443 の同一バージョン移行

1. [移行手順](run.md#ssdf-v9-への移行)に従い、隔離した PostgreSQL 18 で照合・適用・再検証と復元を試した。確認だけでは書き換えがなく、再適用で変換対象0件。更新した27レコードを戻し、全レコードと形式情報が一致した。停止後の最新バックアップでも同じ手順を確認した。
2. 対象は原本28件と作業本文12件。原本20件と作業本文2件の計22表・実セル288個をインライン配列に変更した。空段落だけの7セルは空配列になった。本文全体を照合し、セル内の旧段落キー以外のキー、文字、表の属性、表外のブロック画像2件、リンク、個別改訂、受領記録を保持した。実データにない複数段落・セル内画像・結合は[変換試験](../../web/tests/ssdf-migration.test.ts#L243)とブラウザー試験で確認した。
3. DB・設定・画像原本・コンテンツデータ・旧 Web と実行ファイルは所有者専用ディレクトリに退避した。切り替え後、全40件が v9 のまま再読込でき、変換対象は0件、検索索引も準備済み。両サービスが `active` で、HTTPS 配信の132ファイルが検証済みビルドと一致した。Chromium でログイン画面の表示、未認証時の認証確認と受領照会の HTTP 401 を確認した。編集操作は隔離した試験用アカウントで実施した。

## SSDF v9 の表と移行（2026年12月18日）

[表の保存仕様](table-v9.md)と[起動前の移行手順](run.md#ssdf-v9-への移行)に従い、ソース `58a14c2` で確認した。統合順と担当は [Orca Run 台帳](orca.md#ssdf-v9-の表と移行2026年12月18日)にある。

| 範囲 | 確認結果 |
| --- | --- |
| Rust | `cargo fmt --all -- --check` 成功。`cargo test --locked --workspace` は367件成功、16件除外。そのうち専用DBを使う11件は個別に空のPostgreSQLを用意して成功。 |
| Web・WASM | `npm --prefix web test` は548件成功。`cargo xtask test-wasm` で旧版の拒否、変換後の下書き検証、既存7本文と結合表・明示リンクの往復、保存要求のバイト一致を確認した。`cargo xtask build` と単独のWebビルドの配信内容が一致した。 |
| ブラウザー | FjallとPostgreSQLで全566件のうち初回551件成功、9件スキップ、6件失敗。セル内段落を含む文字取得、結合セルの余白での右クリック、画像Alt欄の指定、旧端末のブラウザー試験の準備を修正した。最終ビルドで該当6件を直列再実行し全件成功。スキップは外部CIMD、S3、画像上限試験、片方のDBのみで実行するリンク試験。 |
| 表の回帰試験 | 最終ビルドで表と選択・メニューを対象に100件を追加実行し全件成功。[表の機能試験](../../web/tests/e2e/table-v9.spec.ts)で詳細設定と表題の同期、セル内の段落・画像、表単位のAND、閉じた祖先の展開を確認した。[旧下書き](../../web/tests/e2e/editor.spec.ts#L1062)は受領済み・未受領の両方で自動再送がないことを確認した。 |

### PostgreSQL とプレビュー

1. プレビューのバックアップを隔離した PostgreSQL 18 の別DBに復元した。事前検査で全1,019レコードが変化しないこと、移行と再読込、再適用時の変換0件を確認した。移行差分を戻した後も、元の全レコードと件数・チェックサムが一致した。変換不能な本文と同時更新を想定した[一括保存の試験](../../crates/ssdf-migrate/src/tests.rs)も通過した。
2. `localhost:8443` の旧サーバーを停止し、DB・設定・画像原本・コンテンツデータ・旧Webを利用者専用領域に退避した。停止後のバックアップでも復元と変換を確認してから実環境に適用した。原本28件と作業本文12件の内訳は v1 が31件、v2 が1件、v4 が6件、v8 が2件。すべてv9で再読込し、検索索引を更新した。
3. 旧表の表現に戻して本文全体を照合した。22表・実セル288個の内容、表題、見出し位置、既存の全キー、文書のリンク・個別改訂・保存要求の受領記録を保持した。実データに結合セルはなかったため、結合の変換と不正な被覆は[変換試験](../../web/tests/ssdf-migration.test.ts)と[Rustの表試験](../../crates/ssdf/tests/tables.rs)で確認した。
4. 切り替え後は両サービスが `active`。HTTPSで配信した133ファイルと検証済みビルドの内容が一致した。Chromiumでログイン画面の表示、Cookieなしの認証確認と受領照合のHTTP 401を確認した。文書の編集操作は隔離した試験用アカウントで実施した。

## 画像ビューワの操作と中断（2026年12月18日）

旧版 `cf472e7` と統合版 `6d366d3` を比較した。[操作仕様](images.md#ビューワで拡大する) ・ [再現手順](run.md#画像を登録して本文に挿入する) ・ [Orca の分担](orca.md#画像ビューワの操作と中断2026年12月18日)

**Firefox 162 で、旧版が別のタブやアプリでの移動も画像に反映することを再現した。** 報告の「握った手のまま動かない」現象と同じ原因かは確定していない。

Linux の仮想画面で、画像を左クリックで3回拡大した。左ボタンを押したまま切り替え、移動先でマウスを動かして離し、元の画面に戻った。表は表示領域の中央から見た画像の中心位置で、右と下を正とする CSS px。修正版はどちらも切り替え前の倍率と位置を保ち、次の左ドラッグで移動した。

| 操作 | 切り替え直前 | 旧版で復帰 | 修正版で復帰 | 修正版で次のドラッグ後 |
| --- | --- | --- | --- | --- |
| Ctrl+Tab で別タブへ（204%） | (65, 38) | (135, 96) | (65, 38) | (105, 58) |
| Alt+Tab で別アプリへ（193%） | (42, 21) | (99, 67) | (42, 21) | (2, 1) |

両方とも Xvfb 上でマウスとキーを操作した。別アプリの試験は Openbox と一時プロファイルを使った。WebDriver 経由ではアプリを切り替えてもページがフォーカスを保持する場合があったため、この試験ではドライバーを外し、`blur` と `document.hasFocus()` の変化を記録した。

- `npm --prefix web test` は508件成功、失敗・除外0件。[状態遷移の単体試験](../../web/tests/viewer-machine.test.ts)12件と、[Firefox・Chromium の回帰試験](../../web/tests/image-viewer.test.ts#L233)各14件を含む。押下中の Esc、ホイール・キーによる拡縮、複数ボタン、捕捉失敗、解放通知の欠落と遅延などを試験した。ビューワ関連47件を3回続けて再実行し、毎回全件成功した。テストの型検査と Web ビルドも成功。
- 実装を React の StrictMode で動かし、Firefox 159・Chromium 159・WebKit 27.2 で各21条件を追加確認した。捕捉・解放時の例外やイベントの欠落は試験側で発生させた。中断後の移動やクリックが残らず、次の押下からドラッグできた。
- 一時 HTTPS 環境の Fjall とローカル保存で、Chromium の画像操作2件・画像 API 1件・共通ウィンドウ6件が成功した。別途、一時アカウントで登録・挿入・保存した PNG を Firefox と WebKit で開いた。ドラッグ中の Esc、背景クリック、再ドラッグ、終了後のフォーカス、再表示時の全体表示、ドラッグ中の削除通知を確認した。
- `localhost:8443` で配信された HTML・JavaScript・CSS は検証済みのビルドと一致した。稼働中の利用者の文書や画像は変更していない。

ブラウザーから新たな押下が届かない間、移動だけでドラッグを再開することはない。ヘッドレスの WebDriver で別タブに切り替えてボタンを離すと、次の操作でも移動だけが届く場合があった。通常版 Firefox の仮想画面では最初の押し直しで復帰した。実機のタッチとペン操作は未検証。

`graphify update .` 後は7,745ノード、21,320辺（抽出20,113、推定1,207）、264コミュニティ。変更したソース・テスト6ファイルを収録し、接続先の欠落は0件。従来どおりワークスペース定義の [Cargo.toml](../../Cargo.toml#L1) は抽出0件の警告が出た。

## 文書ビューの画像ボタン（2026年12月18日）

基点 `ee9ed9f` で、[共通のボタン装飾](../../web/src/reader/reader.css#L28)が画像専用の指定を上書きし、ボタンの幅に原寸幅が使われることを再現した。本文幅782 px、原本720 × 540 px、幅指定128 pxでは、Chromiumでボタンが約740 × 105 pxになり、右の空白もクリックを受け取った。[画像とボタンの最大幅を共有](../../web/src/images/ImageFigure.tsx#L29)し、[装飾を画像に限って解除](../../web/src/images/image-viewer.css#L14)した結果、両者は128 × 96 pxで一致した。[画面例](images/reader.png) ・ [Orcaの分担](orca.md#文書ビューの画像ボタン2026年12月18日)

- 統合版 `2fa14de` の Web ビルドが成功。Web 単体466件と、Fjall・ローカル保存を使った Chromium の画像操作2件が成功した。[回帰試験](../../web/tests/e2e/images.spec.ts#L144)は旧版では画像とボタンの上端の差4.59 pxで失敗した。修正版では通常時とホバー時の装飾、四辺の差1 px以内、右余白で開かないこと、画像クリックと Enter・Space による起動、Esc 後のフォーカス復帰を確認した。
- 一時環境のアカウントで登録から削除までを試験した。別途、localhost:8443 の配信 CSS と実コンポーネントが生成した HTML を組み合わせ、Chromium・Firefox・WebKit で各50条件を確認した。原本5種類、本文幅88・782 px、幅のみ・高さのみ・両方2通り・指定なしで、画像の縦横比とボタンの範囲が許容差1 px以内に収まった。

## 画像挿入とSSDF v8（2026年12月17日）

[画面例と操作](images.md) ・ [試験手順](run.md#画像挿入を試験する) ・ [Orca の分担](orca.md#画像挿入とssdf-v82026年12月17日)。対象は統合後の `5c1c462e9690e46cdf08802752aed78545b74a17`。実際の文書用 DB や外部サービスのアカウントは使わず、一時環境の権威・コンテンツ両サーバーを HTTPS で接続した。

| 試験 | 結果 |
| --- | --- |
| Rust ワークスペース | `cargo test --locked -j 6 --workspace` が352件成功、失敗0件、通常除外16件。`cargo fmt --all -- --check` 成功 |
| 通常除外分の追加試験 | 専用スキーマごとに PostgreSQL 11件、ローカル S3 互換環境で保存先の切り替え1件が成功。画像クレート単独の `--include-ignored` は全15件成功で、前記の件数と重複する |
| WASM ・ビルド | `cargo xtask test-wasm` で既存データと v8 画像ノードの変換を確認。`cargo xtask build`、画像関連のテストの TypeScript 型検査が成功 |
| Web 単体 | `npm --prefix web test` で466件成功、失敗・除外0件 |
| Chromium の画像試験 | [画像操作](../../web/tests/e2e/images.spec.ts#L241) 6件と [API・上限](../../web/tests/e2e/image-api.spec.ts#L28) 4件が成功。失敗・除外0件 |
| 既存機能の回帰試験 | `v7-editor.spec.ts` と `block-cursor.spec.ts` 52件、`editor.spec.ts` の水平線と `ui.spec.ts` のメニュー・画面幅4件が成功。うち一部は Firefox・WebKit でも実行 |

### 本人と別アカウントの動作

Chromium 159.0.8154.6 の仮想パスキーを使い、次の4構成それぞれで利用者を2人ずつ新規登録した。S3 はループバックで起動した Moto 5.2.7 の `sousarc-test` バケットを使用した。

| DB | リソースディレクトリ | S3 互換 |
| --- | --- | --- |
| Fjall | 登録・保存・表示・権限・削除が成功 | 同左 |
| PostgreSQL 18.7 | 登録・保存・表示・権限・削除が成功 | 同左 |

- 1,280 × 960 px の PNG を登録し、取得した原本と送信バイトを照合。新規 Page に幅120 px で挿入し、保存した v8 の本文・カスタム Alt・キャプションを再読み込みで確認した。別ユーザーの一覧は空で、原本と画像情報の取得はともに404。本人による削除のキャンセル後には原本を取得でき、削除確定後には再読み込みしても Alt とキャプションが残った。
- ビューワの原寸・全体表示・ボタン・左右クリック・ホイール拡縮・左ドラッグ・中クリック後の倍率と中央位置、Enter・Space での起動と Esc での終了を確認した。
- 両 DB で、挿入画面からの送信をサーバー登録後・応答到着前に中止して再試行。画像が1件、計上が1回分、予約量が0であることを確認した。高さ `5em` だけを指定した画像の縦横比と、ビューワを無効にした表示も確認した。
- 両 DB とリソースディレクトリで1枚32 MiBを8枚登録。32 MiB + 1 byte は413、合計256 MiB 到達後の追加は `quota_exceeded`。1枚を削除すると再登録できた。原本の保存先を local → S3 → local と変更して両方の原本を取得・削除する試験も成功した。
- [外部編集試験](../../crates/documents/src/mutations/external_edit/tests.rs)で、外部からの新しい UUID の追加拒否、他人の原本の参照拒否、削除済みの参照を保った再保存を確認した。4形式の画像検証・不正形式の拒否は [Rust 試験](../../crates/images/src/validate/tests.rs)で確認した。

### 検証範囲と静的解析

本番の S3 サービス、物理認証器、実機タッチ・ペン操作は未検証。画像のブラウザー通し試験は Chromium と PNG を使用。16ビットのアニメーション PNG は現行のデコーダーで扱えない。通常除外のうち辞書データが必要な3試験と通知試験用の子プロセス単独実行は集計に含めない。`cargo clippy --locked -p sousarc-images --all-targets` は成功し、既存の `sousarc-fjall` で `result_large_err` 警告2件が出た。

`graphify update .` 後は7,726ノード、21,277辺（抽出20,073、推定1,204）、258コミュニティ。追加・変更したソースとテスト68ファイルをすべて収録し、接続先がない辺は0件。ワークスペース定義の [Cargo.toml](../../Cargo.toml) は抽出ノード0件で、基点のグラフでも未収録。各クレートの定義と画像処理のソースを別途確認した。

## 折りたたみ・囲み枠・ルビ・色（2026年12月17日）

[操作と画面例](wysiwyg-v7.md)・[試験の再現](run.md#ssdf-v7-の編集と検索を試験する)・[Orcaの分担](orca.md#折りたたみ囲み枠ルビ色2026年12月17日)。統合版は `65160712b5636093650a6ddc71c237bb124b6656`。枠の余白操作を加えた最終実装は `edfb8764b6c48be5061717f2c8769001728cc9cf`。

| 検査 | 結果 |
| --- | --- |
| Rust | `cargo test --locked --workspace` で330件成功、14件は既定で実行対象外。そのうち文書保存と検索APIのPostgreSQL試験は別の試験用DBで個別に実行し、2件とも成功。`cargo fmt --all -- --check` 成功 |
| 保存と外部出力 | `cargo xtask test-wasm` で既存7本文、保存要求のバイト一致、下書き、結合表、リンク、v6・v7を確認。[SSDF試験](../../crates/ssdf/tests/v7.rs)で旧版の拒否、キー、部分木、HTML・Markdown・平文出力を確認。OpenAPIの5要素、旧版の制限、キー要件、属性異常をJSON Schemaで検査 |
| Web | `cargo xtask build` と変更した試験14ファイルのTypeScript型検査が成功。`npm --prefix web test` は444件成功、失敗・スキップともに0件 |
| ブラウザー | 最終実装で[新機能](../../web/tests/e2e/v7-editor.spec.ts#L108)7件と[ブロック境界](../../web/tests/e2e/block-cursor.spec.ts#L55)19件を、FjallとPostgreSQLの両プロジェクトで実行。各26件、計52件成功。新機能はローカルHTTPSの権威・配信サーバーと各DBを使い、ブロック境界はViteで試験用画面を配信した |
| 既存機能を含む回帰試験 | 統合版のFjall全273件で270件成功、公開CIMDの設定が必要な[OAuthの2件](../../web/tests/e2e/oauth-cimd.spec.ts#L11)をスキップ。残る1件は見出し開閉ボタンの追加で試験用CSSの指定がずれたため、見出し直後のコードを指定するよう修正。最終実装で上記52件に含めて成功を確認 |

### ローカルサーバーで確認した操作

- Chromiumで新規Pageを作り、折りたたみの中に見出しと重要枠を置いた。「月影」に「つきかげ」、文字色 `#3366cc`、背景色 `#fff0aa` を付け、保存・再読み込みで初期状態と書式を確認。別文書から見出しへ移動し、読みの検索で親文字の抜粋を確認。再ログイン後に読みを「げつえい」に変更して保存した。
- 見出し全体を置き換えるときに開閉ボタンが選択に入ったため、ProseMirrorのウィジェットを見出しの直前に移した。表・コードのTab移動を保ち、Shift+F10で開閉できることを確認。閉じた枠の設定変更、未選択での空枠挿入、次に入力する文字の色指定も確認した。
- Chromium・Firefox・WebKitで読みの修正・解除、色の適用・解除、右クリックで枠を外した後の本文保持を確認。パスキーの登録はChromiumの仮想認証器で行い、他の2ブラウザーには試験用セッションを引き継いだ。
- [幅360pxでの色選択](../../web/tests/e2e/v7-editor.spec.ts#L359)では矢印移動、3桁HEX、入力エラー、標準色入力との同期、適用前の見本、Esc、取り消しを確認。[複数セル](../../web/tests/e2e/v7-editor.spec.ts#L430)では空セルを除外し、リンクとルビの維持、混在表示と両方の色の保存を確認。

最終実装の初回実行は42件成功時点でプロセスが終了したため、出力先を分けて全52件を再実行した。OS固有の色選択ダイアログの手動操作、実機のタッチ・ペン・日本語IMEは未確認。

`graphify update .` の結果は7,342ノード、20,187辺（抽出19,021、推定1,166）、252コミュニティ。変更したRust・TypeScript・TSX・CJSの73ファイルをすべて収録し、接続先の欠落は0件。従来どおりワークスペース定義の [Cargo.toml](../../Cargo.toml#L1) は抽出0件。CSSと変更した3つのJSONにはファイル単位のノードがないため、直接確認した。

## 内部リンクの検索と選択（2026年12月17日）

実装は `986b05adac4aee17d22c096d1b33242761ba3be1`。試験を追加した版は `d550e60a05fbbd40b6f13f43d3f0f51411461e68`。[操作手順](run.md#文書や見出しへのリンクを使う)・[試験の再現](run.md#文書と見出しのリンクを試験する)・[v0.2との比較](document-links.md#v02-から引き継いだ操作)・[Orcaの分担](orca.md#内部リンクの検索と選択2026年12月17日)

| 検査 | 結果 |
| --- | --- |
| ビルドと単体試験 | `cargo xtask build`、変更した試験6ファイルの型検査、`npm --prefix web test` の414件が成功。[候補と検索条件](../../web/tests/link-search.test.ts)、[見出しの抽出](../../web/tests/link-outline.test.ts)、[貼り付けとの一致と履歴](../../web/tests/editor-picked-link.test.ts)を含む。 |
| 一時HTTPS・Chromium | [検索から保存・移動、修復](../../web/tests/e2e/link-picker.spec.ts#L28)、[ウィンドウ操作](../../web/tests/e2e/link-window.spec.ts#L36)、[表の範囲選択](../../web/tests/e2e/editor.spec.ts#L1231)がFjallとPostgreSQL 18で各5件成功。ローカルに作成した試験用DBは終了時に削除した。 |
| Chromium・Firefox・WebKit | Fjallでウィンドウ操作が各2件成功。パスキーの登録だけはChromiumで行い、FirefoxとWebKitでは同じ試験用セッションで画面を操作した。検索・再試行・Esc・閉じるボタン・本文の選択復元・幅360pxの表示を確認。 |
| 回帰試験 | 実装中にPlaywrightのFjallプロジェクトを分割実行した。途中で終了した実行は未完了の試験を再実行し、266件のうち264件が成功。公開CIMDを用意していないため[OAuthの2件](../../web/tests/e2e/oauth-cimd.spec.ts#L11)はスキップした。統合後にリンク・編集・ウィンドウ関連の18件を再実行してすべて成功。各行の試験には重複がある。 |

「スプライトの生態」を編集し、「交換札」で検索した「スプライトの通貨」の文書全体と「交換札の仕組み」を選んだ。保存・再読み込み後、前者はページの先頭、後者は指定した見出しへ移動した。同じ見出しの閲覧URLを貼り付けても、表示は文書名、リンク先は同じ `sarcdoc:UUID#_FbFaMe64-c` になった。表では4セルを選び、文字のある3セルにリンクが付くこと、太字と空セルが保たれること、1回の取り消しで元の範囲に戻ることを確認した。

初回の検証で、閉じると本文の文字選択が解除される場合と、検索欄に文字があるとEscで窓が閉じない場合を確認した。本文へのフォーカス復帰と検索欄のEsc処理を修正し、3ブラウザーで再検証した。検索の遅延と失敗、権限不足、見出し再確認時の本文消失は試験側で応答を差し替えた。日本語IMEはイベントで模擬し、実機のIME・タッチ・ペン操作は未確認。

`graphify update .` で7,172ノード、19,592辺（抽出18,450、推定1,142）、243コミュニティを確認した。変更したTypeScriptとTSXの17ファイルをすべて収録し、接続先の欠落は0件。従来どおりワークスペース定義の [Cargo.toml](../../Cargo.toml#L1) は抽出0件の警告が出た。メンバー15件のマニフェストは収録されている。

## 文書と見出しへのリンク（2026年12月17日）

統合版 `f0d201f5cf7ed563cc967fdc19cd005e534bee73`。[操作手順](run.md#文書や見出しへのリンクを使う)・[貼り付けと移動の仕様](document-links.md)・[Orcaの分担](orca.md#文書と見出しへのリンク2026年12月17日)。

| 検査 | 結果 |
| --- | --- |
| ビルド・型検査 | Rustの権威・コンテンツ提供サーバー、`npm --prefix web run build`、変更した試験9ファイルの型検査が成功した。 |
| 単体試験・SSDF | `npm --prefix web test` は399件すべて成功。[URLの判別と権限付き取得](../../web/tests/link-service.test.ts)、[保存済み見出し](../../web/tests/editor-heading-links.test.ts)、[貼り付けと取り消し](../../web/tests/editor-link-paste.test.ts)、[タブの再利用](../../web/tests/tabs.test.ts)を含む。`cargo xtask test-wasm` でSSDFの往復と保存要求のバイト一致も確認した。 |
| Chromium・一時HTTPS・Fjall | [鍵ファイルで再ログインする試験](../../web/tests/e2e/document-links.spec.ts#L186)が1件、[コピーの対象、権限不足、タブ切り替え、下書き復元の試験](../../web/tests/e2e/link-guards.spec.ts)が3件成功した。 |
| 認証を使わない編集操作 | [文字列と複数セルの選択、見出し・表題・書式なし貼り付け](../../web/tests/e2e/link-paste.spec.ts)はChromium、Firefox、WebKitで各3件成功。テキスト欄で Ctrl＋C を押し、編集画面で Ctrl＋V または Ctrl＋Shift＋V を押した。 |
| 既存の回帰試験 | Chromiumの `fjall` プロジェクトで編集、表、下書き、閲覧、ツリー、メニューなど14ファイルを実行。192件中191件が成功し、残る1件は再試行で成功した。[表の選択とドラッグ](../../web/tests/e2e/editor-table-pointer.spec.ts)はFirefoxとWebKitでも各12件すべて成功した。 |

初回に[ツリーの読み上げ案内](../../web/tests/e2e/ui.spec.ts#L463)の末尾が変わったため、既存の「Enterを押すと開きます。」の前にコピー操作を案内するよう修正し、コピー操作の説明も試験に加えた。修正後の3並列実行ではこの試験は成功したが、[別の試験](../../web/tests/e2e/ui.spec.ts#L189)で「スプライトの通貨」をダブルクリックした際、行が選択されても5秒以内に閲覧中の表示に切り替わらないことが1回あった。コードを変更せず単独で3回連続成功し、続けて `ui.spec.ts` 全9件も1並列で成功した。原因は特定できていない。

### 登録から保存・再読み込みまで

ChromiumでML-DSA-87の鍵ファイルを生成・ダウンロードして新規登録した。ログアウト後に未認証であることを確認し、同じ鍵ファイルとPINを使って再ログインした。サンプルのBookに画面からリンク元とリンク先のPageを作成し、初期の表や長い本文を保存APIで用意した。検証後に鍵ファイルと一時環境を削除した。

ツリーでリンク先を1回クリックし、Ctrl＋C と Ctrl＋V で文書名のリンクを挿入した。閲覧画面の見出しからURLをコピーし、「あいうえおかきくけこさしすせそ」の「かきくけこ」をマウスで選んで貼り付けた。[保存した本文](../../web/tests/e2e/document-links.spec.ts#L313)には `sarcdoc:UUID` と `sarcdoc:UUID#アンカー` が入り、外部URLはそのまま残った。再読み込み後も5文字の太字とリンク、表の3セルのリンクと空セルを確認した。

編集画面で追加した見出しのリンクは保存直後にコピーできた。内部リンクをクリックすると編集タブが開き、移動後も選択範囲、下書き、取り消し履歴が残った。閲覧URLの直接表示と再読み込みでも指定位置へ移動した。手動コピー欄を閉じた後にブラウザーの選択位置が本文の外へ移る問題を修正し、[Escから見出しの編集・削除・取り消し・下書き復元まで](../../web/tests/e2e/link-guards.spec.ts#L94)を確認した。

### コードグラフと確認範囲

`graphify update .` で7,108ノード、19,325辺（抽出18,186、推定1,139）、247コミュニティを確認した。接続先の欠落は0件。変更したTypeScriptとTSXの32ファイルをすべて収録した。ルートの [Cargo.toml](../../Cargo.toml#L1) はパッケージを定義しないワークスペースのため抽出0件の警告が出た。メンバー15件のマニフェストは収録されている。今回の認証付き試験はChromiumとFjallで実行した。PostgreSQLとmacOS実機での⌘キー操作は未確認。

## WYSIWYG編集機能の再検証（2026年12月17日）

[表編集と座標判定の変更](README.md#wysiwyg編集機能の改善2026年12月16日)をまとめた状態で、セルの移動からリンクの保存までを再検証した。Webの実装と試験は12月16日のOrca統合版 `f94e018` と一致する。以下は今回の実行結果で、[前日の96件の比較試験](#wysiwygの座標とセルの再選択2026年12月16日)とは別に集計した。

| 検査 | 結果 |
| --- | --- |
| ビルド・型検査・単体試験 | Webビルドと変更した試験15ファイルの型検査が成功。単体試験は370件すべて成功した。 |
| ブラウザー操作 | [表のキー移動と色分け](../../web/tests/e2e/editor-tab.spec.ts#L91)、[ドラッグ](../../web/tests/e2e/editor-table-pointer.spec.ts#L34)、[右クリック](../../web/tests/e2e/editor-context-coordinates.spec.ts)、[余白](../../web/tests/e2e/block-cursor.spec.ts)、[コードの折り返し](../../web/tests/e2e/code-block.spec.ts#L35)の5ファイルで、Chromiumは91件、FirefoxとWebKitは各81件成功した。クリップボード権限や変換入力の制御を使う10件はChromiumで実行した。 |
| 編集と保存 | 一時環境のFjallとPostgreSQLで[文書編集の試験](../../web/tests/e2e/editor.spec.ts)が各39件成功した。[セル内改行](../../web/tests/e2e/editor.spec.ts#L1812)や[選び直した範囲へのリンク設定](../../web/tests/e2e/editor.spec.ts#L1229)を保存し、再読み込み後の表示を確認した。 |
| 操作手順の確認 | [4行4列の表を使う手順](run.md#表の中を移動してセル範囲を選び直す)を別途ChromiumとFjallで実行した。再読み込み後もB2の改行とB2・B3のリンクが残り、C2・C3は空で、D2の「秋」にリンクは付かなかった。 |

コードグラフは6,983ノード、18,887辺で、接続先の欠落は0件。今回の変更全体でTypeScriptとTSXの32ファイルを収録した。メニュー定義のJSONと配色のCSSは実ファイルと画面試験で確認した。ルートの `Cargo.toml` は従来どおり抽出0件。実機でのタッチ、ペン、日本語IMEの操作は未確認。

## WYSIWYGの座標とセルの再選択（2026年12月16日）

統合版 `f94e018`。[操作仕様](editor.md#右クリックメニューと表の操作)・[Orcaの分担](orca.md#wysiwygの座標とセルの再選択2026年12月16日)。

B2～C3を選択したとき、ブラウザーの連続した文字選択はD2やA3も通る。修正前にD2の文字から小刻みに動かすと、3ブラウザーともセルの移動を防ぐ処理が `dragstart` を取り消し、元の選択が残った。D4へ一気に動かすと、`dragstart` が起きずに始点と終点がともにD4になる例もあった。

[マウスの処理](../../web/src/editor/tablePointer.ts#L57)は押したセルを始点に固定し、移動中とボタンを離した時点で表示座標から終点を求める。[選択セルの判定](../../web/src/editor/tableSelection.ts#L51)は、選択色を付けたセルの集合を使う。カーソル移動の順序や文書への変更の適用には引き続き論理位置を使う。

- ビルド、変更したテストの型検査、単体試験370件が成功した。[セルのドラッグ](../../web/tests/e2e/editor-table-pointer.spec.ts)と[右クリック](../../web/tests/e2e/editor-context-coordinates.spec.ts)を含む共通試験はChromium・Firefox・WebKitで各85件、計255件が成功した。クリップボード権限やIME入力を含むChromiumの試験も104件成功した。両者には重複がある。
- 追加の比較では、通常・空・縦結合・横結合の4種類の表で、選択方向、文字上と余白、細かな移動、一度の移動、移動イベントの欠落、内側のドラッグとクリックを各ブラウザー32通り試した。同じ条件で期待した始点・終点、選択の保護、本文の保持を満たしたのは、修正前の一回の計測で34/96件、修正後は96/96件。セル上までドラッグした87件すべてでホバー先も一致した。
- Firefoxのヘッドレス試験でウィンドウ外の座標を直接指定すると移動と解放が届かなかった。Xvfb上でウィンドウを開き、OSからマウス入力を送って確認した。ウィンドウの外で離す4例と表内での再選択2例が3ブラウザーですべて成功した。タッチ、ペン、実機の日本語IMEは未確認。
- [選択した文字の表示領域](../../web/src/editor/editorCoordinates.ts#L26)、選択変更通知より先に開くメニュー、[コードの折り返しと右から左に書く行](../../web/src/editor/codeBlock.ts#L284)、[横並びや表示順を変更したブロックの余白](../../web/src/editor/blockCursor.ts#L15)を確認した。右から左に書く行では行境界のオフセットが逆順になるため、コードの上下移動にはキャレットと文書端の縦位置を使う。
- [リンク編集](../../web/src/editor/commands.ts#L187)は選択セルごとに適用・解除し、空セル、範囲外、既存の書式を保った。[実サーバーでの編集試験](../../web/tests/e2e/editor.spec.ts#L1229)は一時的なFjallとPostgreSQLで各39件、計78件成功した。再選択、保存、再読み込み、閲覧、再編集とSSDFキーの一意性を確認した。
- コードグラフは6,983ノード、18,887辺で接続先の欠落は0件。変更したコードと試験の18ファイルを収録した。ワークスペース定義のルート `Cargo.toml` は従来どおり抽出0件だった。

## WYSIWYGのセル範囲のドラッグ（2026年12月16日）

統合版 `c02cebc`。[操作仕様](editor.md#右クリックメニューと表の操作)・[Orcaの分担](orca.md#wysiwygのセル範囲のドラッグ2026年12月16日)。

修正前はB2からC3までを選択し、C2の文字から表の前の段落へドラッグすると、元の4セルが空になり、段落の位置に別の表ができた。ブラウザーの文字選択に含まれるD2からでも再現した。`cut` と `paste` は発生しなかった。[セル範囲の処理](../../web/src/editor/tableSelection.ts#L76)が選択内容を表に変換し、`prosemirror-view` 1.44.0の `src/input.ts` の `handleDrop` が元の内容を削除して挿入した。修飾キーによる複製時は[エディタの処理](../../web/src/editor/identity.ts#L214)が表を挿入した。

- [マウス操作試験](../../web/tests/e2e/editor-table-pointer.spec.ts#L84)の移動2例と複製1例は、修正前にChromium・Firefox・WebKitのすべてで失敗した。修正後は編集欄の外でボタンを離す場合も含め、各4例でブラウザーの `dragstart` がキャンセルされ、`drop` が発生しなかった。本文、表の数、選択範囲と向き、取り消し履歴を保ち、直後の選び直しもできた。
- ビルド、変更したテストの型検査、単体試験356件、Chromiumの画面試験66件、FirefoxとWebKitの各25件、一時的なFjall環境での9件が成功した。
- 追加の実マウス検証では、結合セルの一部を含む場合やキーボードで逆向きに選択した場合など、3ブラウザーで計21例の範囲を維持した。通常の文章と単一セル内の文字列を選んだ計6例では移動できた。
- 再起動後、`https://localhost:8443/` で初期画面が表示され、配信ファイル130件が検証済みビルドと一致した。取得したファイルを使い、一時環境で9セルをドラッグした後も、元の表と選択、クリップボードの内容が保たれた。コピー、切り取り、結合、取り消しを行い、保存と再読み込み後も元の表の20個の本文セルの内容が一致した。
- コードグラフは6,930ノード、18,723辺で、接続先の欠落は0件。変更したコードと試験の4ファイルを収録した。ワークスペース定義のルート `Cargo.toml` は従来どおり0ノードだった。

## WYSIWYGの表編集メニュー（2026年12月16日）

統合版 `c364f3a`。[操作仕様](editor.md#右クリックメニューと表の操作)・[Orcaの分担](orca.md#wysiwygの表編集メニュー2026年12月16日)。

- Webのビルド、変更したテストの型検査、単体試験345件が成功した。
- [表のメニュー試験](../../web/tests/e2e/editor-context-coordinates.spec.ts)は旧版で18件中15件が失敗し、統合後は18件すべて成功した。範囲内外の右クリック、Shift＋F10、結合の確認と解除、前後への挿入・追加、取り消しを確認した。共通メニューとカーソル移動の試験を含めてChromiumで62件、表の操作をFirefoxとWebKitで各10件検証した。
- [実サーバーを使う試験](../../web/tests/e2e/editor.spec.ts)は一時的なFjall環境で9件成功した。別文書の行を範囲の下に追加し、保存して再読み込みした後も、書式、改行、元の行の位置が保たれた。
- 縦横の結合を含む5行5列の表で、ヘッダ設定3種類、17セルの始点と終点、行と列、メニューの挿入・追加とリボンの追加を組み合わせて照合した。4,140通りで挿入位置とカーソル位置が一致し、取り消しで表と選択が戻った。結合をまたぐ1,062通りでは警告が表示され、文書と取り消し履歴は変わらなかった。
- 再起動後に `https://localhost:8443/` から取得した配信ファイル130件が検証済みビルドと一致した。取得したファイルを使い、別の一時環境で逆向きの範囲選択、クリップボードの読み取り中に選択を変えた場合の中止、読み取り失敗後の貼り付け、結合と解除、取り消しを確認した。
- コードグラフは6,925ノード、18,713辺で、接続先の欠落は0件。ルートの `Cargo.toml` は従来どおり抽出0件。メニュー定義のJSONは実ファイルとブラウザー試験で確認した。

## SSDFのリスト編集（2026年12月14日）

統合版 `c4b2ae8`。[操作仕様](editor.md#改行と削除)・[Orcaの分担](orca.md#ssdfのリスト編集2026年12月14日)。

[子リストの引き継ぎ試験](../../web/tests/e2e/editor.spec.ts#L1722)では、Cの子D・E・FのうちEをShift+Tabで一段浅くし、Backspaceを2回押した。箇条書きと番号付きのいずれでも、DとFがCの子に戻り、カーソルはDの末尾に移った。取り消しとやり直しの後に保存し、元のSSDFからEの項目だけを取り除いた木とキーを含めて一致した。再読み込み後の閲覧表示も確認した。

| 検査 | 結果 |
|---|---|
| Web | ビルド、変更したテストの型検査、単体321件が成功。Nodeのカバレッジ計測で `listTree.ts` と `listInput.ts` の行は各100%、分岐はそれぞれ97.53%と96.72%。 |
| 連続操作 | [固定シードの試験](../../web/tests/list-operations.test.ts)で64操作を検証。別途、混在リストで100系列各100操作を実行し、Enter、Tab、Shift+Tab、境界でのBackspaceとDeleteによる本文の欠落、表示順の変更、子リストだけの項目、同種の隣接、SSDF往復の不一致がないことを確認した。 |
| SSDF | `cargo test --locked -p sousarc-ssdf` で49件成功。HTML出力とMarkdown再解析でCの下にD・Fの2項目を確認。 |
| ブラウザー | Chromiumのブロック末尾・Tab・行内削除33件が成功。この中のリスト関連7件をChromium、Firefox、WebKitの各ブラウザーで再実行し、21件成功。 |
| 保存と再読み込み | 一時環境のFjallとPostgreSQLで各9件成功。空項目の連続Enter、子の引き継ぎ、貼り付け直後の切り取りの取り消し、異種リストの境界での移動を含む。 |
| コードグラフ | 6,892ノード、18,599辺。変更したソースとテスト17ファイルを収録し、接続先の欠落は0件。従来と同じくワークスペース定義のルート `Cargo.toml` は0ノード。 |

## WYSIWYGのブロック末尾（2026年12月14日）

統合版 `77483c8`。[操作手順](editor.md#改行と削除)・[設定と移動先](wysiwyg-v6.md#ブロック末尾のカーソル)・[Orcaの分担](orca.md#wysiwygのブロック末尾2026年12月14日)。

変更前のChromiumで文末の段落の下やリストの右をクリックすると、Backspaceの1回目でブロック全体を選択し、2回目で削除した。水平線の右をクリックしてDeleteを2回押すと、次のリスト全体が消えることも[保存・再読み込み試験](../../web/tests/e2e/editor.spec.ts#L1574)で再現した。

| 対象 | 確認結果 |
| --- | --- |
| 単体・ビルド | `npm --prefix web test` で293件成功。`cargo xtask build web` と変更した試験の型検査も成功した。 |
| 選択位置 | 空項目や入れ子を含むリスト1,500例で、全段落を列挙して得た先頭と末尾に一致した。本文段落がない431例では、直後の段落先頭への移動と移動先なしの両方を確認した。 |
| Chromium | ブロック末尾、コード、Tab、行内削除、メニューの座標試験で48件成功。別途、段落・両リスト末尾でCDPによる日本語の変換入力とUndo・Redoを確認した。実機IMEの候補操作は未確認。 |
| Firefox・WebKit | ブロック末尾、コード、Tabの各36件成功。Chromium専用のCDP・クリップボード権限を使う4件を除いた。 |
| 保存・再読み込み | 一時環境のFjallとPostgreSQLで各7件成功。水平線直後のDeleteを2回、リストと最終段落の末尾でBackspaceを各2回押し、「青りんご」「洋なし」「覚え書き」が「りんご」「洋」「覚え」として保存された。水平線、要素の順序とキーを維持し、再読み込み後の表示も一致した。 |
| コードグラフ | 6,863ノード、18,480辺。変更したTypeScript全11ファイルの収録と全辺の接続先を確認した。従来どおりワークスペース定義だけのルート `Cargo.toml` は0ノードで、収録済みソースの欠落はなかった。 |

## WYSIWYGのTab操作（2026年12月14日）

[操作手順](editor.md#tabとshifttab)・[Orcaの分担](orca.md)。本体の統合版は `0b4d156`、試験の追加・型調整を含む版は `e66872b`。変更前は本文の途中でTabを押すと本文がフォーカスを失い、新しい実画面テストで再現した。

| 対象 | 確認結果 |
| --- | --- |
| 単体・ビルド | `npm --prefix web test` で276件成功。WASM・TypeScript・Viteを含む `cargo xtask build web` と、変更した試験に対するES2024の型検査が成功した。 |
| Chromium | 本文・表・リスト・コードのTab、Esc直後の退出と取り消し、IME変換中の入力、ブロック間カーソル、行内要素の削除、座標によるメニュー検査で42件成功。字下げと既存タブ文字の表示幅を既定の4と設定変更後の2で確認した。 |
| Firefox・WebKit | 本文とコードのブラウザー試験は各24件成功。ChromiumのCDPやクリップボード権限を使う試験は対象外。実機の日本語IMEの候補操作は未確認。 |
| 保存・再読込 | 一時環境でFjallとPostgreSQL各8件成功。本文の入力位置、Escからのボタン移動、下書き復元、保存後の閲覧とサーバーの本文に半角空白4個が残ることを確認した。表のEnter、リボン、Markdown、水平線とブロック削除も確認した。 |
| コードグラフ | 6,805ノード、18,320辺。変更したTypeScriptファイルの収録とすべての辺の接続先を確認した。テストの型調整後は構造に変化がなく、生成時点は `dbd7b49b`。ワークスペース定義だけのルート `Cargo.toml` は前回と同様に0ノード。 |

## 本文編集とコンテキストメニュー（2026年12月13日）

[実装の仕様と確認方法](wysiwyg-v6.md)・[操作手順](editor.md#本文の入力とコピー)・[Orcaの分担](orca.md)。本体の最終変更は `29aab51c`、追加のテスト調整は `13704452`。

| 対象 | 確認結果 |
| --- | --- |
| 形式と保存 | `cargo test --locked --workspace --no-fail-fast` で315件成功。通常は除外されるPostgreSQL用の10件も、試験ごとに空のDBを用意して成功した。実辞書が必要な3件は未実施。通知のプロセス試験が子として起動する1件は単独実行していない。 |
| WebとWASM | `npm --prefix web test` で263件成功。`cargo xtask test-wasm` と型検査を含む `cargo xtask build` が成功した。水平線を含むv6のキーとリンク、旧版の保存要求のバイト列を確認した。 |
| Playwright全体 | 350件中、FjallとPostgreSQLで各173件、合計346件成功。公開HTTPSの `SOUSARC_TEST_CIMD_URL` を指定していないため、外部APIとMCPの認可試験を各DBで2件ずつ除外した。 |
| ブラウザー別の操作 | Chromium、Firefox、WebKitで各16件成功。余白からの選択、コードの削除、座標のJSON、確認と取り消し、空の行内要素と連結絵文字を確認した。ブラウザー固有のクリップボード権限やCDPを使うIME試験はChromiumで実施した。 |
| コンテキストメニュー | 長い一覧をスクロールしただけで別の枝に切り替わる問題を再現して修正した。両プロジェクトで `context-menu.spec.ts` を3回ずつ実行して54件成功した。 |
| 静的検査 | `cargo fmt --all -- --check`、変更した `sousarc-ssdf` と `sousarc-documents` に対する `cargo clippy --locked -p sousarc-ssdf -p sousarc-documents --all-targets --no-deps -- -D warnings` が成功。全体では既存の `StartupError` に対する `clippy::result_large_err` が `transport` と `fjall` でエラーになり、この警告だけを許可した全体検査は成功した。 |
| コードグラフ | `graphify update .` で6,750ノード、18,184辺、238コミュニティ。変更したRustとTypeScriptの全ファイル、代表的なシンボルの行、全辺の接続先を照合した。テストのみの調整後の再実行では構造が変わらず、生成時点は `29aab51c` のまま。ワークスペース設定のみのルート `Cargo.toml` は変更前と同様に0ノードだった。 |

最終ビルドの全体試験では、関連文書とその表の両方を拾っていたテストを完全一致に変更した。実行プロセスが途中で終了したため、収集一覧をプロジェクト、ファイル、テスト名で成功ログと照合した。成功済み319件に加えて、未完了分と修正したテストを合わせてFjallで4件、PostgreSQLで23件を再実行し、全件成功を確認した。水平線とブロックの後ろへ入力した段落は、両DBで実際に保存して読み直した。

## master統合版の受入試験（2026年12月9日）

比較元は `master` の `9fae7a332f3c02c0c6df01a2fb04be6aa6bc0b7d`。文書とOpenAPIの修正を含む `bddf35fd47b3ed82b2a95df0962f15782382e8fe` で、権威サーバー・コンテンツ提供サーバー・Webを `cargo xtask build` からビルドした。Linux、Rust 1.100.0、Node.js 24.22.1、PostgreSQL 18.7、Playwright 1.65.1を使用した。[機能別の変更](README.md#masterからの機能別差分)・[試験手順](run.md#試験)

| 対象 | 統合版での結果 |
| --- | --- |
| Rust | `cargo fmt --all --check`、警告をエラーにしたClippy、`cargo test --locked --workspace` が成功。通常試験は296件。 |
| PostgreSQL・実辞書 | 通常実行で除外される14件のうち、10件の保存・認証・文書契約を個別の空スキーマで実行し、実辞書を使う3件をIPADICとIPADIC-NEologdで確認した。残り1件は通知回復試験が起動する子プロセスで実行した。[実辞書の準備](lindera.md#検索比較の再現) |
| Web・WASM | 単体213件と型検査を含む本番ビルドが成功。`cargo xtask test-wasm` で既存7本文、結合表、v5リンクをRust・WASM・ProseMirror間で往復し、保存要求のバイト一致を確認した。Book検索のブラウザー試験はIPADICあり・なし各1件が成功した。 |
| GUIモック | 単体43件、Chromiumのブラウザー試験58件、本番ビルドが成功した。 |
| 公開HTTPS | 両DBで290件を収集し、fjall・PostgreSQLともに143件成功・2件スキップ、計286件成功・失敗0件。Chromium・Firefox・WebKitからのAPI検証を含む。[公開HTTPSの試験条件](verify-external-api.md) |
| API定義・コードグラフ | 公開RESTの26パス・31操作、OpenAPI内部参照51件を照合した。Graphify 0.9.61で6,328ノード・16,998辺・215コミュニティを生成し、MCP機能試験、エディター、GUIモックの代表シンボルをソースの行と照合した。[OpenAPI](external-api.openapi.json)・[グラフレポート](../../graphify-out/GRAPH_REPORT.md) |

公開OAuthクライアントのメタデータURL（`SOUSARC_TEST_CIMD_URL`）を設定していないため、外部API用とMCP用のCIMD試験を各DBで2件ずつスキップした。両DBを別プロセスで同時に起動した先行試験では、Cargoが証明書生成用の `xtask` を起動できず、実行を中断した。表の公開HTTPSの結果は、リポジトリ既定のPlaywright 1ワーカーで両DBを通した全件の記録である。

Graphifyの抽出では、ワークスペース設定だけを持つルートの `Cargo.toml` は0ノードとなった。抽出器の対象外はCSSなど37ファイル。共有グラフにある全ノードの参照先ファイルと、全辺の両端のノードIDを確認した。

## 初期実装の検証（2026年12月1日）

2026年12月1日、Linux 上の Chromium 159.0.8154.6・Node.js 24.22.1・PostgreSQL 18.6 で確認した。再現手順と環境変数は[起動・検証手順](run.md)にある。

| 検証対象 | 結果 |
| --- | --- |
| Rust workspace | ワークスペースのビルドと通常試験59件が通過。内訳は認証9件、コンテンツ中継1件、文書30件、fjall 7件、SSDF 12件。PostgreSQLの保存契約・文書書き込み・Page移動の永続化・通知の試験はそれぞれ専用の空スキーマで実行した。 |
| 書式と静的検査 | `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings` 成功。 |
| ReactとWASM | Web版の単体試験82件、型検査を含む本番ビルド、実WASMの往復試験が通過。既存モックは単体43件、編集画面のブラウザ試験12件、ビルドが通過した。 |
| 配信物 | 編集画面と言語定義を必要時に読み込む。モックの9個のJSONから抽出した本文、見出し、ID、原本の相対パスなど4文字以上の164文字列を、配信する全ファイルのUTF-8・JSONエスケープ表現と照合し、該当は0件。 |
| ブラウザ結合 | fjall・PostgreSQLで各36件、計72件が通過。各DBで32件はケースごとに専用のHTTPS入口と保存先を用意し、4件はChromiumのIndexedDBで下書きの独立性と消去を確認した。 |
| コード索引 | Graphify 0.9.61 で再生成し、2,232ノード・5,498エッジを確認した。workspace専用のルート `Cargo.toml` は抽出器がノードを生成しないため、定義はファイルを直接参照する。 |

## 本文編集のタブとSSDF v3

2026年12月3日、FjallとPostgreSQLを使ったChromiumの結合試験178件、Web単体試験131件、RustのSSDF試験26件が通過した。既存7本文は全ノードのキーと保存要求のバイト列まで一致した。斜体・小字・打ち消し線を重ねた本文は、保存後の閲覧と再編集でも3書式と傍点を保持した。[結合試験](../../web/tests/e2e/editor.spec.ts)・[保存形式の試験](../../crates/ssdf/tests/contract.rs)

1024×640、390px幅、分割ペインで、画面内の段落から表への移動・タブ切替・表外への移動を繰り返し、ツールバーの高さ・本文の上端・本文の縦スクロール位置の差がそれぞれ1 CSS px以内であることを確認した。210px幅では表を離れた際に「基本」タブが表示範囲へ戻り、本文のフォーカスを保った。「お気に入り」をJSONに追加した構成でもEndキーで到達でき、未登録のコマンドIDと重複タブIDはビルド開始時に検出した。[タブ定義](editor.md#本文編集のリボン)・[Orca作業記録](orca.md#本文編集ツールバーとssdf-v32026年12月3日)

Graphifyを更新し、ツールバーと新書式のソース位置を照合した。ルートのCargo.tomlは既存の抽出器で0ノードとなるため、依存解決はロック付きCargoビルドで確認した。

## 文書ツリーの並べ替え

Fjall・PostgreSQLの両方で、Book・子孫を持つPage・両スコープのLocal Tagを並べ替えた。開いた検索結果とTagの関連文書はツリー順を反映し、権威サーバーの再起動後も並びが復元された。390px幅のナビでは、ノブを端に保持したときのスクロールと、Esc・ペイン外での取り消しを確認した。別の画面が先に並べ替えた場合は409で最新順を取得し、編集中のタイトルは手元に残った。[ブラウザ結合試験](../../web/tests/e2e/editor.spec.ts)・[保存と競合の試験](../../crates/documents/src/tests_order.rs)

Pageの階層移動では、自分自身・子孫へのドロップ、別階層のPageの前後への挿入、折りたたんだBookへの追加を両DBで確認した。開いていた子孫のパンくずと閲覧URLは移動先に切り替わり、編集中の子孫では下書きが保たれた。別Bookへ移動して戻すと、元のBook Local Tagの表示と関連文書が復元された。IDの重複は移動全体を取り消し、競合・通信失敗時の診断はコンソールで確認できた。[ブラウザでの階層移動](../../web/tests/e2e/tree-move.spec.ts)・[保存・同時更新と再起動](../../crates/documents/src/tests_move.rs)

文書を2番目のLocal Tagに重ねても、最初のLocal Tagの上に挿入位置が表示された。入れ子のPageをBook直下の末尾へ、BookをWorkShop内のBookの末尾へ移動した。逆にLocal TagをPageやBookに重ねると、同じ範囲のLocal Tagの先頭に移った。再読み込み後の並びも両DBで確認した。[文書とLocal Tagの境目の試験](../../web/tests/e2e/tree-move.spec.ts)

ローカルプレビューでは、更新前の権威サーバーが兄弟の並べ替えAPIに404を返していた。権威サーバーとコンテンツ提供サーバーを再起動し、同じHTTPS入口で `tree/reorder` と `tree/move-page` が未認証の要求に401を返すこと、配信中のHTML・JavaScriptのエントリーファイル・CSS・WASMがビルド結果と一致することを確認した。書き込みを伴う検証には専用の試験DBを使った。

## エディターの受入試験

| 操作 | 確認した結果 |
| --- | --- |
| ヘッダから作成・更新 | BookとPageからの子ページ作成は同じペインの新規タブに開き、初回保存後は同じタブで編集を継続。Book・Page・2種のLocal Tagの更新は元のタブで行い、別ペインの検索結果、付与タグ、関連一覧にも変更を反映した。Global Tag、別所有者、未認証からの変更は権威サーバーが拒否した。 |
| 本文と書式 | 7本文でRustが生成した編集データをWASM、ProseMirror、WASMの順に通し、すべてのキーと保存要求のバイト列が一致した。実ブラウザでタイトルと本文H1の独立、表の見出し・行列・表題、太字・傍点、外部リンク、内部リンクの節移動を確認した。 |
| コードと日本語入力 | Markdownの見出しと通常行の表示色を比較し、先頭空白・タブ・末尾改行が保存後も一致した。コードと段落の境界を矢印で移動し、どちらからも同じ履歴を取り消し・やり直せた。日本語IMEはChromiumの入力メソッド合成イベントで確認した。1024×640と390×640で本文と保存操作を確認した。 |
| 保存と復元 | 同じ版からの同時保存では片方だけが確定し、もう一方は下書きを保持して新しい版を確認できた。作成応答を遮断しても、同一要求の再送によって子ページは1件に保たれ、送信中に追記した内容は次の保存で確定した。再読み込み・タブを閉じた後の復元とログアウト時の消去も確認した。 |
| 原本と通知 | 既存原本Aのバイト列が更新後も一致し、再索引後の検索結果は保存した作業版Bを指した。副作用を記録した直後、配信完了の記録前にプロセスを終了。両DBで別プロセスが同じイベントIDの版1を再配送し、次に版2を配送して待ち行列が空になった。 |

ブラウザ経由の書き込み、本文の往復、通知の再配送は別々に再実行できる。[編集E2E](../../web/tests/e2e/editor.spec.ts)・[WASMとProseMirrorの往復](../../web/tests/editor-wire.ts)・[プロセス再開の試験](../../crates/documents/src/hooks/tests/process.rs)

## モックと閲覧画面の比較

「スプライト設定」を開いて、同じ画面幅・ブラウザの既定文字サイズで比較した。

| 確認箇所 | 変更前とモックでの見え方 | 実装後 |
| --- | --- | --- |
| 1440px幅のヘッダーと左ナビ | Web版はヘッダー高57px・ナビ幅320px。モックは48px・288px。 | 初期値をモックの寸法に合わせ、本文の基準文字サイズを16pxから18px相当に変更した。 |
| 390px幅の本文 | Web版はナビが本文の上を占め、本文領域が画面上端から約523px下に始まった。モックは3列が残り、見出しが4行に折り返された。 | 初期表示は本文を全幅で使う。本文領域は上端から約124pxで始まり、同じ見出しが1行に収まった。 |
| ヘッダーの認証操作 | Web版にはモックにない認証器の追加フォームがあり、ヘッダー内で展開していた。 | 検索とアカウント操作はヘッダーに収め、追加フォームはその直下に重ねた。開閉しても本文の開始位置は動かない。 |

別途、2つのWorkShopの一覧とツリーを試験データとして返し、異なるWorkShopの文書を開いた状態で再読み込みした。双方のタブ名と選択中の文書が復元され、390px幅では長い文書名がタブの中で省略された。

## ブラウザからの確認

| ケース | 同じ公開HTTPS入口で確認した操作 |
| --- | --- |
| アカウントと閲覧権限 | メール確認、パスキーによる利用者検証、鍵ファイル方式の追加と再ログイン、誤PINの拒否、確認値の同時消費、復旧後の旧セッション失効。所有者は投入・再索引・再起動後も文書を読める。別ユーザーの一覧と検索には表示されず、既知の文書キーでも404。 |
| パスキーの画面操作 | 登録画面からCTAP2仮想認証器を登録し、ログアウト後に同じ認証器で再ログイン。 |
| 鍵ファイルと閲覧画面 | メールリンクを開き、ブラウザのWebCryptoで鍵を生成。暗号化ファイルを保存し、保存したものとの一致を確認して登録。別ファイル、未選択、選択キャンセルでは確定できない。再読込とPINでログイン。別タブへのログアウト反映、Bookと6ページの本文、TagからBookへの移動、見出し「交換札」と表セル「受け取る」から同じ節への移動を確認。 |
| 閲覧タブと再読み込み | 空のタブ、同じ文書の別々の読み位置、検索ヒットから節への移動、再読み込み後の検索再実行を確認した。新しいブラウザタブは先頭文書から始まる。文書の取得時に404を返すと対象のタブが空になり、最後のタブを閉じてもナビから別の文書を開ける。 |
| タブの移動と合流 | タブの前後への挿入、他ペインへの移動、最後のタブが抜けたペインの閉鎖を確認した。ドラッグをEscapeまたはChromiumのタッチ中断イベントで取り消すと、元の配置を保った。 |
| 四辺への分割と境界操作 | 1920px幅で四辺へのドロップを組み合わせて5ペインを表示。境界のドラッグで本文の幅が全角約12字、高さが3行を下回らず、ダブルクリックで左右・上下がそれぞれ等分された。1000px幅で左ナビを開閉した場合と390px幅でペインを切り替えた場合の配置復元も確認した。 |
| ペイン別の読み位置と検索 | 同じ文書を2ペインに開き、分割比率とそれぞれの読み位置を変えて再読み込みした。3つの値が復元され、片方で検索結果の節に移動しても、もう片方の読み位置は維持された。 |
| ナビと表示幅 | 1440px幅で左ナビの初期幅288px、ドラッグ・キー操作、開き直した時の幅とツリーの展開状態、ダブルクリックによる初期幅への復帰を確認した。768px幅と390px幅では見出しと最初の段落が初期画面に収まった。390px幅での表の横スクロール、長いタブ名、認証器追加パネル、ナビから本文への復帰も確認した。 |
| 画面遷移と再試行 | メール確認値を手入力して登録。切替前の本文の応答を遅延させ、切替先に上書きしないことを確認。不正なSSDFを1回返し、エラー表示から再試行して実データへ復帰。 |
| メール確認応答の消失 | 権威側で登録メールの確認が成功した直後の応答を遮断し、同じブラウザから状態を照合して鍵登録へ進む。未確認の手続きは鍵登録へ進めない。 |
| 復旧確認後の切断 | 復旧確認直後にネットワークを切断し、再読込後に同じ手続きで新しい認証器を登録する。消費済みのコードは再入力しない。 |
| タブ復帰時のセッション | 同一利用者がタブに戻ると表示を保持する。別の利用者への切替やログアウト後に戻ると前利用者の画面を破棄する。 |
| メールなしの登録と復旧 | SMTPの設定を省いた状態でパスキーを登録し、再ログイン。誤コードは拒否され、同じ復旧コードの同時使用で成功するのは1件だけ。新しいML-DSA鍵を登録し、その鍵で再ログインした。 |
| 同じDBでの配送設定の切替 | メールなしでML-DSA鍵を登録した利用者は配送再開後もコードで復旧できた。メール確認済みの利用者は停止中もログインでき、コード単独の復旧は拒否された。再開後は同じコードと登録メールで復旧できた。 |

各ケースの起動時に、正規のクライアント証明書で内部APIに到達し、証明書の欠落・異なるCA・誤ったクライアント証明書・TLS 1.2の接続が拒否されることも確認した。[結合試験環境](../../web/tests/e2e/harness.ts)・[認証と認可](../../web/tests/e2e/private-library.spec.ts)・[画面操作](../../web/tests/e2e/ui.spec.ts)・[確認応答の消失とタブ復帰](../../web/tests/e2e/recovery-resume.spec.ts)・[メール配送設定の切替](../../web/tests/e2e/email-delivery.spec.ts)

両DBで、書き込みロックの待機中に期限を過ぎた認証更新が確定しないことを確認した。Unixのfjallでは専用ディレクトリの0700と既存ディレクトリの権限検査、サンプル投入では展開上限違反時の原子性を確認した。配信層では権威停止中の502とリクエスト過大時の413がいずれもJSONと `no-store` を返した。

## 旧版からの更新

fjall と PostgreSQL の両方で、変更前の権威サーバー（`14700e7`）を使ってアカウントを登録し、別ブラウザで登録確認待ちと復旧メール送信済みの手続きを作成した。同じ保存先を配送設定省略の新版で開き、既存セッションと再ログイン、受信済みの値による登録・復旧の完了を確認した。コードだけで拒否された復旧を、送信済みのメール確認値と同じコードで完了できた。配送無効時は、SMTPポートに文字列の仮値が残っている設定でも起動できた。

物理セキュリティキーでの操作、端末内蔵の生体認証器、外部SMTPでの配送は未検証。ML-DSA-87の利用可否は実行時に判定し、非対応ブラウザにはパスキーの選択肢を表示する。

## 右クリックコンテキストメニュー

`f95bb6b` のWebビルドで、fjall・PostgreSQLの両構成を含むPlaywright全116件が通過した。新規WorkShopを作成した直後の切り替え、非アクティブなペインからの複製、編集中の子Pageを含むWorkShop間移動、ID衝突時のコピー、Global TagからLocal Tagへの複製、削除・復元後の本文と付与の保持を確認した。独立したメニュー試験では、親項目の子DOM、画面端での反転、スクロール中の位置合わせ、キーボード操作とフォーカス復帰を確認した。[文書操作の実ブラウザ試験](../../web/tests/e2e/library-menu.spec.ts)・[共通メニューの試験](../../web/tests/e2e/context-menu.spec.ts)

Web単体試験88件、Rust workspaceの通常試験66件、個別に有効化したPostgreSQL契約試験5件、SSDFのWASM往復試験、厳格なClippyを通過した。[保存・再送・同時操作の試験](../../crates/documents/src/tests_library.rs)

## 文書の要約・概要

2026年12月2日、fjall・PostgreSQLの両構成でPlaywright全118件が通過した。390px幅の編集画面で、日本語IMEの入力、要約80・概要600の境界値、上限を1超えたときの保存制御を確認した。閲覧画面では概要の見出しと段落の文字サイズが一致し、画像の代替テキストが表示され、文書内リンクから対象Pageへ移動できた。本文で一致した検索結果は、要約、概要、本文抜粋の順に切り替わり、同じ節を開いた。[編集・検索のブラウザ試験](../../web/tests/e2e/editor.spec.ts)・[作成ダイアログの試験](../../web/tests/e2e/library-menu.spec.ts)

Rust workspaceの通常試験80件、Web単体試験97件、実WASMの往復試験、型検査を含む本番ビルド、書式検査とClippyが通過した。旧概要の記号を保つ移行、旧索引の自動更新、保存再送、原文がちょうど1 MiBのリンクの表示幅も検証した。[文書API・旧データの試験](../../crates/documents/src/tests_editor.rs)・[GFMと表示幅の試験](../../crates/ssdf/tests/overview.rs)

PostgreSQLの個別試験5件は、それぞれ専用の空DBで保存契約、文書書き込み、複製、移動、通知再開を確認した。更新後のコード索引は2,551ノード・6,540エッジで、概要の解析、コピー時のリンク更新、編集欄、自動再索引の関数が含まれる。
