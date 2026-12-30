# 公開文書APIをHTTPSで検証する

`cargo xtask verify-external-api`を使うと、配信サーバーの公開入口で、検索結果のハンドルを使って、文書の詳細、有効期限、直属の親と子、本文のエクスポートを確認できます。Markdown・平文・HTML・JSONに加え、`annotated` の既定の本文・色・折りたたみ・画像参照を同じ版のSSDFと照合します。画像本体は取得しません。検証には、対象のBookまたはWorkshopの読み取り権限を持つPAT、または公開 URL に `/api/v1/external` を付けたリソース向けに発行された OAuth アクセストークンを使います。

[指定パスで公開](public-url.md)している場合、下の例の `--origin https://localhost:8443` を `--public-url https://www.tmdx4-lab.jp/sousarcv3` に置き換えます。末尾に `/api/v1/external` は付けません。以下の HTTP 要求例も、`/api/v1/` の前に同じ配置パスを付けて実行します。`--origin` はパスを含まない直下専用です。オプションはどちらか一つだけを指定してください。

リポジトリのルートで実行します。次のBashの例では、入力したトークンを画面に表示せず、標準入力で渡します。開発用証明書で起動した配信サーバーには、`--ca-cert`で公開向けCAのPEMファイルを指定します。公開CAの証明書を使う場合は、このオプションを省略できます。

```bash
IFS= read -r -s -p 'Bearer token: ' token
printf '\n'
printf '%s\n' "$token" | cargo xtask verify-external-api \
  --origin https://localhost:8443 --token-stdin \
  --ca-cert .sousarc/dev/etc/sousarc/content/tls/public-ca.pem
unset token
```

自動実行ではトークンを環境変数`SOUSARC_EXTERNAL_API_TOKEN`から渡せます。その場合は`--token-stdin`を省略します。検索語の既定値は`交換札`です。トークンの対象にこの語を含む文書がなければ、SSDF本文に含まれる語を`--query`で指定してください。

## Cloudflare経由で検索を確認する

公開 URL の末尾に `/api/v1/external/search` を付けて、認証なしで `OPTIONS` を送ります。たとえば3階層に配備した場合は次のようにします。

```bash
base=https://example.test/apps/Arc-1.2_~/sousarcv3
curl -i -X OPTIONS "$base/api/v1/external/search"
```

正常な場合、配信サーバーは `204`、`Allow: QUERY, OPTIONS`、`Accept-Query: application/json` を返します。上の検証 CLI で同じ公開 URL を指定すると、Bearer認証とJSON本文を伴う `QUERY` が検索結果を返すところまで確認できます。Cloudflareでメソッドを制限している場合は、外部検索には `QUERY` と `OPTIONS`、同じ公開 URL 配下にあるブラウザー検索の `/api/v1/search` には加えて `GET` と `HEAD` を許可してください。拒否された場合はSecurity Eventsで対象ホスト、パス、メソッドに一致したルールを確認します。[Cloudflareのメソッド制限](https://developers.cloudflare.com/use-cases/solutions/discover-secure-api-endpoints/) · [Security Events](https://developers.cloudflare.com/waf/analytics/security-events/)

## ブラウザーで複数ホップの結果を確認する

閲覧できる祖先や子孫が複数階層にある文書を使うと、距離を指定した周辺関係の応答とページ送りを確認できます。

1. 「オプション」→「API設定」→「API検証」で「HTTP」を選び、操作欄で「周辺関係の取得」を選びます。読み取り用のBearerトークンと文書ハンドルを入力し、「関係の種類」は「祖先と子孫」を選びます。
2. 「ホップ数（任意）」を空欄にして送信し、`parent` と `items` が返り、各サマリで `hop` が省略されることを確認します。
3. 最大距離2以上を指定できる配備先では、「ホップ数（任意）」に `2`、「取得件数（任意）」に `1` を入力して送信します。`ancestors` と `items` の合計が1件以内で、返された各サマリの `hop` が1か2であることを確認します。
4. `next_cursor` があれば「カーソル（任意）」に貼り付け、同じ条件で次のページを取得します。距離2の結果だけを確認する場合は、カーソルを消して「ホップ数（任意）」に `2..=2` を入力します。

ページ送りの条件やエラーの意味は、外部APIの仕様を参照してください。[周辺関係の取得](external-api.md#周辺関係の取得)

## 参照を含む文書を検証する

1. [人物設定を第一章で使う](document-references.md#人物設定を第一章で使う)の手順で、設定を輸入した文書を保存します。それぞれに閲覧権限のあるトークンで、利用側の文書ハンドルを取得します。
2. 「API検証」の「HTTP」で「エクスポート」を開き、対象を文書全体、形式を Markdown にします。既定では挿入先の本文に「隊長は青葉」と表示されます。原文に切り替えると輸入の印が残ります。
3. 形式を「注釈付き Markdown（annotated）」にすると、出典の一覧 `sources` と診断の一覧 `diagnostics` を確認できます。参照先の画像を読むときは、応答中の元文書を指す URI を使います。
4. 「MCP」の `get_document` ではハンドルを指定します。既定の Markdown と `"format":"annotated"` の両方で HTTP と同じ本文を確認します。
5. 元文書が別の Book にある場合、利用側の Book だけを読めるトークンに替えると「参照先を利用できません」と表示されます。展開検索で「青葉」を指定しても、この輸入だけを理由に利用側の文書がヒットすることはありません。

[リクエスト例と形式ごとの制約](external-api.md#参照と関数セルを展開して読む) ・ [委任範囲を変える統合試験](../../web/tests/e2e/external-api.spec.ts#L972)

## 複数の文書を検証する

[サーバーで一括出力を有効にして](config.md#文書の一括出力を許可する)、読み取り権限のある PAT に一括取得を許可します。HTTP の `QUERY /api/v1/external/document-exports` と MCP の `get_documents` に同じ `{"handles":["…","…"]}` を渡し、指定した順序で単独取得と同じ本文が返ることを確認します。`"resolution":"source"` を加えると、原文の Markdown と対応する構造を取得できます。最後に PAT の一括取得を無効にし、一括取得だけが拒否されることを確認します。

## 文書内の画像を検証する

1. 画像を挿入して保存した文書を用意し、その Book または Workshop で「読み取り」と「画像（原本・縮小版）」を選んで PAT を発行します。「検証に使う」から「API検証」を開きます。
2. HTTP では「エクスポート」を選び、文書ハンドルを入れます。形式を「注釈付き Markdown（annotated）」、画像情報を「取得リンクを含める」にします。折りたたみの中にある画像は、該当ノードを指定するか「すべて展開」を選んで確認します。
3. 「文書の画像を取得」に切り替え、応答の `handle`、`images[].node_handle`、`revision` を指定します。縮小版と原本を切り替えてプレビューを確認します。
4. MCP ではツール一覧を取得し、`get_document` の「annotated の入力例を作成」を選んでハンドルを入力します。返された `resource_link` の `uri` を「リソース URI」に貼り付け、`resources/read` を実行します。`resources/list` が空であることも確認できます。
5. 同じ URI を `asset_get` に渡すと画像がツール結果に入ります。原本は `variant` に `stored` を指定します。[JSON-RPC の例とサイズ上限](document-api-contract.md)

画像確認のために PAT を再発行した場合は、切り替え後に[使い終わったトークンを失効](account-options.md#patの権限を変更する)できます。HTTP 用と MCP 用の OAuth アクセストークンはそれぞれの対象 URL で利用します。

## 検証用Pageを作成して書き込みを確認する

書き込みも確認する場合は、読み取りと書き込みが許可されたトークンを使い、上のコマンドに`--parent-handle HANDLE`を追加します。`HANDLE`には、同じ利用者が取得した検証用BookまたはPageの文書ハンドルを指定します。親文書のUUIDが分かっている場合は、`POST /api/v1/external/handles`に`{"key":"<UUID>"}`を送り、応答の`handle`を取得できます。

指定した親の下に`xtask-external-…`というIDのPageを作成し、タイトルの変更、ノードIDの予約、ノードの挿入と同一要求の再送を確認します。作成したPageは失敗時も残ります。端末に表示されるIDで確認できます。

成功時は各検証の結果を表示します。失敗時は処理名とHTTP状態または検証エラーを表示し、異常終了します。トークン、検索結果の本文、サーバーが返したエラー本文は表示しません。[外部APIの契約](external-api.md)

## 両方のストレージでブラウザー試験を再現する

以下の試験で、公開HTTPSのMCPと文書APIをfjallとPostgreSQLの両方で確認できます。リポジトリのルートで実行してください。PostgreSQLにはUTF-8の試験用DBとスキーマ作成権限のある利用者を用意し、`psql` を利用できる状態で `SOUSARC_TEST_DATABASE_URL` に接続URLを設定します。各試験は専用のスキーマを作り、終了時に削除します。fjallだけを試す場合は、試験コマンドに `--project=fjall` を追加できます。[全E2Eの準備](run.md#公開httpsのe2eを両方のdbで実行する)

[公開CIMDを使うOAuth試験](#public-cimd)は明示的に有効にします。既定ではトンネルを起動せず、公開CIMDが必要な試験をスキップします。

```bash
cargo xtask dev-build
npm --prefix web exec -- playwright install chromium firefox webkit
npm --prefix web run test:e2e -- document-resources.spec.ts mcp-functional.spec.ts browsing.spec.ts external-api.spec.ts external-api-options.spec.ts \
  account-integrations.spec.ts options.spec.ts oauth-cimd.spec.ts search-connectors.spec.ts reader-actions.spec.ts
```

[`document-resources.spec.ts`](../../web/tests/e2e/document-resources.spec.ts) は、同じ SSDF から得た REST と MCP の色、折りたたみ、挿入情報を比較します。画像権限の有無、版の変更、Book と原本の削除、失効、復号したバイト列、8 MiB の上限も確認します。

`mcp-functional.spec.ts`は、MCPの両対応版での初期化、検索方式と前処理、文書・節・表セルの出力形式を確認します。`external-api.spec.ts`では、文書やノードをHTTPで保存し、MCPで検索・読み込みできることを確認します。`browsing.spec.ts`では、見出しUUIDと索引のページ送り、複数セッションの現在地と履歴、同時移動の競合、無操作期限を確認します。

親子・タグ・双方向のローカルリンク、配信サーバー再起動後のハンドル再利用、HTTPS検証CLI、オプション画面のトークン管理も試験します。

Firefox、WebKit、Chromiumでは、オプション画面からPATを発行し、MCPのツール一覧を取得して検索を実行します。画像権限のあるPATを使い、HTTPとMCPでのプレビュー表示と、画面の切替時に画像が破棄されることも確認します。公開CIMDを指定した場合は、文書APIとMCPのそれぞれで、メタデータ取得、ブラウザーでの同意、コード交換、トークン更新と接続解除を確認します。

<a id="public-cimd"></a>
### 公開HTTPSからクライアント情報を取得してOAuthを試す

上のビルドとChromiumを用意します。[試験用クライアント](../../web/tests/e2e/oauth-cimd.spec.ts)がRESTとMCPを別々のリソースとして指定し、ブラウザーで同意を得て、PKCE（S256）で認可コードを交換します。戻り先には試験ごとに `127.0.0.1` の空きポートを割り当て、パス・発行者・`state` を照合します。画像権限を付けた場合は、原本を照合した後、更新時に権限を `documents:read` に絞ります。文書は読めても旧画像URIを使えないこと、接続解除後はアクセストークンも更新トークンも使えないことを確認します。

#### 一時URLを自動で用意する

[Cloudflare Quick Tunnels](https://developers.cloudflare.com/tunnel/get-started/quick-tunnels/)を使う場合は `cloudflared` をPATH上に用意します。[検証した版は2026.12.2](https://github.com/cloudflare/cloudflared/releases/tag/2026.12.2)です。リポジトリの `target/test-tools/` に実行ファイルを置く場合も次の例で実行できます。

```bash
PATH="$PWD/target/test-tools:$PATH" SOUSARC_TEST_CIMD_TUNNEL=1 \
  npm --prefix web run test:e2e -- oauth-cimd.spec.ts --project=fjall
```

`SOUSARC_TEST_DATABASE_URL` を設定して `--project=fjall` を外すと両DBを試せます。1つのDBにつき、REST・MCPと画像権限の有無を組み合わせた4件、未登録の戻り先と許可外の書き込み権限の拒否を調べる1件の計5件です。

[一時配信の処理](../../web/tests/e2e/cimd-tunnel.ts)は、両DBで共有するURLを取得します。URLの発行を30秒まで待ち、その後90秒を目安に公開HTTPS経由の応答を確認します。`GET /client.json` の内容が試験用の公開メタデータと一致したら試験を始めます。他のパスやメソッドには404を返します。SousARCのサーバーとコールバックは別ポートのローカル接続で、トンネルには文書・画像・認可コード・トークンを送りません。試験終了時に配信とトンネルを停止します。

この方式には外部への通信が必要です。`spawn cloudflared ENOENT` が出た場合はPATH、公開確認で時間切れになった場合はDNS・HTTPSとトンネルの接続を確認してください。権威サーバーは[公開アドレスとHTTPS証明書を検証](../../crates/auth/src/oauth/cimd.rs#L422)するため、`/etc/hosts` でループバックへ向けても公開CIMDの試験には使えません。

#### 既存の公開CIMDを使う

`SOUSARC_TEST_CIMD_TUNNEL` を外し、`SOUSARC_TEST_CIMD_URL` にクライアント自身の `client_id` と一致する公開HTTPSのメタデータURLを設定します。`authorization_code`、`refresh_token`、`documents:read` に対応し、`http://127.0.0.1/` を戻り先に登録した公開クライアントを使います。戻り先のパスが異なる場合は `SOUSARC_TEST_CIMD_CALLBACK_PATH` に `/callback` などを指定します。これらのURL・パスは一時配信との併用ができません。

```bash
npm --prefix web run test:e2e -- oauth-cimd.spec.ts
# images:read も許可したクライアントで画像の取得と権限の縮小を確認する
SOUSARC_TEST_CIMD_IMAGES=1 npm --prefix web run test:e2e -- oauth-cimd.spec.ts
```

### 辞書を使うMCP検索を確認する

展開したIPADICまたはIPADIC-NEologdを使って、MCPの形態素解析とBM25の検索結果を文書APIと照合できます。`SOUSARC_TEST_SEARCH_DICTIONARY`に、辞書の`metadata.json`があるディレクトリを指定して実行します。次のパスは指定例です。 [辞書の配置](lindera.md#辞書の配置)

```bash
SOUSARC_TEST_SEARCH_DICTIONARY=/path/to/lindera-ipadic \
  npm --prefix web run test:e2e -- mcp-functional.spec.ts -g '各方式'
```

Content でも同じ辞書を配信する場合は `SOUSARC_TEST_CONTENT_DICTIONARY` を指定します。試験処理は指定した辞書を試験ごとの `usr/share/sousarc/dictionaries` にコピーし、各 TOML にディレクトリ名を設定します。両 DB を検証する場合は [PostgreSQL 試験用の接続先](run.md#公開httpsのe2eを両方のdbで実行する) も設定します。

```bash
dictionary=/path/to/lindera-ipadic
SOUSARC_TEST_SEARCH_DICTIONARY="$dictionary" \
SOUSARC_TEST_CONTENT_DICTIONARY="$dictionary" \
  npm --prefix web run test:e2e -- mcp-functional.spec.ts search-connectors.spec.ts \
  -g 'MCP検索の各方式|Bookの詳細検索は配備中の辞書'
```
