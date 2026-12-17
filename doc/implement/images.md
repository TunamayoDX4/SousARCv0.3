# アカウント画像と SSDF v8

**利用者メニュー → 画像管理** で原本を登録し、**本文の「挿入」→「画像」** で何度でも使える。同じ原本を複数の文書で使っても、保存容量には1枚分だけを計上する。表示の大きさやキャプションは挿入箇所ごとに変えられる。

[保存先と容量の設定](config.md#画像の保存先と上限を変える) ・ [試験手順](run.md#画像挿入を試験する) ・ [検証記録](verification.md#画像挿入とssdf-v82026年12月17日)

## 画像を登録する

1. 「画像管理」から「画像をアップロード」を開く。ファイルを選択するか、点線の枠内にドロップする。挿入時の「画像の選択」からも登録できる。
2. プレビューと各欄の初期値を確認する。画像 ID はアカウント内で一意な、半角英数字と `-`、`_` の1〜32文字。大文字と小文字を区別する。画像名は必須で半角60・全角30文字まで。説明は任意で半角600・全角300文字まで。
3. 「アップロード」または「まとめてアップロード」を押す。途中で中止すると、残りのファイルは送られない。送信済みのファイルは登録が完了している場合がある。「再試行」は同じ要求 ID と内容で再送し、重複登録を防ぐ。

![ファイルの選択、使用量、プレビューと画像情報の入力欄](images/upload.png)

PNG・JPEG・GIF・WebP の**原本をそのまま保存**する。1ファイルの上限は既定32 MiB、アカウントの上限は既定256 MiB。画像に埋め込まれた撮影情報なども残る。公開用ディレクトリに原本を置かないこと。

「画像一覧に戻る」で登録済みの画像を検索できる。「編集」で画像 ID、画像名、説明を変更しても、本文が参照する画像 UUID は変わらない。**「削除する」は使用中の原本も削除する。** 文書側には Alt とキャプションが残る。同名の画像を再登録しても古い参照には結び付かない。

## 本文に挿入する

1. 本文にカーソルを置き、「挿入」タブの「画像」を押す。キーボードでは Alt を離してから I、5、1 の順に押す。
2. 画像 ID または画像名の一部で検索し、画像を確認して「選択」を押す。新たにアップロードした画像は完了欄からそのまま選択できる。

![画像の選択画面で月面の原本を確認](images/picker.png)

3. Alt の初期値は画像名。1行、半角60・全角30文字まで。「画像要素の説明」は半角200・全角100文字までで、画像の下とビューワに表示する。両欄とも空欄にできる。画像管理の「説明」は本文に自動転記しない。
4. ビューワの利用は既定オン。サムネイルを使う場合は、幅か高さの少なくとも一方を `120px`、`5em` のように指定する。原本の縦横比を保ち、指定した範囲と本文幅に収める。別の縮小ファイルは作らない。
5. 「挿入」を押して文書を保存する。設定のキャンセルは本文に影響しない。登録した原本はアカウントに残る。

![代替テキスト、キャプション、ビューワ、サムネイル幅の設定例](images/settings.png)

編集中は画像を選択し、右クリックまたは Shift+F10 で「画像の設定」「画像を差し替え」や削除を行う。差し替えではブロックのキーと表示設定を保持する。本文からブロックを削除しても原本は残る。文書の取り消し・やり直しの対象は本文の変更だけ。

## ビューワで拡大する

閲覧画面で画像をクリックするか、画像にフォーカスして Enter または Space を押す。最初は画像全体がウィンドウに収まる倍率で中央に表示される。

![画像ビューワで原本の全体とキャプションを表示](images/viewer.png)

| 操作 | 動作 |
| --- | --- |
| ホイールを上下に回す | ポインターの位置を中心に拡大・縮小 |
| 左クリック、右クリック | 左で拡大、右で縮小 |
| 左ボタンでドラッグ、矢印キー | はみ出した画像を移動 |
| ホイールクリック、0、「ウィンドウに合わせる」 | 表示位置と倍率を初期化して全体を中央に表示 |
| 1、「原寸」 | 100% で中央に表示 |
| +、− | 拡大・縮小 |
| Esc、閉じるボタン | 本文に戻る |

## SSDF と外部連携

`image` は子を持たないブロック。文書内のノード `key` と、アカウントの原本を指す `image_key`（UUIDv7）を分ける。[Rustの検証](../../crates/ssdf/src/document/image.rs#L16) ・ [Webの型](../../web/src/images/types.ts#L2)

```json
{
  "type": "image",
  "key": "A1b2C3d4E5A",
  "image_key": "019b2a41-72c4-7000-8000-123456789abc",
  "viewer_enabled": true,
  "alt": "クレーターが見える月面",
  "element_description": "観察に使用した月面の標本。",
  "thumbnail": { "width": "120px" }
}
```

- 初めて画像を含めて保存したときに `schema_version` を8にする。保存済みの v8 は、最後の画像ブロックを外した後も維持する。節・引用・リスト項目・折りたたみ・囲み枠に置ける。
- `alt` と `element_description` は文字列。`thumbnail` は任意で、指定時の `width` と `height` は正の10進数（整数部1〜5桁、任意の小数部1〜3桁）に小文字の `px` または `em` を付ける。
- [文書保存](../../crates/documents/src/mutations.rs#L698)では、既存の本文と比べて新たに現れた画像 UUID を検査する。本人の Web セッションから本人の登録済み画像を指定した場合に許可する。原本が削除された文書も参照を保ったまま再保存できる。
- 外部 API と MCP は SSDF 内の既存参照を保持できる。未参照の UUID の追加や原本の取得・管理はできない。検索と平文・Markdown・HTML 出力には Alt とキャプションを使い、認証付きの配信 URL を含めない。[外部出力](../../crates/ssdf/src/document/external/render.rs#L309) ・ [外部編集の試験](../../crates/documents/src/mutations/external_edit/tests.rs)

## Web 画像 API

[権威サーバー](../../crates/authority/src/main.rs#L372)が Web の認証済み利用者から所有者を決める。基点は `/api/v1/images`。変更要求は Origin と `X-SousARC-CSRF` ヘッダーを検査する。[ルーティングと入力処理](../../crates/images/src/api.rs#L22)

| 基点からの操作 | 入出力 |
| --- | --- |
| GET | 新しい順に最大50枚。任意の `q` は ID・画像名の部分一致、`cursor` は次のページの開始点。使用量・予約量・容量・1枚の上限をバイト単位で返す |
| POST | 1枚ごとに multipart/form-data で `request_id`、`id`、`display_name`、`description`、`file` を送る。201 と登録情報を返す |
| GET /{key} | 原本をストリームで返す。他人の画像や削除済みの画像には404を返す |
| GET /{key}/metadata | 画像の情報と更新版 `revision` を返す |
| POST /{key}/metadata | JSON で `revision`、`id`、`display_name`、`description` を送り、更新した情報を返す |
| POST /{key}/delete | JSON で `revision` を送り、成功時は204。編集中や閲覧中の同じウィンドウに削除を通知する |

入力不備は400、バイト上限超過は413、形式やデコードの不備は415。容量不足・ID 重複・版の競合には409を返す。形式を宣言するだけでは登録できない。画像の先頭・構造・デコード結果を確認する。[画像の検証](../../crates/images/src/validate.rs#L12)で一辺16,384 px、4,000万画素までに制限し、アニメーションには512フレーム、合計1億6,000万画素の上限も設ける。16ビットのアニメーションPNGは現行のデコーダーでは扱えない。

## 保存処理と障害時の扱い

[画像台帳](../../crates/images/src/catalog.rs#L99)は既存のストアを通して Fjall と PostgreSQL の両方で動作する。画像情報、保存先名、利用量、要求の記録、未完了の処理を DB に置く。原本のパスは保存先のルートまたは接頭辞に所有者 UUID と画像 UUID を続ける。

1. 画像 ID と実バイト数を同じ更新で予約する。使用済みと予約中の合計で判定するため、並行した登録でも上限を超えない。上限の決定は [Service::quota](../../crates/images/src/lib.rs#L97) に集約し、現時点では全員に同じ設定値を使う。
2. DB のトランザクションを閉じてから原本を保存し、確定時に予約を使用量へ移す。要求 ID と内容が一致する再試行は既存の結果を返す。
3. 削除では一覧と配信から先に外し、原本の削除後に使用量と ID を解放する。ストレージ障害などで中断した削除や、期限が1時間を過ぎた未完了の登録は、起動時と以後60秒ごとに回収を試みる。[回収処理](../../crates/images/src/catalog.rs#L355)

## v0.2 とライブラリの調査結果

参照した SousARC v0.2 は `e83d23b56a26c438b2436c1d40a625e4568b19c7`。`crates/sousarc-asset-service/src/lib.rs` の対応4形式、`sousarc-static-doc/portal/markdown-image-upload.js` の複数選択・プレビュー・ファイル別の進行管理と再試行、`sousarc-static-doc/portal/main.js` のサムネイル寸法入力を引き継いだ。v0.2 の GIF 以外に対する長辺1,920 px の縮小は行わず、原寸表示と実バイト数の計上に原本を使う。

| 参照した資料 | v0.3 での適用箇所 |
| --- | --- |
| [React の Effect と後処理](https://react.dev/reference/react/useEffect) | [アップロード](../../web/src/images/ImageUpload.tsx#L24)でプレビュー URL を解放し、[ビューワ](../../web/src/images/ImageViewer.tsx#L81)でホイール監視と寸法監視を終了する |
| [Axum Multipart](https://docs.rs/axum/latest/axum/extract/struct.Multipart.html) と [Field](https://docs.rs/axum/latest/axum/extract/multipart/struct.Field.html) | [配信側](../../crates/content/src/main.rs#L215)では画像の登録経路だけ別の上限で中継し、権威側で各フィールドを分割して読み取る |
| [Fjall の書き込みトランザクション](https://docs.rs/fjall/latest/fjall/struct.SingleWriterTxDatabase.html) と [SQLx の Transaction](https://docs.rs/sqlx/0.8.6/sqlx/struct.Transaction.html) | 予約と確定に既存の条件付き一括更新を使用する。[Fjall](../../crates/fjall/src/lib.rs#L242) ・ [PostgreSQL](../../crates/postgres/src/lib.rs#L326) |
| [object_store の PutMode](https://docs.rs/object_store/0.12.5/object_store/enum.PutMode.html) | [ローカルと S3 の共通処理](../../crates/images/src/storage.rs#L142)では新規作成を指定し、既存の原本への上書きを防ぐ |
