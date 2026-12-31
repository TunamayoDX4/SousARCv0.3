# 旧プレビューから新配備ルートへの移行試行

> 以下は旧プレビューを稼働させたまま隔離コピーで行った試験の記録です。実配備の切り替えでは [旧構成からの移行](deploy.md#旧構成から移行する) と [ログの停止・保全・旧公開物の回収](logging.md#deploy) を参照してください。

この記録の `cargo xtask build --dest DIR` は、現在の [`cargo xtask dev-build --dest DIR`](deploy.md#開発環境を部分的にビルドする) に相当する。

2026-12-19 に、基点 `f9fa11e625c7e5b99f5c7688519cfe38bfeed9a1` と一致する独立した worktree で一回実施した。[配備ルートと更新単位](deployment-layout.md) に沿って、旧プレビュー（localhost の 8443・9443 番ポート）を稼働させたまま隔離コピーで新配備の起動・検査ができることを確認した。

## 試験手順と結果

- [x] 所有者専用の一時ディレクトリ（0700）を新規作成し、その配下に `cargo xtask build --dest DIR` で Authority、Content、Web の署名済み開発配備と開発用 TLS を生成した。ビルドと初回の `cargo xtask verify --dest DIR` は終了コード 0。
- [x] 旧 `~/.config/sousarc-v3/local-postgres.toml` の `storage.url_env` を確認した。同じ場所の `database.env` はシェル実行せず専用処理でリテラルの代入（`export` を含む）として解析し、接続先がループバックに限定されることを確認した。接続情報は環境変数でのみ渡した。PostgreSQL 18 の `pg_dump --format=custom --no-password --lock-wait-timeout=2s` を一回実行し、`PGOPTIONS` に `default_transaction_read_only=on` と短いロック・文タイムアウトを設定した。ダンプは終了コード 0。接続先を安全に確認できない場合やダンプの失敗時には停止時退避のダンプを使用する手順とした。
- [x] 専用の `initdb` で PostgreSQL 18 の複製クラスタを初期化した。TCP 待受を無効にし、隔離ディレクトリ内の専用 Unix ソケット（0700）と 55439 番ポートに固定した。元DB の接続情報を除いた環境で専用 DB を作成し、`pg_restore --exit-on-error --no-owner --no-privileges` でダンプを復元した。初期化・起動・作成・復元はすべて終了コード 0。
- [x] 2026-12-18 の停止時退避 `preview-before-inline9-*` のみから `content-data/handles` と `resources/images` を複製した。ハンドルは新配備の `var/lib/sousarc/content/db` 直下、画像原本は `var/lib/sousarc/authority/images` に配置した。稼働中の Fjall は開いていない。辞書は `usr/share/sousarc/dictionaries/lindera-ipadic-7.3.0` に複製した。通常ファイルの内容がコピー元と一致することを確認し、リンク共有は使用していない。
- [x] 新規の各役割の TOML で Authority を 19443 番、Content を 18443 番のループバック待受に設定した。PostgreSQL の接続 URL は専用ソケット・ポートを指定する環境変数で供給し、`storage.path`、`content.handle_store`、`content.ui_dir`、画像の local root を省略した。両役割の `search_dictionary` に版別ディレクトリ名を指定し、`auth.public_origin` と `content.authority_url` を試験用ポートへ合わせ、`auth.email_delivery_enabled = false` とした。
- [x] 複製 DB だけを対象に `sousarc-ssdf-migrate check` と `verify` を実行した。ともに終了コード 0、全 41 本文が現行 v9、変換対象 0 件のため `apply` は不要だった。コピー・設定後の `cargo xtask verify --dest DIR` も終了コード 0。
- [x] 新形式の Authority と Content のバイナリを `--sousarc-root-dir DIR` で直接起動した（Authority は `serve`）。開発用の各 TLS 証明書の用途と信頼の連鎖を検証して終了コード 0、ホスト名と CA の検証を有効にした HTTPS と Authority の相互 TLS で応答を確認した。両サービスの起動時警告は 0 件。
- [x] 実ユーザーでのログイン・メール配送・外部への公開を行わずに検査を終え、両試験サービスと専用 PostgreSQL を停止した。専用ソケットと試験用待受の消失を確認し、ダンプ・DB・画像・辞書・ログ・生成鍵を含む隔離ディレクトリ全体を除去した。旧プレビューの 8443・9443 番ポートは試験前後とも受動確認で待受中だった。

## 集計結果

| 複製 PostgreSQL | 復元直後 | 新サービス稼働後 |
| --- | ---: | ---: |
| 保存レコード総数 | 1117 | 1118 |
| アカウントレコード | 5 | 5 |
| 画像項目レコード | 3 | 3 |
| 保存済み本文 | 28 | 28 |
| 作業中本文 | 13 | 13 |

総レコード数は起動後に 1 件増加した。アカウント、画像項目、保存済み本文、作業中本文の各件数は一致した。増加したレコードの内訳と内容の同一性は未確認。別途、合成データを用いる `sousarc-ssdf-migrate` の既存単体テストは 3 件成功した。

| 停止時退避等からのファイル複製 | 通常ファイル数 |
| --- | ---: |
| ハンドルストア | 8 |
| 画像原本領域 | 2 |
| 版別辞書 | 10 |

これらは物理ファイル数であり、ハンドルの論理件数および画像の対応関係は未照合。

| 隔離環境への HTTPS 確認 | 応答コード |
| --- | ---: |
| Authority の相互 TLS 経由の認証設定 | 200 |
| Content の画面 | 200 |
| 未ログインの認証 API | 401 |
| 未ログインの文書 API | 401 |
| 未ログインの画像 API | 401 |
| 認証設定 API（メール配送無効） | 200 |

## 空の PostgreSQL で調べた起動時の増分

集計の差を切り分けるため、既存環境とは別の空の PostgreSQL 18 と試験用の配備（`057b31e`）を用意した。未登録の所有者を指定した `reindex` で空の保存領域を初期化し、Authority と Content を3回起動した。起動のたびに画面が 200、未ログインの認証 API が 401 を返すことを確認した。

| 試験環境での操作 | 保存レコード総数 | 追加されたキー |
| --- | ---: | --- |
| 初回起動 | 0 → 1 | `auth/search-delegation/issuer/` 以下に1件 |
| 同じホストとポートで再起動 | 1 → 1 | なし |
| Authority のポートを変えて起動 | 1 → 2 | 同じ接頭辞の別のキーが1件 |

[待受先の識別](../../crates/authority/src/main.rs#L179) にはホスト名とアドレス・ポートを使い、[認証の初期化](../../crates/auth/src/delegations.rs#L171) が識別子ごとに発行元を登録する。移行試行でも待受ポートを変えたため、総数が1件増えた理由の候補になる。移行試行の複製 DB は削除済みで、当時の増分の内訳は特定していない。

## 最終切替に向けた確認事項

PostgreSQL は試験当日の稼働中ダンプ、ハンドルと画像は前日の停止時退避で取得時点が異なる。画像項目と原本、ハンドルと参照先の整合性や、実ユーザーの認証・操作はこの試行の範囲外である。一貫した最終切替には、書き込みを停止して取得時点をそろえた PostgreSQL・Fjall・画像原本のバックアップを取得し、復元・SSDF・参照の整合性および認証を確認する必要がある。今回の作業は無停止の移行試行に限り、既存のサービスや設定の変更、再起動、systemd 操作、本番切替は実施していない。
