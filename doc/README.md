# SousARC v0.3 資料案内

現行版の操作は [Web 本体の実装状況](implement/README.md)、旧版との違いは [v0.2 と v0.3 の比較](research/v02-to-v03/README.md) からたどれます。

**文書・関数・参照**　[使い分けと操作手順](implement/README.md#functions-and-references) ・ [6段階の実装と8件の修正](research/v02-to-v03/handoff.md) ・ [完了時の検証とコードグラフ](implement/verification.md#v15-close)

## 機能の比較と設計案

| 知りたいこと | 調査資料 |
| --- | --- |
| ChatGPT 連携でログイン後に `invalid_client` が出る原因と OAuth 画面の改善案 | [修正方針と分担](research/oauth-cimd/README.md) ・ [8画面の見本](research/oauth-cimd/mock.html) ・ [再現手順と検証結果](research/oauth-cimd/verification.md) |
| Content と Authority のログを設計し、実装を分担するには | [実装仕様案](research/server-logging/spec/README.md) ・ [担当別の作業と統合順](research/server-logging/spec/work.md) ・ [既存出力の監査](research/server-logging/spec/server-output.md) ・ [受入試験](research/server-logging/spec/acceptance.md) ・ [先行調査](research/server-logging/README.md) |
| ドメイン直下と `/sousarcv3/` などの指定パスで同じ Web 配布物を使うには | [指定パスでの公開と移行手順](implement/public-url.md) ・ [設定項目](implement/config.md) ・ [設計時の調査](research/public-url/README.md) |
| YubiKey で登録・ログインを試し、診断ログを保存するには | [実機での操作手順](research/fido2/preflight.md) ・ [実装方針と自動試験](research/fido2/implementation.md) |
| YubiKey などの FIDO2 セキュリティキーをアカウント作成とログインに追加するには | [事前調査と推奨案](research/fido2/README.md) ・ [Rust と RSA 拒否の方針](research/fido2/rust.md) ・ [仮想認証器での確認と実機試験案](research/fido2/verification.md) |
| 本文で式を使い、結果に名前を付けて再利用するには | [本体の操作と保存例](implement/body-functions.md) ・ [インライン・ブロックの違いと関数候補](research/v02-to-v03/body-functions.md) ・ [領域名と出力名](research/v02-to-v03/body-functions.md#names) ・ [構造化出力](research/v02-to-v03/body-functions.md#structure) ・ [実測と出典](research/v02-to-v03/body-functions-evidence.md) |
| 文書参照の修正内容を確認し、再発時の調査を引き継ぐ | [修正8件の検証結果](implement/verification.md#v15-fixes) ・ [実サーバー試験](implement/verification.md#v15-reference-e2e) ・ [Fjall の表示待ち](research/v02-to-v03/audit-v15/repair/fjall-timing.md) ・ [再発時の手順と未決の仕様](research/v02-to-v03/handoff.md#次のスレッドで確認すること) |
| 文書・関数・参照について、ここまでの実装状況と残りを知りたい | [6段階の実装状況](research/v02-to-v03/remaining.md#ここまでの実装状況) ・ [当初の計画と追加候補](research/v02-to-v03/remaining.md#当初の計画で残る機能) ・ [一括取得後の再検証](research/v02-to-v03/verification.md#文書の一括出力の実装後) |
| v0.2 から何が引き継がれたか | [分野別の比較と難易度](research/v02-to-v03/inventory.md) ・ [着手順と判断理由](research/v02-to-v03/README.md) |
| セルを関数に切り替えたときの動作と、本文で式を扱う方法 | [本体で使える関数セル](implement/function-cells.md) ・ [条件検索と6種の集計](implement/table-functions.md) ・ [旧18種の対応と関数仕様](research/v02-to-v03/functions.md) ・ [単独 HTML モック](research/v02-to-v03/mock.html) |
| 参照元や参照切れを調べたいとき | [参照元と Book の健全性](implement/document-references.md#利用箇所と問題を調べる) ・ [リンクと参照の移動先](implement/document-links.md#移動) ・ [本文リンクの点検と修正](implement/document-links.md#book-で本文リンクを点検する) |
| 合計を別の文書に表示し、検索条件にも使いたいとき | [式への直接入力と通常セルを介す方法](research/v02-to-v03/remaining.md#表の値を別文書で使いたいとき) ・ [通常セルを介した検索例](research/v02-to-v03/verification.md#別文書の値を検索条件にする) |
| 文書をまとめて読む・配る | [目的別の取得方法](research/v02-to-v03/remaining.md#一括取得の使い分け) ・ [Markdown 一括出力と原文の使い分け](implement/document-export.md) ・ [サーバーで有効にする](implement/config.md#文書の一括出力を許可する) |
| 文書の一部を別の文書に表示する方法 | [本体での輸出・輸入・取寄、スニペット、目次](implement/document-references.md) ・ [旧版の調査と拡張案](research/v02-to-v03/references.md) |
| 保存するデータと、表示時に計算するデータ | [SSDF v11〜v15 の保存例と拡張案](research/v02-to-v03/ssdf.md) ・ [Rust、TS・JS、Luau の比較](research/v02-to-v03/runtime.md) ・ [閲覧と検索の既定値](research/v02-to-v03/runtime.md#閲覧と検索の既定値) ・ [検証記録](research/v02-to-v03/verification.md) |

この調査のモックは `mock.html` を保存してブラウザーで開けます。架空の文書を使う試作で、本体の部分選択と本文関数の設計例を試せます。既存の GUI モックと調査画面の起動手順は[下の案内](#モックと調査画面を開く)にあります。

## 分野別の実装資料

| 分野 | 資料 |
| --- | --- |
| 文書の作成と管理 | [閲覧と編集](implement/editor.md) ・ [要約と概要](implement/document-descriptions.md) ・ [リンク](implement/document-links.md) ・ [ツリーの選択と移動](implement/tree-selection.md) ・ [Markdown 一括出力](implement/document-export.md) ・ [ファイル転送とマージ](implement/document-transfer.md) |
| WYSIWYG と SSDF | [本文編集](implement/wysiwyg-v6.md) ・ [囲み枠と文字装飾](implement/wysiwyg-v7.md) ・ [画像](implement/images.md) ・ [表と v9 移行](implement/table-v9.md) ・ [本文関数と v14](implement/body-functions.md) ・ [式言語4と v15](research/v02-to-v03/v15.md) ・ [関数セルと v10 保存](implement/function-cells.md) ・ [表の検索・集計と v12 保存](implement/table-functions.md) ・ [文書参照と目次](implement/document-references.md) ・ [部分参照と v13 保存](implement/reference-v13.md) ・ [参照展開の負荷](implement/reference-cost.md) ・ [ウィンドウ](implement/window-widget.md) |
| 検索と索引 | [検索方式](implement/search.md) ・ [検索辞書](implement/lindera.md) ・ [MCP 検索](implement/search-mcp.md) ・ [文書索引と閲覧セッション](implement/browsing.md) |
| アカウントと外部連携 | [認証](implement/auth.md) ・ [アカウント設定](implement/account-options.md) ・ [外部 API](implement/external-api.md) ・ [OpenAPI](implement/external-api.openapi.json) ・ [文書と画像の読み取り](implement/document-api-contract.md) ・ [HTTPS 検証](implement/verify-external-api.md) |
| 起動と配備 | [指定パスでの公開](implement/public-url.md) ・ [初回起動](implement/run.md) ・ [設定](implement/config.md) ・ [配備と更新](implement/deploy.md) ・ [配置](implement/deployment-layout.md) ・ [旧環境からの移行](implement/deployment-migration.md) ・ [xtask](implement/xtask-design.md) |
| 開発の記録 | [事前調査](implement/research.md) ・ [Web 版の検証結果](implement/verification.md) ・ [Orca 作業記録](implement/orca.md) |
| 外部 API の検討経緯 | [表と装飾の調査](implement/document-api-review.md) ・ [v0.2 の画像取得](implement/image-resources-v02.md) ・ [拡張案と受入条件](implement/document-api-extension.md) ・ [HTTP メソッド移行案](implement/external-api-methods-draft.md) |

## 初期の GUI モックと実装指針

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
