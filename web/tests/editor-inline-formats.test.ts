import assert from 'node:assert/strict'
import { test } from 'node:test'
import { history, redo, undo, undoDepth } from 'prosemirror-history'
import { type Mark, type Node as PMNode } from 'prosemirror-model'
import { EditorState, TextSelection, type Command, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { editorInputPlugin } from '../src/editor/editorInput.ts'
import { freshSlice, identityPlugin } from '../src/editor/identity.ts'
import { inlineDeletionPlugin } from '../src/editor/inlineDeletion.ts'
import { applyColor, applyRuby, colorSelection, inlineFormatPlugin, rubySelection } from '../src/editor/inlineFormats.ts'
import { newKey, schema, wrappers } from '../src/editor/schema.ts'
import { makeTable } from '../src/editor/tableModel.ts'
import { TableRangeSelection } from '../src/editor/tableSelection.ts'

const { nodes: n, marks: m } = schema
const blue = '#3366cc', yellow = '#fff0aa', red = '#aa2200'
const text = (value: string, marks: Mark[] = []) => schema.text(value, [...marks, m.text_key.create({ key: newKey() })])
const paragraph = (...children: PMNode[]) => n.paragraph.create({ key: newKey() }, children)

function edit(...blocks: PMNode[]) {
  const root = n.root_section.create({ anchor: newKey() }, [n.root_heading.create(null, schema.text('本文')), ...blocks])
  let state = EditorState.create({ doc: n.doc.create(null, root), plugins: [history(), identityPlugin,
    inlineDeletionPlugin, inlineFormatPlugin, editorInputPlugin] })
  const dispatch = (tr: Transaction) => { state = state.apply(tr); state.doc.check() }
  const select = (from: number, to = from) => dispatch(state.tr.setSelection(TextSelection.create(state.doc, from, to)))
  const run = (command: Command) => assert.equal(command(state, dispatch), true)
  const view = { get state() { return state }, dispatch } as EditorView
  const at = (type: string, index = 0) => {
    const starts: number[] = []
    state.doc.descendants((node, pos) => { if (node.type.name === type) starts.push(pos + 1) })
    return starts[index]
  }
  return { get state() { return state }, get doc() { return state.doc }, dispatch, select, run, view, at,
    key(key: string, shiftKey = false) {
      assert.ok(editorInputPlugin.props.handleKeyDown!.call(editorInputPlugin, view, { key, shiftKey } as KeyboardEvent))
    } }
}

// Count SSDF ruby occurrences using the same contiguous wrapper paths as serialization.
function rubies(doc: PMNode) {
  const result: { key: string; reading: string; base: string }[] = []
  doc.descendants(parent => {
    if (!parent.isTextblock) return
    let previous: Mark[] = []
    parent.forEach(node => {
      const path = wrappers(node.marks)
      const index = path.findIndex(mark => mark.type === m.ruby)
      if (index >= 0) {
        if (path.slice(0, index + 1).every((mark, i) => previous[i]?.eq(mark))) {
          result.at(-1)!.base += node.textContent
        } else {
          const { key, reading } = path[index].attrs
          result.push({ key, reading, base: node.textContent })
        }
      }
      previous = path
    })
    return false
  })
  return result
}

function checkRuby(doc: PMNode, reading: string, base: string) {
  const entries = rubies(doc)
  assert.equal(entries.length, 1)
  assert.equal(entries[0].reading, reading)
  assert.equal(entries[0].base, base)
  assert.ok(entries[0].key)
  return entries[0].key
}

test('one ruby spans differently styled text and keeps its key through re-edit and undo', () => {
  const bold = m.strong.create({ key: newKey(), depth: 0 })
  const e = edit(paragraph(text('月', [bold]), text('影')))
  const start = e.at('paragraph')
  e.select(start, start + 2)
  assert.deepEqual(rubySelection(e.state), { base: '月影', reading: null })
  for (const invalid of ['', ' ', 'つき\nかげ', '\u2028つきかげ', '\u2029つきかげ', '\u0000つきかげ']) {
    assert.equal(applyRuby(invalid)(e.state, e.dispatch), false)
  }
  e.run(applyRuby('つきかげ'))
  const key = checkRuby(e.doc, 'つきかげ', '月影')
  assert.equal(e.doc.resolve(start).nodeAfter?.marks[0].type, m.ruby)
  assert.ok(m.strong.isInSet(e.doc.resolve(start).nodeAfter!.marks))
  e.select(start + 1, start + 2)
  assert.deepEqual(rubySelection(e.state), { base: '月影', reading: 'つきかげ' })
  e.run(applyRuby('げつえい'))
  assert.equal(checkRuby(e.doc, 'げつえい', '月影'), key)
  assert.equal(undoDepth(e.state), 2)
  e.select(start + 1)
  e.run(applyRuby(null))
  assert.deepEqual(rubies(e.doc), [])
  e.run(undo)
  assert.equal(checkRuby(e.doc, 'げつえい', '月影'), key)
  e.run(redo)
  assert.deepEqual(rubies(e.doc), [])
})

test('partial changes of outer colors and styles keep one ruby', () => {
  const color = m.text_color.create({ key: newKey(), depth: 0, color: blue })
  const bold = m.strong.create({ key: newKey(), depth: 1 })
  const e = edit(paragraph(text('月影', [color, bold])))
  const start = e.at('paragraph')
  e.select(start, start + 2)
  e.run(applyRuby('つきかげ'))
  const key = checkRuby(e.doc, 'つきかげ', '月影')
  assert.deepEqual(wrappers(e.doc.resolve(start).nodeAfter!.marks).map(mark => mark.type.name), ['text_color', 'strong', 'ruby'])
  e.select(start + 1, start + 2)
  e.run(applyColor('text_color', red))
  assert.equal(checkRuby(e.doc, 'つきかげ', '月影'), key)
  e.run(applyColor('background_color', yellow))
  assert.equal(checkRuby(e.doc, 'つきかげ', '月影'), key)
  assert.equal(colorSelection(e.state, 'text_color'), red)
  assert.equal(colorSelection(e.state, 'background_color'), yellow)
  e.select(start, start + 2)
  assert.equal(colorSelection(e.state, 'text_color'), 'mixed')
  assert.equal(colorSelection(e.state, 'background_color'), 'mixed')
  e.run(applyColor('text_color', null))
  e.dispatch(e.state.tr.removeMark(start + 1, start + 2, m.strong))
  assert.equal(checkRuby(e.doc, 'つきかげ', '月影'), key)
  assert.equal(colorSelection(e.state, 'text_color'), null)
  assert.equal(colorSelection(e.state, 'background_color'), 'mixed')
  assert.ok(m.strong.isInSet(e.doc.resolve(start).nodeAfter!.marks))
  assert.equal(m.strong.isInSet(e.doc.resolve(start + 1).nodeAfter!.marks), undefined)
})

test('editing within a ruby keeps the reading and deleting all base text clears it', () => {
  const e = edit(paragraph(text('月影')))
  const start = e.at('paragraph')
  e.select(start, start + 2)
  e.run(applyRuby('つきかげ'))
  e.select(start + 1)
  e.dispatch(e.state.tr.insertText('の'))
  checkRuby(e.doc, 'つきかげ', '月の影')
  e.select(start + 1, start + 2)
  e.dispatch(e.state.tr.deleteSelection())
  checkRuby(e.doc, 'つきかげ', '月影')
  e.select(start, start + 2)
  e.dispatch(e.state.tr.deleteSelection())
  e.dispatch(e.state.tr.insertText('新'))
  assert.deepEqual(rubies(e.doc), [])
})

for (const shift of [false, true]) {
  test(`${shift ? 'Shift-Enter' : 'Enter'} keeps a single reading and typing after the break stays plain`, () => {
    const e = edit(paragraph(text('月影')))
    const start = e.at('paragraph')
    e.select(start, start + 2)
    e.run(applyRuby('つきかげ'))
    const key = checkRuby(e.doc, 'つきかげ', '月影')
    e.select(start + 1)
    e.key('Enter', shift)
    assert.equal(checkRuby(e.doc, 'つきかげ', '月'), key)
    const afterBreak = e.state.selection.from
    e.run(undo)
    assert.equal(checkRuby(e.doc, 'つきかげ', '月影'), key)
    e.run(redo)
    e.select(afterBreak)
    e.dispatch(e.state.tr.insertText('新'))
    assert.equal(checkRuby(e.doc, 'つきかげ', '月'), key)
    assert.equal(e.doc.textContent, shift ? '本文月\n新影' : '本文月新影')
    if (shift) {
      e.select(start, start + 4)
      assert.equal(rubySelection(e.state), null)
      assert.equal(applyRuby('つきかげ')(e.state), false)
    } else assert.equal(e.doc.firstChild?.childCount, 3)
  })
}

test('a copied compound or partially selected ruby gets a distinct key per pasted base', () => {
  const e = edit(paragraph(text('月'), text('影')))
  const start = e.at('paragraph')
  e.select(start, start + 2)
  e.run(applyRuby('つきかげ'))
  e.run(applyColor('text_color', blue))
  e.run(applyColor('background_color', yellow))
  const original = checkRuby(e.doc, 'つきかげ', '月影')
  const entire = e.state.selection.content()
  e.select(start + 1, start + 2)
  const partial = e.state.selection.content()
  e.select(start + 2)
  e.dispatch(e.state.tr.replaceSelection(freshSlice(entire)))
  e.dispatch(e.state.tr.replaceSelection(freshSlice(partial)))
  const entries = rubies(e.doc)
  assert.deepEqual(entries.map(({ base, reading }) => [base, reading]), [
    ['月影', 'つきかげ'], ['月影', 'つきかげ'], ['影', 'つきかげ'],
  ])
  assert.equal(entries[0].key, original)
  assert.equal(new Set(entries.map(({ key }) => key)).size, 3)
  e.select(start, start + 5)
  assert.equal(colorSelection(e.state, 'text_color'), blue)
  assert.equal(colorSelection(e.state, 'background_color'), yellow)
})

test('rectangle colors apply to text in every selected cell and skip empty cells', () => {
  const cell = (...nodes: PMNode[]) => n.table_cell.create({ key: newKey() }, nodes)
  const row = (...cells: PMNode[]) => n.table_row.create({ key: newKey() }, cells)
  const image = n.inline_image.create({ key: newKey(), image_key: '01234567-89ab-7cde-8fab-0123456789ab' })
  const mixed = cell(text('星空'), image, text('星影'))
  const table = makeTable(newKey(), 'first_row', n.caption.create(null, schema.text('表題')), [
    row(cell(text('月影')), cell()), row(cell(n.hard_break.create()), mixed),
  ])
  const e = edit(paragraph(text('外')), table, paragraph(text('外')))
  const header = e.at('table_header'), last = e.at('table_cell', 1)
  e.select(header, header + 2)
  e.run(applyRuby('つきかげ'))
  e.run(applyColor('text_color', red))
  const selection = TableRangeSelection.between(e.doc.resolve(last), e.doc.resolve(header))!
  e.dispatch(e.state.tr.setSelection(selection))
  assert.equal(rubySelection(e.state), null)
  assert.equal(colorSelection(e.state, 'text_color'), 'mixed')
  assert.equal(colorSelection(e.state, 'background_color'), null)
  e.run(applyColor('text_color', blue))
  e.run(applyColor('background_color', yellow))
  assert.equal(colorSelection(e.state, 'text_color'), blue)
  assert.equal(colorSelection(e.state, 'background_color'), yellow)
  const after = e.doc.resolve(last).parent
  assert.deepEqual(after.child(1).toJSON(), image.toJSON())
  assert.equal(m.text_color.isInSet(after.child(2).marks)?.attrs.color, blue)
  assert.ok(e.state.selection.eq(selection))
  checkRuby(e.doc, 'つきかげ', '月影')
  assert.deepEqual(wrappers(e.doc.resolve(e.at('table_cell')).parent.firstChild!.marks), [])
  assert.deepEqual(e.doc.resolve(e.at('table_header', 1)).parent.children, [])
  e.run(applyColor('background_color', null))
  assert.equal(colorSelection(e.state, 'background_color'), null)
  e.run(undo)
  assert.equal(colorSelection(e.state, 'background_color'), yellow)
  assert.deepEqual(wrappers(e.doc.resolve(e.at('paragraph')).nodeAfter!.marks), [])

  const caption = e.at('caption')
  e.select(caption, caption + 2)
  assert.equal(colorSelection(e.state, 'text_color'), undefined)
  assert.equal(applyColor('text_color', blue)(e.state), false)
  assert.equal(rubySelection(e.state), null)
})

test('a caret sets or clears the color for new text without recoloring adjacent text', () => {
  const e = edit(paragraph(text('月')))
  const start = e.at('paragraph')
  e.select(start + 1)
  assert.equal(colorSelection(e.state, 'text_color'), null)
  const before = e.doc
  e.run(applyColor('text_color', blue))
  assert.equal(e.doc, before)
  assert.equal(colorSelection(e.state, 'text_color'), blue)
  e.dispatch(e.state.tr.insertText('影'))
  e.run(applyColor('text_color', null))
  e.dispatch(e.state.tr.insertText('。'))
  for (const [i, expected] of [undefined, blue, undefined].entries()) {
    assert.equal(m.text_color.isInSet(e.doc.resolve(start + i).nodeAfter!.marks)?.attrs.color, expected)
  }
  e.run(undo)
  assert.equal(e.doc.textContent, '本文月影')
  e.select(e.at('root_heading'))
  assert.equal(colorSelection(e.state, 'background_color'), undefined)
  assert.equal(applyColor('background_color', yellow)(e.state), false)
})

test('a selection crossing only part of an existing ruby cannot split its reading', () => {
  const e = edit(paragraph(text('春月影秋')))
  const start = e.at('paragraph')
  e.select(start + 1, start + 3)
  e.run(applyRuby('つきかげ'))
  for (const offset of [0, 2]) {
    e.select(start + offset, start + offset + 2)
    assert.equal(rubySelection(e.state), null)
    assert.equal(applyRuby('よみ')(e.state, e.dispatch), false)
  }
  checkRuby(e.doc, 'つきかげ', '月影')
})

for (const target of ['paragraph', 'table_cell', 'table_header'] as const) {
  test(`${target} allows a ruby beside an image but rejects a reading spanning it`, () => {
    const image = n.inline_image.create({ key: newKey(), image_key: '01234567-89ab-7cde-8fab-0123456789ab' })
    const content = [text('月影'), image, text('星空')]
    const block = target === 'paragraph' ? paragraph(...content) : makeTable(newKey(),
      target === 'table_header' ? 'first_row' : 'none', null,
      [n.table_row.create({ key: newKey() }, n.table_cell.create({ key: newKey() }, content))])
    const e = edit(block)
    const start = e.at(target)
    e.select(start, start + 5)
    assert.equal(rubySelection(e.state), null)
    assert.equal(applyRuby('つきかげ')(e.state, e.dispatch), false)
    e.run(applyColor('text_color', blue))
    e.run(applyColor('background_color', yellow))
    assert.equal(colorSelection(e.state, 'text_color'), blue)
    assert.equal(colorSelection(e.state, 'background_color'), yellow)
    assert.deepEqual(e.doc.nodeAt(start + 2)?.toJSON(), image.toJSON())
    e.select(start + 2, start + 3)
    assert.equal(colorSelection(e.state, 'text_color'), undefined)
    assert.equal(applyColor('text_color', red)(e.state, e.dispatch), false)
    e.select(start, start + 2)
    e.run(applyRuby('つきかげ'))
    const key = checkRuby(e.doc, 'つきかげ', '月影')
    e.select(start + 3, start + 5)
    e.run(applyRuby('ほしぞら'))
    assert.deepEqual(rubies(e.doc).map(({ base, reading }) => [base, reading]),
      [['月影', 'つきかげ'], ['星空', 'ほしぞら']])
    assert.notEqual(rubies(e.doc)[1].key, key)
    e.select(start + 1, start + 4)
    assert.equal(rubySelection(e.state), null)
    assert.equal(applyRuby('よみ')(e.state, e.dispatch), false)
    e.run(undo)
    assert.equal(checkRuby(e.doc, 'つきかげ', '月影'), key)
  })
}
