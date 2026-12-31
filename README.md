# SousARC v0.3

SousARC v0.3 は非公開の創作資料をWorkShop・Book・Page・Tagで管理するWebアプリです。Axumの権威サーバーとコンテンツ提供サーバーを起動し、React/WASMの画面から利用します。既定の設定ではSMTPサービスを用意せずに登録・ログイン・復旧を試せます。

[ビルド・起動・登録・サンプル投入](doc/implement/run.md)には、「スプライト設定」をブラウザで読むまでの手順があります。GUIモックを中心とした従来のmasterから追加・変更した機能は、実装と試験の参照先をまとめた[実装の概要](doc/implement/README.md#masterからの機能別差分)で確認できます。

表の数値を本文に表示したり、別の文書の一部を再利用したりするには、[関数と文書参照の使い分け](doc/implement/README.md#functions-and-references)を参照してください。[v0.2 からの移行状況](doc/research/v02-to-v03/handoff.md)に、実装した範囲と旧データを扱うときの注意点をまとめています。

端末で `cargo xtask` を実行すると、ビルド・展開、[設定の作成と編集](doc/implement/config.md)、[起動前の検査](doc/implement/deploy.md#起動前に検査する)をメニューから選べます。開発環境を初めて作る場合は `cargo xtask deploy --debug --dest .sousarc/dev` を実行してください。署名済みの両サーバー、Web、初期設定と開発用証明書が揃います。

**ビルドできないサーバーに配備する場合**　互換環境で `cargo xtask installer all --out ./sousarc.tar.gz` を実行し、ファイルをサーバーに転送します。SHA-256 を照合して展開後、`./sousarc-installer/sousarc-installer` の「展開」から新規展開またはアップデートを選びます。[インストーラの作成・配備・更新](doc/implement/installer.md)

**従来のスクリプトを使う場合**　`cargo xtask build` はコンパイル専用に変わりました。開発用の配備や部分ビルドには `cargo xtask dev-build` を使ってください。配備済みの環境は `cargo xtask update --dest .sousarc/dev` で更新できます。

既存環境の移行、更新、プレビューの起動・停止には、[ビルド・配備・停止・再起動の手順](doc/implement/deploy.md)を参照してください。`/sousarcv3/` や `/apps/arc/` で公開する場合は、[公開 URL の設定と転送経路](doc/implement/public-url.md)を参照してください。[配置とビルド情報の仕様](doc/implement/deployment-layout.md)で、更新するファイルと保持するデータを確認できます。

外部アプリから文書を検索・取得・編集する手順と、MCPクライアントの接続方法を用意しています。[外部API](doc/implement/external-api.md)・[指定色と折りたたみの読み取り・画像の個別取得](doc/implement/document-api-contract.md)・[公開HTTPS入口の検証](doc/implement/verify-external-api.md)

Linux で障害を調べるには、閲覧権限のある UNIX ユーザーが配備ルートを指定して原本を読みます。開発用の `.sousarc/dev` を使う例です。

```sh
.sousarc/dev/usr/bin/sousarc-logs --root .sousarc/dev --role content --file application.log
```

原本は機密情報です。役割ごとに監査を含む6種類のログを扱い、原本の読取権限があれば仮名と鍵世代も見えます。エンドユーザーや外部の第三者への提供は禁止です。[閲覧と権限の委任](doc/implement/logging.md#view) ・ [保存期間と設定](doc/implement/logging.md) ・ [本人照会の独立承認](doc/implement/logging.md#lookup)

既存の[GUIモック](src/static-doc/mock/sousarc-v3-mock/)の操作と調査画面は[フロントエンド資料](doc/README.md)から確認できます。

## Graphifyを準備する

コードの定義や依存関係を調べるには、Graphify 0.9.61を使用します。以降のコマンドは、このREADMEのあるリポジトリルートで実行してください。

すでに導入済みの場合は、バージョンを確認します。

```sh
graphify --version
```

`graphify 0.9.61`と表示されれば、そのまま利用できます。未導入の場合は、[uv](https://docs.astral.sh/uv/getting-started/installation/)を準備してからインストールします。PyPIのパッケージ名は`graphifyy`、実行するコマンド名は`graphify`です。

```sh
uv tool install 'graphifyy==0.9.61'
graphify --version
```

別のバージョンを他のプロジェクトで利用している場合は、既存の導入を変更せず、指定バージョンを実行できます。以降の`graphify`コマンドも、同じ接頭辞に置き換えます。

```sh
uvx --from 'graphifyy==0.9.61' graphify update .
```

## グラフを生成・更新する

現在のコードをグラフに反映するには、初回も更新時も次のコマンドを実行します。

```sh
graphify update .
```

対応するソース・テスト・設定ファイルをローカルで解析し、関係ごとにグループ分けします。グループ名の生成もローカルで行うため、この手順にはAPIキーやモデルへの問い合わせは不要です。追加・改名・削除したコードも同じコマンドで反映します。

生成物は、実行したworktreeの`graphify-out/`に保存されます。

| 生成物 | 用途 | Gitで共有 |
| --- | --- | --- |
| `graph.json` | CLIやAIが参照するコードのグラフ | する |
| `GRAPH_REPORT.md` | 主要なノード、関係、解析状況のレポート | する |
| `graph.html` | ブラウザーで開く対話型のグラフ | しない |
| manifest、キャッシュ、ラベル、実行環境の情報など | 再生成を補助するローカル情報 | しない |

コード・型・import・テストを変更した作業の完了時に更新し、グラフとレポートの差分をソースと一緒に確認します。共有グラフには生成時の未コミット変更も含まれるため、グラフが示すコードも一緒に共有してください。コミット識別子だけで鮮度を判定せず、調べたいコードを変更した場合は更新します。

解析対象はリポジトリ全体です。今後追加する対応言語のソースも同じルートから取り込めます。[.graphifyignore](.graphifyignore)で依存パッケージ、ビルド成果物、ロックファイル、生成グラフ、Markdownを除外しています。モックの置き場である`src/static-doc/`は対象に含みます。

## コードの関係を調べる

関連するコードや依存関係を探すには、更新済みのグラフに対して次のコマンドを実行します。

```sh
graphify query "DocNav loadWorkshop"
graphify path "main.tsx" "DocNav.tsx"
graphify explain "createDocumentTree"
```

`query`は質問に近いノードと周辺の関係、`path`は2つのノードを結ぶ経路、`explain`は指定ノードの情報を返します。表示されたファイルと行番号からソースを確認してください。経路にはファイルの包含関係やimport関係も含まれるため、そのまま実行順序を表すとは限りません。

CLIは日本語の質問をシンボル名に自動翻訳しません。たとえば「文書ツリーの読込」を調べる場合は、グラフ内の`DocNav`や`loadWorkshop`など、実在する名前に対応付けて検索します。AIが作業するときの手順は[AGENTS.md](AGENTS.md)にまとめています。

このグラフが扱うのは静的なコード構造です。JSXの描画関係、`import.meta.glob`や`fetch`による動的な読込、CSSの配置、JSONデータの意味を完全に再現するものではありません。関係には`EXTRACTED`・`INFERRED`・`AMBIGUOUS`の区別があるため、根拠とソースを確認して判断します。

## 更新できない場合

更新時にエラーや抽出漏れの警告が出た場合は、直前の出力を確認してから再実行してください。

- **コードが見つからない場合**：リポジトリルートで実行しているか、`.graphifyignore`や`.gitignore`で対象を除外していないか確認します。CSSなど、対応する抽出器がないファイルの通知は、対応するコードの解析結果と分けて確認します。
- **グラフの縮小を拒否された場合**：削除が意図した変更か、抽出に失敗したソースがないか確認します。抽出漏れがなく、意図した削除であると確認できた場合に限り、`graphify update . --force`で再生成できます。通常の更新では指定しません。
- **既存グラフを読み込めない場合**：正常な版の`graph.json`に復旧してから更新します。`--force`は壊れたJSONの修復には使用できません。
- **マージで生成物が競合した場合**：ソースの競合を先に解決し、グラフとレポートはいずれか一方の読み込める版を選んでから再生成します。グラフ内のノードを手作業でつなぎ合わせる必要はありません。

現在の運用は手動コマンドとAIの作業完了時の更新です。Gitフック、常時監視、CI連携、設計資料の意味解析は導入していません。

CLIの詳細は[Graphify 0.9.61の公式README](https://github.com/graphify-labs/graphify/blob/v0.9.61/README.md)、指定バージョンの実行方法は[uvのツール利用ガイド](https://docs.astral.sh/uv/guides/tools/)を参照してください。
