import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addTab, closeTab, forgetTabs, initialTabs, openAddressTab, reconcileTab, reference, restoreTabs, saveTabs, selectTab, selectedEntry, updateTab } from '../src/reader/tabs.ts'
import { moveLayout, panes, resizeLayout } from '../src/reader/layout.ts'
import type { Entry } from '../src/reader/types.ts'

const shop = { key: 'work', id: 'library', title: 'Library' }
const book: Entry = { key: 'book', kind: 'book', title: 'Book', id: null, parent: null, workshop: shop.key, scope: null }
const tree = { workshop: shop, entries: [book] }

test('only initial discovery opens the first entry; explicit empty tabs survive a fresh tree', () => {
  const first = reconcileTab(initialTabs().tabs[0], [shop], tree)
  assert.deepEqual(first.selection, { key: book.key })
  assert.deepEqual(selectedEntry(first, tree), book)
  const second = addTab({ ...initialTabs(), tabs: [first] }, shop.key).tabs[1]
  assert.equal(reconcileTab(second, [shop], tree), second)
  assert.equal(selectedEntry(second, tree), null)
  assert.equal(reconcileTab(first, [shop]), first)
  assert.equal(reconcileTab(first, [shop], { workshop: shop, entries: [] }).selection, null)
})

test('closing tabs selects the right neighbor, then the left, leaving one empty tab at the end', () => {
  let state = addTab(addTab(initialTabs(), shop.key), shop.key)
  state = closeTab(selectTab(state, 2), 2)
  assert.equal(state.active, 3)
  assert.equal(closeTab(state, 1).active, 3)
  state = closeTab(state, 3)
  assert.equal(state.active, 1)
  state = closeTab(state, 1)
  assert.equal(state.tabs.length, 1)
  assert.equal(state.tabs[0].selection, null)
})

test('opening an address reuses the document or an empty tab and preserves reading positions', () => {
  const first = updateTab(initialTabs(), 1, { workshop: shop.key, selection: reference(book), position: 120 })
  const page: Entry = { ...book, kind: 'page', key: 'page', parent: book.key }
  const second = openAddressTab(addTab(first, shop.key), page)
  assert.equal(second.tabs.length, 2)
  assert.equal(second.active, 2)
  assert.deepEqual(second.tabs[1].selection, reference(page))
  assert.equal(second.tabs[1].position, 0)

  const reopened = openAddressTab(second, book)
  assert.equal(reopened.tabs.length, 2)
  assert.equal(reopened.active, 1)
  assert.equal(reopened.tabs[0].position, 120)

  const third = openAddressTab(reopened, { ...page, key: 'another-page' })
  assert.equal(third.tabs.length, 3)
  assert.equal(third.active, 3)
  assert.equal(third.tabs[0].position, 120)
})

test('closing the last tab of a pane foregrounds a surviving selected tab', () => {
  const state = addTab(addTab(initialTabs(), shop.key), shop.key)
  const layout = moveLayout(state.layout, state.active, { kind: 'split', pane: 1, edge: 'right' })
  const split = { ...state, layout }
  const first = selectTab(split, 1)
  assert.deepEqual(panes(first.layout).map(pane => pane.active), [1, 3])
  const closed = closeTab(selectTab(first, 3), 3)
  assert.equal(closed.active, 1)
  assert.deepEqual(panes(closed.layout).map(pane => pane.tabs), [[1, 2]])
})

test('a Global Tag selected from search can be reopened without a personal WorkShop', () => {
  const tag: Entry = { ...book, key: 'global', kind: 'tag', scope: 'global', workshop: null }
  const tab = { ...initialTabs().tabs[0], selection: reference(tag) }
  assert.deepEqual(selectedEntry(reconcileTab(tab, [])), tag)
  assert.equal(reconcileTab(tab, [shop], tree).selection, null)
})

test('revoking a WorkShop clears its document and scoped search while an all-WorkShop search survives', () => {
  const tab = { ...initialTabs().tabs[0], workshop: shop.key, selection: reference(book),
    showingSearch: true, search: { workshop: shop.key, query: 'term' } }
  const cleared = reconcileTab(tab, [])
  assert.equal(cleared.selection, null)
  assert.equal(cleared.showingSearch, false)
  assert.equal(cleared.search, null)
  assert.equal(reconcileTab({ ...tab, search: { workshop: null, query: 'term' } }, []).showingSearch, true)
})

test('tab snapshots belong to the confirmed owner and a late pagehide cannot undo logout', () => {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage')
  const storage = new Map<string, string>()
  Object.defineProperty(globalThis, 'sessionStorage', { configurable: true, value: {
    getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => storage.set(key, value),
    removeItem: (key: string) => storage.delete(key),
  } })
  try {
    const state = updateTab(addTab(restoreTabs('owner'), shop.key), 2, {
      search: { query: 'reading', workshop: null }, showingSearch: true, searchTop: 240,
    })
    saveTabs('owner', state)
    assert.deepEqual(restoreTabs('owner'), state)
    assert.deepEqual(restoreTabs('other'), initialTabs())
    forgetTabs()
    saveTabs('other', state)
    assert.equal(storage.size, 0)
    storage.set('sousarc.reader.tabs.v1', JSON.stringify({ owner: 'owner', tabs: state.tabs, active: state.active }))
    assert.deepEqual(restoreTabs('owner'), state)
    saveTabs('owner', state)
    assert.equal(storage.has('sousarc.reader.tabs.v1'), false)
    const layout = moveLayout(state.layout, 2, { kind: 'split', pane: 1, edge: 'left' })
    const split = { ...state, layout: resizeLayout(layout, layout.id, 0.4) }
    saveTabs('owner', split)
    assert.deepEqual(restoreTabs('owner'), split)
    const invalidLayouts = [
      { kind: 'pane', id: 1, tabs: [1, 1, 2], active: 2 },
      { kind: 'pane', id: 1, tabs: [2], active: 2 },
      { ...split.layout, ratio: 1 },
      { ...split.layout, second: panes(layout)[0] },
    ]
    for (const invalid of invalidLayouts) {
      storage.set('sousarc.reader.tabs.v2', JSON.stringify({ owner: 'owner', ...state, layout: invalid }))
      assert.deepEqual(restoreTabs('owner'), initialTabs())
    }
    const fresh = restoreTabs('owner')
    saveTabs('owner', fresh)
    const key = [...storage.keys()][0]
    for (const value of ['{', JSON.stringify({ owner: 'owner', active: 2, tabs: [null] }),
      JSON.stringify({ owner: 'owner', active: 1, tabs: [fresh.tabs[0], fresh.tabs[0]] })]) {
      storage.set(key, value)
      assert.deepEqual(restoreTabs('owner'), initialTabs())
    }
  } finally {
    forgetTabs()
    if (descriptor) Object.defineProperty(globalThis, 'sessionStorage', descriptor)
    else Reflect.deleteProperty(globalThis, 'sessionStorage')
  }
})
