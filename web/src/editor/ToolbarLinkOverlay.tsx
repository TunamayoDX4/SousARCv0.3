import { useId, useLayoutEffect, useRef, useState } from 'react'
import type { Node as PMNode } from 'prosemirror-model'
import type { EditorState } from 'prosemirror-state'
import { resolveLink, type ResolvedLink } from '../reader/linkService.ts'
import type { Entry } from '../reader/types.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import type { LinkPickerContext } from './linkPicker.ts'
import { LinkOutline } from './LinkOutline.tsx'
import { LinkSearch } from './LinkSearch.tsx'
import { linkIssue, schema } from './schema.ts'
import './toolbarLinkOverlay.css'

export type LinkOverlayRequest = { state: EditorState } & (
  | { kind: 'issues' }
  | { kind: 'link'; internal: boolean; href: string }
)

export function invalidToolbarLinks(doc: PMNode) {
  const seen = new Set<string>()
  const issues: { href: string; pos: number }[] = []
  doc.descendants((node, pos) => {
    for (const mark of node.marks) {
      if (mark.type === schema.marks.link && !seen.has(mark.attrs.key) && linkIssue(mark.attrs.href)) {
        seen.add(mark.attrs.key)
        issues.push({ href: mark.attrs.href, pos })
      }
    }
  })
  return issues
}

export function ToolbarLinkOverlay({ request, issues, canRemove, context, onClose, onApply, onRepair }: {
  request: LinkOverlayRequest
  issues: ReturnType<typeof invalidToolbarLinks>
  canRemove: boolean
  context?: LinkPickerContext
  onClose: () => void
  onApply: (target: ResolvedLink | string | null) => boolean
  onRepair: (href: string, pos: number) => void
}) {
  const input = useRef<HTMLInputElement>(null)
  const composing = useRef(false)
  const errorId = useId()
  const [href, setHref] = useState(request.kind === 'link' ? request.href : '')
  const [error, setError] = useState<string | null>(null)
  const [entry, setEntry] = useState<Entry | null>(null)
  const [pending, setPending] = useState(false)
  const [failed, setFailed] = useState<{ anchor: string | null } | null>(null)
  const resolving = useRef<AbortController | null>(null)
  const internal = request.kind === 'link' && request.internal
  const repair = request.kind === 'link' && !!request.href && !!linkIssue(request.href)

  useLayoutEffect(() => () => resolving.current?.abort(), [])

  function apply(next: string | null) {
    if (composing.current || resolving.current) return
    const issue = next === null ? null : linkIssue(next)
    if (issue) {
      setError(issue)
      input.current?.focus()
    } else if (onApply(next)) {
      onClose()
    }
  }

  function back() {
    resolving.current?.abort()
    resolving.current = null
    setPending(false)
    setFailed(null)
    setEntry(null)
  }

  async function pick(anchor: string | null) {
    if (!entry || composing.current || resolving.current) return
    const controller = new AbortController()
    resolving.current = controller
    setPending(true)
    setFailed(null)
    let link: ResolvedLink
    try {
      link = await resolveLink({ kind: 'document', key: entry.key, anchor }, controller.signal)
    } catch {
      if (!controller.signal.aborted) setFailed({ anchor })
      return
    } finally {
      if (!controller.signal.aborted) {
        resolving.current = null
        setPending(false)
      }
    }
    if (!controller.signal.aborted && onApply(link)) onClose()
  }

  const direct = <div className="editor-link-direct">
    <label>{internal ? '内部リンク先' : '外部リンク先'}
      <input ref={input} type="text" spellCheck={false} value={href} autoFocus={!internal || repair}
        placeholder={internal ? 'sarcdoc:文書UUID#アンカー' : 'https://'}
        aria-invalid={error ? true : undefined} aria-describedby={error ? errorId : undefined}
        onKeyDown={event => {
          if (event.key !== 'Enter' || composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
          event.preventDefault()
          apply(href)
        }}
        onChange={event => { setHref(event.target.value); setError(null) }} />
    </label>
    <button type="button" onClick={() => apply(href)}>リンクを適用</button>
    {error && <p id={errorId} role="alert">{error}</p>}
  </div>

  return <WindowWidget mode="modal" title={request.kind === 'link' ? 'リンクの編集' : 'リンク先を確認'}
    className={internal ? 'editor-link-window editor-link-picker' : 'editor-link-window'}
    onClose={onClose}>
    <div className="editor-link-content" onCompositionStart={() => { composing.current = true }}
      onCompositionEnd={() => { composing.current = false }} onKeyDown={event => {
        if (event.key !== 'Escape' || event.defaultPrevented) return
        if (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) {
          event.preventDefault()
        } else if (event.target instanceof HTMLInputElement && event.target.type === 'search') {
          // Browsers can consume Escape to clear a search field before the dialog sees it.
          event.preventDefault()
          event.stopPropagation()
          if (!event.repeat) onClose()
        }
      }}>
      {request.kind === 'issues' ? <>
        <p>リンク先を確認してください。</p>
        <ul>{issues.map(({ href, pos }) => <li key={pos}>
          <button type="button" onClick={() => onRepair(href, pos)}>{href || '（空のリンク先）'}</button>
        </li>)}</ul>
      </> : <>
        {internal ? <>
          <LinkSearch context={context} hidden={!!entry} onSelect={setEntry} />
          {entry ? <>
            <LinkOutline entry={entry} pending={pending} onBack={back} onSelect={pick} />
            {pending && <p role="status">リンク先を確認中…</p>}
            {failed && <p role="alert">リンク先を確認できませんでした。
              <button type="button" onClick={() => pick(failed.anchor)}>再試行</button>
            </p>}
          </> : <details open={repair} className="editor-link-manual">
            <summary>リンク先を直接入力</summary>
            {direct}
          </details>}
        </> : direct}
        {canRemove && <button type="button" className="editor-link-remove" disabled={pending}
          onClick={() => apply(null)}>リンクを解除</button>}
      </>}
    </div>
  </WindowWidget>
}
