# SousARC v0.3 の OAuth（CIMD）修正方針

**実装後の記録**　[実装と検証結果](implementation.md) に実際の画面と接続経路をまとめた。[master への統合前の再確認](implementation.md#acceptance) には、認可サーバーが応答しないときの案内と試験範囲も記載した。設定と問い合わせ対応には [接続手順](../../implement/external-api.md#oauthクライアントを接続する) と [ログの確認手順](../../implement/logging.md#oauth-inquiry) を使用する。

2027年1月1日、基点 `8fe42ba1` の実装と公開先 `https://www.tmdx4-lab.jp/sousarcv3` を調査した。ここにある画面と修正案は実装前のもの。本体と配備設定は変更していない。

**ログイン後の `invalid_client` を、ChatGPT の公開情報と SousARC の認可処理で再現した。** [現行の検査](../../../crates/auth/src/oauth/cimd.rs#L66-L79)は、認証方式の一覧に `none` があっても、単数形が `private_key_jwt` だと拒否する。両者が対応する `none` を選ぶよう一時コピーで判定を変えると、同意、コード交換、更新、失効まで通った。[ローカルで両サーバーを起動した試験](verification.md#servers)でも、同じ変更でログイン後の400から同意画面に進んだ。実際に失敗した要求のログは未照合のため、当該接続で同じ検査が失敗したかは未確定。[再現手順と結果](verification.md#reproduction)

| 調査した点 | 推奨する修正 | 詳細 |
| --- | --- | --- |
| ログイン案内と同意が装飾されない | 認可用の共通 HTML に固定 CSS を同梱し、CSP でそのハッシュだけを許可する。許可・拒否・エラーにも同じ枠を使う。 | [画面と CSP](screens.md) ・ [8画面の見本](mock.html) |
| ログイン後に `invalid_client` になる | CIMD の配列とサーバーの共通方式を選ぶ。[空文字などの不正値](verification.md#malformed)と単数形との矛盾を拒否する。配列がないときは旧形式も扱い、PKCE S256 と戻り先の照合を保つ。 | [判定表と根拠](cimd.md) |
| エラー JSON から次の操作や原因が分からない | 認可 GET・POST の直接エラーに日本語 HTML を用意する。利用者には次の操作、開発者には固定の理由と問い合わせ ID を示す。機械向けの応答は維持する。 | [応答の選択・案内文・ログ](errors.md) |

## 画面見本

[単独 HTML](mock.html) を保存し、ブラウザーで開く。下部でログイン案内、同意、許可後、拒否後、情報不足、認証方式、同意の失効、通信障害を切り替えられる。エラーでは「問い合わせ情報を表示」を開く。入力例と ID は架空の値で、ログイン、新しいタブ、送信、連携先への復帰はページ内の遷移で模擬する。外部通信は発生しない。

| [ログイン案内](mock.html#login) | [認証方式を確認できない場合](mock.html#incompatible) |
| --- | --- |
| <img src="login.png" alt="ログインと既存アカウントでの続行を選ぶライト表示" width="410"> | <img src="invalid-client.png" alt="原因と次の操作に続き、開発者向け確認点と問い合わせ ID を開いたダーク表示" width="250"> |

## 失敗した段階を見分ける

1. **接続の開始**　`/oauth/authorize` を直接開くと、必要な情報がないため `invalid_request` になる。接続は連携元の設定から始める。公開情報の取得自体が Cloudflare の 403 で止まる場合は、[配信側の記録](verification.md#public)を確認する。
2. **ログイン案内**　外部サイトからの初回遷移ではログイン済みでも Cookie が届かないことがある。ここでは [CIMD 本文の取得前](../../../crates/auth/src/oauth/consent.rs#L127-L155)。ログインするか、同じタブの続行リンクで再開する。
3. **連携先の確認**　セッション確認後に CIMD を読み、識別子・方式・戻り先・申告された権限の上限を照合する。[ChatGPT の公開 CIMD](https://chatgpt.com/oauth/client.json) は単数形に希望値、配列に利用可能な2方式を記載する。[OpenAI の説明](https://developers.openai.com/plugins/build/auth#client-registration)と [CIMD 草案03 §5](https://www.ietf.org/archive/id/draft-ietf-oauth-client-id-metadata-document-03.html#section-5) に従うと、SousARC との共通方式は `none`。署名付き JWT の実装を追加する必要はない。
4. **許可の確認と復帰**　[有効な同意に対する拒否](../../../crates/auth/src/oauth/consent.rs#L301-L355)は正常な選択。確認済みの戻り先へ `error=access_denied` と `iss`、指定時の `state` を返す。期限切れなどで同意を確認できない 403 はその場で案内する。処理結果が不明のときは再送を促さない。
5. **コード交換以降**　認可画面を離れた後の [交換・更新](../../../crates/auth/src/oauth/tokens.rs#L170-L185)は JSON の契約を保つ。`none` を選んだ場合もクライアント認証情報の付加は拒否する。画面の許可だけで接続完了とは判定しない。

### 現行版で再発したとき

- 発生時刻、処理段階、HTTP 状態、エラー名と、その応答の `X-Request-ID` があれば記録する。ログイン案内とエラーは別の要求で、ID も異なる。認可 URL 全文、アドレスバーを含む画像、Cookie、認可コード、トークンは共有しない。
- 管理者は [問い合わせ ID による検索](../../implement/logging.md#L254)で Content と Authority を照合する。ログイン後の GET は `oauth.authorize`、同意 POST は `oauth.consent`、CIMD の取得は `external.discovery`。現行は [複数の検査失敗をまとめて記録する](../../../crates/auth/src/oauth/cimd.rs#L362-L375)ため、`verify` と `INVALID_RESPONSE` だけでは認証方式の不一致を断定できない。
- 修正後は、例えば今回の方式の不一致を `client_auth_method` と表示する。管理者の記録では「単数形と一覧の矛盾」「共通方式なし」などを区別する。エラー入力の原文は残さない。検証済みの戻り先がない場合は、アプリへの転送や再試行用の外部リンクを生成しない。

## 実装の分担と受入順

今回の調査は `orca-parallel-work` で同じ基点から方式判定、エラーと診断、画面と CSP の3担当に分けた。実装時は以下の順に統合する。

[Content](../../../crates/content/Cargo.toml#L10-L43) は [認証処理を持つ Auth](../../../crates/auth/Cargo.toml#L6-L30) に直接依存していない。この境界を維持するため、両方が使う `Accept` の解釈、公開用の定型文、HTML の枠と固定 CSS は小さな共通ライブラリにまとめる案を推奨する。利用者のセッション、CIMD の生データ、監査の内部理由は渡さない。共通の型と依存関係は統合担当が管理する。

| 順 | 担当と編集範囲 | 受入条件 |
| --- | --- | --- |
| 1 | **CIMD** が [方式の選択](../../../crates/auth/src/oauth/cimd.rs#L66)と単体試験を担当。認可・交換・更新で既に共有する検査を改め、検査失敗の種類を診断担当へ渡す。 | ChatGPT 型の併記と逆順が通る。共通方式なし、矛盾、秘密情報の付加、未登録の戻り先は拒否される。クライアント固有の例外を設けない。 |
| 2 | **エラーと診断** が [HTTP 応答](../../../crates/auth/src/oauth.rs#L228)と [監査判定](../../../crates/auth/src/observation.rs#L429)を担当。画面へ渡す公開理由、定型文、問い合わせ ID の条件を決める。 | 同じ失敗の HTML と JSON で HTTP 状態・監査結果が一致する。失敗箇所から理由を引き継ぎ、利用者入力と内部情報を表示しない。 |
| 3 | **画面** が [認可 GET・POST](../../../crates/auth/src/oauth/consent.rs#L86) の HTML と固定 CSS を担当。結果画面とエラーも同じ部品を使う。 | 2本のログイン導線、対象確認、空欄での拒否、許可後・拒否後の復帰が動く。POST の `Origin` と戻り先への参照元の抑止を保つ。 |
| 4 | **統合** が [Content の中継](../../../crates/content/src/main.rs#L457)、共有ファイルの変更、両サーバーを通す試験を担当。 | `Vary: Accept` と CSP が届く。Content 自身の失敗も案内する。直下・サブパスで MCP と REST を確認し、最後に試験用アカウントで ChatGPT から接続を確認する。 |

[既存66件の結果と追加検証](verification.md)には、試験版で確認できた範囲を記載した。[検証済みの戻り先へ権限エラーを通知する条件](errors.md#戻り先を使える条件)と[トークン要求の HTTP 認証エラー](errors.md#未確認事項)は、既存クライアントへの影響を個別に検討する。
