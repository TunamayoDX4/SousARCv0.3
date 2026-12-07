import assert from 'node:assert/strict'
import { test } from 'node:test'
import { toolbarOperations, toolbarTabs, validateToolbarConfig, validateToolbarTabs } from '../src/editor/toolbarConfig.ts'
import rawToolbarConfig from '../src/editor/toolbarTabs.json' with { type: 'json' }

test('production toolbar configuration preserves the standard tabs and their availability', () => {
  const standard = new Set(['document', 'basic', 'insert', 'functions', 'table'])
  assert.deepEqual(toolbarTabs.filter(tab => standard.has(tab.id)).map(tab => [tab.id, tab.label, tab.when]), [
    ['document', '文書', undefined],
    ['basic', '基本', undefined],
    ['insert', '挿入', undefined],
    ['functions', '関数', undefined],
    ['table', 'テーブル編集', 'table'],
  ])
  assert.deepEqual(toolbarTabs.find(tab => tab.id === 'functions')?.commands, [])
  assert.deepEqual(toolbarOperations, { label: '操作', commands: ['undo', 'redo'] })
  assert.ok(toolbarTabs.every(tab => tab.commands.every(command => command !== 'undo' && command !== 'redo')))
})

test('production basic and table tabs preserve group labels and expose commands in group order', () => {
  const basic = [
    { label: '段落', commands: ['heading', 'paragraph'] },
    { label: '強調', commands: ['italic', 'bold', 'emphasis'] },
    { label: '文字修飾', commands: ['small', 'strike'] },
    { label: 'リスト', commands: ['bullet-list', 'ordered-list'] },
    { label: '引用・リンク', commands: ['quote', 'external-link', 'internal-link'] },
    { label: 'コード', commands: ['inline-code'] },
  ]
  const table = [
    { label: '行', commands: ['row-add', 'row-remove'] },
    { label: '列', commands: ['col-add', 'col-remove'] },
    { label: 'ヘッダ', commands: ['header-position'] },
    { label: 'セル', commands: ['cell-merge', 'cell-split'] },
    { label: '表題', commands: ['caption', 'caption-remove'] },
  ]
  for (const [id, groups] of Object.entries({ basic, table })) {
    const tab = toolbarTabs.find(candidate => candidate.id === id)
    assert.deepEqual(tab?.groups, groups)
    assert.deepEqual(tab?.commands, groups.flatMap(group => group.commands))
  }
})

test('the operations group uses the same command IDs and order as tabs', () => {
  const operations = { label: '操作', commands: ['heading', 'external-link', 'redo', 'undo', 'header-position', 'cell-split'] }
  assert.deepEqual(validateToolbarConfig({ ...rawToolbarConfig, operations }), { tabs: toolbarTabs, operations })
  assert.throws(
    () => validateToolbarConfig({ ...rawToolbarConfig, operations: { ...operations, commands: ['unknown'] } }),
    /Unknown toolbar command "unknown" in operations/,
  )
  assert.deepEqual(validateToolbarConfig(rawToolbarConfig.tabs), { tabs: toolbarTabs, operations: { label: '操作', commands: [] } })
  assert.deepEqual(validateToolbarConfig({ tabs: toolbarTabs, operations }), { tabs: toolbarTabs, operations })
})

test('accepts a legacy tab alongside grouped tabs and preserves its command order', () => {
  const custom = { id: 'table-format', label: '表の書式', when: 'table', commands: ['cell-merge', 'bold', 'header-position'] }
  const tabs = validateToolbarTabs([...rawToolbarConfig.tabs, custom])
  assert.deepEqual(tabs.slice(0, -1), toolbarTabs)
  assert.deepEqual(tabs.at(-1), custom)
})

test('rejects conflicting flat and grouped command orders', () => {
  assert.throws(
    () => validateToolbarTabs([{ id: 'custom', label: '追加', commands: [], groups: [{ label: '強調', commands: ['bold'] }] }]),
    /commands.*groups|groups.*commands/,
  )
})

test('validates group labels and commands', () => {
  const custom = { id: 'custom', label: '追加' }
  assert.throws(
    () => validateToolbarTabs([{ ...custom, groups: { label: '強調', commands: ['bold'] } }]),
    /Invalid groups in tab "custom"/,
  )
  assert.throws(
    () => validateToolbarTabs([{ ...custom, groups: [{ label: ' ', commands: ['bold'] }] }]),
    /Invalid group label in tab "custom"/,
  )
  assert.throws(
    () => validateToolbarTabs([{ ...custom, groups: [{ label: '強調', commands: 'bold' }] }]),
    /Invalid commands in tab "custom", group "強調"/,
  )
  assert.throws(
    () => validateToolbarTabs([{ ...custom, groups: [{ label: '強調', commands: ['bold', 'constructor'] }] }]),
    /Unknown toolbar command "constructor" in tab "custom", group "強調"/,
  )
})

test('custom ribbons replace legacy header toggles with a single position selector in each group', () => {
  const custom = { id: 'custom', label: '表', when: 'table', commands: ['undo', 'row-header', 'bold', 'col-header', 'cell-header'] }
  const grouped = { id: 'grouped', label: 'テーブル編集', groups: [
    { label: 'ヘッダ', commands: ['row-header', 'cell-header'] },
    { label: 'セル', commands: ['cell-split'] },
  ] }
  const operations = { label: '操作', commands: ['cell-header', 'redo', 'header-position'] }
  const config = validateToolbarConfig({ tabs: [custom, grouped], operations })
  assert.deepEqual(config.tabs.find(tab => tab.id === custom.id), { ...custom, commands: ['undo', 'header-position', 'bold'] })
  assert.deepEqual(config.tabs.at(-1)?.groups, [
    { label: 'ヘッダ', commands: ['header-position'] },
    { label: 'セル', commands: ['cell-split'] },
  ])
  assert.deepEqual(config.tabs.at(-1)?.commands, ['header-position', 'cell-split'])
  assert.deepEqual(config.operations, { ...operations, commands: ['redo', 'header-position'] })
})

test('rejects an unknown command ID, including inherited object property names', () => {
  for (const unknown of ['unsupported-command', 'constructor']) {
    assert.throws(
      () => validateToolbarTabs([{ id: 'custom', label: '追加', commands: [unknown] }]),
      /Unknown toolbar command .* in tab "custom"/,
    )
  }
})

test('rejects duplicate tab IDs and unsupported conditions', () => {
  const custom = { id: 'basic', label: '追加', commands: [] }
  assert.throws(() => validateToolbarTabs([...rawToolbarConfig.tabs, custom]), /Duplicate toolbar tab ID "basic"/)
  assert.throws(
    () => validateToolbarTabs([{ ...custom, when: 'selection' }]),
    /Invalid condition for toolbar tab "basic"/,
  )
})

test('legacy configurations gain a document settings tab', () => {
  const basic = { id: 'basic', label: '基本', commands: [] }
  assert.deepEqual(validateToolbarTabs([basic])[0], { id: 'document', label: '文書', panel: 'document', commands: [] })
  const custom = { id: 'document', label: '独自', commands: ['italic'] }
  assert.deepEqual(validateToolbarTabs([basic, custom]).map(tab => tab.id), ['document-settings', 'basic', 'document'])
  assert.throws(() => validateToolbarTabs([{ ...basic, id: 'document', panel: 'document', commands: ['bold'] }]), /document settings panel/)
  assert.throws(
    () => validateToolbarTabs([{ id: 'document', label: '文書', panel: 'document', groups: [{ label: '強調', commands: ['bold'] }] }]),
    /document settings panel/,
  )
})
