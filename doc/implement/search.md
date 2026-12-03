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

起点から候補へたどる関係に重みを指定できる。context.weights の省略時は {"parent":10,"child":5,"tag":3,"link":1}。各項目は0〜10の整数で、省略した項目には既定値を使う。親をたどる向きと子をたどる向きを区別する。付与タグと内部リンクは双方からたどれる。本文・概要のリンク要素から内部リンクを取得する。関係は同じ認可済み検索集合内に限定し、範囲外の文書や仮想ノードを経由しない。

1辺の係数は 0.8 × 重み / 10。重み0はその種類の辺を無効にする。経路の強さは各辺の係数の積で、起点自身は1、到達不能は0。全経路で積が最大のものを採用する。同じ強さなら少ない辺数を優先する。この定義は、各辺の費用を係数の負の対数とした最短距離に相当する。既定設定では親2段は0.64、直接の文書リンクは0.08。循環を回っても加点は増えない。

一致点 × max(0.20 × アンカーからの強さ, 0.10 × 全アクティブ文書からの最大の強さ) を加算する。閲覧・編集で同じ文書を重複して開いても加点は1回。起点だけでは新たなヒットを作らない。起点が無い要求では通常の順位を返す。候補の種類・フィールドを絞り込んでも同じ範囲の閲覧可能な中間文書は経路に使える。並び順と件数制限の前に加点する。explain 時の proximity には anchor_distance、active_distance（最強経路の辺数、未到達はnull）、anchor_strength、active_strength および bonus（実際の加点）を返す。Bookスナップショットの各文書は links と tags に認可済みの対象キーを分けて保持する。
