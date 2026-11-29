# SousARC v0.3 GUI モック

React・TypeScript・Vite による文書ツリー、本文ビューア、保存しない編集画面のモックです。Node.js 24 と npm で動作を確認しています。

本体実装へ進むときは、[フロントエンド実装資料](../../../../doc/README.md)から、[モックの操作と保守](../../../../doc/mockup-guide.md)と[本体への実装指針](../../../../doc/frontend-implementation.md)を確認してください。

## 起動する

モックを起動するには、このREADMEのあるディレクトリで次のコマンドを実行します。

```sh
npm ci
npm run dev
```

初期表示は Tab0 の「スプライト設定」です。左の本・ページ名を選ぶと、紐付いた本文 JSON を取得してアクティブなタブに表示します。文書ツリーの各行にある左端の開閉ボタンは、その行の子要素だけを開閉します。

フッタ左端の🧭を押すと左ナビ全体、右端の🗨を押すとチャットを開閉できます。閉じた領域の幅は本文へ渡し、同じボタンを押すと元の幅で再表示します。フッタは本文をスクロールしても画面下端に残ります。開閉してもナビの入力・タブ・ツリーの状態や本文の選択・仮編集は保持します。ブラウザーを再読み込みすると、左右とも表示へ戻ります。

ペインの幅を変えるには、ナビと本文、または本文とチャットの間にある2本の境界線を左ボタンでドラッグします。線の間には`0.125rem`の隙間があり、線と隙間の全体が操作領域です。境界をダブルクリックすると、その両側のペインを初期サイズへ戻します。左右のサイドペインの初期幅は`16rem`です。幅を変えてからペインを閉じても、開き直すと変更後の幅へ戻ります。画面を狭めると各ペインを縮め、広げると指定した幅へ戻します。ブラウザーを再読み込みすると、左右の幅は初期値の`16rem`へ戻ります。

境界へTabキーでフォーカスすると、左右矢印で8pxずつ、Shiftを押しながらなら32pxずつ動かせます。Homeは境界の手前のペインを最小にし、Endは隣のペインを最小にします。ドラッグとキー操作のどちらも、本文やサイドペインの表示領域を残して停止します。

再読込ボタンはツリーと本文を更新します。各タブの選択とツリーの開閉状態を維持し、選択先が削除されたタブだけ先頭の本を開きます。取得失敗時には参照元と理由を表示し、本文だけを再試行できます。

検索、表示条件、タグナビゲーション、チャットは外観のモックです。スプライトの文章は表示確認用の仮設定です。

ヘッダーのSearch・Settingは、ホバーまたはフォーカスでデザイン表示の案内を確認できます。検索欄でEnterを押したり、Search・Settingを押したりしても、URL・文書選択・仮編集は変わりません。Resetは検索語だけを消去します。

## 通知を確認する

ヘッダーのℹ️にマウスを重ねると、通知一覧を表示できます。ℹ️と一覧の両方からマウスを離すと閉じます。ℹ️をクリックすると表示を固定し、マウスを離したり同じボタンを再クリックしたりしても閉じません。固定した一覧を閉じるには、一覧とℹ️の外側をクリックします。タッチ操作でも同じように開閉できます。キーボードではℹ️へフォーカスしてEnterまたはSpaceで固定表示し、Tabで通知リンクへ移動できます。

通知は8件のサンプルで、実装資料とその各節を別タブで開きます。一覧の高さは、6通知分と「画面からページヘッダーを除いた高さの80%」の小さい方までです。残りの通知は一覧内でスクロールして確認します。

通知リンクを開くと、その通知だけが既読になります。一覧を表示するだけでは既読になりません。ℹ️の数値は未読件数で、0件ではバッジを隠します。既読通知も一覧に残り、一覧を閉じて開き直しても既読状態を保持します。ブラウザーを再読み込みすると、8件すべてが未読に戻ります。

通知サンプルは`src/app/notifications/mockNotifications.ts`で定義します。ほかのウィジェットにもホバー／クリックの表示制御を追加する場合は、`src/app/ui/useHoverClickPopover.ts`を使い、`boundaryRef`と`boundaryProps`を起動ボタンと一覧の両方を含む要素へ、`pin`をボタンの`onClick`へ渡します。`isOpen`が表示の有無、`mode`が`closed`・`hover`・`pinned`の状態を表します。

## 実装資料を読む

実装前の検討項目を確認するには、ヘッダーのℹ️から通知一覧を開き、「v3実装資料（別タブ）」を選びます。元の画面を再読み込みせずに資料を読めるため、モックの仮編集を保持できます。資料の専用URLは`/implementation-review/`です。開発サーバーとビルド後のpreviewのどちらでも、直接アクセス・再読み込みができます。

資料画面の冒頭で、現行のSousARC原典で明らかになった点と照合日を確認できます。機能・分類・検索語で絞り込み、各項目の根拠、修正方針、AI調査案を一緒に読めます。統合した項目の旧固定リンクからは、引継ぎ先の項目または原典の説明に移動します。

個別の調査本文はリポジトリルートの`doc/review/`にある3つのJSONで更新します。`src/review/data.ts`がビルド時に読み込み、件数と検索結果もこのデータから求めます。SousARCの原文は各項目にあるページIDと見出しから照合できます。Pageの書き込み仕様やTagなどへの適用調査では、「根拠」から該当見出しを確認し、実装指針のMarkdownをダウンロードできます。[調査資料の更新方法](../../../../doc/README.md#資料を更新する)

`implementation-review/index.html`と`index.html`は独立した入口です。資料画面は`src/style/ImplementationReview.css`を読み込みます。開発サーバーでworkspace外側の実装資料を参照できる範囲は`doc/review/`と`doc/frontend-implementation.md`です。ビルド時は調査JSONをJavaScriptへ組み込み、ダウンロード用の実装指針とモックの本文JSONを個別ファイルとして出力します。[複数HTML入口の説明](https://github.com/vitejs/vite/blob/v8.3.5/docs/guide/build.md#multi-page-app)・[ファイル参照の許可設定](https://github.com/vitejs/vite/blob/v8.3.5/docs/config/server-options.md#serverfsallow)

資料画面のデータ検証は`npm test`に含まれます。ブラウザーで新しいタブ・元の仮編集保持・検索・絞り込み・固定リンク・390px幅・CSS分離を確認するには、次を実行します。previewの検証前には、現在のソースをビルドしてください。

```sh
SOUSARC_TEST_PORT=5182 npm run test:browser -- implementation-review.spec.ts
npm run build
SOUSARC_TEST_PORT=5182 npm run test:browser -- --config tests/browser/implementation-review.preview.config.ts
```

両テストは指定ポートに専用サーバーを起動し、既存サーバーを再利用しません。スクリーンショットはGit管理外の`test-results/`へ保存します。

## タブと仮編集を使う

本文を比較・仮編集するには、表示モードに応じて次のタブを選びます。

- **Tab0 ビューア**：原本の本文を表示します。
- **Tab1 編集**：v2 の編集画面を参考にした、タイトル・文書情報・書式ツールバー・本文・操作欄を表示します。

2タブは独立した文書を保持します。Tab1 で別の文書を選んでも、Tab0 の文書は変わりません。メインタブは左のナビと同じ細い1段表示で、対象文書名はホバーまたはフォーカス時のツールチップで確認できます。左ツリーの選択表示はアクティブなタブに合わせます。左右矢印・Home・End キーでもタブを選べます。`＋` は固定2タブのデザインとして無効にしています。

Tab1 ではタイトルと本文を入力でき、「文書情報」を開くとタグ・概要も仮入力できます。文書IDは参照表示です。書式ツールと保存はデザイン表示のみです。貼り付け・ドロップはプレーンテキストとして挿入します。

仮編集は文書ごとにメモリー内へ残るため、タブや文書を往復して比較できます。ナビの再読込中や取得失敗時にも入力を保持します。「元に戻す」は現在の文書だけを最新の取得済み原本へ戻します。タグ・概要は空の仮入力へ戻ります。

同じUUIDのまま`body_path`を変更して再読込しても、編集画面は同じセッションを保持します。未編集なら新しい原本へ更新し、仮編集中なら入力を残して「元に戻す」で新しい取得済み原本へ戻せます。`body_path`を省略すると仮編集を非表示で保持し、パスを復元すると再表示します。

仮編集はビューア、文書ツリー、本文 JSON に反映しません。ファイルやブラウザーストレージにも保存せず、ブラウザーを再読み込みすると全仮編集を終了し、Tab0 の初期表示へ戻ります。

## 本文を追加・変更する

本文を表示するには、本文JSONを追加し、本・ページの`body_path`から参照します。

1. `src/assets/workshops/sousarc/documents/` に本文 JSON を置きます。
2. `books/sprite-ideas.json` の対象の本・ページに `body_path` を設定します。パスは本の JSON からではなく、workshop ディレクトリからの相対パスです。
3. モックの再読込ボタンを押し、対象の文書を開きます。文書ファイルを新規追加した場合、開発サーバーの更新を待ってから操作してください。

```json
{
  "page_title": "スプライトの生態",
  "page_id": "sprites-life",
  "page_uuid": "01a1cdde-1b0b-7b0c-a925-b85f03a58d77",
  "body_path": "documents/sprites-life.json",
  "child_pages": []
}
```

ID・UUIDとファイル名は独立しています。`body_path` を省略した既存のメタデータも読み込め、その文書を開くと「本文はまだ登録されていません」と表示します。タグは本文の切り替え対象に含めません。

`book_uuid`はワークショップ内の本同士、`page_uuid`は全ページ同士、`tag_id`は同じ本のタグ同士で一意にします。本とページで同じUUIDを使うこと、別の本で同じ`tag_id`を使うこと、複数文書で同じ`body_path`を参照することは可能です。UUIDの書式は制限せず、空でない文字列を受け付けます。読込時には閉じた階層も含めて生成キーを照合し、異なる種類のキーが文字列として衝突する場合も、両方の出典と位置を示して読込を中止します。

本番用には `npm run build` で再ビルドします。JSON は JavaScript に埋め込まず、`dist/assets/` にハッシュ付きの個別ファイルとして出力します。本番のファイル追加や編集もソース側で行い、再ビルドしてください。

## 文書の木構造

本文は `schema_version: 1` と `doc-root` を持ちます。ルートはレベル1の見出しを持つ `section` です。`section` が本文と子節を所有し、`children` の配列順が表示順になります。見出しのレベルは1〜6で指定します。

```json
{
  "schema_version": 1,
  "doc-root": {
    "type": "section",
    "heading": { "level": 1, "title": "スプライトの設定" },
    "children": [
      {
        "type": "paragraph",
        "children": [
          { "type": "text", "text": "森に暮らす" },
          { "type": "strong", "children": [{ "type": "text", "text": "スプライト" }] },
          { "type": "text", "text": "についての設定です。" }
        ]
      }
    ]
  }
}
```

### ブロック要素

| `type` | 内容 |
| --- | --- |
| `section` | `heading: { level, title }` と、ブロックの `children`。子節もここに入れます。 |
| `paragraph` | インライン要素の `children`。 |
| `quote` | ブロックの `children`。 |
| `list` | `ordered` で番号の有無を指定し、`children` に `list_item` を並べます。 |
| `list_item` | リスト項目のブロックを `children` に並べます。入れ子のリストも置けます。 |
| `table` | 任意の `caption` と、`table_row` の `children`。 |
| `table_row` | `table_cell` の `children`。 |
| `table_cell` | インライン要素の `children` と `header`。`header` を省略すると `false` になります。 |

表の先頭行がすべて見出しセルなら列見出しとして描画し、本文行の見出しセルは行見出しとして描画します。

### インライン要素

| `type` | 内容 |
| --- | --- |
| `text` | `text` に通常の文字列。 |
| `strong` | 強調するインライン要素の `children`。 |
| `emphasis` | 傍点を付けるインライン要素の `children`。 |
| `code` | `text` にコードとして表示する文字列。 |

文字列中の Markdown・HTML は解釈せず、そのまま文字として表示します。未知のノードや不正な構造は黙って省略せず、ファイル名と要素の位置を含むエラーにします。

`src/app/documents/types.ts` が形式に依存しない文書モデル、`document.ts` が構造検証、`json.ts` が現在の JSON 取得を担当します。`useDocumentSource` が取得・中断・再試行を管理し、`DocumentContent` が検証済みの木を JSX へ描画します。将来 MsgPack を採用するときは、そのデコード結果を `parseDocument` に渡せます。今回の形式はモック用で、v2 の内部 AST や将来の保存形式とのバイナリー互換性は定めていません。

編集画面は文書キーごとのコンポーネントをマウントしたまま非表示へ切り替えます。初期本文を非表示の `DocumentContent` から複製し、React が子要素を管理しない `contentEditable` の内部で入力します。入力のたびに DOM を再投入したり、HTML 文字列や原本 AST へ変換したりはしません。文書を再取得しても、仮編集中の内容は明示的に元へ戻すまで上書きしません。

## 実装の境界

文書の取得・選択・描画を変更するときは、次の担当箇所を確認します。以下のパスは`src/app/`からの相対パスです。

| 担当箇所 | 責務 |
| --- | --- |
| `documents/types.ts` | 本・ページ・タグのメタデータ、共通の`DocumentTarget`、本文の木構造。 |
| `documents/loadWorkshop.ts` | メタデータの取得・構造検証と、全階層の生成キー重複検出。 |
| `documents/targets.ts` | `documentKey`・`tagKey`による安定キー生成と、`createDocumentIndex`による文書配列・キー索引。表示用の行やタグは索引に含めません。 |
| `documents/useWorkshopSource.ts` | 取得・再読込・中断・古い応答の破棄。`documents`・`index`・`isLoading`・`error`・`bodyRevision`・`reload`を返し、本文のrevisionはメタデータ取得成功時だけ進めます。 |
| `App.tsx` | 各タブの文書選択、選択先削除時の先頭本への切替、サイドペインの表示。 |
| `doc-nav/tree.ts`・`DocTree.tsx` | 階層の開閉、表示行、件数、`rowSpan`と文書を開く操作。 |
| `documents/useDocumentSource.ts`・`document.ts`・`DocumentContent.tsx` | 本文の取得・再試行、構造検証、閲覧と編集で共有する描画。 |
| `editor/EditorWorkspace.tsx`・`DocumentEditor.tsx` | 文書キー別の編集セッション、仮入力、最新の取得済み原本へのリセット。 |

キーは本が`book:${book_uuid}`、ページが`page:${page_uuid}`、タグが`${book_uuid}:tag:${tag_id}`です。選択と編集セッションは本文パスやツリーの開閉状態から独立しています。ワークショップの取得に失敗しても直前の文書・索引・revisionを残します。

## CSS を整備する

見た目を変更するには、対象コンポーネントが読み込む通常のCSSを編集します。

| ファイル | 責務 |
| --- | --- |
| `src/style/index.css` | 共通の色変数、フォント、最小限のリセット。 |
| `src/style/App.css` | アプリのグリッド、ヘッダー、フッター、サイド領域の配置。 |
| `src/style/Controls.css` | `.ui-button`、入力欄、表示用タブ、小さな UI の開閉。 |
| `src/style/DocNav.css` | 文書ツリーの配色、階層、選択、開閉。 |
| `src/style/PageMain.css` | 固定2タブとパネル、ビューアのスクロール配置。 |
| `src/style/DocumentViewer.css` | 閲覧と編集で共有する本文の見出し、段落、装飾、リスト、引用、表。 |
| `src/style/DocumentEditor.css` | 編集フォーム、文書情報、書式ツールバー、入力領域、操作欄。 |
| `src/style/Tooltip.css` | 共通ツールチップの配色、丸角、矢印、影、表示アニメーション。 |
| `src/style/SplitLayout.css` | 分割方向、サイズ制約、ペインの境界線。 |

本文の規則は `.doc-content` 内に限定し、UI の表やボタンへ波及させません。本文の色・余白・読み幅は `.document-theme` の `--doc-*` 変数で調整できます。表の幅が足りない場合は表の領域内だけで横スクロールします。編集画面は本文だけをスクロールし、ツールバーは幅に応じてグループごとに折り返します。

新しい本文要素を追加するときは、型・構造検証・React 描画・本文 CSS を揃えて更新します。深い入れ子や詳細度による上書きを増やさず、要素ごとの節に規則をまとめてください。

## 共通ツールチップを付ける

操作に説明を付けるには、説明文を`data-tooltip`に指定します。アプリに1つ配置した `TooltipLayer` が HTML 属性を読み取り、共通 CSS で表示します。各ボタンのイベントや ref を付け替える必要はありません。

```html
<button data-tooltip="スプライト設定" data-tooltip-side="bottom">
  Tab0 ビューア
</button>
```

| 属性 | 指定 |
| --- | --- |
| `data-tooltip` | 説明の文字列。HTML としては解釈しません。 |
| `data-tooltip-side` | `top`、`bottom`、`left`、`right`。既定は `bottom`。 |
| `data-tooltip-align` | `center` または `start`。既定は `center`。 |

同じ要素にネイティブの `title` を付けると案内が二重になるため、`data-tooltip` のみを使います。React コンポーネントが文書名を受け取る `title` プロパティとは別の指定です。

無効なボタンは1つずつ `.tooltip-trigger` で包み、その外側に説明を指定します。ボタンの `disabled` は保ち、ラッパーに `tabindex` は追加しません。

```html
<span class="tooltip-trigger"
      data-tooltip="このモックでは保存できません"
      data-tooltip-side="top">
  <button disabled>保存</button>
</span>
```

ホバーは300ms後、フォーカスは即時に表示します。ホバー領域からの離脱には100msの猶予を設け、吹き出しへポインターを移しても表示を保ちます。Esc で閉じ、元の操作要素へフォーカスを残します。同時に表示する吹き出しは1つです。

吹き出しは `document.body` に Portal 描画するため、タブやナビのスクロール領域に切られません。希望する側の空間が足りなければ反対側へ移動し、画面端に収まるよう補正します。スクロール・リサイズで位置を更新し、対象が画面やスクロール領域から見えなくなった場合は閉じます。`role="tooltip"` と `aria-describedby` は表示レイヤーが関連付け、既存の説明属性を保ちます。

見た目は `:root` の CSS 変数でまとめて変更できます。吹き出しは短いフェードで表示し、動きを減らす設定にも対応します。

```css
:root {
  --tooltip-bg: #1f2937;
  --tooltip-fg: #f9fafb;
  --tooltip-radius: 6px;
  --tooltip-padding: 0.4rem 0.65rem;
  --tooltip-max-width: 20rem;
  --tooltip-shadow: 0 6px 18px rgb(0 0 0 / 0.18);
}
```

`--tooltip-border`、`--tooltip-font-size`、`--tooltip-z-index` でも共通の枠・文字サイズ・重なり順を調整できます。

## 分割レイアウトを再利用する

画面内に左右分割や上下分割を組み込むには、[SplitLayout](src/app/ui/SplitLayout.tsx)へペインの配列を渡します。`direction="columns"`は左右に並べて境界を左右に動かし、`direction="rows"`は上下に並べて境界を上下に動かします。上下分割では上下矢印で操作します。ペインの`content`へ別の`SplitLayout`を渡すと、異なる向きの分割を入れ子にできます。

次は、上下2分割の組み込み例です。

```tsx
<SplitLayout direction="rows" panes={[
  { id: 'top', label: '上ペイン', content: <div>上の画面</div> },
  { id: 'bottom', label: '下ペイン', content: <div>下の画面</div> },
]} />
```

`id`は同じ分割内で一意かつ安定した値にします。`initialSize`を省略すると、ペインは空き領域を均等に分けます。`{ type: 'fixed', basis: '16rem' }`のように指定すると固定幅を優先し、`{ type: 'flex', weight: 2 }`のように指定すると残りの領域を重みに応じて配分します。`basis`へ数値を渡した場合の単位はpxです。ドラッグでは隣り合う2ペインのサイズを更新し、伸縮するペイン同士なら重みの合計を保ちます。境界をダブルクリックすると、その両側のサイズ指定を`initialSize`へ戻します。入れ子にした別の分割には影響しません。

`minSizeRem`は最小サイズで、省略時は`4rem`です。画面が狭く最小サイズの合計を確保できない場合は、表示中のペインで領域を分けます。`hidden`で閉じたペインは境界とともに配置から外れますが、内容をマウントしたまま保持します。サイズもメモリー内に保持し、ファイルやブラウザーストレージには保存しません。

`App.css`はヘッダ・作業領域・フッタの配置を担当し、[SplitLayout.css](src/style/SplitLayout.css)が分割方向、サイズ制約、2本の境界線を担当します。ナビや本文などの内容は、各コンポーネントがスクロールを管理します。線の隙間は`--split-divider-gap`で調整でき、初期値は`0.125rem`です。現在のアプリ画面では左右のサイドペインに適用しています。メインビュー内のタブ分割操作は今後の組み込み対象で、上下分割と入れ子分割の動作はブラウザーテスト用の画面で検証します。

## 検証する

変更を検証するには、このREADMEのあるディレクトリで次のコマンドを実行します。

```sh
npm test
npm run lint
npm run build
```

ブラウザーテストは初回に Chromium を準備してから実行します。

```sh
npx playwright install chromium
npm run test:browser
```

Playwrightは専用サーバーを`http://127.0.0.1:5174`で起動し、既存サーバーを再利用しません。ポートは`SOUSARC_TEST_PORT`で変更でき、接続先とサーバーの両方へ同じ値を適用します。別worktreeと並行して検証する場合の例です。

```sh
SOUSARC_TEST_PORT=5181 npm run test:browser
```

7文書の表示、独立したタブ選択、取得の競合、再試行、再読込、重複キーの拒否、ヘッダー操作による仮編集の保持、本文パス変更時の保持・更新・リセット、原本非変更、貼付・ドロップ、キーボード操作、本文とナビのスタイル分離、共通ツールチップを検証します。ペイン境界のドラッグ、キー操作、幅の復元、最小サイズ、画面幅への追従、上下分割と入れ子分割も検証します。共通の読込・JSON差替え・初期表示の補助は`tests/browser/helpers.ts`、スクリーンショットなどの結果はGit管理外の`test-results/`にあります。

コード・型・テストを変更した後は、リポジトリルートで `graphify update .` を実行し、グラフとレポートの差分も確認します。
