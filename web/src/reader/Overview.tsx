import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { OverviewAnalysis } from '../wasm.ts'
import { documentLink, type OpenDocumentLink } from './documentLink.ts'

type Measurement<T> = { phase: 'ready'; value: T } | { phase: 'loading' | 'error' }

export function useMeasurement<T>(source: string, measure: (value: string) => Promise<T>, empty: T): Measurement<T> {
  const [result, setResult] = useState<{ source: string; measurement: Measurement<T> }>()
  useEffect(() => {
    if (!source) return
    let active = true
    void measure(source).then(value => {
      if (active) setResult({ source, measurement: { phase: 'ready', value } })
    }, () => {
      if (active) setResult({ source, measurement: { phase: 'error' } })
    })
    return () => { active = false }
  }, [source, measure])
  return !source ? { phase: 'ready', value: empty }
    : result?.source === source ? result.measurement : { phase: 'loading' }
}

const emptyOverview: OverviewAnalysis = { html: '', text: '', blocks: [], units: 0 }

async function measureOverview(source: string) {
  return (await import('../wasm.ts')).analyzeOverview(source)
}

export function useOverview(source: string) {
  return useMeasurement(source, measureOverview, emptyOverview)
}

export function OverviewMarkup({ html, onDocumentLink }: { html: string; onDocumentLink?: OpenDocumentLink }) {
  const ref = useRef<HTMLDivElement>(null)
  const canOpenDocument = !!onDocumentLink
  useLayoutEffect(() => {
    for (const element of ref.current!.querySelectorAll<HTMLAnchorElement>('a[href], a[data-document-href]')) {
      const href = element.dataset.documentHref ?? element.getAttribute('href')!
      const destination = documentLink(href)
      if (destination?.kind === 'external') {
        element.target = '_blank'
        element.rel = 'noopener noreferrer'
      } else if (destination?.kind === 'document') {
        // 通常のリンク操作も、文書ヘッダーで閲覧権限を確認する経路へ送る。
        element.dataset.documentHref = href
        if (canOpenDocument) element.href = '#'
        else element.removeAttribute('href')
      } else element.removeAttribute('href')
    }
  }, [html, canOpenDocument])

  // WASM が入力 HTML をエスケープし、表示用の要素とリンクだけを生成する。
  return <div className="document-overview-content" ref={ref} dangerouslySetInnerHTML={{ __html: html }}
    onClick={event => {
      if (!(event.target instanceof Element)) return
      const href = event.target.closest<HTMLAnchorElement>('a[data-document-href]')?.dataset.documentHref
      const destination = href ? documentLink(href) : null
      if (destination?.kind !== 'document' || !onDocumentLink) return
      event.preventDefault()
      onDocumentLink(destination.key, destination.anchor)
    }}
    onAuxClick={event => {
      if (event.target instanceof Element && event.target.closest('a[data-document-href]')) event.preventDefault()
    }} />
}

export function DocumentOverview({ markdown, fallback, onDocumentLink }: {
  markdown: string; fallback?: string; onDocumentLink?: OpenDocumentLink
}) {
  const overview = useOverview(markdown)
  if (overview.phase === 'ready' && overview.value.html) {
    return <OverviewMarkup html={overview.value.html} onDocumentLink={onDocumentLink} />
  }
  if (fallback) return <p className="document-overview-fallback">{fallback}</p>
  if (overview.phase === 'error') return <p role="alert">概要を表示できませんでした。</p>
  return null
}
