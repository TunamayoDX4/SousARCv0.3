import { isHistoryTransaction, redoDepth } from 'prosemirror-history'
import { Fragment, Mark, Slice, type Node as PMNode } from 'prosemirror-model'
import { NodeSelection, Plugin, TextSelection, type Transaction } from 'prosemirror-state'
import { Mapping, ReplaceStep, dropPoint } from 'prosemirror-transform'
import { normalizeTableSlice, rejectedTableSlice, inlineCellSlice } from './tableClipboard.ts'
import { referenceInfo, textWithBreaks } from './adapter.ts'
import { dispatchBlockChange } from './blockDeletion.ts'
import { afterBlock } from './blockPosition.ts'
import { insertBlock } from './commands.ts'
import { isList } from './listTree.ts'
import { cellAtPosition } from './tableModel.ts'
import { newKey, schema, unmarkedInline, wrappers } from './schema.ts'
import { repairRuby } from './rubyIdentity.ts'
import { isRegion, readRegion } from './functionRegion.ts'
import { mapRangeExports } from './referenceRanges.ts'

type Occurrence = {
  from: number
  to: number
  key: string | null
  outputIndex?: number
  attr?: 'anchor' | 'key'
  mark?: Mark
  depth?: number
}

// One occurrence per SSDF node, including one range for the whole lifetime of each open wrapper.
// A disjoint continuation (after a split or partial mark change) is a new SSDF node.
function occurrences(doc: PMNode): Occurrence[] {
  const result: Occurrence[] = []
  function outputs(node: PMNode, from: number) {
    if (!isRegion(node)) return
    readRegion(node).outputs.forEach(({ key }, outputIndex) => result.push({ from, to: from + 1, key, outputIndex }))
  }
  doc.descendants((node, pos) => {
    outputs(node, pos)
    const attr = 'anchor' in node.attrs ? 'anchor' : 'key' in node.attrs ? 'key' : undefined
    if (attr) result.push({ from: pos, to: pos + 1, key: node.attrs[attr], attr })
    if (!node.isTextblock) return
    if (!node.type.allowsMarkType(schema.marks.text_key)) return false
    let open: Occurrence[] = []
    let leaf: Occurrence | undefined
    node.forEach((child, offset, index) => {
      const from = pos + 1 + offset, to = from + child.nodeSize
      if (unmarkedInline(child)) {
        outputs(child, from)
        result.push({ from, to, key: child.attrs.key, attr: 'key' })
        open = []
        leaf = undefined
        return
      }
      const path = wrappers(child.marks)
      let shared = 0
      while (shared < open.length && shared < path.length && open[shared].mark!.eq(path[shared])) {
        open[shared++].to = to
      }
      open.length = shared
      for (let depth = shared; depth < path.length; depth++) {
        const mark = path[depth]
        const wrapper = { from, to, key: mark.attrs.key, mark, depth }
        result.push(wrapper)
        open.push(wrapper)
      }
      if (child.isText || child.type === schema.nodes.hard_break || child.attrs.leaf) {
        // A text/code leaf spans its hard breaks, with the same wrappers and key throughout.
        if (leaf && Mark.sameSet(node.child(index - 1).marks, child.marks)) leaf.to = to
        else {
          const mark = schema.marks.text_key.isInSet(child.marks)
          leaf = { from, to, key: mark?.attrs.key ?? null, mark }
          result.push(leaf)
        }
      } else leaf = undefined
    })
    return false
  })
  return result
}

function repair(tr: Transaction, before: PMNode, mapping: Mapping) {
  const all = occurrences(tr.doc)
  const owners = new Map<string, Occurrence>()
  const duplicates = new Map<string, Occurrence[]>()
  for (const item of all) {
    if (!item.key) continue
    const first = owners.get(item.key)
    if (!first) owners.set(item.key, item)
    else {
      const group = duplicates.get(item.key) ?? [first]
      group.push(item)
      duplicates.set(item.key, group)
    }
  }
  // When a copy was inserted before its source, the mapped original gets first claim.
  // In a move only one occurrence survives. On a split the original start stays in the left piece.
  if (duplicates.size) {
    for (const old of occurrences(before)) {
      if (!old.key) continue
      const group = duplicates.get(old.key)
      if (!group) continue
      const pos = mapping.map(old.from, 1)
      const original = group.find(item => item.from <= pos && pos < item.to)
      if (original) owners.set(old.key, original)
    }
  }
  for (const item of all) {
    let key = item.key
    if (!key || owners.get(key) !== item) {
      do { key = newKey() } while (owners.has(key))
      owners.set(key, item)
    }
    if (key === item.key && (item.depth === undefined || item.mark?.attrs.depth === item.depth)) continue
    if (item.attr) tr.setNodeAttribute(item.from, item.attr, key)
    else if (item.outputIndex !== undefined) {
      const outputs = readRegion(tr.doc.nodeAt(item.from)!).outputs.slice()
      outputs[item.outputIndex] = { ...outputs[item.outputIndex], key }
      tr.setNodeAttribute(item.from, 'outputs', outputs)
    } else {
      const mark = item.mark
      if (mark) tr.removeMark(item.from, item.to, mark)
      const type = mark?.type ?? schema.marks.text_key
      tr.addMark(item.from, item.to, type.create({ ...mark?.attrs, key, depth: item.depth }))
    }
  }
}

function repairTableIds(tr: Transaction, before: PMNode) {
  const originals = new Set<string>()
  before.descendants(node => {
    if (node.type === schema.nodes.table) originals.add(node.attrs.anchor)
  })
  const ids = new Set<string>()
  const copies: { pos: number; id: string }[] = []
  tr.doc.descendants((node, pos) => {
    if (node.type !== schema.nodes.table || !node.attrs.tableId) return
    const id: string = node.attrs.tableId
    if (originals.has(node.attrs.anchor)) ids.add(id)
    else copies.push({ pos, id })
  })
  for (const { pos, id } of copies) {
    if (ids.has(id)) tr.setNodeAttribute(pos, 'tableId', null)
    else ids.add(id)
  }
}

// Rekey at the clipboard boundary, before identical adjacent text has a chance to merge.
// Keep a shared wrapper shared throughout a slice, including nested wrappers of the same type.
export function freshSlice(slice: Slice, inherited: readonly Mark[] = []): Slice {
  const keys = new Map<string, string>()
  function fresh(key: string | null) {
    if (!key) return newKey()
    if (!keys.has(key)) keys.set(key, newKey())
    return keys.get(key)!
  }
  function copy(node: PMNode): PMNode {
    // An in-memory drag copy bypasses HTML parsing. Block references still copy as placeholders.
    if (node.type === schema.nodes.block_reference) {
      return schema.nodes.paragraph.create({ key: newKey() }, textWithBreaks(node.textContent, []))
    }
    const marks = unmarkedInline(node) ? [] : node.marks.map(mark => 'key' in mark.attrs && !inherited.includes(mark)
      ? mark.type.create({ ...mark.attrs, key: fresh(mark.attrs.key) }) : mark)
    if (node.isText) return node.mark(marks)
    const attrs = { ...node.attrs }
    for (const name of ['anchor', 'key']) if (name in attrs) attrs[name] = newKey()
    return node.type.create(attrs, node.children.map(copy), marks)
  }
  return new Slice(Fragment.fromArray(slice.content.content.map(copy)), slice.openStart, slice.openEnd)
}

// Fragment joins adjacent text immediately. Inserting an existing inline node can thus erase
// the duplication boundary before repair sees the resulting document. Recover it from the
// original ReplaceStep. Typed text has a new node object, even when its marks were inherited.
function separateInlineCopies(transactions: readonly Transaction[], mapping: Mapping, tr: Transaction) {
  let mapIndex = 0
  for (const transaction of transactions) {
    for (const [i, step] of transaction.steps.entries()) {
      const index = mapIndex++
      if (!(step instanceof ReplaceStep) || step.from !== step.to || !step.slice.content.firstChild?.isInline) continue
      const inserted = step.slice.content.content
      if (!inserted.some(node => node.marks.some(mark => mark.attrs.key))) continue
      const nodes = new Set(inserted)
      const surviving = new Set<PMNode>()
      const original = mapping.slice(index)
      transaction.docs[i].descendants((node, pos) => {
        if (nodes.has(node) && original.map(pos, 1) < original.map(pos + node.nodeSize, -1)) surviving.add(node)
      })
      if (!surviving.size) continue
      const copied = freshSlice(step.slice).content
      const subsequent = mapping.slice(index + 1)
      step.slice.content.forEach((node, offset, child) => {
        if (!surviving.has(node)) return
        const from = subsequent.map(step.from + offset, 1)
        const to = subsequent.map(step.from + offset + node.nodeSize, -1)
        if (to <= from) return
        node.marks.forEach((mark, m) => {
          if (!('key' in mark.attrs) || !tr.doc.rangeHasMark(from, to, mark)) return
          tr.removeMark(from, to, mark)
          tr.addMark(from, to, copied.child(child).marks[m])
        })
      })
    }
  }
}

export const identityPlugin = new Plugin({
  filterTransaction(tr) {
    return !tr.docChanged || referenceInfo(tr.doc).count <= 512
  },
  appendTransaction(transactions, before, after) {
    if (!transactions.some(tr => tr.docChanged)) return
    const mapping = new Mapping()
    transactions.forEach(tr => mapping.appendMapping(tr.mapping))
    const tr = after.tr
    separateInlineCopies(transactions, mapping, tr)
    // Strip marks from SSDF image, function and reference atoms
    // even when a generic mark transaction or a DOM parse applies them to a range.
    tr.doc.descendants((node, pos) => {
      if (unmarkedInline(node) && node.marks.length) tr.removeMark(pos, pos + node.nodeSize)
    })
    repairRuby(tr, before.doc, mapping)
    repair(tr, before.doc, mapping)
    repairTableIds(tr, before.doc)
    mapRangeExports(tr, before.doc, mapping, transactions)
    const { minimum } = referenceInfo(tr.doc)
    if (tr.doc.attrs.version < minimum) tr.setDocAttribute('version', minimum)
    // Redo can land in the repaired text or on the next block. A placement
    // change can delete and split before inserting the function, or wrap
    // the inline atom in a new paragraph when there is no adjacent one.
    const history = transactions.find(isHistoryTransaction)
    if (history && redoDepth(after) < redoDepth(before)) {
      const replacements = history.steps.filter(step => step instanceof ReplaceStep)
      const step = replacements.at(-1)
      if (step && !step.slice.openStart && !step.slice.openEnd && step.slice.content.childCount === 1) {
        const first = step.slice.content.firstChild!
        const wrapped = first.type === schema.nodes.paragraph && first.childCount === 1 &&
          first.firstChild!.type === schema.nodes.inline_function
        const atom = wrapped ? first.firstChild! : first
        const pos = step.from + (wrapped ? 1 : 0)
        const target = tr.doc.nodeAt(pos)
        const reference = replacements.length === 1 && atom.type === schema.nodes.inline_reference &&
          target?.type === atom.type
        if (reference || (isRegion(atom) && target?.eq(atom))) tr.setSelection(NodeSelection.create(tr.doc, pos))
      }
    }
    if (after.storedMarks) {
      const cursor = tr.selection instanceof TextSelection && tr.selection.$cursor
      const ruby = schema.marks.ruby
      const active = ruby && cursor ? ruby.isInSet(cursor.marks()) : undefined
      const stored = after.storedMarks.flatMap(mark => mark.type !== ruby ? [mark] :
        active && active.attrs.key === mark.attrs.key ? [active] : [])
      if (tr.docChanged || !Mark.sameSet(stored, after.storedMarks)) tr.ensureMarks(stored)
    }
    return tr.docChanged || tr.storedMarksSet || tr.selectionSet ? tr : undefined
  },
  props: {
    clipboardTextParser(text, $context, _plain, view) {
      // Plain text inherits the insertion context. It owns fresh leaves, and may continue
      // the surrounding keyed strong/emphasis/link across the paste in the same paragraph.
      const normalized = text.replace(/\r\n?/g, '\n')
      const multiline = /[\n\u2028\u2029]/u.test(normalized)
      const marks = (view.state.storedMarks ?? $context.marks()).filter(mark =>
        mark.type !== schema.marks.text_key && (!multiline || mark.type !== schema.marks.ruby))
      if (cellAtPosition($context) && $context.parent.isTextblock) return new Slice(Fragment.fromArray(textWithBreaks(normalized, marks)), 0, 0)
      // Headings and captions only accept text. Keep their existing line-by-line paste.
      const separator = $context.parent.isTextblock && !$context.parent.type.allowsMarkType(schema.marks.text_key)
        ? '\n' : /\n[^\S\n]*\n/u
      const blocks = normalized.split(separator).map(paragraph =>
        schema.nodes.paragraph.create(null, textWithBreaks(paragraph, marks)))
      return Slice.maxOpen(Fragment.fromArray(blocks))
    },
    transformPasted(slice, view) {
      const normalized = normalizeTableSlice(slice)
      if (normalized === rejectedTableSlice || slice === view.dragging?.slice) return normalized
      // Only the plain-text parser reuses these exact mark objects. HTML marks are parsed
      // independently, including marks with the same key copied from this document.
      const inherited = (view.state.storedMarks ?? view.state.selection.$from.marks())
        .filter(mark => mark.type !== schema.marks.text_key)
      return freshSlice(normalized, inherited)
    },
    handlePaste(view, _event, slice) {
      if (slice === rejectedTableSlice) return true
      if (!slice.content.size) return false
      const { empty, $from, $to } = view.state.selection
      const source = cellAtPosition($from), destination = cellAtPosition($to)
      if (source && source.slot === destination?.slot) {
        slice = inlineCellSlice(slice)
        if (slice === rejectedTableSlice || !slice.content.size) return true
      }
      // A copied text range includes the enclosing section. Only treat a
      // top-level list pasted at an empty paragraph as a block edit.
      const listPaste = empty && $from.parent.type === schema.nodes.paragraph &&
        !$from.parent.content.size && isList(slice.content.firstChild)
      if (listPaste && slice.openStart && $from.node(-1).type === schema.nodes.list_item &&
          slice.content.content.some(node => isList(node) && node.type !== $from.node(-2).type)) {
        // Stop replaceSelection from fitting the items into a different list
        // type. Leave the end open so the cursor stays after the pasted text.
        slice = new Slice(slice.content, 0, slice.openEnd)
      }
      const pasted = slice.content.childCount === 1 ? slice.content.firstChild : null
      if (pasted?.type === schema.nodes.image) {
        const { state } = view
        const dispatch = (tr: Transaction) => dispatchBlockChange(view, tr.setMeta('paste', true).setMeta('uiEvent', 'paste'))
        // A heading, caption, or code block cannot contain an image. Insert at the
        // same block boundary as the ribbon, preserving that text.
        if ($from.parent.isTextblock && $from.parent.type !== schema.nodes.paragraph) {
          return insertBlock(pasted)(state, dispatch)
        }
        const tr = state.tr.replaceSelection(slice)
        if (tr.selection instanceof NodeSelection && tr.selection.node.attrs.key === pasted.attrs.key) {
          const next = afterBlock(tr.doc, tr.selection.to)
          if (next) tr.setSelection(next)
        }
        dispatch(tr)
        return true
      }
      // Native plain-text paste normally overwrites the single pasted node's marks with
      // the cursor's marks, which would also overwrite its new text key.
      const tr = view.state.tr.replaceSelection(slice).setMeta('paste', true).setMeta('uiEvent', 'paste')
      if (listPaste) dispatchBlockChange(view, tr)
      else view.dispatch(tr.scrollIntoView())
      return true
    },
    handleDrop(view, event, slice, moved) {
      if (slice === rejectedTableSlice) return true
      if (moved || !view.dragging) return false
      const hit = view.posAtCoords({ left: event.clientX, top: event.clientY })
      if (!hit) return false
      const pos = dropPoint(view.state.doc, hit.pos, slice) ?? hit.pos
      view.dispatch(view.state.tr.replaceRange(pos, pos, freshSlice(slice)).scrollIntoView().setMeta('uiEvent', 'drop'))
      view.focus()
      return true
    },
  },
})
