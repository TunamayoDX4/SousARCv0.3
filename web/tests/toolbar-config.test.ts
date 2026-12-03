import assert from 'node:assert/strict'
import { test } from 'node:test'
import { toolbarTabs, validateToolbarTabs } from '../src/editor/toolbarConfig.ts'

test('production toolbar configuration preserves the standard tabs and their availability', () => {
  const standard = new Set(['basic', 'insert', 'functions', 'table'])
  assert.deepEqual(toolbarTabs.filter(tab => standard.has(tab.id)).map(tab => [tab.id, tab.label, tab.when]), [
    ['basic', '基本', undefined],
    ['insert', '挿入', undefined],
    ['functions', '関数', undefined],
    ['table', 'テーブル編集', 'table'],
  ])
  assert.deepEqual(toolbarTabs.find(tab => tab.id === 'functions')?.commands, [])
})

test('accepts an added tab and resolves existing command IDs in configuration order', () => {
  const custom = { id: 'table-format', label: '表の書式', when: 'table', commands: ['cell-header', 'bold'] }
  const tabs = validateToolbarTabs([...toolbarTabs, custom])
  assert.deepEqual(tabs.slice(0, -1), toolbarTabs)
  assert.deepEqual(tabs.at(-1), custom)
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
  assert.throws(() => validateToolbarTabs([...toolbarTabs, custom]), /Duplicate toolbar tab ID "basic"/)
  assert.throws(
    () => validateToolbarTabs([{ ...custom, when: 'selection' }]),
    /Invalid condition for toolbar tab "basic"/,
  )
})
