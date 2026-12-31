# SousARC v0.3の実装

[JSONL ログの設定と運用](logging.md) ・ [原本を直接読む](logging.md#view) ・ [役割別の委任と切り戻し](logging.md#delegation) ・ [本人からの問い合わせ](logging.md#lookup) ・ [ログの検証と監査記録](logging-verification.md)

<a id="functions-and-references"></a>
## 関数と文書参照の使い分け

「関数」タブで計算する場所を指定します。通常の文章やセルに式を書いた場合は、そのまま文字として保存されます。「参照」タブでは、式を書かずに文書の一部を表示できます。

| やりたいこと | 操作 |
| --- | --- |
| 同じ表の先頭データ行、2列目の内容を別のセルに表示する | 表示先を[関数セル](function-cells.md#式を入れる)に切り替え、`cell_ref(self, 0, 1).inner()` を試算します。見出しを除いて0から数えます。装飾、リンク、画像も表示します。 |
| 表の合計を本文や別の式で使う | [検索・集計](table-functions.md)を[本文関数](body-functions.md)の出力に設定します。段落内にはインライン関数、複数の出力や箇条書きにはブロック関数を使います。 |
| 別の文書の一節やセルを表示する | [輸出済みなら「輸入」、未輸出なら「取寄」](document-references.md)を選びます。元の文書を変更したら、利用先を開き直すか再取得します。計算に使う場合は[式の外部入力](body-functions.md#別文書の内容を式に渡す)に指定します。 |
| 参照を点検してまとめて配る | Book の[参照の健全性](document-references.md#利用箇所と問題を調べる)で修正箇所を開きます。[一括出力](document-export.md)が有効な環境では、Web の Markdown ZIP、REST、MCP で取得できます。 |

[SSDF v15 と式言語4](../research/v02-to-v03/v15.md) ・ [実装範囲と別途検討する機能](../research/v02-to-v03/handoff.md) ・ [完了時の検証](verification.md#v15-close)

## 文書のダウンロード・アップロード

読む・配るときは[Markdown 一括出力](document-export.md)で、保存済みの文書を Web の ZIP・REST・MCP から取得できる。[サーバー側の許可](config.md#文書の一括出力を許可する)は既定で無効。環境を移して編集を続ける場合は、下記の復元用ファイルを使う。

[操作方法・形式・マージの仕様](document-transfer.md)に、Book・Page・Tag をファイルで移す手順と、別の環境で編集した内容を戻すときの競合解決をまとめた。[実ブラウザー試験](../../web/tests/e2e/document-transfer.spec.ts) ・ [確認結果](verification.md#document-transfer)

## サービス単位のビルドと更新

[初回起動](run.md#ビルドとローカル設定)・[既存環境の移行と更新](deploy.md)・[配備ルートと署名の仕様](deployment-layout.md)・[設定](config.md)・[移行試行](deployment-migration.md)・[検証結果](verification.md#deployment-layout)

## 表・装飾・画像の API と MCP（2026年12月19日）

[文書と画像の読み取り契約](document-api-contract.md)では、表や本文に指定した色の確認、折りたたみの部分取得、REST と MCP での原本・縮小版の取得を説明する。[拡張前の調査](document-api-review.md) ・ [v0.2 の画像リソース調査](image-resources-v02.md) ・ [設計と受入条件](document-api-extension.md)

## masterからの機能別差分

GUIモックを中心とした従来のmaster（`9fae7a332f3c0`）から、2026年12月30日の[指定パスへの配備](verification.md#public-url-merge)までの主な変更をまとめています。動作を試す場合は[起動手順](run.md)と[試験手順](run.md#試験)、実施済みの結果を確認する場合は[検証記録](verification.md)を参照してください。

| 機能 | 追加・変更した内容と実装 | 主な試験 |
| --- | --- | --- |
| 公開 URL | 同じ配布物をドメイン直下でも指定パスでも使える。[設定・前段での転送・OAuth 検出](public-url.md) | [公開経路とブラウザーの通信](../../web/tests/e2e/public-url.spec.ts) |
| Rustの2サーバー | 権威サーバーが認証・文書操作・保存を担い、コンテンツ提供サーバーが公開HTTPSでWebアセットと外部API・MCPを提供する。ブラウザー向けの内部APIは相互TLSで権威へ中継する。[権威](../../crates/authority/src/main.rs)・[コンテンツ提供](../../crates/content/src/main.rs)・[設定](config.md) | [公開入口と権限](../../web/tests/e2e/private-library.spec.ts)・[公開HTTPSの試験環境](../../web/tests/e2e/harness.ts) |
| 保存・認証 | 共通の比較付きバッチをfjallとPostgreSQLで実装し、文書、版、索引、再送結果を保存する。パスキー、FIDO2 セキュリティキー、ML-DSA-87による登録・ログイン、認証器の追加・復旧、任意のメール確認を追加した。[保存契約](../../crates/store/src/lib.rs)・[認証ルート](../../crates/auth/src/router.rs)・[認証仕様](auth.md) | [fjall](../../crates/fjall/src/tests.rs)・[PostgreSQL](../../crates/postgres/tests/postgres.rs)・[認証契約](../../crates/auth/src/tests.rs)・[メール配送](../../web/tests/e2e/email-delivery.spec.ts) |
| 検索・SSDF | サンプル文書を取り込み、前方一致と条件式・重み・辞書を用いた詳細検索を提供する。Book内検索は条件を満たすとWASMで実行する。共有SSDFはv9〜v15を扱い、表示・編集・索引・外部出力に使う。[検索コア](../../crates/search/src/lib.rs)・[検索用データの抽出](../../crates/documents/src/search/projection.rs)・[WASM](../../crates/ssdf/src/wasm.rs)・[検索契約](search.md) | [検索コア](../../crates/search/tests/search.rs)・[検索経路の照合](../../web/tests/e2e/search-connectors.spec.ts)・[SSDF往復](../../crates/ssdf/tests/wasm.cjs) |
| 外部HTTP・MCP | PATとOAuthによる対象範囲付きアクセス、ハンドルによる取得・検索、RESTでの作成・編集、MCPの読み取りツールを追加した。本文、節、ノードで文字色・背景色と折りたたみを取得できる。画像読み取りを許可した場合は文書に挿入された画像を個別に取得できる。セッションを許可したPATではRESTとMCPで閲覧位置を共有できる。[公開REST](../../crates/content/src/external.rs)・[MCP](../../crates/content/src/mcp.rs)・[外部API](external-api.md)・[OpenAPI](external-api.openapi.json)・[閲覧セッション](browsing.md) | [REST・書き込み・周辺関係](../../web/tests/e2e/external-api.spec.ts)・[文書補足・画像](../../web/tests/e2e/document-resources.spec.ts)・[MCP](../../web/tests/e2e/mcp-functional.spec.ts)・[閲覧セッション](../../web/tests/e2e/browsing.spec.ts)・[OAuth](../../web/tests/e2e/oauth-cimd.spec.ts) |
| Web UI・GUIモック | Web本体には閲覧タブとペイン、ツリーの選択・移動、文書とタグの編集、下書き、連携管理を追加した。既存のGUIモックではBook・Page・Tagに一言要約を読み込めるようにし、サンプルは権威の投入CLIでも使う。[Web閲覧画面](../../web/src/reader/Reader.tsx)・[Web編集画面](../../web/src/editor/DocumentEditor.tsx)・[モックの読込](../../src/static-doc/mock/sousarc-v3-mock/src/app/documents/loadWorkshop.ts)・[投入処理](../../crates/documents/src/seed.rs) | [タブ・ペイン](../../web/tests/e2e/ui.spec.ts)・[ツリー移動](../../web/tests/e2e/tree-move.spec.ts)・[編集](../../web/tests/e2e/editor.spec.ts)・[連携管理](../../web/tests/e2e/account-integrations.spec.ts)・[モックの文書ツリー試験](../../src/static-doc/mock/sousarc-v3-mock/tests/doc-nav.test.ts) |

## Web版で使える機能

Web版では、ログインした利用者が自分のWorkShopで文書を閲覧・検索し、ヘッダやツリーから子Pageを作成できる。作成を確定すると親の下に保存され、新しいタブで編集できる。[起動とサンプル投入](run.md)・[編集と保存の仕様](editor.md)

| 機能 | 使える操作 |
| --- | --- |
| アカウント | パスキー、FIDO2 セキュリティキー、または ML-DSA-87の暗号化鍵ファイルとPINで登録・ログインできる。「ユーザオプション」で表示名を変更し、認証器を追加できる。認証器を紛失した場合は復旧手続きで交換できる。外部連携の一括失効とHTTP・MCPの検証も行える。[設定画面の操作](account-options.md) |
| メール | TOMLの `[auth] email_delivery_enabled` は既定で `false`。メールなしで登録した利用者は未使用の復旧コード1個で復旧する。メール確認済みの利用者は、配送停止中もログインでき、新たに復旧を始めるには配送再開後にメールとコードの両方を使う。[認証と復旧](auth.md) |
| 文書 | 所有者のWorkShopに「スプライト設定」1冊と6ページを投入できる。ブラウザではページ階層をたどり、Tagから関連するBookを開ける。 |
| 文書ツリー | WorkShopツリーの各行に六点ノブを表示する。Pageを別のPageの中央に落とすと、その最後の子になる。上端・下端に落とすとそのPageの直前・直後に入り、Bookに落とすとBook直下の最後のPageになる。子孫も一緒に移動する。 |
| [画像](images.md) | 利用者メニュー「画像管理」で原本を登録し、本文の「挿入」→「画像」で選択する。挿入ごとに代替テキスト、キャプション、サムネイルの寸法、ビューワの利用を変更できる。 |
| [文書と見出しへのリンク](document-links.md) | 「基本」→「内部リンク」から文書を検索し、文書全体か見出しを選べる。左ナビや本文見出しからコピーしたリンクも貼り付けられる。文字列や複数セルを選択しておくと元の表示文字を保てる。 |
| コンテキストメニュー | ツリーの余白から最初のWorkShopやBookを作成できる。文書行では子Page・Local Tagの作成、コピー・切取り・貼付け、削除・復元に進める。文書ビューとヘッダからは同じ文書を別ペインで閲覧・編集できる。 |
| 編集 | Book・Pageから子Pageを作成し、Book・Page・2種のLocal Tagのタイトル・一言要約・概要・本文を更新できる。本文は閲覧画面と同じ書式で編集し、コードブロックの言語を選べる。 |
| [関数セルとSSDF v10](function-cells.md) | 同じ文書の表を参照して計算する。式の原文を保存し、編集中の下書きや閲覧中の文書から再計算する。[検証結果](verification.md#function-cells) |
| [文書参照と目次・SSDF v11](document-references.md) | 参照タブの輸出・輸入・取寄・目次・スニペット。閲覧画面は WASM、展開検索と [REST・MCP の閲覧形式](external-api.md#参照と関数セルを展開して読む)はサーバーで展開する。[負荷の計測](reference-cost.md) ・ [検証結果](verification.md#document-references) |
| [表の検索・集計とSSDF v12](table-functions.md) | 一致した行・列の値を取得し、行・列・矩形を集計する。検索語や範囲を表から選んで挿入できる。[負荷の比較](table-function-cost.md) ・ [配備と回帰試験](verification.md#table-function-review) |
| [本文関数と名前付き出力・SSDF v14〜v15](body-functions.md) | 段落で合計を表示し、別の本文関数や関数セルで再利用する。ブロックに複数出力と箇条書きを置き、1件ずつ輸出できる。[外部入力・表検索・リンク検査](verification.md#v15) ・ [初回の検証](verification.md#body-functions) ・ [実機検証と修正](verification.md#body-functions-audit) |
| [Markdown 一括出力](document-export.md) | Book・Page 配下または個別指定した文書をまとめて取得する。通常は式や参照を展開し、原文も選べる。[検証結果と修正](verification.md#document-export-audit) |
| [表と本文の部分参照・SSDF v13](reference-v13.md) | [行・矩形・実セル・文字範囲の選択](document-references.md#表と本文の一部を使う)、通常セルからの再計算、参照元と Book の健全性。[統合試験](verification.md#reference-v13) |
| [表の編集とSSDF v9](table-v9.md) | 表のID・表示名・説明と見出し位置を設定できる。結合・行列操作に対応し、セル内に文字とインライン画像を配置できる。詳細検索で「表」を選ぶと表のメタデータを検索できる。 |
| 閲覧タブ | 「＋」で空のタブを開き、それぞれのタブで文書や検索結果を読み比べられる。タブ名をドラッグして順番を変え、本文の四辺に落とすと左右・上下に分割できる。再読み込みすると配置と読み位置を復元する。左ナビは開閉でき、デスクトップでは幅も調整できる。[操作手順](run.md#文書をタブで読み比べる) |
| 検索 | 検索窓とMCPで文書と節を検索できる。開いている文書や指定した起点に近い候補を、親子・タグ・内部リンクの重みに応じて上位に出せる。[検索APIと辞書](search.md) |

保存先はPostgreSQLとfjallに対応する。ブラウザ試験では同じ公開HTTPS入口からそれぞれのDBを使う。パスキーの試験にはChromiumの仮想認証器、メールにはローカルSMTPを使用する。[検証結果](verification.md)

## 画像挿入と SSDF v8（2026年12月17日）

[画像管理と本文への挿入](images.md)に登録・再試行、サムネイル、ビューワの画面例を掲載した。原本はリソースディレクトリまたは S3 互換ストレージに置き、アカウント別の使用量と画像情報を DB に記録する。[設定手順](config.md#画像の保存先と上限を変える) ・ [検証結果](verification.md#画像挿入とssdf-v82026年12月17日)

## 折りたたみ・囲み枠・ルビ・色（2026年12月17日）

[SSDF v7 の操作と設計](wysiwyg-v7.md)に、見出しの一時開閉と範囲の初期状態、通常枠と5種類のプリセット、ルビと色、共通カラーピッカーの画面例をまとめた。ルビは親文字と読みで検索でき、抜粋は親文字で表示する。[試す手順](run.md#枠とルビと色を試す)・[検証結果](verification.md#折りたたみ囲み枠ルビ色2026年12月17日)・[Orcaでの分担](orca.md#折りたたみ囲み枠ルビ色2026年12月17日)

## WYSIWYG編集機能の改善（2026年12月16日）

表で複数のセルを選んでいても、範囲外のセルからドラッグすれば別の範囲を選び直せる。セル内で改行するときは **Alt＋Enter** を使う。EnterとShift＋Enterは同じ列を上下に移動する。[表で移動と再選択を試す](run.md#表の中を移動してセル範囲を選び直す)

| 操作と仕様 | 変更前 | 変更後 | 検証 |
| --- | --- | --- | --- |
| [セルの移動と改行](editor.md#改行と削除) | EnterでTabと同じ順に進み、Shift＋Enterで改行した。 | Enterで下、Shift＋Enterで上へ移る。矢印キーはセル内の文字や表示行をたどり、端から隣のセルへ移る。 | [キー操作](verification.md#wysiwyg編集機能の再検証2026年12月17日) |
| [編集中のセルとマウス位置](editor.md#編集中のセルとマウス位置の表示) | マウスを重ねた行と列は同じ色だった。 | 編集中のセルを白地に黒枠で示す。マウスを重ねた行は薄い赤、列は薄い黄、ポインター直下のセルは薄い青で示す。 | [表示](verification.md#wysiwyg編集機能の再検証2026年12月17日) |
| [表の右クリックメニュー](editor.md#セルの結合と行や列の操作) | 結合と解除にはリボンを使い、メニューからは行を上、列を左に挿入できた。 | 選択に応じて「セル結合」か「結合の解除」を表示する。空の行・列もコピーした行・列も、選択範囲の前後に入れられる。 | [結合と行・列の操作](verification.md#wysiwygの表編集メニュー2026年12月16日) |
| [選択範囲内からのドラッグ](editor.md#マウスでのセルの選択) | セルの内容が本文に移り、別の表ができることがあった。 | 複数セルの選択範囲と内容を保ち、移動や複製を防ぐ。1セル内で選んだ文字はドラッグで移動できる。 | [移動と複製の防止](verification.md#wysiwygのセル範囲のドラッグ2026年12月16日) |
| [セルの再選択](editor.md#マウスでのセルの選択) | B2～C3の外にあるD2やA3から選び直せない場合や、速く動かすと始点がずれる場合があった。 | 画面上の選択範囲を使って内外を判定し、押したセルを始点にする。表外では元の表の端まで選び、表示領域を越えて押し続けると縦横にスクロールする。 | [再選択の比較](verification.md#wysiwygの座標とセルの再選択2026年12月16日) |
| [書式とリンク](editor.md#選択したセルの書式とリンク) | 範囲外のセルが書式の判定に含まれたり、リンクが付いたりした。 | 選択セルだけを対象にする。リンクは既存の文字にまとめて適用・解除でき、空セルは空のまま残る。 | [保存と再読み込み](verification.md#wysiwygの座標とセルの再選択2026年12月16日) |
| [右クリック、余白、コードの折り返し](editor.md#本文の入力とコピー) | 折り返しや横並びで、画面上の位置と操作対象がずれることがあった。 | 右クリックは選択文字の表示位置、余白のクリックはブロックの配置で判定する。コードの上下移動では折り返した各行をたどる。 | [表示位置と操作対象](verification.md#wysiwygの座標とセルの再選択2026年12月16日) |

Chromium・Firefox・WebKitでセルの再選択や選択範囲の保持を同じ条件で試した。修正前は96件中34件、修正後は全96件が期待どおりに動作した。実機でのタッチ、ペン、日本語IMEの操作は未確認。[検証条件と結果](verification.md#wysiwygの座標とセルの再選択2026年12月16日)・[Orcaでの分担と統合](orca.md#wysiwygの表編集メニュー2026年12月16日)

## Web版の構成

ブラウザーはコンテンツ提供サーバーのHTTPS入口を使う。コンテンツ提供側はReact/WASMを配信し、通常の認証・文書APIを固定の権威宛先へ中継する。外部RESTと公開MCPの要求はコンテンツ提供側が受け、権威側で利用者と対象範囲を照合する。サーバー間には専用CAを用いたTLS 1.3の相互認証を使う。権威側が文書・認証を格納するDBを開き、コンテンツ提供側は文書ハンドル用の保存領域を別に持つ。通常の文書APIはセッションCookieから利用者を取得する。API応答は `Cache-Control: no-store` とし、文書APIの未認証は401、他人の対象と存在しない対象はいずれも404とする。[プロセス設定](config.md)・[外部API](external-api.md)

原典のTauri利用を見越し、型と文書変換はDOM・HTTP・DBから独立させる。設計の根拠、認証の通信契約、統合環境での試験結果は個別の文書にまとめた。[事前調査](research.md)・[認証仕様](auth.md)・[検証結果](verification.md)・[Orca作業記録](orca.md)

## 保存契約

Rustの共有ストアは `SharedStore = Arc<dyn Store>` を提供する。`get` で1件を取得し、`scan` で接頭辞が一致するレコードをUTF-8バイト順で取得する。件数を制限する場合は `scan_limited`、上限キーより前のレコードを逆順で取得する場合は `scan_before` を使う。`commit` は `Batch` の比較条件 `checks` と変更 `writes` を一つのトランザクションで処理する。比較の `None` はキーの不存在、変更の `None` は削除を表す。比較不一致、または `commit_before` で指定した期限への到達では、変更を破棄して `false` を返す。PostgreSQLはバイナリ照合順序の主キーとトランザクション内の書き込み直列化、fjallは単一ライターのトランザクションで同じ契約を満たす。[ストア契約と共通試験](../../crates/store/src/lib.rs)

設定 `[storage]` の driver は `postgresql` または `fjall`。各DBは独立した領域であり、起動時に選択する。postgresql は url_env（既定 SOUSARC_DATABASE_URL）、fjall は path を使う。専用DBにアプリ用テーブルを初期化し、データ形式の版を検査する。fjall は権威プロセスが排他オープンする。

## 文書APIと表示

以下の API パスは直下配備の例です。[指定パスでの公開](public-url.md)では、ブラウザーからの要求に配置パスを付けます。たとえば `/apps/arc/` で開いた画面は `/apps/arc/api/v1/workshops` に接続します。権威サーバーへの中継時に Content が `/apps/arc` を取り除きます。

認可済みの次のGETは application/msgpack の文字列キーmap、またはその配列を返す。JSON表現の全UUIDは文字列。Rustの型は sousarc-model に置く。

| API | 応答 |
| --- | --- |
| /api/v1/workshops | Workshop の配列。自分の一覧 |
| /api/v1/workshops/{key}/tree | Tree。Book、親子Page、可視のTagを文書順に返す |
| /api/v1/documents/{key} | Book、Page、本文を持つTagのSSDF。本文のない対象は204 |
| /api/v1/documents/{key}/collection | Bookでは直下Pageに続けてBook Local Tagを返す。Pageでは直下Page、Tagでは付与先のBook・Pageを返す。各項目は種別・ID・タイトル・所属階層・一言要約・付与タグを持つ。`include=overview` で概要、`include=overview,snippet` で本文冒頭の抜粋も取得できる。PageとBook Local Tagはそれぞれ本棚順で並び、順序版は `order_revision` と `tag_order_revision` に入る。 |
| /api/v1/document-header?key=UUID または ?path=階層ID | 文書情報、パンくず、タグ、一言要約、概要、現在の利用者が実行できる作成・更新操作 |
| /api/v1/documents/{key}/edit | 編集可能な文書のメタデータ、全キーを保持した本文、現在の版 |
| /api/v1/tags/{key}/documents | このTagが付いた閲覧可能な Entry の配列 |
| /api/v1/search?q=語&workshop=UUID | Hit の配列。workshop省略時は閲覧可能なWorkShopを横断 |

Workshop は key, id, title。Entry は key, kind（book/page/tag）, id（任意）, title, parent（Book/親Page、Book Local TagならBookのkey）, workshop（Global Tag以外の所属key）, scope（Tagのみ global/workshop/book）。任意項目はnullを許す。Tree は workshop と entries。ツリー取得時に `?order_versions=true` を指定すると、手動順のあるグループの親・種類・版を `order_versions` 配列に含める。Hit は entry, field（title/id/summary/overview/heading/body）, anchor（任意）, snippet。画面でTagを開くと関連文書に移動し、本文一致から該当セクションへスクロールする。[詳細検索の要求と応答](search.md#http-api)

兄弟の並べ替えには `POST /api/v1/workshops/{key}/tree/reorder` を使う。移動元の `source_key`、基準行の `anchor_key`、挿入位置の `placement`（`before` または `after`）、そのグループを表示した時の `base_revision`（初回は文字列 `"0"`）を名前付きMessagePackで送る。成功は204。版が古ければ409を返し、画面は最新の順序を読み直す。表示順は権威DBのカタログに保存し、文書内の編集版と独立して扱う。検索結果とTagの関連文書にも同じツリー順を適用する。

Pageは同じWorkShop内でBookをまたいで移動できる。移動先のPage行は上端・下端それぞれ25%を前後への挿入、中央50%を子への移動に使う。BookとLocal Tagは同じ親・同じ種類の行の上半分か下半分に落として並べ替える。ノブにフォーカスして Alt＋↑／↓ を押すと、同じ階層で一つずつ移動できる。Global Tagのノブは無効。Local Tagは引き続き所有元のBookまたはWorkShopの末尾に並ぶ。

PageをBook Local Tagの行に落とすと、そのBook直下の最後のPageになる。BookをWorkShop Local Tagの行に落とすと、WorkShop内の最後のBookになる。Book Local Tagを同じBookかその配下のPageに落とすと、Book Local Tagの先頭に移る。WorkShop Local Tagを同じWorkShop内のBookかPageに落とすと、WorkShop Local Tagの先頭に移る。境目が画面内にある間は、最初のLocal Tagの上に挿入位置を表示する。

Pageの親の変更と末尾への移動には `POST /api/v1/workshops/{key}/tree/move-page` を使う。名前付きMessagePackに `source_key`、`source_parent_key`、`destination_parent_key`、`source_revision`、`destination_revision` を含める。前後への挿入では `placement` に `before` または `after`、`anchor_key` に基準PageのUUIDを指定する。末尾への移動は `placement: "last"` と `anchor_key: null`。成功時は200を返す。別のBookに移ったPageでは元のBook Local Tagの付与を一時停止し、応答の `suspended_tags` に対象PageとTagのUUIDを返す。元のBookに戻すと再び有効になる。

同じWorkShop内で複数の枝を移動する場合は `POST /api/v1/workshops/{key}/tree/move-entries` を使う。名前付きMessagePackの `entries` に重複や祖先・子孫の重なりを除いた移動根を2件以上指定する。各要素は `source_key`、`source_parent_key`、`source_revision` を持つ。移動先は `destination_parent_key`、`destination_revision`、`placement`、`anchor_key` で指定する。BookとWorkShop Local Tagの親、およびPageを末尾に移す場合のアンカーは `null` を明記する。Pageは別の親やBookから集められる。BookとLocal Tagは同じ種類かつ同じ所有元の兄弟内で並べ替える。各グループの版には `?order_versions=true` 付きの取得結果を使い、未記録のグループは `"0"` を指定する。

権威側は全ての根をツリー順に並べ、親参照と兄弟順を一度に保存する。一括移動は同じ順序になる場合も200で `MovePageReceipt` を返す。親や兄弟グループの版が古ければ本文なしの409、ID衝突があれば `MovePageConflict` を伴う409を返す。一括移動で衝突したIDは重複を除いて昇順に並べる。要求・応答の詳細は[一括移動の共有契約](tree-selection.md#共有-wire-契約)を参照。

移動先のBook内でIDが重複する場合は、子孫を含む移動全体を取り消し、409の `conflicts` に重複したIDを返す。移動や再取得に失敗したときは、JavaScript コンソールに `tree.move.denied` などの固定コードが残る。IDの重複とBook Local Tagの一時停止は、ブラウザの `sousarc-tree-move-notice` イベントでも通知する。

SSDFは `schema_version` と `doc-root` を持つ。v9〜v15 を読み取り、新規作成と本文保存は [v10](function-cells.md#保存復元) を基本とする。[輸出・参照](document-references.md)には v11 以上、[式言語2](table-functions.md)には v12 以上、[部分参照](reference-v13.md)には v13 以上、[本文関数と式言語3](body-functions.md)には v14 以上、[外部入力・正規表現と行名検索](../research/v02-to-v03/v15.md)には v15 を使い、保存済みの本文版を下げない。旧v1〜v8は[起動前に変換](run.md#ssdf-v9-への移行)する。表では[属性・設定と行列データ](table-v9.md)を分ける。文書の[明示リンク](external-api.md#周辺関係の取得)は引き続き `metadata.links` に保存する。

セクションの `anchor` と表の `header.metadata.key` をリンク先にする。ノードに割り当てた64bitキーはBase64URL文字列で渡し、ブラウザの数値変換を避ける。本文保存は名前付きMessagePackをZstd圧縮し、転送は展開したMessagePack。設定の展開後上限は既定128MiBで、投入・取得・保存・再索引で共用する。WASMが共有型で受信値をデコードし、型付きノードをReactが描画する。画面切替・ログアウト後は古い応答を破棄する。[作成・更新API](editor.md#共通契約)

[保守用ファイルを使う管理 CLI](run.md#所有者にサンプルを投入する) `sousarc-authority-server seed-sprites --owner-file --sousarc-root-dir=DIR` は登録済み利用者を解決してサンプル一式を原子的に投入する。fjall の投入時は権威を停止してからCLIを開く。元のBook・Pageキーと順序を保存し、同一所有者の再実行では二重生成しない。他の所有者とのキー衝突では一式を変更せずにエラーを返す。モックのタグはBook配下のタグ定義として保存する。タグの所属と付与先を個別に記録し、サンプルではBook自身にこのタグを1件付与する。Tagsから関連するBookに移動できる。

索引は所有者・WorkShop・正規化文字列をキーに、文書と該当セクションを指す。NFKC・小文字化・前後空白除去を両DBで共通化する。インライン装飾の切れ目を連結し、名前・文字列ID・見出し・段落・リスト項目・表セル・表のID・表示名・説明ごとに前方一致を判定する。同じ文書・セクションの重複をまとめ、安定順で返す。原文と索引を同じ投入で確定させ、既存SSDFからの索引再構築を用意する。

## 文書ツリーのコンテキストメニュー

文書行・ツリーの余白・文書ビューで右クリックするか、フォーカスして Shift+F10 を押す。子メニューは右矢印で開き、左矢印で親に戻る。「新しいタブに複製」は同じ文書の読み位置を引き継ぐ。文書そのものを複製する場合はツリーでコピーして、作成先で貼り付ける。

ツリーの余白で作るTagはWorkShop Local、Book・Page上では所属BookのLocal Tagになる。切取りは同じ画面で別のWorkShopに切り替えても有効で、貼付けの確定時に移動する。削除した文書はWorkShopの余白から「削除済み文書」を開いて復元する。個別に削除した子は、親を復元した後に元の場所へ戻せる。

権威サーバーの `POST /api/v1/library/command` は、名前付きMessagePackの `LibraryCommand` を受けて `LibraryResult` を返す。貼付け先はクリックした行のUUID、余白なら明示的なnull。貼付け可否・削除件数・削除済み一覧を取得した応答の `revision` を実行要求に添える。変更時は `request_id` で同じ要求の再送を識別し、状態の競合は409で返す。[共有型](../../crates/model/src/library.rs)

## 受入試験をたどる

両DBで保存契約とSSDFの往復を確認し、同じ公開HTTPS入口を通して認証、文書取得・編集、検索を試験する。サンプルでは「交換札」と「受け取る」から「スプライトの通貨」の同じ節を参照できる。[試験環境の準備とコマンド](run.md#試験)・[検証記録](verification.md)

外部クライアントから文書の取得・書き込みを確認したり、MCPでBook内をたどったりする手順は、[公開HTTPSの検証](verify-external-api.md)と[文書索引と閲覧セッション](browsing.md)を参照。
