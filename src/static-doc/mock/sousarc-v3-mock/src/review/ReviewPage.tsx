import { useEffect, useRef, useState } from 'react'
import { previousAnchors, reviews } from './data.ts'
import { countKinds, entriesOf, filterEntries, formatDate, kindLabels, researchId } from './model.ts'
import type { FindingKind } from './schema.ts'
import FindingDetail from './FindingDetail.tsx'
import ReviewDiagrams from './ReviewDiagrams.tsx'

const allEntries = entriesOf(reviews)
const totals = countKinds(allEntries)
const kinds = Object.keys(kindLabels) as FindingKind[]
const clearFilter = { featureId: '', kind: '', query: '' }
const sousarcSources = reviews.flatMap((review) => review.sources.filter((source) => source.kind === 'sousarc'))
const sousarcPages = new Set(sousarcSources.map((source) => source.itemId)).size
const sourceStates = [...new Set(sousarcSources.map((source) => source.status ?? '記録なし'))]
const lastChecked = reviews.map((review) => review.checkedAt).sort((a, b) => Date.parse(b) - Date.parse(a))[0]
const researchCount = allEntries.reduce((sum, { finding }) => sum + finding.aiResearch.length, 0)

function focusAnchor(id: string) {
  const target = document.getElementById(id)
  if (!target) return false
  target.scrollIntoView()
  target.focus({ preventScroll: true })
  return true
}

export default function ReviewPage() {
  const [filter, setFilter] = useState(clearFilter)
  const pendingAnchor = useRef('')
  const visible = filterEntries(allEntries, filter)

  useEffect(() => {
    function followAnchor(hash: string) {
      let requestedId: string
      try { requestedId = decodeURIComponent(hash.slice(1)) } catch { return }
      const id = previousAnchors.get(requestedId) ?? previousAnchors.get(requestedId.replace(/-research-\d+$/, '')) ?? requestedId
      if (id !== requestedId && window.location.hash === hash) {
        window.history.replaceState(window.history.state, '', `#${id}`)
      }
      if (!id || focusAnchor(id)) return
      if (allEntries.some(({ finding }) => id === finding.id
        || finding.aiResearch.some((_, index) => researchId(finding.id, index) === id))) {
        pendingAnchor.current = id
        setFilter(clearFilter)
      }
    }
    function followHash() { followAnchor(window.location.hash) }
    function followLink(event: MouseEvent) {
      if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey || event.altKey) return
      const link = event.target instanceof Element ? event.target.closest('a[href^="#"]') : null
      if (link) followAnchor(link.getAttribute('href')!)
    }
    followHash()
    window.addEventListener('hashchange', followHash)
    document.addEventListener('click', followLink)
    return () => {
      window.removeEventListener('hashchange', followHash)
      document.removeEventListener('click', followLink)
    }
  }, [])

  useEffect(() => {
    if (pendingAnchor.current && focusAnchor(pendingAnchor.current)) pendingAnchor.current = ''
  }, [filter])

  return (
    <>
      <a className="review-skip" href="#review-main">本文へ移動</a>
      <header className="review-topbar">
        <span className="review-brand">SousARC <span>v0.3</span></span>
        <span>実装前の資料レビュー</span>
      </header>
      <main id="review-main" className="review-page" tabIndex={-1}>
        <section id="overview" className="review-overview" aria-labelledby="page-title">
          <h1 id="page-title">v3実装資料</h1>
          <p className="review-lead">モックではBook・Pageの閲覧と文書別の仮編集を試せます。本体ではまず、利用者がBookから子Pageを選び、閲覧できる本文をSSDFから表示するまでの流れを試作することを推奨します。</p>
          <nav className="review-jump-nav" aria-label="書き込み仕様と適用調査">
            <a href="#platform-api-page-write">Pageの外部書き込み</a>
            <a href="#document-editing-protected-merge">原本と作業版の差分</a>
            <a href="#gui-ownership-tag-application">Tagの適用調査</a>
            <a href="#gui-ownership-related-writes">Book・Story・辞書の適用調査</a>
          </nav>
          <div className="review-intro-grid">
            <div>
              <h2 id="review-changes" tabIndex={-1}>原典の改訂で明らかになったこと</h2>
              <p>『機能・用語整理』は、旧BookShelfの役割をUserとWorkShopに分け、Tagの共有範囲をGlobal・WorkShop Local・Book Localの3つとしています。</p>
              <p>『開発言語・ライブラリ・FW』には、CodeMirror 6の用途例としてコードブロックのハイライトが加わりました。全文ソース編集を提供するかは、今後の判断です。</p>
            </div>
            <aside className="review-maturity" aria-labelledby="maturity-title">
              <h2 id="maturity-title">照合した原典</h2>
              <p>『SousARC v0.3実装方針』の参照先は{sousarcPages}ページです。ページの状態は<strong>{sourceStates.join('・')}</strong>{sourceStates.length === 1 && sourceStates[0] === 'idea' ? '（構想段階）です。' : 'です。'}</p>
              <p>Pageの書き込み保護は所有者と合意した本体の仕様です。「根拠」で実装指針の該当見出しを確認できます。ほかの種別への拡張とAI調査案は<strong>今回の提案で、採用は未決定</strong>です。</p>
              <p className="review-dates">最終照合　<time dateTime={lastChecked}>{formatDate(lastChecked)}</time></p>
            </aside>
          </div>
          <dl className="review-metrics" aria-label="資料全体の件数">
            <div><dt>検討項目</dt><dd><strong>{allEntries.length}</strong>件 <small>全{reviews.length}機能</small></dd></div>
            {kinds.map((kind) => <div key={kind}><dt>{kindLabels[kind]}</dt><dd><strong>{totals[kind]}</strong>件</dd></div>)}
          </dl>
          <nav className="review-jump-nav" aria-label="ページ内移動">
            <a href="#feature-index">機能別目次</a><a href="#findings">項目を探す</a><a href="#details">詳細本文</a><a href="#diagrams">責務・判断の図</a><a href="#ai-research">AI調査案一覧（{researchCount}件）</a>
          </nav>
        </section>

        <section id="feature-index" className="review-section" tabIndex={-1} aria-labelledby="feature-index-title">
          <h2 id="feature-index-title">機能別目次</h2>
          <nav aria-label="機能別目次" className="review-feature-cards">
            {reviews.map((review) => {
              const counts = countKinds(entriesOf([review]))
              return <a className="review-feature-card" href={`#feature-${review.feature.id}`} key={review.feature.id}>
                <strong>{review.feature.title}</strong>
                <span>{review.findings.length}項目</span>
                <span className="review-muted">{kinds.map((kind) => `${kindLabels[kind]} ${counts[kind]}`).join(' / ')}</span>
              </a>
            })}
          </nav>
        </section>

        <section id="findings" className="review-section" tabIndex={-1} aria-labelledby="findings-title">
          <h2 id="findings-title">不足・矛盾・要明確化の一覧</h2>
          <form className="review-filter" role="search" aria-label="実装資料を検索" onSubmit={(event) => event.preventDefault()}>
            <div className="review-field review-search-field">
              <label htmlFor="review-query">全文検索</label>
              <input id="review-query" type="search" value={filter.query} onChange={(event) => setFilter({ ...filter, query: event.target.value })} placeholder="保存、Tag、SSDF" aria-describedby="review-search-help" aria-controls="review-results" />
            </div>
            <div className="review-field">
              <label htmlFor="review-feature">機能</label>
              <select id="review-feature" value={filter.featureId} onChange={(event) => setFilter({ ...filter, featureId: event.target.value })} aria-controls="review-results">
                <option value="">すべての機能</option>
                {reviews.map((review) => <option key={review.feature.id} value={review.feature.id}>{review.feature.title}</option>)}
              </select>
            </div>
            <div className="review-field">
              <label htmlFor="review-kind">分類</label>
              <select id="review-kind" value={filter.kind} onChange={(event) => setFilter({ ...filter, kind: event.target.value })} aria-controls="review-results">
                <option value="">すべての分類</option>
                {kinds.map((kind) => <option key={kind} value={kind}>{kindLabels[kind]}</option>)}
              </select>
            </div>
            <button type="button" onClick={() => setFilter(clearFilter)}>条件をクリア</button>
            <p id="review-search-help">日本語を含む部分一致で、要約・根拠・追記事項・AI調査案まで検索します。英字の大文字・小文字は区別しません。機能と分類の条件を組み合わせられます。</p>
          </form>
          <p className="review-result-count" role="status" aria-live="polite" aria-atomic="true">全{allEntries.length}件中、{visible.length}件を表示 <span>詳細本文とAI調査案一覧にも同じ条件を適用</span></p>
          <div id="review-results">
            {visible.length === 0 ? <div className="review-empty"><h3>該当する項目はありません</h3><p>検索語を短くするか、機能・分類を「すべて」に戻してください。「条件をクリア」で全項目を表示できます。</p></div>
              : <ol className="review-finding-index">{visible.map(({ review, finding }) => <li key={finding.id}>
                <a href={`#${finding.id}`}><span className={`review-badge review-badge-${finding.kind}`}>{kindLabels[finding.kind]}</span><strong>{finding.title}</strong><span className="review-muted">{review.feature.title}</span></a>
              </li>)}</ol>}
          </div>
        </section>

        <section id="details" className="review-section" tabIndex={-1} aria-labelledby="details-title">
          <h2 id="details-title">詳細本文</h2>
          {reviews.map((review) => {
            const entries = visible.filter((entry) => entry.review.feature.id === review.feature.id)
            // Keep feature anchors available even when its findings are filtered out.
            return <section className="review-feature-detail" id={`feature-${review.feature.id}`} key={review.feature.id} tabIndex={-1} aria-labelledby={`feature-title-${review.feature.id}`}>
              <div className="review-feature-heading">
                <h3 id={`feature-title-${review.feature.id}`}>{review.feature.title}</h3>
                <p>{review.feature.summary}</p>
                <p className="review-muted">確認日時：<time dateTime={review.checkedAt}>{formatDate(review.checkedAt)}</time> ・ 表示 {entries.length} / {review.findings.length}件</p>
              </div>
              {entries.length ? entries.map((entry) => <FindingDetail key={entry.finding.id} entry={entry} />)
                : <p className="review-filtered-note">現在の条件では、この機能の項目は表示されていません。<a href="#findings">一覧で条件を変更できます。</a></p>}
            </section>
          })}
        </section>

        <ReviewDiagrams />

        <section id="ai-research" className="review-section" tabIndex={-1} aria-labelledby="ai-research-title">
          <h2 id="ai-research-title">AI調査案の一覧</h2>
          <p>問いを選ぶと、調査方法、用意する成果物、その結果を使って人が決めることを確認できます。</p>
          <p><a href="#findings">検索・絞り込み条件を変更する</a></p>
          {visible.length === 0 ? <p>現在の条件に合う調査案はありません。</p>
            : <ul className="review-research-index">{visible.flatMap(({ review, finding }) => finding.aiResearch.map((research, index) => <li key={researchId(finding.id, index)}>
              <a href={`#${researchId(finding.id, index)}`}>{research.question}</a><span className="review-muted">{review.feature.title} · {kindLabels[finding.kind]}</span>
            </li>))}</ul>}
        </section>
        <footer className="review-footer"><p>機能別調査の正本：<code>doc/review/*.json</code>（ビルド時に読み込み）</p><p><a href="#overview">概要に戻る ↑</a></p></footer>
      </main>
    </>
  )
}
