import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addTab, closeTab, forgetTabs, initialTabs, reconcileTab, reference, restoreTabs, saveTabs, selectedEntry, updateTab } from '../src/reader/tabs.ts'
import type { Entry } from '../src/reader/types.ts'

const shop = { key: 'work', id: 'library', title: 'Library' }
const book: Entry = { key: 'book', kind: 'book', title: 'Book', id: null, parent: null, workshop: shop.key, scope: null }
const tree = { workshop: shop, entries: [book] }

test('only initial discovery opens the first entry; explicit empty tabs survive a fresh tree', () => {
  const first = reconcileTab(initialTabs().tabs[0], [shop], tree)
  assert.deepEqual(first.selection, { key: book.key })
  assert.deepEqual(selectedEntry(first, tree), book)
  const second = addTab({ active: first.id, tabs: [first] }, shop.key).tabs[1]
  assert.equal(reconcileTab(second, [shop], tree), second)
  assert.equal(selectedEntry(second, tree), null)
  assert.equal(reconcileTab(first, [shop]), first)
  assert.equal(reconcileTab(first, [shop], { workshop: shop, entries: [] }).selection, null)
})

test('closing tabs selects the right neighbor, then the left, leaving one empty tab at the end', () => {
  let state = addTab(addTab(initialTabs(), shop.key), shop.key)
  state = closeTab({ ...state, active: 2 }, 2)
  assert.equal(state.active, 3)
  assert.equal(closeTab(state, 1).active, 3)
  state = closeTab(state, 3)
  assert.equal(state.active, 1)
  state = closeTab(state, 1)
  assert.equal(state.tabs.length, 1)
  assert.equal(state.tabs[0].selection, null)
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
