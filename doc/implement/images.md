# アカウント画像と SSDF v8

v0.3 の基点は a54f2d90b970b7cd3c1fcccc29381110ccac19a5。v0.2 e83d23b の画像制限、プレビューとファイルごとの再試行を参考にした。画像は本人のログインセッションに限定する。外部 API と MCP は SSDF の既存参照を維持できるが、画像の取得・管理・新たな参照の追加はできない。

## SSDF と表示

文書内の子なしブロックは次の形。通常のノード key と画像の UUIDv7 を区別する。

```json
{"type":"image","key":"A1b2C3d4E5A","image_key":"019b2a41-72c4-7000-8000-123456789abc","viewer_enabled":true,"alt":"スプライトの全身図","element_description":"北方の個体。","thumbnail":{"width":"320px","height":"20em"}}
```

- 画像は v8 以降。保存済みの v8 は維持する。節・引用・リスト項目・折りたたみ・囲み枠の子に置ける。同じ画像を複数回参照できる。
- alt は1行で半角換算60まで。element_description は200まで。いずれも文字列必須、空欄可。要素説明は画像下とビューワにキャプション表示する。本文検索、平文、外部 HTML・Markdown の出力にはこの2項目を使い、非公開URLを出力しない。
- thumbnail は任意。指定時は幅か高さの一方以上。各寸法は 0 より大きい 10 進数（整数部1～5桁、小数部は任意で1～3桁）と小文字 px か em。原本を縦横比を保って枠内に収める。未指定時は原寸を本文幅で制限。
- 削除済み参照は文書に残し、代替テキストとキャプションを表示。既存文書の再保存・復元・コピーは可能。画像名を再利用しても古い UUID には結び付けない。

## Web 画像 API

基点 /api/v1/images。Cookie 認証、変更は Origin と X-SousARC-CSRF ヘッダーを検査。名前と説明に既存の summary_units を使用する。返却型は web/src/images/types.ts に従う。エラーは JSON の error 文字列。invalid_request, invalid_image, too_large, quota_exceeded, duplicate_id, conflict, not_found, unavailable。

- GET 一覧は ImageList。新しい順、cursor と q（ID・表示名の部分一致）は任意。画像 UUID は key、created_at は Unix 秒、revision は文字列。GET /{key} で原本、GET /{key}/metadata で AccountImage。
- POST 登録は multipart/form-data。1件につき request_id（再送時に同一 UUID）、id（半角英数字と - _ の1～32文字、大文字小文字を区別し本人内で一意）、display_name（必須、1行60単位）、description（空可600単位）、file の5項目。成功は AccountImage。
- POST /{key}/metadata は JSON で id, display_name, description, revision を送り AccountImage を返す。POST /{key}/delete は JSON で revision を送り204。参照中でも確認後に削除可。削除時は window に CustomEvent('sousarc-image-deleted', {detail: key}) を送る。
- 構成は [images] active_storage = "local", default_user_quota_bytes = 268435456, max_upload_bytes = 33554432。 [images.storages.local] kind = "filesystem", root = "resources/images"。 S3 は kind = "s3", endpoint, region, bucket, prefix, access_key_env, secret_key_env。配信側は [images] max_upload_bytes だけ。設定相対で解決し、保存先識別子を各画像に保持する。

## 共通部品

- web/src/images/ImageLibrary.tsx の名前付き ImageLibrary は {onClose:()=>void,onSelect?:(image:AccountImage)=>void} を受け取る。単独のモーダル。onSelect がある場合は選択モード、アップロード後も選択できる。アカウントメニュー「画像管理」、タイトルは「画像管理」または「画像の選択」。
- 挿入タブ「画像」は ImageLibrary の選択後に「画像の設定」モーダルで Alt（画像名を初期値）、画像要素の説明、ビューワを利用（既定オン）、サムネイルを利用、幅、高さを編集。「挿入」で確定し、選択したブロックから再設定、差し替え、削除可能。
- web/src/images/ImageFigure.tsx の名前付き ImageFigure は {settings:ImageSettings} を受け取る閲覧部品。画像をクリック・Enter・Space で「画像ビューワ」を起動。編集中は選択優先。ウィンドウに合わせる、原寸、拡大、縮小、倍率、キャプションを用意。ホイールで拡縮、中クリックで全体表示に初期化、左クリックで拡大、右で縮小、左ドラッグで移動。
