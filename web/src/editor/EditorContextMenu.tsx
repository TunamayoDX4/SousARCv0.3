import { useLayoutEffect, useRef, useState } from 'react'
import { Selection, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { ContextMenu } from '../reader/ContextMenu'
import type { MenuAnchor } from '../reader/contextMenuTypes.ts'
import { EditorClipboard, sameClipboardTarget } from './editorClipboard.ts'
import { editorMenuItems } from './editorMenuConfig.ts'
import type { TableAxisActions, TableAxisTarget } from './tableAxisActions.ts'
import './editorContextMenu.css'

interface Invocation {
  anchor: MenuAnchor
  cell: TableAxisTarget | null
  state: EditorState
  clipboard: EditorClipboard
}

function embedded(target: EventTarget | null) {
  return target instanceof Element && !!target.closest('.sousarc-code, input, select, textarea, button')
}

export function EditorContextMenu({ view, axisActions }: { view?: EditorView; axisActions: TableAxisActions }) {
  const [menu, setMenu] = useState<Invocation | null>(null)
  const [notice, setNotice] = useState('')
  const clipboard = useRef<EditorClipboard | null>(null)

  useLayoutEffect(() => {
    setMenu(null)
    setNotice('')
    if (!view) return
    const actions = new EditorClipboard(view, axisActions, setNotice)
    clipboard.current = actions
    const dom = view.dom
    const document = dom.ownerDocument
    const listeners = new AbortController()
    const options = { capture: true, signal: listeners.signal }

    function open(event: MouseEvent | KeyboardEvent) {
      if (!view || view.isDestroyed || embedded(event.target)) return
      event.preventDefault()
      event.stopPropagation()
      actions.cancel()
      const keyboard = 'key' in event || (!event.clientX && !event.clientY && event.target === dom)
      let pos = view.state.selection.head
      let cellPos: number | undefined
      let x: number, y: number
      if (!keyboard && 'clientX' in event) {
        x = event.clientX
        y = event.clientY
        const cell = event.target instanceof Element ? event.target.closest('td, th') : null
        if (cell) cellPos = view.posAtDOM(cell, 0)
        const hit = view.posAtCoords({ left: x, top: y })
        pos = hit?.pos ?? cellPos ?? pos
        // Clicking padding at the edge of a cell can hit the neighboring row.
        if (cellPos !== undefined) {
          const $cell = view.state.doc.resolve(cellPos)
          pos = Math.max(cellPos, Math.min(pos, $cell.end()))
        }
        const inside = view.state.selection.ranges.some(({ $from, $to }) => $from.pos <= pos && pos <= $to.pos)
        if (!inside) view.dispatch(view.state.tr.setSelection(Selection.near(view.state.doc.resolve(pos))))
      } else {
        const caret = view.coordsAtPos(pos)
        x = caret.left
        y = caret.bottom
        cellPos = pos
      }
      const cell = cellPos === undefined ? null : axisActions.target(view.state, cellPos)
      setMenu({ anchor: { x, y, trigger: dom }, state: view.state, cell, clipboard: actions })
    }

    dom.addEventListener('mousedown', event => {
      if ((event.button === 2 || (event.button === 0 && event.ctrlKey)) && !embedded(event.target)) {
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
        if (!event.defaultPrevented && !embedded(event.target)) actions.handleNative(event)
      }, options)
    }
    document.addEventListener('keydown', event => { if (event.key === 'Escape') actions.cancel() }, options)
    document.addEventListener('pointerdown', () => actions.cancel(), options)
    document.addEventListener('focusin', event => {
      if (event.target !== dom) actions.cancel()
    }, options)
    document.addEventListener('selectionchange', () => actions.checkTarget(), options)
    return () => {
      listeners.abort()
      actions.cancel()
      clipboard.current = null
    }
  }, [view, axisActions])

  // RichTextEditor re-renders with each applied transaction, including keyboard
  // selection changes that leave the DOM focus on the same editing surface.
  useLayoutEffect(() => {
    clipboard.current?.checkTarget()
    if (menu && (!view || !sameClipboardTarget(view, menu.state))) setMenu(null)
  })

  const items = view && menu ? editorMenuItems(!!menu.cell,
    !menu.state.selection.empty && menu.state.selection.content().size > 0, command => {
      if (!('operation' in command)) {
        if (command.kind !== 'command') throw new Error('Expected editor formatting command')
        return { disabled: !command.command(view.state), run: () => {
          if (sameClipboardTarget(view, menu.state)) command.command(view.state, view.dispatch, view)
        } }
      }
      return { disabled: !!command.axis && !menu.cell, run: () => {
        if (!sameClipboardTarget(view, menu.state)) return
        view.focus()
        const axis = command.axis && menu.cell ? { axis: command.axis, target: menu.cell } : undefined
        if (command.operation === 'insert') {
          if (axis) axisActions.insert(view, axis.target, axis.axis)
        } else void menu.clipboard.run(command.operation, axis)
      } }
    }) : []

  return <>
    {menu && view && <ContextMenu anchor={menu.anchor} items={items} label="本文の編集メニュー" onClose={() => setMenu(null)} />}
    {notice && <div className="editor-clipboard-notice" role="status">{notice}</div>}
  </>
}
