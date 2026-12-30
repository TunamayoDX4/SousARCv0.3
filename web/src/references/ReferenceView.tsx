import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { DocumentBlocks, DocumentNavigation, renderInline } from '../reader/DocumentBlocks.tsx'
import type { OpenDocumentLink } from '../reader/documentLink.ts'
import { revealReaderAnchor } from '../reader/readerAnchors.ts'
import type { DocumentBody } from '../reader/types.ts'
import { LibraryRefresh } from '../reader/useResource.ts'
import { ReferenceClient, type Outcome } from './client.ts'
import type { AnyReferenceNode, ReferenceIssue, ReferenceResult } from './types.ts'
import './reference.css'

type Status = 'pending' | 'ready' | 'error'
type Context = {
  client?: ReferenceClient
  documentKey?: string
  onDocumentLink?: OpenDocumentLink
  retry: () => void
  expired: boolean
}
const References = createContext<Context | null>(null)

export function useReferences() {
  return useContext(References)
}

export function ReferenceProvider({ body, documentKey, onDocumentLink, refresh, disabled, draft, children }: {
  body: DocumentBody<boolean>; documentKey?: string; onDocumentLink?: OpenDocumentLink
  refresh?: number; disabled?: boolean; draft?: boolean; children: ReactNode
}) {
  const [attempt, setAttempt] = useState(0)
  const [expired, setExpired] = useState(false)
  const saved = useContext(LibraryRefresh)
  const snapshot = draft ? undefined : body
  const client = useMemo(() => disabled || expired ? undefined : new ReferenceClient(documentKey ?? '', body),
    [snapshot, documentKey, refresh, saved, disabled, attempt, expired])
  useLayoutEffect(() => {
    if (draft) client?.updateDraft(body)
  }, [client, draft, body])
  useLayoutEffect(() => {
    if (!client) return
    function expire() {
      client?.dispose()
      setExpired(true)
    }
    window.addEventListener('sousarc-session-expired', expire)
    return () => {
      window.removeEventListener('sousarc-session-expired', expire)
      client.dispose()
    }
  }, [client])
  return <References.Provider value={{ client, documentKey, onDocumentLink, expired, retry: () => setAttempt(n => n + 1) }}>
    <DocumentNavigation.Provider value={onDocumentLink}>{children}</DocumentNavigation.Provider>
  </References.Provider>
}

const labels = { index: '目次', snippet: 'スニペット', import: '輸入', retrieve: '取寄' }
const issues: Record<ReferenceIssue, string> = {
  unavailable: '参照先を利用できません',
  missing_export: '輸出が見つかりません',
  missing_target: '参照範囲が見つかりません',
  cycle: '参照が循環しています',
  limit: '参照の展開上限を超えました',
  empty: '表示する内容がありません',
  formula: '参照先の関数を計算できません',
  incompatible: '参照の種類が挿入先と一致しません',
  reselect: '範囲を再選択してください',
}

type Heading = NonNullable<ReferenceResult['headings']>[number]
type Branch = Heading & { children: Branch[] }

function outline(headings: Heading[]) {
  const roots: Branch[] = []
  const parents: Branch[] = []
  for (const heading of headings) {
    while (parents.length && parents.at(-1)!.depth >= heading.depth) parents.pop()
    const branch = { ...heading, children: [] }
    const siblings = parents.at(-1)?.children ?? roots
    siblings.push(branch)
    parents.push(branch)
  }
  return roots
}

function HeadingLink({ branch, open, jump }: { branch: Branch; open: number; jump: (anchor: string) => void }) {
  const [expanded, setExpanded] = useState(branch.level < open)
  const title = branch.title || '（無題）'
  return <li>
    <div className="reference-heading">
      {branch.children.length > 0 && <button type="button" aria-expanded={expanded}
        aria-label={`「${title}」の下位の見出し`} onClick={() => setExpanded(!expanded)}>{expanded ? '▾' : '▸'}</button>}
      <button type="button" className="reference-link" onClick={() => jump(branch.anchor)}>{title}</button>
    </div>
    {branch.children.length > 0 && <ul hidden={!expanded}>{branch.children.map(child =>
      <HeadingLink key={child.anchor} branch={child} open={open} jump={jump} />)}</ul>}
  </li>
}

function Contents({ headings, open = 2, jump }: { headings: Heading[]; open?: number; jump: (anchor: string) => void }) {
  if (!headings.length) return <>見出しがありません</>
  return <details className="reference-index" open={open > 0}>
    <summary>目次</summary>
    <ul>{outline(headings).map(branch => <HeadingLink key={branch.anchor} branch={branch} open={open} jump={jump} />)}</ul>
  </details>
}

function jumpLocal(element: HTMLElement | null, anchor: string) {
  const root = element?.closest<HTMLElement>('.reader-content')
  if (!root) return false
  const destination = revealReaderAnchor(root, anchor)
  if (!destination) return false
  // Editor folds use independent controls instead of the reader's native details.
  for (let parent = destination.parentElement; parent && parent !== root; parent = parent.parentElement) {
    parent.querySelector<HTMLButtonElement>(':scope > .editor-frame-toggle[aria-expanded="false"]')?.click()
  }
  destination.scrollIntoView({ block: 'start', inline: 'nearest' })
  return true
}

type Props = { node: AnyReferenceNode; preview?: boolean; onStatus?: (status: Status) => void }

export function ReferenceView(props: Props) {
  // A preview can reuse its temporary key when the author selects another target.
  return <Reference key={JSON.stringify(props.node)} {...props} />
}

function Reference({ node, preview, onStatus }: Props) {
  const context = useReferences()
  const client = context?.client
  const element = useRef<HTMLElement | null>(null)
  const [last, setLast] = useState<{ client: ReferenceClient; value: Outcome }>()
  useEffect(() => {
    setLast(undefined)
    if (!client || !element.current) return
    return client.subscribe(element.current, node, !!preview, value => setLast({ client, value }))
  }, [client, preview])

  const value = client && last?.client === client ? last.value : undefined
  const result = value === 'failed' ? undefined : value
  const status = !client || value === 'failed' || result?.issue ? 'error' : result ? 'ready' : 'pending'
  useLayoutEffect(() => { onStatus?.(status) }, [onStatus, status])
  useLayoutEffect(() => {
    // 参照元から開いた行は、先行する参照の取得後に画面外へ押し出されることがある。
    const target = element.current
    if (status !== 'pending' && target?.matches('[data-inspection-focus]:focus')) {
      target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    }
  }, [status])
  const { ref } = node
  if (!context || !client) return <span>{context?.expired ? issues.unavailable : `［${labels[ref.kind]}］`}</span>

  const inline = node.type === 'inline_reference'
  const Container = inline ? 'span' : 'div'
  const local = !ref.document || ref.document === context.documentKey
  const source = ref.document ?? context.documentKey
  function follow(key: string, anchor: string | null) {
    context?.onDocumentLink?.(key, anchor, { returnTo: node.key })
  }
  function jump(anchor: string) {
    if (local && jumpLocal(element.current, anchor)) return
    if (source) follow(source, anchor)
  }
  let content: ReactNode
  if (!value) content = '取得中…'
  else if (!result) content = '取得できませんでした'
  else if (result.issue === 'empty' && ref.kind === 'index') content = '見出しがありません'
  else if (result.issue === 'empty' && ref.kind === 'snippet' && ref.query) content = '条件に合う見出しがありません'
  else if (result.issue) content = issues[result.issue]
  else if (inline) content = <DocumentNavigation.Provider value={context.onDocumentLink && follow}>
    {renderInline(result.inlines ?? [])}
  </DocumentNavigation.Provider>
  else if (ref.kind === 'index') content = <Contents headings={result.headings ?? []} open={ref.open} jump={jump} />
  else content = <DocumentBlocks blocks={result.blocks} onDocumentLink={context.onDocumentLink && follow} />

  return <Container ref={el => { element.current = el }} className={inline ? 'reference-view reference-inline' : 'reference-view'}
    data-anchor={preview ? undefined : node.key} data-reference-key={preview ? undefined : node.key}
    data-source-anchor={!preview && status === 'ready' ? result?.anchor : undefined}
    data-reference={ref.kind} aria-busy={status === 'pending'} contentEditable={false}>
    <Container className={preview ? 'reference-content reader-content' : 'reference-content'} role={status === 'error' ? 'status' : undefined}>{content}</Container>
    {!preview && status !== 'pending' && (inline || !local || status === 'error') && <Container className="reference-actions">
      {status === 'ready' && source && context.onDocumentLink && ref.kind !== 'snippet' &&
        <button type="button" className="reference-link" aria-label={inline ? '元を開く' : undefined}
          title={inline ? '元を開く' + (result?.title ? `（${result.title}）` : '') : result?.title}
          onClick={() => context.onDocumentLink?.(source, result?.anchor ?? null, { target: 'source', returnTo: node.key })}>
          {inline ? <svg aria-hidden="true" viewBox="0 0 20 20">
            <path d="M9 4H4v12h12v-5M10 10l7-7m-6 0h6v6" />
          </svg> : <>元を開く{result?.title && `（${result.title}）`}</>}
        </button>}
      {inline && status === 'ready'
        ? <button type="button" title="再取得" aria-label="再取得" onClick={context.retry}>
            <svg aria-hidden="true" viewBox="0 0 20 20">
              <path d="M16 8a6.5 6.5 0 1 0 .1 4M16 3v5h-5" />
            </svg>
          </button>
        : <button type="button" onClick={context.retry}>再取得</button>}
    </Container>}
  </Container>
}
