# FIDO2 の条件と製品差

[事前調査の結論](README.md) ・ [サーバーでの強制箇所](rust.md) ・ [受入試験案](verification.md)

## 何を本人確認の根拠とするか

SousARC が受け入れるのは、**このサービスに登録した鍵による署名と、利用者の操作および本人確認が成功したことを示す応答**である。ログインのたびに利用者が PIN を手入力したことや、その鍵が特定メーカーの製品に入っていることまでは保証しない。

| 当事者 | 受け持つ処理 |
| --- | --- |
| SousARC の権威サーバー（RP） | 使い捨ての challenge と利用者・目的・期限を対応させ、登録された公開鍵と検証済みの結果でログインを判定する。 |
| React とブラウザー | [WebAuthn Level 3（W3C 勧告、2026年8月25日）](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/) の `create` と `get` を使う。OS の選択画面でキーの接続や操作を案内する。 |
| ブラウザー・OS と外付けキー | [CTAP 2.3（FIDO Proposed Standard、2026年2月26日）](https://fidoalliance.org/specs/fido-v2.3-ps-20260226/fido-client-to-authenticator-protocol-v2.3-ps-20260226.html) §§6.1–6.5 等を参照。USB・NFC 等で鍵の生成や署名を依頼する。CTAP 2.3 への対応自体は参加条件にしない。 |

- **UP（User Presence）** はタッチ等で人が操作したことを示す。**UV（User Verification）** は PIN や指紋等で認証器の利用者を確認したことを示す。登録と認証の両方で UV を `required` にし、UP と UV を検証する。ES256 に対応していても UV ができない U2F 専用機は対象外とする。[WebAuthn §6.1](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-authenticator-data)
- **FIDO2 PIN はキーのための PIN**。入力は OS・ブラウザーの正規のダイアログに任せる。SousARC は入力欄を設けず、送信・保存・記録しない。既存の ML-DSA 用 PIN を流用しない。CTAP の `getInfo` では内蔵 UV、クライアント経由の PIN、常駐鍵の可否は別項目で、通常 RP はこれらを直接読めない。UV フラグから確認手段も逆算できない。
- [固定版の登録設定](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#541-556)では [`credProtect` 拡張](https://fidoalliance.org/specs/fido-v2.3-ps-20260226/fido-client-to-authenticator-protocol-v2.3-ps-20260226.html#sctn-credProtect-extension)に `userVerificationRequired` を要求するが、拡張非対応の場合も作成を許す。機器内での保護設定にかかわらず、RP は毎回 UV を検査する。
- **RP ID への結び付き**がフィッシング耐性の根拠となる。[NIST SP 800-63B-4「Verifier Name Binding」](https://pages.nist.gov/800-63-4/sp800-63b.html)を参照。既存のメール・復旧コードによる置換、セッション、別の認証方式も同じ保証を持つとは言えない。特定の保証レベルや二つの認証器を毎回使うことを表明しない。

## 認証鍵に許可する暗号方式

ECDSA は署名方式の名前で、強度の決定には曲線などの指定が要る。ここでは「ECDSA 以上」を **P-256 相当の古典計算機に対する約128ビット以上**と解釈した。基準は [NIST SP 800-186 表1](https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-186.pdf#page=18)。そのうち機器・ブラウザー・既存 Rust 実装の共通部分として、初期の WebAuthn 許可集合を一つにする。

| 対象 | 採否と条件 |
| --- | --- |
| **ES256（`-7`）** | **採用**。ECDSA / SHA-256、COSE の `kty=2`（EC2）、`crv=1`（P-256 / secp256r1）の組のみ。非圧縮形式の x、y は各32バイト。曲線上の有効な公開鍵であることと署名の検査はライブラリに任せる。 |
| ES384（`-35`）、ES512（`-36`）、EdDSA（`-8`） | P-384、P-521、Ed25519 はそれぞれ約192、256、128ビット相当。候補に含めるには機種ごとの対応、全クライアント、検証器、保存済み鍵との互換性の裏付けが要る。初期は許可しない。 |
| **RSA 系すべて** | **拒否**。`kty=3`、RS256/384/512（`-257/-258/-259`）、PS256/384/512（`-37/-38/-39`）、RS1（`-65535`）等。将来の追加や未知の組を含め、許可した組以外を拒否する。登録後や旧鍵のログインに例外を作らない。 |
| 既存の ML-DSA-87 | 独立した鍵ファイル方式として継続。WebAuthn による ES256 ログインに耐量子性をうたわない。 |

**識別子についての注意**　[IANA COSE 登録簿](https://www.iana.org/assignments/cose/cose.xhtml#algorithms)と [RFC 9864 §4.4](https://www.rfc-editor.org/rfc/rfc9864.html#section-4.4) は、複数の曲線に解釈できる従来の ES256 識別子を Deprecated としている。一方、[WebAuthn §5.8.5](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-alg-identifier)は `-7` を P-256・非圧縮に固定し、[§5.4](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#dom-publickeycredentialcreationoptions-pubkeycredparams)は互換性上 `-9`（ESP256）の提示を推奨していない。この用途では `-7` を使う。同節の幅広い機種向けの推奨 `-8, -7, -257` から意図的に絞るため、対応機種が減ることを受け入れる。[開始・完了・既存鍵への適用手順](rust.md#rsa-を許可しないための処理順)

## サーバーで確認すること

[登録の検証（W3C §7.1）](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-registering-a-new-credential)と[認証の検証（§7.2）](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-verifying-assertion)に従う。以下は維持・追加する条件であり、現行版がすべて満たすことを示す一覧ではない。

1. **接続先**　公開 Origin は HTTPS の正規形でポートも照合する。RP ID はポートを含まないホスト名とし、必要最小限のドメインに限る。例は `https://localhost:8443` と `localhost`。IP アドレスを使わない。親ドメインを使う場合も公開サフィックスは使わず、サブドメインや任意ポートを一括で許可しない。RP ID を変えると従来の鍵を使えなくなる。[起動時の条件](../../../crates/config/src/auth.rs#L144-L193) ・ [RP の構築](../../../crates/auth/src/config.rs#L44-L59)
2. **共通**　`clientDataJSON` の `type`（`webauthn.create` / `webauthn.get`）、challenge、Origin、`authenticatorData` の `rpIdHash`（期待する RP ID の SHA-256）、UP・UV を照合する。別サイトへの埋め込みは認めない。[配信時の CSP](../../../crates/content/src/main.rs#L51-L58) と HTTP の Origin・CSRF 検査を維持する。署名対象に含まれる `crossOrigin=true` や想定外の `topOrigin` も両経路で拒否する受入試験を置く。0.5.5 の [登録処理](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#484-502)と[認証処理](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#797-845)では明示的な検査範囲が異なるため、必要な条件は RP で補う。
3. **登録**　`id`、`rawId` と検証結果の ID の一致、取り出した `credentialPublicKey` の許可条件、重複、登録先アカウントと処理の対応を確認する。`fmt=none` の登録応答には証明署名がない。所持確認を登録直後にも求める場合は、新しい challenge でその鍵による `get` を成功させてから有効化する追加設計が要る。現行の初回登録はその場でセッションを発行する。
4. **認証**　アカウントに属する現役鍵 ID と、返された場合の `userHandle` を照合する。保存した許可鍵で `authenticatorData` の元バイト列に `SHA-256(clientDataJSON の元バイト列)` を連結したデータの署名を検証する。JSON を再構築して検証しない。[固定版での署名検証](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#911-930)
5. **保存の直前**　消費済み・期限切れ・世代不一致を除き、最新の保存値と照合して条件付きで確定する。失敗後は新しい challenge でやり直す。[SousARC の認証確定処理](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L388-L475)

### バックアップと署名カウンター

[BE（バックアップ適格性）と BS（バックアップ状態）](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-credential-backup)は製品種別を示さない。

| BE, BS | 解釈と判断 |
| --- | --- |
| 0, 0 | 単一デバイス用。外付けキーや非抽出性の証明には使わない。 |
| 0, 1 | 不正な組として拒否。 |
| 1, 0 または 1, 1 | バックアップ可能。後者はバックアップ済み。通常のパスキー経路を維持するため両方を許し、BS の変化を保存する。 |

規格上 BE は不変である。固定版の [`Passkey` は BE の昇格を許可](https://docs.rs/webauthn-rs/0.5.5/src/webauthn_rs/lib.rs.html#674-694)し、[core は BS を保存済みの BE と照合](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/core.rs.html#880-897)する。そのため `00 → 10` は通り得るが `00 → 11` は拒否される。今回の選択肢追加では両ビットを認可条件に使わない。将来、単一デバイス限定を設ける場合には、更新前に BE の不変性を確認し、既存鍵への影響も評価する。

[署名カウンター](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-sign-counter)は新旧とも 0 なら判定材料がなく許容する。片方でも非ゼロなら新しい値が大きいときにだけ進める。[現行の明示的な拒否処理](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L125-L151)を残す。異常は複製のほか、故障や並行応答の順序逆転でも生じ得るため、複製と断定したり勝手に全鍵を失効させたりしない。

## 外付けを選ぶことと機種の証明

初期案は `attestation: "none"` のままにする。`hints`、`cross-platform`、`transports`、自己申告名や未検証の AAGUID から機種を認定しない。別の端末の利用もあり得る。通常の画面から登録された外付けキーも利用できる。

将来「承認済みの物理機器だけ」を要求する場合、次の準備が整うまで、その保証を付けない。

- [証明の種類](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-attestation-types)を定め、`direct` を要求して許可形式、署名、証明書の有効性・失効、信頼するルートへの経路、機種と AAGUID の整合を検証する。証明なし・自己証明・同意拒否・信頼不能は制限枠で拒否する。バッチ証明でシリアル番号や現在の接続方法は保証されない。個体識別を伴う企業向け証明には別途プライバシーの検討が要る。
- [FIDO Metadata Service v3.1.1](https://fidoalliance.org/specs/mds/fido-metadata-service-v3.1.1-ps-20260105.html) を使う場合は署名・証明書・通番を検証し、定期更新、状態変更時の既存鍵の再評価、更新不能時の扱いを決める。ログイン、追加、再認証、復旧、他方式を通じて制限を維持する。
- **RSA 排除の範囲を分けて検証する。** 今回一律で拒否するのは認証用公開鍵である。[packed の証明署名](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/#sctn-packed-attestation)、各証明書の主体公開鍵と発行者署名、メタデータ署名、HTTPS の TLS は別々の判断が要る。実際に [Yubico の公開 CA 資料](https://developers.yubico.com/PKI/yubico-ca-certs.txt)を OpenSSL で表示すると、`Yubico FIDO Root CA Serial 450203556` は公開鍵が `rsaEncryption`、自己署名が `sha256WithRSAEncryption` だった。これは公開資料の形式確認で、個別機器の経路の確認ではない。RSA 依存の信頼経路は新設しない。`none` は要求値にすぎず、ライブラリ内部での RSA 処理の不在や既存 TLS を含む全層での不使用は未確認である。

## 製品選定と取り扱い

下表は公開仕様から選んだ試験候補である。SousARC での実機確認は[受入試験](verification.md)に残る。

| 候補 | 公式資料から分かること |
| --- | --- |
| YubiKey 5 シリーズ（5C NFC 等） | [世代別の FIDO 機能表](https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html)では 5.0.x–5.8.x に P-256、5.2.x 以降に Ed25519 と credProtect、5.6.x 以降に P-384 がある。[RS256 は 5.1.x 以前](https://developers.yubico.com/WebAuthn/WebAuthn_Developer_Guide/Algorithms.html)のため旧機でも `-7` だけを要求する。 |
| Security Key C NFC by Yubico | [黒モデルの仕様](https://www.yubico.com/product/security-key-c-nfc-by-yubico-black/)で FIDO2 P-256 と USB-C・NFC に対応。[旧 U2F 専用製品](https://www.yubico.com/products/identifying-your-yubikey/)との区別が必要。 |
| YubiKey Bio FIDO Edition | [製品マニュアル](https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-bio-specifics.html)では PIN を設定して指紋を登録する。指紋による UV と PIN に戻る場合を試す。 |
| Nitrokey 3 など | [FIDO2 PIN の公式手順](https://docs.nitrokey.com/en/nitrokeys/nitrokey3/set-pins)がある。機種・ファームウェアごとに `-7` と UV の成立を確認してから対応を表明する。 |

- 常駐鍵の容量は[5 シリーズの FIDO 総説](https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-fido.html)に25件、[ストレージの世代別説明](https://docs.yubico.com/hardware/yubikey/yk-tech-manual/yk5-apps-storage.html)に 5.7.4 で100件とある。実機の版で確認する。すべての WebAuthn 登録の総数ではない。ID 先行なら常駐を要求しなくて済むが、実際の作成形式は機器による。
- 調達前に[メーカーのセキュリティ告知](https://www.yubico.com/support/security-advisories/)と型番・ファームウェアを照合する。例えば [YSA-2024-03](https://www.yubico.com/support/security-advisories/ysa-2024-03/) では 5 系・Security Key の 5.7 未満、Bio の 5.7.2 未満等が対象。まず告知の影響を受けない機器を選ぶ。版番号だけをもって安全と断定しない。
- [Yubico の PIN 案内](https://docs.yubico.com/software/yubikey/tools/authenticator/auth-guide/fido2.html)では連続3回失敗で再接続が必要になり、連続8回失敗でブロックされる。再接続だけでは残り回数は回復しない。[FIDO2 の初期化](https://docs.yubico.com/yesdk/users-manual/application-fido2/fido2-reset.html)は他サービス用も含め既存の資格情報を使えなくするため、再試行方法として案内しない。事前に別のキーを追加し、復旧コードを別の安全な場所に保管する。
