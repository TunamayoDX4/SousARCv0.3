import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Selection, TextSelection, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { MenuHit, MenuItem, MenuOperation } from '../reader/contextMenuTypes.ts'
import { registerMenuLayer } from '../reader/menuStack.ts'
import { codeMenuContext } from './codeBlock.ts'
import { deletableBlock, deleteBlock } from './blockDeletion.ts'
import { editorHeadingAnchor } from './editorAnchors.ts'
import { sameClipboardTarget, type EditorClipboard } from './editorClipboard.ts'
import { pointInCell, selectedTextAt } from './editorCoordinates.ts'
import { copyHeadingLinkItem, editorMenuItems, formatItemIds } from './editorMenuConfig.ts'
import { formatStatus, type OpenFormat } from './formatActions.ts'
import type { ImageAction, OpenImage } from './imageActions.ts'
import { schema } from './schema.ts'
import type { TableAxisActions } from './tableAxisActions.ts'
import { splitTableCell } from './tableCommands.ts'
import { TableRangeSelection } from './tableSelection.ts'

export interface BlockTarget {
  pos: number
  node: PMNode
  doc: PMNode
}

export function removeTarget(view: EditorView, target: BlockTarget) {
  // Position alone can refer to a different keyed block after a replacement.
  if (view.isDestroyed || view.state.doc !== target.doc || view.state.doc.nodeAt(target.pos) !== target.node) return false
  return deleteBlock(view, target.pos)
}

export function keyboardElement(view: EditorView) {
  const { selection } = view.state
  const node = selection instanceof NodeSelection ? view.nodeDOM(selection.from) : view.domAtPos(selection.head).node
  return (node instanceof Element ? node : node?.parentElement) ?? view.dom
}

export function nativeControl(element: Element) {
  return !!element.closest('input, select, textarea, button:not(.reader-frame-title)')
}

// Compute the same prospective selection for inspection and invocation. The
// inspection path never dispatches to ProseMirror or focuses CodeMirror.
export function editorTarget(view: EditorView, hit: MenuHit, axis: TableAxisActions) {
  const { element, keyboard, x, y } = hit
  if (view.isDestroyed || nativeControl(element)) return null
  const { state } = view
  const { doc, selection } = state
  const code = codeMenuContext(element, x, y, keyboard)
  if (element.closest('.sousarc-code') && !code) return null
  const wrapper = element.closest('.reader-table, .editor-image, hr')
  const pos = code?.pos ?? (wrapper?.parentNode
    ? view.posAtDOM(wrapper.parentNode, Array.prototype.indexOf.call(wrapper.parentNode.childNodes, wrapper)) : null)
  const node = pos === null ? null : doc.nodeAt(pos)
  const block = pos !== null && node && deletableBlock(node) ? { pos, node, doc } : null
  const cellElement = element.closest('td, th')
  const cellPos = cellElement ? view.posAtDOM(cellElement, 0) : null
  const table = block?.node.type === schema.nodes.table ? block : null

  let next = selection
  if (!keyboard && !code && !element.closest('.reader-frame-title')) {
    if (block && (block.node.type === schema.nodes.horizontal_rule || block.node.type === schema.nodes.image ||
        (table && !cellElement && !element.closest('caption')))) {
      next = NodeSelection.create(doc, block.pos)
    } else {
      const point = cellPos === null
        ? doc.resolve(view.posAtCoords({ left: x, top: y })?.pos ?? selection.head)
        : pointInCell(view, cellPos, x, y)
      if (selection instanceof TextSelection) next = selectedTextAt(view, element, x, y) ?? Selection.near(point)
      else if (selection instanceof TableRangeSelection) {
        if (cellPos === null || !selection.containsCell(point)) next = Selection.near(point)
      } else if (point.pos < selection.from || point.pos > selection.to) next = Selection.near(point)
    }
  }
  const nextState = next.eq(selection) ? state : state.apply(state.tr.setSelection(next))
  const cell = table ? axis.target(nextState, keyboard ? nextState.selection.head : cellPos ?? table.pos + 1) : null
  const hasContent = !code && !nextState.selection.empty && nextState.selection.content().size > 0
  const headingAnchor = editorHeadingAnchor(view.dom, element)
  return { block, cell, code, state: nextState, hasContent, headingAnchor }
}

function cellSelection(state: EditorState) {
  // Partial overlaps have no clipboard slice, but merge must still explain the conflict.
  if (state.selection instanceof TableRangeSelection) return 'cell-range'
  if (splitTableCell(state)) return 'merged-cell'
}

function bindItems(view: EditorView, target: NonNullable<ReturnType<typeof editorTarget>>,
  clipboard: EditorClipboard, axisActions: TableAxisActions, section: 'body' | 'cell', openFormat?: OpenFormat) {
  const { state, cell, hasContent } = target
  return editorMenuItems(section, hasContent, command => {
    if (!('operation' in command)) {
      if (command.kind === 'format') {
        const format = command.format
        return { disabled: !openFormat || !formatStatus(state, format).enabled, run: () => {
          if (sameClipboardTarget(view, state)) openFormat?.({ state: view.state, format })
        } }
      }
      if (command.kind !== 'command') throw new Error('Expected editor command')
      return { disabled: !command.command(state), run: () => {
        if (sameClipboardTarget(view, state)) command.command(view.state, view.dispatch, view)
      } }
    }
    const needsCell = command.operation === 'cut' || command.operation === 'copy'
    return { disabled: !!command.axis && (!cell || (needsCell && cell.cellKey === null)), run: () => {
      if (!sameClipboardTarget(view, state)) return
      view.focus()
      const at = cell && command.placement ? { ...cell, placement: command.placement } : cell
      const axis = command.axis && at ? { axis: command.axis, target: at } : undefined
      if (command.operation === 'insert') {
        if (axis) axisActions.insert(view, axis.target, axis.axis)
      } else void clipboard.run(command.operation, axis)
    } }
  }, section === 'cell' ? cellSelection(state) : undefined)
}

type EditorHit = MenuHit & { target?: ReturnType<typeof editorTarget> }

export function registerEditorMenu(view: EditorView, axis: TableAxisActions, clipboard: EditorClipboard,
  confirm: (block: BlockTarget) => void, headingLink?: (anchor: string) => (() => void) | undefined,
  openFormat?: OpenFormat, openImage?: OpenImage) {
  // Share one prospective selection between ancestor and descendant layers.
  const targets = new WeakMap<MenuHit, ReturnType<typeof editorTarget>>()
  const body = registerMenuLayer(view.dom, (hit: EditorHit) => {
    const target = hit.target ?? editorTarget(view, hit, axis)
    targets.set(hit, target)
    if (!target) return [{ op: 'reset' }]
    if (target.code) return []
    const items = bindItems(view, target, clipboard, axis, 'body', openFormat)
    const frame = hit.element.closest('[data-frame]')
    if (frame?.parentNode && openFormat) {
      const pos = view.posAtDOM(frame.parentNode, Array.prototype.indexOf.call(frame.parentNode.childNodes, frame))
      const format = target.state.doc.nodeAt(pos)?.type.name
      if (format === 'box' || format === 'collapse') {
        items.push({ kind: 'separator' }, {
          kind: 'action', id: 'frame-settings', label: format === 'box' ? '囲み枠の設定' : '折りたたみの設定',
          run: () => {
            if (sameClipboardTarget(view, target.state)) openFormat({ state: view.state, format, pos })
          },
        })
      }
    }
    const toggle = hit.element.closest('.reader-heading')?.parentElement
      ?.querySelector<HTMLButtonElement>(':scope > .editor-frame-toggle')
    if (toggle) items.push({ kind: 'separator' }, {
      kind: 'action', id: 'toggle-heading',
      label: toggle.getAttribute('aria-expanded') === 'true' ? '見出しを折りたたむ' : '見出しを開く',
      run: () => { if (sameClipboardTarget(view, target.state) && toggle.isConnected) toggle.click() },
    })
    const copyHeading = target.headingAnchor && headingLink?.(target.headingAnchor)
    if (copyHeading) items.push({ kind: 'separator' }, copyHeadingLinkItem(copyHeading))
    return [{ op: 'add', items }]
  })
  const inserted = registerMenuLayer(view.dom, hit => {
    const target = targets.get(hit)
    if (!target?.block) return []
    const { block, cell, code } = target
    const ops: MenuOperation[] = []
    if (code) ops.push({ op: 'reset' }, { op: 'add', items: code.items })
    if (cell) ops.push({ op: 'add', items: [{ kind: 'separator' }, ...bindItems(view, target, clipboard, axis, 'cell')] })
    const rule = block.node.type === schema.nodes.horizontal_rule
    const image = block.node.type === schema.nodes.image
    if (rule || image) ops.push({ op: 'remove', ids: formatItemIds })
    const items: MenuItem[] = [{ kind: 'separator' }]
    if (image && openImage) {
      const actions: { action: Exclude<ImageAction, 'insert'>; label: string }[] = [
        { action: 'settings', label: '画像の設定' }, { action: 'replace', label: '画像を差し替え' },
      ]
      for (const { action, label } of actions) items.push({
        kind: 'action', id: `image-${action}`, label,
        run: () => {
          if (sameClipboardTarget(view, target.state)) openImage({ state: view.state, action })
        },
      })
    }
    items.push({
      id: 'delete-block', kind: 'action', label: '削除', danger: true,
      run: () => {
        if (view.isDestroyed || view.state.doc !== block.doc) return
        if (!rule && !image && block.node.textContent.length) confirm(block)
        else removeTarget(view, block)
      },
    })
    ops.push({ op: 'add', items })
    return ops
  }, '.reader-table, .sousarc-code, .editor-image, hr')
  return () => { inserted(); body() }
}
