# SousARC v0.3 のWeb実装

## 実装状況（2026年12月3日）

Web版では、ログインした利用者が自分のWorkShopで文書を閲覧・検索し、ヘッダやツリーから子Pageを作成できる。作成を確定すると親の下に保存され、新しいタブで編集できる。[起動とサンプル投入](run.md)・[編集と保存の仕様](editor.md)

| 機能 | 使える操作 |
| --- | --- |
| アカウント | パスキーまたはML-DSA-87の暗号化鍵ファイルとPINで登録・ログインできる。「ユーザオプション」で表示名を変更し、認証器を追加できる。外部連携の一括失効とHTTP・MCPの検証も行える。[設定画面の操作](account-options.md)認証器を紛失した場合は復旧手続きで交換できる。 |
| メール | TOMLの `[auth] email_delivery_enabled` は既定で `false`。メールなしで登録した利用者は未使用の復旧コード1個で復旧する。メール確認済みの利用者は、配送停止中もログインでき、新たに復旧を始めるには配送再開後にメールとコードの両方を使う。[認証と復旧](auth.md) |
| 文書 | 所有者のWorkShopに「スプライト設定」1冊と6ページを投入できる。ブラウザではページ階層をたどり、Tagから関連するBookを開ける。 |
| 文書ツリー | WorkShopツリーの各行に六点ノブを表示する。Pageを別のPageの中央に落とすと、その最後の子になる。上端・下端に落とすとそのPageの直前・直後に入り、Bookに落とすとBook直下の最後のPageになる。子孫も一緒に移動する。 |
| コンテキストメニュー | ツリーの余白から最初のWorkShopやBookを作成できる。文書行では子Page・Local Tagの作成、コピー・切取り・貼付け、削除・復元に進める。文書ビューとヘッダからは同じ文書を別ペインで閲覧・編集できる。 |
| 編集 | Book・Pageから子Pageを作成し、Book・Page・2種のLocal Tagのタイトル・一言要約・概要・本文を更新できる。本文は閲覧画面と同じ書式で編集し、コードブロックの言語を選べる。 |
| 閲覧タブ | 「＋」で空のタブを開き、それぞれのタブで文書や検索結果を読み比べられる。タブ名をドラッグして順番を変え、本文の四辺に落とすと左右・上下に分割できる。再読み込みすると配置と読み位置を復元する。左ナビは開閉でき、デスクトップでは幅も調整できる。[操作手順](run.md#文書をタブで読み比べる) |
| 検索 | 検索窓とMCPで文書と節を検索できる。開いている文書や指定した起点に近い候補を、親子・タグ・内部リンクの重みに応じて上位に出せる。[検索APIと辞書](search.md) |

保存先はPostgreSQLとfjallに対応する。ブラウザ試験では同じ公開HTTPS入口からそれぞれのDBを使う。パスキーの試験にはChromiumの仮想認証器、メールにはローカルSMTPを使用する。[検証結果](verification.md)

## Web版の構成

ブラウザ → コンテンツ提供サーバー → 権威サーバー → 権威DBの順にアクセスする。コンテンツ提供側は React/WASM の静的ファイルを配信し、同じオリジンの `/api/v1/` を固定の権威宛先へ中継する。サーバー間は専用CAを用いたrustlsのTLS 1.3相互認証とする。ブラウザ側にもHTTPSを提供する。権威側だけがDBを開き、セッションCookieから利用者を取得する。クライアントが送るユーザーIDや転送ヘッダーに閲覧権限を与えない。API応答は no-store とし、未認証は401、他人の対象と存在しない対象はいずれも404とする。

原典のTauri利用を見越し、型と文書変換はDOM・HTTP・DBから独立させる。設計の根拠、認証の通信契約、統合環境での試験結果は個別の文書にまとめた。[事前調査](research.md)・[認証仕様](auth.md)・[検証結果](verification.md)・[Orca作業記録](orca.md)

## 保存契約

Rust workspace 内で `sousarc-store` が `SharedStore = Arc<dyn Store>` を提供する。Store の非同期操作は `get(&str) -> Option<Vec<u8>>`、`scan(&str) -> Vec<(String, Vec<u8>)>`（文字列prefix、UTF-8バイト順）、`commit(Batch) -> bool`。全操作が anyhow::Result を返す。Batch は checks と writes をそれぞれ `Vec<(String, Option<Vec<u8>>)>` で持つ。checks の None は不存在を表し、writes の None は削除。全条件を単一トランザクションで確認してから全変更を永続化し、条件不一致なら false を返す。期限付きの認証処理は、書き込みロック取得後もサーバー時刻と絶対期限を照合する。SQLx はバイナリ照合順序の主キーとトランザクション内の書き込み直列化、fjall は単一writerトランザクションで同じ挙動にする。検索は索引キーの範囲走査で行う。

設定 `[storage]` の driver は `postgresql` または `fjall`。各DBは独立した領域であり、起動時に選択する。postgresql は url_env（既定 SOUSARC_DATABASE_URL）、fjall は path を使う。専用DBにアプリ用テーブルを初期化し、データ形式の版を検査する。fjall は権威プロセスが排他オープンする。

## 文書APIと表示

認可済みの次のGETは application/msgpack の文字列キーmap、またはその配列を返す。JSON表現の全UUIDは文字列。Rustの型は sousarc-model に置く。

| API | 応答 |
| --- | --- |
| /api/v1/workshops | Workshop の配列。自分の一覧 |
| /api/v1/workshops/{key}/tree | Tree。Book、親子Page、可視のTagを文書順に返す |
| /api/v1/documents/{key} | Book、Page、本文を持つTagのSSDF。本文のない対象は204 |
| /api/v1/document-header?key=UUID または ?path=階層ID | 文書情報、パンくず、タグ、一言要約、概要、現在の利用者が実行できる作成・更新操作 |
| /api/v1/documents/{key}/edit | 編集可能な文書のメタデータ、全キーを保持した本文、現在の版 |
| /api/v1/tags/{key}/documents | このTagが付いた閲覧可能な Entry の配列 |
| /api/v1/search?q=語&workshop=UUID | Hit の配列。workshop省略時は閲覧可能なWorkShopを横断 |

Workshop は key, id, title。Entry は key, kind（book/page/tag）, id（任意）, title, parent（Book/親Page、Book Local TagならBookのkey）, workshop（Global Tag以外の所属key）, scope（Tagのみ global/workshop/book）。任意項目はnullを許す。Tree は workshop と entries。ツリー取得時に `?order_versions=true` を指定すると、手動順のあるグループの親・種類・版を `order_versions` 配列に含める。Hit は entry, field（title/id/heading/body）, anchor（任意）, snippet。画面でTagを開くと関連文書に移動し、本文一致から該当セクションへスクロールする。

兄弟の並べ替えには `POST /api/v1/workshops/{key}/tree/reorder` を使う。移動元の `source_key`、基準行の `anchor_key`、挿入位置の `placement`（`before` または `after`）、そのグループを表示した時の `base_revision`（初回は文字列 `"0"`）を名前付きMessagePackで送る。成功は204。版が古ければ409を返し、画面は最新の順序を読み直す。表示順は権威DBのカタログに保存し、文書内の編集版と独立して扱う。検索結果とTagの関連文書にも同じツリー順を適用する。

Pageは同じWorkShop内でBookをまたいで移動できる。移動先のPage行は上端・下端それぞれ25%を前後への挿入、中央50%を子への移動に使う。BookとLocal Tagは同じ親・同じ種類の行の上半分か下半分に落として並べ替える。ノブにフォーカスして Alt＋↑／↓ を押すと、同じ階層で一つずつ移動できる。Global Tagのノブは無効。Local Tagは引き続き所有元のBookまたはWorkShopの末尾に並ぶ。

PageをBook Local Tagの行に落とすと、そのBook直下の最後のPageになる。BookをWorkShop Local Tagの行に落とすと、WorkShop内の最後のBookになる。Book Local Tagを同じBookかその配下のPageに落とすと、Book Local Tagの先頭に移る。WorkShop Local Tagを同じWorkShop内のBookかPageに落とすと、WorkShop Local Tagの先頭に移る。境目が画面内にある間は、最初のLocal Tagの上に挿入位置を表示する。

Pageの親の変更と末尾への移動には `POST /api/v1/workshops/{key}/tree/move-page` を使う。名前付きMessagePackに `source_key`、`source_parent_key`、`destination_parent_key`、`source_revision`、`destination_revision` を含める。前後への挿入では `placement` に `before` または `after`、`anchor_key` に基準PageのUUIDを指定する。末尾への移動は `placement: "last"` と `anchor_key: null`。成功時は200を返す。別のBookに移ったPageでは元のBook Local Tagの付与を一時停止し、応答の `suspended_tags` に対象PageとTagのUUIDを返す。元のBookに戻すと再び有効になる。

同じWorkShop内で複数の枝を移動する場合は `POST /api/v1/workshops/{key}/tree/move-entries` を使う。名前付きMessagePackの `entries` に重複や祖先・子孫の重なりを除いた移動根を2件以上指定する。各要素は `source_key`、`source_parent_key`、`source_revision` を持つ。移動先は `destination_parent_key`、`destination_revision`、`placement`、`anchor_key` で指定する。BookとWorkShop Local Tagの親、およびPageを末尾に移す場合のアンカーは `null` を明記する。Pageは別の親やBookから集められる。BookとLocal Tagは同じ種類かつ同じ所有元の兄弟内で並べ替える。各グループの版には `?order_versions=true` 付きの取得結果を使い、未記録のグループは `"0"` を指定する。

権威側は全ての根をツリー順に並べ、親参照と兄弟順を一度に保存する。一括移動は同じ順序になる場合も200で `MovePageReceipt` を返す。親や兄弟グループの版が古ければ本文なしの409、ID衝突があれば `MovePageConflict` を伴う409を返す。一括移動で衝突したIDは重複を除いて昇順に並べる。要求・応答の詳細は[一括移動の共有契約](tree-selection.md#共有-wire-契約)を参照。

移動先のBook内でIDが重複する場合は、子孫を含む移動全体を取り消し、409の `conflicts` に重複したIDを返す。画面で移動に失敗したときはJavaScriptコンソールで原因を確認できる。IDの重複とBook Local Tagの一時停止は、ブラウザの `sousarc-tree-move-notice` イベントでも通知する。

SSDFは schema_version と doc-root を持つ。v1の文書を読み書きできる。コードブロックと本文リンクはv2以降、斜体・小字・打ち消し線はv3以降で保存する。表を含む本文はv4以降で保存し、表に見出しの位置、結合セルに行数と列数を持たせる。[表の構造と互換性](editor.md#表の構造と互換性)を参照。v5では著者が登録した文書リンクを `metadata.links` に保存できる。[周辺関係の取得](external-api.md#周辺関係の取得)を参照。セクションと表に anchor を付ける。ノードに割り当てた64bitキーはBase64URL文字列で渡し、ブラウザの数値変換を避ける。本文保存は名前付きMessagePackをZstd圧縮し、転送は展開したMessagePack。設定の展開後上限は既定128MiBで、投入・取得・保存・再索引で共用する。WASMが共有型で受信値をデコードし、型付きノードをReactが描画する。画面切替・ログアウト後は古い応答を破棄する。[作成・更新API](editor.md#共通契約)

管理CLI `sousarc-authority seed-sprites --owner USER --config FILE` は登録済み利用者を解決してサンプル一式を原子的に投入する。fjall の投入時は権威を停止してからCLIを開く。元のBook・Pageキーと順序を保存し、同一所有者の再実行では二重生成しない。他の所有者とのキー衝突では一式を変更せずにエラーを返す。モックのタグはBook配下のタグ定義として保存する。タグの所属と付与先を個別に記録し、サンプルではBook自身にこのタグを1件付与する。Tagsから関連するBookに移動できる。

索引は所有者・WorkShop・正規化文字列をキーに、文書と該当セクションを指す。NFKC・小文字化・前後空白除去を両DBで共通化する。インライン装飾の切れ目を連結し、名前・文字列ID・見出し・段落・リスト項目・表セルごとに前方一致を判定する。同じ文書・セクションの重複をまとめ、安定順で返す。原文と索引を同じ投入で確定させ、既存SSDFからの索引再構築を用意する。

## 文書ツリーのコンテキストメニュー

文書行・ツリーの余白・文書ビューで右クリックするか、フォーカスして Shift+F10 を押す。子メニューは右矢印で開き、左矢印で親に戻る。「新しいタブに複製」は同じ文書の読み位置を引き継ぐ。文書そのものを複製する場合はツリーでコピーして、作成先で貼り付ける。

ツリーの余白で作るTagはWorkShop Local、Book・Page上では所属BookのLocal Tagになる。切取りは同じ画面で別のWorkShopに切り替えても有効で、貼付けの確定時に移動する。削除した文書はWorkShopの余白から「削除済み文書」を開いて復元する。個別に削除した子は、親を復元した後に元の場所へ戻せる。

権威サーバーの `POST /api/v1/library/command` は、名前付きMessagePackの `LibraryCommand` を受けて `LibraryResult` を返す。貼付け先はクリックした行のUUID、余白なら明示的なnull。貼付け可否・削除件数・削除済み一覧を取得した応答の `revision` を実行要求に添える。変更時は `request_id` で同じ要求の再送を識別し、状態の競合は409で返す。[共有型](../../crates/model/src/library.rs)

## 実装と受入順

1. 親が workspace、保存契約、共有DTOを固定する。
2. PostgreSQL、fjall、SSDF/WASMを専用Worktreeで実装し、契約試験と7本文の往復で照合する。
3. 認証、文書取得・検索、Reactを接続し、両DBで同じ公開HTTPS入口から検証する。
4. Passkey・ML-DSAの登録と再ログイン、認証器追加、メール復旧、無権限アクセス、再起動後の閲覧、索引の一致を試す。「交換札」と「受け取る」は「スプライトの通貨」の同じ節を指す。誤PIN・期限切れ・同時消費・証明書不一致・古い画面応答も検証する。親が統合した版でGraphifyを再生成する。

MCPでBookを開き、見出しや子Pageをたどるには[文書索引と閲覧セッション](browsing.md)を参照。外部クライアント用の文書取得・検索・書き込みと認可は[外部APIの契約](external-api.md)と[OpenAPI定義](external-api.openapi.json)を参照。
