# 文書のダウンロード・アップロード

v0.3 a5f5f6c3c5e030ae536b7975b5aa969ee62dc5b7、v0.2 e83d23b56a26c438b2436c1d40a625e4568b19c7 と SousARC 原典「SSDF」を調査した。v0.2 の crates/sousarc-transfer/src/model.rs:49 の拡張子、crates/sousarc-workspace-merge/src/engine.rs:2988 の来歴と名称の候補照合、確認後の一括適用を引き継ぐ。旧 ZIP、.sarcdoc は非対応。作業版と原本を切り替える既存カタログに任意の版の履歴はない。転送時に所有者と文書ごとに直近8基準の構造とハッシュを残す。過去の本文や編集操作履歴は記録しない。

## 利用範囲

Web 本体の WorkShop ツリーと閲覧画面から操作する。保存済みの Book と全子孫 Page と全 Book タグは .sarcbook に、Page と全子孫と使用中の Book タグは .sarcpage に、Tag 単独は .sarctag に収める。ファイルの追加先は順に WorkShop、Book または Page、WorkShop または Book。単独タグの範囲は追加先が決める。Book と Page の「Workshop タグを含める」は対象の付与・直接参照分のみ、オフなら収録しない。「Workshop タグを反映する」がオフのときは同梱分を Book タグに変換。両チェックの初期値はオフ。Global タグは同じ定義を優先して再利用し、なければ Book タグに変換する。画像原本は同梱して追加先のアカウントに登録する。内部リンクと画像キーを再対応させる。未収録の既存子文書・タグ付与は削除しない。

## ブラウザー API

/api/v1 配下。認証済みセッション、同一 Origin、POST は X-SousARC-CSRF: 1。ファイル以外は JSON。以下の型で ? は省略可、Entry は reader/types.ts の型（未設定フィールドは null）。要求が不正なら400、権限なし403、不明・期限切れ404、版競合または容量不足409、上限超過413、旧形式415。失敗時は可能なら {error:string}。一時データは30分で期限切れ。

- POST /document-downloads {key:string,format:"ssdf",include_workshop_tags:boolean} → {id:string,filename:string,pages:number,tags:number,images:number,warnings:string[]}。GET /document-downloads/{id} で attachment を保存。
- POST /document-uploads に File そのものを application/octet-stream で送信。→ {id:string,root:Entry,pages:number,tags:number,images:number,workshop_tags:number,warnings:string[]}。拡張子は選択の補助で実体を検査する。
- POST /document-uploads/{id}/preview {workshop_key:string,target_key:string|null,reflect_workshop_tags:boolean,decisions:Decision[]}。WorkShop 直下なら target_key は null。設定変更ごとに再評価。応答 {plan_id:string|null,items:PreviewItem[],warnings:string[],images:number}。未解決なら plan_id は null。
- Decision = {source:string,target?:string,action:"keep"|"replace"|"copy"|"merge",title?:string,choices?:Record<string,"current"|"incoming">}。source は元文書 UUID、target は選択した候補 UUID。copy で別名新規追加。ID 衝突時はサーバーで連番を提案。merge は基準ありのときだけ選択可能。
- PreviewItem = {source:string,entry:Entry,action:"add"|"keep"|"replace"|"copy"|"merge"|"conflict",candidates:Entry[],can_merge:boolean,conflicts:Conflict[],current:Content|null,incoming:Content|null,result:Content|null}。entry は予定の配置。候補なしは add。候補が一つなら明示 target は省略可。変更のある候補の現在・入力・結果を表示し、候補複数なら先に選ぶ。未解決の競合は choices にキーを指定して再送する。
- Content = {title:string,short_summary:string|null,overview_markdown:string|null,body:EditableBody|null}（キー付き SSDF v9）。Conflict = {key:string,label:string,diff:{kind:"equal"|"delete"|"insert",text:string}[]}。diff は空の場合あり。プレビューは未登録画像を仮表示し、ファイル由来の画像 UUID を画像 API に送らない。
- POST /document-uploads/{id}/apply {plan_id:string,request_id:string} → {entry:Entry,count:number,changed:string[]}。成功時のルート、変更数、変更された文書 UUID。再送は同じ要求 ID。古いプランは409で再確認。POST /document-uploads/{id}/cancel は204。

## Rust 連携

- crates/document-archive/src/lib.rs の型を共有する。codec::write(out: &mut std::fs::File, archive: &Archive, max_document_bytes: usize) -> anyhow::Result<()> と codec::read(input: &mut std::fs::File, max_document_bytes: usize, max_image_bytes: usize) -> anyhow::Result<Archive>。ファイル先頭から処理する。root は entries[0]、全 entry.workshop は None、root と独立タグの parent は None。Book の Book タグだけ親を Book に設定。Page の依存タグはすべて parent 無し。タグの scope は元の値。本文なし可。文書と画像の UUID は v7。bases は発行した比較 ID と直近の受領元の基準 ID。来歴 lineage は最初の文書 UUID。件数1万、ファイル・総展開量とも512 MiB。
- archive クレートの merge モジュールに上記 Content, Conflict 型（body は Option<Document>）、Base を定義する。Content は Debug + Clone + Serialize + Deserialize + PartialEq + Eq、Conflict は Debug + Clone + Serialize、Base は Debug + Clone + Serialize + Deserialize。pub fn baseline(content: &Content) -> anyhow::Result<Base>。pub fn resolve(base: &Base, current: &Content, incoming: &Content, choices: &std::collections::BTreeMap<String,String>) -> anyhow::Result<(Content, Vec<Conflict>)>。未解決は現在側を仮採用し、競合一覧は解決済みを含みキーが安定。選択のない項目を呼出元で未確定扱いにする。呼出側が文書と画像の UUID を配置先に変換した後に比較する。
- sousarc_images::ImageService に pub fn max_image_bytes(&self) -> usize、pub async fn archive_asset(&self, owner: Uuid, key: Uuid, batch: &mut Batch) -> anyhow::Result<Option<Asset>>、pub async fn plan_assets(&self, owner: Uuid, assets: &[Asset]) -> anyhow::Result<AssetPlan> を追加。Asset は sousarc_document_archive::Asset。AssetPlan は Debug + Clone + Send + Sync、pub keys: BTreeMap<Uuid,Uuid>（元→先）、pub warnings: Vec<String>。pub async fn stage_assets(&self, owner: Uuid, plan: &AssetPlan, used: &BTreeSet<Uuid>, batch: &mut Batch) -> anyhow::Result<StagedAssets> で used（適用対象の変換後 UUID）だけを登録または照合。DB 確定は呼出元。失敗時は pub async fn abort_assets(&self, staged: StagedAssets) -> anyhow::Result<()>、成功時は staged を drop。既存画像との対応は所有者と実バイトの一致を必須とする。
- Content 中継で POST /api/v1/document-uploads のみ512 MiB ストリーム。preview は最大 8 MiB、他の制御は既存上限。GET /api/v1/document-downloads/{id} のみ Content-Disposition を透過。既存の外部 REST・MCP に公開しない。
