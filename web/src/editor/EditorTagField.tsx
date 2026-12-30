import { useEffect, useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { apiPath } from '../publicPath.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { owningBook } from '../reader/documentMenu.ts'
import type { Entry, Tree } from '../reader/types.ts'
import type { OpenLinkedEntry } from '../reader/useDocumentLinkNavigation.ts'
import { EditorTagCreation } from './EditorTagCreation.tsx'
import './editor-tags.css'

export interface EditorTagFieldProps {
  tags: Entry[]
  tree?: Tree
  entry: Entry
  disabled: boolean
  onChange: (tag: Entry, assigned: boolean) => void
  onCreated: (tag: Entry) => void
  onOpenLink?: OpenLinkedEntry
}

const scopeLabels = { global: 'Global', workshop: 'WorkShop Local', book: 'Book Local' } as const

/** Match Catalog.can_assign using the editor's source tree, including nested pages. */
function editorTagOptions(tree: Tree | undefined, entry: Entry): { book?: Entry; tags: Entry[] } {
  const source = tree?.entries.find(row => row.key === entry.key)
  if (!tree || !source || source.kind === 'tag') return { tags: [] }
  const book = owningBook(source, tree) ?? undefined
  const tags = tree.entries.filter(tag => tag.kind === 'tag' && (
    tag.scope === 'global' || (tag.workshop === source.workshop && (
      tag.scope === 'workshop' || (tag.scope === 'book' && tag.parent === book?.key)
    ))
  ))
  return { book, tags }
}

function TagLabel({ tag }: { tag: Entry }) {
  return <><span className="editor-tag-chip__label">{tag.title}</span>
    {tag.scope && <span className="editor-tag-chip__scope">{scopeLabels[tag.scope]}</span>}</>
}

const tagSearchLimit = 200

type TagSearchRequest = { query: string; workshop: string; entryKey: string }
type TagSearchResult = { hits: { entry: { key: string }; score: number }[]; incomplete: boolean }

async function searchTags({ query, workshop, entryKey }: TagSearchRequest, signal: AbortSignal): Promise<TagSearchResult> {
  const response = await fetch(apiPath('/search'), {
    method: 'QUERY', credentials: 'same-origin', cache: 'no-store',
    headers: { Accept: 'application/json', 'Content-Type': 'application/json', 'X-SousARC-CSRF': '1' },
    body: JSON.stringify({
      query, workshop, kinds: ['tag'], fields: ['title', 'id'], sort: 'relevance', limit: tagSearchLimit,
      context: { anchor_page: entryKey, active_documents: [entryKey] },
    }),
    signal,
  })
  signal.throwIfAborted()
  if (response.status === 401) window.dispatchEvent(new Event('sousarc-session-expired'))
  if (!response.ok || response.headers.get('Content-Type')?.split(';', 1)[0].trim() !== 'application/json') {
    throw new Error('Tag search request failed')
  }
  const result: TagSearchResult = await response.json()
  if (typeof result?.incomplete !== 'boolean' || !Array.isArray(result.hits) ||
      !result.hits.every(hit => typeof hit?.entry?.key === 'string' && Number.isFinite(hit.score))) {
    throw new Error('Invalid tag search response')
  }
  return result
}

function TagPicker({ workshop, entryKey, options, assignedKeys, disabled, onChange, close }: {
  workshop?: string
  entryKey: string
  options: Entry[]
  assignedKeys: ReadonlySet<string>
  disabled: boolean
  onChange: EditorTagFieldProps['onChange']
  close: () => void
}) {
  const inputId = useId()
  const input = useRef<HTMLInputElement>(null)
  const [text, setText] = useState('')
  const [composing, setComposing] = useState(false)
  const [attempt, setAttempt] = useState(0)
  const [settled, setSettled] = useState<{ request: TagSearchRequest; result: TagSearchResult | null }>()
  const query = text.trim()
  const request = useMemo(() => workshop && query && !composing ? { query, workshop, entryKey } : null,
    [workshop, query, entryKey, composing, attempt])
  const current = settled?.request === request ? settled : undefined

  useEffect(() => {
    if (!request) return
    const controller = new AbortController()
    const { signal } = controller
    const debounce = window.setTimeout(async () => {
      try {
        const result = await searchTags(request, signal)
        if (!signal.aborted) setSettled({ request, result })
      } catch {
        if (!signal.aborted) setSettled({ request, result: null })
      }
    }, 200)
    return () => {
      window.clearTimeout(debounce)
      controller.abort()
    }
  }, [request])

  let visible = !workshop || query ? [] : options
  if (current?.result) {
    const scores = new Map<string, number>()
    for (const { entry, score } of current.result.hits) {
      scores.set(entry.key, Math.max(score, scores.get(entry.key) ?? -Infinity))
    }
    visible = options.flatMap(tag => {
      const score = scores.get(tag.key)
      return score === undefined ? [] : [{ tag, score }]
    }).sort((a, b) => b.score - a.score).map(({ tag }) => tag)
  }
  let status = ''
  if (!workshop) status = '元のWorkShopのタグ一覧を読み込み中です。'
  else if (request && !current) status = 'タグを検索中…'
  else if (current?.result) {
    status = visible.length ? `使用できるタグが${visible.length}件見つかりました。` : '一致する使用可能なタグはありません。'
    if (current.result.incomplete) status += '検索の上限に達したため、結果は一部です。'
    else if (current.result.hits.length === tagSearchLimit) {
      status = `一致したタグの上位${tagSearchLimit}件のうち、使用できるタグは${visible.length}件です。検索語を絞って探せます。`
    }
  } else if (!query && !options.length) status = '使用できるタグはありません。'

  return <div onKeyDown={event => {
    if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 's') {
      event.preventDefault()
      event.stopPropagation()
    }
  }}>
    <p>割り当て・解除は文書の「保存」で反映されます。</p>
    {workshop && <>
      <label htmlFor={inputId}>タグ名・IDで検索</label>
      <div className="editor-tag-picker__search">
        <input id={inputId} ref={input} type="search" value={text} autoFocus
          onChange={event => setText(event.target.value)} onCompositionStart={() => setComposing(true)}
          onCompositionEnd={() => setComposing(false)} />
        <button type="button" disabled={!text} onClick={() => {
          setText('')
          input.current?.focus()
        }}>検索語をクリア</button>
      </div>
    </>}
    <p role="status" className="editor-tag-picker__status">{status}</p>
    {current?.result === null && <div>
      <p role="alert">タグを検索できませんでした。</p>
      <button type="button" onClick={() => {
        setAttempt(value => value + 1)
        input.current?.focus()
      }}>再試行</button>
    </div>}
    {visible.length > 0 && <ul className="editor-tag-picker__list" aria-label="使用できるタグ">
      {visible.map(tag => <li key={tag.key}>
        <label className="editor-tag-picker__option">
          <input type="checkbox" checked={assignedKeys.has(tag.key)} disabled={disabled}
            onChange={event => onChange(tag, event.target.checked)} />
          <span className="editor-tag-chip" data-scope={tag.scope}><TagLabel tag={tag} /></span>
          <span className="editor-tag-picker__identity">{tag.id || tag.key}</span>
          {assignedKeys.has(tag.key) && <span className="editor-tag-picker__assigned">割り当て済み</span>}
        </label>
      </li>)}
    </ul>}
    <button type="button" onClick={close}>完了</button>
  </div>
}

export function EditorTagField({ tags, tree, entry, disabled, onChange, onCreated, onOpenLink }: EditorTagFieldProps) {
  const listId = useId()
  const group = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLUListElement>(null)
  const measure = useRef<HTMLDivElement>(null)
  const createButton = useRef<HTMLButtonElement>(null)
  const pickerButton = useRef<HTMLButtonElement>(null)
  const [expanded, setExpanded] = useState(false)
  const [overflow, setOverflow] = useState(false)
  const [dialog, setDialog] = useState<'create' | 'pick' | null>(null)
  const options = useMemo(() => editorTagOptions(tree, entry), [tree, entry])
  const definitions = useMemo(() => new Map(options.tags.map(tag => [tag.key, tag])), [options])
  const assigned = tags.map(tag => definitions.get(tag.key) ?? tag)
  const assignedKeys = new Set(assigned.map(tag => tag.key))
  const sourceReady = !!tree && !!options.book

  useLayoutEffect(() => {
    const area = group.current!
    const row = list.current!
    const ruler = measure.current!
    const viewport = row.parentElement!
    function update() {
      // Measure the unwrapped chips against the row before allocating space for ▼.
      const inset = viewport.getBoundingClientRect().width - row.getBoundingClientRect().width
      const overflows = ruler.getBoundingClientRect().width > area.clientWidth - inset + 0.5
      setOverflow(overflows)
      if (!overflows) setExpanded(false)
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(area)
    observer.observe(ruler)
    return () => observer.disconnect()
  }, [])

  return <section className="editor-tag-field" aria-label="タグ">
    <div className="editor-tag-field__row">
      <div className="editor-tag-field__group" ref={group}>
        <div className="editor-tag-field__viewport">
          <ul id={listId} ref={list} className={`editor-tag-list${expanded ? ' editor-tag-list--expanded' : ''}`} aria-label="割り当てるタグ">
            {assigned.map(tag => <li key={tag.key}
              className="editor-tag-chip" data-scope={tag.scope} title={tag.title}>
              <TagLabel tag={tag} />
              <button type="button" className="editor-tag-chip__remove" disabled={disabled}
                aria-label={`${tag.title}の割り当てを解除`} onClick={event => {
                  // A removed chip must not strand keyboard focus on the body.
                  if (event.currentTarget === document.activeElement) pickerButton.current?.focus()
                  onChange(tag, false)
                }}>×</button>
            </li>)}
            {!assigned.length && <li className="editor-tag-field__placeholder">タグなし</li>}
          </ul>
          <div ref={measure} className="editor-tag-measure" aria-hidden="true" inert>
            {assigned.map(tag => <span key={tag.key} className="editor-tag-chip" data-scope={tag.scope}>
              <TagLabel tag={tag} /><span className="editor-tag-chip__remove">×</span>
            </span>)}
          </div>
        </div>
        {overflow && <button type="button" className="editor-tag-field__action"
          aria-label={expanded ? 'タグを折りたたむ' : 'すべてのタグを表示'} aria-expanded={expanded}
          aria-controls={listId} onClick={() => setExpanded(value => !value)}>{expanded ? '▲' : '▼'}</button>}
      </div>
      <button ref={createButton} type="button" className="editor-tag-field__action" aria-label="新規タグを作成"
        disabled={disabled || !sourceReady} onClick={() => setDialog('create')}>＋</button>
      <button ref={pickerButton} type="button" className="editor-tag-field__action" aria-label="タグを選択"
        disabled={disabled || !sourceReady} onClick={() => setDialog('pick')}>🔍</button>
    </div>
    {dialog === 'create' && sourceReady && <EditorTagCreation tree={tree!} book={options.book} disabled={disabled}
      close={() => setDialog(null)} onCreated={onCreated} onOpenLink={onOpenLink} returnFocusRef={createButton} />}
    {dialog === 'pick' && <WindowWidget title="タグを選択" mode="modal" className="editor-tag-picker"
      onClose={() => setDialog(null)} returnFocusRef={pickerButton}>
      <TagPicker workshop={sourceReady ? tree.workshop.key : undefined} entryKey={entry.key} options={options.tags}
        assignedKeys={assignedKeys} disabled={disabled} onChange={onChange} close={() => setDialog(null)} />
    </WindowWidget>}
  </section>
}
