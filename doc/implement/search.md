# 汎用検索の契約

ヘッダの検索窓とMCPは同じ認可済み文書集合を検索する。Book内では、全件取得済みで同じ可視版を確認できる場合に同じ検索コアをWorkerで使う。

## 通信と結果

新規APIの要求・応答にはJSONを使う。POST /api/v1/search の要求は query（文字列、複数語はAND）、workshop と book（省略またはnullのUUID）、preprocess（whitespace、identity、lines、lindera）、methods（方式名をキー、重みを値とするオブジェクト）、fields・kinds（文字列配列）、sort（relevance または tree）、limit、explain を受け付ける。methods省略時は exact、prefix、partial。条件式は任意の condition で term、and、or、not のうち1つをキーにする。例は {"and":[{"term":"交換札"},{"not":{"term":"廃止"}}]}。未指定のqueryは空文字とし、conditionと空でないqueryを同時指定したら拒否する。スコアとフィールド内のUTF-8範囲は文書の閲覧版に対応させる。応答は {hits, incomplete}。各ヒットは既存Hitの entry、field、anchor、snippet に score と任意の evidence を加えたもの。workshopもbookも省略した横断検索は空白分割と文字列3方式のみ。旧GETは従来のMessagePack Hit配列、正規化前方一致、節とツリー順を維持する。

GET /api/v1/search/capabilities は同名のworkshop/bookクエリを取り、{methods: string[], preprocess: string[], dictionary: null | {name, fingerprint}} を返す。Book単位の GET /api/v1/search/books/{book}/snapshot は {revision,documents} を返す。GET /api/v1/search/books/{book}/revision は {revision} を返す。revisionは利用者、可視集合、所有者・Globalの版、解析設定に依存する不透明な値。期限切れの閲覧セッションや対象外のBookでは内容を返さない。検索予算で走査が打ち切られた場合は incomplete で明示する。全Bookの転送が予算を超える場合は413。

## コアの境界

sousarc-search (crates/search) は HTTP・DB から独立する。公開型 SearchRequest、SearchDocument、Fragment、SearchResponse と、run(&SearchRequest, &[SearchDocument], Option<&dyn Analyzer>) -> Result<SearchResponse,String> を提供する。SearchDocument のフィールドは entry: sousarc_model::Entry、fragments: Vec<Fragment>、snippet: String（要約→概要、どちらもなければ空）。Fragment は field: String、anchor: Option<String>、text: String。文書配列順がツリー順。フィールド名は title、id、summary、overview、heading、body。前処理は原文位置と分割前の断片を保持する。Analyzer は fn analyze(&self, text: &str) -> Result<Vec<Token>,String>。Token は surface: String、base_form: Option<String>、reading: Option<String>、part_of_speech: Option<String>、start: usize、end: usize。辞書識別子はデプロイ側が保持する。検索方式は exact、prefix、partial、regex、distance、bm25、vector。vectorの提供方式は能力照会と説明に明記する。

GET互換用は共有の前方一致・節選択ルールを既存の範囲索引に適用する。MCPには認証セッションに結び付けたBook限定の委任を用い、利用者入力から所有者を決めない。コンテンツキャッシュは毎回権威へ認可・版の照合を行う。

## 文書間の距離

要求の任意項目 context は {active_documents: [UUID], anchor_page: UUID}。各ペインに表示中の閲覧・編集文書をアクティブ文書とし、検索開始時に固定する。詳細検索は任意の起点を選択できる。編集のタグ検索は編集元を anchor_page とする。

認可済み・同一検索範囲の文書で、親子、同一WorkShop配下のルート同士（WorkShopを1ノードとする）、付与済みタグ、本文・概要の内部リンクを双方向の辺とする。外部リンクや範囲外文書を経由しない。入力元が不可視・欠落なら寄与はゼロ。アンカー距離 a と最寄りのアクティブ文書からの距離 d について、得点 = 一致点 × (1 + max(0.20/(1+a), 0.10/(1+d)))。未到達の項はゼロとする。同じ文書が複数ペインや両種の起点にあっても重複加点しない。関連度順の上位件数を選ぶ前に計算する。explain時の proximity に anchor_distance、active_distance、bonus（実際の加算点）を返す。起点指定だけでヒットを作らない。Bookのスナップショットは SearchDocument.links に認可済みのリンク・付与タグの対象キーだけを含める。
