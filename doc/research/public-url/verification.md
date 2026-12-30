# 公開パス対応の受入試験と移行計画

[方針と設定例](README.md) ／ [変更箇所と根拠](impact.md)

**実装前に定めた試験案。** 以下は調査時点の合格条件。実施した試験と結果は[統合試験の記録](../../implement/verification.md#public-url-merge)、運用時の切替と切戻しは[指定パスでの公開](../../implement/public-url.md)を参照。

## 最初に確認すること

まず、パスとホスト名を切り分ける。`https://www.tmdx4-lab.jp/sousarcv3/` から [`/assets/…` を解決](https://developer.mozilla.org/en-US/docs/Web/API/URL_API/Resolving_relative_references)すると `https://www.tmdx4-lab.jp/assets/…` になる。通信記録でホスト名から `.jp` も消えている場合は、最初のリダイレクト、最終的な HTML 内の参照先、前段の書き換えを順に確認する。配置パスの修正だけでホスト名の変化まで解消するとは限らない。

一度作った本番用 Web 配布物を使い回す。現行の [E2E 環境](../../../web/tests/e2e/harness.ts#L293-L308)に、認証用オリジン、画面の入口、内部の権威 URL を別々に持たせる。起動待ちの [`/api/v1/auth/me`](../../../web/tests/e2e/harness.ts#L395-L403) は公開側だけに配置パスを付ける。開発サーバーやモックだけで判定しない。

| 構成 | 画面の正典 | 静的ファイル | 未ログインの確認 |
| --- | --- | --- | --- |
| 既存 TOML のまま、または明示的な直下指定 | `/` | `/assets/…` | `/api/v1/auth/me` → 401 |
| 今回の例。設定値の末尾 `/` あり・なし | `/sousarcv3/` | `/sousarcv3/assets/…` | `/sousarcv3/api/v1/auth/me` → 401 |
| 多段パス、既定以外の公開ポート | `/apps/arc/` | `/apps/arc/assets/…` | `/apps/arc/api/v1/auth/me` → 401 |

**今回の障害に対する合格条件**　`https://www.tmdx4-lab.jp/sousarcv3` 相当の検証環境で以下を確認する。前段プロキシを通す場合は直下に別の応答を返すサービスを置き、そちらのアクセス記録も調べる。

1. `GET /sousarcv3` は `308` が1回、`Location: /sousarcv3/`、続いて `200`。`/sousarcv3/` へ直接アクセスすると誘導なしで同じ HTML が返る。`?read=…` の値は誘導後も保持する。`#AAAAAAAAAAA` はサーバーに送られないので、[ブラウザーによる断片の引継ぎ](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.2.2)と目的の節への移動を確認する。
2. 空のキャッシュから HTML に記載された実ファイル名で JS・CSS を取得し、遅延読み込みと WASM を発生させる。すべて期待する形式の `200` で、ログイン画面が操作できる。存在しない JS は `404`。HTML の代替応答や CSP 違反がない。
3. `GET /sousarcv3/api/v1/auth/options` は `200`、Cookie なしの `GET /sousarcv3/api/v1/auth/me` は `401`。権威が受け取るパスはそれぞれ `/api/v1/auth/options`、`/api/v1/auth/me`。
4. ブラウザーと Worker の全通信で、SousARC が直下の `/assets/`、`/api/`、`/oauth/` に送った要求が **0件**。同じパスが二重に付く要求も0件。OAuth 検出を試すときだけ[指定した3本](impact.md#oauth)を追加で許可する。

## 機能別の合格条件

直下と指定パスで同じ操作を行い、応答、ブラウザーの通信記録、権威側が受け取ったパスを照合する。記録にトークン、Cookie、確認メールの断片を残さない。

| 試験 | 期待する結果 |
| --- | --- |
| 設定の拒否 | `content.public_url` に `http://…`、相対指定の `/arc`、空文字、資格情報、クエリ、断片を指定すると起動・事前検査の両方で拒否。正しいオリジンに `/a//b`、`/a/../b`、`/%2e%2e`、`/a%2Fb`、逆斜線を含むパスを付けた場合も拒否する。公開先のホスト・ポート・パスの不一致も両設定の検査で検出する。 |
| 経路の境界 | `/sousarcv30/`、`/sousarcv3/sousarcv3/`、`/internal/…`、対象外の直下 URL を Content が配信しない。`POST /sousarcv3` を画面へ転送しない。偽の `X-Forwarded-Prefix` で公開先が変わらない。 |
| アカウント | 登録・復旧メールの入口、断片の除去、WebAuthn と鍵ファイルでのログイン、再認証、ログアウトが成功。異なる Origin や CSRF ヘッダーの欠落は従来どおり拒否。Cookie 属性、別タブ通知、下書きの保存・消去範囲も確認する。 |
| 閲覧・編集・転送 | 文書を開き、編集・保存・再読込、ツリー移動、画像の送信と再表示、文書のダウンロード・プレビュー・取込・一括出力を往復する。制限超過は `413`、ダウンロードのファイル名や診断ヘッダーが維持される。 |
| 検索・参照 | `QUERY` と `OPTIONS`、辞書の GET・HEAD、参照元・式・説明の各 Worker を試す。ローカル検索可能な Book ではスナップショットと、辞書利用時にメタデータ＋8ファイルを確認。[代替検索への移行を検知する試験](../../../web/tests/book-search.browser.ts#L167-L186)を両配置で通す。 |
| 文書 URL | コピー → 貼り付け → 節への移動を確認。同じ文書の断片なし URL で REST と MCP の解決・順引き・逆引きが一致し、Web での文書移送でも対応が保たれる。外部 API の HTTPS 文書指定では別パス、重複 `read`、断片付きの URL を拒否し、`sarcdoc:` は従来どおり解決する。旧索引からの再構築も確認する。 |
| 外部 API・MCP | PAT での取得、閲覧セッションの移動、関連文書のページ送り、PATCH・DELETE、REST 応答内の画像再取得、MCP の `sousarc://`、旧委任での検索を確認。MCP は公開 Host・ポートや Origin が違う要求を拒否する。 |
| OAuth | [MCP の 401 と REST 基点](oauth.md#challenge)から検出 URL をたどり、`issuer`、`iss`、各 endpoint、`resource` が同じ公開先を示す。未ログインからの復帰、同意、交換、更新、失効を通す。別パス・別リソースのトークンや任意の復帰先は拒否。[公開 CIMD 試験](../../../web/tests/e2e/oauth-cimd.spec.ts#L9-L12)を実行できなければ未確認と記録する。 |

<a id="deploy"></a>
## 配備・更新の確認と切戻し

1. **配備前**　同居サービスの信頼範囲、前段の Host・パス保持、必要な検出経路を確認する。単独配備では Content の公開 URL と、権威側の `public_origin` ＋ `public_path` ＋ `/` を正規化後に照合する。省略時は両側とも直下であることを確認する。秘密を含む TOML 全体を相互に渡す必要はない。
2. **同じ配布物で検証**　[単体インストーラ](../../implement/installer.md)と `xtask` で、新規配備 → 指定パスの設定 → 非対話更新 → 設定削除で直下に復帰、の順に試す。[配備試験](../../../scripts/test-installer.sh#L217-L241)に両設定の原文保持、署名検証、失敗時の復元を加える。公開証明書の名前にはホストのみを使う。
3. **監視と外部疎通**　[preview の接続先](../../../crates/xtask/src/preview/settings.rs#L175-L186)は待受側を維持し、[HTTPS 確認](../../../crates/xtask/src/preview.rs#L405-L425)のパスにだけ `P` を付ける。外からの疎通は別に公開 URL で試す。[`verify-external-api`](../../../crates/xtask/src/verify_external_api.rs#L107-L123) は現行の `--origin` を保ち、排他的に `--public-url` を選べるようにする案。[起動表示](../../../crates/content/src/main.rs#L591)でも待受先と公開入口を区別する。
4. **既存サイトの移行**　未保存の編集を保存し、両設定・前段のルート・配布物・データを退避する。両サーバーと Web を対応版にそろえてから配置を変更する。リンク、監視、API クライアントの接続先を更新し、対象 URL が変わる OAuth 連携は[旧接続の解除と再認可](oauth.md#migration)を行う。旧 URL の一括置換や、直下の他サービスを巻き込む一律転送は行わない。旧リンクの引継ぎが必要なら、管理できる旧経路だけを個別に検討する。
5. **切戻し**　障害時は新しい入口を止め、旧設定と前段の振り分けを対で復元し、必要に応じて旧配布物に戻す。新形式で保存した文書を旧版が読めるか、索引を戻せるかを事前に検証し、未確認のまま旧版で書き込まない。旧入口の画面・認証・文書の読取りを再確認する。

対応版の公開時は [設定](../../implement/config.md)・[配備](../../implement/deploy.md)・[外部 API](../../implement/external-api.md)・[OpenAPI の servers](../../implement/external-api.openapi.json#L7-L10)・[検証手順](../../implement/verify-external-api.md)を実際に対応した構成に合わせる。
