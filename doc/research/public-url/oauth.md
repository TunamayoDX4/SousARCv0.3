# 指定パスで公開する場合の OAuth 認可サーバー

**実装前の調査記録**　2026年12月30日。本文の「現行」は調査時点の `03718657` を指す。SousARC v0.3 の外部 REST API と MCP について[公開 URL の変更案](README.md)を検討した。実装後の[検出経路と 401 の仕様](../../implement/public-url.md#oauth-と検出)と[接続手順](../../implement/external-api.md#oauthクライアントを接続する)を参照。

**権威サーバー内の認可サーバーを引き続き使い、公開 URL を発行者識別子（`issuer`）にする。** `https://www.tmdx4-lab.jp/sousarcv3` なら、認可・トークン交換・失効はすべて `/sousarcv3/oauth/` 配下に置ける。自動検出には同じホストの `/.well-known/` 配下に下記の3経路を確保する。別プロセスや外部 IdP を追加する必要はない。

現行の[権威サーバー](../../../crates/authority/src/main.rs#L275-L282)は [OAuth ルーター](../../../crates/auth/src/oauth.rs#L41-L83)と通常のログイン API を別々に登録し、[Content](../../../crates/content/src/main.rs#L624-L679) が公開側の入口を持つ。OAuth は外部アプリに利用者が選んだ Book または Workshop の操作を許すためのもの。自動検出の経路を確保できなくても、Web ログインと個人トークン（PAT）による API 利用はそれぞれ独立して試験できる。

## 発行者と公開経路

[設定案](README.md)の `auth.public_origin` を `https://www.tmdx4-lab.jp`、新設する `auth.public_path` を `/sousarcv3` とする。権威側で両者を連結した値が、Content の `content.public_url` から末尾のスラッシュを除いた値と一致することを配備時に確認する。

| 用途 | 公開値 |
| --- | --- |
| 認可サーバーの `issuer`、保護リソースの `authorization_servers` の唯一の要素、認可応答の `iss` | `https://www.tmdx4-lab.jp/sousarcv3` |
| GET で認可開始、POST で同意・拒否 | `https://www.tmdx4-lab.jp/sousarcv3/oauth/authorize` |
| POST でコード交換・更新 | `https://www.tmdx4-lab.jp/sousarcv3/oauth/token` |
| POST で失効 | `https://www.tmdx4-lab.jp/sousarcv3/oauth/revoke` |
| REST の `resource` | `https://www.tmdx4-lab.jp/sousarcv3/api/v1/external` |
| MCP の `resource` | `https://www.tmdx4-lab.jp/sousarcv3/api/v1/mcp` |
| ブラウザーの `Origin`、WebAuthn のオリジン | `https://www.tmdx4-lab.jp` |

発行者をホストだけにすると、直下の別サービスと同じ認可サーバー検出先を使うことになる。パスを含めれば両者を区別できる。これは同じホストの [Cookie と保存領域](impact.md#auth)を隔離する仕組みではない。配置パスを省略したときは現行の発行者とリソース識別子を保つ。

<a id="discovery"></a>
## 前段プロキシと Content での自動検出

`www.tmdx4-lab.jp` の前段から、通常の `/sousarcv3/` 配下に加えて次の GET を完全一致で Content に渡す。Content は[権威側の既存経路への対応表](impact.md#oauth)に従って内部転送する。公開側の応答はどれも認証不要の `200 application/json` とし、ログインや HTML へ転送しない。

| 公開する GET | 応答で照合する値 |
| --- | --- |
| `/.well-known/oauth-authorization-server/sousarcv3` | 上表の `issuer`、認可・トークン・失効の各 URL |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp` | MCP の `resource` と `authorization_servers`。書き込み権限を含めない |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/external` | REST の `resource` と `authorization_servers`。REST 用の権限を提示 |

[RFC 8414 §3](https://www.rfc-editor.org/rfc/rfc8414.html#section-3) と [RFC 9728 §3](https://www.rfc-editor.org/rfc/rfc9728.html#section-3) ではホストとパスの間に検出用の文字列を挿入する。`/sousarcv3/.well-known/oauth-authorization-server` だけを用意しても検出できない。直下用の汎用 URL や他サービスの `/.well-known/` を奪わない。現行の[メタデータ](../../../crates/auth/src/oauth.rs#L119-L149)に OpenID Connect の機能はなく、MCP クライアントの代替探索先に合わせて OIDC の文書を新設する必要もない。

**前段で3経路を確保できない場合**はリソースごとに判断する。認可サーバー用と MCP 用の2本が通れば MCP の経路を検証できる。REST 用も通せて初めて両方を対象にできる。認可サーバー用を通せない場合、同じ発行者で RFC 8414 による自動検出はできない。エンドポイントを手動指定できる個別クライアントの動作は別途確認し、自動検出が要件なら前段の設定変更か専用ホストを選ぶ。

<a id="challenge"></a>
## 401 からの検出は MCP と REST で分ける

**MCP**　未認証で `POST /sousarcv3/api/v1/mcp` を送ると、次のように返す案とする。クライアントはこの URL から MCP のメタデータを取得し、`authorization_servers` にある発行者を使って認可サーバーを検出する。

```http
HTTP/1.1 401 Unauthorized
WWW-Authenticate: Bearer resource_metadata="https://www.tmdx4-lab.jp/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp"
```

[対応する2版](../../../crates/mcp/src/lib.rs#L10-L11)のうち [MCP 2025-06-18](https://modelcontextprotocol.io/specification/2025-06-18/basic/authorization) は 401 のヘッダーを要求し、[2025-11-25](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization) はヘッダーを優先して、ない場合に既知の URL を探索する。両方のためにヘッダーと検出経路を用意する。[旧検索委任の分岐](../../../crates/content/src/mcp.rs#L21-L38)は別に試験する。

**REST**　[現行の配信試験](../../../web/tests/e2e/external-api.spec.ts#L60-L75)は `QUERY /api/v1/external/search` の 401 に `/api/v1/external` 用の検出 URL が含まれることを確認する。[RFC 9728 §3.3](https://www.rfc-editor.org/rfc/rfc9728.html#section-3.3) は、ヘッダーから取得した文書の `resource` と実際に要求した URL の一致を求める。末尾の `/search` が異なるため、厳密に検証するクライアントはその文書を利用できない。直下でも生じる問題で、両方に配置パスを足しても解消しない。

- REST クライアントには上表の REST 基点を設定し、そこから RFC 9728 の検出 URL を組み立てて取得する手順を案内する。検索、文書、画像ごとにトークンの対象を変えない。
- 子パスの 401 では Bearer チャレンジを維持し、基点用の `resource_metadata` を省く案を推奨する。[現行のヘッダー生成](../../../crates/authority/src/external.rs#L95-L135)と[Content の中継](../../../crates/content/src/external/authority.rs#L61-L74)を通して確認する。既存のヘッダー依存クライアントと試験に影響するため、変更の採否は直下互換の確認と分けて決める。
- どちらも認証情報なしと無効なトークンを区別する。[現行処理](../../../crates/authority/src/external.rs#L152-L169)は未指定でも `invalid_token` を返す。[RFC 6750 §3.1](https://www.rfc-editor.org/rfc/rfc6750.html#section-3.1) に沿い、未指定時はエラー情報を省き、無効・期限切れの場合に `invalid_token` を付ける改善案とする。

## 認可開始から失効までの変更箇所

| 段階 | 変更案と現行の根拠 |
| --- | --- |
| Content の転送 | 配置パスを一度だけ取り除いてから [OAuth の判定](../../../crates/content/src/main.rs#L201-L209)、[ヘッダーの転送](../../../crates/content/src/main.rs#L323-L345)、[CSP 等の応答処理](../../../crates/content/src/main.rs#L393-L403)を行う。`Authorization` を落として権威側の[クライアント認証方式の検査](../../../crates/auth/src/oauth.rs#L298-L301)をすり抜けないようにする。 |
| ログインと続行 | [ログイン案内](../../../crates/auth/src/oauth/consent.rs#L126-L147)は `/sousarcv3/?oauth_return=…` を開く。値はクエリ付きの `/sousarcv3/oauth/authorize` をエンコードする。[Web の判定](../../../web/src/auth/oauthReturn.ts#L1-L8)は配置ごとのパス完全一致、単一値、断片・制御文字なしを保つ。[ログイン後](../../../web/src/auth/Account.tsx#L245-L249)と「ログイン済みのアカウントで続ける」の両方を確認する。 |
| 同意とコールバック | [フォーム](../../../crates/auth/src/oauth/consent.rs#L184)の送信先にパスを付ける。[POST の Origin 検査](../../../crates/auth/src/oauth/consent.rs#L242-L252)はオリジンだけで行う。[許可・拒否](../../../crates/auth/src/oauth/consent.rs#L334-L355)ともに `state` があれば保持し、`iss` を発行者と完全一致させる（[RFC 9207 §2](https://datatracker.ietf.org/doc/html/rfc9207#section-2)）。外部アプリの `client_id` と [CIMD で許可する redirect_uri](../../../crates/auth/src/oauth/cimd.rs#L107-L123) に SousARC の配置パスを足さない。 |
| コード交換と更新 | [認可開始](../../../crates/auth/src/oauth/consent.rs#L118-L125)と[交換・更新](../../../crates/auth/src/oauth/tokens.rs#L157-L170)で [resource_path](../../../crates/auth/src/oauth.rs#L271-L279) を共用する。設定から生成した2つの完全な URL のどちらかだけを認め、内部には従来の論理パスを返す。[コード](../../../crates/auth/src/oauth/tokens.rs#L212-L231)と[更新トークン](../../../crates/auth/src/oauth/tokens.rs#L395-L405)の保存値との一致、PKCE S256、単回利用と更新時のローテーションを維持する。 |
| API 利用 | [アクセストークンの検査](../../../crates/auth/src/oauth/tokens.rs#L530-L560)も同じ生成規則で保存済みの `resource` と比較する。REST と MCP 間や配置間の転用を拒否する（[RFC 8707 §2](https://datatracker.ietf.org/doc/html/rfc8707#section-2)）。[PAT との分岐](../../../crates/authority/src/external.rs#L138-L169)と [MCP の Host・Origin 照合](../../../crates/mcp/src/transport.rs#L265-L324)は維持する。 |

Graphify では `exchange` から `exchange_code`・`rotate` への呼び出しは `EXTRACTED`、`authorize`・`exchange` から `resource_path` へは `INFERRED`。上表のソースで各呼び出しを確認した。

<a id="migration"></a>
## 移行と切戻し

**公開 URL が同じなら再認可は不要。** 直下から指定パスへの移動、別パスへの移動などで `resource` が変わる連携は、次の順で移す。

1. 旧環境で認可開始と更新を止め、旧接続を確認する。旧 URL に戻しても使わせない接続は切替前に解除する。クライアントは旧発行者の `/oauth/revoke`、所有者は[連携一覧からの解除](../../../crates/auth/src/oauth/management.rs#L125-L162)を使う。[失効処理](../../../crates/auth/src/oauth/tokens.rs#L483-L526)は未知のトークンにも 200 を返すため、応答コードだけで失効を判断しない。
2. 設定と経路を一緒に切り替え、クライアントの API 基点・発行者・検出情報を更新して再認可する。旧トークンを新しい発行者へ送らず、[保存済みの許可](../../../crates/auth/src/oauth/grants.rs#L13-L42)の URL を一括置換しない。進行中の認可は開始からやり直す。
3. 切戻しでは失効後の状態を維持する。URL の不一致だけで拒否された許可は、旧設定に戻すと有効期限内に再び使える可能性がある。失効前のバックアップを復元した場合も再確認する。[現行の期限](../../../crates/auth/src/oauth/tokens.rs#L15-L18)はコード5分、アクセス最大15分、更新可能な許可は最大30日。移行後も一覧には[期限内の旧接続](../../../crates/auth/src/oauth/management.rs#L108-L120)が残り得る。

## 受入試験に追加する項目

- 直下・`/sousarcv3`・多段パスで、MCP の 401 と REST 基点からそれぞれ検出を開始する。各 JSON の値まで照合し、別パス、末尾スラッシュ違い、他サービスの発行者を受け入れない。検出経路が一つ欠けた場合も対象を切り分ける。
- [配信試験](../../../web/tests/e2e/external-api.spec.ts#L52-L86)で発行者とオリジンを別変数にする。REST 子パスのヘッダー変更案は既存の期待値と分けて検証する。旧検索委任、PAT、通常ログインも回帰確認する。
- [公開 CIMD 試験](../../../web/tests/e2e/oauth-cimd.spec.ts#L72-L103)の `/oauth/token` や `/api/v1/mcp` は先頭のスラッシュで配置パスを失うため、検出した絶対 URL を使う。ログイン復帰、許可・拒否の `iss`、コード交換、更新、相互転用の拒否、クライアントと所有者の双方からの失効を確認する。
- 移行前に発行したコード・アクセス・更新トークンを試験用に用意し、新配置では拒否、切戻し後も明示的に解除した接続は拒否されることを確かめる。

今回の調査は仕様とソースの照合まで。対象ホストの経路設定、個別クライアントの互換性、公開 CIMD を使った動作は未確認。

[公開 URL の設定案](README.md) ／ [影響範囲](impact.md#oauth) ／ [全体の受入試験と移行計画](verification.md)
