# 指定パスでの公開に伴う変更箇所

[方針と設定例](README.md) ／ [受入試験と移行](verification.md)

調査基点は `037186573526fbf90bfbd90e9de61643d86f79da`。リンクの行番号はこの版を指す。以下は実装前の静的調査から得た現状と実装案。実装後の設定と経路は[指定パスでの公開](../../implement/public-url.md)を参照。`O` は公開オリジン、`P` は配置パス（直下なら空、例は `/sousarcv3`）。

<a id="config"></a>
## 1. 設定とインストーラ

[設定の分割](../../../crates/installer/src/config.rs#L623-L659)では `[auth]` は権威側だけに入り、[Content の設定型](../../../crates/config/src/server.rs#L60-L67)には含まれない。実配備の[権限試験](../../../scripts/test-system-deployment.sh#L95-L96)も他方の TOML を読めないことを確認する。[公開オリジンの検証](../../../crates/config/src/auth.rs#L144-L192)と[内部接続先の検証](../../../crates/config/src/server.rs#L212-L241)はどちらもサブパス入り URL を拒否する。

| 実装時の担当 | 変更案 |
| --- | --- |
| `sousarc-config` | [Content](../../../crates/config/src/server.rs#L107-L133) に任意の `public_url`、[AuthConfigInput](../../../crates/config/src/auth.rs#L44-L55) に任意の `public_path` を追加。検証済みのオリジンとパスを分け、通常の公開パス、画面の絶対 URL、OAuth の識別子を用途別に生成する。[起動と検査](../../../crates/config/src/server.rs#L498-L514)で同じ検証を使う。 |
| 設定生成・編集 | [テンプレート](../../../examples/local.toml#L16-L35)は省略を既定にし、[設定画面](../../../crates/installer/src/settings/draft/specs.rs#L287-L307)に任意 URL 欄を設ける。両方の設定を編集する場合は `P` を権威側へ反映する差分も確認する。オリジンの不一致は明示し、RP ID や証明書を自動変更しない。 |
| 省略に戻す操作 | [URL の確定条件](../../../crates/installer/src/display.rs#L55-L70)と[入力確定](../../../crates/installer/src/settings/editor.rs#L845-L858)では空文字を確定できない。任意欄に削除操作を用意し、直下に戻すときは派生した `public_path` も削除する。必須 URL 欄の検査は維持する。 |
| 検査・更新 | [検査結果](../../../crates/config/src/server.rs#L193-L209)に公開設定を加え、[両役割の検査](../../../crates/installer/src/checks/startup.rs#L453-L504)で `O` と `P` を照合する。公開ポートと待受ポートの差だけでは失敗させない。[非対話更新](../../../crates/installer/src/settings/operations.rs#L60-L79)は既存の設定原文を維持し、不整合を無断修復しない。 |

<a id="content"></a>
## 2. Content の入口と内部転送

[現行ルーター](../../../crates/content/src/main.rs#L624-L700)は `/`、`/assets`、`/api/v1`、`/oauth`、検出用の4経路を個別に登録する。前段だけで配置パスを削っても、ブラウザーが発行する URL は直らない。

1. `P` が空なら現行の入口を使う。指定時は `P` の完全一致で GET・HEAD を `P/` に誘導し、リダイレクト先には設定由来のパスと元のクエリだけを使う。`P/` とその配下を既存の画面・アセット・API・OAuth 処理に渡す。検出用経路は[別に登録する](#oauth)。
2. 区切りごとに照合し、`P` を一度だけ除いた URI を内側に渡す。[Axum のネスト](https://docs.rs/axum/latest/axum/struct.Router.html#method.nest)では内側から見える URI が変わるため、`P` と `P/` の両方を固定版で試験する。[転送先の組み立て](../../../crates/content/src/main.rs#L183-L223)には元の公開 URI を戻さない。クエリをデコードし直さず、内部宛先とパス検査を維持する。
3. [本文上限・ヘッダーの選択](../../../crates/content/src/main.rs#L288-L355)、[ダウンロードと OAuth の応答](../../../crates/content/src/main.rs#L377-L403)、[検索キャッシュ](../../../crates/content/src/main.rs#L221-L255)、[辞書配信](../../../crates/content/src/search_dictionary.rs#L69-L99)はすべて除去後のパスで判定する。`QUERY` と [`OPTIONS` の応答](../../../crates/transport/src/query.rs#L36-L64)も維持する。
4. [外部 REST](../../../crates/content/src/external.rs#L73-L125)、通常の MCP、検索のセッション経路は [`/internal/external/{channel}`](../../../crates/content/src/external/authority.rs#L102-L118) を使う。[旧 MCP 委任だけが通常の中継へ進む](../../../crates/content/src/mcp.rs#L21-L38)。内部経路は公開せず、外部から受け付けるヘッダーも増やさない。

前段には `Host` または HTTP/2 の `:authority`（公開ポートを含む）、ブラウザーが送った `Origin`、認証・CSRF ヘッダー、メソッド、本文、クエリを保持させる。大きい文書の転送に必要な上限・タイムアウトも確認する。不明なパスや欠損した JS には HTML を返さない。

<a id="web"></a>
## 3. Web のアセットと通信

[アプリの入口](../../../web/index.html#L3)を処理する[本番ビルド](../../../web/package.json#L13)では、[Vite 設定](../../../web/bookSearch.vite.config.ts#L3-L20)に `base` がなく、[既定の `/`](https://vite.dev/config/shared-options.html#base) が使われる。[Vite の相対ベース](https://vite.dev/guide/build.html#relative-base)を使って `base: './'` とし、生成する HTML、CSS、JS からアセットを相対参照する。現行の [CSP](../../../crates/content/src/main.rs#L55-L59) は `base-uri 'none'`。`<base>` やインラインスクリプトを足さず、[署名対象の Web 一式](../../../crates/layout/src/signature/manifest.rs#L57-L76)を配備後に書き換えない。

**動的な通信には別途、共通の URL 生成処理を使う。** 画面は `P/` のみで配信する前提で、起動時にその pathname から `P` を確定する。クエリ・断片は除く。入力はアプリ内の論理パス（例 `/api/v1/images`）に限定し、公開パスへの変換は一度にする。外部 URL、`//` 始まり、親への移動を含むパスは取らない。利用者向けの絶対リンクは正規の公開ホストで開いた画面から生成する。前段では別名の Host を受け入れない。

| 対象 | 現在の組み立て箇所と対応 |
| --- | --- |
| 認証・外部連携の検証画面 | [認証](../../../web/src/auth/api.ts#L99)、[REST のプレビューと送信](../../../web/src/auth/externalApi.ts#L322-L360)、[MCP](../../../web/src/auth/mcpVerifier.ts#L71) に同じ公開パスを使う。[検証時の Cookie 除外](../../../web/src/auth/verifierTransport.ts#L42-L51)を保つ。 |
| 閲覧・編集・検索・参照 | [閲覧と移動](../../../web/src/reader/api.ts#L41-L82)、[書庫](../../../web/src/reader/libraryApi.ts#L33)、[編集](../../../web/src/editor/editorApi.ts#L19-L33)、[タグ](../../../web/src/editor/EditorTagField.tsx#L45)、[検索条件](../../../web/src/reader/useSearchCapabilities.ts#L10)、[参照点検](../../../web/src/references/inspection.ts#L106) を対象にする。注入した `fetcher` 経由も含む。 |
| 画像・ファイル | [画像表示](../../../web/src/images/types.ts#L33)、[画像一覧](../../../web/src/images/imageLibraryApi.ts#L4)、[XHR アップロード](../../../web/src/images/imageLibraryApi.ts#L143)、[文書の転送](../../../web/src/reader/transferApi.ts#L48-L50)、[一括出力](../../../web/src/reader/documentExport.ts#L73) に適用する。ローカルの `blob:` URL は加工しない。 |
| Worker と WASM | [Book 検索](../../../web/src/reader/bookSearch.worker.ts#L32-L70) と [参照の解決](../../../web/src/references/reference.worker.ts#L28-L43) には画面から `P` を明示的に渡し、[辞書](../../../web/src/reader/bookSearchDictionary.ts#L20-L39)と[参照元](../../../web/src/references/sources.ts#L6-L14)の通信に使う。Worker 自身の `assets/` を API の基準にしない。[式](../../../web/src/functions/useFormulaResults.ts#L43)・[説明の計測](../../../web/src/editor/measureDescriptions.ts#L17)も含む4種の Worker と [WASM の初期化](../../../web/src/wasm.ts#L14-L20)は生成物で検証する。 |

<a id="auth"></a>
## 4. 認証とブラウザーの状態

| 用途 | 使う値と理由 |
| --- | --- |
| 本人確認と書き込み元の照合 | [WebAuthn](../../../crates/auth/src/config.rs#L49-L58)、[Origin と CSRF](../../../crates/auth/src/router.rs#L182-L191)、[ML-DSA の署名対象](../../../crates/auth/src/challenges.rs#L792-L803)、[鍵ファイル](../../../web/src/auth/keyFile.ts#L94)、[MCP の Host・Origin 照合](../../../crates/mcp/src/transport.rs#L265-L324) は `O` を維持する。RP ID は従来どおりホスト名または許可された親ドメイン。 |
| 登録・復旧メール | [リンク生成](../../../crates/auth/src/config.rs#L140-L150)に `O + P` を渡し、`https://www.tmdx4-lab.jp/sousarcv3/#auth=email&…` にする。確認値をクエリへ移さず、[受け取った画面](../../../web/src/auth/email.ts#L4-L14)はパスとクエリを保って断片を消す。 |
| Cookie | [事前認証・セッション名](../../../crates/auth/src/router.rs#L20-L22)と[発行属性](../../../crates/auth/src/router.rs#L110-L124)を維持する。[`__Host-` の要件](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie#cookie_prefixes)に従い `Secure`、`Path=/`、Domain なし。前段でも Path を書き換えない。 |
| 保存領域とタブ間通知 | [認証フロー](../../../web/src/auth/flow.ts#L12)、[通知](../../../web/src/auth/Account.tsx#L267)、[タブ](../../../web/src/reader/tabs.ts#L261-L262)、[表示設定](../../../web/src/reader/collectionSettings.ts#L22)、[下書き DB](../../../web/src/editor/draftStore.ts#L30-L39)と[タブ識別子](../../../web/src/editor/draftStore.ts#L56-L65)は直下のキーを維持し、指定時だけ `P` で区別する。ログイン時の[下書き消去](../../../web/src/editor/draftStore.ts#L112-L127)が別の配置に及ばないようにする。 |

キーの区別は誤操作の防止に限られる。[同一オリジンの保存領域](https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Same-origin_policy#cross-origin_data_storage_access)はパスでは隔離されない。別サービスが受け取る Cookie や同一オリジンで動くスクリプトも含めて同居可否を判断する。

<a id="oauth"></a>
## 5. OAuth の公開先と自動検出

**提案は `issuer = O + P`（末尾 `/` なし）。** `iss` と `authorization_servers` にもこの値を使う。オリジン直下の他サービスと認可サーバーの識別子を分けられ、`P` が空なら現行値になる。[現行のメタデータ](../../../crates/auth/src/oauth.rs#L119-L149)で兼用する `origin` の用途を分ける。

[認可サーバーの検出（RFC 8414 第3.1節）](https://www.rfc-editor.org/rfc/rfc8414.html#section-3.1) と [保護リソースの検出（RFC 9728 第3.1節）](https://www.rfc-editor.org/rfc/rfc9728.html#section-3.1) では、ホストと公開パスの間に検出用の文字列を挿入する。前段から Content へ渡す例外は次の完全一致の3本に限定する。`/.well-known/` 全体は転送しない。

| `www.tmdx4-lab.jp` で受ける GET | Content から権威へ渡す既存の GET |
| --- | --- |
| `/.well-known/oauth-authorization-server/sousarcv3` | `/.well-known/oauth-authorization-server` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/external` | `/.well-known/oauth-protected-resource/api/v1/external` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp` | `/.well-known/oauth-protected-resource/api/v1/mcp` |

- 直下配置では汎用の `/.well-known/oauth-protected-resource` を含む[現行の4本](../../../crates/auth/src/oauth.rs#L52-L81)を維持する。サブパス配置で `/sousarcv3/.well-known/…` を自動検出先として案内しない。
- [401 応答の `WWW-Authenticate`](../../../crates/authority/src/external.rs#L120-L133) で MCP の検出 URL を絶対指定する。REST は基点から検出する。子パスの 401 で基点を案内する現行方式には [RFC 9728 の照合上の注意点](oauth.md#challenge)がある。[Content から返すヘッダー](../../../crates/content/src/external/authority.rs#L61-L74)と一致させる。MCP の `resource` は `https://www.tmdx4-lab.jp/sousarcv3/api/v1/mcp`、REST は末尾の `mcp` を `external` にする。[MCP 2025-11-25 の認可仕様](https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization)に沿って両者を区別する。
- 認可・交換・失効先は `P/oauth/authorize`、`P/oauth/token`、`P/oauth/revoke`。[ログイン案内と続行リンク](../../../crates/auth/src/oauth/consent.rs#L126-L146)、[同意フォーム](../../../crates/auth/src/oauth/consent.rs#L184)、[応答の iss](../../../crates/auth/src/oauth/consent.rs#L349-L355)も合わせる。`oauth_return` は `P/oauth/authorize` にクエリを付けた値とし、[Web の許可判定](../../../web/src/auth/oauthReturn.ts#L1-L8)はパスの完全一致と単一値の条件を保つ。外部クライアントの `redirect_uri` は変更しない。
- [resource 判定](../../../crates/auth/src/oauth.rs#L271-L279)、[コード交換・更新](../../../crates/auth/src/oauth/tokens.rs#L157-L169)、[アクセストークン利用](../../../crates/auth/src/oauth/tokens.rs#L547-L559)のすべてで完全な公開 URL を照合し、内部処理には既存の論理パスを渡す。[保存済みの resource](../../../crates/auth/src/oauth/grants.rs#L13-L23) は[更新時にも照合される](../../../crates/auth/src/oauth/tokens.rs#L395-L405)。対象 URL が変わる OAuth 連携は再認可とし、直下のまま更新した利用者には再認可を求めない。[PAT の対象判定](../../../crates/auth/src/external.rs#L200-L212)は内部の2パスを維持する。

<a id="links"></a>
## 6. 文書 URL と外部連携

たとえば `https://www.tmdx4-lab.jp/sousarcv3/?read=owner%2Fworkshop%2Fbook%2Fpage#AAAAAAAAAAA` は画面で節を開くリンク。REST・MCP で同じ文書を指定するときは断片を除く。文書のアドレスと配置パスは別々に扱う。

1. **生成と貼り付け**　[コピー](../../../web/src/reader/documentAddress.ts#L15-L22)は `O + P + /` に `read` と任意の節・表アンカーを付ける。[貼り付け](../../../web/src/reader/linkService.ts#L13-L23)と[編集画面](../../../web/src/editor/editorClipboard.ts#L197)はオリジンと入口のパスが一致する URL を文書として解決する。別パスのページは外部リンクのまま扱う。内部の `sarcdoc:` と履歴操作は維持する。
2. **解決と移送**　[REST のハンドル作成](../../../crates/content/src/external.rs#L81-L85)と [MCP の文書解決](../../../crates/content/src/external/operations.rs#L291-L298)が使う [`https_read_path`](../../../crates/documents/src/external.rs#L332-L363) は現在 `/?read=…` に限定される。[アクセス情報](../../../crates/model/src/external.rs#L72)の `public_origin` を保持し、文書解決用の配置パスを別に渡す。正規の入口、空でない単一の `read`、断片なしを検査する。[転送処理](../../../crates/authority/src/main.rs#L259-L265)から[ダウンロード](../../../crates/documents/src/mutations/portable/download.rs#L179-L208)・[取込プレビュー](../../../crates/documents/src/mutations/portable/preview.rs#L161-L170)まで同じ基準にする。
3. **保存形式と索引**　[SSDF の明示リンク検証](../../../crates/ssdf/src/document.rs#L203-L234)は配置先に依存せず、正規のサブパスを含む URL の形を許す。自サイトかどうかは解決時に照合する。[リンク先の記録](../../../crates/documents/src/index/links.rs#L58-L76)と[逆引き](../../../crates/documents/src/index/links/paths.rs#L20-L35)はどちらも `O + P` と文書アドレスで区別する。既存本文を一括変換せず、[索引形式の世代](../../../crates/documents/src/index.rs#L398-L414)を更新して所有者別・全体の既存データから再構築する。
4. **閲覧位置とページ送り**　[閲覧セッションの移動先](../../../crates/documents/src/external/browsing/cursor.rs#L29-L45)にも同じ公開パス判定を使う。[関連文書をたどる処理](../../../crates/documents/src/index/links.rs#L293-L308)と[次ページのカーソル](../../../crates/documents/src/external/navigation/cursor.rs#L36-L53)にも配置パスを反映し、移行前のカーソルで新しい結果の途中から読み始めないようにする。
5. **返却する画像**　[画像 URI の生成](../../../crates/content/src/external/images.rs#L85-L99)は REST の [`uri`・`stored_uri`](../../../crates/content/src/external/annotated.rs#L263-L278) に `P` を付ける。返されたパスをそのまま再取得できるようにし、MCP の `sousarc://` は維持する。
