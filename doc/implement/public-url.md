# 指定パスでの公開

既存のドメイン直下への配備では設定を変更する必要はない。たとえば `https://www.tmdx4-lab.jp/sousarcv3/` を入口にする場合は、以下をそれぞれの TOML の既存テーブルに設定する。

**配信サーバー**　`etc/sousarc/content/content-server.toml`

```toml
[content]
public_url = "https://www.tmdx4-lab.jp/sousarcv3"
```

**権威サーバー**　`etc/sousarc/authority/authority-server.toml`

```toml
[auth]
public_origin = "https://www.tmdx4-lab.jp"
rp_id = "www.tmdx4-lab.jp"
public_path = "/sousarcv3"
```

RP ID は新規構築の例。パスだけを変更するときは既存の RP ID を維持する。内部の相互 TLS 接続先 `content.authority_url` には HTTPS のホストと必要なポートだけを指定する。内部は IP アドレスも指定でき、ホストとポートの後に `/` を1つ付けてもよい。`/apps/..` のように正規化で消えるパス、資格情報、空のユーザー情報、ポート `0` は設定の読み込み時に拒否する。

## 設定と URL の規則

- `O` は公開 HTTPS オリジン。従来どおり `auth.public_origin` は正規形で、既定ポート 443 と末尾のスラッシュを省く。WebAuthn、署名、Host、Origin の照合には `O` を使う。
- 公開ホストには DNS 名を使う。公開 URL、公開オリジン、RP ID のいずれも、空のラベル、ワイルドカード、先頭や末尾にハイフンがあるラベルは使えない。RP ID は小文字で、公開ホストと同じ名前か、管理している親ドメインを指定する。設定検査では公開接尾辞リストとの照合までは行わない。
- `P` は配置パス。直下では `P` を空文字として扱い、TOML では `auth.public_path` を省く。このキーに空文字や `/` を指定するとエラーになる。指定する場合は `/sousarcv3`、`/apps/arc` のように各要素に半角英数字と `-._~` だけを使う。大文字小文字を区別し、空要素、`.`、`..`、先頭要素 `.well-known`、符号化された文字は使えない。
- `content.public_url` は `O + P`。末尾のスラッシュは1つまで許容し、ホスト名の大文字小文字や既定ポート 443 の表記を正規化して照合する。省略は直下を意味し、公開オリジンは権威側の設定に従う。空文字、資格情報、クエリ、断片は拒否する。公開 URL と公開オリジンのポートを明示する場合は 1〜65535 の範囲で指定する。
- 両方の設定を[設定エディタ](config.md#公開-url-を設定する)で開いて配信側の公開 URL を編集すると、権威側の配置パスも更新する。保存前に変更項目を確認できる。単独配備では相手の値は未確認のため、運用者が照合する。

| Content の指定 | 権威の `public_path` | ブラウザーの入口 |
| --- | --- | --- |
| 省略、`https://example.test` または `https://example.test:443/` | 省略 | `https://example.test/` |
| `https://example.test/sousarcv3` | `/sousarcv3` | `https://example.test/sousarcv3/` |
| `https://example.test:8443/apps/arc/` | `/apps/arc` | `https://example.test:8443/apps/arc/` |
| `https://example.test/apps/Arc-1.2_~/sousarcv3` | `/apps/Arc-1.2_~/sousarcv3` | `https://example.test/apps/Arc-1.2_~/sousarcv3/` |

いずれも `auth.public_origin` は右端の URL のスキーム・ホスト・ポートまでを指定する。公開側のポートと `content.listen` のポートは違っていてもよい。公開ホスト名を変えたときは、証明書と RP ID も確認する。

## 公開経路と内部経路

前段は公開 Host とパス、クエリ、HTTP メソッドを維持して Content に渡す。Content は `GET` と `HEAD` の `P` をクエリ付きの `P/` へ 308 で誘導する。`P/` 配下で通常の要求を受け、`P` を一度だけ除いて既存の処理へ渡す。転送ヘッダーによるパスの推定はしない。Web は相対アセットと `P/` の入口を使い、検索や参照の Worker にも配置パスを渡す。同じ署名済み配布物を使い、配備時の HTML 置換は行わない。

| 前段の振り分け例 | Content での扱い |
| --- | --- |
| 完全一致 `/sousarcv3` | `/sousarcv3/` へ誘導。クエリとブラウザーの断片を維持 |
| 前方一致 `/sousarcv3/` | 画面、`assets/`、`api/v1/`、`oauth/` など |
| 下表の検出 URL 3本に完全一致 | OAuth のメタデータ |
| `/`、`/assets/`、`/api/`、`/sousarcv30/` など | 前段では他サービス用。Content に直接送れば 404 |

前段から Content への接続は HTTPS を使い、公開 Host（HTTP/2 では `:authority`）のポート、`Origin`、認証・CSRF ヘッダーとリクエスト本文も維持する。`QUERY` と `OPTIONS` を許可する。前段でパスを削ったり、見つからない JS への要求を他サービスの HTML で置き換えたりすると、正しい応答を得られない。

Web の相対参照はブラウザーで開いた入口のホストを引き継ぐ。別ホストから正規ホストへの誘導が必要な場合は前段で設定する。たとえば通信記録で `www.tmdx4-lab.jp` の `.jp` まで消えているときは、最初の転送先、HTML を返した URL、前段での書き換えを順に確認する。

メール、共有リンク、文書の参照先は `O + P + /` が基準。外部 API や明示リンクで使う閲覧 URL は `read` を1つだけ指定し、値を空にせず、断片を省く。解決時には同じ基点か確認する。ブラウザーで[見出しへのリンク](document-links.md#コピーと貼り付け)を共有するときは、末尾に `#` とアンカーを付けられる。索引は配置先ごとに区別し、既存本文の書き換えは行わない。配信側の画像取得 URI は `P/api/v1/…`、MCP の `sousarc://` は従来どおり。

## OAuth と検出

発行者とコールバックの `iss` は `O + P`。認可、同意、交換、更新、失効は `P/oauth/…` を使う。ログイン画面の `oauth_return` には、クエリ付きの同じ配置の `P/oauth/authorize` だけを認める。外部クライアントの識別子やコールバックには配置パスを付けない。

サブパス配置時、前段が例外としてオリジン直下から Content に転送する経路は以下の3本。通常の経路と同様に、パスは変更せずに渡す。

| 検出経路の例 | 返す識別子 |
| --- | --- |
| `/.well-known/oauth-authorization-server/sousarcv3` | `O/sousarcv3` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp` | `O/sousarcv3/api/v1/mcp` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/external` | `O/sousarcv3/api/v1/external` |

MCP は 401 の Bearer チャレンジから検出する。REST はリソース基点から上表の検出 URL を組み立てる。サブパス配備では REST の子経路（例 `/search`）と基点の URL が異なるため、子経路のチャレンジには基点の `resource_metadata` を付けない。直下では従来の検出4経路と REST の `resource_metadata` を引き続き使える。認可コード、更新トークン、アクセストークンの対象は公開リソース URL と完全一致させる。

**401 の変更点**　直下を含めて、認証情報がない場合の `WWW-Authenticate` は `error` を省く。無効なトークンを提示した場合は `error="invalid_token"` を返す。Cookie を使うセッション用の応答には `resource_metadata` を付けない。旧検索委任は独自のチャレンジを維持する。

## 切替と切戻し

同一ホストの他サービスにも `Path=/` の `__Host-` Cookie が送られる。同一オリジンのスクリプトはブラウザー内のデータにアクセスできる。信頼範囲が異なるサービスは別のホストに置き、同じホストには一つの SousARC を配備する。

1. **移行前に保存する。** 未保存の編集を保存し、両サービスの設定、配布物、データ、前段の設定を退避する。直下のブラウザー保存キーは従来どおり。別の配置パスからは以前の下書きやタブ、進行中の登録・復旧手続きを自動で引き継がない。[閲覧セッション](browsing.md#位置を保存して読む)は新しい入口で作成し、周辺関係のページ送りは先頭からやり直す。
2. **OAuth の旧接続を確認する。** URL の変更により `issuer` と `resource` が変わる。旧 URL に戻しても復活させたくない接続は、切替前に旧発行者の失効エンドポイントか利用者の連携一覧から解除する。パス変更だけでは保存済みの認可は削除されない。
3. **両サービスと Web を同じ対応版に更新する。** [配備・更新手順](deploy.md)に従い、両 TOML と前段を設定する。下記の検査で片側だけの配置パスや別の公開ホスト・ポートが見つかったら両設定を修正する。片側のサービスだけで検査する場合は相手の公開設定を別途確認する。
4. **起動と公開を確認する。** 初回はリンク索引の形式が 6 から 7 に変わるため、旧索引の再構築を見込む。新しい入口でログイン、共有リンク、API、必要な検出 URL を確認し、監視と外部クライアントを切り替える。OAuth は新しい対象 URL で再認可する。
5. **既存リンクを見直す。** 同じオリジンでも、以前のパスの絶対 URL は別の配置として扱う。本文や明示リンクを自動で変更しないため、必要なリンクだけを更新する。旧パスからの転送が必要なら、管理している経路に限定する。

障害時は新しい入口での書き込みを止め、両設定と前段の経路を対で復元する。直下に戻すだけなら対応版のままで両方の任意キーを削除できる。**サブパス付きの明示リンクを保存した文書を旧版で読み込んだり再索引したりすると失敗する場合がある。** バイナリも戻す場合は退避した環境での読取りを確認し、移行後の更新を失わないようにする。

## 確認コマンド

配備ルートを `/srv/sousarc` とした例。配布版では `cargo xtask` をインストーラの実行ファイルに置き換える。

```sh
cargo xtask check config /srv/sousarc
cargo xtask check startup --dest /srv/sousarc
cargo xtask verify --dest /srv/sousarc
```

次は公開後に前段を含めて実行する。公開 CA で検証できる証明書を想定している。上から順に `308` と末尾スラッシュ付きの転送先、`200`、未ログインの `401` を確認する。

```sh
base=https://www.tmdx4-lab.jp/sousarcv3
curl -sSI "$base"
curl -sS -o /dev/null -w '%{http_code}\n' "$base/"
curl -sS -o /dev/null -w '%{http_code}\n' "$base/api/v1/auth/me"
```

ブラウザーでキャッシュを使わずに読み込み、JS と CSS が `/sousarcv3/assets/` から取得されることを確認する。外部 API は [`verify-external-api --public-url`](verify-external-api.md) で確認できる。

[複数階層と配布物の検証結果](verification.md#public-url-merge)と[再試験の手順](verification.md#public-url)も参照。
