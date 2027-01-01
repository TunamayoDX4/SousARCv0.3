# OAuth 認可エラーの表示と開発者向け診断

**推奨**　`/oauth/authorize` の GET と POST で、直接返すエラーだけを `Accept` に応じて日本語 HTML または従来の JSON で返す。利用者には次の操作を、開発者には確認箇所と問い合わせ ID を示す。

現行は SousARC v0.3 の `8fe42ba1`。公開 URL に配置パスがある場合も、[Content の経路](../../../crates/content/src/main.rs#L621)から [Authority の認可処理](../../../crates/auth/src/oauth.rs#L95)に届く。仕様の参照版は [OAuth 2.1 草案 17 と CIMD 草案 03](../../implement/external-api.md#L242)。

[認証方式エラーの見本](mock.html#incompatible) ・ [Content の中継試験](verification.md#content) ・ [ブラウザーでの実測](verification.md#browser)

## 現行の応答と変更範囲

| 経路 | 現行の契約と提案 |
| --- | --- |
| 認可 GET | セッションを確認できなければログイン案内、検証が済めば同意画面を返す。どちらも 200 HTML。外部サイトからの初回遷移で Cookie が届かない場合もあるため、同一サイトでの続行を維持する。[ログイン案内](../../../crates/auth/src/oauth/consent.rs#L129)・[同意画面](../../../crates/auth/src/oauth/consent.rs#L184) |
| 認可 POST | 同意画面のフォームを受け付け、許可と明示的な拒否は 200 HTML で連携先へ戻す。検査失敗は直接応答。[フォームの検査](../../../crates/auth/src/oauth/consent.rs#L246)・[戻り先への遷移](../../../crates/auth/src/oauth/consent.rs#L314)・[RFC 6749 §3.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-3.1) |
| `POST /oauth/token` | コード交換・更新とも成功は 200 JSON、エラーも JSON。フォーム形式、公開クライアントの検査、PKCE と単回利用を維持する。[交換](../../../crates/auth/src/oauth/tokens.rs#L170)・[発行](../../../crates/auth/src/oauth/tokens.rs#L351)・[RFC 6749 §5.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-5.1)・[同 §5.2](https://www.rfc-editor.org/rfc/rfc6749.html#section-5.2)・[RFC 7636 §4.6](https://www.rfc-editor.org/rfc/rfc7636.html#section-4.6) |
| `POST /oauth/revoke` | 失効成功、未知のトークン、クライアント不一致はいずれも本文なしの 200。要求形式などの失敗は JSON。[失効処理](../../../crates/auth/src/oauth/tokens.rs#L495)・[RFC 7009 §2.2](https://www.rfc-editor.org/rfc/rfc7009.html#section-2.2) |
| 検出 GET | 認可サーバーと保護リソースの `/.well-known/` は成功時 200 JSON。配置パスを含む公開 URL と現行の失敗時の HTTP 応答を維持する。[公開経路](../../../crates/content/src/main.rs#L548)・[メタデータ](../../../crates/auth/src/oauth.rs#L146)・[RFC 8414 §3.2](https://www.rfc-editor.org/rfc/rfc8414.html#section-3.2)・[RFC 9728 §3.2](https://www.rfc-editor.org/rfc/rfc9728.html#section-3.2) |

認可処理の失敗はクエリ・フォームの解析失敗も含めて [共通の `Error`](../../../crates/auth/src/oauth.rs#L228) に集約される。現行の直接応答は `Accept` にかかわらず `{"error":"invalid_client"}` のような JSON で、HTTP 状態は通常 400、ログイン確認失敗 401、拒否 403、混雑 429、処理不能・結果不明 503。提案では両形式で同じ状態を保ち、JSON は `error` 一項目のままにする。[応答変換](../../../crates/auth/src/oauth.rs#L243)・[Accept 未指定の試験](../../../crates/auth/src/oauth/tests.rs#L178)・[既存の JSON 検査](../../../web/tests/e2e/oauth-cimd.spec.ts#L72)

## 戻り先を使える条件

- **RFC の規定**　クライアント識別子の欠落・無効、戻り先の欠落・無効・不一致では利用者への通知を推奨し、無効な戻り先への自動転送を禁じる。登録済み URI は原則として文字列の完全一致で照合する。ネイティブアプリのループバックにはポートの例外がある。自動転送には利用者の認証と戻り先の信頼性の判断が要る。[RFC 6749 §4.1.2.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1.2.1)・[RFC 9700 §2.1](https://www.rfc-editor.org/rfc/rfc9700.html#section-2.1)・[同 §4.11.2](https://www.rfc-editor.org/rfc/rfc9700.html#section-4.11.2)・[RFC 8252 §7.3](https://www.rfc-editor.org/rfc/rfc8252.html#section-7.3)
- **現行と提案**　GET で URL の構文を検査し、ログイン後にクライアント情報を取得・検証して `redirect_uris` と照合する。ポートの差を許すのは数値ループバック IP の HTTP だけ。情報取得の失敗、照合前の中断、照合不一致ではその場で終了する。CIMD 草案も情報の取得失敗・無効時の転送を禁じる。エラー画面からは `Location`、自動遷移、戻り先へのリンクをすべて除く。[GET](../../../crates/auth/src/oauth/consent.rs#L119)・[照合](../../../crates/auth/src/oauth/cimd.rs#L109)・[CIMD 草案 03 §6.1](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-client-id-metadata-document-03#section-6.1)
- **検証後の認可エラー**　RFC 6749 は、利用者の拒否や認可要求の失敗を有効な戻り先のクエリで通知し、要求に `state` があれば同じ値を返すよう定める。SousARC が対応を表明する `iss` も必要。OAuth 2.1 草案は転送前に識別子と戻り先の両方の検証を求める。現行の `invalid_scope` は [照合前の検査](../../../crates/auth/src/oauth/consent.rs#L121)と [照合後の上限検査](../../../crates/auth/src/oauth/consent.rs#L159)の両方で発生し、どちらも直接応答になる。エラー名だけで転送を決めず、表示変更では直接応答を維持する。[RFC 6749 §4.1.2.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1.2.1)・[対応表明](../../../crates/auth/src/oauth.rs#L160)・[RFC 9207 §2](https://www.rfc-editor.org/rfc/rfc9207.html#section-2)・[OAuth 2.1 草案 17 §4.1.2.1](https://datatracker.ietf.org/doc/html/draft-ietf-oauth-v2-1-17#section-4.1.2.1)
- **明示的な拒否**　POST は Origin、セッション、同意の期限・アカウント・世代を検査し、同意を一度だけ消費する。正当な `deny` は保存済みの戻り先に `error=access_denied`、要求にあった `state`、`iss` を付けて戻る。現行の HTML による自動遷移と手動リンクを維持し、コードは付けない。同じ `access_denied` でも検査失敗の 403 は直接応答とする。[POST の照合](../../../crates/auth/src/oauth/consent.rs#L251)・[消費](../../../crates/auth/src/oauth/consent.rs#L307)・[拒否の応答](../../../crates/auth/src/oauth/consent.rs#L341)

## 提案する Accept の優先順位

`Accept` は表示形式の選択にだけ使い、認可判定には使わない。Cookie、Origin、User-Agent から表示形式を推測しない。Content は `Accept` を全件転送するが、`Sec-Fetch-Mode` などは転送しない。reqwest は未指定時に `*/*` を補うため、ヘッダーなしとワイルドカードだけの要求は同じ扱いにする。[転送](../../../crates/content/src/main.rs#L361)・[固定版](../../../Cargo.lock#L3264)・[reqwest 0.12.28 の既定値](https://github.com/seanmonstar/reqwest/blob/v0.12.28/src/async_impl/client.rs#L286)・[適用条件](https://github.com/seanmonstar/reqwest/blob/v0.12.28/src/async_impl/client.rs#L2590)

RFC 9110 に従い、複数行を一つのリストとして解釈する。各候補に一致する最も具体的な指定を優先し、その `q` を比較する。例えば `text/html` は `text/*` や `*/*` より優先する。省略時は 1、0 は受け入れ不可。同点・代替時の扱いは SousARC の提案。[RFC 9110 §5.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-5.2)・[同 §12.4](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.4)・[同 §12.5.1](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.1)

| 認可 GET・POST の直接エラーに対する `Accept` | 提案 |
| --- | --- |
| `text/html`、`text/html,application/xhtml+xml,*/*;q=0.8` | HTML。実際に返せる `text/html` を評価する |
| `application/json`、未指定、`*/*` | JSON。既存の API 利用者を優先する |
| 一方だけが受け入れ可能、または重みが異なる | 受け入れ可能な方、または重みの高い方。例として `text/html;q=0.5,application/json` は JSON |
| 同点 | 明示した `text/html` とワイルドカード経由の JSON なら HTML。両方を明示した場合を含め、それ以外は順序を問わず JSON |
| `text/html;q=0,*/*`、`application/json;q=0,text/html` | 順に JSON、HTML。ワイルドカードで明示的な拒否を上書きしない |
| 構文不正、同じ指定の重みが矛盾、どちらも受け入れ不可 | 既存の状態と JSON を返す。受け入れ可能な形式がない場合も 406 へ変更しない |

Authority で認可専用の応答変換を設け、[共通の JSON 変換](../../../crates/auth/src/oauth.rs#L271)を再利用する。Content は上流の状態・型・本文をそのまま中継する。Content 自身が生成する 400・413・502 にも、認可の GET・POST に限り同じ選択規則を使う。上流の本文や HTTP 状態から理由を推測しない。[転送前の拒否](../../../crates/content/src/main.rs#L200)・[本文の読取](../../../crates/content/src/main.rs#L330)・[上流障害](../../../crates/content/src/main.rs#L415)

直接エラーには `Vary: Accept` を付け、Content の転送対象に加える。既存の `Vary` に値がある場合は保持する。両形式で `no-store`、`no-referrer`、`nosniff`、OAuth 用の CSP を維持し、Content が生成する認可エラーにも同じ制限を適用する。[Authority の応答](../../../crates/auth/src/oauth.rs#L129)・[転送対象](../../../crates/content/src/main.rs#L87)・[OAuth 用の中継](../../../crates/content/src/main.rs#L457)・[公開側の既定値](../../../crates/content/src/main.rs#L633)・[RFC 9110 §12.5.5](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.5)

## どこで理由を付けるか

1. **検査する場所で分類する。** [Client::validate](../../../crates/auth/src/oauth/cimd.rs#L66) の一つの条件式を、識別子・文書形式・方式の整合性・共通方式の有無などの失敗に分ける。例えば単数形が配列にない場合と共通の方式がない場合は、どちらも公開理由を `client_auth_method` とし、管理者だけが内部の固定値で区別できるようにする。複数の検査に失敗したときは、検証できた段階までの最も一般的な理由を使う。
2. **応答に変換するまで、元のエラー、段階、公開理由を一組で保つ。** `oauth::Error` は状態・JSON と監査判定の基準にする。認可用の失敗型を GET と POST から返し、認可専用の応答処理で `Accept` に応じて表示を選ぶ。トークン交換と更新が同じ検査を呼ぶときは、既存のエラー型に変換できるようにする。内部理由を HTTP ヘッダーや HTML コメントに載せない。
3. **画面には定型文だけを渡す。** 画面部品の入力は見出し、状況説明、行動、問い合わせ欄の定義とする。開発者向けの欄もブラウザーを開いた人なら誰でも読める。`details` で折り畳み、処理段階、公開理由、HTTP 状態、既存のエラー名、固定の確認点、利用可能な問い合わせ ID に絞る。行き先は公開設定から得た `P/` などに限定し、認可クエリを付けない。
4. **返却経路で扱う例外を分ける。** Content のローカル失敗は [中継結果](../../../crates/content/src/main.rs#L429) と区別し、同じ選択規則と共通画面を使う。応答のストリーミング開始後に本文が途切れた場合や、nginx が独自に返すエラーには後から HTML を差し込めない。配備側のエラーページ上書きとアクセスログのクエリ記録は別途点検する。

## 提案する日本語の案内と診断理由

検査の失敗箇所で理由を列挙型から選び、HTML には案内と「開発者向け」の理由名・確認箇所を表示する。理由名は OAuth の `error` やログの `code` と独立した提案。例えば同じ `invalid_client` でも、連携情報の検証失敗と戻り先の不一致は発生箇所で区別する。取得失敗や不一致だけでは、連携アプリ、情報の公開元、通信経路、SousARC のどこに原因があるか断定できない。

| 理由名 | 利用者に表示する定型文 | 開発者の確認箇所 |
| --- | --- | --- |
| [`request_incomplete`](mock.html#request) | このページを直接開いても連携は始まりません。アプリの設定から SousARC への接続を開始してください。 | クエリがない GET に限る。連携元での認可要求の生成、プロキシでのクエリ転送。 |
| `request_invalid` | 連携に必要な情報を確認できませんでした。連携元のアプリから接続をやり直してください。 | 必須項目、重複、長さ、応答形式、PKCE S256、フォーム形式。[GET](../../../crates/auth/src/oauth/consent.rs#L101)・[POST](../../../crates/auth/src/oauth/consent.rs#L256) |
| `client_id_invalid` | 連携するアプリの識別情報を確認できませんでした。アプリの提供元に問い合わせてください。 | 識別子の URL 条件。[識別子の検査](../../../crates/auth/src/oauth/cimd.rs#L189) |
| [`metadata_unavailable`](mock.html#unavailable) | アプリの連携情報を取得できませんでした。時間をおいて、アプリから接続をやり直してください。 | 名前解決、接続、制限時間、受信のどこで止まったか。[取得](../../../crates/auth/src/oauth/cimd.rs#L447) |
| [`client_auth_method`](mock.html#incompatible) | 連携先と SousARC の両方で使える認証方式を確認できませんでした。アカウント設定を変える必要はありません。問い合わせ情報を管理者かアプリの提供元に伝えてください。 | [CIMD の方式の整合と共通方式](cimd.md)。SousARC の判定も調べる。 |
| `metadata_unverified` | アプリの連携情報を確認できませんでした。アプリの提供元に問い合わせてください。 | 取得先の条件、HTTP 状態、メディア型、サイズ、文書形式、識別子の一致。[応答検査](../../../crates/auth/src/oauth/cimd.rs#L513)・[内容検査](../../../crates/auth/src/oauth/cimd.rs#L66) |
| `redirect_invalid` / `redirect_mismatch` | アプリへ安全に戻れるか確認できませんでした。アプリの提供元に問い合わせてください。 | 戻り先の構文と登録値の照合を区別する。[構文](../../../crates/auth/src/oauth/cimd.rs#L224)・[照合](../../../crates/auth/src/oauth/consent.rs#L156) |
| `resource_invalid` / `scope_invalid` | 要求された接続先や権限を利用できません。アプリで接続先と必要な権限を確認してください。 | 公開 URL と配置パス、MCP の書き込み制限、権限の組み合わせと宣言上限。[接続先](../../../crates/auth/src/oauth.rs#L314)・[RFC 8707 §2.1](https://www.rfc-editor.org/rfc/rfc8707.html#section-2.1)・[宣言上限](../../../crates/auth/src/oauth/cimd.rs#L121) |
| `session_required` | 同意の送信時にログインを確認できませんでした。SousARC にログインし、アプリから接続をやり直してください。 | POST のセッション確認。[セッション](../../../crates/auth/src/oauth/consent.rs#L52) |
| [`consent_unverified`](mock.html#expired) | この同意画面からの送信を受け付けられませんでした。アプリから接続をやり直し、新しい同意画面で確認してください。 | Origin、同意の期限・利用済み・セッションとの対応。個々の判定は公開しない。[検査](../../../crates/auth/src/oauth/consent.rs#L251) |
| `target_unverified` | 指定した対象へのアクセスを確認できませんでした。前の画面に戻り、種類と UUID を確認して入力し直してください。 | 対象の形式と利用可否。存在と権限の違いは公開しない。[対象の検査](../../../crates/auth/src/oauth/consent.rs#L278) |
| `busy` / `unavailable` | 連携の処理を続けられませんでした。時間をおいて、アプリから接続をやり直してください。 | 同意の待機数、取得枠、保存・監査の稼働状況。[同意の待機上限](../../../crates/auth/src/oauth/consent.rs#L200)・[取得枠](../../../crates/auth/src/oauth/cimd.rs#L394) |
| `result_unknown` | 連携の処理結果を確認できませんでした。再送せず、発生時刻と、表示されていれば問い合わせ ID を管理者に伝えてください。 | 確定記録を先に照合する。POST の上流応答が失われた場合も同じ案内を使う。[確定処理](../../../crates/auth/src/observation.rs#L640) |

「前の画面に戻る」は同意を消費する前の対象検査に限る。入力内容が残るとは限らない。戻れない場合は連携元から再開する。消費後の失敗は同じフォームで再試行できない。Content の 413 は送信前の読取失敗として新しい接続を案内し、502 は GET なら `unavailable`、POST は処理の確定を確認できないため `result_unknown` とする。例えば中継元の 502 は JSON で `{"error":"unavailable"}` を維持し、HTML では再送を避けるよう伝える。[消費後の発行失敗の試験](../../../crates/auth/src/oauth/tests.rs#L1810)

直接エラーの本文・ヘッダー・ログに要求の URL、クライアント情報、戻り先、`state`、コード、トークン、Cookie、同意値、対象 UUID、上流本文、任意の例外を転記しない。診断の公開は固定文・列挙理由・条件を満たす問い合わせ ID に限る。日本語は HTML 本文に置く。OAuth の `error_description` は ASCII に制限され、PKCE の不備は説明が推奨される。[RFC 6749 §4.1.2.1](https://www.rfc-editor.org/rfc/rfc6749.html#section-4.1.2.1)・[RFC 7636 §4.4.1](https://www.rfc-editor.org/rfc/rfc7636.html#section-4.4.1)・[RFC 9700 §4.2.4](https://www.rfc-editor.org/rfc/rfc9700.html#section-4.2.4)

## 問い合わせ ID とログの照合

1. **発行と表示**　Content は外部の追跡ヘッダーを除き、要求ごとに生成した `trace_id` を、制限対象外で `no-store` かつ非 3xx の API 応答に `X-Request-ID` として返す。対象は `/oauth/` を含み、検出用の `/.well-known/` は範囲外。提案では認可エラー HTML にも同じ ID を表示し、取得できなければ欄を省く。本人確認には使わない。[HTTP 境界](../../../crates/transport/src/observation.rs#L148)・[応答条件](../../../crates/transport/src/observation.rs#L205)・[ID の形式](../../../crates/log-schema/src/ids.rs#L55)・[ヘッダー](../../../crates/logging/src/context.rs#L247)・[問い合わせ手順](../../implement/logging.md#L254)
2. **引き継ぎ**　Content は内部送信だけに追跡情報を付与する。Authority は検証済みの Content から受けた有効な一組だけを採用する。Authority で HTML を生成する時点では公開応答ヘッダーがまだない。検証済みの引き継ぎを示す内部情報と現在の `LogContext` を使う。[trace_id と parent_span_id](../../../crates/logging/src/context.rs#L137) を参照できるが、子スパンにも親はある。引き継ぎの判定はリクエスト受信時に記録する。欠落・重複・不正で Authority が独自に発行した ID は表示しない。連携先への遷移や CIMD 取得に ID を渡さない。[内部送信](../../../crates/content/src/relay.rs#L208)・[受信](../../../crates/logging/src/context.rs#L88)・[外向き通信](../../../crates/auth/src/oauth/cimd.rs#L493)
3. **判定の保存**　HTML でも元の `oauth::Error` を応答の拡張に残す。観測層はこれを優先し、欠けると HTTP 状態からの判定に戻る。特に 503 の `Service` は `AUTH_UNAVAILABLE`、`Unknown` は `DB_RESULT_UNKNOWN`。明示的な拒否は HTTP 200 でも Authority が `oauth.deny` で拒否を記録する。[判定](../../../crates/auth/src/observation.rs#L114)・[観測層](../../../crates/auth/src/observation.rs#L429)・[拒否記録](../../../crates/auth/src/observation.rs#L319)
4. **調査**　権限のある担当者が `trace_id` で Content の HTTP・中継と Authority の `oauth.authorize` / `oauth.consent`、CIMD 取得の `external.discovery` を照合する。Content の中継結果だけでは処理の確定を判断できない。現行の `AUTH_REJECTED` は複数の理由をまとめるため、詳細を残す場合は `stage` を使い、必要な分類だけ `Code` の列挙と検証を更新する。例えば `external.discovery` の `dns` と `DNS_FAILURE` で名前解決の失敗を追える。[Content の判定](../../../crates/content/src/operations.rs#L336)・[取得の観測](../../../crates/auth/src/oauth/cimd.rs#L362)・[名前解決](../../../crates/auth/src/oauth/cimd.rs#L452)・[ログの項目](../../../crates/log-schema/src/record.rs#L105)・[固定値](../../../crates/log-schema/src/labels.rs#L697)・[列挙の検査](../../../crates/log-schema/tests/wire.rs#L133)・[追跡検索](../../../crates/log-reader/src/related.rs#L186)

[2サーバーでの照合例](verification.md#servers)では方式の拒否と登録外の戻り先で同じ `AUTH_REJECTED` を確認した。前者には `external.discovery` の `verify / INVALID_RESPONSE` があった。この記録は識別子などの検査にも使われる。新しい理由コードはこの曖昧さを解消する。Content の `receive / unknown` は正常な中継でも記録されるため、Authority の確定結果と区別する。

## 追加する受入試験

- **形式**　認可 GET・POST の同じ失敗について表の全条件、複数行、順序、大小文字、`q=0`、不正値を試す。状態、型、JSON の完全一致、HTML の定型文と理由、保護ヘッダーを検査する。ログイン案内、同意、許可・拒否は `Accept: application/json` でも HTML。交換・更新・失効・検出は `Accept: text/html` でも既存の契約を保つ。[認可試験](../../../crates/auth/src/oauth/tests.rs#L178)・[交換試験](../../../crates/auth/src/oauth/tests.rs#L869)
- **遷移**　未登録・不正な戻り先、情報取得失敗、照合前後の権限エラー、Origin 不一致、期限切れ・別セッション・再送で外部遷移がないことを確認する。正当な拒否では既存クエリ、`state` の有無と値、配置パス込みの `iss`、コードの不在と一度限りの消費を検査する。[既存の拒否試験](../../../crates/auth/src/oauth/tests.rs#L420-L461)・[配置パス付き](../../../crates/auth/src/oauth/tests.rs#L543)
- **開示と追跡**　合成値と HTML 特殊文字を要求・上流応答・例外に入れ、エラー応答とログに再掲されないことを検査する。直下と配置パス付きで Content の 413・502 と Authority の 503 を分け、偽装ヘッダーの排除、並行要求間の ID 分離、本文・ヘッダー・ログの一致、引き継ぎ失敗時の欄の省略を確認する。両形式で拒否・障害・結果不明の判定と監査件数を比較する。[公開側の追跡試験](../../../crates/content/src/logging_tests.rs#L153)・[秘匿試験](../../../crates/transport/src/observation/tests.rs#L282)

## 未確認事項

[ローカル試験](verification.md#browser)では、3種類のブラウザーの認可 GET・POST がいずれも `text/html` を優先し、対象の入力を誤った後も「戻る」から再入力できた。配備先の前段プロキシを通ったヘッダーと、実際の障害でどの判定に至ったかは未確認。検証後の認可エラーをクライアントに返す条件と、`Authorization` による認証を試みた場合の現行 400 と RFC の 401・`WWW-Authenticate` の差は、別途確認する。[現行の検査](../../../crates/auth/src/oauth.rs#L341)・[RFC 6749 §5.2](https://www.rfc-editor.org/rfc/rfc6749.html#section-5.2)
