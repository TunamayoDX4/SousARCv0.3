import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { test } from 'node:test'
import { redo, undo } from 'prosemirror-history'
import { NodeSelection, TextSelection, type Command, type EditorState, type Transaction } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { docToBody, functionPositions } from '../src/editor/adapter.ts'
import { prepareDraft } from '../src/editor/bodyFunctionDraft.ts'
import { applyBodyFunction, editBodyFunction, placeholderOutput, prepareBodyFunction } from '../src/editor/bodyFunctions.ts'
import { confirmFunctionLoss, copyFunctionValues, displayedFunctions, replaceSelectedFunctions } from '../src/editor/functionClipboard.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { tablesIn } from '../src/functions/values.ts'
import type { EditableBody } from '../src/reader/types.ts'

function fixture(): EditableBody {
  return JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/body-functions.json', import.meta.url), 'utf8'))
}

function run(state: EditorState, command: Command) {
  let next: EditorState | undefined
  assert.ok(command(state, tr => { next = state.apply(tr) }))
  assert.ok(next)
  return next
}

function checkRedo(before: EditorState, after: EditorState) {
  const undone = run(after, undo)
  assert.deepEqual(docToBody(undone.doc), docToBody(before.doc))
  assert.ok(undone.selection.eq(before.selection))
  const restored = run(undone, redo)
  assert.deepEqual(docToBody(restored.doc), docToBody(after.doc))
  assert.deepEqual(editBodyFunction(restored)?.original, editBodyFunction(after)!.original)
}

for (const key of ['output0000A', 'output0001A']) {
  test('redo selects the same function after converting ' + key, () => {
    const state = createEditorState(fixture())
    const pos = functionPositions(state.doc).get(key)!
    const before = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
    const request = editBodyFunction(before)!
    const original = request.original!
    const change = prepareBodyFunction(request, {
      ...original, type: original.type === 'block_function' ? 'inline_function' : 'block_function',
      outputs: original.outputs.slice(0, 1),
    })!
    checkRedo(before, before.apply(change.tr))
  })
}

test('redo selects a new block after splitting text or replacing a whole paragraph beside an existing function', () => {
  const state = createEditorState(fixture())
  const pos = state.doc.resolve(functionPositions(state.doc).get('output0000A')!)
  for (const [from, to] of [[pos.start(), pos.end()], [pos.start() + 1, pos.start() + 1]]) {
    const before = state.apply(state.tr.setSelection(TextSelection.create(state.doc, from, to)))
    const type = 'block_function'
    const change = prepareBodyFunction({ state: before, type }, { type, key: newKey(), outputs: [placeholderOutput()] })!
    checkRedo(before, before.apply(change.tr))
  }
})

test('a new unnamed output can pick the edited type of its sibling before its name is filled', () => {
  let state = createEditorState(fixture())
  const pos = functionPositions(state.doc).get('output0002A')!
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  const request = editBodyFunction(state)!
  const original = request.original!
  const [a, b] = original.outputs
  const c = placeholderOutput()
  const text = { ...b, kind: 'text' as const, formula: { language_version: 1 as const, source: '"名前"' } }
  const region = { ...original, outputs: [a, text, c] }
  const draft = prepareDraft(request, region, c.key, new Map())
  assert.match(draft.issue!, /出力名/)
  assert.equal(draft.trial, undefined)
  const block = (draft.picker ?? docToBody(state.doc))['doc-root'].children[1]
  assert.equal(block.type, 'block_function')
  assert.deepEqual(block.outputs, [a, text])

  // While editing a different output, the unfinished source must not expose
  // its previous definition as a valid dependency.
  const pending = prepareDraft(request, { ...original, outputs: [a, text] }, a.key, new Map([[b.key, '1 +']]))
  assert.equal(pending.unfinished?.key, b.key)
  assert.equal(functionPositions(pending.trial!.tr.doc).has(b.key), false)
  assert.equal(functionPositions(state.doc).has(b.key), true)
})

const wasm = new URL('../src/generated/sousarc_ssdf_bg.wasm', import.meta.url)
test('editing source cells, pasting a projected value and undoing it keeps the v14 dependency chain live', {
  skip: existsSync(wasm) ? false : 'Requires build:wasm',
}, async () => {
  const { initSync, evaluate_functions, validate_draft_body } = await import('../src/generated/sousarc_ssdf.js')
  initSync({ module: readFileSync(wasm) })
  let state = createEditorState(fixture())
  function check(total: number, firstName: string) {
    const body = docToBody(state.doc)
    assert.deepEqual(validate_draft_body(body), body)
    const values = evaluate_functions(body)
    assert.equal(values.output0000A.text, String(total))
    assert.equal(values.totalCell0A.text, String(total + 1))
    assert.equal(values.output0001A.text, String(total + 2))
    const items = values.output0002A.children[0].children
    assert.equal(items.length, 3)
    for (const [i, name] of [firstName, 'Mica', 'Beryllium'].entries()) {
      assert.equal(items[i].children[0].children[0].text, name)
    }
    return values
  }
  check(72, 'Beryl')
  for (const [before, after] of [['24', '25'], ['Beryl', 'Ruby']]) {
    let at = -1
    state.doc.descendants((node, pos) => { if (node.text === before) at = pos })
    assert.ok(at > 0)
    state = state.apply(state.tr.insertText(after, at, at + before.length))
  }
  const values = check(73, 'Ruby')
  const positions = functionPositions(state.doc)
  const view = { state } as EditorView
  displayedFunctions.set(view, { doc: state.doc, results: values })
  const copied = copyFunctionValues(NodeSelection.create(state.doc, positions.get('output0000A')!).content(), view)
  assert.equal(copied.content.firstChild!.text, '73')
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, positions.get('totalCell0A')!)))
  const beforePaste = docToBody(state.doc)
  state = state.apply(replaceSelectedFunctions(state, copied)!)
  const pasted = docToBody(state.doc)
  assert.equal(tablesIn(pasted)[1].body.rows[0].cols[0].type, 'table_cell')
  assert.equal(evaluate_functions(pasted).output0001A.text, '74')
  state = run(state, undo)
  assert.deepEqual(docToBody(state.doc), beforePaste)
  check(73, 'Ruby')
})

test('declining the deletion prompt keeps a multi-output edit available for correction and retry', () => {
  let state = createEditorState(fixture())
  const pos = functionPositions(state.doc).get('output0001A')!
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  const request = editBodyFunction(state)!
  const original = request.original!
  const draft = { ...original, name: '改名', outputs: original.outputs.slice(0, 1) }
  const command = applyBodyFunction(state, prepareBodyFunction(request, draft)!.tr)
  let accept = false
  const view = {
    get state() { return state },
    dom: { ownerDocument: { defaultView: { confirm: () => accept } } },
    dispatch(tr: Transaction) {
      if (confirmFunctionLoss(view, tr)) state = state.apply(tr)
    },
  } as unknown as EditorView
  assert.equal(command(state, view.dispatch, view), false)
  assert.deepEqual(editBodyFunction(state)?.original, original)
  accept = true
  assert.equal(command(state, view.dispatch, view), true)
  assert.deepEqual(editBodyFunction(state)?.original, draft)
  assert.deepEqual(editBodyFunction(run(state, undo))?.original, original)
})

test('redo selects the inline function when conversion also had to create a paragraph', () => {
  const body = fixture()
  body['doc-root'].children.shift()
  let state = createEditorState(body)
  const pos = functionPositions(state.doc).get('output0001A')!
  state = state.apply(state.tr.setSelection(NodeSelection.create(state.doc, pos)))
  const request = editBodyFunction(state)!
  const original = request.original!
  const change = prepareBodyFunction(request, {
    ...original, type: 'inline_function', outputs: original.outputs.slice(0, 1),
  })!
  checkRedo(state, state.apply(change.tr))
})
