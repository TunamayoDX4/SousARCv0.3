import assert from 'node:assert/strict'
import { test } from 'node:test'
import { toolbarCommands } from '../src/editor/toolbarCommands.ts'
import { toolbarOperations, toolbarTabs, validateToolbarConfig, validateToolbarTabs } from '../src/editor/toolbarConfig.ts'
import { getToolbarPresentation } from '../src/editor/toolbarPresentation.ts'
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
  assert.deepEqual(toolbarTabs.find(tab => tab.id === 'functions')?.commands, ['formula-insert', 'formula-edit', 'formula-restore'])
  assert.deepEqual(toolbarOperations, { label: '操作', commands: ['undo', 'redo'] })
  assert.ok(toolbarTabs.every(tab => tab.commands.every(command => command !== 'undo' && command !== 'redo')))
})

test('production basic and table tabs preserve group labels and expose commands in group order', () => {
  const basic = [
    { label: '段落', commands: ['heading', 'paragraph'] },
    { label: '強調', commands: ['italic', 'bold', 'emphasis'] },
    { label: '打消', commands: ['small', 'strike'] },
    { label: 'リスト', commands: ['bullet-list', 'ordered-list'] },
    { label: '引用・リンク', commands: ['quote', 'external-link', 'internal-link'] },
    { label: 'コード', commands: ['inline-code'] },
    { label: '文字装飾', commands: ['ruby', 'text_color', 'background_color'] },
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
    assert.deepEqual(tab?.groups?.map(({ label, commands }) => ({ label, commands })), groups)
    assert.deepEqual(tab?.commands, groups.flatMap(group => group.commands))
  }
})

test('production keytips are tied to tab and command IDs at each level', () => {
  assert.deepEqual(toolbarTabs.flatMap(tab => tab.keys ? [[tab.id, tab.keys]] : []), [
    ['document', ['d', '0']], ['basic', ['b', '1']], ['insert', ['i', '2']], ['references', ['r', '4']], ['table', ['t', '3']],
  ])
  const groups = toolbarTabs.find(tab => tab.id === 'basic')?.groups
  assert.deepEqual(groups?.map(({ keys, commandKeys }) => [keys, commandKeys]), [
    [['p', '0'], { heading: ['h'], paragraph: ['p'] }],
    [['e', '1'], { italic: ['1'], bold: ['2'], emphasis: ['3'] }],
    [['c', '2'], { small: ['1'], strike: ['2'] }],
    [['l', '3'], { 'bullet-list': ['1'], 'ordered-list': ['2'] }],
    [['q', '4'], { quote: ['1'], 'external-link': ['2'], 'internal-link': ['3'] }],
    [['g', '5'], { 'inline-code': ['p'] }],
    [['r', '6'], { ruby: ['1'], text_color: ['2'], background_color: ['3'] }],
  ])
})

test('the insert tab exposes all block groups with distinct keytips', () => {
  const tab = toolbarTabs.find(candidate => candidate.id === 'insert')
  assert.deepEqual(tab?.groups, [
    { label: 'テーブル', keys: ['1'], commands: ['insert-table'], commandKeys: { 'insert-table': ['1'] } },
    { label: 'コード', keys: ['2'], commands: ['code-block'], commandKeys: { 'code-block': ['1'] } },
    { label: '分割線', keys: ['3'], commands: ['horizontal-rule'], commandKeys: { 'horizontal-rule': ['1'] } },
    { label: '枠', keys: ['4'], commands: ['collapse', 'box'], commandKeys: { collapse: ['1'], box: ['2'] } },
    { label: '画像', keys: ['5'], commands: ['image'], commandKeys: { image: ['1'] } },
  ])
  assert.deepEqual(tab?.commands, ['insert-table', 'code-block', 'horizontal-rule', 'collapse', 'box', 'image'])
  assert.equal(toolbarCommands['insert-table'].label, '表を挿入')
  assert.deepEqual(getToolbarPresentation('insert-table', 'テーブル'), { text: '表', hint: '表を挿入' })
  assert.equal(getToolbarPresentation('code-block', 'コード').text, 'コードブロック')
  assert.equal(getToolbarPresentation('horizontal-rule', '分割線').text, '水平線')
})

test('rejects keytip collisions among siblings and accepts reuse at different levels', () => {
  const group = { label: '項目', keys: ['p', '1'], commands: ['bold', 'italic'], commandKeys: { bold: ['P', '1'] } }
  const tab = { id: 'custom', label: '追加', keys: ['P', '1'], groups: [group] }
  assert.deepEqual(validateToolbarTabs([tab]).at(-1)?.groups?.[0].commandKeys, { bold: ['p', '1'] })
  assert.throws(() => validateToolbarTabs([tab, { ...tab, id: 'other' }]), /Duplicate toolbar keytip "p"/)
  assert.throws(() => validateToolbarTabs([{ ...tab, groups: [group, { ...group, keys: ['1'] }] }]),
    /Duplicate toolbar keytip "1"/)
  assert.throws(() => validateToolbarTabs([{ ...tab, groups: [{ ...group, commandKeys: { bold: ['P'], italic: ['p'] } }] }]),
    /Duplicate toolbar keytip "p"/)
  assert.throws(() => validateToolbarTabs([{ ...tab, groups: [{ ...group, commands: ['bold', 'bold'] }] }]),
    /Duplicate toolbar keytip for repeated command "bold"/)
  assert.throws(() => validateToolbarTabs([{ ...tab, keys: ['p', 'P'] }]), /Duplicate toolbar keytip "p"/)
})

test('validates keytip tokens and rejects leaves for unlisted commands', () => {
  const tab = { id: 'custom', label: '追加', commands: ['bold'], commandKeys: { bold: ['1'] } }
  assert.deepEqual(validateToolbarTabs([tab]).at(-1)?.commandKeys, { bold: ['1'] })
  for (const keys of ['p', [], ['10'], ['Alt+p'], ['あ'], [1]]) {
    assert.throws(() => validateToolbarTabs([{ ...tab, keys }]), /Invalid toolbar keytip/)
  }
  for (const id of ['italic', 'constructor']) {
    assert.throws(() => validateToolbarTabs([{ ...tab, commandKeys: { [id]: ['2'] } }]),
      /Keytip for unlisted toolbar command/)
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
