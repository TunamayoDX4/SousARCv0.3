# SousARC v0.3 フロントエンド実装資料

Web 本体で指定した文字色・背景色の取得、折りたたみの段階的な表示、文書内の画像の取得は [REST と MCP の読み取り契約](implement/document-api-contract.md) を参照してください。[拡張前の表・装飾の調査](implement/document-api-review.md) ・ [v0.2 の画像取得](implement/image-resources-v02.md) ・ [設計と受入条件](implement/document-api-extension.md)

本体実装の出発点は、WorkShopのBookで子Pageを選び、権限のある本文をSSDFから表示する試作です。実装の順序と完了条件は[フロントエンド本体への実装指針](frontend-implementation.md#段階的な実装順と完了条件)、現在の画面で試せる操作は[モックの操作と保守](mockup-guide.md)で確認できます。

v0.3本体向けに合意した仕様では、外部連携からPageを編集すると、閲覧者には保存済みの作業版Bが見えます。原本Aに入るのは、所有者が差分を確認して採用した内容です。実装前に確認する契約と具体例を、次の箇所にまとめました。

- [Pageの作成・変更・削除マーク、差分の反映と完全削除](frontend-implementation.md#page-write)
- [拡張Markdown・構造化JSON・MessagePackの入力例](frontend-implementation.md#write-formats)
- [Tag・Book・Story・辞書への適用調査と、所有者に決めていただく3点](frontend-implementation.md#write-scope)
- [公開Pageの部分反映、復元、競合などの受入例](frontend-implementation.md#write-examples)

## これまでの作業

| 対象 | 引き継げる成果 |
| --- | --- |
| GUIモック | Book・Pageのツリー、閲覧と仮編集の2タブ、左右ペイン、通知一覧から資料を別タブで開く操作を確認できる。文書の取得・索引をナビの描画から分け、重複キーの検出と、検索欄などの操作で仮入力が失われる問題に対処した。[操作と実装箇所](mockup-guide.md#画面で確認できる範囲) |
| 初回の資料レビュー | 2026年11月13～14日にGUI・文書編集・通信の3分野を調べ、当時の原典11ページから39件の指摘と41件のAI調査案を整理した。モックから根拠・提案・判断事項を検索できる閲覧画面を作成した。 |
| 11月23～24日の原典照合 | 同じBookの現行5ページを確認した。旧BookShelfとTagの所属をめぐる矛盾は用語集で解消し、CodeMirror 6にはコードブロックのハイライトという用途例が示された。以前の11件のページIDのうち9件は今回の接続で取得できず、それらにしかない疑似型・操作名は実装前提から外した。[現行の原典とページID](frontend-implementation.md#根拠と確認日) |
| 11月24日の書き込み保護の定義 | Pageの3操作、Book単位の明示許可、A/Bの部分反映、WorkShop単位の手動完全削除を合意した。Tagなどへの適用は影響範囲を種別ごとに調べた。資料画面から[Pageの外部書き込み](http://localhost:5173/implementation-review/#platform-api-page-write)と[Tagの適用調査](http://localhost:5173/implementation-review/#gui-ownership-tag-application)を直接開ける。 |

原典照合時の22件（記述不足11件、要明確化11件）に、Pageの外部書き込み、原本と作業版の部分反映、Book・Story・辞書への適用調査を加えました。現在の閲覧画面はGUI・所有構造8件、文書・編集9件、通信・API 8件の計25件です。既存のTag・階層・転送形式の項目にも今回の結果を反映しています。

11月24日の追記後に、モックの単体テスト43件、Chromiumの操作テスト58件、ビルド後の資料画面のテスト6件が通りました。以前の固定リンク80件の移動先も照合しました。

モックの仮編集はブラウザーを再読み込みすると消えます。アプリ本体に残す下書き、保存済みの版、他端末との競合については、[未決事項の判断条件](frontend-implementation.md#未決事項の判断条件)に推奨案と受入例をまとめています。SousARC原典へ戻すための文案も、[追記先の見出し別](frontend-implementation.md#sousarc原典への追記案)に確認できます。

## モックと調査画面を開く

モックの開発サーバーを起動すると、実装資料をモックと並べて読めます。リポジトリルートから実行してください。

```sh
cd src/static-doc/mock/sousarc-v3-mock
npm ci
npm run dev -- --port 5173 --strictPort
```

[モックを開く](http://localhost:5173/) → ヘッダーのℹ️ →「v3実装資料」の順に選ぶと、元の仮入力を保ったまま別タブが開きます。直接開く場合は<a href="http://localhost:5173/implementation-review/" target="_blank" rel="noopener noreferrer">v3実装資料</a>を使えます。別のポートで起動した場合はURLのポートを読み替えてください。

ビルド後は、同じモックディレクトリで次を実行します。previewでもモックと資料画面をそれぞれ直接開けます。[モックのpreview](http://127.0.0.1:5184/) ／ [資料のpreview](http://127.0.0.1:5184/implementation-review/)

```sh
npm run build
npm run preview -- --host 127.0.0.1 --port 5184 --strictPort
```

## 資料を更新する

| 更新対象 | 編集先 |
| --- | --- |
| 実際に使える画面操作、コード上の担当、検証方法 | [モックガイド](mockup-guide.md)。セットアップ・テストコマンドの詳細は[モックREADME](../src/static-doc/mock/sousarc-v3-mock/README.md) |
| 現行原典の方針、次に着手する範囲、仕様として決める事項 | [フロントエンド実装指針](frontend-implementation.md)。SousARCの本文を採用する場合はページID・見出し・状態を照合する |
| 閲覧画面の根拠と残課題 | [GUI・所有構造](review/gui-ownership.json) ／ [文書・編集・保存](review/document-editing.json) ／ [通信・API](review/platform-api.json) |

調査JSONの各項目から `sourceIds` をたどると、原典のページID、コード位置、実装指針の該当見出しと確認日が分かります。`guide` はこのリポジトリの実装指針を示し、資料画面の「根拠」からMarkdownをダウンロードできます。`toDocument` は記載・検証する内容、`aiResearch` は追加調査、`decisionNeeded` は人が決める範囲です。SousARC原典の5ページは照合時点ですべて `idea` でした。新しい合意を記録したら、既存の判断事項も読み直し、未決の範囲を更新してください。

調査JSONの変更後は資料画面の固定リンク・検索・根拠表示を確認し、previewを再ビルドします。コード・テスト・索引対象のJSONを変更した場合のGraphify更新手順は[ルートREADME](../README.md#コードの関係を調べる)にあります。
