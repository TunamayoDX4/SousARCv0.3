import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { test } from 'node:test'
import { redo, undo } from 'prosemirror-history'
import { NodeSelection, type Command, type EditorState } from 'prosemirror-state'
import type { EditorView } from 'prosemirror-view'
import { bodyToDoc, docToBody, functionPositions, referenceInfo, referencePositions } from '../src/editor/adapter.ts'
import { prepareDraft, switchOutput, withTrialInput } from '../src/editor/bodyFunctionDraft.ts'
import { calculatedOutput, editBodyFunction, prepareBodyFunction } from '../src/editor/bodyFunctions.ts'
import { applyFunction, cellTrial, functionTarget } from '../src/editor/functionCells.ts'
import { copyFunctionValues, displayedFunctions } from '../src/editor/functionClipboard.ts'
import { newKey } from '../src/editor/schema.ts'
import { createEditorState } from '../src/editor/state.ts'
import { cellStartSelection } from '../src/editor/tableCellContent.ts'
import { validFormula } from '../src/functions/formulaSpec.ts'
import { functionRegions, tablesIn } from '../src/functions/values.ts'
import type { CellFormula, EditableBody } from '../src/reader/types.ts'

const document = '01900123-4567-7000-8000-000000000002'
const imported = { kind: 'import', document, export_id: '01900123-4567-7000-8000-000000000011' } as const
const cell = { kind: 'retrieve', document, target: { kind: 'cell', table: 'people0000A', key: 'Cell000012A' } } as const
const table = { kind: 'retrieve', document, target: { kind: 'table', key: 'people0000A' } } as const
const range = { kind: 'retrieve', document, basis: '1'.repeat(64), target: { kind: 'range', parent: 'summary000A',
  start: { key: 'before0000A', offset: 0 }, end: { key: 'before0000A', offset: 1 } } } as const
const source = 'selected().number() + 1'
const formula: CellFormula = { language_version: 4, source, input: imported }

function fixture(): EditableBody {
  return JSON.parse(readFileSync(new URL('../../crates/ssdf/tests/fixtures/body-functions.json', import.meta.url), 'utf8'))
}

function select(body: EditableBody, key: string) {
  const state = createEditorState(body)
  const pos = functionPositions(state.doc).get(key)!
  const selection = key === 'totalCell0A' ? cellStartSelection(state.doc, pos - 1) : NodeSelection.create(state.doc, pos)
  return state.apply(state.tr.setSelection(selection))
}

function run(state: EditorState, command: Command) {
  let next: EditorState | undefined
  assert.ok(command(state, tr => { next = state.apply(tr) }))
  assert.ok(next)
  next.doc.check()
  return next
}

function total(body: EditableBody) {
  const owner = tablesIn(body)[1].body.rows[0].cols[0]
  assert.equal(owner.type, 'function_cell')
  return owner
}

test('v15 inputs round-trip per output and per cell without creating ordinary reference atoms', () => {
  const body = fixture()
  const [inline, block] = functionRegions(body)
  inline.outputs[0] = { ...inline.outputs[0], kind: 'inline', formula: { ...formula, source: 'selected().inner()', input: range } }
  block.outputs[0].formula = { ...formula, input: cell }
  block.outputs[1].formula = { ...formula, source: 'selected().blocks()', input: table }
  total(body).formula = formula
  assert.throws(() => bodyToDoc(body), /v15/)
  body.schema_version = 15
  const doc = bodyToDoc(body)
  assert.deepEqual(docToBody(doc), body)
  assert.equal(referenceInfo(doc).count, 4)
  assert.equal(referencePositions(doc).size, 0)
  assert.equal(functionPositions(doc).size, 4)
})

test('input validation rejects extra fields, invalid retrieval targets and old languages in both placements', () => {
  for (const input of [imported, cell, range, table, { kind: 'retrieve', document,
    target: { kind: 'blocks', parent: 'summary000A', keys: ['before0000A'] } } satisfies CellFormula['input']]) {
    assert.ok(validFormula({ ...formula, input }))
  }
  const malformed = [
    { ...formula, language_version: 3 }, { ...formula, value: 72 },
    ...[null, [], { ...imported, document: 'x' }, { ...imported, title: 'cached' }, { ...cell, basis: range.basis },
      { ...range, basis: undefined }, { ...range, basis: 'x' }, { ...range, target: { ...range.target, end: range.target.start } },
      { ...table, target: { ...table.target, children: [] } }, { ...table, target: { kind: 'blocks', parent: 'summary000A', keys: ['summary000A'] } },
      { ...table, target: { kind: 'result', region: 'region0000A', output: 'output0000A' } },
      { kind: 'index', document }, { kind: 'snippet', document }].map(input => ({ ...formula, input })),
  ]
  for (const bad of malformed) {
    const body = fixture()
    body.schema_version = 15
    const output = functionRegions(body)[0].outputs[0]
    output.formula = bad as CellFormula
    assert.throws(() => bodyToDoc(body), /出力の式/)
    output.formula = formula
    total(body).formula = bad as CellFormula
    assert.throws(() => bodyToDoc(body), /Invalid function cell/)
  }
})

test('cell trials are isolated and changing only the input is undoable, including removal', () => {
  const original = fixture()
  const start = select(original, 'totalCell0A')
  const trial = cellTrial(functionTarget(start)!, imported)!
  assert.equal(trial.schema_version, 15)
  assert.deepEqual(total(trial).formula, { ...formula, source: 'selected().inner()' })
  assert.deepEqual(docToBody(start.doc), original)
  const first = run(start, applyFunction(source, 4, imported))
  assert.equal(applyFunction(source, 4, { ...imported })(first), false)
  const second = run(first, applyFunction(source, 4, cell))
  assert.deepEqual(total(docToBody(second.doc)).formula, { ...formula, input: cell })
  assert.ok(run(second, undo).doc.eq(first.doc))
  assert.ok(run(run(second, undo), redo).doc.eq(second.doc))
  assert.deepEqual(total(cellTrial(functionTarget(second)!, undefined)!).formula, { language_version: 1, source: '0' })
  const plain = run(second, applyFunction('2'))
  assert.equal(docToBody(plain.doc).schema_version, 15)
  assert.equal(referenceInfo(plain.doc).count, 0)
  assert.ok(run(plain, undo).doc.eq(second.doc))
})

test('output switch, failed preview and block-to-inline conversion keep input and source paired', () => {
  const state = select(fixture(), 'output0001A')
  const request = editBodyFunction(state)!
  const [a, b] = request.original!.outputs
  const left = withTrialInput(a, imported)
  const right = withTrialInput(b, table)
  assert.equal(right.kind, 'blocks')
  assert.equal(right.formula.source, 'selected().blocks()')
  const region = { ...request.original!, outputs: [left, right] }
  const draft = { region, key: a.key, source, pending: new Map() }
  assert.equal(calculatedOutput(left, source, { failed: true }), undefined)
  const other = switchOutput(draft, region, b.key)
  const trial = prepareDraft(request, other.region, other.key, other.pending)
  assert.equal(trial.unfinished?.key, a.key)
  assert.deepEqual(functionRegions(trial.trial!.body)[1].outputs, [right])
  // A placement error belongs to this output, even if its value can be
  // reused by a shallower result() elsewhere in the same draft.
  assert.equal(calculatedOutput(right, 'selected().blocks()', {
    languageVersion: 4, results: { [b.key]: { kind: 'blocks', children: [] } }, placementIssues: { [b.key]: 'limit' },
  }), undefined)
  const list = calculatedOutput(right, 'selected().blocks()', {
    languageVersion: 4, results: { [b.key]: { kind: 'blocks', children: [] } }, placementIssues: { [a.key]: 'limit' },
  })!
  const back = switchOutput({ ...other, source: list.formula.source }, { ...region, outputs: [list, left] }, a.key)
  assert.equal(back.source, source)
  assert.equal(back.pending.size, 0)
  const value = calculatedOutput(back.region.outputs[1], back.source, {
    languageVersion: 4, results: { [a.key]: { kind: 'number', text: '73' } },
  })!
  assert.deepEqual(value.formula, formula)
  const change = prepareBodyFunction(request, { ...region, outputs: [list, value] })!
  const next = state.apply(change.tr)
  assert.deepEqual(functionRegions(docToBody(next.doc))[1].outputs.map(o => o.formula.input), [table, imported])
  assert.ok(run(next, undo).doc.eq(state.doc))
  const inline = prepareDraft(request, { ...region, type: 'inline_function', outputs: [list] }, list.key, new Map())
  assert.equal(inline.trial, undefined)
  assert.match(inline.issue!, /ブロック関数/)
  assert.equal(withTrialInput(list, undefined).formula.input, undefined)
})

test('the 512 reference limit includes inputs and permits replacement at the limit', () => {
  const body = fixture()
  body.schema_version = 15
  for (let i = 0; i < 511; i++) body['doc-root'].children.push({ type: 'block_reference', key: newKey(), ref: imported })
  total(body).formula = formula
  const state = select(body, 'output0000A')
  const request = editBodyFunction(state)!
  const original = request.original!
  const changed = { ...original, outputs: [withTrialInput(original.outputs[0], imported)] }
  assert.match(prepareDraft(request, changed, changed.outputs[0].key, new Map()).issue!, /512/)
  const atLimit = select(body, 'totalCell0A')
  assert.ok(cellTrial(functionTarget(atLimit)!, cell))
  assert.equal(referenceInfo(run(atLimit, applyFunction(source, 4, cell)).doc).count, 512)
  functionRegions(body)[0].outputs[0].formula = formula
  assert.throws(() => bodyToDoc(body), /Too many SSDF references/)
  total(body).formula = { language_version: 1, source: '1' }
  const full = select(body, 'totalCell0A')
  assert.equal(cellTrial(functionTarget(full)!, imported), undefined)
  assert.equal(applyFunction(source, 4, imported)(full), false)
})

test('copying a projected section and table preserves displayed values without external selectors', () => {
  const body = fixture()
  body.schema_version = 15
  const block = functionRegions(body)[1]
  const output = block.outputs[1]
  block.outputs = [{ ...output, formula: { ...formula, source: 'selected().blocks()', input: table } }]
  const state = select(body, output.key)
  const view = { state } as EditorView
  const section = { ...body['doc-root'], children: [tablesIn(body)[0]] }
  displayedFunctions.set(view, { doc: state.doc, results: { [output.key]: { kind: 'blocks', children: [section] } } })
  const copy = copyFunctionValues(state.selection.content(), view)
  assert.equal(copy.content.firstChild?.type.name, 'section')
  assert.equal(copy.content.firstChild?.lastChild?.type.name, 'table')
  assert.match(copy.content.firstChild!.textContent, /Beryl/)
  assert.doesNotMatch(JSON.stringify(copy.toJSON()), /selected\(|formula|people0000A|retrieve|block_function/)
})
