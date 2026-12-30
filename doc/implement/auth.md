# 認証 HTTP API 契約

初回登録は認証器1個の登録で成立する。メール配送が有効な設置先は先に登録メールの到達を確認する。通常ログインと認証器追加時の再認証には、登録済みのパスキーまたは FIDO2 セキュリティキーによる利用者検証（UV）、または登録済み ML-DSA-87 鍵による署名と独立した PIN の両方を使う。復旧には未使用の復旧コード1個を使い、メール確認済み利用者には登録メールの確認も必要となる。復旧で新しい認証器を登録した時点で既存の認証器をすべて失効させる。[事前調査](research.md)・[原典「認証とMFA」](sousarc:page:f9afaa08-4b78-403d-bc19-50cdf8f2ee77)

## ログイン後のユーザオプション

「ユーザオプション」の「プロフィール設定」で表示名を保存すると、利用者メニューに新しい名前が反映される。ブラウザは `POST /api/v1/auth/profile` の応答に含まれる `user` を現在のセッションの表示に使う。

「認証設定」の「ログイン認証方式」から新しい認証方法を追加できる。利用者メニューの「認証方法の追加」も同じ画面への入口となる。追加では既存の再認証と認証器登録の手順を使う。[操作手順](run.md#表示名を変更する認証方法を追加する)

## 配送設定と復旧条件

権威サーバーの `[auth] email_delivery_enabled` は既定で `false`。無効時はSMTPの設定・接続・資格情報の読み込みが不要。有効時は既存のSMTP設定を検査する。登録開始時の設定でそのフローのメール確認要否を固定する。保存済みアカウントの email は確認済み文字列、メールなし登録は null。既存の文字列は引き続き確認済みとして読む。

| 登録時の条件 | 配送停止中の新規復旧 | 配送有効時の新規復旧 |
| --- | --- | --- |
| メールなし | コードのみ | コードのみ |
| メール確認済み | 配送再開後にメールとコードを確認 | メールとコードを確認 |

ブラウザは公開設定を取得して入力項目を切り替える。登録情報に含まれるメールの有無と現在の設定が合わなければ400とし、確認を希望した登録を暗黙にメールなしへ変更しない。復旧開始時に利用者が選ぶ方式は `code` または `email_and_code`。省略時は配送オフなら前者、オンなら後者。開始応答の次の手順は選んだ方式で決まり、IDの存在や登録時の条件を明かさない。メール方式では従来どおり、対象に確認済みアドレスがなければダミーのヒントを返す。権威側が保存済みの条件を照合して初めてコードを消費する。配送オフ時のメール方式の新規開始・送信は503 unavailable。配送済みの値は既存の期限とブラウザの束縛に従って確認できる。

## 通信と Cookie

初期公開 URL は `https://localhost:8443`、WebAuthn の RP ID は `localhost`。以下のパスは公開 URL に `/api/v1/auth` を付けた基点からの相対パス。[指定パスで公開](public-url.md)する場合、たとえば `/apps/arc/` の画面からは `GET /apps/arc/api/v1/auth/me` を送る。確認メールのリンクは公開 URL に `/#auth=email&…` を付けたものになる。権威サーバーはパスを含まない `auth.public_origin` と `Origin` を照合し、WebAuthn と ML-DSA-87 の署名にもこのオリジンを使う。配信サーバーはブラウザの `Origin`・`Cookie` と、応答の各 `Set-Cookie` を中継する。

- 全 POST は `Content-Type: application/json` と `X-SousARC-CSRF: 1` を必須とする。権威は `Origin` が公開 Origin と完全一致する場合だけ受け付ける。欠落・`null`・異なるポートは拒否し、別 Origin に CORS を許可しない。開始・ログアウトも同じ検査を行う。ブラウザは同一 Origin に Cookie 付きで送る。全応答は `Cache-Control: no-store`。[OWASP のカスタムヘッダーによる CSRF 対策](https://cheatsheetseries.owasp.org/cheatsheets/Cross-Site_Request_Forgery_Prevention_Cheat_Sheet.html#employing-custom-request-headers-for-ajaxapi)
- `/register/start`・`/login/start`・`/recovery/start` は、成功時に新たな乱数を `__Host-sousarc-pre` として発行する（15分）。後続のフローと challenge はこの Cookie のハッシュに結び付け、各要求で pre の有効性も確認する。メール中の値や JSON の ID だけで別ブラウザから完了することはできない。開始し直したブラウザでは最新の Cookie を使用する。通常セッションが有効な間、これらの開始は `409 invalid_flow`。
- 登録・ログイン・置換の成功時に pre を失効させ、独立した新しい `__Host-sousarc-session` を発行する（絶対期限12時間）。両 Cookie は乱数32バイトの Base64URL 文字列で、`Secure; HttpOnly; SameSite=Strict; Path=/`、Domain 指定なし、Max-Age は残存秒数。サーバーはハッシュで照合し、サーバー時刻で期限を検査する。失効時は同属性の `Max-Age=0` で消す。通常の利用者権限は有効な session Cookie にのみ与える。

## リクエストと成功応答

表は JSON オブジェクトの全フィールドを `{名前:型}` で示す。定数は引用符で囲む。記載したフィールドは必須、`{}` は空オブジェクト。本文も応答も UTF-8 JSON とする。標準 WebAuthn 型のフィールドは下記の規格に従う。

- `User={key:UUID,id:string,display_name:string}`。key はサーバー生成の UUIDv7 を小文字のハイフン付き文字列にする。id は `[A-Za-z0-9_-]{1,32}` の完全一致で一意、表示名は制御文字を含まない1〜80 Unicode スカラー値。email は254バイト以内の単一の ASCII メールアドレス。ドメインだけ小文字にそろえて照合する。
- `B` はパディングなし Base64URL 文字列。`T` は暗号学的乱数32バイトを B にした不透明値。flow_id は手続き、challenge_id は1回の署名・登録試行を識別する。`M` は `"webauthn"` または `"ml-dsa-87"`。`Code` は24バイトの乱数を B にした32文字。

| メソッド・パス | リクエスト | 成功応答 | 成立条件と効果 |
| --- | --- | --- | --- |
| GET `/options` | 本文なし | 200 `{email_delivery_enabled:boolean, api_verifier_protocols:string[]}` | 認証前に取得できる公開設定。検証画面に表示する方式を設定順で返す。 |
| POST `/register/start` | `{id:string,display_name:string,email?:string}` | 202 `{flow_id:T,next_step:"verify_email" または "register_credential"}` | 配送オンならメールを送信。オフなら同じpreのまま認証器の登録へ進む。 |
| POST `/register/email` | `{flow_id:T,email_token:T}` | 200 `{}` | 同じ pre で確認値を1回消費し、初回の鍵登録を許可。 |
| POST `/login/start` | `{id:string,method:M}` | 200 `GetChallenge` | 登録済み認証器での証明を要求。 |
| POST `/login/finish` | `{challenge_id:T,proof:GetProof}` | 200 `{user:User}` | 証明を検証し、通常セッションを発行。 |
| GET `/me` | 本文なし | 200 `User` | session Cookie から解決した利用者を直接返す。 |
| POST `/profile` | `{display_name:string}` | 200 `{user:User}` | 有効な session Cookie から解決した本人の表示名を、登録時と同じ条件で検査して更新する。 |
| POST `/logout` | `{}` | 200 `{}` | 提示されたセッションと pre をサーバーで失効させ、両 Cookie を消す。再送も200。 |
| POST `/reauth/start` | `{method:M}` | 200 `GetChallenge` | 通常セッションの本人に登録済みの認証器で改めて証明を要求。 |
| POST `/reauth/finish` | `{challenge_id:T,proof:GetProof}` | 200 `{flow_id:T}` | 同じセッションで認証器を1個追加する権限を発行（5分）。 |
| POST `/recovery/start` | `{id:string,method?:"email_and_code" または "code"}` | 200 `{flow_id:T,next_step:"recovery_email" または "recovery_code",email_hint?:string}` | ヒントはメール方式のみ。 |
| POST `/recovery/email` | `{flow_id:T,email:string}` | 202 `{}` | 登録先と一致すると、その登録先へ確認値を送る。不一致も同じ応答。 |
| POST `/recovery/verify` | `{flow_id:T,email_token?:T,recovery_code:Code}` | 200 `{}` | メール方式は両方の値、コード方式はメールなしのアカウントと未使用コードを確認し、同じpreに5分の鍵置換権限を付与。 |
| POST `/credentials/start` | `{flow_id:T,method:M}` | 200 `CreateChallenge` | 登録開始時の条件を満たす初回登録・再認証済み追加・確認済み復旧に共通。用途と対象利用者は保存済みフローから決める。 |
| POST `/credentials/finish` | `{challenge_id:T,proof:CreateProof}` | 初回 201 `{user:User,recovery_codes:Code[]}`、追加 200 `{user:User}`、置換 200 `{user:User,recovery_codes:Code[]}` | 初回と置換時は新しい8個の異なる復旧コードをこの応答だけで開示。追加は既存鍵を維持。置換は新しい鍵だけを有効にし、全旧セッションを失効させ、新セッションを発行。 |

メール確認値は用途別の T とし、ハッシュだけを保存する。発行後10分かフロー終了の早い方で失効する。権威は公開Originの /#auth=email&flow_id=…&email_token=… に遷移する単回リンクをメールで送る。ブラウザはフラグメントをすぐ消去し、同じpreと保存した手続き種別で確認する。確認値を元画面に入力する経路も提供する。復旧メールを送り直すと、同じフローの直前の値は失効する。試験はループバックの SMTP 受信箱から値を取得できる。確認値はメールだけに送り、復旧コードを返すのは初回登録・置換の完了応答だけとする。PIN を含むこれらの秘密値は URL やログに残さない。

## 両方式の challenge と証明

開始時にサーバーは challenge_id とともに、用途（初回・追加・置換・ログイン・再認証）、方式、利用者、フロー、開始元 Cookie、期限、検証状態を保存する。期限は発行後5分と親の権限期限の早い方。finish は対応する用途・方式・Cookie・利用者の鍵世代を照合し、同じ試行は1回しか確定させない。同じフローで鍵登録を開始し直したら前の challenge を失効させる。開始元と用途が一致した試行では証明が不正でもその challenge を消費し、次の試行には新しく発行する。

| 方式 | CreateChallenge / GetChallenge | CreateProof / GetProof |
| --- | --- | --- |
| WebAuthn | 生成 `{challenge_id:T,method:"webauthn",publicKey:PublicKeyCredentialCreationOptionsJSON}`、認証は同じ外形で `publicKey:PublicKeyCredentialRequestOptionsJSON` | 生成 `{method:"webauthn",credential:RegistrationResponseJSON}`、認証は同じ外形で `credential:AuthenticationResponseJSON` |
| ML-DSA-87 | 共に `{challenge_id:T,method:"ml-dsa-87",nonce:T,purpose:P}`。P は `"register"`・`"add"`・`"replace"`・`"login"`・`"reauth"` のいずれか | 生成 `{method:"ml-dsa-87",public_key:B,signature:B,pin:string}`、認証 `{method:"ml-dsa-87",credential_id:B,signature:B,pin:string}` |

**WebAuthn**　上記4型の必須・任意フィールドとバイナリ表現は WebAuthn Level 3 の JSON 辞書に従う。ブラウザは `publicKey` を `parseCreationOptionsFromJSON` / `parseRequestOptionsFromJSON` で変換し、`navigator.credentials.create({publicKey})` / `get({publicKey})` の結果を `toJSON()` で渡す。権威は webauthn-rs の `start_passkey_registration` / `start_passkey_authentication` が生成した検証状態を保持し、対応する finish に渡す。生成時の `user.id` は User.key の16バイト、`user.name` は id、`user.displayName` は display_name。認証時は対象者の有効な鍵だけを allowCredentials に含める。生成の `authenticatorSelection.userVerification` と認証の `userVerification` はともに `"required"`。サーバー側でも Origin、RP ID、challenge、UP・UV を検証し、認証時は登録鍵による署名を検証し、userHandle があれば対象者の16バイトと照合する。検証済みカウンターを更新し、旧値・新値のいずれかが非ゼロで増加しなければ拒否する。[WebAuthn の JSON 型](https://www.w3.org/TR/webauthn-3/#iface-pkcredential)・[webauthn-rs](https://docs.rs/webauthn-rs/latest/webauthn_rs/struct.Webauthn.html)

「パスキー」と「セキュリティキー（USB・NFC など）」はともに `method: "webauthn"`。外付けキーを選んだ場合は作成時に `authenticatorAttachment: "cross-platform"`、作成と認証の両方で `hints: ["security-key"]` を設定する。利用者 ID を指定して認証するため、常駐鍵は必須としない。キーの PIN は OS またはブラウザーが取り扱い、SousARC の入力欄や API には渡さない。画面での選択や接続方式の情報から、物理機器の種類やメーカーを認定することはできない。[外付けキーの実機確認](../research/fido2/preflight.md)

**WebAuthn の認証鍵は ES256（COSE -7、EC2、P-256）に限定する。** 登録要求にはこの方式だけを提示する。権威サーバーが登録の検証後に公開鍵の方式・曲線と `publicKeyAlgorithm` を確認する。認証開始時に許可鍵を絞り、完了時とカウンター更新時にも保存鍵を再確認する。追加と復旧の `excludeCredentials` には対象外となった既存鍵も含める。RSA などの対象外の鍵だけを登録した利用者はそのままではログインできない。切替前に[他の認証手段と復旧手順](../research/fido2/integration.md#移行と紛失時の対応)を確認する。

**ML-DSA-87**　ブラウザは `crypto.subtle` で鍵を生成する。public_key は DER SPKI、credential_id はその DER の SHA-256 を B にした値。署名対象は次の **5行を LF で連結した UTF-8**（末尾 LF なし）。ブラウザは現在の画面操作と purpose の一致を確認し、2行目は自分の `location.origin` を使う。サーバーは保存した値と設定の公開 Origin から同じ列を作る。

```text
SousARC/auth/v1
<origin>
<purpose>
<challenge_id>
<nonce>
```

WebCrypto の `sign("ML-DSA-87", privateKey, bytes)`（pure ML-DSA、空の context）で署名する。サーバーは SPKI のアルゴリズムが ML-DSA-87 で、署名が4,627バイトであることを検査して検証する。鍵登録では提示された鍵で所有を証明し、その鍵専用の PIN を設定する。認証では対象者の有効な credential_id を引き、その鍵の署名と PIN の両方を同じ試行で検証する。PIN は ASCII 数字8〜12桁の文字列で先頭ゼロも保存時の入力に含む。ブラウザは保存した暗号化ファイルを選び直して内容を照合してから、鍵登録の完了要求を送る。PIN と各復旧コードは別々の乱数 salt 16バイト、Argon2id v19（64 MiB、反復3、並列度4、出力32バイト）の PHC 文字列で保存する。[WebCrypto の ML-DSA](https://wicg.github.io/webcrypto-modern-algos/#ml-dsa)・[FIPS 204](https://csrc.nist.gov/pubs/fips/204/final)・[RFC 9106](https://www.rfc-editor.org/rfc/rfc9106.html)

**端末鍵ファイル**　ブラウザは初回・追加・置換の finish 前に、秘密鍵を暗号化して利用者の端末へ保存する。ファイルは UTF-8 JSON `{version:1,origin:string,credential_id:B,salt:B,iv:B,ciphertext:B}`。PIN と別のファイル用パスフレーズの UTF-8（正規化なし）と乱数 salt 16バイトから、PBKDF2-HMAC-SHA-256・600,000回で AES-256 鍵を導出する。乱数 IV 12バイト、AAD は `UTF8(origin + LF + credential_id)`。AES-GCM で PKCS#8 DER を暗号化し、ciphertext に暗号文と末尾16バイトのタグを格納する。再読込時は版・自分の Origin を確認して復号し、秘密鍵を抽出不可で import する。平文の秘密鍵・ファイル用パスフレーズは端末のメモリー内だけで扱う。ML-DSA 非対応のブラウザはその方式を無効にし、パスキーを選択できる。

## 失敗・同時実行

エラー本文は常に `{"error":"コード"}`。400 `invalid_request` は型・書式、415 `unsupported_media_type` は POST の媒体型、403 `forbidden` は Origin・CSRF・開始元 Cookie の不一致、401 `unauthenticated` は通常セッションの欠落・失効、401 `invalid_proof` は認証器・PIN・メール・復旧コードの検証失敗。存在しないログイン ID・未登録方式も `invalid_proof`。409 `invalid_flow` は未発行・期限切れ・消費済みのフローや challenge、手順や用途の違い、409 `already_registered` は利用者 ID または鍵の重複。DB・SMTP 障害は503 `unavailable`。配信側で権威に接続できない場合は502 `unavailable`、中継する本文が128 KiBを超えた場合は413 `invalid_request` を返す。セッションを発行する応答を失った場合は `/me` で状態を確認できる。登録メール・復旧コードの確認直後に応答を失った場合、ブラウザは同じ pre と flow_id による `/credentials/start` で鍵登録へ進める状態かを照合する。初回コードの再表示 API はない。

コンテンツサーバーが `/api/v1/auth/` 配下で原典（権威）サーバーにリクエストを送って応答を受け取れなかった場合、502 の本文を保ち、`X-SousARC-Upstream-Error` ヘッダーに[通信障害の分類](deploy.md#auth-gateway)を付ける。原典が返した 401 や 503 には付けない。画面には HTTP ステータスと既知の分類に対応した説明を表示する。旧版の 502 や未知の分類では中継の失敗だけを示し、認証情報、内部 URL、例外、応答本文やヘッダーの値は表示しない。

初回と「再接続」のたびにログイン状態（`GET /me`）と公開設定（`GET /options`）を並行して取得する。`/me` が 502 の間は接続障害と「再接続」を一度だけ表示する。ログイン状態が判明したら、公開設定の完了を待たずに通常のログインやログイン済みの操作に戻る。登録・認証の入力内容は自動で再送しない。保存済みの手続きは従来どおり再開可否を照合する。

公開設定は自動再取得や「設定を再取得」でも前回の要求を中止し、最新の要求の成功・失敗だけを反映する。画面の破棄時も要求を無効にする。メール配送の有無と API 検証方式は同じ応答から更新する。設定が必要な箇所には取得中の案内、失敗時には原因と「設定を再取得」を表示する。設定の再取得中も登録・復旧の入力を保ち、受信済みの確認値の入力や API トークンの管理は続けられる。

メール送信は宛先ごとに10分3回まで。ログイン・再認証の証明試行は両経路合計で利用者 ID ごとに10分5回、メール・復旧の照合も ID ごとに10分5回まで。新しい pre や challenge でも枠を引き継ぐ。最初の試行からの固定窓とし、高コストの検証前に原子的に枠を確保する。超過は429 `rate_limited` と `Retry-After`（窓の残り秒数）。

権威の認証層はバイト列の取得、prefix 走査、複数キーの期待値一致を条件とする原子的 batch に次の操作をまとめる。各フロー・セッションに利用者の鍵世代を記録し、通常セッションの解決時にも現世代と照合する。

| 操作 | 同時に確認・確定するもの |
| --- | --- |
| 登録・ログイン | フローと challenge の未消費・期限・世代を照合。登録は ID と鍵索引の不存在、User・鍵・8ハッシュ・セッションをまとめて確定。ログインは鍵の更新とセッション発行を challenge 消費と同時に確定。 |
| 追加・置換 | 追加は現在も有効な再認証元セッション、置換は有効な復旧権限を確認。新しい鍵の重複を検査し、権限・challenge の消費と鍵集合の更新を一括確定。置換では世代を進めて旧鍵・全旧セッション・進行中の旧世代フローを無効化し、新世代でセッションを作る。 |
| 確認・復旧 | メール確認は同じ pre・用途の未使用値を消費。復旧は登録時の条件を検査し、該当する未使用コードとメール方式の際の確認値を期待値に含め、置換権限付与と一括確定。置換確定時は旧コード一式を失効させ、新規コード一式のハッシュを保存する。 |

条件不一致では一部だけを保存しない。再読込して消費・失効・重複を判定し、並行要求のうち成立した1件にだけ成功を返す。

## 受入例

1. 配送有効時は `{"id":"mio","display_name":"澪","email":"mio@example.test"}` で登録開始。試験 SMTP の値を同じブラウザで確認し、鍵登録で201と32文字×8個を得る。確認前は鍵登録不可、別ブラウザに flow_id とメール値をコピーしても403。完了後の `GET /me` は例えば `{"key":"019b0000-0000-7000-8000-000000000001","id":"mio","display_name":"澪"}`。
2. 各方式で logout → me が401 → 再ログイン → me が同じ key。WebAuthn は UV なしを拒否。ML-DSA は保存ファイルの再読込で成功し、誤ったファイル用パスフレーズでは端末で復号失敗、正しい署名と誤 PIN では401。別 pre での login/finish は403、消費済み challenge から追加のセッションは発行されない。
3. パスキーで再認証して ML-DSA 鍵を追加し、逆方向も試す。追加後は両鍵でログインできる。再認証から5分経過、別セッションへの flow_id 転用、logout 後はいずれも追加できない。
4. 登録メールとコード1個で復旧を確認しても me・文書の取得は401。両方式をそれぞれ置換先として試す。置換成功後は新鍵だけでログインでき、別ブラウザの旧 session は401。使用したコードを再び使えず、置換後に提示した新規8コードだけが利用できる。
5. 同じ finish または復旧コードを同時に2回送ると確定は1件。期限後の challenge は409、誤 PIN を別 challenge で5回試した後は6回目が429。正しい Cookie があっても異なる Origin・CSRF ヘッダー欠落の POST は403。
6. 配送オフで ID と表示名だけで登録し、復旧コードで鍵を置換。オンに切り替えた後も同じアカウントをコードで復旧できる。メール確認済みの利用者はオフに切り替えた後も通常の認証器でログインでき、コード単独の復旧要求は拒否される。
7. ログイン後に「プロフィール設定」で表示名を変更し、利用者メニューと `GET /me` に新しい名前が反映されることを確認する。既存の認証器で再ログインしたときにも同じ名前を確認する。無効な表示名やセッションのない状態での要求は拒否する。
