import { useLayoutEffect, useRef, useState } from 'react'
import type { EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { ContextMenu } from '../reader/ContextMenu'
import { CopyLinkDialog } from '../reader/LibraryDialog'
import type { MenuAnchor, MenuItem, MenuHit } from '../reader/contextMenuTypes.ts'
import { EditorClipboard, sameClipboardTarget } from './editorClipboard.ts'
import { resolveMenu } from '../reader/menuStack.ts'
import { copyHeadingLinkId } from './editorMenuConfig.ts'
import { registerEditorMenu, editorTarget, keyboardElement, nativeControl, removeTarget, type BlockTarget, type OpenTableSettings } from './editorMenuTarget.ts'
import type { OpenFormat } from './formatActions.ts'
import type { OpenImage } from './imageActions.ts'
import { schema } from './schema.ts'
import type { TableAxisActions } from './tableAxisActions.ts'
import './editorContextMenu.css'

interface Invocation {
  anchor: MenuAnchor
  items: MenuItem[]
  state: EditorState
  headingAnchor: string | null
}

export interface HeadingLinkActions {
  canCopy(anchor: string): boolean
  copy(anchor: string, signal: AbortSignal): Promise<{ copied: boolean; url: string } | null>
}

function ConfirmDeletion({ target, view, close }: { target: BlockTarget; view: EditorView; close: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null)
  const cancel = useRef<HTMLButtonElement>(null)
  useLayoutEffect(() => {
    const element = dialog.current!
    element.showModal()
    cancel.current?.focus()
    return () => element.close()
  }, [])
  const label = target.node.type === schema.nodes.table ? '表' : 'コードブロック'
  return <dialog ref={dialog} className="richtext-link-overlay" aria-label="削除の確認"
    onKeyDown={event => event.stopPropagation()} onCancel={close}>
    <p>{label}とその内容を削除しますか？</p>
    <div className="richtext-link-actions">
      <button type="button" ref={cancel} onClick={close}>キャンセル</button>
      <button type="button" onClick={() => {
        dialog.current?.close()
        close()
        removeTarget(view, target)
      }}>削除</button>
    </div>
  </dialog>
}

export function EditorContextMenu({ view, axisActions, active = true, headingLinks, openFormat, openImage, openTableSettings }: {
  view?: EditorView; axisActions: TableAxisActions; active?: boolean; headingLinks?: HeadingLinkActions
  openFormat?: OpenFormat; openImage?: OpenImage; openTableSettings?: OpenTableSettings
}) {
  const [menu, setMenu] = useState<Invocation | null>(null)
  const [pending, setPending] = useState<BlockTarget | null>(null)
  const [notice, setNotice] = useState('')
  const [manualUrl, setManualUrl] = useState<string | null>(null)
  const manualWasOpen = useRef(false)
  const clipboard = useRef<EditorClipboard | null>(null)
  const linkActions = useRef(headingLinks)
  const copying = useRef<AbortController | null>(null)

  useLayoutEffect(() => { linkActions.current = headingLinks }, [headingLinks])

  useLayoutEffect(() => {
    setMenu(null)
    setPending(null)
    setNotice('')
    setManualUrl(null)
    if (!view) return
    const actions = new EditorClipboard(view, axisActions, setNotice)
    clipboard.current = actions
    const dom = view.dom
    const document = dom.ownerDocument
    const mac = /Mac|iP(hone|ad|od)/.test(document.defaultView?.navigator.platform ?? '')
    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }

    async function copyHeading(anchor: string) {
      const links = linkActions.current
      if (!links?.canCopy(anchor)) return
      copying.current?.abort()
      const controller = new AbortController()
      copying.current = controller
      try {
        const result = await links.copy(anchor, controller.signal)
        if (!result || controller.signal.aborted) return
        if (result.copied) setNotice('リンクをコピーしました。')
        else setManualUrl(result.url)
      } catch {
        if (!controller.signal.aborted) setNotice('リンクを取得できませんでした。')
      }
    }

    const unregister = registerEditorMenu(view, axisActions, actions, setPending,
      anchor => linkActions.current?.canCopy(anchor) ? () => void copyHeading(anchor) : undefined, openFormat, openImage, openTableSettings)
    function open(event: MouseEvent | KeyboardEvent) {
      if (!view || view.isDestroyed || !(event.target instanceof Element) || nativeControl(event.target)) return
      const keyboard = 'key' in event || (!event.clientX && !event.clientY && event.target === dom)
      let hit: MenuHit
      if (keyboard) {
        const caret = view.coordsAtPos(view.state.selection.head)
        const element = event.target === dom ? keyboardElement(view) : event.target
        hit = { element, x: caret.left, y: caret.bottom, keyboard }
      } else {
        hit = { element: event.target, x: event.clientX, y: event.clientY, keyboard }
      }
      const target = editorTarget(view, hit, axisActions)
      if (!target) return
      // The command callbacks must use the same CodeMirror selection as prepare().
      const invocation = { ...hit, target }
      const items = resolveMenu(invocation)
      if (!items.length) return
      event.preventDefault()
      event.stopPropagation()
      actions.cancel()
      copying.current?.abort()
      setManualUrl(null)
      if (target.code) target.code.prepare()
      else if (view.state !== target.state) view.dispatch(view.state.tr.setSelection(target.state.selection))
      const anchor = { x: hit.x, y: hit.y, trigger: target.code?.trigger ?? dom }
      setMenu({ anchor, state: view.state, items, headingAnchor: target.headingAnchor })
    }

    dom.addEventListener('mousedown', event => {
      if ((event.button === 2 || (mac && event.button === 0 && event.ctrlKey)) && event.target instanceof Element && !nativeControl(event.target)) {
        event.preventDefault() // Keep the original selection until the contextmenu hit test.
      }
    }, options)
    dom.addEventListener('contextmenu', open, options)
    dom.addEventListener('keydown', event => {
      if (event.defaultPrevented || event.isComposing || event.altKey || event.ctrlKey || event.metaKey) return
      if (event.key === 'ContextMenu' || (event.key === 'F10' && event.shiftKey)) open(event)
    }, options)
    for (const name of ['paste', 'copy', 'cut'] as const) {
      dom.addEventListener(name, event => {
        if (!event.defaultPrevented && event.target instanceof Element &&
            !nativeControl(event.target) && !event.target.closest('.sousarc-code')) actions.handleNative(event)
      }, options)
    }
    document.addEventListener('keydown', event => { if (event.key === 'Escape') actions.cancel() }, options)
    document.addEventListener('pointerdown', () => actions.cancel(), options)
    document.addEventListener('focusin', event => {
      if (event.target !== dom) actions.cancel()
    }, options)
    document.addEventListener('selectionchange', () => actions.checkTarget(), options)
    return () => {
      unregister()
      listeners.abort()
      actions.cancel()
      copying.current?.abort()
      clipboard.current = null
    }
  }, [view, axisActions, openFormat, openImage, openTableSettings])

  useLayoutEffect(() => {
    if (!active) {
      clipboard.current?.cancel()
      copying.current?.abort()
      setManualUrl(null)
    }
  }, [active])

  // Closing a native dialog can restore focus to the editor while leaving the
  // browser selection outside it. Sync the existing selection after unmount.
  useLayoutEffect(() => {
    if (manualWasOpen.current && !manualUrl && active && view && !view.isDestroyed) view.focus()
    manualWasOpen.current = !!manualUrl
  }, [manualUrl, active, view])

  // RichTextEditor re-renders with each applied transaction, including keyboard
  // selection changes that leave the DOM focus on the same editing surface.
  useLayoutEffect(() => {
    clipboard.current?.checkTarget()
    if (pending && (!view || view.isDestroyed || view.state.doc !== pending.doc)) setPending(null)
    if (menu) {
      const headingChanged = menu.headingAnchor && !!headingLinks?.canCopy(menu.headingAnchor) !==
        menu.items.some(item => item.kind === 'action' && item.id === copyHeadingLinkId)
      if (!view || !sameClipboardTarget(view, menu.state) || headingChanged) setMenu(null)
    }
  })

  return <>
    {menu && view && <ContextMenu anchor={menu.anchor} items={menu.items} label="本文の編集メニュー" onClose={() => setMenu(null)} />}
    {pending && view && <ConfirmDeletion view={view} target={pending} close={() => setPending(null)} />}
    {notice && <div className="editor-clipboard-notice" role="status">{notice}</div>}
    {manualUrl && <CopyLinkDialog url={manualUrl} close={() => setManualUrl(null)} />}
  </>
}
