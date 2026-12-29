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

RP ID は新規構築の例。パスだけを変更するときは既存の RP ID を維持する。内部の相互 TLS 接続先 `content.authority_url` に配置パスを足さない。

## 設定と URL の規則

- `O` は公開 HTTPS オリジン。従来どおり `auth.public_origin` は正規形で、既定ポート 443 と末尾のスラッシュを省く。WebAuthn、署名、Host、Origin の照合には `O` を使う。
- `P` は配置パス。直下では空文字とし、`auth.public_path` を省く。指定する場合は `/sousarcv3`、`/apps/arc` のように各要素に半角英数字と `-._~` だけを使う。大文字小文字を区別し、空要素、`.`、`..`、先頭要素 `.well-known`、符号化された文字は使えない。
- `content.public_url` は `O + P`。末尾のスラッシュは1つまで許容し、通常の HTTPS オリジンに正規化して照合する。省略は直下を意味し、公開オリジンは権威側の設定に従う。空文字、資格情報、クエリ、断片は拒否する。
- `sousarc_config::Inspection.public_url` は権威側では常に値を持ち、配信側では明示時だけ値を持つ。`PublicUrl::matches_content` で両設定を照合する。両方を編集するときだけ、配信側の公開 URL の明示的な編集に伴い、権威側の配置パスを導出する。単独配備では相手の値は未確認のため、運用者が照合する。

## 公開経路と内部経路

前段は公開 Host とパス、クエリ、HTTP メソッドを維持して Content に渡す。Content は `GET` と `HEAD` の `P` をクエリ付きの `P/` へ 308 で誘導する。`P/` 配下で通常の要求を受け、`P` を一度だけ除いて既存の処理へ渡す。転送ヘッダーによるパスの推定はしない。Web は相対アセットと `P/` の入口を使い、検索や参照の Worker にも配置パスを渡す。同じ署名済み配布物を使い、配備時の HTML 置換は行わない。

メール、共有リンク、文書の参照先は `O + P + /` が基準。文書の読取 URL は同じ基点、単一の非空の `read` 値、断片なしを確認する。索引は配置先ごとに区別し、既存本文の書き換えは行わない。配信側の画像取得 URI は `P/api/v1/…`、MCP の `sousarc://` は従来どおり。

## OAuth と検出

発行者とコールバックの `iss` は `O + P`。認可、同意、交換、更新、失効は `P/oauth/…` を使う。ログイン画面の `oauth_return` には、クエリ付きの同じ配置の `P/oauth/authorize` だけを認める。外部クライアントの識別子やコールバックには配置パスを付けない。

サブパス配置時、前段が例外としてオリジン直下から Content に転送する経路は以下の3本。通常の経路と同様に、パスは変更せずに渡す。

| 検出経路の例 | 返す識別子 |
| --- | --- |
| `/.well-known/oauth-authorization-server/sousarcv3` | `O/sousarcv3` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/mcp` | `O/sousarcv3/api/v1/mcp` |
| `/.well-known/oauth-protected-resource/sousarcv3/api/v1/external` | `O/sousarcv3/api/v1/external` |

MCP は 401 の Bearer チャレンジから検出する。REST はリソース基点から上表の検出 URL を組み立てる。サブパス配備では REST の子経路（例 `/search`）と基点の URL が異なるため、子経路のチャレンジには基点の `resource_metadata` を付けない。直下の検出経路と既存の REST ヘッダーは互換性を保つ。認可コード、更新トークン、アクセストークンの対象は公開リソース URL と完全一致させる。

同一ホストの他サービスにも `Path=/` の `__Host-` Cookie が送られる。同一オリジンのスクリプトはブラウザー内のデータにアクセスできる。信頼範囲が異なるサービスは別のホストに置き、同じホストには一つの SousARC を配備する。
