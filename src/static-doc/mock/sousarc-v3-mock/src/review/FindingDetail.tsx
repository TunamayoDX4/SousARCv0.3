import type { ReviewEntry } from './model.ts'
import { formatDate, kindLabels, researchId } from './model.ts'
import type { ReviewSource } from './schema.ts'
import implementationGuide from '../../../../../../doc/frontend-implementation.md?url'

const sourceKindLabels = { sousarc: 'SousARC資料', code: 'コード', official: '公式文書', guide: 'リポジトリの実装指針' }

function SourceEvidence({ source }: { source: ReviewSource }) {
  return (
    <li className="review-source">
      <p className="review-source-kind">{sourceKindLabels[source.kind]}</p>
      <p><strong>{source.title}</strong></p>
      {source.heading && <p>見出し：{source.heading}</p>}
      <dl>
        <div><dt>出典ID</dt><dd><code>{source.id}</code></dd></div>
        {source.itemId && <div><dt>資料ID</dt><dd><code>{source.itemId}</code></dd></div>}
        {source.location && <div><dt>参照箇所</dt><dd><code>{source.location}</code></dd></div>}
        <div><dt>確認日時</dt><dd><time dateTime={source.checkedAt}>{formatDate(source.checkedAt)}</time></dd></div>
        {source.status && <div><dt>資料の状態</dt><dd><code>{source.status}</code>{source.status === 'idea' && '（構想・検討段階）'}</dd></div>}
      </dl>
      {source.kind === 'guide' && <p><a href={implementationGuide} download="frontend-implementation.md">実装指針をダウンロード（Markdown）</a></p>}
      {source.url && <p><a href={source.url} target="_blank" rel="noopener noreferrer">出典を開く（別タブ）</a><br /><span className="review-source-url">{source.url}</span></p>}
    </li>
  )
}

export default function FindingDetail({ entry }: { entry: ReviewEntry }) {
  const { finding, sources } = entry
  return (
    <article id={finding.id} className="review-finding" tabIndex={-1} aria-labelledby={`${finding.id}-title`}>
      <div className="review-finding-kicker">
        <span className={`review-badge review-badge-${finding.kind}`}>{kindLabels[finding.kind]}</span>
        <a href={`#${finding.id}`} aria-label={`「${finding.title}」の固定リンク`}>固定リンク</a>
      </div>
      <h4 id={`${finding.id}-title`}>{finding.title}</h4>
      <p className="review-id">項目ID：<code>{finding.id}</code></p>
      <section>
        <h5>要約</h5>
        <p>{finding.summary}</p>
      </section>
      <section>
        <h5>実装・判断への影響</h5>
        <p>{finding.impact}</p>
      </section>
      <section>
        <h5>根拠</h5>
        <details className="review-evidence">
          <summary>出典の見出し・ID・確認日時を読む（{sources.length}件）</summary>
          <ul className="review-source-list">{sources.map((source) => <SourceEvidence key={source.id} source={source} />)}</ul>
        </details>
      </section>
      <section>
        <h5>修正方針・推奨案</h5>
        <ul>{finding.toDocument.map((text) => <li key={text}>{text}</li>)}</ul>
      </section>
      <section>
        <h5>AIで調べること <span className="review-proposal">採用前の調査案</span></h5>
        {finding.aiResearch.map((research, index) => (
          <div className="review-research-detail" id={researchId(finding.id, index)} key={research.question} tabIndex={-1}>
            <h6>{research.question}</h6>
            <dl>
              <div><dt>方法・必要な材料</dt><dd>{research.method}</dd></div>
              <div><dt>成果物</dt><dd>{research.deliverable}</dd></div>
              <div><dt>人が判断すること</dt><dd>{research.humanDecision}</dd></div>
            </dl>
          </div>
        ))}
      </section>
      <section className="review-decision">
        <h5>人が決めること</h5>
        <p>{finding.decisionNeeded}</p>
      </section>
      <p className="review-backlinks"><a href="#findings">項目一覧へ</a><a href="#ai-research">AI調査案の一覧へ</a></p>
    </article>
  )
}
