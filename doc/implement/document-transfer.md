# 文書のダウンロード・アップロード

この手順では編集と復元に必要な SSDF を転送する。式や参照を展開して配布するには [Markdown 一括出力](document-export.md) を使う。閲覧用の ZIP はアップロード対象外。

## 操作方法

1. 編集中の文書は保存しておく。ツリーの文書行か閲覧中の文書名を右クリックし、「ダウンロード」を選ぶ。キーボードでは Shift+F10、狭い画面では「⋯」からも開ける。
2. 必要なら「Workshop タグを含める」にチェックを入れ、ダウンロードする。送付する前に子孫 Page、画像原本、同梱するタグの内容と範囲を確認する。
3. 追加先で「アップロード」を選ぶ。WorkShop 直下への追加はツリーの余白か WorkShop のメニューを使う。ファイルを選択し、タグの範囲、ID の変更、競合、反映先を確認する。プレビュー段階では文書や画像を公開しない。
4. 「適用」で一括保存する。確認中に文書や画像が更新された場合は、再プレビューで最新の内容を確認する。通信が途切れて結果が不明な場合は同じダイアログの「適用」を再度押す。同じ要求の結果が返り、二重登録を防げる。
5. 手元で編集する場合はローカルの v0.3 にアップロードし、通常のエディターで編集・保存して再ダウンロードする。元の場所にアップロードすると両者の変更を比較できる。ファイルを開いて直接編集する専用エディターは含まない。

| 形式 | 収録内容 | アップロード先 |
| --- | --- | --- |
| `.sarcbook` | Book、全子孫 Page、全 Book タグ | WorkShop |
| `.sarcpage` | Page、全子孫 Page、使用中の Book タグ | Book または Page |
| `.sarctag` | Tag 1件。元の範囲は引き継がず追加先が決める | WorkShop または Book |

Book と Page の「Workshop タグを含める」は対象への付与と文書からの直接参照に限る。「Workshop タグを反映する」がオフなら同梱分を追加先の Book タグに変換し、オンなら WorkShop のタグとして扱う。どちらも初期値はオフ。依存する Global タグは UUID か一意の表示 ID で照合し、追加先の定義を読み取り専用で再利用する。一致しない場合は Book タグに変換する。収録範囲外のリンクはそのまま残す。文書を参照しているだけでその文書がファイルに含まれることはない。

ダウンロード時に、本文・概要・明示リンクの閲覧 URL が[現在の公開 URL](public-url.md)と一致し、収録対象の文書を一意に指す場合は、転送ファイル内で `sarcdoc:UUID` に変換する。別の配置や収録範囲外への URL はそのまま残す。追加先でコピーした文書を指す内部リンクには、新しい UUID を使う。[指定パスでの転送試験](../../crates/documents/src/tests_portable/body.rs#L119)

### 重複と競合

同じ親・同じ種類の文書を検索し、文書 UUID、来歴、表示 ID またはタイトルの順で候補を探す。複数の候補があればユーザーが選ぶ。自動で確定する処理はない。同名でも比較基準がない場合は「既存を保持」「アップロード側を採用」「別名で追加」から選ぶ。既存の文書を更新するときは追加先の UUID と表示 ID を維持する。新規追加で表示 ID が衝突した場合は `-2` 以降の空いた連番を付ける。

「マージ」は追加先に共通の比較基準が残っている場合に使える。片方だけが変更したブロックは自動で合わせ、双方が同じ段落を変えた場合は差分と「現在」「アップロード」「結果」を表示する。競合ごとに残す側を選ぶまで「適用」はできない。表は表全体、段落の装飾・ルビ・インライン画像は段落全体で選ぶ。親をまたぐ移動や削除でブロックの位置が一意に決まらない場合は本文構成をまとめて選ぶ。長い差分は強調表示を省略しても選んだ内容を切り詰めない。

子文書やタグごとに反映方法を選べる。「既存を保持」はその文書の内容とタグ付与を変えない。新しい子文書は個別に追加される。ファイルにない既存の子文書や付与は削除しない。プレビューでは未登録画像を代替テキストで表示する。

## 調査と設計

### v0.2 と現行 SSDF の比較

v0.2 の参照版は `e83d23b56a26c438b2436c1d40a625e4568b19c7`。同リポジトリの `crates/sousarc-transfer/src/model.rs:49–72` にある Book・Page の単位と拡張子、`crates/sousarc-workspace-merge/src/engine.rs:2988–3018` の来歴・名称による候補照合を参考にした。v0.3 の転送形式は独立した版を持つ。旧 ZIP と `.sarcdoc` の読み込みは非対応。

調査開始時の v0.3 は `a5f5f6c3c5e030ae536b7975b5aa969ee62dc5b7`。Graphify で転送処理に対応する既存ノードを特定できなかったため、保存と複製の実装を確認した。

| 情報 | 既存の保存場所と扱い |
| --- | --- |
| 本文、見出し、ノードキー、表、装飾、画像参照、明示リンク | [SSDF v9・v10](function-cells.md)、[v11](document-references.md)、[v12](table-functions.md)、[v13](reference-v13.md)、[v14](body-functions.md)、[v15](../research/v02-to-v03/v15.md) と [本文の圧縮](../../crates/ssdf/src/storage.rs#L20)を再利用。画像原本を別に収録し、画像・内部リンクの UUID を [本文中で再対応](../../crates/ssdf/src/document.rs#L906)させる。 |
| タイトル、種類、表示 ID、親、タグの範囲、要約、概要 | [Entry](../../crates/model/src/lib.rs#L61) と [EntryRow](../../crates/documents/src/catalog.rs#L140) から取り出す。転送ルートの親と全項目の WorkShop を外す。 |
| 保存済みの順序、付与と依存関係 | [可視の子孫](../../crates/documents/src/catalog.rs#L482)を親から先に格納し、配列内の出現順で兄弟順を表す。付与はタグ UUID の列にして [追加先の範囲](../../crates/documents/src/catalog.rs#L674)で再検証する。 |
| 版と履歴 | [有効な本文](../../crates/documents/src/catalog.rs#L371)だけを収録する。アカウント、セッション、削除済み文書、作業版の版番号、検索索引は持ち出さない。来歴と比較用 ID を別に付ける。 |

### 関数セルを含む本文

式に輸入・取寄を直接指定した場合は、転送プレビューに式の原文を表示する。同じ文書でも、独立した式はその場で計算する。通常セルの文中参照を読む式は従来どおり未解決と表示する。式の前にある「［輸入］」「［取寄］」を選ぶと、保存された指定を確認できる。入力先だけを変えた競合も、差分の表示上限内であれば両方の指定を比較できる。適用後は転送先で参照を解決して再計算する。

[関数セル](function-cells.md)は式と表の参照キーを保ち、転送先で再計算する。式の外部入力にも通常の輸入・取寄と同じ付け替え規則を適用する。同梱した文書の文字範囲は、コピー前に照合できたときだけ新しい文書に合わせて `basis` を更新する。転送ファイルの形式版は v1 のまま。新規追加・コピーと本文を変更する取り込みでは SSDF v10〜v15 を保存する。式言語2には v12 以上、部分参照には v13 以上、[本文関数や式言語3](body-functions.md)には v14 以上、式言語4には v15 を使い、計算結果や索引は転送しない。タイトルやタグだけの変更では既存の本文を保持し、本文の版番号だけの違いも変更と見なさない。

アップロードした本文が現在より古い形式のとき（v10 に対する v9、v11 に対する v9・v10、v12 に対する v9〜v11、v13 に対する v9〜v12、v14 に対する v9〜v13、v15 に対する v9〜v14）は **アップロード側を採用** を無効にする。プレビュー API もこの組み合わせの `replace` を HTTP 400（`invalid_document`）で拒否する。元の文書を残して取り込むには **別名で追加** を使う。共通の比較基準があればマージも選べる。

[文書参照](document-references.md)では輸出定義と参照の指定だけを転送する。展開した他文書の本文や画像を同梱しない。コピー対象に含まれる文書への参照は[新しい文書 UUID に付け替える](../../crates/ssdf/src/document/reference.rs#L249)。同じ文書内の輸出 ID・節アンカー・表キー・関数領域キー・出力キーは保つ。並べ替えと輸出名の変更は[独立して統合できる](../../crates/document-archive/src/merge/tests.rs#L734)。同じ関数ブロックの変更が競合したときは原文を比較する。対象外の文書の UUID はそのまま残し、転送先でも閲覧権限があるときだけ表示する。取り込み前のプレビューから参照先を取得しない。

文中の範囲を取寄するときの照合値は文書 UUID に依存する。転送前に同梱した原文と範囲の一致を確かめられたときだけ、[転送先の UUID と本文から照合値を作り直す](../../crates/documents/src/mutations/portable/preview.rs#L298)。元から失効していた取寄は、転送先で以前の原文を残したときや、コピーした文書を元の UUID に戻したときも再選択が必要になる。反映前に[マージ後の本文と転送元の指定を照合](../../crates/documents/src/mutations/portable/preview/ranges.rs#L57)する。転送先で別の範囲を選び直していた場合、その指定は上書きしない。[転送と再計算の試験](../../web/tests/e2e/document-transfer.spec.ts#L448) ・ [失効した範囲の試験](../../crates/documents/src/tests_portable/body.rs#L501)

### ライブラリと形式の選定

- [rmp-serde の名前付き MessagePack](https://docs.rs/rmp-serde/latest/rmp_serde/encode/fn.to_vec_named.html) をマニフェストに使い、各本文を既存の SSDF と同じ MessagePack ＋ Zstandard で独立して圧縮する。画像は原本バイト列を使う。[形式 v1](../../crates/document-archive/src/codec.rs#L1) の先頭46バイトに識別子、形式版、ルート種別、マニフェスト長と SHA-256 を置く。マニフェストに各データのオフセット、格納長、展開長、ハッシュを持たせる。ハッシュは破損検知用で、作成者の証明には使えない。
- [Rust の diffy](https://docs.rs/diffy/latest/diffy/fn.merge.html) は共通原文と二つの変更後テキストを比較できる。SSDF の段落・表・見出しの境界やキーの一意性を保つため、文書構造は [専用の三者マージ](../../crates/document-archive/src/merge.rs#L63) で扱い、競合の強調表示に [similar の書記素差分](https://docs.rs/similar/latest/similar/utils/fn.diff_graphemes.html) を使う。
- [ProseMirror のリベース](https://github.com/ProseMirror/website/blob/master/markdown/guide/transform.md#L138) は編集ステップと位置の対応に基づく。今回は環境間で編集操作を共有しないため、保存済み SSDF の永続キー、ブロック構造とハッシュを比較に使う。WYSIWYG 表示には既存の文書ビューを使用する。
- ダウンロードの [形式別処理](../../crates/documents/src/mutations/portable/download.rs#L51) は拡張子と書き出し方法を決める。Markdown などを追加する場合も、収集、権限確認、整合性検査、ファイル配信を共有できる。今回の対象は SSDF のみ。

### 収集から確定まで

[ダウンロード](../../crates/documents/src/mutations/portable/download.rs#L241)では所有者の可視ツリーから収集し、保存済みの版と原本の存在を照合してファイルを発行する。追加先では [受信](../../crates/documents/src/mutations/portable/upload.rs#L43)、[配置の確定](../../crates/documents/src/mutations/portable/preview/placement.rs#L179)、参照の置換、[比較と確認](../../crates/documents/src/mutations/portable/preview.rs#L64)の順に進める。全配置を先に決めるので、後に現れるタグや子ページにもリンクできる。画像は所有者とバイト列が一致したときだけ再利用する。

[確定処理](../../crates/documents/src/mutations/portable/apply.rs#L64)は確認済みのプランだけを受け付ける。[画像の容量確保と原本の準備](../../crates/images/src/catalog/transfer.rs#L301)を行い、文書、順序、版、付与、索引、画像の公開、変更通知、再送結果を同じ比較付きバッチで保存する。失敗時は準備した画像を回収する。ダウンロードや受け入れの際に、所有者・文書別に直近8件の比較基準を保持する。基準には過去の本文を保存しない。転送ファイルが指定する基準 ID は追加先の記録と照合する。

## ブラウザー API

公開 URL に `/api/v1` を付けた基点を使う。[指定パスで公開](public-url.md)する場合の例は `/apps/arc/api/v1`。認証済みセッション、同一 Origin、POST は X-SousARC-CSRF: 1。ファイル以外は JSON。以下の型で ? は省略可、Entry は reader/types.ts の型（未設定フィールドは null）。要求が不正なら400、権限なし403、不明・期限切れ404、版競合または容量不足409、上限超過413、旧形式415、同時処理や一時保管の上限429。失敗時は可能なら {error:string}。一時データは30分で期限切れ。

- POST /document-downloads {key:string,format:"ssdf",include_workshop_tags:boolean} → {id:string,filename:string,pages:number,tags:number,images:number,warnings:string[]}。`GET /document-downloads/{id}` で本人が1回だけ保存できる。保存前は同じ ID への `HEAD` でファイル名とバイト数を繰り返し確認できる。取得後は `GET`、`HEAD` ともに 404。
- POST /document-uploads に File そのものを application/octet-stream で送信。→ {id:string,root:Entry,pages:number,tags:number,images:number,workshop_tags:number,warnings:string[]}。拡張子は選択の補助で実体を検査する。
- POST /document-uploads/{id}/preview {workshop_key:string,target_key:string|null,reflect_workshop_tags:boolean,decisions:Decision[]}。WorkShop 直下なら target_key は null。設定変更ごとに再評価。応答 {plan_id:string|null,items:PreviewItem[],warnings:string[],images:number}。未解決なら plan_id は null。
- Decision = {source:string,target?:string,action:"keep"|"replace"|"copy"|"merge",title?:string,choices?:Record<string,"current"|"incoming">}。source は元文書 UUID、target は選択した候補 UUID。copy で別名新規追加。ID 衝突時はサーバーで連番を提案。merge は基準ありのときだけ選択可能。
- PreviewItem = {source:string,entry:Entry,action:"add"|"keep"|"replace"|"copy"|"merge"|"conflict",candidates:Entry[],can_merge:boolean,added_tags:string[],conflicts:Conflict[],current:Content|null,incoming:Content|null,result:Content|null}。entry は予定の配置。候補なしは add。新規追加は result のみに内容を入れる。added_tags は新たに付与するタグの追加先 UUID。候補が一つなら明示 target は省略可。変更のある候補の現在・入力・結果を表示し、候補複数なら先に選ぶ。未解決の競合は choices にキーを指定して再送する。
- Content = {title:string,short_summary:string|null,overview_markdown:string|null,body:EditableBody|null}（キー付き SSDF v9〜v15）。Conflict = {key:string,label:string,diff:{kind:"equal"|"delete"|"insert",text:string}[]}。diff は空の場合あり。プレビューは未登録画像を仮表示し、ファイル由来の画像 UUID を画像 API に送らない。
- POST /document-uploads/{id}/apply {plan_id:string,request_id:string} → {entry:Entry,count:number,changed:string[]}。成功時のルート、変更数、変更された文書 UUID。再送は同じ要求 ID。古いプランは409で再確認。POST /document-uploads/{id}/cancel は204。

## Rust 連携

- crates/document-archive/src/lib.rs の型を共有する。codec::write(out: &mut std::fs::File, archive: &Archive, max_document_bytes: usize) -> anyhow::Result<()> と codec::read(input: &mut std::fs::File, max_document_bytes: usize, max_image_bytes: usize) -> anyhow::Result<Archive>。ファイル先頭から処理する。root は entries[0]、全 entry.workshop は None、root と独立タグの parent は None。Book の Book タグだけ親を Book に設定。Page の依存タグはすべて parent 無し。タグの scope は元の値。本文なし可。文書と画像の UUID は v7。bases は発行した比較 ID と直近の受領元の基準 ID。来歴 lineage は最初の文書 UUID。文書と画像の合計1万件、ファイル・総展開量とも512 MiB。
- archive クレートの merge モジュールに上記 Content, Conflict 型（body は Option<Document>）、Base を定義する。Content は Debug + Clone + Serialize + Deserialize + PartialEq + Eq、Conflict は Debug + Clone + Serialize、Base は Debug + Clone + Serialize + Deserialize。pub fn baseline(content: &Content) -> anyhow::Result<Base>。pub fn resolve(base: &Base, current: &Content, incoming: &Content, choices: &std::collections::BTreeMap<String,String>) -> anyhow::Result<(Content, Vec<Conflict>)>。未解決は現在側を仮採用し、競合一覧は解決済みを含みキーが安定。選択のない項目を呼出元で未確定扱いにする。呼出側が文書と画像の UUID を配置先に変換した後に比較する。
- sousarc_images::ImageService に pub fn max_image_bytes(&self) -> usize、pub async fn archive_asset(&self, owner: Uuid, key: Uuid, batch: &mut Batch) -> anyhow::Result<Option<Asset>>、pub async fn plan_assets(&self, owner: Uuid, assets: &[Asset]) -> anyhow::Result<AssetPlan> を追加。Asset は sousarc_document_archive::Asset。AssetPlan は Debug + Clone + Send + Sync、pub keys: BTreeMap<Uuid,Uuid>（元→先）、pub warnings: Vec<String>。pub async fn stage_assets(&self, owner: Uuid, plan: &AssetPlan, used: &BTreeSet<Uuid>, batch: &mut Batch) -> anyhow::Result<StagedAssets> で used（適用対象の変換後 UUID）だけを登録または照合。DB 確定は呼出元。失敗時は pub async fn abort_assets(&self, staged: StagedAssets) -> anyhow::Result<()>、成功時は staged を drop。既存画像との対応は所有者と実バイトの一致を必須とする。
- Content 中継で POST /api/v1/document-uploads のみ512 MiB ストリーム。preview は最大 8 MiB、他の制御は既存上限。`/api/v1/document-downloads/{id}` の GET と HEAD だけで Content-Disposition を転送する。既存の外部 REST・MCP に公開しない。
