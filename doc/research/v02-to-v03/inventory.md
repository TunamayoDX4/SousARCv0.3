# SousARC v0.2 から v0.3 への機能棚卸し

本文を読み書きする基本操作、結合表、画像、文書ツリー、検索は既に利用できる。移行時は、[現行の転送画面](../../../web/src/reader/TransferDialog.tsx#L182) が [旧 ZIP を取り込めない](../../../crates/document-archive/src/codec.rs#L273) 点に注意したい。脚注、名前付きの値、言語別の本文、Story は、単純に表示文字列へ変換すると往復編集に必要な情報を失う。まず変換できない要素を列挙して原文を残し、参照先の同一性を確かめてから変換するのがよい。

**133 項目の内訳**　実装済み 41、代替済み 17、部分実装 42、[未実装 29](README.md#旧版にあった未実装の操作)、移行対象外 1、要確認 3。編集操作を細かく分け、新版で増えた操作も含むため、この件数は旧版との互換率を表さない。

**更新履歴**　下記の判定と集計は一括取得までの調査時点。以後の[式への直接入力、表検索、本文リンク点検](handoff.md#今回完了した作業)は[今回の検証記録](verification.md#v15)を参照。旧原稿の自動変換は含まない。

**調査範囲**　v0.2 は `e83d23b56a26c438b2436c1d40a625e4568b19c7`、v0.3 初回は `6e05b35e3af79247eeaecec891c95d84185220ad`。2026年12月21日に `848e87286fa1fc5140f3c7384cc675ce72888a04` で[関数セルと関連操作](remaining.md)を見直し、計算セルの編集と現在位置・セル参照の2項目を再分類した。続いて `1b261e9` の[文書参照](../../implement/document-references.md)を基に、`090637e` で5項目の判定を変更した。さらに `253aa66` で参照と式、検索・出力・転送への影響を[再検証](verification.md#文書参照実装後の再検証)した。`f278153` の[検索・集計](../../implement/table-functions.md)で「現在位置・セル参照」と「表の検索式」の判定を更新した。`edb982e` で[旧検索12例と表の再取得](verification.md#旧表検索の照合)を照合し、行名を使う列検索の制約を「表の検索式」の残件に加えた。`02f0389` の[部分参照の再検証](verification.md#部分参照の追加後)で輸出・輸入・取寄・逆参照を部分実装から実装済みへ移した。通常リンクの修復は別に判定した。

**一括取得後の確認**　2026年12月22日、`4fa465a` で [原文の編集](#編集の入口入力支援保存)、[REST・MCP](#外部-rest-と-mcp)と[転送・外部出力](#転送統合外部出力)を見直した。複数文書の Markdown を取得でき、単独の HTML でも参照と式を展開できる。旧版の出力形式や権限継承について残る差があるため、項目の判定と件数は維持した。[今回の試験範囲](verification.md#今回の試験範囲)以外は従来の結果を引き継いだ。

旧版欄はすべて v0.2 リポジトリ内のパスと行番号。新版欄は v0.3 のソースまたはテストへのリンク。判定の基本は実装とテスト記述の静的照合。開発プレビューで確認済みの内容は[配備時の記録](../../implement/verification.md#document-export-audit)を参照。旧版は提供形態や設定で入口が異なる。

**判定の読み方**　実装済みはその操作を確認、部分実装は一部の操作や提供面のみ、代替済みは別の手段で目的を達成できるもの。未実装は該当する型、画面、処理、テストの探索範囲で経路を確認できなかったもの。移行対象外は合意により再現しない動作、要確認は提供条件や互換要件を確定できないもの。管理コマンド、API、変換処理はその提供面で評価し、利用画面の操作と区別した。独立モックは含めない。

**見積もりと順序は提案**　小は局所変更か回帰確認、中は複数画面や保存処理の変更、大はデータ構造や権限、複数実行環境に及ぶ変更。①は保存・復元と識別子、②は日常の編集・参照、③は横断機能や互換変換、④は提供形態の判断後。実装済みの行は残る確認の規模を示す。各行の矢印は前提から次の候補を示し、リリース時期を約束しない。

## 編集の入口、入力支援、保存

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 本文の編集 | WYSIWYG で表や本文を直し再度開く `tests/browser/markdown-editor-visual.spec.js:30` | [本文エディタ](../../../web/src/editor/RichTextEditor.tsx#L74) で編集し、IME 入力から保存・閲覧まで扱う [狭幅試験](../../../web/tests/e2e/editor.spec.ts#L908) | 実装済み | 小、入力環境に依存 → ① IME 回帰 |
| 原文と表示の切替 | 計算セルからも Markdown 原文に切り替える `tests/browser/markdown-editor-visual.spec.js:68` | 本文は [SSDF v9〜v14](../../../web/src/reader/types.ts#L166) を編集。[関数セルと本文関数の再編集](../../../web/src/editor/FormulaDialog.tsx#L14)と[原文 Markdown の出力](../../implement/document-export.md)に対応。全文を Markdown 編集に切り替える機能は未確認 | 部分実装 | 大、往復できない構造がある → ③ 対応要素の定義 |
| 記法による入力 | 見出し、箇条書き、区切りを Markdown で書く `crates/sousarc-document/src/document/tests.rs:266` `crates/sousarc-document/src/document/parser/block.rs:32` | 行末の Enter で見出し、リスト、水平線を変換し取り消せる [条件](../../../web/src/editor/editorInput.ts#L29) [水平線](../../../web/tests/e2e/editor.spec.ts#L2389) | 代替済み | 小、変換条件に依存 → ② 貼付時との差を案内 |
| 原文の色分け・折り畳み | ソースを強調し設定を保存 `tests/browser/markdown-editor.spec.js:21` | コードブロックを個別編集。本文全体の構文表示や折り畳み設定は基本リボンにない [操作一覧](../../../web/src/editor/toolbarTabs.json#L6) [言語](../../../web/tests/e2e/code-block.spec.ts#L182) | 部分実装 | 中、原文表示が前提 → ③ 対象を限定 |
| 記号の自動閉じ・重ね掛け | 選択して記号を重ね、段階的に取り消す `tests/browser/markdown-editor-keyboard.spec.js:32` | 装飾コマンドと Undo を使用。原文での記号補完は未確認 [操作](../../../web/src/editor/toolbarTabs.json#L2) | 代替済み | 小、選択の保持が前提 → ② キー案内 |
| 補完からの設定 | 入力途中に候補を開き、設定や入れ子の引数を修正 `tests/browser/markdown-directive-completion.spec.js:182` `tests/browser/markdown-directive-completion.spec.js:281` | [関数タブ](../../../web/src/editor/toolbarTabs.json#L46)と[セル参照・条件検索・集計の入力支援](../../../web/src/editor/FormulaPicker.tsx#L383)がある。[別のセルを検索語に指定](../../../web/tests/e2e/table-functions.spec.ts#L200)できる。入れ子の引数に応じた補完は未確認 | 部分実装 | 中、引数の型に依存 → ② 式エディタ内の候補 |
| 保存と再送 | 前面の編集を Ctrl+S で保存 `tests/browser/workspace.spec.js:151` | 編集中の Ctrl／Command+S に対応し、作成の二重送信を抑止、保存中の追記を次版に残す [キー](../../../web/src/editor/DocumentEditor.tsx#L171) [再送](../../../web/tests/e2e/editor.spec.ts#L631) [追記](../../../web/tests/e2e/editor.spec.ts#L704) | 実装済み | 小、要求識別子に依存 → ① 再送試験 |
| タブと下書き | タブ切替で未保存本文と履歴を維持 `tests/browser/tab-split.spec.js:921` | 同一文書の別下書きを復元し、ログアウトで消去 [複数タブ](../../../web/tests/e2e/draft-store.spec.ts#L32) [消去](../../../web/tests/e2e/editor.spec.ts#L520) | 実装済み | 小、認証と保存先に依存 → ① 利用者切替 |
| 競合と再接続 | 別タブの更新後に破棄または未保存のマージを選ぶ `tests/browser/workspace.spec.js:3208` `tests/browser/workspace.spec.js:3287` | 競合を確認して最新版へ適用。旧版同様の自動通知と差分統合は別途確認 [競合](../../../web/tests/e2e/editor.spec.ts#L602) | 部分実装 | 中、版と草稿に依存 → ① 同一箇所の衝突確認 |
| 編集と閲覧の位置同期 | 分割した双方の原文位置を連動 `tests/browser/markdown-position-sync.spec.js:13` | ペイン別に読み位置を復元。双方向の連動は未確認 [独立位置](../../../web/tests/e2e/ui.spec.ts#L777) [移動要求](../../../web/src/editor/RichTextEditor.tsx#L79) | 部分実装 | 中、節キーと選択位置に依存 → ② 任意の同期 |
| 要約と概要 | 補足欄に要約と Markdown 概要を入力 `tests/browser/markdown-metadata.spec.js:293` | 文字量と検索代表文が保存に追従。概要は独自の Markdown 設定で解析 [表示](../../../web/tests/e2e/editor.spec.ts#L2200) [設定](../../../crates/ssdf/src/overview.rs#L44) | 実装済み | 小、概要の許可記法に依存 → ① 上限確認 |
| メニュー・キー操作 | キーボードでメニューを開き、編集中の Undo 履歴を維持 `tests/browser/responsive-context-menu.spec.js:20` | キーボードとポインターで階層メニューを開き、対象セルを確認して操作 [キー](../../../web/tests/e2e/context-menu.spec.ts#L37) [セル](../../../web/tests/editor-context-menu.test.ts#L131) | 実装済み | 小、フォーカスに依存 → ② 閉じた後の選択復元 |
| 任意メタデータ | 構造化 GUI と YAML 境界で入出力 `tests/browser/markdown-metadata.spec.js:267` `crates/sousarc-document/src/document/metadata.rs:985` | 本文メタデータの明示リンクと固定の説明欄のみを確認 [保存型](../../../crates/ssdf/src/document.rs#L67) [説明](../../../web/src/reader/types.ts#L20) | 部分実装 | 大、任意の入れ子型に依存 → ③ 原文保全と変換規則 |

## 段落、装飾、Markdown 拡張

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 改行と段落 | 単一改行と空行を区別 `tests/browser/workspace.spec.js:1497` | 段落内改行と段落分割を保存して再読込 [編集](../../../web/tests/e2e/editor.spec.ts#L1607) [表示](../../../web/src/reader/DocumentBlocks.tsx#L35) | 実装済み | 小、改行表現に依存 → ① 混在確認 |
| 強調と打消し | 強調、太字、取消線、行内コードを指定 `tests/browser/markdown-editor-keyboard.spec.js:38` | 強調・太字・斜体・小さい文字・打消し・コードを選択 [選択](../../../web/src/editor/toolbarTabs.json#L15) [描画](../../../web/src/reader/DocumentBlocks.tsx#L47) | 実装済み | 小、装飾の入れ子に依存 → ① 併用確認 |
| 下線・挿入・ハイライト | 下線、挿入、マークを区別 `crates/sousarc-document/src/document/tests.rs:1281` | 背景色で強調可能。下線、挿入、意味を持つマークは本文型にない [行内型](../../../web/src/reader/types.ts#L101) | 部分実装 | 中、装飾の意味に依存 → ② 変換表 |
| 上付き・下付き | 指数、化学式、補足行の文字位置を指定 `crates/sousarc-document/src/document/tests.rs:1283` `crates/sousarc-document/src/document/tests.rs:1304` | small は文字サイズの指定。上下位置は描画分岐にない [表示](../../../web/src/reader/DocumentBlocks.tsx#L51) | 未実装 | 中、行高さに依存 → ② 装飾型 |
| 伏せ字・絵文字 | 隠した文字を開く、短縮名から絵文字を表示 `crates/sousarc-document/src/document/tests.rs:1286` `tests/browser/markdown-extensions.spec.js:274` | 通常文字は表示できるが、行内の開示や短縮名展開はない [描画](../../../web/src/reader/DocumentBlocks.tsx#L41) | 未実装 | 中、開示状態と変換に依存 → ③ 分けて検討 |
| 数式の表記 | 行内・独立数式を識別して出力 `crates/sousarc-document/src/document/tests.rs:1290` `crates/sousarc-document/src/document/tests.rs:1338` | コードとして文字を表示可能。数式専用の区別は未確認 [行内](../../../web/src/reader/types.ts#L101) [ブロック](../../../web/src/reader/types.ts#L144) | 未実装 | 中、出力形式に依存 → ③ 原文保持 |
| 文字色と背景 | 色指定を選択し再編集 `tests/browser/document-colors.spec.js:128` | 文字色と背景色を選び、表内でリンクやルビと併用。ルビは新版で確認した追加操作 [選色](../../../web/tests/e2e/v7-editor.spec.ts#L359) [保存](../../../web/tests/e2e/v7-editor.spec.ts#L430) | 実装済み | 小、色表現に依存 → ① 変換確認 |
| 名前付き色・色見本 | Book と利用者の名前付き色を参照し、色見本を挿入 `tests/browser/document-colors.spec.js:95` `crates/sousarc-document/src/document/expression.rs:53` | 色値は保持するが、パレットへの参照や色見本ノードはない [行内形式](../../../crates/ssdf/src/document.rs#L420) [色検証](../../../crates/ssdf/src/document.rs#L641) | 部分実装 | 中、色の所有者に依存 → ③ 固定色と追従の区別 |
| 箇条書きと番号 | リストを構造化して索引化 `crates/sousarc-document/src/document/tests.rs:655` | 階層の上げ下げ、入れ子の削除、Undo に対応 [階層](../../../web/tests/e2e/editor.spec.ts#L1810) [復元](../../../web/tests/e2e/editor-tab.spec.ts#L270) | 実装済み | 小、項目キーに依存 → ① 多段確認 |
| タスクリスト | チェック状態を持つ項目を解析 `crates/sousarc-document/src/document/parser/list.rs:43` | 概要の解析設定にはあるが本文のリストには状態がない [概要](../../../crates/ssdf/src/overview.rs#L49) [本文](../../../web/src/reader/types.ts#L151) | 部分実装 | 中、項目の保存型に依存 → ② 本文へ追加 |
| 定義リスト | 用語と説明を対にして装飾 `crates/sousarc-document/src/document/tests.rs:1318` | 本文のブロック型に用語・説明の対がない [種類](../../../crates/ssdf/src/document.rs#L299) | 未実装 | 中、構造と外部出力に依存 → ③ 対の表現 |
| 引用・注意枠 | 複数段落の引用と表題付きアラートを使う `crates/sousarc-document/src/document/tests.rs:1308` | 引用と種類別の枠で表示 [描画](../../../web/src/reader/DocumentBlocks.tsx#L147) [種類](../../../web/src/reader/types.ts#L96) | 代替済み | 小、種類対応に依存 → ① 表題の確認 |
| 独自ブロックと引用記法 | 警告ブロック内のタスクを表示し、引用と空白なしの大なり記号を区別 `crates/sousarc-document/src/document/tests.rs:609` `crates/sousarc-document/src/document/tests.rs:1500` | 警告枠は挿入できるが、本文の行末変換に旧ブロックや引用の記法はない [種類](../../../web/src/reader/types.ts#L96) [変換](../../../web/src/editor/editorInput.ts#L40) | 部分実装 | 中、記法の境界に依存 → ③ 取込時の判定 |
| テンプレートの表示 | HEEx の断片をエスケープしてコードで表示 `crates/sousarc-document/src/document/tests.rs:1484` | 一般のコードとして文字を表示できる。専用の自動識別は未確認 [コード](../../../web/src/reader/DocumentBlocks.tsx#L47) | 代替済み | 小、原文の保持に依存 → ① 実行しないことを確認 |
| 折り畳み | 表題、初期開閉を補完から指定 `tests/browser/markdown-collapse-completion.spec.js:42` | 挿入した枠の設定を変更して開閉 [編集](../../../web/tests/e2e/v7-editor.spec.ts#L396) [初期値](../../../web/src/reader/DocumentBlocks.tsx#L148) | 実装済み | 小、入れ子に依存 → ① 再読込 |
| 演出用パスワード | 平文の合言葉で折り畳みを開示 `crates/sousarc-document/src/document/collapse.rs:19` | 表題と初期状態のみ。旧機能も認可には使えない [折り畳み](../../../web/src/reader/types.ts#L148) | 未実装 | 中、公開時の見せ方に依存 → ④ 演出の要否 |
| コードブロック | 言語付きフェンスで記載 `crates/sousarc-document/src/document/tests.rs:1313` | 言語選択、字下げ、履歴、IME 中の Tab に対応 [操作](../../../web/tests/e2e/code-block.spec.ts#L165) [履歴](../../../web/tests/e2e/editor.spec.ts#L1547) | 実装済み | 小、言語設定に依存 → ① 空白の維持 |
| 脚注の定義と参照 | 名前付き注を再参照し、行内注と初出順で番号付け `crates/sousarc-document/src/document/tests.rs:1367` `crates/sousarc-document/src/document/tests.rs:1448` | 本文の行内型に注の参照、ルートに定義一覧がない [本文](../../../crates/ssdf/src/document.rs#L48) [行内](../../../crates/ssdf/src/document.rs#L420) | 未実装 | 大、複数の参照元と採番に依存 → ② 注の識別子 |
| 脚注の移動・検索 | 注から戻り、注内の表・リストを索引化 `crates/sousarc-document/src/document/render.rs:511` `crates/sousarc-document/src/document/tests.rs:1388` | 通常の節・表の描画と検索のみ。注専用の往復は未確認 [描画](../../../web/src/reader/DocumentBlocks.tsx#L128) [検索](../../../web/src/reader/types.ts#L86) | 未実装 | 大、注の保存が前提 → ③ 戻り先と検索範囲 |

## 見出し、リンク、表

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 見出し階層 | 論理階層を保って節を移動、開閉 `tests/browser/document-heading-styles.spec.js:42` `crates/sousarc-document/src/document/tests.rs:393` | H1〜H6 を節として保存、本文を開閉。見出し自体は文字列 [構造](../../../web/src/reader/types.ts#L115) [表示](../../../web/src/reader/DocumentBlocks.tsx#L131) | 実装済み | 小、節キーに依存 → ① 同名の節 |
| 本棚のアウトライン | 本棚で見出しを開き、編集中の位置へ飛ぶ `tests/browser/bookshelf-heading-outline.spec.js:761` | リンク先選択には見出しツリーがある。本棚の常設アウトラインは未確認 [選択](../../../web/src/editor/LinkOutline.tsx#L111) [本棚](../../../web/src/reader/Navigation.tsx#L155) | 部分実装 | 中、節一覧に依存 → ② 読み書き双方の移動 |
| 内部リンク | Book・Page・Tag とアンカーをリンク `crates/sousarc-document/src/document/tests.rs:889` `crates/sousarc-document/src/document/tests.rs:939` | 文書と見出しをコピー、貼付、移動。内部形式は sarcdoc と節キー [操作](../../../web/tests/e2e/document-links.spec.ts#L192) [形式](../../../web/src/reader/documentLink.ts#L1) | 代替済み | 中、旧 URI の対応に依存 → ① 変換表 |
| 検索補完 | 文字抜けでも候補を探し、節を絞る `tests/browser/markdown-directive-completion.spec.js:334` `tests/browser/markdown-link-outline.spec.js:7` | 内部リンク検索で文書・節と検索方式を選ぶ。旧入力中の候補順位は未確認 [挿入](../../../web/tests/e2e/link-picker.spec.ts#L28) [切替](../../../web/tests/e2e/link-picker.spec.ts#L210) | 代替済み | 小、検索設定に依存 → ② 類似候補の確認 |
| 外部リンクと Wiki 記法 | 通常、参照定義、自動、Wiki 形式を識別 `crates/sousarc-document/src/document/markdown.rs:44` `crates/sousarc-document/src/document/tests.rs:1466` | HTTP(S) と URL 貼付を扱う。旧 Wiki 記法や定義の原形は保持しない [判定](../../../web/src/reader/documentLink.ts#L17) [貼付](../../../web/tests/e2e/link-paste.spec.ts#L18) | 部分実装 | 中、許可 URL に依存 → ① ラベル保存 |
| リンク先のプレビュー | 参照元の上で Ctrl を押して内容を確認 `tests/browser/document-directives.spec.js:241` `tests/browser/document-languages.spec.js:364` | 通常リンクはそのまま移動し、原稿の概要は別途プレビューできる。Ctrl で参照先を読む経路は未確認 [操作](../../../web/src/reader/DocumentBlocks.tsx#L23) [概要](../../../web/src/editor/DescriptionFields.tsx#L89) | 未実装 | 中、閲覧権限と版に依存 → ② 遷移前の確認 |
| リンク切れ修復 | Book 全体を診断し、該当箇所へ移動 `tests/browser/export-relations.spec.js:603` | [形式不正は個別修復](../../../web/tests/e2e/link-picker.spec.ts#L210)。[Book の参照検査](../../../crates/documents/src/api/reference_health/scan.rs#L209)は通常リンクの宛先を点検しない。節を段落に戻すと、[旧リンクで消失を通知](../../implement/verification.md#anchor-navigation) | 部分実装 | 中、移動先の種類と権限に依存 → ② [通常リンクの一括点検](remaining.md#通常リンクの移動と一括点検) |
| 表の作成・行列操作 | 右クリックで表作成、行列の挿入・削除・コピー `sousarc-static-doc/portal/visual-editor-menu.js:23` | 挿入と編集タブ、別文書への行の挿入・取消がある [挿入](../../../web/src/editor/toolbarTabs.json#L34) [行コピー](../../../web/tests/e2e/editor.spec.ts#L2013) | 実装済み | 小、列数に依存 → ① 異幅表 |
| 見出し行と非表示 | ヘッダなしと値を隠す指定を使い分ける `tests/browser/markdown-tables.spec.js:68` | 先頭行・先頭列・なし。値を隠して残す設定はない [設定](../../../web/src/reader/types.ts#L122) [編集](../../../web/tests/e2e/editor.spec.ts#L1192) | 部分実装 | 中、隠した値の扱いに依存 → ① 漏出防止 |
| 結合と解除 | 縦横に結合し、不正形を診断 `crates/sousarc-document/src/document/table/tests.rs:29` `tests/browser/markdown-tables.spec.js:78` | 結合・解除、警告、HTML 表貼付、代表値保護に対応 [結合](../../../web/tests/e2e/editor.spec.ts#L1192) [貼付](../../../web/tests/e2e/editor.spec.ts#L1272) | 実装済み | 小、代表セルに依存 → ① 不正形の確認 |
| 幅、高さ、揃え | 列揃え、折返し、縦横のはみ出しを指定 `tests/browser/markdown-tables.spec.js:31` `tests/browser/markdown-tables.spec.js:49` | 表はフォーカス可能な領域に表示。保存設定はヘッダ方向のみ [領域](../../../web/src/reader/DocumentBlocks.tsx#L106) [設定](../../../crates/ssdf/src/document/table.rs#L70) | 部分実装 | 中、表示幅と保存型に依存 → ③ 表示設定 |
| 表名と説明 | 先頭セルの設定で表名を付ける `tests/browser/markdown-directive-completion.spec.js:697` | 表の ID、表示名、説明を編集し表題と連動 [保存](../../../web/tests/e2e/table-v9.spec.ts#L87) [保存型](../../../crates/ssdf/src/document/table.rs#L43) | 代替済み | 中、名前重複に依存 → ① ID 割当 |
| セル内編集 | セルに直接入力し、装飾を保持 `tests/browser/markdown-editor-visual.spec.js:143` `crates/sousarc-document/src/document/table/tests.rs:184` | 範囲の文字にリンクを付け、改行やインライン画像を保存 [範囲](../../../web/tests/e2e/editor.spec.ts#L1302) [画像](../../../web/tests/e2e/table-v9.spec.ts#L208) | 実装済み | 小、行内列に依存 → ① 空セルと複合装飾 |
| 値だけのコピーと貼付 | 表の切り取り、貼り付け、値のコピーを使い分ける `sousarc-static-doc/portal/visual-editor-menu.js:19` | [通常コピー](../../../web/src/editor/functionClipboard.ts#L33)は式の表示結果を渡す。旧版の式・値の選択（`sousarc-static-doc/portal/markdown-editor/prosemirror-tables.js:195-211`）はない。[貼付と削除時に式の消失を確認](../../../web/tests/e2e/function-cells.spec.ts#L212) | 部分実装 | 中、参照先の引継ぎに依存 → ② 明示的な式の一括貼付の要否 |
| 表のキーボード操作 | 長い表で左右へスクロール `tests/browser/markdown-tables.spec.js:31` | 閲覧領域にフォーカスでき、編集中は Tab で結合セルを一度ずつ通過 [領域](../../../web/src/reader/DocumentBlocks.tsx#L109) [編集](../../../web/tests/e2e/editor-tab.spec.ts#L59) | 部分実装 | 小、閲覧時のキー動作に依存 → ② 横長表を確認 |
| 行へのリンク | 表の行をリンクしてプレビュー、移動 `tests/browser/workspace.spec.js:1559` | 節・表のアンカーを保持。閲覧時の行にはリンク用の ID がなく、旧行への移動は未確認 [出力](../../../crates/ssdf/src/document/v9_tests.rs#L51) [行](../../../web/src/reader/DocumentBlocks.tsx#L87) | 部分実装 | 中、行の同一性に依存 → ② 行キーの公開範囲 |

## 参照、再利用、計算

判定は現行実装を対象とする。移行案では、旧 Markdown の構文をそのまま実行しない。参照の設計は [参照タブと更新の扱い](references.md)、計算の設計は [関数セルと旧構文の移行](functions.md) に分ける。

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 本文中の旧式 | 予約した二重波括弧を解析し、コードや予約外は原文表示 `crates/sousarc-document/src/document/tests.rs:52` `crates/sousarc-document/src/document/tests.rs:182` | 行末変換と通常文字の描画に式実行はない [入力](../../../web/src/editor/editorInput.ts#L29) [表示](../../../web/src/reader/DocumentBlocks.tsx#L46) | 移行対象外 | 小、原文保持に依存 → ① 非実行の試験 |
| 輸出 | 選択文字に名前を付け取消・再実行 `tests/browser/markdown-directive-completion.spec.js:51` | [追加・改名・解除](../../../web/tests/e2e/reference-editor.spec.ts#L56)。ブロックに加え[段落・通常セルの文字範囲](../../../web/tests/editor-reference-v13.test.ts#L187)、行・矩形・実セル、[本文関数の出力1件](../../../web/tests/e2e/body-functions.spec.ts#L163)を指定できる | 実装済み | 小、[端点消失後の修復と Undo](../../../web/tests/editor-reference-v13.test.ts#L218)を回帰確認 |
| 輸入 | reference の候補から輸出を選んで表示 `tests/browser/document-directives.spec.js:11` `crates/sousarc-document/src/document/tests.rs:13` | [文書と輸出 ID で追従](../../../web/tests/e2e/document-references.spec.ts#L59)。[段落と通常セルへの挿入・再計算](../../../web/tests/e2e/reference-partial.spec.ts#L28)とブロック挿入。[数値は文中、箇条書きはブロックで輸入](../../../web/tests/e2e/body-functions.spec.ts#L239)できる。元を削除すると同名の別定義には接続しない | 実装済み | 小、出力の種類が変わったときの[修復](../../../web/tests/e2e/reference-picker.spec.ts#L155)を回帰確認 |
| 取寄に近い操作 | 指定文書をスニペットで掲載。任意の非輸出範囲の同一性維持は旧ディレクティブで未確認 `crates/sousarc-document/src/document/expression.rs:45` | [原文からブロックを選択](../../../web/tests/e2e/reference-editor.spec.ts#L131)。行・矩形・実セルや[通常セル内の一部](../../../web/tests/e2e/reference-partial.spec.ts#L163)も指定。元文書を変更しない。[関数を含む範囲は指定でき、出力キーの直接指定は不可](verification.md#部分参照と式の対応範囲) | 実装済み | 中、曖昧な範囲の再選択と[同梱転送](../../../web/tests/e2e/document-transfer.spec.ts#L448)を回帰確認 |
| スニペット | 最大行数、改行、見出し表示を選択して独立挿入 `tests/browser/document-directives.spec.js:191` | [抜粋条件](../../../web/src/editor/ReferenceDialog.tsx#L71)と出典付きの表示。文書全体・見出し・節を抜粋。個別対象は見出し・表・[表の行](../../../web/tests/e2e/reference-picker.spec.ts#L171) | 実装済み | 小、[表示外の列の扱い](../../../crates/ssdf/src/document/resolution/tests/partial.rs#L545)を回帰確認 |
| 目次の埋込 | 対象と初期展開を指定して再編集 `tests/browser/markdown-directive-completion.spec.js:403` | [編集中の自文書](../../../web/tests/e2e/reference-editor.spec.ts#L111)・[別文書](../../../web/tests/e2e/document-references.spec.ts#L202)の目次を初期展開レベル付きで挿入・再編集 | 実装済み | 旧形式の自動変換は別途検討 |
| 逆参照 | 輸出を参照した文書を一覧から開く `tests/browser/export-relations.spec.js:64` | [輸出別の文書数と挿入数](../../../web/tests/e2e/reference-partial.spec.ts#L81)を区別し、[保存済み原文の各利用箇所へ移動](../../../web/tests/e2e/reference-partial.spec.ts#L129)。取寄は別枠 | 実装済み | 中、別の Book にまたがる[可視範囲とページ分割](../../../crates/documents/src/api/reference_usages/tests.rs#L477)を回帰確認 |
| 計算セルの編集 | 計算結果と原文を切り替え、未保存の変更を反映 `tests/browser/markdown-editor-visual.spec.js:39` | [通常・関数の切替と原文復帰](../../../web/src/editor/functionCells.ts#L24)、[下書き・保存・再表示](../../../web/tests/e2e/function-cells.spec.ts#L127)が可能 | 実装済み | 小、式の保持に依存 → ① 置換・履歴・再表示の回帰確認 |
| 現在位置・セル参照 | 行列番号、見出し、相対・絶対位置、見出し名で値を参照 `crates/sousarc-document/src/document/expression.rs:64` `tests/browser/markdown-directive-completion.spec.js:234` | [位置・行列数・絶対・相対・見出し](../../../crates/ssdf/src/document/formula/parser.rs#L451)と [`tblasrowhead` 相当の先頭データ列の一意検索](../../../crates/ssdf/tests/table_functions.rs#L74)に対応 | 実装済み | 見出しの向きとデータ番号を確かめて移す |
| 名前付き表・パス | UUID やパスで別文書の表を指定 `tests/browser/markdown-directive-completion.spec.js:589` `tests/browser/document-directives.spec.js:504` | [文書内の別表](../../../web/tests/e2e/function-cells.spec.ts#L127)はキーで指定し改名に追従。別文書の表全体も輸入・取寄でき、[元の文書で計算](../../../crates/ssdf/src/document/resolution/tests.rs#L236)する。[表指定](../../../crates/ssdf/src/document/formula/parser.rs#L404)に別文書 ID は渡せず、パスを UUID に変換する式もない | 部分実装 | 大、元文書の認可・版・循環に依存 → ③ [通常セルを経由](verification.md#別文書の値を検索条件にする)できない表の直接指定の採否 |
| 表の検索式 | 見出しや方向、前方一致、未一致時の値を指定 `tests/browser/document-directives.spec.js:505` `tests/browser/markdown-directive-completion.spec.js:634` | [行・列の検索](../../../web/tests/e2e/table-functions.spec.ts#L44)、完全一致と前方一致、先頭と一意、差分と未一致時の代替式。新版は[範囲集計6種](../../../web/tests/e2e/table-functions.spec.ts#L157)も使える | 部分実装 | 中、旧正規表現（A3）と先頭行見出しを保って行名で列を探す指定（A4） → ② [12例の判定](verification.md#引き継ぎ時の再確認) |

**実装済みの境界**　WYSIWYG で明示した関数セルと本文関数が計算対象。`cell_ref(self, 0, 1).inner()` は見出しを除いた1行目2列目のインライン列を装飾・リンク・画像ごと返す。位置は0始まり。相対指定、文字列化・数値化、行列数、四則・剰余も[式言語1](../../implement/function-cells.md#言語バージョン1)で利用できる。v14 では[本文の出力を関数セルで再利用](../../implement/body-functions.md)できる。

**表関数の追加による判定**　[式言語2](../../implement/table-functions.md)の追加で「現在位置・セル参照」は部分実装から実装済み、「表の検索式」は未実装から部分実装に移った。旧版のセル内で現在列の値を返す `tblasrowhead` と、2行を名前で指定して列を探す `tbllookup` は[異なる操作](functions.md#旧版の列検索で行名を使う場合)。新しい範囲集計は旧版の比較項目に加算していない。

**参照の境界**　[部分参照](remaining.md#d-の範囲ごとの判断)を含めて、通常閲覧はブラウザーの WASM、[展開検索・REST・MCP の閲覧形式](runtime.md#閲覧と検索の既定値)はサーバーの Rust が解決する。参照元と健全性の照会は Web 専用。逆参照は輸出を使う位置への移動で判定し、[通常リンクの点検](verification.md#通常リンクと参照の点検範囲)や旧版の言語別の修復は含めない。表の行を抜粋できるようになったが、スニペットの判定は従来から実装済み。

## 本棚、文書種別、タグ、作業画面

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 作業単位と新規作成 | 本棚やメニューから Book、Page を作成 `tests/browser/workspace.spec.js:234` `tests/browser/workspace.spec.js:69` | 空のツリーで WorkShop、Book、子 Page を順に作れる [初期作成](../../../web/tests/e2e/library-menu.spec.ts#L202) [追加](../../../web/tests/e2e/editor.spec.ts#L114) | 実装済み | 小、親 ID に依存 → ① 初回操作 |
| 本棚の表示 | 枝の開閉を記憶し、統計・コンパクト表示を利用 `tests/browser/bookshelf-disclosure.spec.js:56` `tests/browser/workspace.spec.js:433` `tests/browser/workspace.spec.js:234` | 枝の開閉と範囲選択はある。旧統計と表示切替はナビで未確認 [操作](../../../web/src/reader/Navigation.tsx#L92) [開閉](../../../web/src/reader/Navigation.tsx#L139) | 部分実装 | 小、集計範囲に依存 → ② 表示項目を選別 |
| 並べ替え | 本棚や本文の一覧をポインターとキーで移動 `tests/browser/workspace.spec.js:3095` | 複数選択、キー移動、並べ替え保存と競合処理に対応 [複数](../../../web/tests/e2e/tree-move.spec.ts#L133) [競合](../../../web/tests/e2e/editor.spec.ts#L249) | 実装済み | 小、順序の版に依存 → ① 同時操作 |
| 移動と複製 | 文書を貼り付け、本棚と表示を更新 `tests/browser/workspace.spec.js:4011` | 別 Book へ枝を移し、別 WorkShop へ複製。衝突時は一括中止 [衝突](../../../web/tests/e2e/tree-move.spec.ts#L147) [複製](../../../web/tests/e2e/library-menu.spec.ts#L96) | 実装済み | 小、子孫 ID と付与タグに依存 → ① 再送 |
| 削除と復元 | 開いている Page や配下の枝を削除 `tests/browser/workspace.spec.js:960` `crates/sousarc-workspace-service/src/tests.rs:992` | 削除対象を確認し削除済み一覧から復元。復元は新版で確認 [確認](../../../web/tests/e2e/reader-actions.spec.ts#L252) [復元](../../../web/tests/e2e/library-menu.spec.ts#L149) | 実装済み | 小、削除印に依存 → ① 子孫の復元 |
| パンくず、子、関連文書 | 親と子の表示をたどり、一覧から開く `tests/browser/workspace.spec.js:1977` `tests/browser/workspace.spec.js:2308` `tests/browser/tab-split.spec.js:141` | 親・タグへの移動と子ページ・関連文書の 3 形式の一覧 [移動](../../../web/tests/e2e/ui.spec.ts#L233) [子](../../../web/tests/e2e/document-collection.spec.ts#L12) [関連](../../../web/tests/e2e/document-collection.spec.ts#L119) | 実装済み | 小、ペイン表示に依存 → ② 狭幅 |
| 発見経路の制御 | 本棚、子、タグ一覧から隠し検索には残す `tests/browser/workspace.spec.js:74` | 文書ヘッダーと一覧型に該当フラグなし [項目](../../../web/src/reader/types.ts#L10) [ヘッダー](../../../web/src/reader/types.ts#L25) | 未実装 | 中、検索と表示の分離が前提 → ③ 個別設定 |
| タグ作成・付与 | Book・Page の選択欄で検索・作成、未保存 Book とまとめて保存 `tests/browser/tag-scopes.spec.js:20` `tests/browser/tag-scopes.spec.js:104` | 付与可能な範囲で検索し作成。未保存 Book と同時確定する導線は未確認 [選択](../../../web/tests/e2e/editor.spec.ts#L2336) [候補](../../../web/tests/e2e/editor-tag-search.spec.ts#L52) | 部分実装 | 中、新規 Book の確定に依存 → ② まとめて作成 |
| タグ本文・範囲 | Local Tag の本文を編集し範囲を変更、Local Beta は Global 公開を隠す `tests/browser/document-languages.spec.js:313` `tests/browser/tag-scopes.spec.js:206` | Book・WorkShop Local の本文を保存、Global は保護し複製可能。User Local とは範囲が異なる [編集](../../../web/tests/e2e/editor.spec.ts#L391) [保護](../../../web/tests/e2e/editor.spec.ts#L422) [複製](../../../web/tests/e2e/library-menu.spec.ts#L300) | 代替済み | 中、所有者と共有範囲に依存 → ① 変換先の選択 |
| タグ範囲の変更 | Global の一覧取得と範囲変更の事前確認・適用を API で分ける `sousarc-server/src/web/tag_api.rs:26` | 転送先で範囲を変更し、Global は Local に複製できる。既存タグのその場での昇格は未確認 [転送](../../../web/tests/e2e/document-transfer.spec.ts#L217) [複製](../../../web/tests/e2e/library-menu.spec.ts#L300) | 部分実装 | 中、既存の付与関係に依存 → ③ 変更の影響を表示 |
| タブ・分割・復元 | タブを分割し、位置と比率を保存 `tests/browser/tab-split.spec.js:410` `tests/browser/tab-split.spec.js:639` | 四辺分割、タッチ移動、同一利用者の復元に対応 [移動](../../../web/tests/e2e/ui.spec.ts#L635) [分割](../../../web/tests/e2e/ui.spec.ts#L687) [復元](../../../web/tests/e2e/ui.spec.ts#L371) | 実装済み | 小、画面幅に依存 → ② 狭幅で復元 |
| 設定と小窓 | 設定ツリーの下書き、適用、ツールの切離し `tests/browser/settings-tree.spec.js:14` `tests/browser/tab-split.spec.js:956` | 設定項目を移動して入力を保持。背景を編集できる小窓あり、全ツールのタブ化は未確認 [設定](../../../web/tests/e2e/options.spec.ts#L193) [小窓](../../../web/tests/e2e/window-widget.spec.ts#L34) | 部分実装 | 中、フォーカスと保存に依存 → ③ 共通化 |
| 辞書項目 | Book を選び読みを入力し、頭文字・Book 別に開く `tests/browser/workspace.spec.js:1279` `sousarc-static-doc/portal/renderers/workspace.js:347` `sousarc-static-doc/portal/main.js:14179` | 文書種別は Book・Page・Tag。検索用の形態素辞書に執筆用項目を登録する画面はない [種別](../../../web/src/reader/types.ts#L10) [解析用](../../../crates/lindera/src/lib.rs#L61) | 未実装 | 大、項目 ID と読み順に依存 → ③ 辞書の保存先 |
| Story・章 | Story と章を作成し章一覧を開く `tests/browser/workspace.spec.js:2863` `tests/browser/workspace.spec.js:2901` | 文書ツリーに専用種別や章の操作はない [種別](../../../web/src/reader/types.ts#L10) [枝](../../../web/src/reader/Navigation.tsx#L155) | 未実装 | 大、親子関係に依存 → ③ 章構造の保全 |
| Plot・Prod | 章内の Plot と Prod を別々に編集・保存、空の Plot の削除後は章へ戻る `tests/browser/workspace.spec.js:2905` `tests/browser/workspace.spec.js:2923` `tests/browser/workspace.spec.js:1052` | Page は編集可能だが対になる原稿や空稿の遷移は未確認 [種別](../../../web/src/reader/types.ts#L10) [編集対象](../../../web/src/reader/types.ts#L166) | 未実装 | 大、章と対の ID に依存 → ③ 相互移動 |
| 関係図 | 対象とフィルターを選んで Mermaid 図を描き、描画を中止 `tests/browser/mermaid-diagram.spec.js:419` `tests/browser/mermaid-diagram.spec.js:1407` | リンクの双方向探索は API にある。web の閲覧・編集に図の生成画面なし [探索](../../../web/tests/e2e/external-api.spec.ts#L761) [画面構成](../../../web/src/reader/Reader.tsx#L499) | 部分実装 | 大、関係データと描画上限に依存 → ③ 絞り込みと出力 |

## 画像と検索

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 画像の登録 | 画像管理から登録し、複数ドロップ時に各説明を入力 `sousarc-static-doc/portal/main.js:15151` `tests/browser/private-asset-descriptions.spec.js:285` | 複数選択とドロップ、進捗、中止、再送に対応 [入力](../../../web/src/images/ImageUpload.tsx#L195) [再試行](../../../web/tests/e2e/images.spec.ts#L358) | 実装済み | 小、容量と再送に依存 → ① 二重計上確認 |
| 画像の管理と権限 | 管理画面で説明を変更し、使用量を見る `tests/browser/private-asset-descriptions.spec.js:225` `tests/browser/private-asset-descriptions.spec.js:318` | 説明、改名、削除、容量上限、他人への配信拒否を確認 [説明](../../../web/src/images/ImageLibraryFields.tsx#L13) [API](../../../web/tests/e2e/image-api.spec.ts#L28) [配信](../../../web/tests/e2e/images.spec.ts#L247) | 実装済み | 小、所有者と版に依存 → ① 競合確認 |
| 挿入と説明 | 画像リンクに共通説明を使い、縮小版を参照 `tests/browser/private-asset-descriptions.spec.js:24` `crates/sousarc-document/src/document/tests.rs:1228` | 共通説明と要素別の説明・Alt を分離し、行内・ブロック切替とビューワを使用 [形式](../../../web/src/images/types.ts#L2) [操作](../../../web/tests/e2e/inline-images.spec.ts#L142) | 代替済み | 中、旧資産 ID と挿入位置に依存 → ① 共通説明を保持 |
| 検索の開始 | 選択語を Ctrl+F で検索、入力に追従 `tests/browser/search-shortcut.spec.js:48` `tests/browser/workspace.spec.js:1132` | ペインから条件を送信して復元。旧ショートカットと自動実行は検索フォームで未確認 [条件](../../../web/tests/e2e/reader-actions.spec.ts#L409) [入力](../../../web/src/reader/SearchForm.tsx#L65) | 部分実装 | 小、IME とフォーカスに依存 → ② 選択語の引継ぎ |
| 方式と対象の指定 | 正規表現、編集距離、BM25、見出し抜粋を使用 `crates/sousarc-search/src/search/tests.rs:406` `crates/sousarc-search/src/search/tests.rs:614` `crates/sousarc-search/src/search/tests.rs:689` `crates/sousarc-search/src/search/tests.rs:153` | 方式・項目・種類と[参照の展開](../../implement/search.md#参照を展開して検索)を指定。全体検索では方式と前処理を制限 [選択肢](../../../web/src/reader/searchSettings.ts#L5) [制限](../../../web/src/reader/searchSettings.ts#L59) | 部分実装 | 中、範囲別の能力に依存 → ② 条件引継ぎ |
| 複数方式の順位 | 自動検索で利用可能な方式を組み合わせ、MCP と得点を共有 `sousarc-server/src/web/tests/automatic_search.rs:58` | 重み、論理条件、周辺関係を指定し、API・委任・閲覧で Book 検索を照合。旧順位の再現は未確認 [条件](../../../web/src/reader/searchTypes.ts#L3) [比較](../../../web/tests/e2e/search-connectors.spec.ts#L4) | 代替済み | 中、正規化と重みに依存 → ② 同一原稿で比較 |
| 形態素解析と除外 | 辞書で分割し、品詞・除外語を設定 `tests/browser/search-settings.spec.js:7` `crates/sousarc-lexicon/src/native.rs:142` | 配備辞書を使いブラウザでも版を確認。利用者ごとの除外設定は検索項目にない [処理](../../../web/src/reader/bookSearch.worker.ts#L32) [項目](../../../web/src/reader/searchSettings.ts#L20) | 部分実装 | 中、辞書の版に依存 → ③ 個人設定 |
| ベクトル検索 | 提供条件に応じ埋め込み先を設定し、キャッシュで探索 `tests/browser/search-settings.spec.js:93` `crates/sousarc-search/src/vector.rs:104` `sousarc-server/src/web/mcp/tests.rs:2129` | 文字 n-gram の頻度ベクトルで類似度を計算。外部モデル設定と意味検索の互換はない [モデル](../../../crates/search/src/lib.rs#L209) [得点](../../../crates/search/src/matching.rs#L358) | 部分実装 | 大、外部送信と再索引に依存 → ④ 提供方式を判断 |
| 検索から本文へ | 該当見出しと抜粋を表示、表・リストの範囲を索引化 `crates/sousarc-document/src/document/tests.rs:757` `crates/sousarc-search/src/search/tests.rs:153` | [展開検索から利用側の挿入位置と元の節へ移動](../../../web/tests/e2e/document-references.spec.ts#L96)。閉じた表や見出しにも移動 [表](../../../web/tests/e2e/table-v9.spec.ts#L357) [節](../../../web/tests/e2e/v7-editor.spec.ts#L108) | 実装済み | 小、アンカーに依存 → ① 折り畳み内 |

## 言語、外観、アドオン、AI

以下の未実装判定では、[アプリの入口](../../../web/src/App.tsx#L5)、[設定項目](../../../web/src/auth/SettingsNavigation.tsx#L3)、[権威サーバーのルート登録](../../../crates/authority/src/main.rs#L230) を起点に、web/src・web/tests と crates の画面、型、ルートを調べた。設定にない項目も文書エディタや閲覧側に独自の入口があるかを照合した。

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 画面言語 | ログイン画面と Portal で日本語を選択し、開いた画面も再表示 `tests/browser/login-i18n.spec.js:28` `tests/browser/i18n.spec.js:316` | 設定ラベルや復旧画面は日本語の固定文言で切替項目は未確認 [設定](../../../web/src/auth/SettingsNavigation.tsx#L3) [復旧](../../../web/src/auth/Account.tsx#L92) | 未実装 | 大、全画面の文言に依存 → ③ 共通辞書 |
| 文書言語 | 同一文書を言語ごとに編集し、分割タブの言語と節を維持 `tests/browser/document-languages.spec.js:5` `tests/browser/document-languages.spec.js:236` | 編集スナップショットと転送内容は本文一組。言語プロファイルは未確認 [編集](../../../web/src/reader/types.ts#L166) [転送](../../../web/src/reader/transferApi.ts#L15) | 未実装 | 大、同一性と版管理に依存 → ① 言語別データの保全 |
| 配色とテーマ | テーマを選択、試写、作成・更新・削除 `tests/browser/theme-preview.spec.js:9` `sousarc-server/src/web/theme_api.rs:76` | 共通の CSS 色変数はある。利用者がテーマを保存・切替する画面は未確認 [変数](../../../web/src/theme.css#L1) [設定](../../../web/src/auth/SettingsNavigation.tsx#L3) | 未実装 | 中、テーマ値の保存に依存 → ③ 切替と試写 |
| 読書時の体裁 | 段落間隔、インデント、ペイン表示やバー倍率を設定 `tests/browser/document-paragraph-styles.spec.js:32` `tests/browser/pane-visibility.spec.js:157` | ナビの開閉・幅調整を確認。本文の組版設定は未確認 [基本値](../../../web/src/theme.css#L15) [幅](../../../web/tests/e2e/ui.spec.ts#L465) | 部分実装 | 中、端末別設定に依存 → ② 読書設定 |
| アドオン一覧と説明 | 認証済み一覧から同梱マニュアルを言語別に読む `tests/browser/addon-settings.spec.js:9` | 設定と閲覧画面にアドオン管理は未確認 [設定](../../../web/src/auth/SettingsNavigation.tsx#L3) [閲覧](../../../web/src/reader/Reader.tsx#L499) | 未実装 | 中、言語と台帳に依存 → ④ 読取画面 |
| アドオン梱包 | 資源を検査して梱包、実行ファイル等は拒否 `crates/sousarc-addon/src/tests.rs:245` `crates/sousarc-addon/src/tests.rs:555` | ビルドと配備の対象に同等のパッケージ検査は未確認 [コマンド](../../../crates/xtask/src/main.rs#L45) | 未実装 | 大、資源制限に依存 → ④ 許可形式 |
| AI 接続設定 | 提供元の資格情報と既定値を管理、モデルを取得 `tests/browser/ai-settings.spec.js:6` `sousarc-server/src/web/chat_api/routes.rs:20` `sousarc-server/src/web/chat_api/routes.rs:164` | 設定はプロフィール・認証・API が中心。AI 接続先設定なし [画面](../../../web/src/auth/SettingsNavigation.tsx#L16) | 未実装 | 大、資格情報の保管と送信同意に依存 → ④ 接続方針 |
| 会話と履歴 | スレッドを作成・更新・削除、送信、過去の会話を検索 `tests/browser/ai-settings.spec.js:272` `sousarc-server/src/web/chat_api/routes.rs:269` `sousarc-server/src/web/chat_api/routes.rs:415` | Reader の画面構成と API 登録に会話処理なし [画面](../../../web/src/reader/Reader.tsx#L499) [登録](../../../crates/authority/src/main.rs#L276) | 未実装 | 大、履歴の所有者と接続先に依存 → ④ 会話の保存 |
| 文脈の選択 | 開いている見出し、画像、関連会話を要求の文脈に使う `sousarc-server/src/web/chat_api/context_builder.rs:154` `sousarc-server/src/web/chat_api/context_builder.rs:370` | 外部利用者向けに節・画像の取得は可能。内蔵チャットへの選択送信は未確認 [構造](../../../web/tests/e2e/document-resources.spec.ts#L90) [権限](../../../web/tests/e2e/document-resources.spec.ts#L232) | 部分実装 | 大、送信範囲と画像権限に依存 → ④ 送信前の確認 |

## 公開、認証、認可

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 公開の切替 | 所有者が公開設定を変更し、文書の再帰適用も扱う `sousarc-server/src/web/visitor/tests.rs:373` `tests/browser/document-settings.spec.js:3` `sousarc-server/src/web/publication_api.rs:42` | 通常の文書は認証を通す。匿名公開へ切り替える設定は未確認 [認証層](../../../crates/authority/src/main.rs#L272) [所有者](../../../web/tests/e2e/editor.spec.ts#L422) | 未実装 | 大、親子と依存先の公開範囲に依存 → ④ 失効を含め設計 |
| 訪問者の閲覧 | 対象の単一利用者サーバーで公開ツリー、文書、見出しを読む。Local Beta では無効 `sousarc-server/src/web/visitor_composition.rs:17` `sousarc-server/src/web/visitor.rs:32` `tests/browser/route-session.spec.js:15` | アカウントを通して Reader を開く。外部連携用の許可は匿名閲覧と別 [入口](../../../web/src/App.tsx#L7) [失効](../../../web/tests/e2e/external-api.spec.ts#L218) | 未実装 | 大、公開判定に依存 → ④ 訪問者用の読取経路 |
| 公開画像と撤回 | 公開参照のある画像だけを配信し、更新後に撤回 `sousarc-server/src/web/visitor/tests.rs:540` | 本人と委任画像の再検査はあるが匿名向けの経路なし [本人](../../../web/tests/e2e/images.spec.ts#L247) [再検査](../../../web/tests/e2e/document-resources.spec.ts#L307) | 部分実装 | 大、公開依存関係に依存 → ④ キャッシュ失効 |
| 公開検索・引用 | 公開 Book の検索や引用解決は旧テスト用ルートのみ。製品の操作には数えない `sousarc-server/src/web/mod.rs:546` `sousarc-server/src/web/public_api.rs:86` `sousarc-server/src/web/tests/public_discovery_languages.rs:9` | 所有文書・権限下の API 検索を確認。匿名横断検索は未確認 [所有者](../../../crates/documents/src/api.rs#L82) [範囲](../../../web/tests/e2e/external-api.spec.ts#L894) | 要確認 | 大、新規提供の可否と開示範囲に依存 → ④ 対象を決定 |
| 登録とログイン | Server の利用者作成とパスワードログイン、旧自己登録ルートはテスト用 `sousarc-server/src/main.rs:604` `sousarc-server/src/web/auth_api.rs:552` | 画面でパスキーまたは ML-DSA-87 鍵ファイルを登録してログイン [パスキー](../../../web/tests/e2e/ui.spec.ts#L120) [鍵](../../../web/tests/e2e/ui.spec.ts#L158) | 代替済み | 大、旧所有者の照合に依存 → ① 再登録と文書の引継ぎ |
| Local の所有者 | インストール単位でパスワード不要の所有者を使い、MCP トークンを管理 `sousarc-server/src/web/installation_api.rs:38` `sousarc-server/src/web/installation_api.rs:704` | アカウント単位に文書を分離。旧 Local の自動セッションは未確認 [所有者](../../../web/src/App.tsx#L7) [隔離](../../../web/tests/e2e/private-library.spec.ts#L183) | 要確認 | 大、旧所有者と新アカウントの関係に依存 → ① 引継ぎ方針 |
| 資格情報の追加と復旧 | 旧ログイン・セッション経路では新版と同じ復旧コード手順を確認できず `sousarc-server/src/web/auth_api.rs:553` | 新版で再認証して鍵を追加、復旧コードと登録時条件に応じたメールで復旧 [追加](../../../web/tests/e2e/options.spec.ts#L124) [条件](../../../web/tests/e2e/email-delivery.spec.ts#L184) [再開](../../../web/tests/e2e/recovery-resume.spec.ts#L64) | 実装済み | 小、メール設定に依存 → ① 復旧経路の確認 |
| プロフィールとセッション | 表示情報の更新、タブ名の変更、同時数管理、個別失効 `sousarc-server/src/web/auth_api.rs:212` `tests/browser/client-sessions.spec.js:44` `tests/browser/client-sessions.spec.js:66` | 表示名の保存とタブ復帰時の本人確認あり。旧タブ管理一覧の同等機能は未確認 [表示名](../../../web/tests/e2e/options.spec.ts#L29) [復帰](../../../web/tests/e2e/recovery-resume.spec.ts#L109) | 部分実装 | 中、ログインとタブの対応に依存 → ③ 端末管理 |

## 外部 REST と MCP

ここでの「公開 API」は外部クライアント向けの入口を指す。操作には該当する権限が必要で、上表の訪問者向け公開とは分けて扱う。

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 権限とトークン | 共通の既定権限とトークン別の継承を設定 `tests/browser/api-permissions.spec.js:25` `sousarc-server/src/web/api_permissions.rs:136` | 範囲を選び PAT を発行・再発行・失効。[一括出力の許可は再発行せず変更できる](../../../web/tests/e2e/batch-export-permissions.spec.ts#L8)。旧既定値の継承は未確認 [発行](../../../web/tests/e2e/external-api-options.spec.ts#L20) [再発行](../../../web/tests/e2e/account-integrations.spec.ts#L116) | 部分実装 | 中、対象範囲の対応に依存 → ① 再認可 |
| OAuth 連携 | 同意、トークン更新、失効、対象の照合を試験 `sousarc-server/src/web/oauth/tests.rs:398` | CIMD の戻り先を検査し、同意・更新・解除を行う。一括取得は[読取りと追加の同意が必要](../../../crates/auth/src/oauth/tests.rs#L1328) [拒否](../../../web/tests/e2e/oauth-cimd.spec.ts#L21) [更新](../../../web/tests/e2e/oauth-cimd.spec.ts#L44) [解除](../../../web/tests/e2e/external-api-options.spec.ts#L502) | 実装済み | 中、クライアント設定に依存 → ① 配備先で再接続 |
| 外部読取と表現形式 | 検索、項目、文書、一覧、隣接、探索を JSON と MessagePack で呼出 `sousarc-server/src/web/external_api/tests.rs:177` | SSDF の MessagePack、メタデータ JSON、[節やノードの構造](../../../crates/content/src/external.rs#L532)を取得できる。[閲覧形式](../../../crates/content/src/external/resolution.rs#L8)は文書・節・ノードの式と参照を既定で展開する。旧6操作の経路・形式の互換性は未確認 | 代替済み | 中、呼出側の形式に依存 → ② 変換例 |
| 周辺関係の追跡 | neighbors、traverse で関係をたどる `sousarc-server/src/web/external_api/tests.rs:189` | REST・MCP で双方向リンクをたどり、距離指定と権限外の中継除外が可能。輸出の利用箇所は対象外 [探索](../../../web/tests/e2e/external-api.spec.ts#L761) [制限](../../../web/tests/e2e/external-api.spec.ts#L894) | 実装済み | 小、許可範囲に依存 → ① 境界確認 |
| API の検証画面 | 実リクエストの送信と中止、資格情報の消去 `tests/browser/external-api.spec.js:7` `tests/browser/external-api.spec.js:84` | [HTTP](../../../web/tests/e2e/external-api-options.spec.ts#L178) と [MCP](../../../web/tests/e2e/external-api-options.spec.ts#L337) を画面で検証し、発行した PAT を引き継げる。[一括取得の許可を切り替えて同じ PAT で再試行](../../../web/tests/e2e/batch-export-permissions.spec.ts#L48)できる | 実装済み | 小、検証方式に依存 → ② 接続例 |
| 外部からの編集 | 旧外部 API の 6 読取操作に書込は含まれない `sousarc-server/src/web/external_api/tests.rs:177` | 新版の REST で Page 作成、更新、ノード編集と再送。MCP への同じ書込権限は前提にしない [REST](../../../web/tests/e2e/external-api.spec.ts#L343) [ツール](../../../crates/content/src/mcp/schema.rs#L175) | 実装済み | 小、版と再送に依存 → ① 重複適用の確認 |
| MCP の接続と委任 | セッションを初期化し一覧を取得、失効した資格情報を拒否 `sousarc-server/src/web/mcp/tests.rs:710` `sousarc-server/src/web/mcp/tests.rs:2380` | 2 版で初期化、PAT ごとにツールを限定。従来の Book 検索委任は検索のみ [初期化](../../../web/tests/e2e/mcp-functional.spec.ts#L22) [委任](../../../web/tests/e2e/external-api.spec.ts#L503) | 代替済み | 中、認証方式に依存 → ② ツール再取得 |
| MCP の文書読取 | 項目・文書・一覧、条件付きの snippet を取得 `crates/sousarc-mcp/src/tool_catalog.rs:161` `sousarc-server/src/web/mcp/tests.rs:1848` | [文書・節・ノード](../../../crates/content/src/mcp/schema.rs#L175)の取得、見出し索引、[`get_documents` での一括取得](../../../crates/content/src/mcp/schema.rs#L83)に対応。閲覧は既定で展開し、検索の既定は原文。旧 snippet ツールの直接互換はない | 代替済み | 中、呼出規約に依存 → ② 対応表 |
| MCP の画像 | private asset の原本・縮小版を取得、利用者別に隔離 `sousarc-server/src/web/mcp/tests.rs:1245` `sousarc-server/src/web/mcp/tests.rs:1452` | 画像権限付き PAT で取得。応答上限超過時に縮小版と別認可の REST を案内 [認可](../../../web/tests/e2e/document-resources.spec.ts#L232) [上限](../../../web/tests/e2e/document-resources.spec.ts#L375) | 実装済み | 小、参照位置と容量に依存 → ① 失効確認 |
| MCP の会話・画像検索 | chat_search で会話を絞り、asset_search で画像を検索 `crates/sousarc-mcp/src/tests.rs:2908` `crates/sousarc-mcp/src/tests/asset_languages.rs:12` `sousarc-server/src/web/mcp/tests.rs:2494` | 文書の search と画像取得を確認。独立した会話・資産の検索ツールは一覧にない [一覧](../../../crates/content/src/mcp/schema.rs#L191) | 未実装 | 大、履歴と資産の索引に依存 → ④ 採用判断 |
| 外部の閲覧位置 | 旧 MCP で通信セッションを管理 `sousarc-server/src/web/mcp/tests.rs:2241` | 新版ではさらに PAT 内に複数の現在地、履歴、検索範囲を保持し、失効で遮断 [現在地](../../../web/tests/e2e/browsing.spec.ts#L186) [隔離](../../../web/tests/e2e/browsing.spec.ts#L306) | 実装済み | 小、有効期限に依存 → ② 通信セッションとの違いを案内 |

## 転送、統合、外部出力

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| Book の持ち出し | SARCBook を書き出し、言語別差分を確認して統合 `tests/browser/material-transfer.spec.js:312` `crates/sousarc-transfer/src/model.rs:70` `crates/sousarc-transfer/src/archive.rs:444` | 同じ拡張子でも [先頭の識別子](../../../crates/document-archive/src/codec.rs#L53) は `SARCDOC` と NUL で、旧 ZIP を拒否。別 WorkShop の変更を統合 [拡張子](../../../web/src/reader/transfer.ts#L7) [形式](../../../web/src/reader/TransferDialog.tsx#L55) [往復](../../../web/tests/e2e/document-transfer.spec.ts#L171) [拒否](../../../web/tests/e2e/document-transfer.spec.ts#L285) | 代替済み | 大、旧形式と言語に依存 → ① 変換経路を分離 |
| Page とタグの転送 | Page 配下を一括で Book または Page に取り込む `tests/browser/material-transfer.spec.js:614` | Page と子孫、単独 Tag を扱い、WorkShop タグを除外・変換・反映 [範囲](../../../web/tests/e2e/document-transfer.spec.ts#L217) [単独](../../../web/tests/e2e/document-transfer.spec.ts#L259) | 実装済み | 中、親とタグの範囲に依存 → ① 範囲変更を確認 |
| 依存先の付替え | 転送時にタグや Story の識別子を付け替える `crates/sousarc-workspace-merge/src/rewrite.rs:211` `crates/sousarc-workspace-merge/src/rewrite.rs:223` | リンク・タグを両方向に対応付け、画像原本を別所有者へ転送。[同梱した参照先の文書 ID を変更](../../../crates/ssdf/src/document/reference.rs#L353)し、[適用後に再取得](../../../web/tests/e2e/document-transfer.spec.ts#L403)。Story の対応なし [リンク](../../../crates/documents/src/tests_portable.rs#L316) [画像](../../../web/tests/e2e/document-transfer.spec.ts#L312) | 部分実装 | 大、未対応種別に依存 → ① 変換不能一覧 |
| 統合の事前確認 | 重複アンカーの位置を提示し、曖昧なら修復を止める `tests/browser/material-transfer.spec.js:15` `tests/browser/material-transfer.spec.js:226` | 同名時の選択、競合の差分、古いプランの拒否あり。[輸出定義と範囲の検査](../../../crates/documents/src/tests_portable/body.rs#L415)もある。旧アンカー専用修復は未確認 [同名](../../../web/tests/e2e/document-transfer.spec.ts#L358) [差分](../../../web/src/reader/transferApi.ts#L21) [拒否](../../../crates/documents/src/tests_portable.rs#L168) | 部分実装 | 中、来歴とキーに依存 → ① 曖昧な移行の中断 |
| Markdown 出力 | CommonMark・Comrak・SousARC 拡張を選んで束で出力 `sousarc-server/src/web/transfer_api/export.rs:1378` `crates/sousarc-transfer/src/markdown.rs:44` | [Web の ZIP](../../../web/tests/e2e/document-export.spec.ts#L59) と [REST・MCP の一括取得](../../../web/tests/e2e/external-api.spec.ts#L1338)で解決済み・原文を選べる。旧 3 形式の切り替えは未対応。復元用の転送は SSDF | 部分実装 | 大、未対応要素の代替表現に依存 → ③ 旧3形式の互換範囲を決める |
| オフライン HTML | Book をブラウザでたどれる一式に出力 `tests/browser/material-transfer.spec.js:724` `crates/sousarc-transfer/src/html.rs:1495` | [文書・節・ノード単位の HTML](../../../crates/content/src/external/tests/resolution/selection.rs#L145)で参照と式を反映できる。[一括出力](../../../crates/documents/src/external/batch/output.rs#L60)は Markdown。画像・ナビを同梱する閲覧一式は未対応 | 部分実装 | 大、依存先の権限と同梱に依存 → ③ オフライン出力 |

## 配布、ライセンス、運用、ネイティブ版

未実装の範囲は crates 配下のサーバー、[配備コマンド](../../../crates/xtask/src/main.rs#L45)、[権威サーバーの操作](../../../crates/authority/src/main.rs#L39)、web とそのテスト。リポジトリ外での配布・運用の有無は判定に含めない。

| 操作 | v0.2 の使い方と根拠 | v0.3 の到達点と差 | 判定 | 残りの難易度・依存 → 候補順 |
|---|---|---|---|---|
| 構築と配備 | Linux サービス用パッケージを作成し検査 `xtask/src/release/server_package.rs:410` | 権威と配信、Web・WASM のビルド・準備・配備を分ける。旧 deb の配布互換は未確認 [構築](../../../crates/xtask/src/main.rs#L45) [準備](../../../crates/xtask/tests/update.rs#L373) | 代替済み | 中、配備先の構成に依存 → ④ 配布単位 |
| 署名と更新 | 署名を検証し、検証済み候補を再利用、失敗時に復旧 `xtask/src/release/signing.rs:160` `crates/sousarc-update/src/tests.rs:146` `crates/sousarc-update/src/tests.rs:1536` | 配備物の署名、鍵と状態の保持、失敗時のファイル復元を確認。端末用更新とは別 [署名](../../../crates/layout/src/signature.rs#L25) [更新](../../../crates/xtask/tests/update.rs#L55) [復元](../../../crates/installer/src/distribution/transaction.rs#L299) | 実装済み | 中、鍵と更新単位に依存 → ① 失敗時の回帰 |
| 依存物の開示 | サーバー用と Native 用の SBOM を生成 `xtask/src/release/sbom.rs:142` `xtask/src/release/sbom.rs:200` | 辞書 WASM のライセンス同梱確認あり。製品全体の SBOM 生成は未確認 [個別確認](../../../crates/xtask/src/compile/standalone.rs#L279) | 要確認 | 中、製品別の対象に依存 → ④ 配布前検査 |
| 利用ライセンス | ライセンスの発行・検証、取込、アカウント同期、キー適用 `crates/sousarc-license-issuer/src/tests.rs:62` `sousarc-server/src/main.rs:748` `sousarc-server/src/web/license_account_api.rs:262` `tests/browser/account-menu.spec.js:408` | 配備物の検証はあるが、利用資格の発行・適用画面やコマンドなし [配備検証](../../../crates/xtask/src/main.rs#L95) [設定](../../../web/src/auth/SettingsNavigation.tsx#L3) | 未実装 | 大、契約とアカウントの対応に依存 → ④ 提供方針 |
| プラン別制限 | Trial の残数や階層、取込可否を判定 `tests/browser/plan-limit.spec.js:5` `tests/browser/plan-limit.spec.js:111` `tests/browser/plan-limit.spec.js:187` | 画像容量や転送の上限はある。プランごとに編集可否を変える設定は未確認 [容量](../../../web/tests/e2e/image-api.spec.ts#L54) [件数](../../../crates/document-archive/src/codec.rs#L64) | 未実装 | 大、契約区分と同時更新に依存 → ④ 制限の要否 |
| 設定と診断 | 起動設定を検証し、復旧候補と再起動方法を提示 `sousarc-server/src/config.rs:212` `sousarc-server/src/recovery_cli.rs:41` | 役割別に設定を作成・検証し、エラー箇所を表示。内部 TLS と公開 HTTPS を分離 [設定](../../../crates/xtask/tests/settings_cli.rs#L24) [診断](../../../crates/startup/src/lib.rs#L84) [TLS](../../../crates/xtask/tests/keys.rs#L31) | 代替済み | 中、サービス構成に依存 → ① 障害時の手順 |
| ログと稼働確認 | 時間単位のファイルにログを書き、配布物の HTTP 応答を点検 `sousarc-server/src/logging.rs:15` `xtask/src/release/smoke.rs:374` | 外部文書の応答を標準エラーに記録し、HTTPS の起動を確認。旧ログの保管方式は未確認 [記録](../../../crates/content/src/external.rs#L138) [起動](../../../crates/xtask/tests/preview_startup.rs#L1263) | 部分実装 | 中、配備先の保管設定に依存 → ③ 記録の確認 |
| データ移行 | データ全体のスキーマ移行を試行、適用 `sousarc-server/src/main.rs:619` `crates/sousarc-store/src/maintenance.rs:304` | 既存 SSDF の下書き変換と少量の PostgreSQL 本文の停止移行を確認。v0.2 一式の取込は未確認 [変換](../../../web/tests/ssdf-migration.test.ts#L131) [停止移行](../../../crates/ssdf-migrate/src/main.rs#L22) | 部分実装 | 大、所有者・言語・参照に依存 → ① 旧版専用の試行と検証 |
| バックアップと復元 | データルートを退避して戻す `sousarc-server/src/main.rs:659` `sousarc-server/src/main.rs:670` | PostgreSQL と Fjall が保存先。配備の復元とは別に、文書・画像・利用者をまとめて戻すコマンドは未確認 [保存先](../../../crates/config/src/server.rs#L45) [管理](../../../crates/xtask/src/main.rs#L74) | 未実装 | 大、DB と画像の整合に依存 → ① 復元試験 |
| 索引再構築と保守 | 派生処理の状態を読み再試行、タグの整理を試行・適用 `sousarc-server/src/web/derived_api.rs:15` `sousarc-server/src/main.rs:685` | 所有者別の再索引とイベント配送あり。旧状態画面やタグ整理の同等操作は未確認 [再索引](../../../crates/authority/src/main.rs#L50) [配送](../../../crates/documents/src/hooks.rs#L132) | 部分実装 | 中、再実行の単位に依存 → ③ 失敗の表示 |
| 初期資料 | 多言語の初期マニュアルを閲覧・編集・再取込 `tests/browser/initial-manual.spec.js:8` `tests/browser/initial-manual.spec.js:129` | 登録所有者へのサンプル投入はある。初期マニュアルの同梱・再取込は未確認 [投入](../../../crates/authority/src/main.rs#L42) | 部分実装 | 中、言語と初期データに依存 → ③ 初回案内 |
| Native の起動と配布 | インストーラとポータブル版を分け、同じデータへの多重起動を調停 `xtask/src/release/native_package.rs:7571` `sousarc-native/src-tauri/src/instance_coordination.rs:2175` | 配備対象はサーバーと Web。デスクトップ用の起動・常駐・配布経路は未確認 [対象](../../../crates/xtask/src/main.rs#L46) | 未実装 | 大、OS と保存場所に依存 → ④ 対象 OS |
| Native の接続先 | Local と Remote のセッションを区別し、接続情報を永続化 `sousarc-native/src-tauri/src/product_session.rs:34` `sousarc-native/src-tauri/src/remote_auth.rs:123` | ブラウザから配信サーバー経由で利用。端末側の接続プロファイル管理は未確認 [配信](../../../crates/content/src/main.rs#L616) [入口](../../../web/src/App.tsx#L5) | 未実装 | 大、端末の資格情報に依存 → ④ 接続方式 |
| Native のサービス設定 | MCP とパスワード付き Web UI を設定、Windows ではループバックに制限 `tests/browser/native-service-settings.spec.js:18` `tests/browser/native-service-settings.spec.js:292` `sousarc-server/src/web/native_service_settings_api.rs:54` | 配信サーバーに MCP 経路はあるが Native 設定画面なし [MCP](../../../crates/content/src/mcp.rs#L21) [設定](../../../web/src/auth/SettingsNavigation.tsx#L3) | 未実装 | 大、端末プロセスと公開範囲に依存 → ④ 待受設定 |
| Native の更新と切戻し | 実行中の保守を調停し、旧ランチャーと記述子へ戻す `crates/sousarc-native-coordination/src/maintenance_gate.rs:235` `crates/sousarc-update/src/tests.rs:639` | サービス更新と Linux のプレビュー管理を確認。端末の更新は未確認 [更新](../../../crates/xtask/src/main.rs#L74) [プレビュー](../../../crates/xtask/src/main.rs#L100) | 未実装 | 大、配布物と停止手順に依存 → ④ 更新経路 |

## 旧版の持ち出しファイルを読む場合

**現行の転送だけでは旧式と参照先の対応を復元できない。** 拡張子が同じでも [現行の識別子検査](../../../crates/document-archive/src/codec.rs#L273)で旧 ZIP は通らない。v0.2 の `crates/sousarc-transfer/src/model.rs:749-815` は、式の原文と位置、言語、本文か概要か、依存する URI、取り出し時の代替値を記録できる。表と行のアンカーは `crates/sousarc-transfer/src/model.rs:910-930`。未対応の古い資料もあるため、すべての式にこれらの情報があるとは限らない。

旧版では、参照先を保てるかを転送先で再検査する。パスで人物の表を探して生年を読む例で、Book ごと複製して対応が取れると式が残る。移動でパスの意味が変わると、警告のうえで検索部分だけが「2063年」に固定され、外側の輸出指定が残る。転送済みの値だけから以前の式は復元できない。

- 収集と再照合は `crates/sousarc-transfer/src/selection.rs:1326-1355` と `crates/sousarc-workspace-merge/src/engine.rs:1552-1606`。
- 言語・式・表のアンカーを含む試料は `crates/sousarc-transfer/src/archive.rs:2368-2428` と `crates/sousarc-transfer/src/archive.rs:2609-2646`。
- 追従と固定の違いは `crates/sousarc-workspace-merge/tests/merge.rs:44-203` と `crates/sousarc-workspace-merge/tests/merge.rs:206-223`。同名の別ページへの誤接続を避ける例は `crates/sousarc-workspace-merge/tests/merge.rs:580-716`。[既存試験の結果](verification.md#既存テスト)も参照。

### 変換前に作る一覧の案

1. 旧ファイルを読み取り専用で検査し、形式、必要な機能、所有者、言語ごとの本文と概要、ルート、添付、参照の欠落を数える。原本を保持する。未知の形式・非対応の言語別原稿・権限が未確定の資料を黙って省かない。
2. 対応表は旧所有者・文書種別・旧ID・言語・本文か概要かを入口とし、新しい所有者と文書UUID・表やセルのキー・輸出ID・画像キーを対応付ける。先に移行対象全体のキーを決め、次に式と参照を書き換える。転送範囲外へ勝手に接続しない。
3. 次表の判定と差分を提示し、確認された変換だけを新しい別の文書に適用する。対応表や旧ファイルに含まれる代替値は作業者の権限内に限り、新文書へ解決結果のキャッシュとして流さない。
4. 再読込後に対応先、行列、装飾、画像、検索結果、編集後の追従を確認する。[現行のマージ](../../../crates/document-archive/src/merge/tests.rs#L281)では別セルの変更でも表単位で競合する。関数式と参照の依存関係を確認するまで自動で一方を選ばない。

| 判定例 | 旧データ | 移行時の扱い |
| --- | --- | --- |
| 行の抜粋 | 旧表と行アンカーが新しい表キー・行キーに一意に対応 | `snippet` の `full` と `row` に写し、結合範囲と表示上限を確認する候補 |
| 追従可能 | 輸出元の資料があり、言語・文書・輸出名が一意で、元の位置が確定。挿入先の種類が合い、ブロック・実セル・文中の端点に対応付けられる | 同じ組に新しい輸出 ID を割り当て、利用箇所を輸入へ変換する候補 |
| 要再選択 | 同名の別表、非表示見出し、変わるパス、行名を使う列検索、対応が曖昧な文字境界や行アンカー | 対応表と原文を残し、利用者が選んだ新しい指定を再検査 |
| すでに固定値 | 旧版の転送時点で式が文字列になっている | 文字として保つ。元の式がない値から参照先を推定しない |
| 未対応・要保全 | 脚注、言語別の別稿、対応する型がない Story、旧正規表現、本文中の動的な検索式、1段落に収まらない部分範囲 | 旧原稿と位置を保持して変換対象から分離。別の言語や通常の Page へ自動統合しない |
| 確認不可 | 元の所有者が確定しない、依存先を読めない | 本文や候補名を表示せず、所有・読取範囲が確定するまで保留 |

## 移行の判断

最初の検証には、重複見出し、結合表、画像、脚注、輸出、別言語を含む小さな Book が適する。元の識別子と転送後の識別子を照合し、未対応箇所と権限で読めない箇所を分けて報告する。本文が見えても、保存し直したときに参照先が変わる場合は変換成功としない。

機能の優先順位は、旧データの読取保証をどこまで求めるかで変わる。匿名公開、外部モデルへの送信、商用ライセンス、Native 配布は提供形態の判断を先に置く。いずれも「未実装」をそのまま移植の承認とみなさない。
