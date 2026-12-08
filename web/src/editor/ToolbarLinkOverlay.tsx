import { useId, useLayoutEffect, useRef, useState } from 'react'
import type { Node as PMNode } from 'prosemirror-model'
import { linkIssue, schema } from './schema.ts'

export type LinkOverlayRequest = { kind: 'issues' } | { kind: 'link'; internal: boolean; href: string }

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

export function ToolbarLinkOverlay({ request, issues, canRemove, onClose, onApply, onRepair }: {
  request: LinkOverlayRequest
  issues: ReturnType<typeof invalidToolbarLinks>
  canRemove: boolean
  onClose: () => void
  onApply: (href: string | null) => boolean
  onRepair: (href: string, pos: number) => void
}) {
  const dialog = useRef<HTMLDialogElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const composing = useRef(false)
  const errorId = useId()
  const [href, setHref] = useState(request.kind === 'link' ? request.href : '')
  const [error, setError] = useState<string | null>(null)

  useLayoutEffect(() => {
    const element = dialog.current!
    element.showModal()
    input.current?.focus()
    return () => element.close()
  }, [])

  function close() {
    dialog.current?.close()
    onClose()
  }

  function apply(next: string | null) {
    if (composing.current) return
    const issue = next === null ? null : linkIssue(next)
    if (issue) {
      setError(issue)
      input.current?.focus()
    } else if (onApply(next)) {
      close()
    }
  }

  const editing = request.kind === 'link'
  return <dialog ref={dialog} className="richtext-link-overlay" aria-label={editing ? 'リンクの編集' : 'リンク先を確認'}
    onCancel={event => {
      event.preventDefault()
      if (!composing.current) close()
    }}
    onKeyDown={event => {
      event.stopPropagation()
      if (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229) return
      if (event.key === 'Escape') {
        event.preventDefault()
        close()
      } else if (event.key === 'Enter' && event.target === input.current) {
        event.preventDefault()
        apply(href)
      }
    }}>
    {editing ? <>
      <label>{request.internal ? '内部リンク先' : '外部リンク先'}
        <input ref={input} type="text" spellCheck={false} value={href}
          placeholder={request.internal ? 'sarcdoc:文書UUID#アンカー' : 'https://'}
          aria-invalid={error ? true : undefined} aria-describedby={error ? errorId : undefined}
          onCompositionStart={() => { composing.current = true }}
          onCompositionEnd={() => { composing.current = false }}
          onChange={event => { setHref(event.target.value); setError(null) }} />
      </label>
      {error && <p id={errorId} role="alert">{error}</p>}
    </> : <>
      <p>リンク先を確認してください。</p>
      <ul>{issues.map(({ href, pos }) => <li key={pos}>
        <button type="button" onClick={() => onRepair(href, pos)}>{href || '（空のリンク先）'}</button>
      </li>)}</ul>
    </>}
    <div className="richtext-link-actions">
      {editing && <button type="button" onClick={() => apply(href)}>リンクを適用</button>}
      {editing && canRemove && <button type="button" onClick={() => apply(null)}>リンクを解除</button>}
      <button type="button" onClick={close}>閉じる</button>
    </div>
  </dialog>
}
