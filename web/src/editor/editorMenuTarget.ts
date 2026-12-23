import type { Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Selection, TextSelection, type EditorState, type Transaction } from 'prosemirror-state'
import type { HeaderPosition } from '../reader/types.ts'
import type { TableDetails } from '../reader/tableDetails.ts'
import type { EditorView } from 'prosemirror-view'
import type { MenuHit, MenuItem, MenuOperation } from '../reader/contextMenuTypes.ts'
import { registerMenuLayer } from '../reader/menuStack.ts'
import { codeMenuContext } from './codeBlock.ts'
import { deletableBlock, deleteBlock, dispatchBlockChange } from './blockDeletion.ts'
import { editorHeadingAnchor } from './editorAnchors.ts'
import { sameClipboardTarget, type EditorClipboard } from './editorClipboard.ts'
import { pointInCell, selectedTextAt } from './editorCoordinates.ts'
import { copyHeadingLinkItem, editorMenuItems, formatItemIds } from './editorMenuConfig.ts'
import { formatStatus, type OpenFormat } from './formatActions.ts'
import { changeImagePlacement, imagePlacement, isImage, type ImageAction, type OpenImage } from './imageActions.ts'
import { schema } from './schema.ts'
import type { TableAxisActions } from './tableAxisActions.ts'
import { replaceTable, setTableHeader, splitTableCell } from './tableCommands.ts'
import { makeTable, selectedTable, tableParts } from './tableModel.ts'
import { cellPointSelection, TableRangeSelection } from './tableSelection.ts'

export interface BlockTarget {
  pos: number
  node: PMNode
  doc: PMNode
}

export interface TableSettingsRequest {
  state: EditorState
  table: BlockTarget
}
export type OpenTableSettings = (request: TableSettingsRequest) => void

export function readTableDetails(node: PMNode): TableDetails {
  return {
    id: node.attrs.tableId ?? '', description: node.attrs.description ?? '',
    displayName: tableParts(node).caption?.textContent ?? '',
    headerPosition: node.attrs.headerPosition as HeaderPosition,
  }
}

export function otherTableIds(doc: PMNode, tablePos: number) {
  const ids = new Set<string>()
  doc.descendants((node, pos) => {
    if (node.type === schema.nodes.table) {
      if (pos !== tablePos && node.attrs.tableId) ids.add(node.attrs.tableId)
      return false
    }
    return true
  })
  return ids
}

// Let the original header command calculate the boundary splits and decorations.
// Commit all successful changes in a single structural replacement.
export function applyTableDetails(state: EditorState, target: BlockTarget, details: TableDetails,
  dispatch: (tr: Transaction) => void) {
  if (state.doc !== target.doc || state.doc.nodeAt(target.pos) !== target.node ||
      (details.id && otherTableIds(state.doc, target.pos).has(details.id))) return false
  const working = selectedTable(state)?.pos === target.pos ? state :
    state.apply(state.tr.setSelection(NodeSelection.create(state.doc, target.pos)))
  const table = selectedTable(working)
  if (!table) return false
  let headerChange: Transaction | undefined
  if (table.headerPosition !== details.headerPosition) {
    if (!setTableHeader(details.headerPosition)(working, tr => { headerChange = tr }) || !headerChange) return false
    if (!headerChange.docChanged) {
      dispatch(headerChange)
      return true
    }
  }
  const updated = headerChange?.doc.nodeAt(table.pos) ?? table.node
  const { rows, caption } = tableParts(updated)
  const nextCaption = details.displayName
    ? caption?.textContent === details.displayName ? caption : schema.nodes.caption.create(null, schema.text(details.displayName))
    : null
  const next = makeTable(table.node.attrs.anchor, details.headerPosition, nextCaption, rows, {
    tableId: details.id || null, description: details.description || null,
  })
  if (!next.eq(table.node)) replaceTable(working, dispatch, table, next, table.row, table.col,
    working.selection.$head.parent === table.caption && !!nextCaption)
  return true
}

export function removeTarget(view: EditorView, target: BlockTarget) {
  // Position alone can refer to a different keyed block after a replacement.
  if (view.isDestroyed || view.state.doc !== target.doc || view.state.doc.nodeAt(target.pos) !== target.node) return false
  if (target.node.type === schema.nodes.inline_image) {
    if (view.editable === false || view.composing) return false
    const tr = view.state.tr.delete(target.pos, target.pos + target.node.nodeSize)
    tr.setSelection(TextSelection.create(tr.doc, target.pos))
    dispatchBlockChange(view, tr)
    view.focus()
    return true
  }
  return deleteBlock(view, target.pos)
}

export function keyboardElement(view: EditorView) {
  const { selection } = view.state
  const node = selection instanceof NodeSelection ? view.nodeDOM(selection.from) : view.domAtPos(selection.head).node
  return (node instanceof Element ? node : node?.parentElement) ?? view.dom
}

export function nativeControl(element: Element) {
  return !!element.closest('input, select, textarea, button:not(.reader-frame-title), .editor-reference')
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
  const wrapper = element.closest('.reader-table, .editor-image, .editor-inline-image, hr')
  const pos = code?.pos ?? (wrapper?.parentNode
    ? view.posAtDOM(wrapper.parentNode, Array.prototype.indexOf.call(wrapper.parentNode.childNodes, wrapper)) : null)
  const node = pos === null ? null : doc.nodeAt(pos)
  const block = pos !== null && node && (deletableBlock(node) || isImage(node)) ? { pos, node, doc } : null
  const cellElement = element.closest('td, th')
  const cellPos = cellElement ? view.posAtDOM(cellElement, 0) : null
  const tableWrapper = element.closest('.reader-table')
  const tablePos = tableWrapper?.parentNode
    ? view.posAtDOM(tableWrapper.parentNode, Array.prototype.indexOf.call(tableWrapper.parentNode.childNodes, tableWrapper)) : null
  const tableNode = tablePos === null ? null : doc.nodeAt(tablePos)
  const table = tablePos !== null && tableNode?.type === schema.nodes.table ? { pos: tablePos, node: tableNode, doc } : null

  let next = selection
  if (!keyboard && !code && !element.closest('.reader-frame-title')) {
    if (block && (block.node.type === schema.nodes.horizontal_rule || isImage(block.node) ||
        (table && !cellElement && !element.closest('caption')))) {
      next = NodeSelection.create(doc, block.pos)
    } else {
      const point = cellPos === null
        ? doc.resolve(view.posAtCoords({ left: x, top: y })?.pos ?? selection.head)
        : pointInCell(view, cellPos, x, y)
      // A click in the bottom padding resolves to the end of the cell. Prefer
      // its own content over the first cursor in the next cell.
      const atPoint = () => cellPos === null ? Selection.near(point) : cellPointSelection(point)
      if (selection instanceof TextSelection) next = selectedTextAt(view, element, x, y) ?? atPoint()
      else if (selection instanceof TableRangeSelection) {
        if (cellPos === null || !selection.containsCell(point)) next = atPoint()
      } else if (point.pos < selection.from || point.pos > selection.to) next = atPoint()
    }
  }
  const nextState = next.eq(selection) ? state : state.apply(state.tr.setSelection(next))
  const cell = table ? axis.target(nextState, keyboard ? nextState.selection.head : cellPos ?? table.pos + 1) : null
  const hasContent = !code && !nextState.selection.empty && nextState.selection.content().size > 0
  const headingAnchor = editorHeadingAnchor(view.dom, element)
  return { block, table, cell, code, state: nextState, hasContent, headingAnchor }
}

function cellSelection(state: EditorState) {
  // Partial overlaps have no clipboard slice, but merge must still explain the conflict.
  if (state.selection instanceof TableRangeSelection) return 'cell-range'
  return splitTableCell(state) ? 'merged-cell' : undefined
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
  openFormat?: OpenFormat, openImage?: OpenImage, openTableSettings?: OpenTableSettings) {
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
    const { block, table, cell, code } = target
    const ops: MenuOperation[] = []
    if (code) ops.push({ op: 'reset' }, { op: 'add', items: code.items })
    if (cell) ops.push({ op: 'add', items: [{ kind: 'separator' },
      ...bindItems(view, target, clipboard, axis, 'cell')] })
    const rule = block.node.type === schema.nodes.horizontal_rule
    const image = isImage(block.node)
    if (rule || image) ops.push({ op: 'remove', ids: formatItemIds })
    const items: MenuItem[] = [{ kind: 'separator' }]
    if (table && openTableSettings) items.push({
      kind: 'action', id: 'table-settings', label: '表の詳細設定',
      run: () => {
        if (sameClipboardTarget(view, target.state)) openTableSettings({ state: view.state, table })
      },
    })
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
    if (image) {
      const inline = imagePlacement(block.node) === 'inline'
      const command = changeImagePlacement(inline ? 'block' : 'inline')
      items.push({
        id: inline ? 'image-to-block' : 'image-to-inline', kind: 'action',
        label: inline ? 'ブロック画像にする' : 'インライン画像にする',
        disabled: !command(target.state),
        run: () => {
          if (sameClipboardTarget(view, target.state)) {
            command(view.state, tr => dispatchBlockChange(view, tr), view)
            view.focus()
          }
        },
      })
    }
    if (image && table) items.push({
      id: 'delete-image', kind: 'action', label: '画像を削除', danger: true,
      run: () => { if (sameClipboardTarget(view, target.state)) removeTarget(view, block) },
    })
    const deletion = table ?? block
    items.push({
      id: 'delete-block', kind: 'action', label: image && table ? '表を削除' : '削除', danger: true,
      run: () => {
        if (view.isDestroyed || view.state.doc !== deletion.doc) return
        let containsImage = false
        if (deletion.node.type === schema.nodes.table) deletion.node.descendants(node => {
          if (isImage(node)) containsImage = true
          return !containsImage
        })
        if (deletion.node.type === schema.nodes.table || (!rule && !image)) {
          if (deletion.node.textContent.length || containsImage) {
            confirm(deletion)
            return
          }
        }
        removeTarget(view, deletion)
      },
    })
    ops.push({ op: 'add', items })
    return ops
  }, '.reader-table, .sousarc-code, .editor-image, .editor-inline-image, hr')
  return () => { inserted(); body() }
}
