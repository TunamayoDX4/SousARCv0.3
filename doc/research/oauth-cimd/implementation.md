# OAuth（CIMD）の実装と検証

2027年1月2日、実装と試験を統合した `5d564ed3` で確認。利用者と管理者向けには [接続手順](../../implement/external-api.md#oauthクライアントを接続する) と [ログの確認手順](../../implement/logging.md#oauth-inquiry) がある。

[修正前の試験](verification.md#reproduction) では、ChatGPT の公開文書に `none` があっても、希望方式が `private_key_jwt` だとログイン後に HTTP 400 になった。修正後は同じ公開文書で HTTP 200 の同意画面へ進み、試験用の文書を MCP から読み取れた。公開中の SousARC は更新していない。当時の要求の原因は、本番ログとの照合が必要。

## 実際の画面

試験環境のアカウント、文書と問い合わせ ID を使用した。各画像を開くと原寸で確認できる。

| [ログイン案内](actual/login.png) | [MCP の同意](actual/consent.png) |
| --- | --- |
| <img src="actual/login.png" alt="新しいタブでのログインとログイン済みアカウントでの続行" width="430"> | <img src="actual/consent.png" alt="アカウント、ChatGPT の公開情報、権限、対象を確認する画面" width="430"> |

[幅 320px のダーク表示](actual/mobile.png) では、連携先、権限、対象の入力欄とボタンが縦に並ぶ。エラー画面では、利用者ができることを先に示し、「問い合わせ情報を表示」から理由コードと問い合わせ ID を確認できる。同じ `invalid_client` でも原因に応じて案内が変わる。

| [共通の認証方式なし。試験用の文書](actual/client-method.png) | [未登録の戻り先。ChatGPT の公開文書](actual/redirect.png) |
| --- | --- |
| <img src="actual/client-method.png" alt="アカウント設定を変えずに問い合わせるよう案内し、client_auth_method を表示" width="265"> | <img src="actual/redirect.png" alt="戻り先が一致しないことを案内し、redirect_mismatch を表示" width="430"> |

## 変更点

- **方式の選択**　[認証方式の検査](../../../crates/auth/src/oauth/cimd.rs#L72) は、対応一覧とサーバーの共通方式 `none` を使う。両欄がある場合は希望方式が一覧に含まれることを確認する。[ChatGPT の公開文書](https://chatgpt.com/oauth/client.json) に固有の例外はない。JWT 署名の検証や鍵の取得は行わない。[OpenAI の説明](https://developers.openai.com/plugins/build/auth#client-registration) ・ [CIMD 草案03 §5](https://www.ietf.org/archive/id/draft-ietf-oauth-client-id-metadata-document-03.html#section-5)
- **登録情報の再確認**　[認可](../../../crates/auth/src/oauth/consent.rs#L151)、[コード交換](../../../crates/auth/src/oauth/tokens.rs#L251)、[更新](../../../crates/auth/src/oauth/tokens.rs#L441) で同じクライアント情報の検査と戻り先の照合を使う。単独の `private_key_jwt`、空の一覧、矛盾、禁止した共有秘密や方式は拒否する。既知のキーの重複は文書不正として拒否し、解析例外の本文は利用しない。
- **画面**　[共通の HTML と固定 CSS](../../../crates/oauth-ui/src/lib.rs#L26) をログイン案内、同意、許可・拒否の結果とエラーで使う。CSP では同梱した CSS のハッシュだけを許可する。UUID 入力中の Enter で許可されず、拒否に UUID は不要。OAuth 画面自体はスクリプトを使わない。別タブの Web アプリでのログインと自動復帰には JavaScript が必要。
- **通知と監査**　[Authority の応答](../../../crates/auth/src/oauth/browser.rs#L76) と [Content 自身のエラー](../../../crates/content/src/main.rs#L215) は認可の GET・POST に限り、[Accept](../../../crates/oauth-ui/src/problem/accept.rs#L6) を評価する。16種類の [公開理由と対処](../../../crates/oauth-ui/src/problem.rs#L94) を使い、ステータスと監査判定を維持する。画面に出す [問い合わせ ID](../../../crates/logging/src/context.rs#L147) は Content 由来のものに限る。保存結果が不明な場合は再送を促さない。

## 検証の範囲

### 公開文書を取得した試験

ローカルで署名済みの開発用 Content と Authority を起動した。Authority が通常の [HTTPS 取得処理](../../../crates/auth/src/oauth/cimd.rs#L401) で ChatGPT の公開文書を読み込んだ。リダイレクト先はブラウザーの試験機能で受け止め、外部へのブラウザー通信を遮断した。認可コードは試験用クライアントがローカルで交換した。実際の ChatGPT への接続や利用者アカウントでのログインは行っていない。

| 配置と保存先 | ブラウザー | 結果 |
| --- | --- | --- |
| `/sousarcv3` と Fjall | Chromium、Firefox、WebKit | 3 組成功 |
| ドメイン直下と PostgreSQL | Chromium、Firefox、WebKit | 3 組成功 |

- Chromium で別タブの登録と自動復帰、元のタブからの続行を確認した。Firefox と WebKit では試験用のログイン済みセッションを使い、JavaScript を無効にした。
- 6 組とも未登録の戻り先を拒否した。正しい戻り先では対象欄が空のままの拒否、入力中の Enter による誤送信防止、明示的な許可、`iss` と `state` の一致、戻り先への参照元の抑止を確認した。
- PKCE S256 で交換し、MCP の `resolve_document`、更新後の新旧トークンの可否、失効後の拒否を確認した。画面の問い合わせ ID と両サーバーの記録が一致し、試験用の状態値、Cookie、認可コード、トークンは記録に含まれなかった。

### 試験データによる再現

- 製品と同じソースの一時コピーで、特定の試験用ホストに限って HTTPS の取得応答を合成し、通常の [応答検査](../../../crates/auth/src/oauth/cimd.rs#L555) 以降を通した。この差し替えはリポジトリや配布物には含めていない。
- 共通方式なし、希望方式との矛盾、型不正、禁止した秘密情報、識別子不一致、取得時の 403、サイズ超過を再現した。7 条件 × HTML と JSON の 14 件で HTTP 400 と `invalid_client`、それぞれの問い合わせ ID と `external.discovery` の診断を照合した。生の文書、秘密情報や入力値を転記しないことも確認した。
- 公開テスト用 URL が必要な [接続の試験](../../../web/tests/e2e/oauth-cimd.spec.ts#L47) をこの一時コピーで実行した。両 DB × 直下と配置パス × REST と MCP × 文書のみと画像付きの 16 件が成功した。更新での権限縮小と利用者による解除を含む。
- 継続的に実行できる Rust 試験には [混在する方式と追加資格情報の拒否](../../../crates/auth/src/oauth/method_tests.rs#L51)、[同意後の登録変更](../../../crates/auth/src/oauth/browser_tests.rs#L405)、[保存後に応答が失われた場合](../../../crates/auth/src/oauth/browser_tests.rs#L445) がある。

### 回帰試験

| 確認対象 | 結果 |
| --- | --- |
| Rust 全機能 | `cargo test --locked --workspace --all-features --no-fail-fast` で 1,394 件成功。既定除外 23 件のうち、専用 DB の 16 件と大容量監査 2 件も別途成功。その他は通知再開試験の子プロセス、辞書 3 件と S3 互換ストレージ 1 件。 |
| 書式・静的検査 | `cargo fmt --all -- --check`、`cargo clippy --locked --workspace --all-features --all-targets --no-deps -- -D warnings`、`cargo xtask check-log-output` が成功。 |
| Web | `npm --prefix web run typecheck:test`、単体試験 839 件が成功。両 DB で [認可画面](../../../web/tests/e2e/oauth-cimd.spec.ts#L58)、検出、前段プロキシ、連携管理、監査などのブラウザー試験 26 件が成功。公開テスト用 URL を必要とする 8 件は上記の一時コピーで別途確認。 |
| 配布物と依存 | 試験用のルートで `cargo xtask verify --with-logs` が成功。Graphify 0.9.61 では以前と同じくルートの `Cargo.toml` を抽出できなかった。全 30 パッケージのマニフェストと変更した Rust・TypeScript は収録され、Cargo のメタデータでも Auth と Content の共通依存を確認した。 |

実運用に反映するときは、Authority、Content と `sousarc-logs` を同じ版に更新する。認可画面の CSS はサーバーに同梱される。公開環境のリバースプロキシ、外向きの通信と ChatGPT 本体による接続完了は、配備後の確認対象となる。
