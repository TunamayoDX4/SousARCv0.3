# OAuth のログイン案内・同意・結果画面

調査基点は `8fe42ba1cb84d65324e5c656eded58ddd82db2f3`。公開オリジンを `O`、配置パスを `P`（直下なら空、サブパスなら `/apps/arc` など）とする。発行者は `O + P`。 [公開 URL の組み立て](../../../crates/config/src/public_url.rs#L61)

[8画面の見本](mock.html) ・ [ブラウザー試験の実測](verification.md#browser) ・ [エラー時の定型文](errors.md)

## 共通レイアウト

**Auth が返す日本語 HTML に共通の枠を設け、見出し・説明・操作を一列に並べる。** 現行の [ログイン案内と同意](../../../crates/auth/src/oauth/consent.rs#L86) は共通の `page` を使い、[結果](../../../crates/auth/src/oauth/consent.rs#L353) は別に HTML を組み立てている。共通枠は `lang="ja"`、UTF-8、拡大を許す viewport、画面ごとの `title`（「画面名 · SousARC」）、`main` と一つの `h1` を持つ。参照元ポリシーと自動遷移は画面ごとに指定する。

| 状態 | 表示と操作の案 | 現行の境界 |
| --- | --- | --- |
| 未ログイン・Cookie なし | 「SousARC にログイン」。［ログインする（新しいタブ）］と［ログイン済みのアカウントで続ける］を並べる。「ログイン後は、開いたタブで連携先と権限を確認してください」と案内する。 | 新しいタブは `target="_blank" rel="noopener noreferrer"` で `P/?oauth_return=…` を開く。値は元の認可 URL のパスとクエリをまとめて符号化する。続行は同じタブで元のクエリ付き `P/oauth/authorize` に戻る。どちらも GET で、同意は確定しない。 [ログイン案内](../../../crates/auth/src/oauth/consent.rs#L127) |
| ログイン済み・再開 | 同じタブの続行も、ログイン後の自動復帰も「外部連携の許可」へ進む。 | [Web の復帰処理](../../../web/src/auth/Account.tsx#L246) は利用者の確認後、処理中・復旧コード表示中を除いて `location.replace` する。 [oauthReturn](../../../web/src/auth/oauthReturn.ts#L3) は `P/oauth/authorize?…` の単一値だけを受け付ける。空のクエリ、断片、逆斜線、空白・制御文字は拒否する。 |
| 同意 | 利用者 ID と連携内容を確認し、対象を一つ指定する。［この対象へのアクセスを許可］と［拒否］を独立したボタンにする。 | [同意フォーム](../../../crates/auth/src/oauth/consent.rs#L188) は `P/oauth/authorize` に POST する。許可だけが対象を必要とし、拒否は空欄でも送れる。 |
| 許可・拒否の結果 | 「アクセスを許可しました」または「連携を拒否しました」。自動で戻らないときの［連携先に戻る］リンクを置く。 | [結果の生成](../../../crates/auth/src/oauth/consent.rs#L340) は許可で `code`、拒否で `error=access_denied`、両方に元の `state`（指定時）と `iss` を付ける。[コード交換](../../../crates/auth/src/oauth/tokens.rs#L170) は後続のため、接続完了とは表示しない。 |
| 画面内のエラー | 見出し、理由、次の操作の順に置く。操作は固定の「SousARC を開く」（`P/`）などに絞る。接続のやり直しは連携元から始めるよう案内する。 | [現行のエラー応答](../../../crates/auth/src/oauth.rs#L271) は JSON。認可の HTML に限って共通枠を使い、HTTP ステータス、[API の応答](../../../crates/auth/src/oauth.rs#L108) と [監査用のエラー型](../../../crates/auth/src/observation.rs#L435) を保つ。 |

サイト間の初回遷移では [SameSite=Strict の Cookie](../../../crates/auth/src/router.rs#L132) が届かないことがある。続行リンクなら同じサイトから再開できる。認可画面は JavaScript 無効でも動く。新規ログインと自動復帰に [Web アプリの JavaScript](../../../web/index.html#L3) が必要なことは案内に明記する。

## 同意の前に見せる情報

- [現行の表示値](../../../crates/auth/src/oauth/consent.rs#L187) は利用者 ID、クライアント ID（URL）、戻り先のオリジン、アクセス先のパス。項目名で違いを明示し、アクセス先には REST / MCP の名称を添える。値はエスケープし、`bdi` で分離する。見本ではクライアントが申告した名前も補助的に添えた。実装する場合は [client_name](../../../crates/auth/src/oauth/cimd.rs#L41) を未信頼の文字列として扱い、エスケープと双方向テキストの分離を行う。識別の基準となる URL は省略しない。外部ロゴは取得しない。 [CIMD 草案 03 §10.10](https://www.ietf.org/archive/id/draft-ietf-oauth-client-id-metadata-document-03.html#section-10.10)
- [要求された権限](../../../crates/auth/src/oauth/consent.rs#L169) だけを列挙する。文書の読み取りと書き込み、画像の読み取り（原本・縮小版）、文書の一括取得を区別する。[更新が可能な場合](../../../crates/auth/src/oauth/consent.rs#L160) だけ「最長30日間、再度の同意なしにアクセスを更新できます」を操作の前に置く。 [期間](../../../crates/auth/src/oauth/tokens.rs#L18)
- `fieldset` と `legend` で「許可する対象」をまとめる。「対象の種類」は Book / Workshop。「対象の UUID」には「小文字・ハイフン付きで入力してください」を `aria-describedby` で結ぶ。 [送信時の検査](../../../crates/auth/src/oauth/consent.rs#L278) が UUIDv7 の正規表記と本人からの可視性を確認する。
- 隠し項目 `consent`、選択欄 `kind`、入力欄 `key` と押したボタンの `decision`（`allow` または `deny`）を維持する。UUID 欄は `required maxlength="36"` と `autocomplete="off"`、拒否には `formnovalidate` を残す。現状は許可ボタンが先頭のため、入力欄の Enter が許可として送信され得る。ボタンの順序を CSS で入れ替えず、暗黙送信の扱いと誤操作の防止は実装前に確認する。 [HTML の暗黙の送信](https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#implicit-submission)
- [同意待ち](../../../crates/auth/src/oauth/consent.rs#L230) は [最長10分](../../../crates/auth/src/oauth/consent.rs#L20) で、セッションが切れれば失効する。 [POST](../../../crates/auth/src/oauth/consent.rs#L251) でオリジン・セッション・利用者・世代を照合し、[対象の検査後に一度だけ消費](../../../crates/auth/src/oauth/consent.rs#L307) する。対象の入力ミスなら「戻る」での再入力を案内できる。模擬 HTTPS での試験では「戻る」で GET が再実行され入力が消えた。同じ同意値や入力内容の保持を前提にしない。消費後は再送させない。

## CSP とスタイル配信

[Auth の共通ヘッダー](../../../crates/auth/src/oauth.rs#L129) は `default-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'`。現状では外部 CSS も `<style>` も遮断される。 [Content の転送](../../../crates/content/src/main.rs#L457) は `/oauth/` の CSP と Pragma を引き継ぎ、[公開側](../../../crates/content/src/main.rs#L667) は CSP がない応答にだけ [Web 用のポリシー](../../../crates/content/src/main.rs#L56) を補う。OAuth の HTML だけで `style-src` を追加し、`no-store`、`no-cache`、`nosniff` と既存の制約を維持する。 [CSP Level 3 のフォールバック](https://www.w3.org/TR/CSP3/#directive-fallback-list)

| 配信案 | 判断 |
| --- | --- |
| **固定 CSS とハッシュを推奨** | Auth に小さな CSS を同梱し、同じ文字列を `<style>` と `style-src 'sha256-…'` の計算に使う。外部取得も配置別の URL も不要。改行を LF に統一し、タグを除く CSS の UTF-8 バイト列を空白込みでハッシュ化する。標準 Base64 で表す。 [既存の SHA-256 と Base64](../../../crates/auth/src/crypto.rs#L9) は利用できるが、[トークン用の hash](../../../crates/auth/src/crypto.rs#L43) は URL 用の符号化を使う。 [CSP の照合規則](https://www.w3.org/TR/CSP3/#match-element-to-source-list) |
| 応答ごとの nonce | `style-src 'nonce-…'` と `<style nonce="…">` を同じ応答で生成する。 [乱数生成](../../../crates/auth/src/crypto.rs#L31) は既存のものを使える。固定 CSS では毎回の生成と失敗処理が増える。フォームの `consent` とは独立させる。 [CSP の nonce](https://www.w3.org/TR/CSP3/#security-nonces) |
| 同一オリジンの外部 CSS | `style-src 'self'` で `P/assets/oauth.css` を参照する案。 [Content の静的配信](../../../crates/content/src/main.rs#L642) を使えるが、固定名の配布、CSS の MIME 型、欠落時の表示を確認する必要がある。同じオリジンの別配置にも許可が及ぶ。 [style-src](https://www.w3.org/TR/CSP3/#directive-style-src) |

固定 CSS に利用者の値を挿入せず、`unsafe-inline`、外部フォント・画像・スクリプトは使わない。 [共通の応答処理](../../../crates/auth/src/oauth.rs#L125) で認可の HTML にだけハッシュを付ける。認可クエリを二つのリンクに含むログイン案内は、既に長い入力で [Auth のテスト](../../../crates/auth/src/oauth/tests.rs#L217) の読取上限 32 KiB を超える。[境界値の実測](verification.md#size)を踏まえ、大きな本文を読む試験に有限の別上限を設ける。

### 参照元と戻り先

[HTTP の `Referrer-Policy: no-referrer`](../../../crates/content/src/main.rs#L663) を維持する。 [ログイン案内と同意の head](../../../crates/auth/src/oauth/consent.rs#L86) は `meta name="referrer" content="strict-origin"` を保つ。フォーム送信で `no-referrer` のままだと `Origin` が `null` になり得る。POST には `O` だけを送り、認可クエリは参照元に含めない。 [Fetch の Origin 付与](https://fetch.spec.whatwg.org/#append-a-request-origin-header)

[結果画面](../../../crates/auth/src/oauth/consent.rs#L353) は参照元の `meta` を省き、`no-referrer` と `rel="noreferrer"` を維持する。POST 後に HTTP リダイレクトで外部へ移すと `form-action 'self'` で遮断され得るため、200 の HTML から `meta refresh` で即時に移動する。手動リンクも同じエスケープ済み URL を使い、コードや `state` は画面に表示しない。 [HTML の refresh](https://html.spec.whatwg.org/multipage/semantics.html#attr-meta-http-equiv-refresh) ・ [WCAG の即時転送例](https://www.w3.org/WAI/WCAG22/Techniques/html/H76) ・ [RFC 9207 §2](https://www.rfc-editor.org/rfc/rfc9207.html#section-2)

## 表示と操作の受入条件

- [テーマ](../../../web/src/theme.css#L1) の背景・文字色と [ログインパネル](../../../web/src/auth/account.css#L25) の余白・緑のアクセントを基にする。Web は最大幅 30rem。見本は認可先の URL と UUID 欄のため最大幅を 35rem とした。白文字とのコントラスト比は `--green` が 6.60:1、`--header` が 3.43:1。通常サイズの許可ボタンには前者を使う。拒否は枠と文言で区別する。 [WCAG 2.2 コントラスト](https://www.w3.org/TR/WCAG22/#contrast-minimum)
- `color-scheme: light dark` と `prefers-color-scheme` で背景・文字・入力欄・リンク・フォーカス色を組にして切り替える。両配色で通常文字は 4.5:1 以上、操作に必要な枠とフォーカスは 3:1 以上。強制色でも操作を見分けられる。 [非テキストのコントラスト](https://www.w3.org/TR/WCAG22/#non-text-contrast)
- 320 CSS px 幅と 400% 拡大で横スクロールなしに全項目を読める。長い URL は `overflow-wrap: anywhere`、入力欄は `min-width: 0` と幅 100% で収め、操作は縦に並べる。 [リフロー](https://www.w3.org/TR/WCAG22/#reflow)
- Tab と Shift+Tab で表示順に移動でき、`:focus-visible` の輪郭が隠れない。 [既存の入力欄](../../../web/src/auth/account.css#L91) と [ボタン](../../../web/src/auth/account.css#L137) に合わせて高さは最低 2.75rem。読み上げで見出し、項目名、入力例、操作の結果が分かる。CSS が遮断されてもリンク、ラベル、許可・拒否が使える。 [フォーカスの可視化](https://www.w3.org/TR/WCAG22/#focus-visible) ・ [ラベルと説明](https://www.w3.org/TR/WCAG22/#labels-or-instructions)

## 検証箇所と未確認事項

| 既存のテスト | 追加で確認すること |
| --- | --- |
| [Auth のログイン・同意](../../../crates/auth/src/oauth/tests.rs#L403) ・ [サブパス](../../../crates/auth/src/oauth/tests.rs#L520) ・ [継続アクセス](../../../crates/auth/src/oauth/tests.rs#L1034) ・ [画像](../../../crates/auth/src/oauth/tests.rs#L1182) ・ [一括取得](../../../crates/auth/src/oauth/tests.rs#L1598) | 権限の組合せ、HTML のエスケープ、許可と空欄での拒否、対象修正、期限切れ、再送を確認する。 [現行の文字列抽出](../../../crates/auth/src/oauth/tests.rs#L232) は属性順や引用符に依存する。変更時は要素と属性の意味を検査する。 |
| [Content の転送](../../../crates/content/src/public_routes_tests.rs#L265) ・ [公開 URL](../../../web/tests/e2e/public-url.spec.ts#L101) | 直下と多段パスの双方で、公開応答に CSP が一つだけあり、実際の CSS とハッシュが一致することを確認する。JSON は従来の CSP を維持する。 |
| [復帰先の検査](../../../web/tests/public-path.test.ts#L61) ・ [ログイン後の復帰](../../../web/tests/e2e/external-api-options.spec.ts#L477) | 別配置・重複値を拒否する。現行のログイン試験は認可先を模擬する。新しいタブでの復帰と、初回に Cookie が届かない場合の同じタブでの続行を確認する。 |
| [ブラウザでの同意とコールバック](../../../web/tests/e2e/oauth-cimd.spec.ts#L112) | JavaScript 無効、CSS 遮断、狭幅、ダーク、キーボード操作で試す。POST の `Origin` が `O` と一致し、転送先に `Referer` が届かないことを確認する。自動移動を止めた場合のリンク、許可・拒否の戻り先と `state`・`iss` も確認する。 |

[公開 CIMD の試験](../../../web/tests/e2e/oauth-cimd.spec.ts#L31) は条件付き。画面の検証には [Auth の試験用メタデータ](../../../crates/auth/src/oauth/tests.rs#L116) とローカルの戻り先を使える。[単独の見本と模擬 HTTPS での結果](verification.md#browser)は、本体の認可画面や前段プロキシを含む試験とは分けて記録した。実装後は実際のブラウザー・読み上げ環境と配備先のヘッダーで改めて確かめる。
