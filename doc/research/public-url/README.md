# SousARC v0.3 をドメイン配下の指定パスで公開する

**実装前の調査記録**　2026年12月30日（JST）。本文の「現行版」は調査時点の `03718657` を指す。指定パスへの配備は実装済み。配備時は[公開 URL の設定と切替手順](../../implement/public-url.md)、確認結果は[統合試験の記録](../../implement/verification.md#public-url-merge)を参照。

[変更箇所と根拠](impact.md) ／ [受入試験と移行案](verification.md)

**Content に任意の `public_url` を追加し、同じ Web 配布物をドメイン直下でも `/sousarcv3/` でも使えるようにする。** 省略時は従来の公開オリジン直下を正典とする。公開オリジンはブラウザーから見た HTTPS のホストとポートまで、公開 URL はそこに SousARC の配置パスを含めた入口とする。

現行版では [Content の配信先](impact.md#content)、[ビルドした Web のアセットと実行時の API 呼び出し](impact.md#web)がそれぞれドメイン直下を前提にしている。Content に設定を増やすだけでは、ブラウザーが直下へ発行する要求が残る。

対応後は `https://www.tmdx4-lab.jp/sousarcv3` を開くと、末尾に `/` が付いた入口に移り、JS は `https://www.tmdx4-lab.jp/sousarcv3/assets/…`、認証 API は `https://www.tmdx4-lab.jp/sousarcv3/api/v1/auth/…` から取得する。ドメイン直下の `/assets` や `/api` は別サービスに残せる。

## どう設定するか

配備先の `etc/sousarc/content/content-server.toml` にある既存の `[content]` への追加案。以下はいずれも設定の抜粋。

```toml
[content]
public_url = "https://www.tmdx4-lab.jp/sousarcv3"
```

権威サーバーも確認メール、OAuth の画面、文書 URL の判定に配置パスを使う。両サービスを一緒に設定するときは、インストーラが上の値から **パスだけ** を導き、`etc/sousarc/authority/authority-server.toml` の変更案として保存前に表示する。

```toml
[auth]
public_origin = "https://www.tmdx4-lab.jp"
rp_id = "www.tmdx4-lab.jp"
public_path = "/sousarcv3"
```

`auth.public_path` も新設案。`auth.public_origin` と `auth.rp_id` は既存項目で、上の RP ID は新規構築の例。パスだけを変更するときに既存の RP ID を変えない。`content.authority_url` は相互 TLS で権威サーバーに接続する内部宛先のままにする。

| Content の `public_url` | 権威側の `public_path` | 公開する画面の正典 |
| --- | --- | --- |
| 省略 | 省略 | `auth.public_origin` ＋ `/`。既存の両 TOML を変更せずに使える |
| `https://www.tmdx4-lab.jp` または末尾 `/` 付き | 省略 | `https://www.tmdx4-lab.jp/` |
| `https://www.tmdx4-lab.jp/sousarcv3` または末尾 `/` 付き | `/sousarcv3` | `https://www.tmdx4-lab.jp/sousarcv3/` |
| `https://www.tmdx4-lab.jp/apps/arc/` | `/apps/arc` | `https://www.tmdx4-lab.jp/apps/arc/` |

- `content.public_url` のオリジンは `auth.public_origin` と一致させる。公開側が 443、Content の待受が 8443 でもよい。既定ポートを省いた HTTPS オリジンとして比較し、既定以外の公開ポートは区別する。権威側の `public_path` は先頭に `/` を一つ付け、末尾の `/` を除いた形に限定する。直下ならキーを省く。
- 各プロセスは自分の TOML だけを読む。省略時の Content は `/` に配信し、絶対 URL が必要な権威側は `auth.public_origin` を使う。待受 IP、内部宛先、転送ヘッダーから公開 URL を作らない。
- 別ホストへの単独配備では、同じ公開 URL から求めた `public_path` を権威側に設定する。片側の検査は相手側を「未確認」とし、公開前に[両者を照合する](verification.md#deploy)。両 TOML がそろう検査では、片側だけのサブパス指定を含め、不一致をエラーにする。
- 初版では配置パスの各要素を半角英数字と `-._~` に限定し、大文字小文字を区別する。空の要素、`.`、`..`、逆斜線、パーセント符号化、空白・制御文字は URL の正規化前に拒否する。先頭要素 `.well-known` は検出用に予約する。`content.public_url` に HTTP、相対 URL、資格情報、クエリ、フラグメント、空文字を指定した場合も設定エラーとし、直下へ黙って切り替えない。

## リクエストが通る経路

公開オリジンを `O`、末尾 `/` を除いた配置パスを `P` とする。例では `O = https://www.tmdx4-lab.jp`、`P = /sousarcv3`。直下では `P` は空文字。画面の入口は `O + P + /`、通常の公開パスは `P + 既存の絶対パス` で表せる。

**前段プロキシは公開 Host とパスを保持し、Content が入口で一度だけ `P` を取り除く。** 前段がある場合は `P` そのものと `P/` 以下を HTTPS の Content へ渡す。Content に直接接続する場合も同じ規則を使う。前段でパスを削る方式や転送ヘッダーによる自動判定は初版の対象外。

| 公開リクエストの例 | Content の処理 | その先 |
| --- | --- | --- |
| `GET /sousarcv3?read=a%2Fb%2Fc%2Fd` | `308` で `/sousarcv3/?read=a%2Fb%2Fc%2Fd` へ | クエリを維持。入口の GET・HEAD のみ |
| `GET /sousarcv3/` | `/` | 配布済みの `index.html` |
| `GET /sousarcv3/assets/app.js` | `/assets/app.js` | 配布物の `assets/app.js`。ファイル名は例 |
| `GET /sousarcv3/api/v1/auth/me` | `/api/v1/auth/me` | 権威の同じパス。未ログインなら 401 |
| `QUERY /sousarcv3/api/v1/search` | `/api/v1/search` | 既存の検索処理。メソッド、本文、クエリを保持 |
| `POST /sousarcv3/api/v1/external/handles` | 外部 API のハンドル作成 | 既存の内部 API を使用。内部 URL に `P` を足さない |
| `/sousarcv30/`、`/api/v1/auth/me`、`/assets/app.js` | この配置の対象外 | 前段では他サービスに任せる。Content 直結では 404 |

Web は本番ビルドでアセットを相対参照にし、画面は末尾 `/` 付きの入口だけで配信する。`/sousarcv3` のまま `./assets/app.js` を解決すると `/assets/app.js` になるため、末尾 `/` への誘導と相対参照を組み合わせる。API、画像、共有リンクは同じ入口を基準に組み立て、検索・参照の Worker にも渡す。配置先ごとの再ビルドや配布後の HTML 置換は不要にする。

## 配備前に確認する二つの条件

1. **同じホストの他サービスを信頼できるか。** 現行の `__Host-` Cookie は `Path=/` で、同じホストの他のパスにも送信される。同一オリジンのスクリプトは保存領域も共有する。初版では同じホストで一つの SousARC を運用し、信頼境界を分ける必要があれば専用ホストを使う。[Cookie と保存領域の扱い](impact.md#auth)
2. **OAuth を使う場合、ドメイン直下の検出 URL を前段で振り分けられるか。** 画面、通常の認証、API 本体は `/sousarcv3/` 配下で完結させる。OAuth の自動検出には例外として [`/.well-known/` 以下の3経路](oauth.md#discovery)を使う。権威サーバー内の認可サーバーを維持し、MCP と REST それぞれで[検出と再認可](oauth.md)を検証する。

対象サイトの前段設定、同居サービス、OAuth 利用有無は未確認。今回の調査では実サイトへの接続、設定変更、ビルド、配備を行っていない。

## 実装を進める順序

| 順序 | 担当と成果 | 次へ進む条件 |
| --- | --- | --- |
| 1 | [設定と配備](impact.md#config)で公開 URL の検証、パスの導出、両 TOML の整合規則と共通試験データを確定 | 省略・明示直下・多段パス・拒否例が同じ判定になる |
| 2 | [Content](impact.md#content) と [Web](impact.md#web) を並行で変更 | 同一配布物で直下と指定パスの画面を開き、認証 API に到達する |
| 3 | [認証・OAuth](impact.md#auth) と [文書・外部連携](impact.md#links) で公開 URL の生成と解釈を統一。共通の設定確定後は 2 と並行可 | メール、文書リンク、REST、MCP が公開先に戻り、内部宛先と認証の照合条件を維持する |
| 4 | [配布・検証・移行](verification.md)を両構成で実施し、現行の操作資料と API 仕様を更新 | 機能別の受入結果、前段の制約、旧 URL からの移行と切戻しを記録して公開可否を判断する |

[資料案内](../../README.md) ／ [並行調査の記録](../../implement/orca.md#public-url)
