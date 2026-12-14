# 本文編集の共通契約

## 保存と入力

SSDF v6 にキーを持つ葉ブロック `{type: "horizontal_rule", key}` を追加する。表・コードと同じ挿入規則を使う。専用ボタンと単独のプレーンな段落 `---` の末尾で Enter を押した場合に挿入する。Shift+Enter は原文を保つ。既存版と必要な版の最大値を使い、リンク更新でも v6 を維持する。Markdown・平文では独立した `---`、HTML では hr とする。検索や抜粋には含めない。

コード、表、水平線の削除は blockDeletion.ts の deleteBlock(view, pos) で対象を検証して実行する。空とは文字数ゼロを指す。文字のある表・コードのメニュー削除では確認する。

### ブロック末尾のカーソル

編集画面ではブロック直後の位置を `afterBlock(doc, pos)` に渡す。直前のノード型の `blockEndCursor` に従って次の選択を返す。移動先がない場合は `null` を返し、クリックでは選択を保つ。削除後はトランザクションが新しい文書に移した選択を使う。位置の変更だけでは本文、下書き、取り消し履歴を変更しない。

| ノード | enabled | 移動先 |
| --- | --- | --- |
| 段落 | false | `textEnd`。改行や空の行内要素を含む段落内容の直後 |
| 箇条書き、番号付きリスト | false | `lastParagraphEnd`。入れ子や前の項目を含め、リスト内で最後に現れる本文段落の末尾 |
| 見出し（H1を含む）、表、コードブロック、水平線、引用、節 | true | 同じ親の直後の段落先頭。なければブロック直後の GapCursor |

無効なノードには必ず `fallback` を指定する。空段落にも文字カーソルを置ける。リストの検索では見出し、表のセル・表題、コード本文を飛ばす。本文段落が一つもないときだけ同じ親の直後の段落先頭を使い、なければ移動しない。リスト直前の GapCursor で Delete を押したときは最初の本文段落先頭へ移るだけで、本文段落がなければ何も消さない。空のリスト項目に対するBackspaceは[改行と削除](editor.md#改行と削除)を参照。

設定はエディター内のノード型のみに持たせる。ProseMirror の [createGapCursor](https://github.com/ProseMirror/prosemirror-gapcursor/blob/master/src/gapcursor.ts) は前後両側で判定されるため、片側の操作を決めるこの設定とは独立に保つ。取り消しや位置の再計算で無効な末尾に GapCursor が復元されたときも同じ規則を適用する。

例えば水平線の直後にコードだけのリストを挿入すると、元のカーソルがリストの後ろに移されることがある。リスト内にも直後にも移動先がなく、元の選択を新しい文書に移しても同じ問題が起こる場合は、同じ親の中でリストの手前まで戻す。

### 実装の分担

- [挿入位置の決定](../../web/src/editor/commands.ts#L56)と[ブロック直後の選択](../../web/src/editor/blockPosition.ts#L35)を共通化した。[ブロック境界のプラグイン](../../web/src/editor/blockCursor.ts#L99)はProseMirrorのGapCursorの描画とIME処理を利用し、通常の段落間のクリックや矢印キーには介入しない。
- [コードの入力処理](../../web/src/editor/codeBlock.ts)はCodeMirrorと本文の両方が空であることを検査し、[ブロックの削除](../../web/src/editor/blockDeletion.ts#L21)を本文側の履歴に記録する。行内要素では[入力待ちの書式と削除後に残る書式](../../web/src/editor/inlineDeletion.ts#L25)を分けて扱う。文字を消す単位はブラウザーに従う。
- [Reactの表示](../../web/src/reader/ContextMenu.tsx)はポータルを使うため、メニューを組み立てるときは右クリックした元要素から親をたどる。[編集メニュー](../../web/src/editor/editorMenuTarget.ts#L91)は開く前に対象を計算し、実際に開く場合だけ選択を変更する。

## メニュー

[メニューの型](../../web/src/reader/contextMenuTypes.ts)と[合成処理](../../web/src/reader/menuStack.ts#L46)をツリー、閲覧、編集で共用する。

- `composeMenu(operations: MenuOperation[]): MenuItem[]` は順に reset、add、remove を適用し、空グループ・無効な位置の区切り線を整理する。同じ ID は更新し、サブメニューも扱う。
- `registerMenuLayer(element: Element, layer: MenuLayer, selector?: string): () => void` は要素に設定を登録し、解除関数を返す。
- `resolveMenu(hit: MenuHit): MenuItem[]` は対象 DOM の祖先から順に登録した設定を合成する。登録は React の ref や effect、エディターの DOM に対して行う。入力欄などの除外は各領域で指定する。登録のない領域は空配列を返す。
- `menuSnapshot(items: MenuItem[]): MenuSnapshot | null` は表示と同じ正規化を行い、関数や DOM を含まない値を返す。空なら null とする。
- 開発用 `window.sousarcDebug.contextMenuAt(x, y)` は CSS ピクセルの座標から現在の状態でメニューを解決する。currentContextMenu() は表示中メニューの最新値を返す。選択、フォーカス、文書、クリップボードを変えない。権限などを非同期で得たときは既存のメニュー表示も更新する。本番ではグローバルを公開しない。

### 座標での確認

開発サーバーで対象を画面内に表示し、メニューを閉じてからブラウザーのコンソールで実行する。次の例は表の最初のデータセルの中心を調べる。

```js
const rect = document.querySelector('.richtext-body td').getBoundingClientRect()
const expected = window.sousarcDebug.contextMenuAt(rect.left + rect.width / 2, rect.top + rect.height / 2)
JSON.stringify(expected, null, 2)
```

同じセルを右クリックしてから `window.sousarcDebug.currentContextMenu()` を読む。戻り値は `{ items: [...] }` で、各項目は `action`、`separator`、`submenu` のいずれか。ボタンはID、表示名、無効状態、危険操作かどうかを持つ。サブメニューは子の `items` を持つ。対象外の位置やメニューを閉じた状態の表示値は `null` になる。ツリーで権限や貼り付け可否の取得が終わると表示値が変わる。座標検査自体は問い合わせを開始しない。

Reactの領域はrefで登録する。ProseMirrorが作り直す要素には `registerMenuLayer(root, layer, selector)` の第3引数を指定すると、その領域内で一番近い一致要素の深さに設定が入る。例えば本文の操作に表セルが行・列操作を追加し、水平線は文字書式を除外し、コードは平文操作に切り替える。各挿入要素は最後に区切りと「削除」を追加する。文書ツリーと閲覧ペインも同じ解決処理を使う。検索・文書一覧、通常の入力欄や言語選択欄は対象外。ユーザーアイコンから開くメニューは従来どおりクリックで開く。

### Markdownと編集コマンドの対応

既存の本文型とリボンを照合し、水平線のほかに、コードの外へ移る操作、挿入要素の一括削除、空の行内要素と入力待ち書式の解除を補った。

| 内容 | 操作 |
| --- | --- |
| 見出し、箇条書き、番号付きリスト、水平線 | リボン、または対応する行頭記法をEnterで確定 |
| 段落、引用、表、コードブロック | リボンから操作。表の行・列やコードの言語は挿入後に変更できる |
| 太字、斜体、傍点、小字、打ち消し線、行内コード、内部・外部リンク | 「基本」タブで指定。記号を含む任意のMarkdown文字列を自動解析する機能はない |
| 画像、タスクリストのチェック状態、脚注 | 本文の専用要素は未対応。追加には保存形式、編集、閲覧、変換の仕様が必要 |
