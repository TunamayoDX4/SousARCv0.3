# OAuth 修正前の検証記録

[方針へ戻る](README.md) ・ [方式の判定表](cimd.md) ・ [エラーの返し方](errors.md) ・ [画面と CSP](screens.md)

2027年1月1日、SousARC v0.3 の `8fe42ba1cb84d65324e5c656eded58ddd82db2f3` で調査した。公開先の観測、隔離した Rust コードの実行、実装前の画面見本を区別する。試験用の変更はすべて一時ディレクトリで実施した。本番アカウント、実際のトークン、利用者の認可 URL、実際の問い合わせ ID は記録していない。

<a id="public"></a>

## 公開先で見えたこと

23時12分ごろ（日本時間）に `https://www.tmdx4-lab.jp` の次のパスを、Cookie と認証情報を付けずに GET した。認可 GET の `Accept` は `text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8`。ログインや同意は行っていない。

| パス | 応答と意味 |
| --- | --- |
| [認可サーバー情報](https://www.tmdx4-lab.jp/.well-known/oauth-authorization-server/sousarcv3) | 200 JSON。発行者は `https://www.tmdx4-lab.jp/sousarcv3`。CIMD と `iss` に対応し、トークン要求の認証方式は `["none"]`、PKCE は `["S256"]`。認可・トークン・失効の URL は同じ発行者に `/oauth/authorize`、`/oauth/token`、`/oauth/revoke` を付けたもの。 |
| [MCP の保護リソース情報](https://www.tmdx4-lab.jp/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp) と [REST の保護リソース情報](https://www.tmdx4-lab.jp/.well-known/oauth-protected-resource/sousarcv3/api/v1/external) | いずれも 200 JSON。リソースは発行者の下にある `/api/v1/mcp` と `/api/v1/external`。認可サーバーは共通。 |
| [認可 URL](https://www.tmdx4-lab.jp/sousarcv3/oauth/authorize) を単独で開く | 400 JSON `{"error":"invalid_request"}`。`no-store`、OAuth 用 CSP、`X-Request-ID` を確認。必要なパラメーターが欠けるため、クライアント情報を取得する前に終了する。 |
| 認可 URL に公開 CIMD の識別子・登録済みの戻り先・MCP リソース・試験用 S256 などを指定 | 200 HTML。ログインと続行のリンクがあり、CSS はない。この時点では [セッションの分岐](../../../crates/auth/src/oauth/consent.rs#L129-L155) までしか進まない。 |

23時30分ごろに認可サーバー情報を再確認した。`curl` は 200、Python の標準 `urllib` は同じ URL で HTTP 403、Cloudflare の `1010 / browser_signature_banned`。配信経路での拒否は SousARC の画面変更の対象外。ChatGPT でもこの拒否が生じたという証拠はない。発生した場合は時刻と [Ray ID](https://developers.cloudflare.com/fundamentals/reference/cloudflare-ray-id/) で配信側の記録を確認する。[Cloudflare の 1010 の説明](https://developers.cloudflare.com/support/troubleshooting/http-status-codes/cloudflare-1xxx-errors/error-1010/)

<a id="reproduction"></a>

## 公開 CIMD と認可処理の再現

**同じ公開文書で、現行はログイン後に HTTP 400 `invalid_client`、方式の判定だけを差し替えた試験版は HTTP 200 の同意画面になった。** 実際に失敗した要求のサーバーログとの照合はしていない。同じエラーは登録済みの戻り先との不一致などでも起こる。

<a id="servers"></a>

### Content と Authority を起動したブラウザー試験

基点の一時コピーで [開発用ビルドと署名の確認](../../implement/run.md#ビルドとローカル設定)を行い、[既存の HTTPS 試験環境](../../../web/tests/e2e/harness.ts#L208)を使った。ブラウザーは Chromium、DB は一時 Fjall。サブパス `/sousarcv3` はログの既定設定、直下は試験用の TRACE 設定で比較した。前段の CDN・nginx は含まない。

1. MCP リソース、S256、公開 CIMD の識別子、登録済みの戻り先で認可 URL を作る。ブラウザーからの通信はこの試験サーバー内に制限し、Authority は通常の経路で公開 CIMD を取得する。
2. 認可 URL の単独アクセスは 400 `invalid_request`、試験用パラメーター付きの初回アクセスは 200 ログイン案内を確認する。別タブで [仮想パスキーによる試験利用者の登録](../../../web/tests/e2e/editor-library.ts#L29)を済ませ、元のタブで「ログイン済みのアカウントで続ける」を選ぶ。
3. 現行は2配置ともブラウザーの `Accept` に `text/html` があっても 400 と `{"error":"invalid_client"}` を返した。方式の判定だけを変えて Authority を再ビルドした試験版では、どちらも 200 HTML の同意画面になった。登録と異なる戻り先に変えると 400 の同じ JSON となり、外部には転送されなかった。
4. ログイン案内と続行後の `X-Request-ID` が異なることを確認した。[サーバー停止後](../../../web/tests/e2e/harness.ts#L519)に後者と両サーバーの `trace_id` を照合した。試験用の利用者 ID、Cookie 値、`state`、PKCE チャレンジ、CIMD の URL、戻り先 URL が各ログにそのまま含まれないことも調べた。

| 状況 | Authority の主な記録 | Content の主な記録 |
| --- | --- | --- |
| 現行で方式を拒否 | `external.discovery` が `verify / denied / INVALID_RESPONSE`、`oauth.authorize` が `denied / AUTH_REJECTED` | HTTP 400 と `oauth.authorize` の `receive / unknown` |
| 試験版で同意画面に進む | `oauth.authorize` が `accepted / success`。TRACE 設定では `external.discovery` の成功も見える | `receive / unknown`。HTTP 200 の行は TRACE 設定で確認 |
| 試験版で戻り先が不一致 | `oauth.authorize` は同じ `AUTH_REJECTED`。CIMD の `INVALID_RESPONSE` は発生しない | HTTP 400 |

[Content の監査記録](../../../crates/content/src/operations.rs#L336-L343)の `unknown` は中継側が操作結果を確定しない設計による。これだけを根拠に「処理結果不明」と案内しない。成功時の [HTTP 記録](../../../crates/transport/src/observation.rs#L85-L96)と [CIMD 取得記録](../../../crates/auth/src/observation.rs#L717-L730) は DEBUG で、既定のログでは省略される。既定設定でも拒否時は照合できた。いずれの画面試験も許可の送信前で止めた。

### 取得経路を含む確認

隔離した `sousarc-auth` の [fetch](../../../crates/auth/src/oauth/cimd.rs#L447-L511) と [decode_response](../../../crates/auth/src/oauth/cimd.rs#L513-L557) を使って [ChatGPT の公開文書](https://chatgpt.com/oauth/client.json) を GET した。現行と試験版の両方で、DNS・HTTPS・応答形式・識別子の照合まで通った。取り出した文書で `permits("https://chatgpt.com/connector_platform_oauth_redirect")` は真。続く [Client::validate](../../../crates/auth/src/oauth/cimd.rs#L66-L108) は現行で失敗し、試験版で成功した。これは調査環境からの取得結果であり、配備先からの外向き通信を保証しない。

### 比較に使った変更

以下は試験用コピーで置き換えた `auth_none` の全条件。認証方式の有無と単数形の整合だけを比較するための最小差分で、[追加の文書検査](cimd.md#検証の強化を分けて扱う)は含めていない。

```rust
let auth_none = match self.token_endpoint_auth_methods_supported.as_deref() {
    Some(choices) => choices.iter().any(|m| m == "none")
        && !choices.iter().any(|m| m.starts_with("client_secret"))
        && self.token_endpoint_auth_method.as_ref().is_none_or(|m| choices.contains(m)),
    None => self.token_endpoint_auth_method.as_deref().is_none_or(|m| m == "none"),
};
```

[Client の読み取り](../../../crates/auth/src/oauth/cimd.rs#L38-L63)と [remember](../../../crates/auth/src/oauth/cimd.rs#L415) に公開文書の該当2項目だけを入れ替えて渡した。以下の16条件で予想どおりの差になった。

| 単数形と配列の条件 | 件数 | 現行 | 試験版 |
| --- | ---: | --- | --- |
| 単数形 `private_key_jwt`、配列 `["none","private_key_jwt"]` とその逆順 | 2 | 拒否 | 受理 |
| 両方省略、単数形 `none` だけ、配列 `["none"]` だけ | 3 | 受理 | 受理 |
| 単数形で JWT だけ、配列で JWT だけ、単数形と配列が互いに矛盾する2通り | 4 | 拒否 | 拒否 |
| `none` と `client_secret_post` の併記、空配列、各欄の `null`、配列内の数値 | 5 | 拒否 | 拒否 |
| 配列内に `none` が2個、または `none` と `example_unknown` | 2 | 受理 | 受理 |

<a id="malformed"></a>

### 方式名と文書の追加検査

方式の比較を単純化した上記の差分には、そのまま採用できない点がある。生の JSON を [Client](../../../crates/auth/src/oauth/cimd.rs#L38-L64) に読み込ませ、さらに9条件で確認した。

| 入力 | 現行 | 上記の最小差分 | 方式名の検査を追加 |
| --- | --- | --- | --- |
| 単数形または配列のキーが重複する2通り | 拒否 | 拒否 | 拒否 |
| ChatGPT 型の併記、`jwks_uri` あり | 拒否 | 受理 | 受理 |
| 同じ併記、鍵の宣言なし | 拒否 | 受理 | 受理 |
| 単数形が空文字で配列にも空文字と `none` がある | 拒否 | 受理 | 拒否 |
| 配列が `["none"," NONE "]` | 受理 | 受理 | 拒否 |
| 単数形 `none` に `client_secret`、`client_secret_expires_at`、`jwks` と `jwks_uri` の同時記載をそれぞれ加えた3通り | 受理 | 受理 | 受理 |

**最初の修正に、方式名の空文字・空白・制御文字を拒否する条件を含める。** 最小差分の `!choices.iter().any(…)` を次の式に置き換えた一時コピーで、通常の OAuth 29件、上の2表、4通りの認可から失効まで、本文サイズの試験が通った。ブラウザーの2サーバー試験は最小差分で行った。

```rust
choices.iter().all(|m| !m.is_empty()
    && !m.chars().any(|c| c.is_whitespace() || c.is_control())
    && !m.starts_with("client_secret"))
```

方式名だけでは、上の表にある文書の禁止項目や鍵の不足を検出できない。これらは [文書自体の検証](cimd.md#検証の強化を分けて扱う)の対象にする。ここでの「受理」は CIMD の読み取りと検査が通ることを表し、トークン交換で秘密情報を認証に使えることを意味しない。

### 認可から失効まで

1. [BrowserTest](../../../crates/auth/src/oauth/tests.rs#L34-L48) の一時 Fjall、架空の利用者・セッション・Book を使った。取得した公開文書を固定し、該当の `client_id` へのネットワーク応答だけを 200、`application/json`、`no-store` に差し替えた。両版で同じデコード処理とルーターを使った。
2. [試験用の認可要求](../../../crates/auth/src/oauth/tests.rs#L159-L176)に `response_type=code`、S256、`documents:read`、ChatGPT の識別子と登録済みの戻り先、試験用 `state` を設定。発行者直下と `/sousarcv3` のそれぞれで MCP と REST の計4組を比較した。
3. 4組とも Cookie なしでは両版がログイン案内を返した。テストセッションありでは現行が 400 の単独 JSON、試験版が同意画面。試験版でも登録と異なる戻り先は 400 `invalid_client` だった。
4. 試験版で対象を許可し、HTML の手動リンクに入る戻り先、`code`、元の `state`、配置パス込みの `iss` を照合した。リンクへの通信は行わず、コードをローカルで [交換](../../../crates/auth/src/oauth/tokens.rs#L214) した。
5. [oauth_access](../../../crates/auth/src/oauth/tokens.rs#L546) で指定リソースだけに使えることを確認した。[更新](../../../crates/auth/src/oauth/tokens.rs#L395)に `client_secret`、`client_assertion`、`client_assertion_type`、`token_endpoint_auth_method` を個別に追加すると拒否された。正常な更新で更新トークンが交代し、旧アクセストークンが利用不能になった。[失効](../../../crates/auth/src/oauth/tokens.rs#L495)後は新しいアクセストークンも拒否された。

外部ネットワークを使わずに回帰試験を追加する場合は、[既存の試験用文書](../../../crates/auth/src/oauth/tests.rs#L285)の識別子・戻り先を保ち、次の項目を設定する。登録済みの `none` 単独、JWT 単独、配列と単数形の食い違いも対照群として残す。

```json
{
  "token_endpoint_auth_method": "private_key_jwt",
  "token_endpoint_auth_methods_supported": ["none", "private_key_jwt"],
  "jwks_uri": "https://tools.example.org/jwks.json",
  "response_types": ["code"],
  "grant_types": ["authorization_code", "refresh_token"]
}
```

<a id="content"></a>

## Content の中継

[既存のループバック試験](../../../crates/content/src/public_routes_tests.rs#L1-L27)を隔離したコピーで拡張し、上流を固定応答にした。直下と `/sousarcv3`、認可 GET・POST の4組で同じ結果になった。

- `Accept` の未指定は上流で `*/*`、`application/json` と `text/html` はそれぞれ維持された。2行で送った `text/html` と `application/json;q=0.1` も両方届いた。
- 上流の HTTP 400、本文、型、CSP、Pragma は維持され、公開応答には `no-store` と `no-referrer` があった。上流の `Vary: Accept` は消えた。[応答ヘッダーの一覧](../../../crates/content/src/main.rs#L87-L104) と [OAuth 用の追加分](../../../crates/content/src/main.rs#L457-L469) のどちらにも `Vary` はない。
- [Content の本文上限](../../../crates/content/src/main.rs#L51)を超える場合は 413、ローカルの上流へ接続できない場合は 502。どちらも `Accept: text/html` に対して JSON と Web 用の既定 CSP を返した。認可の HTML を返すなら Content 自身のエラーも対象にする。

<a id="browser"></a>

## ブラウザーでの確認

Playwright 1.65.1 の Chromium 159.0.8154.6、Firefox 159.0、WebKit 27.2 でページの JavaScript を無効にした。二つの検証を別々に行った。

| 検証 | 結果 |
| --- | --- |
| [見本](mock.html) 8画面 × 320・390・820・1280 CSS px × 3エンジン | 96表示で外部通信・横方向のはみ出し・コンソールエラーなし。390 px はダーク、ほかはライト。問い合わせ欄を開き、320 px では長さ約2,000文字の試験用 URL も折り返した。 |
| 320 px でのキーボード操作 | Tab と Shift+Tab で2本のログインリンクを移動。Enter で遷移、Space と Enter で問い合わせ情報を開閉できた。同意欄と操作ボタンのフォーカス表示を確認。Chromium では強制色も試した。 |
| 別サイトからの初回遷移と続行 | ループバック HTTPS の2サイトで `SameSite=Strict` の Cookie は最初の遷移で届かず、同じサイトの続行リンクで届いた。 |
| 同意フォームの POST | HTTP `Referrer-Policy: no-referrer` と画面側の `strict-origin` を併用すると `Origin` は同一オリジン、`Referer` はオリジンのみ。画面側の指定を外した対照試験では全エンジンで `Origin: null` となり、模擬サーバーが 403 を返した。[実際の照合条件](../../../crates/auth/src/oauth/consent.rs#L251-L255)にも合致しない。 |
| 許可、対象未入力での拒否 | `form-action 'self'` の下で、200 HTML の即時遷移が動作した。模擬コールバックは選択に応じたコードまたは拒否と `state`・`iss` を受け取り、`Referer` はなかった。 |
| 自動遷移を止め、CSS 末尾に空白を1バイト足した場合 | CSS のハッシュが一致せず装飾は遮断された。許可の送信と `rel="noreferrer"` の手動リンクは使えた。 |
| 対象入力を誤った後の「戻る」 | 400 画面から戻ると3エンジンとも GET を再実行し、`autocomplete="off"` の欄は空になった。新しい画面で再入力できた。GET・POST のどちらも `Accept` に `text/html` を明示し、`*/*` より優先した。 |

見本は単独ファイルで、画面切替はページ内リンク。後半の通信試験では別途、ローカル HTTPS の2サイトと簡略化した同意フォームで、現行と同じ参照元ポリシーと提案するハッシュ付き CSP を使った。実アプリの新規ログインや実際の ChatGPT への自動遷移、画面読み上げ、実機での拡大表示は未検証。

<a id="size"></a>

## 長い認可 URL とテストの読取上限

[現行の認可 GET](../../../crates/auth/src/oauth/consent.rs#L101-L105)は内部 URI が8,192バイトまで、`state` が1,024バイトまで。`/sousarcv3` の MCP を指定する試験で、追加の未使用項目を使って内部 URI をちょうど8,192バイトにそろえた。英字で埋めた場合のログイン案内は17,097バイト、符号化済みの記号では22,315バイト、区切り記号を多く含む場合は64,065バイトだった。いずれもローカルのルーターで HTTP 200。

[ログイン案内](../../../crates/auth/src/oauth/consent.rs#L133-L151)が元の要求を2本のリンクに変換し、URL 符号化や HTML エスケープで出力が増える。[32 KiB](../../../crates/auth/src/oauth/tests.rs#L217) は既存テストの読取上限。HTTP の配信上限を示す数値ではない。実装時は境界試験だけに十分な有限の上限を設け、8,193バイトの拒否も試す。[フォームなどの受信上限](../../../crates/auth/src/oauth.rs#L124)は変えない。

## 既存テストと範囲

基点の既存テストは計66件成功。Rust の通常試験はリポジトリ直下、Web は同じ版のコピーにロック済み依存を導入してから実行した。

| 対象 | 方法 | 成功 |
| --- | --- | ---: |
| 認可、交換、更新、失効、管理 | `cargo test --locked --offline -p sousarc-auth oauth:: --no-fail-fast` | 29 |
| 上の実行で除外された DB 試験 | 一時 PostgreSQL 18.7 を Unix ソケット限定で起動。空の DB を各試験に用意し、`SOUSARC_TEST_POSTGRES_URL` を設定して `postgres_audited_consent_and_replay` と `postgres_migrated_oauth_family_revocation` を個別に `-- --ignored` で実行。試験後に停止 | 2 |
| 公開経路 | `cargo test --locked --offline -p sousarc-content public_routes_tests::` | 6 |
| ログイン後の復帰、配置パス、外部 API | `web/` で `npm ci --offline --ignore-scripts` の後、`node --test tests/public-path.test.ts tests/external-api-options.test.ts` | 23 |
| Fjall の既存 HTTPS 試験 | [開発用ビルド](../../implement/run.md#ビルドとローカル設定)後に `npm --prefix web run test:e2e -- --project=fjall oauth-cimd.spec.ts public-url.spec.ts external-api-options.spec.ts --grep OAuth` を実行。別配置、検出・認可開始、ログイン後の復帰、接続管理を確認 | 6 |

方式の最小変更を入れた一時コピーでも、通常の OAuth 29件と調査用3件が成功した。上表には重複計上していない。試験用コードは本体に追加していない。[専用の公開 CIMD かトンネルが必要な既存 E2E](../../../web/tests/e2e/oauth-cimd.spec.ts#L31-L36) 4件は条件によりスキップ。上記の追加ブラウザー試験では既存の ChatGPT 公開文書を読み、ローカルの同意画面まで確認した。利用者の実接続は操作していない。
