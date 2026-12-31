# 利用者の照会と機密情報の保護

> 以下は仮名化と照会の先行調査です。原本の読取権限がある人には仮名と鍵世代も見えます。本人照会は Authority の独立承認を要します。 [現行の運用手順](../../implement/logging.md#view) を参照してください。
>
> 初期の実装分担は [ログ仕様の該当章](spec/audit.md) と [担当別指示](spec/work.md) に記録しています。

[サーバーログの設計案](README.md)では、利用者が知らせた問い合わせ ID と発生時刻から 1 回の処理を調べる。アカウント単位の履歴が必要な場合に限り、権限を持つ担当者が Authority の監査記録を照合する。問い合わせ ID は本人確認や閲覧許可の根拠には使わない。

<a id="keys"></a>
## Authority で利用者を仮名化する

[登録処理](../../../crates/auth/src/flows.rs#L387)では、内部識別子 `User.key` に UUID v7、`User.id` に利用者が入力したログイン ID、`User.display_name` に表示名を設定する。**仮名化の対象は `User.key`** とする。

1. Authority でログ専用の秘密鍵を安全な乱数から 32 バイト生成する。ログ、バックアップ用のログ一式、Content、閲覧ツールに鍵を渡さない。認証や署名に使う既存の鍵と分ける。
2. UUID の入力表現を統一して [BLAKE3 の `keyed_hash`](https://docs.rs/blake3/1.8.9/blake3/fn.keyed_hash.html) で仮名を作る。本人を確認でき、照合が必要な監査イベントだけに `actor_hash` と公開可能な鍵世代 `key_id` を組で記録する。ログイン前の入力値から本人を推定しない。
3. 鍵は定期的に交代させ、緊急交代も可能にする。**30 日は初期値の案**。交代日時、旧・新世代、理由の分類、成否を監査対象にし、鍵本体や新旧の仮名の対応表は残さない。交代失敗時にも UUID 原文や鍵なしハッシュに切り替えない。
4. 本人照会では、権限を確認した上で対象期間の鍵世代ごとに仮名を計算し、該当する監査記録を検索する。期間を限って旧鍵を保管し、照合が不要になった世代を破棄する。鍵の読込失敗時に継続できる操作と停止する操作を定める。

これは仮名化であり、同じ世代の仮名を使う記録は相互に関連付けられる。UUID の一覧だけでは鍵付きの仮名を再計算できないが、鍵や照合権限まで流出すると本人に結び付くおそれがある。時刻や操作の組み合わせも必要最小限に絞る。[鍵の保管・交代の考え方](https://cheatsheetseries.owasp.org/cheatsheets/Cryptographic_Storage_Cheat_Sheet.html#key-lifetimes-and-rotation)

[現行の利用者検索](../../../crates/auth/src/lib.rs#L174)はログイン ID から登録中のアカウントを読む。退会後に元の UUID を復元できなければ、旧鍵があっても利用者単位の照合はできない。照会のためだけに恒久的な対応表を作らず、問い合わせ ID で対応できる範囲と削除後の保証を決める。

<a id="outcomes"></a>
## 操作結果を確定する場所

Authority は本人確認や状態変更の最終結果を記録する。Content は受付、中継、応答について自身が観測した事実を記録する。例えば Authority がセッションを作成した後で応答が途切れた場合、認証は Authority で `success`、Content から見た認証結果は `unknown`、中継自体は `failure` となる。[関連 ID](events.md) で照合し、同じ認証を二重に数えない。

| `outcome` | 意味 | 例 |
| --- | --- | --- |
| `success` | 対象の操作が完了 | 認証器の追加が確定 |
| `denied` | 認証や認可の規則による拒否 | 証明の検証に失敗 |
| `failure` | システムの障害で処理不能 | 認証に必要な DB の読み込みに失敗 |
| `unknown` | 当該サーバーからは結果を確認できない | 上流の応答が途切れた |

HTTP 状態や DB 書き込みの成否だけから操作結果を推定しない。次の例を受入試験に含める。

- [認証の失敗](../../../crates/auth/src/challenges.rs#L611)でも、チャレンジを消費する書き込みは成功する。競合による内部の再試行ごとに監査結果を増やさない。
- [復旧メールの受付](../../../crates/auth/src/flows.rs#L650)は一致しない場合も送信した場合も 202 を返す。一般のログにアカウントの有無や宛先を残さない。
- [OAuth の再使用検出](../../../crates/auth/src/oauth/tokens.rs#L414)では、権限の失効に成功した後で更新要求を拒否する。二つの操作を区別する。

初期の対象は[既存の認証経路](../../../crates/auth/src/router.rs#L332)、[認証器の追加・復旧時の置換](../../../crates/auth/src/challenges.rs#L659)、個人 API トークン（PAT）と OAuth の権限操作。現行の[プロフィール更新](../../../crates/auth/src/flows.rs#L793)は表示名の変更。アカウント削除、ログイン ID 変更、認証器の個別削除は、対象機能の追加時にイベントを定義する。

## 現行出力で見直す箇所

以下はソース調査で確認した例。未加工のエラーに常に機密情報が入るとは限らない。全経路の監査と漏洩テストは実装時に行う。

| 経路 | 確認した内容 |
| --- | --- |
| [Authority の例外](../../../crates/authority/src/main.rs#L117)と[管理コマンド](../../../crates/authority/src/main.rs#L307) | 未分類の例外を `Debug` で標準エラーに出す。初期文書の作成・索引更新ではログイン ID が標準出力に出る |
| [Content](../../../crates/content/src/external.rs#L147)・[Authority](../../../crates/authority/src/external.rs#L265) の外部 API | 標準エラーの監査 JSON に利用者と委任の識別子が含まれる。Authority では対象や文書も含む |
| [PAT](../../../crates/auth/src/external/management.rs#L110)・[OAuth](../../../crates/auth/src/oauth.rs#L93) | 利用者、委任、対象が出る。既存の監査目的を保ち、出力項目を移行する |
| [文書フック](../../../crates/documents/src/hooks.rs#L62)と[配送失敗](../../../crates/documents/src/hooks/delivery.rs#L95) | `tracing` の購読を始めると、所有者、工房、文書や[所有者・文書を含む DB キー](../../../crates/documents/src/hooks.rs#L115)を出し得る。`%key` は `Display` でも値をそのまま渡す |
| [文書 API](../../../crates/documents/src/api.rs#L133)、[画像回収](../../../crates/images/src/catalog.rs#L389)、[ハンドル整理](../../../crates/content/src/external/handles.rs#L113) | 未加工のエラーを渡す箇所がある。出力前に固定の原因分類へ変換する |

## 許可した情報だけを出力する

**ログ、標準出力、標準エラー、journal への転送、初期化前や出力障害時の代替経路に、同じ禁止項目を適用する。** `DEBUG` や `TRACE` に切り替えても緩和しない。

- 利用者や文書などの UUID 原文、ログイン ID、表示名、メールアドレス、委任 ID、相手の IP アドレス。
- Cookie、セッション、Authorization、CSRF、OAuth のコード・state・トークン、PAT、認証器の情報、復旧コード、秘密鍵。
- 要求・応答本文、動的なパス、クエリ、検索語、ファイル名、SQL 本文とバインド値、[DB キー](../../../crates/auth/src/records.rs#L27)、接続文字列、証明書の SAN、未加工の例外。

ログ専用の型に、固定の操作名、結果、原因コード、時間、件数、[ログ専用 ID](events.md) などを明示して移す。`User` をそのまま出力対象にしない。[共通の型](../../../crates/model/src/lib.rs#L28)にログ対策の `#[serde(skip)]` を追加すると、[API 応答](../../../crates/auth/src/router.rs#L338)や[アカウントの保存](../../../crates/auth/src/records.rs#L49)にも影響する。

| 出力先 | 実装上の注意 |
| --- | --- |
| JSONL | 専用型から [`Serialize`](https://serde.rs/impl-serialize.html) を導出し、複雑な場合は手動実装で許可項目を列挙する。Serde の [`Visitor`](https://serde.rs/impl-deserialize.html) は読み込み側で使う |
| 平文 | 安全な診断型だけに `Display` を実装し、固定の説明と確認手順を出す。汎用エラーの `Display`、`Debug`、例外の原因列を直接渡さない |
| `tracing` | [`#[instrument(skip_all)]`](https://docs.rs/tracing/0.1.44/tracing/attr.instrument.html) と明示項目を基本にし、戻り値・エラーも自動記録しない。[`tracing::field::Visit`](https://docs.rs/tracing/0.1.44/tracing/field/trait.Visit.html) で受け取るイベントや親スパンの項目も検査する。出力元の絞り込みだけでは値を保護できない |

[OWASP の記録除外指針](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html#data-to-exclude)と[実プロセスでの受入条件](verification.md#acceptance)を基に、通常時、拒否時、障害時とパニック時の各経路を検証する。
