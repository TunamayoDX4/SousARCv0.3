import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Selection, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import type { MenuHit, MenuOperation } from '../reader/contextMenuTypes.ts'
import { registerMenuLayer } from '../reader/menuStack.ts'
import { codeMenuContext } from './codeBlock.ts'
import { deletableBlock, deleteBlock } from './blockDeletion.ts'
import { sameClipboardTarget, type EditorClipboard } from './editorClipboard.ts'
import { editorMenuItems, formatItemIds } from './editorMenuConfig.ts'
import { schema } from './schema.ts'
import type { TableAxisActions, TableAxisTarget } from './tableAxisActions.ts'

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
  return !!element.closest('input, select, textarea, button')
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
  const wrapper = element.closest('.reader-table, hr')
  const pos = code?.pos ?? (wrapper?.parentNode
    ? view.posAtDOM(wrapper.parentNode, Array.prototype.indexOf.call(wrapper.parentNode.childNodes, wrapper)) : null)
  const node = pos === null ? null : doc.nodeAt(pos)
  const block = pos !== null && node && deletableBlock(node) ? { pos, node, doc } : null
  const cellElement = element.closest('td, th')
  const cellPos = cellElement ? view.posAtDOM(cellElement, 0) : null
  const table = block?.node.type === schema.nodes.table ? block : null
  const cell = table ? axis.target(state, keyboard ? selection.head : cellPos ?? table.pos + 1) : null

  let next = selection
  if (!keyboard && !code) {
    let point = view.posAtCoords({ left: x, top: y })?.pos ?? cellPos ?? selection.head
    // The nearest text can belong to another cell when hitting the padding.
    if (cellPos !== null) point = Math.max(cellPos, Math.min(point, doc.resolve(cellPos).end()))
    const inside = selection.ranges.some(({ $from, $to }) => $from.pos <= point && point <= $to.pos)
    if (block && (block.node.type === schema.nodes.horizontal_rule || (table && !cellElement && !element.closest('caption')))) {
      next = NodeSelection.create(doc, block.pos)
    } else if (!inside) next = Selection.near(doc.resolve(point))
  }
  return { block, cell, code, state: next.eq(selection) ? state : state.apply(state.tr.setSelection(next)) }
}

function bindItems(view: EditorView, state: EditorState, cell: TableAxisTarget | null,
  clipboard: EditorClipboard, axisActions: TableAxisActions, section: 'body' | 'cell') {
  const selected = !state.selection.empty && state.selection.content().size > 0
  return editorMenuItems(section, selected, command => {
    if (!('operation' in command)) {
      if (command.kind !== 'command') throw new Error('Expected editor formatting command')
      return { disabled: !command.command(state), run: () => {
        if (sameClipboardTarget(view, state)) command.command(view.state, view.dispatch, view)
      } }
    }
    const needsCell = command.operation === 'cut' || command.operation === 'copy'
    return { disabled: !!command.axis && (!cell || (needsCell && cell.cellKey === null)), run: () => {
      if (!sameClipboardTarget(view, state)) return
      view.focus()
      const axis = command.axis && cell ? { axis: command.axis, target: cell } : undefined
      if (command.operation === 'insert') {
        if (axis) axisActions.insert(view, axis.target, axis.axis)
      } else void clipboard.run(command.operation, axis)
    } }
  })
}

type EditorHit = MenuHit & { target?: ReturnType<typeof editorTarget> }

export function registerEditorMenu(view: EditorView, axis: TableAxisActions, clipboard: EditorClipboard,
  confirm: (block: BlockTarget) => void) {
  // Share one prospective selection between ancestor and descendant layers.
  const targets = new WeakMap<MenuHit, ReturnType<typeof editorTarget>>()
  const body = registerMenuLayer(view.dom, (hit: EditorHit) => {
    const target = hit.target ?? editorTarget(view, hit, axis)
    targets.set(hit, target)
    if (!target) return [{ op: 'reset' }]
    if (target.code) return []
    return [{ op: 'add', items: bindItems(view, target.state, target.cell, clipboard, axis, 'body') }]
  })
  const inserted = registerMenuLayer(view.dom, hit => {
    const target = targets.get(hit)
    if (!target?.block) return []
    const { block, state, cell, code } = target
    const ops: MenuOperation[] = []
    if (code) ops.push({ op: 'reset' }, { op: 'add', items: code.items })
    if (cell) ops.push({ op: 'add', items: bindItems(view, state, cell, clipboard, axis, 'cell') })
    const rule = block.node.type === schema.nodes.horizontal_rule
    if (rule) ops.push({ op: 'remove', ids: formatItemIds })
    ops.push({ op: 'add', items: [{ kind: 'separator' }, {
      id: 'delete-block', kind: 'action', label: '削除', danger: true,
      run: () => {
        if (view.isDestroyed || view.state.doc !== block.doc) return
        if (!rule && block.node.textContent.length) confirm(block)
        else removeTarget(view, block)
      },
    }] })
    return ops
  }, '.reader-table, .sousarc-code, hr')
  return () => { inserted(); body() }
}
