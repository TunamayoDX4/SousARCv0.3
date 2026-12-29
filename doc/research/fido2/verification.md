# 実装前の試験結果と受入条件

[事前調査の結論](README.md) ・ [画面と処理](integration.md) ・ [鍵の検証](rust.md) ・ [製品差](security.md)

このページの「現行版」は調査開始時の `14c4a7e` を指す。新しい画面とサーバーの試験結果は[実装方針と検証記録](implementation.md)、実機の手順は[操作ガイド](preflight.md)を参照。

**確認できた範囲**　現行の「パスキー」で、常駐鍵の機能がない仮想 CTAP2 キーを用いた初回登録、ログイン、再認証、別のキーの追加、権威サーバー再起動後のログインが通った。外付け優先・ES256 だけを提示するブラウザー設定でも同じ操作が通った。

**確認できていない範囲**　実機の接続、PIN や生体認証の操作、選択画面の表示順、同一本体での USB・NFC 切替、サーバーの RSA 拒否、稼働中の DB の鍵の内訳は未確認。調査対象に提案する新しいラジオボタンやサーバー側の制限はまだない。

## 基点と既存試験

2026年12月28日 JST、`14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75` をローカルから一時領域へ複製し、ソースとロックファイルを変えずに実行した。Linux、Rust 1.100.0、Node.js 24.22.1、npm 11.19.1、Playwright 1.65.1、PostgreSQL 18.7。データは試験用に新たに用意した。外部の認証サービスや本番 DB には接続していない。

| 実行内容 | 結果 | 何を確認したか |
| --- | ---: | --- |
| `cargo test --locked -p sousarc-auth --lib -- --include-ignored` | **55 / 55** | [パスキーの登録・認証・追加・復旧](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/tests.rs#L793-L1042)、[UV のない登録の拒否](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/tests.rs#L1821-L1881)、外部 API・OAuth 等を含む。通常時は54件成功と1件除外。専用 PostgreSQL で[除外対象](../../../crates/auth/src/oauth/management_tests.rs#L373-L380)を含めて再実行した。 |
| `node --test web/tests/auth-unit.test.ts` | **21 / 21** | [パスキーの JSON、バイナリ、拡張の変換](../../../web/tests/auth-unit.test.ts#L312-L393)、復旧フロー、ML-DSA の鍵ファイル等。 |
| 下記の既存 E2E 4ファイルから選択した試験 | **14 / 14** | [メール配送の有無と復旧](../../../web/tests/e2e/email-delivery.spec.ts#L118-L190)、[手続きの再開](../../../web/tests/e2e/recovery-resume.spec.ts#L33-L115)、[通常のパスキー登録と再ログイン](../../../web/tests/e2e/ui.spec.ts#L120-L145)、[再認証して別方式を追加](../../../web/tests/e2e/options.spec.ts#L124-L150)。Fjall と PostgreSQL 各7件。 |

再実行時には **破棄できる試験用 PostgreSQL** を使う。Rust は `SOUSARC_TEST_POSTGRES_URL`、E2E は `SOUSARC_TEST_DATABASE_URL` を参照する。接続先と認証情報を各環境で設定し、[E2E 用スキーマの作成と開発証明書](../../../web/tests/e2e/harness.ts#L249-L284)が可能なことを確認する。以下は依存がキャッシュされた環境での手順。

```sh
npm --prefix web ci --offline --no-audit --no-fund
cargo test --locked -p sousarc-auth --lib -- --include-ignored
node --test web/tests/auth-unit.test.ts
cargo xtask dev-build
npm --prefix web run test:e2e -- email-delivery.spec.ts recovery-resume.spec.ts ui.spec.ts:120 options.spec.ts:124
```

[SoftPasskey 用の試験補助](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/tests.rs#L738-L790)は登録 JSON の `publicKeyAlgorithm` に `-7` を設定し、`authenticatorData` に仮の値を入れる。[既存の E2E 用認証器](../../../web/tests/e2e/auth-helpers.ts#L24-L32)は USB・CTAP2・常駐対応・UV 成功を仮定する。いずれも ES256 限定の証拠にはならない。上の件数に以下の追加観察は含めていない。

## 追加確認 1　現行画面に外付けキーを接続

[既存の試験用サーバー](../../../web/tests/e2e/harness.ts#L188-L203)を配送なしで起動し、[既存の試験設定](../../../web/playwright.config.ts#L10-L17)と同様に開発証明書で Chromium 159.0.8154.6 をヘッドレス実行した。以下は一時実行した試験の再現条件で、リポジトリへの試験コード追加はない。

1. 新しいブラウザーコンテキストで [Chrome DevTools Protocol の WebAuthn](https://chromedevtools.github.io/devtools-protocol/tot/WebAuthn/#method-addVirtualAuthenticator) で `WebAuthn.enable` を有効化する。`WebAuthn.addVirtualAuthenticator` に `protocol: "ctap2"`、`transport: "usb"`、`hasResidentKey: false`、`hasUserVerification: true`、`isUserVerified: true`、`automaticPresenceSimulation: true` を指定して A を用意する。
2. 新規登録から「パスキー」を選び、復旧コードを保存し、利用者 ID を `GET /api/v1/auth/me` で照合する。ログアウトして同じ ID でログインし、設定の「認証方法の追加」から A で再認証する。
3. 再認証後に A を仮想環境から外し、別の仮想キー B を同条件で作成する。B を新しい認証器として追加する。ログアウトし、[権威サーバーを再起動](../../../web/tests/e2e/harness.ts#L422-L430)して B だけで同一利用者にログインできることを `me` で確認する。
4. 各試行の開始応答、完了要求にある公開情報とフラグ、完了 HTTP ステータスを比較する。キーの秘密、Cookie、復旧コードや完全な資格情報 ID は記録しない。

| 操作 | start → finish | 送られた鍵 ID 数 | 観測結果 |
| --- | --- | ---: | --- |
| A で登録 | 200 → 201 | 除外 0 | 提示 `[-7, -257]`、応答 `-7`、`credProps.rk=false` |
| A でログイン | 200 → 200 | 許可 1 | `userHandle` は値なし。アカウントの鍵 ID で成立 |
| A で再認証 | 200 → 200 | 許可 1 | 追加画面に遷移 |
| B を追加 | 200 → 200 | 除外 1 | 提示 `[-7, -257]`、応答 `-7`、`credProps.rk=false` |
| 再起動後 B でログイン | 200 → 200 | 許可 2 | `me` で登録時と同じ利用者 ID |

両 DB で成功した。さらに Fjall では B を仮想 `nfc` にしても成功した。いずれも `method=webauthn`、UV は `required`、UP・UV はともに 1、BE・BS はともに 0。登録要求は `residentKey=discouraged`、`requireResidentKey=false`、`attestation=none` で attachment と hints の指定なし。登録応答の attachment は `cross-platform` だった。

登録応答の `transports` には `usb` または `nfc` があったが、続く `allowCredentials` では省略された。[core 0.5.5 の保存条件](https://docs.rs/webauthn-rs-core/0.5.5/src/webauthn_rs_core/internals.rs.html#190-202)では Packed・TPM 以外で保持しない。接続方式が欠ける鍵も認証候補に残す。

## 追加確認 2　提案するブラウザー設定での試行

隔離した Playwright の [JSON 応答を差し替える機能](https://playwright.dev/docs/api/class-route#route-fulfill)で、上記の試験用サーバーが返した `credentials/start`、`login/start`、`reauth/start` のブラウザー向けオプションだけを変更した。利用者、challenge、鍵 ID、拡張と完了要求はそのまま使用した。

- 3種類とも `publicKey.hints` を `["security-key"]` とした。登録と追加はさらに `authenticatorSelection.authenticatorAttachment` を `"cross-platform"`、`pubKeyCredParams` を `[{"type":"public-key","alg":-7}]` とした。
- A を USB、B を新規の NFC として上記5操作を繰り返し、**両 DB とも同じステータス、同じ許可・除外件数で成功**。両キーとも作成応答は `-7`、`cross-platform`、`rk=false` であった。
- これはブラウザーに渡す値の互換性を確かめたもの。権威側の検証状態は元のままであり、[実装時に必要な RSA 拒否](rust.md#rsa-を許可しないための処理順)は検証していない。実際のキー選択ダイアログや PIN は仮想試験で再現されない。

## 追加確認 3　Web API が利用できるか

同じ Linux の HTTPS 試験環境で、ダミーの作成・認証オプションを使い API の有無と JSON 変換だけを確認した。下表での Firefox・WebKit の機器操作は行っていない。

| Playwright 同梱エンジン | 観測結果 |
| --- | --- |
| Chromium 159.0.8154.6、Firefox 159.0 | `navigator.credentials.create/get`、登録・認証用 JSON パーサー、`toJSON`、`getAuthenticatorData`、`getPublicKeyAlgorithm`、`getTransports` が存在。変換後に `security-key`、登録の `cross-platform`、UV `required` が残った。 |
| WebKit 27.2 | `PublicKeyCredential` は存在したが `navigator.credentials` と上記 JSON API がなかった。クラスの有無だけで利用可能と判定しない。実際の Safari の対応可否には一般化できない。 |

## 固定版での型確認

一時領域で、アプリケーションに組み込まずに型だけを検査した。

- **TypeScript**　変更のない `web` で `tsc --noEmit` と `tsc -p tsconfig.test.json` が成功。別途、[既存の変換関数](../../../web/src/auth/passkey.ts#L36-L61)を読み込み、同じ DOM・strict 条件で小さな型検査を行った。TypeScript 7.0.2 同梱の `lib.dom.d.ts` 2015–2041、2061–2078行では、登録・認証とも JSON 型は `hints` を受け取れるが、変換結果への直接代入は2件の `TS2339` となった。両結果を `{ hints?: string[] }` との交差型で受ける案は `signal` を含めて成功した。
- **Rust**　基点の試験ビルドで生成された `webauthn-rs` 0.5.5 を使い、`rustc --emit=metadata` で [許可条件に使う公開 API](rust.md#共通の許可条件提案)を確認した。`Passkey` からアルゴリズム、鍵型と曲線、登録オプションから候補の `type_` と `alg` を参照できる。これだけで拒否動作を確認したことにはならない。

## 実装後に追加する受入試験

下表は**未実施**。初回登録・予備鍵追加・復旧置換を「登録3経路」、ログインと再認証を「認証2経路」とする。サーバーの試験では別の入力と結果を区別できるように、入力ごとに正しいテスト用の資格情報と検証状態を用意する。

| 観点 | 合格条件 |
| --- | --- |
| 登録3経路 | どちらの WebAuthn 選択肢でも提示は `-7` だけ。認証器から得た公開鍵が ES256 / EC2 / P-256 なら成功する。RSA 系、別曲線、未知・不一致・欠落は拒否する。表示用の `publicKeyAlgorithm` だけでは許可しない。失敗で新しいアカウント・鍵・セッション・索引・復旧コードを確定しない。 |
| 認証2経路 | 混在アカウントでは適合鍵だけを候補と検証状態に含める。対象ゼロなら空リストで開始しない。切替前の状態で開始された禁止鍵による応答も拒否する。登録の除外対象には禁止鍵の ID も残す。 |
| 本人・署名・状態 | 別人の ID、`id` と `rawId` の不一致、`userHandle` の不一致、別の Origin・RP ID、許可しない埋め込み、目的違い、期限切れ、使用済み challenge、UP または UV の欠落、不正な署名を拒否する。ID 先行の適切な `userHandle` 省略は許す。 |
| 永続化・同時処理 | 重複 ID・公開鍵、旧鍵の再登録、復旧で変化した世代、競合再試行中の許可条件を検査する。カウンターは 0 → 0、増加、同値非ゼロ、減少を区別する。BE/BS の不正な組と [0.5.5 の変化の扱い](security.md#バックアップと署名カウンター)を確認する。 |
| 復旧・既存利用者 | 追加では両鍵を併用できる。置換では全旧鍵・旧世代セッションと外部連携を拒否し、新鍵と新しい復旧コードで成立する。メール配送の変更、未使用コードの残数、置換中断からの再開を試す。ML-DSA からの追加、通常パスキー、既存の編集画面の登録も維持する。 |
| React とブラウザー | 操作ごとに選択を分け、外付け以外で指定が残らない。ネイティブ JSON と手動変換を比較する。hints 無視、接続情報なし、必須 API 欠落、取消し、再試行、タイムアウト、遅い応答、他タブ、`finish` 応答消失で二重確定・不要な再送が発生しない。 |
| 案内と記録 | PIN・指紋は OS の操作に限定。非対応や取消しを断定し過ぎず、画面読み上げ、キーボード、狭い画面で操作できる。機種証明や自動的な方式変更を行わない。 |

### 実機試験

1. **優先する機器**　YubiKey 5C NFC と Security Key C NFC を別個体で用意し、型番とファームウェアを記録する。Bio、他社 FIDO2、UV のない旧 U2F 専用機、内蔵・同期パスキーも比較する。製品名だけで対応を決めない。
2. **環境**　Windows 11 の Edge・Chrome、macOS の Safari、Linux の Firefox・Chromium で USB。Android の Chrome と iPhone の Safari で対応する USB-C・NFC。機器と端子の組み合わせは [Yubico の iOS/iPadOS 互換表](https://developers.yubico.com/WebAuthn/Supporting_FIDO2_Security_Keys_on_iOS_or_iPadOS/Security_Key_Compatibility.html)等と照合する。
3. **往復**　初回登録 → ログアウト → 同一 ID で再ログイン → 再認証 → 別個体を追加 → 各キーでログイン → 正規復旧で置換 → 全旧鍵拒否。さらに同じキーで USB 登録 → NFC ログインと逆方向を行う。仮想キーを2本使う試験ではこの往復を代替できない。
4. **操作差**　PIN 未設定・設定済み、指紋・PIN、取消し、すでにロック済み、常駐枠の満杯、別端末の候補、登録済みキーを試す。実用中の機器をロックしたり初期化したりしない。UV 不可・非対応のときに本人確認を下げず、別の対応手段と復旧案内を提示する。

記録項目は、試験対象の版、OS・ブラウザー版、型番・ファームウェア、接続方法、手順、期待結果、実測、再試行可否とする。公開可能な集計に必要なアルゴリズム名・フラグだけを残し、個体番号、ユーザー識別子、秘密値は残さない。

## 調査の分担と根拠

Orca Run `run_2d3a5da1617d`。5担当とも上記と同じ基点で、子 Worktree のソースは読み取り専用として独立に調査した。下表の末尾は子 Worktree 名 `fido2-research-` と対応する `TunamayoDX4/` 配下のブランチ名に続く文字列。起動時は Codex の既定設定を継承し、モデル名・推論強度の指定値と実効値はどちらも起動結果では `null` だった。

| 調査責務 | 末尾 | Task | Dispatch | 反映先 |
| --- | --- | --- | --- | --- |
| 現行ブランチの処理と組み込み箇所 | `local` | `task_598719042a97` | `ctx_152fc06cc0cf` | [現行処理・移行](integration.md) |
| 他ブランチの影響と統合 | `branches` | `task_da57ec83adb7` | `ctx_e301cf6585a8` | [ブランチ比較](branches.md) |
| Rust の RP・WASM・ネイティブ | `rust` | `task_cfd11a0d7f7d` | `ctx_2a62c27a683a` | [固定版の選定](rust.md) |
| React・TypeScript | `web` | `task_3b7fa09eb0cb` | `ctx_11d18f6f79d6` | [画面とブラウザー](integration.md#画面とブラウザー処理) |
| WebAuthn・CTAP・製品仕様 | `spec` | `task_df931b3a4d02` | `ctx_93817d79f272` | [認証条件と製品差](security.md) |

親側で各報告を原本と照合し、ブランチの確認を全77参照に拡大して上記試験を実施した。ライブラリは Context7 の検索結果を手掛かりとし、版に依存する判断はロックファイルと配布版ソース、標準と製品差は各ページの一次資料を優先した。

[コードグラフ](../../../graphify-out/graph.json)では Graphify 0.9.61 の `query` と `explain` で既存シンボルを確認した。`passkeys()` が[認証候補](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L242-L256)と[登録時の除外](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L289-L300)に共用される関係、[`createPasskey` と `getPasskey` から `runPasskey` への呼び出し](../../../web/src/auth/passkey.ts#L113-L125)は `EXTRACTED`。`credentials_finish` と `ensure_flow_live` の関係は `INFERRED` であり、[ソースの呼び出し](https://github.com/TunamayoDX4/SousARCv0.3/blob/14c4a7e83fbdaa2e508da6bbb94d8e3fc7728f75/crates/auth/src/challenges.rs#L637-L650)で確認した。機種固有の YubiKey ノードは見当たらず、グラフの欠落から機能の有無を判断していない。記録された `c4c5aa94` から基点までの差分は文書・調査 CSV・共有グラフで、対象の認証ソースに差分はない。
