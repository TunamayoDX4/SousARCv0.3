import assert from 'node:assert/strict'
import { test } from 'node:test'
import { documentMenu, owningBook, type MenuActions, type MenuTarget } from '../src/reader/documentMenu.ts'
import type { MenuItem } from '../src/reader/contextMenuTypes.ts'
import { canSplitPane, panes } from '../src/reader/layout.ts'
import { followMovedDocuments, navigateFromMenu } from '../src/reader/menuTabs.ts'
import { beginEditing, initialTabs, openPageEditorTab, selectTab, updateTab } from '../src/reader/tabs.ts'
import type { Entry } from '../src/reader/types.ts'

const workshop = { key: 'w', id: 'w', title: 'Workshop' }
const book: Entry = { key: 'b', id: 'b', title: 'Book', parent: null, workshop: 'w', kind: 'book', scope: null }
const page: Entry = { ...book, key: 'p', parent: 'b', title: 'Page', kind: 'page' }
const global: Entry = { ...book, key: 'g', workshop: null, kind: 'tag', scope: 'global' }
const local: Entry = { ...global, key: 't', parent: 'b', scope: 'book', workshop: 'w' }
const reading = updateTab(initialTabs(), 1, { workshop: 'w', selection: { key: 'b' }, position: 321 })

test('duplicate opens from the indicated pane and carries its captured scroll position', () => {
  for (const destination of ['tab', 'right', 'bottom'] as const) {
    const duplicate = navigateFromMenu(reading, 1, book, 'w', 'duplicate', destination, '')
    assert.equal(duplicate.active, 2)
    assert.equal(duplicate.tabs[0], reading.tabs[0])
    assert.equal(duplicate.tabs[1].position, 321)
    assert.deepEqual(duplicate.tabs[1].selection, { key: 'b' })
    if (destination === 'tab') assert.deepEqual(panes(duplicate.layout).map(p => p.tabs), [[1, 2]])
    else {
      assert.equal(duplicate.layout.kind, 'split')
      assert.equal(duplicate.layout.axis, destination === 'bottom' ? 'rows' : 'columns')
      assert.deepEqual(panes(duplicate.layout).map(p => p.tabs), [[1], [2]])
    }
  }
  const split = navigateFromMenu(reading, 1, page, 'w', 'open', 'right', '')
  const next = navigateFromMenu(split, 1, book, 'w', 'duplicate', 'tab', '')
  assert.deepEqual(panes(next.layout).map(p => p.tabs), [[1, 3], [2]])
  assert.equal(next.active, 3)
  assert.equal(next.tabs[1].position, 0)
})

test('every edit destination reuses an existing session, while an explicit reading copy opens independently', () => {
  const editor = beginEditing(reading, 1, { mode: 'update', sessionId: 'draft', entry: book })
  const split = navigateFromMenu(editor, 1, page, 'w', 'open', 'right', '')
  for (const destination of ['replace', 'tab', 'right', 'bottom'] as const) {
    const next = navigateFromMenu(split, 2, book, 'w', 'edit', destination, 'discarded')
    assert.equal(next.active, 1)
    assert.equal(next.tabs, split.tabs)
    assert.equal(next.layout, split.layout)
  }
  const explicitRead = navigateFromMenu(split, 2, book, 'w', 'open', 'replace', '')
  assert.equal(explicitRead.active, 2)
  assert.equal(explicitRead.tabs[0].editor, editor.tabs[0].editor)
  assert.deepEqual(explicitRead.tabs[1].selection, { key: 'b' })
  const copy = navigateFromMenu(split, 2, book, 'w', 'open', 'tab', '')
  assert.equal(copy.active, 3)
  assert.equal(copy.tabs[0].editor?.sessionId, 'draft')
  assert.equal(copy.tabs[2].editor, undefined)
  const next = navigateFromMenu(selectTab(split, 1), 1, page, 'w', 'edit', 'replace', 'page')
  assert.equal(next.tabs[0].editor, editor.tabs[0].editor)
  assert.equal(next.tabs.at(-1)?.editor?.entry.key, page.key)
})

test('cross-workshop cut retargets an open descendant and a new child draft without replacing their sessions', () => {
  const editor = navigateFromMenu(reading, 1, page, 'w', 'edit', 'right', 'editing')
  const creating = openPageEditorTab(editor, 1, { mode: 'create', entry: page, sessionId: 'creating' })
  assert.deepEqual(creating.tabs[0].selection, { key: 'b' })
  const moved = { ...page, parent: 'other-book', workshop: 'other' }
  const next = followMovedDocuments(creating, { workshop: { ...workshop, key: 'other' }, entries: [moved] })
  assert.equal(next.layout, creating.layout)
  assert.equal(next.tabs[0], reading.tabs[0])
  assert.deepEqual(next.tabs.slice(1).map(t => [t.workshop, t.editor?.mode, t.editor?.sessionId, t.editor?.entry]), [
    ['other', 'update', 'editing', moved], ['other', 'create', 'creating', moved],
  ])
})

test('a split needs space for both panes along the requested axis', () => {
  const metrics = { leaf: { width: 150, height: 100 }, gap: 6 }
  assert.equal(canSplitPane(reading.layout, 1, 'right', { width: 305, height: 300 }, metrics), false)
  assert.equal(canSplitPane(reading.layout, 1, 'right', { width: 306, height: 300 }, metrics), true)
  assert.equal(canSplitPane(reading.layout, 1, 'bottom', { width: 500, height: 205 }, metrics), false)
})

test('creation determines local scope from the clicked row, including tags and nested pages', () => {
  const nested = { ...page, key: 'child', parent: 'p' }
  const tree = { workshop, entries: [book, page, local, global, nested] }
  assert.deepEqual([null, global, book, page, local, nested].map(e => owningBook(e, tree)?.key ?? null), [null, null, 'b', 'b', 'b', 'b'])
})

test('tree and reading menus order their actions and restrict global tags and empty backgrounds', () => {
  const target: MenuTarget = { area: 'tree', workshop, entry: page, book, sourceId: 1 }
  const noop = () => {}
  const created: string[] = []
  const actions: MenuActions = { permissions: { can_create_child_page: true, can_update_document: true },
    navigate: noop, split: () => false, create: kind => created.push(kind), link: noop, clip: noop, remove: noop, transfer: noop, trash: noop }
  const labels = (target: MenuTarget, a = actions) => documentMenu(target, a).map(i => i.kind === 'separator' ? '---' : i.label)
  assert.deepEqual(labels(target), ['文書を開く', '新しいタブで文書を開く', '文書を編集', '新しいタブで文書を編集',
    '新規文書の作成', '---', 'リンクのコピー', 'Pageのコピー', 'Pageの切取り', 'Pageの削除', '---', 'ダウンロード', 'アップロード'])
  const creation = documentMenu(target, actions).find(item => item.kind === 'submenu' && item.label === '新規文書の作成')
  assert.equal(creation?.kind, 'submenu')
  const createPage = creation.items.find(item => item.kind === 'action' && item.label === '新規Pageの作成')
  assert.equal(createPage?.kind, 'action')
  createPage.run()
  assert.deepEqual(created, ['Page'])
  assert.deepEqual(labels({ ...target, entry: global }, { ...actions, paste: { kind: 'tag', run: noop } }), [
    '文書を開く', '新しいタブで文書を開く', '新規文書の作成', '---', 'リンクのコピー', 'Tagのコピー', 'Tagの貼付け', '---', 'ダウンロード',
  ])
  assert.deepEqual(labels({ ...target, area: 'document' }), ['新しいタブに複製', '編集', '新しいタブで編集', 'リンクのコピー', '---', 'ダウンロード', 'アップロード'])
  assert.deepEqual(labels({ ...target, area: 'document', entry: global }), ['新しいタブに複製', 'リンクのコピー', '---', 'ダウンロード'])
  assert.deepEqual(labels({ ...target, area: 'document' }, { ...actions, permissions: null }),
    ['新しいタブに複製', 'リンクのコピー', '---', 'ダウンロード', 'アップロード'])
  const background = documentMenu({ ...target, entry: null, workshop: null }, actions)
  assert.equal(background.length, 1)
  assert.equal(background[0].kind, 'submenu')
  assert.deepEqual(background[0].items.map(i => i.kind === 'action' && i.label), ['新規WorkShopの作成'])
})

test('reader menu IDs stay distinct and independent of labels, permissions and paste availability', () => {
  const target: MenuTarget = { area: 'tree', workshop, entry: page, book, sourceId: 1 }
  const noop = () => {}
  const actions: MenuActions = { permissions: { can_create_child_page: true, can_update_document: true },
    navigate: noop, split: () => false, create: noop, link: noop, clip: noop, remove: noop, transfer: noop, trash: noop,
    paste: { kind: 'book', run: noop } }
  function ids(items: MenuItem[]): string[] {
    return items.flatMap(item => {
      if (item.kind === 'separator') return []
      assert.ok(item.id)
      return item.kind === 'submenu' ? [item.id, ...ids(item.items)] : [item.id]
    })
  }
  const full = ids(documentMenu(target, actions))
  assert.deepEqual(full, ['reader.open', 'reader.open.destinations', 'reader.open.tab', 'reader.open.bottom', 'reader.open.right',
    'reader.edit', 'reader.edit.destinations', 'reader.edit.tab', 'reader.edit.bottom', 'reader.edit.right',
    'reader.create', 'reader.create.tag', 'reader.create.page', 'reader.link', 'reader.copy', 'reader.cut', 'reader.paste', 'reader.remove',
    'reader.download', 'reader.upload'])
  assert.deepEqual(ids(documentMenu({ ...target, entry: book }, { ...actions, permissions: null, paste: undefined })),
    full.filter(id => !id.startsWith('reader.edit') && id !== 'reader.paste' && id !== 'reader.create.page'))
  for (const menu of [{ ...target, entry: null }, { ...target, area: 'document' as const }]) {
    const names = ids(documentMenu(menu, actions))
    assert.equal(new Set(names).size, names.length)
  }
})

test('transfer actions preserve the clicked pane and destination and do not offer uploads to tags', () => {
  const noop = () => {}
  const requests: Parameters<MenuActions['transfer']>[0][] = []
  const actions: MenuActions = { permissions: null, navigate: noop, split: () => false, create: noop,
    link: noop, clip: noop, remove: noop, trash: noop, transfer: request => requests.push(request) }
  for (const area of ['tree', 'document'] as const) {
    for (const entry of [book, page, local, global, null]) {
      if (!entry && area === 'document') continue
      const menu = documentMenu({ area, entry, workshop, sourceId: 7, book }, actions)
      for (const item of menu) {
        if (item.kind === 'action' && ['reader.download', 'reader.upload'].includes(item.id ?? '')) item.run()
      }
      assert.deepEqual(requests.splice(0), [
        ...(entry ? [{ kind: 'download', entry }] : []),
        ...(entry?.kind === 'tag' ? [] : [{ kind: 'upload', workshop, entry, sourceId: 7 }]),
      ])
    }
  }
})
