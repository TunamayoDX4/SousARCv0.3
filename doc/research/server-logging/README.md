# SousARC v0.3 のサーバーログ調査と設計案

> 以下は導入前の調査記録です。現在は Linux で配備ルートの原本を役割単位で読みます。原本の読取権限には監査と仮名・鍵世代へのアクセスも含まれます。 [現行の運用手順](../../implement/logging.md#view) を参照してください。
>
> 初期の実装分担は [ログ仕様の入口](spec/README.md) と [担当別指示](spec/work.md) に記録しています。

認証 API が 502 を返したとき、現行の Content（配信）と Authority（権威）では、応答を見逃すと原因を後から追えないことがある。手元の配布版で証明書の名前不一致と接続拒否を再現したところ、どちらも要求に伴う標準出力・標準エラーの増分は **0 行** だった。現行版の切り分けには[応答ヘッダーと相互 TLS の確認手順](../../implement/deploy.md#auth-gateway)を使う。

**サーバーごとに用途別の JSONL を保存し、問い合わせ ID から原因をたどれるようにする。** 通常の障害調査には利用者の識別子を使わず、本人に関する照会が必要なときだけ、権限を持つ担当者が Authority の監査記録を調べる。

2026年12月30日に `de02d28` を調査した。統合先 `15c1178` でもサーバーのソースと依存関係は同じ。以下のファイル出力、仮名化、識別子、専用の閲覧ツールは**未実装**。試験用環境で得た結果から実運用環境の 502 の原因は確定していない。

| 確認したいこと | 資料 |
| --- | --- |
| 両サーバーのファイル構成、接続と DB の計測、保存期間、出力失敗時の扱い | [用途別のログと保存方法](files.md) |
| 既存の出力経路、禁止項目、ログ専用の型、仮名化鍵の管理 | [利用者の照会と機密情報の保護](privacy.md) |
| 並行する要求を区別する方法、原因の参照、重複の扱い | [JSONL の形式と関連付け](events.md) |
| ファイル横断検索、エラーの詳細、将来の Web 運用コンソール | [閲覧ツールの設計](viewer.md) |
| 配布版の観測、既存テスト、一時プログラムでの試作、本体に組み込む際の試験 | [実測・試作と受入条件](verification.md) |

## 現在どこまで分かるか

| 対象 | 現在の動作 | 調査上の限界 |
| --- | --- | --- |
| 起動 | [Content](../../../crates/content/src/main.rs#L611) が待受と公開先、[Authority](../../../crates/authority/src/main.rs#L286) が待受を標準エラーに出す。[起動診断](../../../crates/startup/src/lib.rs#L84) は工程・原因・修正方法を出す | 待受開始後のリクエスト履歴は分からない |
| 認証 API | [中継エラー](../../../crates/content/src/main.rs#L370) に限り、[診断ヘッダー](../../../crates/content/src/auth_gateway.rs#L8) に `server_certificate`、`refused` などを設定する | 応答を見逃した場合や前段が応答を差し替えた場合に手掛かりが消える。証明書の名前・発行元・期限の区別もできない |
| 外部 API | Content の [external_document_response](../../../crates/content/src/external.rs#L130) と Authority の [external_api](../../../crates/authority/src/external.rs#L204) が一部の経路で JSON を標準エラーに出す | 利用者・委任・対象などの監査情報を含む。両方を結ぶ HTTP 要求 ID はない |
| 権限の変更 | [個人 API トークン](../../../crates/auth/src/external/management.rs#L110) と [OAuth](../../../crates/auth/src/oauth.rs#L86) に専用の監査出力がある | 通常のログインや全 API のアクセス記録にはならない |
| バックグラウンド処理 | [ハンドル回収](../../../crates/content/src/external/handles.rs#L113)、[画像の復旧](../../../crates/images/src/lib.rs#L100)・[削除](../../../crates/images/src/catalog.rs#L281) の一部が標準エラーに出る | エラー本文を直接表示する箇所があり、出力の粒度もまちまち |
| 文書処理 | [API エラー](../../../crates/documents/src/api.rs#L131)、[確定イベント](../../../crates/documents/src/hooks.rs#L57)、[再配送](../../../crates/documents/src/hooks/delivery.rs#L227) など計 12 か所に `tracing` の呼び出しがある | [Content](../../../crates/content/src/main.rs#L453)・[Authority](../../../crates/authority/src/main.rs#L81) ともイベントを受け取る subscriber や `log` の出力先を初期化していない。`RUST_LOG` の指定だけでは表示できない |
| 保存先 | 配備ルートに [`var/log/sousarc/<role>/`](../../../crates/layout/src/paths.rs#L66) を設け、[起動時に存在を検査](../../../crates/layout/src/runtime.rs#L160)する | ディレクトリの用意とログの書き込みは別。現行の[配備仕様](../../implement/deployment-layout.md#データと設定の分担)は標準エラーと journald を使う。自動でファイルに蓄積する処理は確認できない |

文書フックの `sousarc.trace.v1` は、文書更新を購読する処理の識別子。ログの出力先を登録する `tracing` の subscriber とは別の仕組みである。[配信処理](../../../crates/documents/src/hooks/delivery.rs#L226)はコールバックが成功すると待ち行列から項目を除く。**配信完了はログの保存を保証しない。** 後から出力を有効にしても、配信済みの項目は再出力されない。

現行版の起動診断は[プレビューの journal](../../implement/deploy.md#配備結果を確認する)または起動元が保存した標準エラーで確認する。

## 導入後の切り分け例

利用者から応答の問い合わせ ID を受け取り、まず Content の HTTP 応答を探す。以下は `GET /sousarcv3/api/v1/auth/options` を例にした調査案。公開する `X-SousARC-Upstream-Error` の値は現状の範囲に保ち、詳しい検証結果は運用ログに限る。

| ログに残る事実 | 運用者が次に調べる箇所 |
| --- | --- |
| Content が `404`、経路は `unmatched`、中継なし | 前段から届く配置パスと `content.public_url` の一致 |
| Content が `502`、中継失敗は `refused` | Authority の起動、待受、アドレスとポート |
| Content が `502`、サーバー証明書の名前不一致（コード案 `TLS_SERVER_NAME_MISMATCH`） | `content.authority_url` のホスト名または IP と Authority 証明書の SAN |
| Content が `502`、サーバー証明書の発行元を信頼できない | `content.authority_ca`、提示された証明書チェーン、中間証明書 |
| Authority が HTTP `503` を返し、Content が同じ状態を中継 | 同じ `trace_id` の Authority 側の処理と、認証・保存処理などの失敗分類 |
| 公開側の応答に ID がなく、Content に対応する記録も見つからない | 前段の応答差し替え、到達先、ログの収集・絞り込み・欠落を確認する。記録の欠落だけで未到達と断定しない |

接続時の TLS 検証で止まると、Authority は HTTP ヘッダーを読めない。二つのサーバーで時刻が近いという理由だけで記録を結び付けない。[参照を含む JSONL の例](events.md#example)に、Content だけで原因をたどれるケースを示した。

<a id="decisions"></a>
## 実装を始める前に決めること

| 論点 | 現時点の提案と未決事項 |
| --- | --- |
| 閲覧者と照会期間 | 通常の運用担当者、監査担当者、本人照合の権限を分ける。照会できる期間、退会後の扱い、過去の鍵を破棄する時期を決める |
| 保存を保証する操作 | アカウント・権限変更などのうち、監査記録が残らなければ操作を確定できないものを列挙する。鍵や保存先が使えないときの扱いも決める |
| ファイルの範囲 | 各 6 種類を基本案とし、両側の `access.log` と公開側の `conn_client.log` を追加提案とする。Content の監査系エラーを `error.log` に含める範囲を確定する |
| 保存量と配備 | 日次切替、種類別の保存期間、最大容量、同じ OS ユーザーで配備した場合の権限分離、更新後のログ維持を決める |

## 実装の進め方

1. **出力経路を監査する。** 既存の直接出力と、購読を始めると有効になるイベントを洗い出す。許可項目、エラーコード、識別子の型と漏洩テストを先に用意する。
2. **両サーバーで 1 件の要求を追えるようにする。** 共通の出力処理とローテーションを用意し、両入口、[中継の全 5 か所](verification.md#outbound)、TLS、DB、バックグラウンド処理に適用する。
3. **操作結果と監査記録を照合する。** Authority で仮名化と鍵交代を扱い、既存の監査出力を移行する。失敗、再試行、通信断、再起動時の保存保証を検証する。
4. **読み取り専用の閲覧ツールを配布する。** 共通の読込・検索処理を TUI から使い、[受入条件](verification.md#acceptance)を確認する。Web 運用コンソールは将来の検討範囲に残す。
