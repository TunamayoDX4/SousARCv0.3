# ChatGPT の CIMD と公開クライアントの認証方式

2027年1月1日調査。SousARC v0.3 の基点は `8fe42ba1cb84d65324e5c656eded58ddd82db2f3`。

**修正案は、ChatGPT の CIMD にある配列から共通の方式 `none` を選ぶこと。** 認可・コード交換・更新で同じ判定を使う。`none` はトークン要求にクライアントの秘密情報を要求しない公開クライアント方式を指す。利用者のログイン、対象への同意、認可コードの PKCE S256 は引き続き必要になる。[検証記録](verification.md#reproduction)に現行との比較を示す。

## 公開資料と仕様の根拠

[ChatGPT の公開 CIMD](https://chatgpt.com/oauth/client.json) は `token_endpoint_auth_methods_supported` に `["none", "private_key_jwt"]`、`token_endpoint_auth_method` に `"private_key_jwt"` を記載している。公開鍵の参照先 `jwks_uri`、`response_types` の `code`、`grant_types` の `authorization_code` と `refresh_token` も確認した。

[OpenAI の認証資料](https://developers.openai.com/plugins/build/auth#client-registration)では、配列はクライアントが使える方式の一覧で、順序に優先度はない。単数形は旧実装向けの希望値で、サーバーも対応する場合に優先する。[SousARC の認可サーバー](../../../crates/auth/src/oauth.rs#L146-L161)が公開する配列は `["none"]` なので、共通の方式は `none` だけになる。ChatGPT は[認可コードの保護に S256 を使う](https://developers.openai.com/plugins/build/auth#support-the-authorization-code-flow)。

[ChatGPT の接続方式](https://developers.openai.com/plugins/build/auth)によっては、`https://chatgpt.com/oauth/{callback_id}/client.json` と `https://chatgpt.com/connector/oauth/{callback_id}` の組を使う。公開文書の固定 URL は再現用の一例。実装は受け取った `client_id` と CIMD 内の識別子を照合し、その文書に登録された戻り先だけを許す。ChatGPT のドメインや特定の戻り先を例外登録しない。

- [SousARC の参照版](../../implement/external-api.md#L242)である [CIMD ドラフト03 §5](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document-03#section-5)は、配列の認識と、併記した単数形の値が配列に含まれることを必須とする。配列が欠ける場合は単数形を参照でき、両方が欠ける場合は `none` とする。共通の方式がない場合と、`none` でトークン要求にクライアント認証を付けた場合は `invalid_client` で拒否する。[§5.1 の例](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document-03#section-5.1)も、サーバーが `private_key_jwt` に対応しない場合は `none` を選ぶ。
- OpenAI が参照する [MCP SEP-3149](https://github.com/modelcontextprotocol/modelcontextprotocol/pull/3149) は提案段階。[移行案の判定例](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/2e081a04159ef2fce1482718443da0f0b96fa8c8/seps/3149-require-token-endpoint-auth-methods-supported-in-cimd.md#deprecated-declarations)では、新規公開時に配列を必須とし、移行中は単数形のみの文書と両方を省略した文書を許す。移行後は配列のない文書を拒否する案なので、採択時に互換性を再評価する。
- [ドラフト03 §4.1](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document-03#section-4.1)は `client_secret`、`client_secret_expires_at`、共有秘密を使う認証方式、秘密鍵の掲載を禁じる。`jwks` と `jwks_uri` は併記できない。

## 現行の拒否理由と修正箇所

[Client::validate](../../../crates/auth/src/oauth/cimd.rs#L66-L79) は「単数形が省略または `none`」と「配列が省略または `none` を含み `client_secret` で始まる値がない」の両方を要求する。ChatGPT は前者を満たさず、[Error::Client](../../../crates/auth/src/oauth/cimd.rs#L105) が [`invalid_client`](../../../crates/auth/src/oauth.rs#L254-L257) になる。この時点ではトークン交換や署名の検証に進んでいない。

判定は `Client::validate` に集約する。[Clients::get](../../../crates/auth/src/oauth/cimd.rs#L362-L393) は有効なキャッシュを使い、取得時は [remember](../../../crates/auth/src/oauth/cimd.rs#L415-L440) が検証してから最大300秒保存する。呼び出し元は[ログイン後の認可 GET](../../../crates/auth/src/oauth/consent.rs#L155-L160)、[コード交換](../../../crates/auth/src/oauth/tokens.rs#L251-L255)、[更新](../../../crates/auth/src/oauth/tokens.rs#L443-L446)。[同意 POST](../../../crates/auth/src/oauth/consent.rs#L264-L277) は検証済みの保留情報を使う。

## SousARC の推奨判断と検証表

配列があれば全要素の型と値を検査し、単数形との整合を確認してから `none` の有無を判定する。配列の欠落時だけ単数形を方式の選択に使う。単純に条件を OR にすると、例えば単数形 `none` で配列が `["private_key_jwt"]` だけの場合にも通り得る。以下は他の項目が正常な場合の期待値。拒否時は `invalid_client` とし、文書をキャッシュしない。

| 単数形 | 配列 | 期待値 |
| --- | --- | --- |
| `private_key_jwt` | `["none", "private_key_jwt"]` | `none` で許可。逆順も同じ |
| 省略または `none` | `["none"]` または上記の2方式 | `none` で許可 |
| 省略または `none` | 省略 | `none` で許可。既存クライアントとの互換性を保つ |
| `private_key_jwt` | 省略 | 拒否。共通の方式がない |
| 省略または `private_key_jwt` | `["private_key_jwt"]` | 拒否。共通の方式がない |
| `private_key_jwt` | `["none"]` | 拒否。単数形が配列にない |
| `none` | `[]`、`null`、`"none"`、`["none", 1]` | 拒否。空配列や型の誤りを欠落扱いしない |
| `null`、数値、配列、空文字 | `["none"]` | 拒否。単数形の不正な値も検出する |
| 省略 | `["none", "none"]`、`["none", "example_unknown"]` | `none` で許可。重複や未対応の追加方式を選択に使わない |
| 省略 | `[" NONE "]`、`["none", " NONE "]` | 拒否。空白除去や大文字小文字の変換で方式を補わない |
| 任意 | `["none", "client_secret_basic"]` など | 拒否。どちらの欄でも `client_secret` で始まる方式を禁止する |

### 検証の強化を分けて扱う

- **最初の修正で維持する制約**　[認証欄の型検査](../../../crates/auth/src/oauth/cimd.rs#L38-L63)と[生の JSON からの読み取り](../../../crates/auth/src/oauth/cimd.rs#L551-L556)を保つ。既知の単数形や配列のキーが重複したら、値が同じでも拒否する。[RFC 8259 §4](https://datatracker.ietf.org/doc/html/rfc8259#section-4) が指摘する解釈差を避けるため、重複キーは JSON 文字列のまま試験する。単数形と配列が一致しても空の方式名や空白・制御文字を含む値は拒否する。[最小差分と追加検査の比較](verification.md#malformed)では、これを省くと空の単数形を新たに受け入れる場合があった。
- **追加する文書検査**　現行の `Client` が読み飛ばす `client_secret` と `client_secret_expires_at` は、値にかかわらず存在すれば拒否する。JWT 方式の宣言と鍵の関係はドラフト03 §4.1・§5 に照らし、`private_key_jwt` を併記した文書には `jwks` と `jwks_uri` の片方だけを求める案を別に試験する。公開鍵の取得や JWT 検証は `none` には不要。将来、JWT 方式も公開する場合は、対応クライアントに署名を要求する規則を再検討する。
- **互換性の判断**　[IANA の登録名](https://www.iana.org/assignments/oauth-parameters/oauth-parameters.xhtml#token-endpoint-auth-method)だけを許す案や配列内の重複を一律拒否する案は、現行で通る文書にも影響する。ドラフト03 §5 では未対応の別方式があることだけを失敗理由にしないよう勧めている。今回の修正では、有効な共通方式がある限り、禁止された方式を除いて未対応の追加方式を無視する。API が実際に受け付ける方式は `none` に限定する。

## 実装時の受入条件

| 検証箇所 | 確認する結果 |
| --- | --- |
| [CIMD 単体試験](../../../crates/auth/src/oauth/cimd.rs#L761-L784) | 上表を追加し、既存の単独 `private_key_jwt` 拒否と[両欄省略時の成功](../../../crates/auth/src/oauth/cimd.rs#L848-L858)を維持する。 |
| [認可と交換](../../../crates/auth/src/oauth/consent.rs#L107-L120) | [試験用 CIMD](../../../crates/auth/src/oauth/tests.rs#L285-L288)の単数形 `none` と ChatGPT 型の併記で同意から交換まで通る。S256 以外、[誤った verifier・client_id・resource・戻り先・コード再利用](../../../crates/auth/src/oauth/tests.rs#L687-L708)は拒否する。[交換時の照合](../../../crates/auth/src/oauth/tokens.rs#L223-L242)を維持する。 |
| [トークン要求の検査](../../../crates/auth/src/oauth/tokens.rs#L152-L184) | 交換と更新の両方で、[Authorization ヘッダー](../../../crates/auth/src/oauth.rs#L341-L346)や `client_secret`、`client_assertion`、`client_assertion_type`、`token_endpoint_auth_method` の付加を拒否する。[既存試験](../../../crates/auth/src/oauth/tests.rs#L869-L903)を有効なコードと更新トークンでも確認する。 |
| [権限と更新](../../../crates/auth/src/oauth/tests.rs#L995-L1070) | キャッシュ期限後に `none` を削除した文書を再取得すると、認可・未使用コードの交換・更新がすべて失敗する。戻り先、scope 上限、更新許可の再検証と[更新トークンの交代・再利用拒否](../../../crates/auth/src/oauth/tests.rs#L784-L810)を維持する。 |
| [ブラウザー試験](../../../web/tests/e2e/oauth-cimd.spec.ts#L31-L36) | [試験用の単数形 `none`](../../../web/tests/e2e/cimd-tunnel.ts#L91-L98)と併記の両方で、REST・MCP の[同意と交換](../../../web/tests/e2e/oauth-cimd.spec.ts#L124-L141)、[更新と失効](../../../web/tests/e2e/oauth-cimd.spec.ts#L219-L242)を確認する。 |

## 未確認事項

[隔離した検証](verification.md#reproduction)では公開文書の取得と認可ルーターでの再現を分けた。実装後の試験、実際の ChatGPT が送る要求と接続結果は未確認。既存のブラウザー試験は[ループバックの戻り先](../../../web/tests/e2e/oauth-cimd.spec.ts#L107-L117)を使うため、ChatGPT 型の文書を使う場合も、ブラウザー試験では試験用の URL と戻り先を保つ。
