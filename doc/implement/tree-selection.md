# 左ナビの選択と一括移動

対象は実装版 `web/src/reader`。基点は `ddb9ceec5676396c7fe2571e87da621f1c75e140`。左ナビの選択は「次の移動やリンクコピーの対象」、Reader の `current` は「いま表示している文書」を表す。保存の単位は、同じ WorkShop の一つの移動先に挿入する枝の集合とする。

## 行を選ぶ、開く

`Navigation` に文書ツリー用とタグ一覧用の **明示選択キー集合・範囲の基点キー** を一組ずつ持つ。初期値は空。表示切替では両組を保持し、WorkShop の切替で初期化する。同じ WorkShop の再取得では存在するキーを引き継ぎ、消えた行を除く。折りたたみで隠れた行は存在する。タグ一覧の順は `tree.entries.filter(entry => entry.kind === 'tag')` の表示順で、一覧には現行どおり移動ノブを設けない。

| 行本体への入力 | 明示選択と基点 | 文書を開く動作 |
| --- | --- | --- |
| 主ボタンの1クリック、1タップ、Space | その行だけを選び、基点をその行にする | なし |
| Ctrl＋クリック／Space（macOS は Meta） | そのキーの明示選択を反転。解除時も操作した行を次の基点にする | なし |
| Shift＋クリック／Space | 基点とその行の両端を含む可視行で集合を置換。逆方向も同じ。Shift を続けても基点は動かない | なし |
| 同じ行を修飾なしでダブルクリック／ダブルタップ | 最初のクリック／タップで通常選択を即時反映 | 2回目でその行の既存 `onOpen(entry)` を1回呼ぶ |
| Ctrl＋C（macOS は ⌘＋C） | [明示選択が1行だけならその文書の URL をコピー](document-links.md)。子孫の選択表示は数えない | なし |
| 行にフォーカスして Enter | 選択集合・基点を保持 | フォーカス行を1回開く |

可視行は文書ツリーの描画順（親を先にたどり、閉じた枝で打ち切る）。画面外にスクロールした行も含む。基点が未設定、消滅、または折りたたみで不可視なら、その回は対象行だけを選び、そこを基点にする。Ctrl/Meta＋Shift は Shift を優先する。どの行も選択・閲覧でき、移動の可否は移動開始時に判定する。

実効選択は明示選択した行とその配下の和集合。展開中は暗黙の子にも同じ選択表示を出す。折りたたみをまたいで明示集合を保持し、再展開時に表示を再計算する。Ctrl/Meta は明示集合だけを反転するので、暗黙の子をクリックすると明示に加わり、親の解除後も残る。例えば `A(B,C)` の A を選び、Ctrl で B を加えると3行とも選択表示、移動根は A 一つ。Ctrl で A を外すと B だけが残る。Book の枝には配下の Page と Book Local Tag が随伴する。

既存の入れ子のリストと独立したボタンを使う。行本体の `aria-pressed` と選択スタイルは実効選択、`aria-current="page"` は Reader が渡す表示文書、`:focus-visible` はキーボードフォーカスに対応させ、三つを同時に識別できるようにする。Tab 移動だけでは選択しない。開閉ボタンは `aria-expanded` と開閉だけを扱う。選択では `openEntry`、タブや検索の遷移、モバイルナビの閉鎖、本文取得、下書きの切替、URL 更新を起こさない。操作説明を行から参照できるようにし、移動結果は既存の `role="status"` を使う。

マウスは同じ行本体のネイティブ `dblclick`、タッチは同じキーへの連続した短い主ポインターのタップで開く（2回の終了間隔350 ms以内、終了位置間12 CSS px以内）。スクロール、ドラッグ、長押しメニュー、別行・別コントロール、表示切替、cancel で連続判定を破棄する。タッチ由来の互換 click／dblclick と、Enter／Space のボタン既定 click を二重処理しない。キーを押し続けても初回だけを扱い、行本体の選択・開くキーと、リンクをコピーできるときの Ctrl＋C（macOS は ⌘＋C）で既定動作を抑止する。折りたたみで選択行が隠れているとき、本文の文字を選択中のときや入力欄にフォーカスがあるときは通常のコピーを妨げない。右クリック、ContextMenu キー、Shift＋F10 は既存の `[data-entry-key]` の単行メニューへ渡す。検索結果、関連文書、本文リンクのクリックは従来どおり開く。行全体でポインターを捕捉せず、タッチのスクロールを保つ。

## 移動する根と位置

1. ツリーのノブを押した時点で対象を固定する。ノブの行が実効選択に入れば明示集合全体、入らなければその行一つ。ノブ操作自体は選択を書き換えない。
2. 明示集合内に祖先がある行を取り除いたものが**移動根**。全ツリーを展開した親先行順で根を並べる。クライアントは `groupEntries` の兄弟順、サーバーは保存時の `catalog.retained().rank(key)` を使う。折りたたみ、選択順、ノブを押した行で挿入順は変わらない。各根の子は元の親を保って枝ごと動く。
3. 根がすべて Page なら同一 WorkShop 内の別親・別 Book からも集められる。Book は同一 WorkShop 直下の Book 同士、Local Tag は同一 WorkShop・同じ所有元（WorkShop 直下または同じ Book）内の Tag 同士だけ。独立した根の種類の混在、Global Tag、所有元違い、到達不能な行、根自身またはその子孫を指すドロップは全件拒否する。適合する部分だけ送信する処理は設けない。
4. ヒットテストには見出し行の矩形を使う。以下の変換で移動先の兄弟グループと位置を決める。アンカーは移動根を除いた後もそこに残る行である。

| 根 → ポインターの行 | 保存位置 |
| --- | --- |
| Page → Page | 上25%はその前、中央50%はその Page の直下末尾、下25%はその後 |
| Page → Book、または Book Local Tag | その Book 直下の Page 末尾。WorkShop Local Tag は不可 |
| Book → Book、同じ所有元の Local Tag → Local Tag | 行の上半分は前、下半分は後 |
| Book → WorkShop Local Tag | Book の末尾。残る最後の可視 Book の後 |
| Local Tag → Book／Page | 自分の Tag グループの先頭。残る最初の可視 Tag の前。Book Local は所属 Book 内の行、WorkShop Local は同じ WorkShop の文書行で受ける |

Tag 境界の印は従来どおり先頭 Tag がペイン内ならその上辺、画面外ならヒット行の境界表示を使う。境界を示す行と送信するアンカーは別に決める。Tag／Book のグループ全体を選んだ境界ドロップなど、残るアンカーがなく表示順も同じなら送信しない。

**位置計算**は元の各グループから全移動根を除き、移動先の残列でアンカーの前／後または末尾を求め、全根を一つの連続列として一度だけ挿入する。移動先が元グループの一つでも同じ計算になる。根以外の兄弟の相対順は保つ。保存時は retain 中の非表示行を含む兄弟列を使う。`last` はその列の末尾、前後は指定アンカーに隣接する位置である。UI は親も可視順も同じ移動を送信しない。

| 操作 | 移動後 |
| --- | --- |
| `A B C D E` の B〜C を Shift 選択し E の前へ | `A D B C E` |
| 同じ列で Ctrl により C、A の順に選び E の前へ | `B D A C E` |
| `P(A(B,C),D)` で A と B を明示選択し Q の中央へ | `P(D)`、Q の子の末尾に `A(B,C)` が一度だけ入る |
| Book が X、Y の順で `X(P(a),b)`、`Y(Q(c),d)`。Q、P を選び d の前へ | `X(b)`、`Y(P(a),Q(c),d)` |
| `A B C D E` の B・D で Alt＋↑／↓（各々初期状態から） | 上は `B D A C E`、下は `A C E B D` |

Alt＋↑／↓ はフォーカス中のノブで同じ根集合を作り、**全根が同じ兄弟グループ**のときだけ扱う。上は最初の選択根の直前の可視兄弟の前、下は最後の選択根の直後の可視兄弟の後。外側に兄弟がなければ移動なし。不連続選択の隙間を個々に詰める操作はしない。

ノブは既存の主ポインター capture、6 CSS px の開始距離、端の自動スクロール、Escape／blur／pointercancel／lostpointercapture の中止を使う。ノブのクリック、開閉、ドラッグ終了が行の選択やダブルタップ判定に流れないようにする。ツリー再取得・開閉・表示／対象の変更中に古いジェスチャーを新しい行へ読み替えない。preview と release は同じ検証・位置計算を使い、対象外ではマーカーも POST も出さない。送信中は二重送信を防ぐ。

## 共有 wire 契約

正規化後の根が1件なら既存の `POST …/tree/reorder`（同じ兄弟の前後、204）または `POST …/tree/move-page`（Page の別親の前後または子末尾、200）を今の規則で選ぶ。2件以上なら **`POST /api/v1/workshops/{key}/tree/move-entries` を1回**送る。[指定パスで公開](public-url.md)するときは、これらの要求先に配置パスを付ける。ブラウザーは同一オリジンの認証、`X-SousARC-CSRF: 1`、Accept と Content-Type の `application/msgpack` を既存の書込と共有する。

Rust の `sousarc_model` と TS の型名・フィールド名を次で共通にする。UUID は文字列、版は不透明な文字列、列挙は小文字の文字列、nullable は値が nil でもフィールド必須。Rust 側のキーと版は `String`、nullable なキーは `Option<String>`、根の配列は `Vec<MoveEntrySource>`、配置は既存の `PagePlacement` とする。

```ts
interface MoveEntrySource {
  source_key: string
  source_parent_key: string | null
  source_revision: string
}

interface MoveEntries {
  entries: MoveEntrySource[]
  destination_parent_key: string | null
  destination_revision: string
  placement: 'before' | 'after' | 'last'
  anchor_key: string | null
}
```

- `entries` は一意な移動根だけ。各要素は操作開始時の直接の親とその種類の兄弟グループの版を持つ。同じ親の複数根も同じ版を明記する。Book／WorkShop Local Tag の親は nil。移動先グループは URL の WorkShop、`destination_parent_key`、根の実際の種類で一意に決まる。スコープ・種類・順位・Book ID・閉じた子のキーは要求に不要。
- 前後では `anchor_key` に移動先の直接の同種兄弟を指定する。`last` は Page のみで、アンカーは nil、移動先親は Book または Page。Book／Local Tag の境界は上表の前後に変換する。版は `GET …/tree?order_versions=true` の `(parent,kind)` で引く。空の Page グループもレコードがあればその版を使い、該当項目なしだけ `"0"`。同一グループの移動元・移動先は同じ版を使う。
- 本文は名前付き MessagePack map。配列名を既存の `entries` にすることで `decode_named` がその各要素を map として検査できる。両 DTO とも未知・欠落・重複フィールド、位置配列、数値 enum、余分な末尾データを拒む。必須 nullable は既存 `MovePage.anchor_key` と同じ明示デシリアライズ、placement は `enum_name`。新ルートの本文上限は、配信・権威ともに既存の文書編集と同じ上限を適用する。上限を超える要求は413を返す。
- TS の `TreeMove` に `MoveEntries` を加え、`readerRoutes.moveEntries` と WASM 書込種別 `moveEntries` → `encode_request::<MoveEntries>` を足す。`moveTreeEntry` は最初に `'entries' in input` を判定する。残りの単件判定には既存の `destination_parent_key` を使う。WASM の入出力バイトとサーバーの同じモデルを突き合わせる。

| 複数ルートの応答 | 意味と reader の扱い |
| --- | --- |
| 200、名前付き `MovePageReceipt` | 全種・有効な同順操作で共通。例 `{"suspended_tags":[]}`。各要素は `{page_key,tag_key}`、既存 `movePageReceipt` で復号 |
| 409、名前付き `MovePageConflict` | ID 衝突。例 `{"conflicts":[{"id":"intro"}]}`。既存 `movePageConflict` で復号。全衝突 ID を重複なしの文字列昇順で返す |
| 409、空本文 | 移動元の直接の親または要求したグループの版が現行値と違う。ID 衝突通知と区別 |
| 400 | wire 形式、根が2件未満、重複キー、祖先・子を重ねた非正規の根列、種類・所有元・親種別・アンカー・循環などの不適合 |
| 401／403／404 | 未認証／Global Tag の変更・既存の書込ガード違反／不正 UUID、未知・他所有者・別 WorkShop・不可視の指定キー |
| 413／415 | 本文上限超過／Content-Type 不正。ストア障害は既存の 5xx |

## 権威側の検証と保存

1. 既存の書込経路で `Owner` を取得し、`Namespace::Owner(owner).revision()` の生値を読む。続けて `Catalog::load`。WorkShop と全指定キー（根・非 nil 親・アンカー）を本人の可視カタログと `editable` で照合する。到達不能、削除マークや祖先のマークで非表示の行は直接指定不可。UUID として重複を検出し、実際の親・種類・scope から `Group::of`／`Group::pages` を決める。権限・所属を確認してから親・版を比較する。
2. 全ての元・先を `catalog.retained().siblings(group)` と比較し、一つでも要求版が違えば空の409。元は当該根を含み、先の未記録グループの版は `"0"`。親子経路が WorkShop の Book に達すること（Page）、アンカーの種類・直接の所属、根同士が独立であることを検証する。各根の `catalog.subtree(root,true)` の和集合に移動先親またはアンカーがあれば400。Book／Local Tag は元・先同一グループを必須とする。
3. Book を越える Page があれば、**新しくその Book に入る枝だけ**を ID 照合に投入する。初期集合は `catalog.book_ids(destination_book)`。これは retain 中を含む移動先 Book 自身・配下 Page・Book Local Tag の ID を含む。元から先の Book 内にある枝は初期集合に一度だけ含まれる。外から来る全枝の retain 中を含む全 Page の非 nil ID を同じ集合に順次追加し、追加できなかった ID を集める。移動枝同士・枝内の衝突も拾い、衝突があれば親も順番も一切書かない。
4. 越境する根を元 Book ごとにまとめ、既存 `suspended_tags` と同じ規則で、可視な旧 Book Local Tag と、その枝の可視 Page の割当の組を収集する。結果は `(page_key,tag_key)` ごとに一度。割当レコードは保存したまま適用範囲だけが変わり、戻せば再び有効になる。同じ Book 内の移動や他スコープの Tag はこの通知の対象外。
5. 権威側で根を全ツリー順に並べ、上記の除去・一括挿入を **retain 中の全兄弟列**で計算する。同じグループを元と先で二重に置換しない。親が変わる Page 根だけ `namespace.page_parent(root)` を書く。カタログは作業版を読んだ後にこの親上書きを適用する（`crates/documents/src/catalog.rs:341`）。移動根の編集版・本文、枝内の親、削除マークを保つ。順の変わる各グループに `OrderRecord::replace` を1回、最後の Page が抜けた元親にも空列と新版を保存する。
6. 以上を一つの `Batch` に載せ、最初に読んだ owner revision を `checks` に入れる。変更時だけ `advance` を1回、`store.commit` 成功で200。同順かつ同じ親なら親・順・版を一切書かず空の成功 receipt を返す。CAS 不一致なら書込はゼロ。カタログ・枝・ID・割当・版・順序を丸ごと読み直し、**同じ要求**を再検証する。無関係な保存や追加された兄弟は最新状態で取り込み、古い親・版は409、出現した ID 競合は詳細付き409。グループ版は全階層のスナップショット番号ではない。祖先の並べ替えだけが競合した場合も確定時の全ツリー順を使う。既存の親上書き、順序、revision のレコードで実装でき、DB マイグレーションは不要。

## Reader の確定処理

`applyTreeMove` を1回呼ぶ。停止した Tag／ID 競合は `sousarc-tree-move-notice` と console に集約して各1回、既存の `type`、`workshop`、`source_key`、詳細配列を使う。複数時の通知用 `source_key` は送信した全ツリー順の先頭根。フォーカス復帰先は別に、実際に操作したノブのキーを覚える。空409、404、通信・復号エラーは既存の診断へ、401 は既存のセッション失効処理へ渡す。

成功時も失敗時も `trees.refreshOrder(key)` で権威から再取得し、既存の `orderRefresh` でヘッダー・パンくず・タグ関連文書・検索結果を更新する。応答喪失はコミット済みの可能性があるため自動再 POST やロールバックをしない。再取得失敗は診断して pending を解き、最後に読めたツリーを保つ。再取得後は表示文書のキー、タブ、スクロール、エディタのインスタンス・編集中の値を保つ。表示中の文書の経路が実際に移動した場合だけ既存のヘッダー同期でアドレスを追従させる。成功時は必要な祖先を展開し、利用者が別の場所にフォーカスを移していなければ操作ノブへ復帰する。ナビ切替後の古い要求がフォーカスやステータスを奪わないようにする。

## 実装箇所と受入確認

下表のファイルと行は基点での参照先。後続担当は既存の単件テストを残し、左ナビから「開く」目的の既存 E2E 操作だけをダブルクリックまたは Enter に合わせる。

| 担当 | 既存の接続点 | 最低限の検証 |
| --- | --- | --- |
| wire／HTTP | `crates/model/src/lib.rs:167`、`crates/ssdf/src/msgpack.rs:6`、`crates/ssdf/src/wasm.rs:113`、`web/src/wasm.ts:25`、`web/src/reader/api.ts:73` | Rust と WASM で同一の名前付き要求・既存2応答を往復。nil と欠落、位置配列、余分なフィールド、数値 enum、末尾余剰、413／415。既存単件204／200、旧 Tree GET の形と `?order_versions=true` を確認 |
| 保存 | `crates/documents/src/mutations/page_move.rs:55`、同 `:140`、`mutations.rs:633`、`catalog.rs:422`、`catalog/order.rs:155`、同 `:229`、`api.rs:149`（後4ファイルは `crates/documents/src/` 配下） | 複数元親／Book、同一元先、空親の新版、同順、復元後の順を再読込して照合。枝間・移動先・削除マーク中の ID 衝突、越境元別の停止通知と戻した際の割当復活。別所有者・Global・混在・自己／子孫・不正アンカー・古い版で全件無変更。移動と逆向き移動／並べ替え／子作成／編集中保存を競合させ、部分書込・枝の脱落がないことを確認 |
| 選択・位置計算 | `web/src/reader/Navigation.tsx:27`、同 `:104`、`reorderRows.ts:46`、同 `:100`、`useTreeReorder.ts:123`（後2ファイルも同ディレクトリ） | 上の全例、折りたたみを挟む Shift、暗黙の子のノブ、非選択ノブ、祖先解除、閉じた子、種類混在、Tag 境界、Alt の両端を確認。全件拒否・同順時の POST は0回 |
| ブラウザー結合 | `web/src/reader/Reader.tsx:146`、同 `:399`、`treeMove.ts:20`、`ReadingPane.tsx:85`（後2ファイルも同ディレクトリ） | マウス／タッチで単選択と二重入力の open 回数、別行連打、Space／Enter／Ctrl・Meta、pressed／current／focus、一覧切替、右クリック／Shift＋F10、既存リンク。ドラッグ中の中断・更新、送信の重複防止、409・応答喪失・再取得失敗時のツリーと下書き、移動後のアドレスとフォーカスを確認 |

実行先は Rust の `cargo test -p sousarc-ssdf -p sousarc-documents`、`web/` の `npm test`、`npm run build` と `npm run test:e2e`。特に既存の `tests_move.rs`、`tests_order.rs`、`web/tests/reorderRows.test.ts`、`web/tests/e2e/tree-move.spec.ts` に単件との境界を固定する。並行担当の `web/tests/fixtures/tree-selection.json` は画面操作の受入例として使う。
