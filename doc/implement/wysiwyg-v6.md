# 本文編集の共通契約

## 保存と入力

SSDF v6 にキーを持つ葉ブロック `{type: "horizontal_rule", key}` を追加する。表・コードと同じ挿入規則を使う。専用ボタンと単独のプレーンな段落 `---` の末尾で Enter を押した場合に挿入する。Shift+Enter は原文を保つ。既存版と必要な版の最大値を使い、リンク更新でも v6 を維持する。Markdown・平文では独立した `---`、HTML では hr とする。検索や抜粋には含めない。

編集画面ではブロック直後の位置を blockPosition.ts の afterBlock(doc, pos) に渡す。直後の段落がなければ GapCursor とし、入力開始まで本文に手を加えない。コード、表、水平線の削除は blockDeletion.ts の deleteBlock(view, pos) で対象を検証して実行する。空とは文字数ゼロを指す。文字のある表・コードのメニュー削除では確認する。

## メニュー

web/src/reader/contextMenuTypes.ts の型を使う。web/src/reader/menuStack.ts は次の関数を公開する。

- composeMenu(operations: MenuOperation[]): MenuItem[] は順に reset、add、remove を適用し、空グループ・無効な位置の区切り線を整理する。同じ ID は更新し、サブメニューも扱う。
- registerMenuLayer(element: Element, layer: MenuLayer): () => void は要素に設定を登録し、解除関数を返す。
- resolveMenu(hit: MenuHit): MenuItem[] は対象 DOM の祖先から順に登録した設定を合成する。登録は React の ref や effect、エディターの DOM に対して行う。入力欄などの除外は各領域で指定する。登録のない領域は空配列を返す。
- menuSnapshot(items: MenuItem[]): MenuSnapshot | null は表示と同じ正規化を行い、関数や DOM を含まない値を返す。空なら null とする。
- 開発用 window.sousarcDebug.contextMenuAt(x, y) は CSS ピクセルの座標から現在の状態でメニューを解決する。currentContextMenu() は表示中メニューの最新値を返す。選択、フォーカス、文書、クリップボードを変えない。権限などを非同期で得たときは既存のメニュー表示も更新する。本番ではグローバルを公開しない。
