import { useEffect, useState } from 'react'
import { readerRoutes } from '../reader/api.ts'
import type { Workshop } from '../reader/types.ts'
import { readResource } from '../reader/useResource.ts'
import type { ApiTokenTarget } from './api.ts'

const expiryFormat = new Intl.DateTimeFormat('ja-JP', { dateStyle: 'medium', timeStyle: 'short' })

export function Expiry({ seconds }: { seconds: number }) {
  const date = new Date(seconds * 1000)
  return <time dateTime={date.toISOString()}>{expiryFormat.format(date)}</time>
}

export function useBookTitles(items?: ReadonlyArray<{ target: ApiTokenTarget }>) {
  const [titles, setTitles] = useState<ReadonlyMap<string, string | undefined>>(() => new Map())
  const keys = [...new Set(items?.flatMap(({ target }) => target.kind === 'book' ? [target.key] : []))].sort().join(',')
  useEffect(() => {
    if (!keys) return
    const controller = new AbortController()
    const { signal } = controller
    void Promise.all(keys.split(',').map(async key => {
      const header = await readResource('documentHeader', readerRoutes.documentHeader(key), signal).catch(() => undefined)
      return [key, header?.entry.title] as const
    })).then(entries => {
      if (!signal.aborted) setTitles(new Map(entries))
    })
    return () => controller.abort()
  }, [keys])
  return titles
}

export function TargetName({ target, workshops, bookTitles }: {
  target: ApiTokenTarget
  workshops: Workshop[]
  bookTitles: ReadonlyMap<string, string | undefined>
}) {
  const title = target.kind === 'book'
    ? bookTitles.get(target.key)
    : workshops.find(workshop => workshop.key === target.key)?.title
  return <>{target.kind === 'book' ? 'Book' : 'Workshop'} · {title ?? target.key}</>
}
