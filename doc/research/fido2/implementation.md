# 物理セキュリティキーの実装方針と検証記録

**検証用の WebAuthn 処理を用意し、同じ処理を SousARC v0.3 の既存の認証経路で使う。** 実機での確認を、外付けキー単体の登録・署名と、本体のアカウント作成・ログインに分ける。検証用サービスの利用者、公開鍵、セッションは本体に移さない。

[実機の操作と報告方法](preflight.md) ・ [実装前の調査](README.md) ・ [暗号方式の判断](security.md)

<a id="merge-check"></a>
## master への統合前確認（2026年12月29日）

利用者が `https://localhost:8443/` での操作に問題がないことを確認した。確認時の配備は `ab50bbd`。[Orca の3担当によるレビュー](../../implement/orca.md#fido2-review)後、`d27daa4` で次の点を修正し、稼働中の環境とは別の試験用配備で確認した。

- [中止ボタン](../../../web/src/auth/AuthenticatorForms.tsx#L57-L81)を、認証の完了要求を送信する前に画面から外す。送信時の表示を調べる[ブラウザー試験](../../../web/tests/e2e/security-key.spec.ts#L110-L145)は修正前に失敗し、修正後に単独で3回連続成功した。追加と復旧では、登録済みの鍵 ID が除外対象に含まれていることも確認した。
- 事前検証で認証候補が配列でない場合は[端末への要求前に停止](../../../web/fido2/lab.ts#L146-L158)する。異常な値を診断 JSON に残さず、[ログの検査](../../../web/fido2/test.browser.ts#L64-L73)が失敗しても原文を表示しない。
- [検証用サーバーの終了を監視](../../../web/tests/e2e/security-key-preview.ts#L42-L46)する。配信サーバーだけを停止した場合は異常終了、Ctrl+C では正常終了となり、どちらも両サーバーと一時 DB・証明書・配備物が残らないことを確認した。
- Rust 全体の初回に [配備試験](../../../crates/xtask/src/compile/tests.rs#L86-L104)で `Text file busy` が再発した。実行ファイルの起動前にこのエラーが出たときだけ、合計126ミリ秒を上限に待って再試行する。起動後の失敗や出力の不一致はそのまま検出する。修正後、xtask の172件が6回連続で成功した。

| 対象 | 確認結果 |
| --- | --- |
| Rust | 全機能のワークスペース試験1,019件成功。既定の除外16件も個別に実行し、使い捨て PostgreSQL、ローカル S3 互換環境、実辞書2種と通知の補助プロセスを含めて成功。別途、事前検証サーバーの example 3件、書式検査、全ターゲットの Clippy も成功。 |
| Web・WASM | 単体827件、事前検証の仮想 CTAP2 5件、実辞書での検索 Worker 1件、型検査、本番ビルド、SSDF の WASM 往復に成功。静的モックの単体43件、ブラウザー58件、lint、ビルドも成功。 |
| ブラウザー | 56ファイルの864枠を試験名と DB ごとに照合。通常の854枠と、架空のクライアント情報だけを一時公開した [CIMD 試験](../../implement/verify-external-api.md#L93-L104)10件を分けて実行した。初回は862件成功、1件失敗、1件除外。下記の再試験・追加試験を含め、Fjall と PostgreSQL で各432枠の成功を確認した。[外付けキーの8件](../../../web/tests/e2e/security-key.spec.ts)はすべて初回成功。 |
| 配備 | 両サーバーと Web の署名・版を照合した。[Linux のコンテナ試験](../../../scripts/test-system-deployment.sh)で権限、署名付き更新、既定パスでの起動と相互 TLS を確認した。 |

**ブラウザー試験の再確認**　6並列での初回に Fjall の[閲覧画面の試験](../../../web/tests/e2e/reader-actions.spec.ts#L60-L62)で、メニュー操作に入る前の「Book A」の表示待ちが5秒で時間切れになった。`--last-failed` で再実行すると574ミリ秒で成功した。対象の試験は単独5回、並列12回、キャッシュのない環境で別の画面試験と同時に3回成功した。同じファイルの両 DB 計30件も既定の1ワーカーで成功した。初回の原因は特定できず、待ち時間や合格条件は変更していない。

既定で [Chromium と Fjall に限定される文書リンク試験](../../../web/tests/e2e/document-links.spec.ts#L192-L196)は PostgreSQL 側の集計から除外される。別の作業ツリーでこの試験を一時複製し、対象プロジェクトと起動する DB だけを PostgreSQL に変更して、ML-DSA-87 鍵ファイルでの再ログインから文書・見出しリンクの操作まで成功した。実辞書を有効にした MCP の検索も両 DB で別に確認した。

## 二つの検証の違い

| 段階 | 認証を受ける側 | 自動で確認する範囲 | 利用者が実機で確認する範囲 |
| --- | --- | --- | --- |
| 1. 事前検証 | ローカル専用の Rust サーバー。1タブ1鍵、メモリのみ | ES256 限定、UV、署名、ログ、取消し、期限とタブの分離 | YubiKey を選択し、PIN や指紋とタッチを経て登録とログインが完了すること |
| 2. 統合検証 | SousARC の権威・配信サーバーと試験用 DB | 既存の登録、ログイン、再認証、追加、復旧、セッション確定、永続化 | 本体で試験用アカウントを作成し、ログアウト後に同じ外付けキーで戻れること |

**YubiKey 5C NFC で事前検証と本体の基本統合検証に合格した。** 2026年12月28日 JST、事前検証版 `6778639` で登録 2 回とログイン 4 回がすべて成功した。同じ認証処理を組み込んだ SousARC v0.3 版 `16e9aaf` では、Chrome で登録したキーを使って Chrome と Firefox の両方から同じアカウントにログインできた。[実機の確認記録](#実機の確認記録)

## コードの分担

- **Rust サーバー**　[認証鍵の許可条件と登録](../../../crates/webauthn/src/rp.rs#L47-L99)では提示と検証後の鍵を照合する。許可するのは ES256（COSE -7）かつ EC2 / P-256。RSA は旧鍵を含め認証に使わせない。[認証と更新](../../../crates/webauthn/src/rp.rs#L100-L161)でも現在の許可鍵と利用者を照合する。処理中の状態やクライアントの自己申告を信用して省略しない。
- **Rust / WASM**　[診断モジュール](../../../crates/webauthn/src/observation.rs#L1-L36)は認証器データの先頭37バイトからフラグ、RP ID ハッシュの一致、カウンターの非ゼロ判定を取得する。これは事前検証画面で観察するための値。署名、Origin、challenge の検証とログインの可否はサーバーが担う。本体の認証に診断 WASM の読み込みを必須としない。
- **TypeScript**　[外付けキーの操作](../../../web/src/auth/securityKey.ts#L27-L84)は従来の [JSON 変換](../../../web/src/auth/passkey.ts#L36-L107)を共用する。作成時は `cross-platform`、作成と認証では `security-key` のヒントと UV 必須を指定する。機種や USB 接続の証明として扱わない。操作の取消しは WebAuthn の `signal` まで伝える。
- **事前検証専用**　[画面](../../../web/fido2/main.tsx#L51-L119)、[ログ収集](../../../web/fido2/lab.ts#L117-L175)、[使い捨ての RP](../../../crates/webauthn/examples/preflight.rs#L134-L242)を分離した。`/lab/*` はローカル専用の Rust example だけが提供する。検証用サーバーは本体の配備物に含めない。ログは固定の分類と許可項目のみで構成し、ブラウザーから受け取った例外文を転記しない。

## 統合時の判断

本体では「パスキー」「セキュリティキー（USB・NFC など）」「鍵ファイルと PIN（ML-DSA-87）」を選べる。最初の二つは共通の `method: "webauthn"` を使う。再認証の手段と追加する手段は別々に選ぶ。追加と復旧の除外リストには利用不可の鍵も含め、利用者が所有する WebAuthn 鍵を重複登録させない。

| 処理 | 統合先と確認点 |
| --- | --- |
| 画面での選択・取消し | [共通フォーム](../../../web/src/auth/AuthenticatorForms.tsx#L48-L118)で選択した場合だけ外付けキーの操作を開始する。中止時は未送信の完了要求を送らず、画面を閉じたときも待機を取り消す。完了要求を送る前に中止ボタンを隠す。 |
| 既存 API への接続 | [応答の作成](../../../web/src/auth/Account.tsx#L52-L79)と[ログイン・再認証・登録](../../../web/src/auth/Account.tsx#L416-L463)を使用。新しい `method` や装置名、キーの PIN を送らない。[認証契約](../../implement/auth.md) |
| 登録・追加・置換 | [登録要求の生成](../../../crates/auth/src/challenges.rs#L273-L303)と[検証済みの鍵の受理](../../../crates/auth/src/challenges.rs#L718-L756)で共通処理を使い、既存の索引と一括で確定する。[拒否時の試験](../../../crates/auth/src/tests.rs#L870-L915)では索引もセッションも残らず、同じ要求を再利用できず、新しい要求で再試行できる。 |
| ログイン・再認証 | [認証要求の生成](../../../crates/auth/src/challenges.rs#L233-L255)、[応答の検証](../../../crates/auth/src/challenges.rs#L469-L491)、[保存直前の再照合](../../../crates/auth/src/challenges.rs#L129-L152)で古い検証状態や対象外の保存鍵を許可しない。[本人確認のない署名応答の試験](../../../crates/auth/src/tests.rs#L804-L867)ではログインと再認証の両方で拒否し、同じ要求の再送を受け付けない。 |

既存の鍵 ID・公開鍵索引、認証器の保存型、世代の扱いは維持した。登録完了は既存のセッション・復旧コード確定処理に渡す。追加は既存鍵との併存、復旧は旧鍵全部の失効となる。復旧の置換が確定するまでは旧鍵も重複登録の除外リストに残り、確定後のログイン候補は新しい鍵だけになる。

**稼働環境への適用条件**　試験環境での成功を理由に既存の配備や DB を更新しない。現行の WebAuthn 設定で許容されていた RSA など、対象外となる鍵の保有数は不明。切替前に適合鍵や正規の復旧手段を確保できるかを確認する。[移行と紛失時の対応](integration.md#移行と紛失時の対応)

## 事前検証の自動試験

リポジトリのルートで次を実行すると、実機を使わずに検証できる。Web 依存のインストールと Playwright の Chromium が必要。自動試験はランダムな空きポートで別のサーバーを起動し、終了時に停止する。

```sh
cargo test --locked -p sousarc-webauthn --all-targets
cargo clippy --locked -p sousarc-webauthn --all-targets -- -D warnings
npm --prefix web run fido2:test
```

| 実行したもの | 結果 |
| --- | --- |
| [Rust の署名・鍵条件](../../../crates/webauthn/tests/policy.rs)、ヘッダー単体、[サーバーの状態管理](../../../crates/webauthn/examples/preflight/tests.rs) | 9件成功。登録・認証の正常系、別曲線・禁止アルゴリズムを持つ保存鍵、古い検証状態、署名不成立、カウンター重複、別タブ・別 Origin、期限切れなど。Clippy 成功。 |
| [検証画面のブラウザー試験](../../../web/fido2/test.browser.ts) | 4件成功。仮想 CTAP2 の USB・NFC、登録後の再ログイン、取消し後の再試行、検証拒否とエラーログの扱いを確認した。 |
| 既存 Web の回帰確認 | `npm --prefix web run typecheck:test` 成功、`npm --prefix web test` 823件成功。 |
| コードグラフ | 新しい Rust・TypeScript の対象を収録。既存ファイルの脱落、重複ノード ID、参照先のない辺は0件。[ワークスペースだけを定義するルート Cargo.toml の既知の警告](../../implement/verification.md#L20)は継続。 |

これらの試験用キーは OS の PIN 画面を再現しない。同じ実機で USB 登録後に NFC ログインできることも、別の仮想キーを使う試験からは判断できない。

## 統合候補の自動試験

| 対象 | 2026年12月28日 JST の結果 |
| --- | --- |
| Rust 全体 | `cargo fmt --all -- --check` 成功。ワークスペースの全機能で 1,018 件成功、既定の除外 16 件。別途、試験用 PostgreSQL を用意し、認証と共通検証器は除外を含めて 65 件すべて成功。両クレートの Clippy も成功。 |
| Web | テストを含む型検査に成功。既存 823 件と[選択・中止・方式制限の単体試験](../../../web/tests/security-key.test.ts) 4 件、計 827 件成功。単体の検証画面の 4 件も再実行して成功。 |
| [セキュリティキーのブラウザー試験](../../../web/tests/e2e/security-key.spec.ts) | Fjall と PostgreSQL で各 4 件成功。中止後の再試行、USB の仮想キーでの新規登録、再ログイン、再認証、NFC の仮想予備キーの追加、権威サーバー再起動後のログイン、パスキーと ML-DSA の各方式からの追加、復旧後の鍵・コードの置換を確認。 |
| 既存の画面との組み合わせ | 上記 8 件と既存の認証・メール配送・復旧・画面幅の試験 20 件を合わせて 28 件成功。使用したのは Chromium の仮想 CTAP2 認証器。 |
| [実機用の起動コマンド](../../../web/tests/e2e/security-key-preview.ts) | 空きポートと一時 DB で起動。公開 CA とその SHA-256 を照合し、証明書の検証付きでトップページが 200、未ログインの `me` が 401 となることを確認。ブラウザーの JSON 変換補助 API を使わない場合も仮想キーで登録・再ログインできた。画面幅 390px と 1024px で確認した。 |
| 停止と後片付け | 初回の終了確認で一時配備の署名鍵ディレクトリが残ったため、作成した一時配備内の 3 ディレクトリだけを終了時に所有者が削除できるよう修正した。再試験で Ctrl+C 後の HTTPS 停止、一時 DB・証明書・一時配備の削除を確認。 |
| コードグラフ | 13,941 ノード、38,665 辺。2つの作業ツリーで生成したグラフの JSON が一致した。今回追加した対象コードの未収録、既存ファイルの脱落、重複 ID、参照先のない辺は 0 件。ルート Cargo.toml の既知の警告は継続。 |

### 再実行

[試験環境の準備](../../implement/run.md#試験)に従う。PostgreSQL は使い捨ての試験環境を用い、Rust の除外試験用に `SOUSARC_TEST_POSTGRES_URL`、ブラウザー試験用に `SOUSARC_TEST_DATABASE_URL` を設定する。認証情報や URL を結果に記載しない。

**Rust の除外試験には実行ごとに空の DB または試験専用の空のスキーマを用意する。** [既存の OAuth 試験](../../../crates/auth/src/oauth/management_tests.rs#L372-L380)は[固定の試験利用者を新規作成する](../../../crates/auth/src/oauth/tests.rs#L62-L89)。同じ試験 DB を再利用した際にこの 1 件が失敗した。前回の利用者が 1 件残っていたことを確認し、空の DB で 65 件すべて成功した。

```sh
cargo test --locked --workspace --all-features --no-fail-fast
cargo test --locked -p sousarc-auth -p sousarc-webauthn --all-targets -- --include-ignored
cargo clippy --locked -p sousarc-auth -p sousarc-webauthn --all-targets -- -D warnings
cargo xtask dev-build
npm --prefix web run typecheck:test
npm --prefix web test
npm --prefix web run test:e2e -- security-key.spec.ts email-delivery.spec.ts recovery-resume.spec.ts ui.spec.ts:120 ui.spec.ts:158 ui.spec.ts:465 options.spec.ts:124 options.spec.ts:155
```

単独で外付けキーの経路を確認する場合は、開発用ビルド後に `npm --prefix web run test:e2e -- security-key.spec.ts --project=fjall` を実行すれば PostgreSQL は不要。実機用の画面は[操作ガイド](preflight.md)の手順で別に起動する。

## 実機の確認記録

### 事前検証　合格

2026年12月28日 JST、利用者が YubiKey 5C NFC でブラウザーごとに登録し、各ブラウザーで続けて 2 回ログインした。提供された診断 JSON 2 件（各 16 イベント）と、専用サーバーの登録成功 2 件・署名検証成功 4 件を照合した。記録中のエラー・取消しは 0 件。原本はリポジトリに含めない。

| ブラウザー | 登録 | ログイン 1 回目 | ログイン 2 回目 | 登録時の接続候補 |
| --- | ---: | ---: | ---: | --- |
| Chrome 159 | 13.930 秒 | 10.868 秒 | 8.116 秒 | `nfc, smart-card, usb` |
| Firefox 162 | 50.458 秒 | 10.333 秒 | 10.234 秒 | `usb` |

時間は各操作の開始から[サーバーの成功応答を受け取るまで](../../../web/fido2/lab.ts#L140-L168)の `elapsedMs`。利用者の操作時間を含む。Firefox の登録ではキーの操作を要求してから WASM の観測までが 50.446 秒、完了要求の送信から成功応答までが 5 ミリ秒だった。この試行だけではブラウザー間の性能差は判断できない。

- 両方の登録で ES256 のみを提示し、`ES256 / P-256` の条件を満たした。いずれも `resident=no`。各ログインで対象の鍵は 1 件で、[署名検証とカウンターの更新](../../../crates/webauthn/examples/preflight.rs#L217-L241)まで成功した。
- [WASM の観測](../../../web/fido2/lab.ts#L117-L138)では全 6 回で UP・UV・RP ID ハッシュ一致が真、BE・BS が偽、`attachment=cross-platform`。本人確認の成功は確認できるが、各回で PIN の手入力を求められたかは記録していない。[WebAuthn の認証器データ](https://www.w3.org/TR/webauthn-3/#sctn-authenticator-data)
- [接続候補](https://www.w3.org/TR/webauthn-3/#enum-transport)はブラウザーにより異なった。機種名の NFC や候補一覧から、今回 USB と NFC のどちらを使ったかは特定できない。事前検証ではブラウザーごとに別々に登録した。

### 統合検証　基本シナリオ合格

2026年12月28日 JST、[実機用の起動コマンド](../../../web/tests/e2e/security-key-preview.ts)で権威・配信サーバーを起動した。試験には新しい Fjall データベース、メール配送無効、RP ID `localhost` の HTTPS 環境を使った。Chrome 159 と Firefox 162 はそれぞれ専用プロファイルを使用し、同じ公開 CA を各試験環境で信頼した。

| 利用者が YubiKey 5C NFC で実施した操作 | 利用者の報告 |
| --- | --- |
| Chrome で試験用アカウントを新規作成し、セキュリティキーを登録 | 成功 |
| ログアウト後、Chrome で同じ利用者 ID とキーを使って再ログイン | 成功 |
| Firefox で新規登録せず、Chrome で作成したアカウントに同じキーでログイン | 成功 |

統合検証の根拠は利用者による実機操作の報告。前節の 2 件の JSON は事前検証の記録であり、統合検証の回数には含めていない。[実機の操作手順](preflight.md#新規登録とログインを確認する)

試験後に事前検証・統合検証のサービスを停止し、一時 DB、証明書、一時配備、両ブラウザーの試験専用プロファイルを削除した。普段のブラウザーや OS の信頼設定、稼働環境の DB は変更していない。

**今回の確認範囲**　同じキーの USB・NFC 間の切替、実物の予備キー追加と復旧による置換、ほかの型番やファームウェアでの動作は未確認。予備キーの追加と復旧は、自動試験で仮想認証器を使って確認済み。稼働中の DB にある既存鍵の内訳は調査していない。

PIN、復旧コード、資格情報の原文、ブラウザーの通信記録は検証記録に含めない。
