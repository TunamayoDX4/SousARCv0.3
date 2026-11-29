# モックの操作と保守

モックで画面や操作を確認するときは、下表で動作実装済みの範囲を確認してください。本文は表示用JSONから取得し、編集はメモリー内の仮入力にとどまります。本体の保存・認証・通信契約を確認する用途には使えません。

確認日：2026-11-14。起動方法と調査画面への入口は[資料README](README.md#モックと調査画面を開く)、本体への移行は[実装指針](frontend-implementation.md)を参照してください。

## 画面で確認できる範囲

操作を試すときは、「動作実装済み」と「外観のみ」を分けて結果を確認します。右欄は本体で検討・実装する対象であり、正式仕様の決定ではありません。

| 対象 | 動作実装済み | 外観のみ・制限 | 本体で扱う対象 |
| --- | --- | --- | --- |
| 文書ツリー | 本・ページの選択、子階層の開閉、件数・階層表示 | 行末のつまみは並べ替えできない。タグ名は本文を開かない | 所有範囲、移動・順序・削除、Tagの所属と付与 |
| ナビゲーション | WorkShop/Tagsの表示切替、表示条件欄の開閉・入力 | Tagsの内容、条件による絞り込みは未実装 | Workshop切替、検索範囲、Tag一覧・本文への導線 |
| 本文ビューア | 見出し、段落、強調、コード文字列、リスト、引用、表。読込・失敗・再試行表示 | サンプル本文7件。SSDF全文の描画ではない | 原典SSDFからの表示、未対応要素・参照・権限への対応 |
| メインタブ | Tab0「ビューア」とTab1「編集」で独立した文書選択。左右矢印・Home・Endで切替 | 2タブ固定。`＋`は無効 | タブの単位、追加・終了・復元、同一文書の複数表示 |
| 仮編集 | タイトル・タグ・概要・本文の入力、文書情報の開閉、プレーンテキストの貼付・ドロップ | タグ・概要は空の仮入力から開始。文書IDは参照のみ | 本文と文書情報の対応、編集Adapter、入力検証 |
| 編集操作欄 | 入力で「仮編集中」を表示。「元に戻す」で現在の文書を最新の取得済み原本へ戻す | 書式・取り消し・やり直し・保存は無効 | 操作履歴、保存、破棄・復元の境界 |
| 再読込 | メタデータと本文の更新。タブ選択とツリー開閉を保持。削除された選択先は先頭の本へ切替 | 仮編集をビューア・ツリー・JSONへ反映しない | 原典の版比較、更新の通知、競合・キャッシュ遅延 |
| 左右ペイン | 🧭でナビ、🗨でチャットを開閉。ドラッグ・キーで幅変更、境界のダブルクリックで初期幅へ戻す | 幅と表示状態はブラウザー再読込で初期化 | 本体での設定の保持範囲と環境差 |
| ヘッダー | 検索語の入力、Resetによる検索語のみの消去 | Search・Settingは案内のみ。言語・ユーザー表示も実機能ではない | 検索、言語切替、認証済みユーザーの表示 |
| 通知一覧 | ℹ️のホバーで一時表示、クリックで固定表示。外側クリックで閉じる。個別のリンクを開くと既読になり、未読件数を更新 | 資料リンク8件のサンプル。既読状態はブラウザー再読込で初期化 | 通知の取得・配信、開封状態の永続化 |
| チャット | サイド領域の開閉 | 内容は`Chat`の表示のみ | 対象機能と通信・権限の設計 |
| ツールチップ | ホバー・フォーカスで表示、Escで閉じる、画面端で位置補正 | 無効なボタンは説明表示の対象 | 操作名・説明とキーボード利用の維持 |
| v3実装資料 | ヘッダーの通知一覧から別タブで開く。機能・分類・全文検索、固定リンク、根拠・AI調査案の閲覧 | 正本JSONをビルド時に読み込む。調査の自動実行や仕様の確定は行わない | 調査結果と判断内容の更新 |

この棚卸しは、[App.tsx:15](../src/static-doc/mock/sousarc-v3-mock/src/app/App.tsx#L15)、[DocNav.tsx:15](../src/static-doc/mock/sousarc-v3-mock/src/app/DocNav.tsx#L15)、[DocTree.tsx:12](../src/static-doc/mock/sousarc-v3-mock/src/app/doc-nav/DocTree.tsx#L12)、[PageMain.tsx:24](../src/static-doc/mock/sousarc-v3-mock/src/app/PageMain.tsx#L24)、[DocumentEditor.tsx:15](../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx#L15)、[PageHeader.tsx:3](../src/static-doc/mock/sousarc-v3-mock/src/app/PageHeader.tsx#L3)、[NotificationWidget.tsx:14](../src/static-doc/mock/sousarc-v3-mock/src/app/notifications/NotificationWidget.tsx#L14)、[SideChat.tsx:5](../src/static-doc/mock/sousarc-v3-mock/src/app/SideChat.tsx#L5)を確認したものです。

通知の開閉と既読件数を試すには、ℹ️にマウスを重ねて一覧を表示し、資料リンクを1件開いてください。その通知だけが既読になり、件数が8から7へ変わります。ホバー表示はℹ️と一覧の両方からマウスを離すと閉じます。ℹ️をクリックした場合は表示が固定され、領域の外側をクリックするまで残ります。一覧は6通知分と「ヘッダーを除く画面高の80%」の小さい方まで表示し、残りを一覧内でスクロールできます。詳細は[モックREADMEの通知の操作](../src/static-doc/mock/sousarc-v3-mock/README.md#通知を確認する)を参照してください。

## 仮編集の保持とリセットを確かめる

文書を往復して入力を比較するには、Tab1で本文のある文書を選び、入力してから別の文書へ移動し、元の文書へ戻ります。同じ文書キーの仮入力が残り、Tab0の表示と元のJSONは変わりません。

| 操作・条件 | 現行モックの結果 |
| --- | --- |
| タブ切替、文書の往復、左右ペインの開閉 | 仮入力を保持する |
| ナビの再読込中、本文の再取得中・取得失敗・再試行 | 直前の取得済み本文と仮入力を保持する |
| 未編集の文書で原本の再取得が成功 | 新しい取得済み本文へ更新する |
| 仮編集中の文書で原本の再取得が成功 | 入力を残す。「元に戻す」で新しい取得済み本文へ切り替わる |
| 同じUUIDの`body_path`を変更 | 編集セッションを再利用する。未編集か仮編集中かで上記の更新規則に従う |
| `body_path`を削除して復元 | 入力を非表示で保持し、復元後に同じセッションを再表示する |
| 「元に戻す」 | 現在の文書のタイトルと本文を取得済み原本へ戻し、タグ・概要を空にする。1操作のundoではない |
| ブラウザーの再読込 | すべての仮入力を破棄し、Tab0の初期表示へ戻る。ストレージやファイルからの復元はない |

実装箇所は[EditorWorkspace.tsx:13](../src/static-doc/mock/sousarc-v3-mock/src/app/editor/EditorWorkspace.tsx#L13)と[DocumentEditor.tsx:22](../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx#L22)です。`EditorWorkspace`は訪問済み文書の編集画面を文書キー付きでマウントしたままにし、非表示へ切り替えます。少数文書のモックを前提とする方式であり、訪問数に応じてDOM・React状態・再取得処理も増えます。本体で多数の文書や任意のタブを扱う設計へ、そのまま拡大しないでください。

本文はReactが描画した非表示の要素を編集用DOMへ複製し、その後はブラウザーが`contentEditable`内を変更します。表示・操作確認のための暫定実装です。DOMや`innerHTML`を本体の保存形式にせず、[編集Adapterの境界](frontend-implementation.md#編集adapterの境界)へ置き換えます。

## 状態と文書取得の担当箇所

取得や選択の動作を変更するときは、以下の所有者を保って変更します。パスはモックの`src/app/`からの相対パスで、リンクの行は確認時点の定義位置です。

| 担当箇所 | 所有する状態・責務 | 保守時の確認点 |
| --- | --- | --- |
| [documents/types.ts:1](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/types.ts#L1) | Workshop・Book・Page・Tag、表示対象、本文の型 | モックの型と本体SSDFを区別する |
| [documents/loadWorkshop.ts:54](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/loadWorkshop.ts#L54) | メタデータの取得・検証、全階層の生成キー重複検出 | 閉じた階層も検証する。失敗箇所が分かる情報を残す |
| [documents/targets.ts:3](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/targets.ts#L3) | `documentKey`・`tagKey`、`createDocumentIndex`による配列とキー索引 | 選択や編集の識別を表示行・本文パスから独立させる |
| [documents/useWorkshopSource.ts:7](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/useWorkshopSource.ts#L7) | 文書一覧・索引・取得中・エラー・再読込。`bodyRevision`は一覧取得成功時のみ進める | 失敗時に直前の一覧・索引・`bodyRevision`を残す |
| [App.tsx:15](../src/static-doc/mock/sousarc-v3-mock/src/app/App.tsx#L15) | アクティブタブ、タブ別の選択、左右ペインの表示、削除された選択先の調整 | ナビと本文の選択を二重管理しない |
| [doc-nav/tree.ts:12](../src/static-doc/mock/sousarc-v3-mock/src/app/doc-nav/tree.ts#L12)・[DocTree.tsx:12](../src/static-doc/mock/sousarc-v3-mock/src/app/doc-nav/DocTree.tsx#L12) | 開閉集合、表示行、件数、`rowSpan`、文書を開く操作 | 表示用の行を文書索引や保存用データにしない |
| [documents/useDocumentSource.ts:11](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/useDocumentSource.ts#L11) | 本文の取得・再試行・状態通知、古い応答の破棄 | 再取得中も編集側が直前の本文を保持できること |
| [documents/document.ts:105](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/document.ts#L105) | `parseDocument`による形式の検証、`loadDocument`による取得 | 不明な要素や未対応の形式を黙って落とさない |
| [documents/DocumentContent.tsx:66](../src/static-doc/mock/sousarc-v3-mock/src/app/documents/DocumentContent.tsx#L66) | 閲覧・仮編集で共有する本文描画 | HTML文字列ではなく検証済みの要素を描画する |
| [editor/EditorWorkspace.tsx:13](../src/static-doc/mock/sousarc-v3-mock/src/app/editor/EditorWorkspace.tsx#L13)・[DocumentEditor.tsx:15](../src/static-doc/mock/sousarc-v3-mock/src/app/editor/DocumentEditor.tsx#L15) | 文書別セッション、仮入力、仮編集中の表示、リセット | 他文書の入力や原本を書き換えない |
| [ui/SplitLayout.tsx:35](../src/static-doc/mock/sousarc-v3-mock/src/app/ui/SplitLayout.tsx#L35) | ペインのサイズと境界操作 | 非表示の内容と幅を保持し、表示中の領域へ空きを渡す |
| [ui/useHoverClickPopover.ts:7](../src/static-doc/mock/sousarc-v3-mock/src/app/ui/useHoverClickPopover.ts#L7) | ホバーでの一時表示とクリックでの固定表示、外側クリックの監視と解除 | 起動ボタンと一覧を同じ操作領域に含める。固定表示をマウス離脱で閉じない |
| [notifications/NotificationWidget.tsx:14](../src/static-doc/mock/sousarc-v3-mock/src/app/notifications/NotificationWidget.tsx#L14) | 通知の既読ID、未読件数、吹き出しの位置と高さ | 通知のIDを保つ。既読状態を永続化せず、資料リンクを別タブで開く |

`DocumentTarget`は表示用に`key`・`id`・`title`・`bodyPath`を持ちます。本は`book:${book_uuid}`、ページは`page:${page_uuid}`、タグは`${book_uuid}:tag:${tag_id}`で識別します。UUIDは空でない文字列として扱い、UUIDv7の書式検証を実装したものではありません。

`bodyRevision`と本文Hookの`revision`は再取得のきっかけを表すローカルな値です。永続化された文書やノードのリビジョン、通信形式の世代とは区別してください。取得の中断と古い応答の破棄も、サーバー更新の取消保証を表しません。

## 本文とCSSを保守する

本文を追加するには、[モックREADMEの本文追加手順](../src/static-doc/mock/sousarc-v3-mock/README.md#本文を追加変更する)に従い、本文JSONと本・ページの`body_path`を更新します。パスはWorkshopディレクトリからの相対パスで、文書ID・UUID・ファイル名とは独立しています。

表示要素を追加する場合は、`types.ts`、`document.ts`の形式検証、`DocumentContent.tsx`の描画、本文CSS、該当テストを揃えて変更します。`schema_version: 1`とレベル1の`doc-root`はモック形式の制限です。SSDFの規範スキーマを定めるものではありません。

| CSS | 担当する見た目 |
| --- | --- |
| `src/style/index.css` | 共通の色変数・フォント・リセット |
| `src/style/App.css`・`SplitLayout.css` | ヘッダー・作業領域・フッター、ペイン配置・境界・サイズ制約 |
| `src/style/Controls.css`・`DocNav.css`・`PageMain.css` | UI部品、ツリー、固定タブ、パネルの配置 |
| `src/style/DocumentViewer.css` | 閲覧・仮編集共通の本文テーマ、見出し、段落、表など |
| `src/style/DocumentEditor.css` | 編集フォーム、文書情報、ツールバー、入力領域、操作欄 |
| `src/style/Tooltip.css` | 共通ツールチップの見た目 |
| `src/style/Notifications.css` | 通知一覧の吹き出し、スクロール、既読と未読の表示 |
| `src/style/ImplementationReview.css` | 別画面の実装資料。モックとは独立した入口から読み込む |

本文は[DocumentViewer.css:2](../src/static-doc/mock/sousarc-v3-mock/src/style/DocumentViewer.css#L2)の`.document-theme`にある`--doc-*`変数で色・余白・読み幅を調整し、要素の規則を`.doc-content`内へ限定します。UIの表やボタンに波及させず、幅の広い表は本文内で横スクロールさせます。分割レイアウトとツールチップの組み込み例は[モックREADME](../src/static-doc/mock/sousarc-v3-mock/README.md)を参照してください。

資料画面の内容を更新する場合は、[調査正本のJSON](README.md#モックと調査画面を開く)を修正します。[src/review/data.ts](../src/static-doc/mock/sousarc-v3-mock/src/review/data.ts)が正本を読み込み、[ReviewPage.tsx](../src/static-doc/mock/sousarc-v3-mock/src/review/ReviewPage.tsx)で一覧・検索・詳細を表示します。モック側へ同じ本文や資料画面のCSSを複製しないでください。

## 変更に合わせて検証する

保守した箇所を検証するときは、次の表から該当する確認を選びます。テストの定義があることと、今回の作業で実行して成功したことは分けて記録してください。

| 変更対象 | 主な確認先 |
| --- | --- |
| メタデータ・キー・索引・ツリー | `tests/doc-nav.test.ts`。取得・重複キー・開閉・件数・行構造 |
| 本文の型・検証・読込 | `tests/document.test.ts`。対応要素・未対応形式・取得失敗 |
| ペインのサイズ計算 | `tests/split-sizing.test.ts` |
| 表示・取得の競合・再読込 | `tests/browser/documents.spec.ts` |
| 仮編集・保持・リセット・本文パス変更 | `tests/browser/editor.spec.ts` |
| 検索欄の非遷移・Reset | `tests/browser/header.spec.ts` |
| 通知のホバー・クリック固定・既読件数・高さ制限・キーとタッチ操作 | `tests/browser/notifications.spec.ts` |
| ペイン開閉・ドラッグ・キー操作・サイズ復元 | `tests/browser/pane-visibility.spec.ts`・`pane-resize.spec.ts` |
| ツールチップ・フォーカス・無効ボタンの説明 | `tests/browser/tooltips.spec.ts` |
| 調査正本の形式・出典ID・検索 | `tests/review-data.test.ts` |
| 資料の別タブ・仮編集保持・固定リンク・狭い幅・CSS分離 | `tests/browser/implementation-review.spec.ts` |

コマンドはモックディレクトリで実行します。通常の検証とChromiumの準備手順は[モックREADMEの検証手順](../src/static-doc/mock/sousarc-v3-mock/README.md#検証する)にもあります。

```sh
npm test
npm run lint
npm run build
```

画面の動作も変更した場合は、初回にChromiumを準備し、対象のブラウザーテストを実行します。例えば仮編集の変更は次のコマンドで確認します。

```sh
npx playwright install chromium
npm run test:browser -- tests/browser/editor.spec.ts
```

ブラウザーテストは[playwright.config.ts:3](../src/static-doc/mock/sousarc-v3-mock/playwright.config.ts#L3)で専用サーバーの既定ポートを`5174`にしています。既存サーバーを再利用しないため、他の作業と衝突する場合は、空きポートを選んで実行します。

```sh
SOUSARC_TEST_PORT=5181 npm run test:browser -- tests/browser/editor.spec.ts
```

資料画面の入口やデータ読込を変更した場合は、開発サーバーのテストに加え、ビルド後のpreviewでも確認します。次のコマンドは専用previewサーバーを起動し、既存サーバーを再利用しません。

```sh
npm run build
SOUSARC_TEST_PORT=5182 npm run test:browser -- --config tests/browser/implementation-review.preview.config.ts
```

文書だけの変更では、リンク先・起動コマンド・ソースの説明・調査IDの整合を確認します。ソースやテスト、JSONも変えた場合はリポジトリルートで`graphify update .`を実行し、抽出漏れや不意の縮小がないか確認します。Graphifyは静的な構造の入口なので、JSXの描画、動的アセット、CSSや操作の意味はソースと画面で確認してください。
