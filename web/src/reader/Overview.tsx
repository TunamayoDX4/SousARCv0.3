import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import type { OverviewAnalysis } from '../wasm.ts'
import { documentLink, type OpenDocumentLink } from './documentLink.ts'
import { ResourceStatus } from './ResourceStatus.tsx'

type Measured<T> = { phase: 'ready'; value: T } | { phase: 'error' }
type Measurement<T> = Measured<T> | { phase: 'loading'; previous?: T }

export function useMeasurement<T>(source: string, measure: (value: string) => Promise<T>, empty: T, scope?: string) {
  const [attempt, setAttempt] = useState(0)
  const [result, setResult] = useState<{ source: string; attempt: number; scope?: string; measurement: Measured<T> }>()
  useEffect(() => {
    if (!source) {
      setResult({ source, attempt, scope, measurement: { phase: 'ready', value: empty } })
      return
    }
    let active = true
    void measure(source).then(value => {
      if (active) setResult({ source, attempt, scope, measurement: { phase: 'ready', value } })
    }, () => {
      if (active) setResult({ source, attempt, scope, measurement: { phase: 'error' } })
    })
    return () => { active = false }
  }, [source, measure, empty, attempt, scope])
  const current = result?.scope === scope ? result : undefined
  const measurement: Measurement<T> = !source ? { phase: 'ready', value: empty }
    : current?.source === source && current.attempt === attempt ? current.measurement
      : { phase: 'loading', previous: current?.measurement.phase === 'ready' ? current.measurement.value : undefined }
  return { ...measurement, retry: () => setAttempt(value => value + 1) }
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
  // 親の再描画でリンク属性の設定やフォーカスが失われないようにする。
  const markup = useMemo(() => ({ __html: html }), [html])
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
  return <div className="document-overview-content" ref={ref} dangerouslySetInnerHTML={markup}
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

export function DocumentOverview({ overview, fallback, onDocumentLink }: {
  overview: ReturnType<typeof useOverview>; fallback?: string; onDocumentLink?: OpenDocumentLink
}) {
  if (overview.phase === 'ready' && overview.value.html) {
    return <OverviewMarkup html={overview.value.html} onDocumentLink={onDocumentLink} />
  }
  return <>
    <ResourceStatus name="概要" phase={overview.phase} retry={overview.retry} />
    {fallback && overview.phase !== 'loading' && <p className="document-overview-fallback">{fallback}</p>}
  </>
}
