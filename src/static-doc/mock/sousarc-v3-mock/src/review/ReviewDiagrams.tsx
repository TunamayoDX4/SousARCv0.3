export default function ReviewDiagrams() {
  return (
    <section id="diagrams" className="review-section" tabIndex={-1} aria-labelledby="diagrams-title">
      <h2 id="diagrams-title">責務と判断のつながり</h2>
      <p>試作時にどの担当が条件を合わせるか、どの判断から進めるかを示す提案です。</p>
      <figure className="review-figure">
        <h3>GUIと文書処理、Web・Nativeの接続</h3>
        <p className="review-diagram-hint">図が収まらない場合は、左右にスクロールして読めます。</p>
        <div className="review-diagram-scroll" tabIndex={0} role="region" aria-label="責務図（幅が足りない場合は横にスクロールできます）">
          <svg viewBox="0 0 720 400" role="img" aria-labelledby="responsibility-title" aria-describedby="responsibility-desc">
            <title id="responsibility-title">責務分離の推奨境界</title>
            <desc id="responsibility-desc">TypeScriptのGUIで選択・入力・表示を扱い、RustとWASMによる文書処理との間で操作要求と結果の契約を決める案です。文書処理からWebとNativeそれぞれの接続境界へ分け、ブラウザーの制約とTauri IPCの許可を整理します。これは実装済み構成を示す図ではありません。</desc>
            <defs><marker id="responsibility-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" /></marker></defs>
            <rect x="20" y="15" width="680" height="78" rx="8" />
            <text x="360" y="47" className="review-diagram-label">GUI（TypeScript）</text>
            <text x="360" y="75">選択・入力・表示・利用者への通知</text>
            <path className="review-diagram-edge" d="M360 96 V147" markerEnd="url(#responsibility-arrow)" />
            <text x="515" y="127">操作要求・結果・エラーの契約</text>
            <rect x="20" y="155" width="680" height="78" rx="8" />
            <text x="360" y="187" className="review-diagram-label">文書処理（Rust / WASM）</text>
            <text x="360" y="215">SSDFの検証・変換と、GUIとの値の受け渡しを調査</text>
            <path className="review-diagram-edge" d="M360 236 V265 H185 V297 M360 265 H535 V297" markerEnd="url(#responsibility-arrow)" />
            <rect x="20" y="305" width="330" height="78" rx="8" />
            <text x="185" y="337" className="review-diagram-label">Webの接続境界</text>
            <text x="185" y="365">ブラウザーの制約を整理</text>
            <rect x="370" y="305" width="330" height="78" rx="8" />
            <text x="535" y="337" className="review-diagram-label">Nativeの接続境界</text>
            <text x="535" y="365">Tauri IPCと利用者権限を整理</text>
          </svg>
        </div>
        <figcaption>矢印は、契約を合わせる相手を示します。採用する実行経路は未決定です。根拠となる調査：<a href="#platform-api-ts-wasm-contract">TSとRust/WASMの契約</a>、<a href="#document-editing-prosemirror-adapter">編集差分の反映</a>、<a href="#platform-api-web-native-routing">Web・Nativeの経路</a>。</figcaption>
      </figure>
      <figure className="review-figure">
        <h3>閲覧・保存の条件を決める順序</h3>
        <p className="review-diagram-hint">図が収まらない場合は、左右にスクロールして読めます。</p>
        <div className="review-diagram-scroll" tabIndex={0} role="region" aria-label="判断依存関係図（幅が足りない場合は横にスクロールできます）">
          <svg viewBox="0 0 720 380" role="img" aria-labelledby="decision-title" aria-describedby="decision-desc">
            <title id="decision-title">判断を進める順序の提案</title>
            <desc id="decision-desc">原典が定める文書の所属を基に、公開・閲覧・認証の条件と、文書・編集・保存の単位を並行して検討し、その両方をAPI契約とGUIの受入条件へ反映する提案です。</desc>
            <defs><marker id="decision-arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse"><path d="M 0 0 L 10 5 L 0 10 z" /></marker></defs>
            <rect x="130" y="15" width="460" height="70" rx="8" />
            <text x="360" y="45" className="review-diagram-label">原典にある文書の所属</text>
            <text x="360" y="71">User・WorkShop・Book・Page・Tag</text>
            <path className="review-diagram-edge" d="M360 88 V116 H185 V151 M360 116 H535 V151" markerEnd="url(#decision-arrow)" />
            <rect x="20" y="160" width="330" height="75" rx="8" />
            <text x="185" y="190" className="review-diagram-label">公開・閲覧・認証の条件</text>
            <text x="185" y="218">誰が何を取得・操作できるか</text>
            <rect x="370" y="160" width="330" height="75" rx="8" />
            <text x="535" y="190" className="review-diagram-label">文書・編集・保存の単位</text>
            <text x="535" y="218">何を保存し、いつ確定するか</text>
            <path className="review-diagram-edge" d="M185 238 V268 H360 V296 M535 238 V268 H360" markerEnd="url(#decision-arrow)" />
            <rect x="130" y="305" width="460" height="60" rx="8" />
            <text x="360" y="342" className="review-diagram-label">APIの契約・GUIの受入条件へ反映</text>
          </svg>
        </div>
        <figcaption>原典にある<a href="#review-changes">Tagの範囲と旧BookShelfの扱い</a>を出発点に、<a href="#feature-gui-ownership">閲覧の条件</a>と<a href="#document-editing-save-lifecycle">保存の開始と完了</a>を決め、<a href="#feature-platform-api">APIの入出力</a>へ反映します。</figcaption>
      </figure>
    </section>
  )
}
