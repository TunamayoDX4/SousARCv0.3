# 現行の認証処理と変更箇所

[事前調査の結論](README.md) ・ [鍵の許可条件](rust.md) ・ [実機試験案](verification.md)

基点 `14c4a7e83fbd`。現行の形式を保ち、外付けを選ぶ操作を React に、受理する鍵の制限を権威サーバーに置く。**認証器の選び方によってサーバーの許可条件を変えない**ことがこの分担の前提になる。

## 既存の入口と状態遷移

ブラウザーは同じ公開 Origin の `/api/v1/auth` にアクセスする。配信サーバーは Cookie、Origin、CSRF ヘッダーを中継し、権威サーバーが認証と保存を行う。[配信側](../../../crates/content/src/main.rs#L318-L374) ・ [権威側](../../../crates/authority/src/main.rs#L272-L283) ・ [ルーター](../../../crates/auth/src/router.rs#L308-L345)

以下のパスはこの接頭辞からの相対パス。pre はログイン前のブラウザーと手続きを結び付ける状態で、通常のログイン権限は持たない。`flow_id` は登録などの手続き、`challenge_id` はそのうちの1回の試行を指す。WebAuthn の署名対象に関わる乱数 `publicKey.challenge` とは別の値である。

| 操作 | 現行の手順 | 成功時に確定すること |
| --- | --- | --- |
| 初回登録 | [`/register/start`](../../../crates/auth/src/flows.rs#L369-L492) に利用者 ID と表示名を送る。配送有効時のみメールも送り、`/register/email` で確認する。続いて下記の共通登録を行う。 | 開始時は 202。共通登録の完了時に 201 でアカウント、最初の鍵、世代1、通常セッション、復旧コード8個を確定する。 |
| ログイン | [`/login/start`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L155-L198) に `id` と `method` を送り、`get` 後に [`/login/finish`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L379-L442)。 | 対象者の鍵での証明に成功したら pre を消費し、認証器の状態更新と新しい通常セッションの発行を同時に確定する。 |
| 追加 | 既存セッションで [`/reauth/start`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L200-L233) → `get` または鍵ファイルでの証明 → [`/reauth/finish`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L443-L461) → 共通登録。 | 同じセッションに最大5分、1件分の追加権限 `Add` を与える。登録完了は 200。既存鍵・復旧コード・世代・セッションは維持する。 |
| 復旧と置換 | [`/recovery/start`](../../../crates/auth/src/flows.rs#L494-L570) → 確認済みメールがあれば `/recovery/email` → [`/recovery/verify`](../../../crates/auth/src/flows.rs#L684-L775) → 共通登録。 | 確認時に未使用コード1個を消費し、pre に最大5分の置換権限 `Replace` を与える。まだ通常セッションは発行しない。登録完了時に 200、全旧鍵を置換し、世代を進め、新セッションと新しい復旧コード8個を発行する。 |

**共通登録**は [`/credentials/start`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L270-L345) に `flow_id` と `method` を送り、ブラウザーで `create` を行い、[`/credentials/finish`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L567-L655) に `challenge_id` と `proof` を送る手順。対象はメール確認条件を満たした `Register`、`Add`、`Replace` の3つ。アカウントに反映するのは検証と重複判定に成功した後の [`stage_credential`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L676-L742) である。

### 変えないデータと検証

- [`Method` と `Credential`](../../../crates/auth/src/records.rs#L49-L76) は `webauthn` と `ml-dsa-87` に対応し、1アカウントが複数の鍵を持てる。外付け分も `Credential::Webauthn(Box<Passkey>)` で保存する。開始・完了の本文は[未知フィールドを拒否](../../../crates/auth/src/router.rs#L226-L295)するため、画面用の選択値を送信しない。
- [登録開始](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L282-L310)では WebAuthn の `user.id` に利用者の内部 UUID の16バイト、`name` に利用者 ID、`displayName` に表示名を渡す。ログイン時に[`userHandle` が返れば UUID と照合](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L489-L515)する。省略時もそのアカウントの登録済み鍵 ID と署名で確認する。
- [証明の状態](../../../crates/auth/src/records.rs#L90-L174)は権威側だけに残す。pre は15分、通常セッションは12時間、challenge は最大5分で親の期限を超えない。[期限定数](../../../crates/auth/src/records.rs#L13-L18) ・ [Cookie と POST 検査](../../../crates/auth/src/router.rs#L110-L124) ・ [Origin 一致、JSON、CSRF](../../../crates/auth/src/router.rs#L146-L201)。同じ登録フローで開始し直したときは前の challenge を破棄する。
- [索引](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L95-L107)は credential ID と公開鍵本体のハッシュの2系統。全利用者に対して重複を防ぎ、[置換後も旧索引を残す](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L602-L625)。資格情報と物理個体は一対一とは限らない。鍵を2件数えても、別々の本体に保管されている保証はない。
- アカウントは[保存時のバイト列を期待値とした条件付き更新](../../../crates/auth/src/records.rs#L182-L246)を行う。[認証完了](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L388-L475)は競合時に検証結果を再利用する。最新のアカウントでも対象鍵・世代・許可条件・カウンターを確かめてから確定する設計を守る。[Rust 側の具体策](rust.md#rsa-を許可しないための処理順)

## 画面とブラウザー処理

固定版は [React 19.3.1](../../../web/package-lock.json#L1865-L1866)、[TypeScript 7.0.2](../../../web/package-lock.json#L1966-L1967)。[既存の通信型](../../../web/src/auth/api.ts#L29-L42)とブラウザー標準 API を利用する。以下は**変更案**。

画面内では通常のパスキー・外付け・鍵ファイルを識別する一つの状態を持ち、そこから送信用の `method` を決める。外付けかどうかと `method` を別々に更新すると、鍵ファイルに切り替えた後も外付けの指定が残り得る。既存の選択状態は[認証フォーム](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/AuthenticatorForms.tsx#L82-L99)と[作成フォーム](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/AuthenticatorForms.tsx#L201-L218)にある。認証ダイアログは利用者の[送信イベント](https://react.dev/learn/responding-to-events)から開く。表示時や再描画時に自動で開始せず、[Effect の終了処理](https://react.dev/reference/react/useEffect)は進行中の操作の中断に使う。

| 変更箇所 | 内容 |
| --- | --- |
| [`AuthenticatorForms.tsx` の型と `Methods`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/AuthenticatorForms.tsx#L5-L59) | 「パスキー」の既定と名称を残し、「セキュリティキー（USB・NFC など）」を追加する。`Authenticator` と `NewAuthenticator` の WebAuthn 分岐にだけ画面内の選択値（例 `auto` / `security-key`）を持たせる。ML-DSA 用の PIN・ファイル欄は表示しない。 |
| [認証フォーム](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/AuthenticatorForms.tsx#L82-L123)・[作成フォーム](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/AuthenticatorForms.tsx#L201-L246) | ログイン・再認証にも初回・追加・置換にも同じ3択を使う。再認証に使った手段と、追加する手段は独立に選ぶ。ラジオのラベル、キーボード操作、狭い幅での折り返しを確認する。 |
| [`Account.tsx` の証明作成](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/Account.tsx#L51-L72)・[各 start/finish](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/Account.tsx#L408-L452) | 選択値を `makeCreationProof` と `makeProof` から `createPasskey` / `getPasskey` に渡す。HTTP にはどちらも `method="webauthn"`。成功時のセッション確認、他タブ通知、復旧コード表示を共用する。 |
| [`UserOptions.tsx`](../../../web/src/auth/UserOptions.tsx#L90-L141) | 「認証設定」の再認証と追加で共通フォームを使う。追加の成功は既存の通知に戻す。現在の画面は登録機器の一覧を取得しないため、選択しただけで「YubiKey 登録済み」と表示しない。 |
| [`passkey.ts`](../../../web/src/auth/passkey.ts#L109-L136) | 選択に応じて下表のオプションを加える。`supportsPasskeys` の secure context・`PublicKeyCredential`・`navigator.credentials` に加え、操作に必要な `create` または `get` の存在も確認する。 |

### ブラウザーに渡す値

[JSON 変換](../../../web/src/auth/passkey.ts#L36-L61)後に、既存の RP、challenge、利用者、拡張、鍵 ID を保ったまま指定する。外付けを選択してもサーバーによる暗号方式の検査は全経路で共通とする。

| 項目 | 登録・追加・置換の `create` | ログイン・再認証の `get` |
| --- | --- | --- |
| 外付け選択時のみ | `publicKey.hints = ["security-key"]`、`authenticatorSelection.authenticatorAttachment = "cross-platform"` | `publicKey.hints = ["security-key"]`。登録用の `authenticatorSelection` は渡さない。 |
| 両方の選択で維持 | `authenticatorSelection.userVerification = "required"`、`residentKey = "discouraged"`、`requireResidentKey = false`、`attestation = "none"` | `publicKey.userVerification = "required"`。利用者 ID を先に入力する。 |
| 鍵の指定 | `pubKeyCredParams` は `public-key / -7` だけ。追加・置換は `excludeCredentials` を保持する。 | 許可対象の `allowCredentials` を保持。`transports` がなくても残す。USB に固定しない。 |

**TypeScript 7.0.2 の注意点**　[現在の設定](../../../web/tsconfig.json#L2-L11)で使う `lib.dom.d.ts` では、登録・認証の JSON 入力型だけに `hints?: string[]` がある。変換後の `PublicKeyCredentialCreationOptions`、`PublicKeyCredentialRequestOptions` に直接 `hints` を代入すると `TS2339` になる。変換後に指定する場合は、その操作のローカル変数に限り元の型と `{ hints?: string[] }` の[交差型](https://www.typescriptlang.org/docs/handbook/2/objects.html#intersection-types)を使える。グローバルの型変更や `any` は不要。[固定版での型確認](verification.md#固定版での型確認)

`hints` を解釈しない環境があり、`cross-platform` にはスマートフォンを使う経路もある。内蔵認証器の可用性を調べる [`isUserVerifyingPlatformAuthenticatorAvailable()`](https://developer.mozilla.org/en-US/docs/Web/API/PublicKeyCredential/isUserVerifyingPlatformAuthenticatorAvailable_static) の結果で外付けを隠さない。[登録オプション](https://developer.mozilla.org/en-US/docs/Web/API/PublicKeyCredentialCreationOptions) ・ [認証オプション](https://developer.mozilla.org/en-US/docs/Web/API/PublicKeyCredentialRequestOptions) ・ [W3C の選択ヒント](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#enum-hints)

**外付けを選んだときの案内例**

> キーを接続するか、対応する端末にかざしてください。必要に応じてブラウザーや OS の画面でキーの PIN を入力し、キーに触れてください。別の候補が表示されたら「別の方法」からセキュリティキーを選んでください。

### 取消し、再開、互換性

- **ブラウザー操作中**　現在は [設定画面の `AbortController`](../../../web/src/auth/UserOptions.tsx#L38-L61) が HTTP 要求まで届く一方、[`create/get`](../../../web/src/auth/passkey.ts#L113-L136) には届かない。操作ごとの `signal` を [`create`](https://developer.mozilla.org/en-US/docs/Web/API/CredentialsContainer/create) と [`get`](https://developer.mozilla.org/en-US/docs/Web/API/CredentialsContainer/get) の `publicKey` の外側で渡す。画面破棄や中止後は遅れて返った応答を捨て、`finish` 直前にも操作が有効か確認する。中止操作は無効化した入力欄の外に置く。
- **利用者がやり直す場合**　`NotAllowedError` だけで PIN 誤り・未接続・取消しを断定しない。`InvalidStateError` では登録済みの可能性と別のキーを案内する。`NotSupportedError` では必要条件と対応環境を示す。`SecurityError` は公開 URL と RP ID の確認につなげる。取消しやタイムアウトで自動的に方式を変えない。
- **サーバーからの拒否**　[現行のエラー契約](../../../crates/auth/src/router.rs#L38-L65)に合わせ、形式不正は 400、許可外の鍵や証明不成立は 401 `invalid_proof`、手続きの無効と重複はそれぞれ 409 `invalid_flow` と `already_registered` で区別する。ログイン時の 401 から登録済みの鍵種やアカウントの有無を案内しない。
- **送信後**　`finish` 送信後に画面を閉じても確定を取り消せない。登録・ログイン・置換で応答を失ったら [`/me` でセッションを確認](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/web/src/auth/Account.tsx#L408-L452)する。復旧コードを再表示する API はない。追加では `/me` だけで新鍵の有無を確認できない。証明の自動再送は避け、元の手段を保持したまま追加鍵でのログインを確認する。
- **試行の消費**　証明検証まで進み失敗した試行は、[確定時に challenge を消費](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L637-L654)する。生きた登録フローでは新たに `/credentials/start`、ログイン・再認証では各 start からやり直す。メール・復旧確認後の再開判定には [`flow.ts` の `ml-dsa-87` による状態照会](../../../web/src/auth/flow.ts#L64-L100)がある。外付けを選んだことから、この照会を実際の鍵作成と取り違えない。
- **回数制限**　[ログインと再認証の証明試行](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L400-L428)は両方式合計で利用者 ID ごとに10分5回。成功分も数える。[上限](../../../crates/auth/src/flows.rs#L144-L170) ・ [予約処理](../../../crates/auth/src/flows.rs#L313-L367) ・ [429 と `Retry-After`](../../../crates/auth/src/router.rs#L60-L75)。ブラウザー内の取消しで `finish` が未送信ならこの枠は使わない。認証器本体の PIN 試行回数は別管理である。
- **古いブラウザー**　[`credentialJSON`](../../../web/src/auth/passkey.ts#L72-L107) は `toJSON()` を優先し、なければ手動変換する。登録で `getAuthenticatorData()` や `getPublicKeyAlgorithm()` がないと、[権威側の必須フィールド](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L861-L902)が欠けて 400 になり得る。必須値がそろわないときは送信前に互換性を案内する。固定値での補完や検証の緩和は行わない。

## 移行と紛失時の対応

**切替前に、移行できるかをアカウント単位で確認する。** 現行の既定値から RSA 登録の可能性はあるが、実数は不明。運用時は権限を持つ管理者が、保存された鍵のアルゴリズム・種類・曲線別件数、適合鍵または ML-DSA-87 もある利用者数、対象外の鍵しかない利用者数、判読不能件数を集計する。公開鍵本体・鍵 ID・個人情報は調査ログに出さない。登録の有無から本人が予備鍵や復旧コードを所持しているとは断定できない。

| 切替前の状態 | 推奨する対応 |
| --- | --- |
| 適合鍵がある | その鍵でログイン・再認証を確認する。過去の登録を「物理キー確認済み」と再分類しない。 |
| RSA のほかに使える別方式がある | その方式で再認証し、適合するキーを追加する。旧鍵は追加だけでは無効にならないため、切替後はログインと再認証の両方で除外する。 |
| RSA しかない | 切替前に現行版で再認証し、適合する予備鍵を追加して再ログインを確認する。切替後に残る経路は正規の復旧となる。移行未了者が残る場合は影響を記録し、切替日と救済方針を決める。RSA を許可し続ける例外は設けない。 |
| 鍵を紛失した | 使える手段があれば予備鍵を登録する。紛失鍵の失効は別に必要。現行に単独削除の入口はなく、全置換では他の正常な鍵も失効する。 |

[復旧条件](../../implement/auth.md#配送設定と復旧条件)は登録時にメールを確認したかで決まる。メールなしなら未使用コード1個、確認済みならコードとメールの両方が必要。配送を止めても確認済み利用者をコード単独に変更しない。復旧確認後にキー登録を中止しても使用済みコードは戻らず、置換権限が切れた場合は別の未使用コードが必要になる。予備のキーと復旧コードは別の場所に保管する。

**外部連携の扱い**　追加では世代が変わらない。復旧置換は世代を更新するため、旧世代の[通常セッション](../../../crates/auth/src/lib.rs#L118-L150)、[個人アクセストークン（PAT）](../../../crates/auth/src/external.rs#L201-L275)、[OAuth のトークン](../../../crates/auth/src/oauth/tokens.rs#L552-L593)、[MCP 検索の委譲](../../../crates/auth/src/delegations.rs#L416-L461)は照合時に使えなくなる。RSA 鍵の認証を止めるだけでは既発行のセッション等は失効しない。既発行分の扱いを切替前に決め、一律の世代更新を予備鍵の追加手順に組み込まない。

**将来の個別失効**　[現行のルート一覧](../../../crates/auth/src/router.rs#L308-L345)に認証器一覧・改名・個別削除はない。追加する場合は本人向けの表示名、再認証、最後の利用可能な手段の保護、処理中の証明の無効化、失効後の索引保持を設計する。利用者が付けた名前は機種証明として扱わない。
