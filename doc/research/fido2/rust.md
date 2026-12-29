# Rust の選定と鍵の検証

[事前調査の結論](README.md) ・ [現在の処理と画面](integration.md) ・ [暗号方式の判断根拠](security.md)

**権威サーバーでは `webauthn-rs` の `Passkey` を継続する。** 外付けキーの登録に必要な UP・UV、既存鍵の除外、利用者 ID に対応する鍵での認証を実現できる。最大の差分は、標準設定が許す RS256 を SousARC の受理条件から外すことにある。以下は `14c4a7e83fbd` と、ロックされた配布版ソースを照合した結果である。

## 固定版と選択肢

[`crates/auth/Cargo.toml` 28–36行](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/Cargo.toml#L28-L36) は本体に `webauthn-rs = "0.5"`、開発用に `webauthn-authenticator-rs` の `softpasskey` を指定する。[`Cargo.lock` 5105–5203行](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/Cargo.lock#L5105-L5203)では本体・core・proto・attestation-ca・テスト用認証器はいずれも **0.5.5**。依存の更新を前提にしない。

| 候補 | 対応する役割と採否 |
| --- | --- |
| [`webauthn-rs` 0.5.5](https://docs.rs/webauthn-rs/0.5.5/webauthn_rs/struct.Webauthn.html) | **採用継続**。RP（認証を受けるサービス）側の登録・認証と検証状態を扱う。保存済み `Passkey` と現行フローを使える。鍵を検査する公開 API がある。 |
| [`webauthn-rs-core` 0.5.5](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#108-130) | 間接依存。低水準の `credential_algorithms` は候補と内部状態の両方を最初から制限できる。一方、UV・拡張・検証状態・保存形式の整合を自前で維持する範囲が増え、[上流も直接利用を避けるよう案内](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/lib.rs.html#7-14)している。初期案では直接依存しない。 |
| [`nazo-passkey` 0.3.0](https://docs.rs/nazo-passkey/0.3.0/nazo_passkey/) | 別の RP 実装。[登録候補](https://docs.rs/nazo-passkey/0.3.0/src/nazo_passkey/ceremony.rs.html#22-35)は ES256 と EdDSA。RSA を提示しない利点があるが、ES256 限定の照合、UV 設定、既存データ・処理中の状態の移行が必要。移行する利益は小さい。 |
| [`webauthn-rs-proto` 0.5.5](https://docs.rs/crate/webauthn-rs-proto/0.5.5/source/Cargo.toml.orig#18)・[`web-sys` 0.3.106](https://docs.rs/web-sys/0.3.106/web_sys/struct.CredentialsContainer.html) | JSON 型やブラウザー API の WASM バインディング。将来フロントを Rust に寄せる場合の候補。現行 TS の変換と二重になるため今回は追加しない。 |
| [`webauthn-authenticator-rs` 0.5.5](https://docs.rs/crate/webauthn-authenticator-rs/0.5.5/source/Cargo.toml.orig#47) | **開発用を維持**。`softpasskey` でサーバー試験が可能。ネイティブなら USB HID 用 `usb`、PC/SC 用 `nfc`、Windows 用 `win10` 等がある。Web で YubiKey を使うために `vendor-yubikey` を有効にする必要はない。 |
| [`ctap-hid-fido2` 3.5.11](https://docs.rs/ctap-hid-fido2/3.5.11/ctap_hid_fido2/)・[1Password `passkey` 0.6.0](https://docs.rs/passkey/0.6.0/passkey/) | 前者は端末の HID 経由で FIDO2 機器を操作する用途、後者は [WebAuthn クライアントや認証器の構築](https://github.com/1Password/passkey-rs)が中心。サーバーに導入しても利用者の USB キーを操作できない。 |
| [`yubikey` 0.8.0](https://docs.rs/yubikey/0.8.0/yubikey/) | YubiKey のスマートカード機能 PIV を扱う。FIDO2 での Web ログインは別のアプリケーションを使うため対象外。 |

未導入の候補は役割と公開仕様を比較した。移植・ビルド・実機での相互運用試験までは行っていない。

### なぜ `SecurityKey` に切り替えないのか

| 0.5.5 の高水準 API | 登録と認証の違い | 今回の判断 |
| --- | --- | --- |
| [`Passkey`](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#534-576) | 登録は UV 必須、常駐必須なし、機器の接続方法の指定なし、証明要求は `none`。同期型を許容する。[認証も UV 必須](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#674-694)。 | 本人確認の水準と保存型を保ったまま、外付けの選択だけをブラウザーで指定できる。 |
| [`SecurityKey`](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#837-902) | 外付けのヒントを渡せるが、標準の UV は登録・[認証](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#954-979)とも `Preferred`。存在確認だけの設定もある。 | 型名だけで UV 必須や専用物理機器の使用は保証されない。転換しない。 |
| [`AttestedPasskey`](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#1139-1198) | 許可 CA リストを使い、`direct`、UV 必須、同期可能な資格情報の拒否を組み合わせる。 | 機種の信頼性が要件になったときに再検討。CA・機種・失効・認証経路の方針と保存型を追加設計する必要がある。 |

現在使う `danger-allow-state-serialisation` は [`PasskeyRegistration` / `PasskeyAuthentication` のサーバー内保存](../../../crates/auth/src/records.rs#L158-L174)に、`danger-credential-internals` は [カウンターの取得](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L125-L151)や [UV の再確認](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L790-L796)に使われる。状態をブラウザーへ渡したり、内部フィールドを JSON で書き換えたりしない。UP だけにする機能は有効にしない。

## RSA を許可しないための処理順

### 現行の落とし穴

[`AuthConfig::build`](../../../crates/auth/src/config.rs#L44-L59) は `WebauthnBuilder` に RP ID、Origin、RP 名を渡す。[0.5.5 のビルダー](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#239-411)は非公開の `algorithms` を [`secure_algs()`](https://docs.rs/webauthn-rs-proto/0.5.5/src/webauthn_rs_proto/cose.rs.html#43-56) で初期化し、公開の候補設定メソッドは見当たらない。この既定値は `[-7, -257]`。ES256 が先頭でも RS256 の選択を許す。

さらに、core は[ブラウザーに送る候補と登録検証用の状態を別々に作る](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#298-363)。送信直前に候補だけを絞っても、[登録完了時のライブラリ検査](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#715-748)が参照する状態には RS256 が残る。**提示、保存、利用のすべてを権威側で制限する。**

### 共通の許可条件（提案）

`Passkey::cred_algorithm()` が `COSEAlgorithm::ES256` であり、かつ `get_public_key().key` が `COSEKeyType::EC_EC2` で、曲線が `ECDSACurve::SECP256R1` の場合だけ許可する。その他は将来追加される値も含めて拒否する。[公開 getter](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/interface.rs.html#60-76) ・ [公開される型](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#207-229) ・ [曲線と鍵の表現](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/interface.rs.html#100-241)

core は [EC2 の COSE アルゴリズムと曲線を別々に読み取る](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/crypto.rs.html#280-328)。座標長・公開鍵の妥当性・署名の検査はライブラリに委ね、SousARC は上の組を確認する。独自の CBOR デコーダーや署名検証器を増やさない。[固定版での型確認](verification.md#固定版での型確認)

**JSON の照合値を取り出す位置**　0.5.5 の [`AuthenticatorAttestationResponseRaw`](https://docs.rs/webauthn-rs-proto/0.5.5/src/webauthn_rs_proto/attest.rs.html#125-138) には `publicKeyAlgorithm` がない。[`serde_json::from_value` に渡す前](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L752-L759)に形式検査済みの値を保持する。照合の基準は登録検証で得た鍵のアルゴリズムとする。

| 順 | 基点の関数 | 追加する条件 |
| --- | --- | --- |
| 1 | [`credentials_start`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L289-L311) | `start_passkey_registration` の返値の [`options.public_key.pub_key_cred_params`](https://docs.rs/webauthn-rs-proto/0.5.5/src/webauthn_rs_proto/attest.rs.html#15-40) を `[{"type":"public-key","alg":-7}]` の1件に限定する。候補が得られない場合は開始を中止する。空配列は [WebAuthn が ES256 と RS256 を補う](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-createCredential)ため送らない。 |
| 2 | [`verify_creation`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L744-L797) | `finish_passkey_registration` 成功後、ID・UV に加えて返された `Passkey` に共通条件を適用する。`response.publicKeyAlgorithm` との不一致も拒否する。現行の[整数としての形式検査](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L881-L892)や、クライアントが別途送る公開鍵だけには依存しない。 |
| 3 | [`credentials_finish`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L595-L652) | 条件外は `InvalidProof` とし、索引・アカウント・復旧コード・セッションの書き込みに進めない。既存の challenge 消費と再試行を維持する。`CredentialAlteredAlgFromRequest` は除外 ID との一致でも返るため、すべてを重複扱いにしない。 |
| 4 | [`assertion_challenge`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L235-L258) | ログイン・再認証で共通条件を満たす現役鍵だけを `start_passkey_authentication` に渡す。これで [`allowCredentials` と検証状態](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#994-1037)が一致する。0件なら現行どおり `InvalidProof`。`get` に `pubKeyCredParams` はない。 |
| 5 | [`verify_assertion`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L489-L515)・[`VerifiedAssertion::update`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L125-L151) | ID・`userHandle` 照合後、認証完了の前に現在の該当鍵にも共通条件を適用する。署名・UV の検証後、結果の ID に合う最新の鍵で許可条件とカウンターを再確認する。切替前に作った状態や [同時更新時の再試行](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L388-L430)にも適用する。 |

**除外リストの扱いに注意する。** [`passkeys(account)`](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L58-L67) は認証用と登録時の除外用に共用されている。認証に使える鍵の絞り込みは手順4に置く。追加・置換の `excludeCredentials` は旧アルゴリズムを含む現役の全 WebAuthn ID を維持する。失効済みの ID と公開鍵の再登録は既存の索引で防ぐ。

同じ判定を全権威サーバーで使い、切替時は旧版による新規受付を止める。旧状態は失効または有効期限まで待ち、完了時の照合も必ず実施する。公開 API の候補設定が将来追加されたら、内部状態も単一にできるかを再評価する。候補に RSA を残す設定での切戻しは避ける。

## WASM に移す場合の差分

現行の [WASM ビルド](../../../web/scripts/build-wasm.mjs#L1-L13) は [`crates/ssdf`](../../../crates/ssdf/Cargo.toml#L38-L43) を対象とし、認証 UI は [TypeScript](../../../web/src/auth/passkey.ts#L109-L136) にある。`wasm-bindgen` [0.2.129](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/Cargo.lock#L5016-L5019) と `web-sys` [0.3.106](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/Cargo.lock#L5085-L5088) はロックに存在する。ロックにあるだけでは認証用のバインディングは有効にならない。

- Rust 側から呼ぶなら `Navigator`、`CredentialsContainer`、`CredentialCreationOptions`、`CredentialRequestOptions`、`PublicKeyCredential` 等の機能を選択し、`create_with_options` / `get_with_options` の Promise・例外・キャンセルを扱う。呼び出す先は同じブラウザー API で、OS が利用できる機器や PIN 操作の制約は残る。
- `webauthn-rs-proto` の `wasm` 機能による[登録応答への変換](https://docs.rs/webauthn-rs-proto/0.5.5/src/webauthn_rs_proto/attest.rs.html#139-209)では `transports` が `None`、出力名は `extensions`、`response` に `authenticatorData` と `publicKeyAlgorithm` がそろわない。SousARC が求める [Level 3 の JSON 形式](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L861-L903)にはそのまま適合しない。現行の `toJSON()` と手動変換の経路を残す方が変更が少ない。
- RP の許可条件や署名検証をクライアント WASM に移しても、サーバーが信頼できる検証結果にはならない。登録状態、公開鍵、世代、署名カウンターは引き続き権威側で管理する。

**依存更新時の確認**　[Origin 検査に関する上流告知](https://github.com/advisories/GHSA-22w3-693w-x895)は core と authenticator の 0.5.5 を修正版に挙げる。この告知だけで全依存の安全性は判断できない。更新時は公開 Origin、既定の候補・UV、保存済み `Passkey` の読取、[公開鍵索引の JSON 表現](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L95-L107)、処理中の検証状態に対する互換性を併せて試す。
