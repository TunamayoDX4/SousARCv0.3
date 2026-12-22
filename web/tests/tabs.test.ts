import assert from 'node:assert/strict'
import { test } from 'node:test'
import { addTab, beginEditing, closeTab, consumeAnchorRequest, exitEditor, forgetTabs, initialTabs, openAddressTab, openEntryTab,
  openPageEditorTab, reconcileTab, reference, restoreTabs, savedEditor, saveTabs, selectTab, selectedEntry, updateTab } from '../src/reader/tabs.ts'
import { moveLayout, panes, resizeLayout } from '../src/reader/layout.ts'
import { defaultCollectionDisplay, saveCollectionDisplay } from '../src/reader/collectionSettings.ts'
import type { Entry } from '../src/reader/types.ts'

const shop = { key: 'work', id: 'library', title: 'Library' }
const book: Entry = { key: 'book', kind: 'book', title: 'Book', id: null, parent: null, workshop: shop.key, scope: null }
const tree = { workshop: shop, entries: [book] }
const parentTab = updateTab(initialTabs(), 1, { selection: reference(book), workshop: shop.key, position: 200 })
const creating = { mode: 'create', sessionId: 'create-session', entry: book } as const
const child: Entry = { ...book, kind: 'page', key: 'child', parent: book.key, title: 'Child' }
const heading = 'AAAAAAAAAAA'

test('source and search requests keep their target in an existing editor, a new address clears it', () => {
  const editing = beginEditing(addTab(parentTab, shop.key), 1, { mode: 'update', sessionId: 'edit', entry: book })
  const source = openEntryTab(editing, 2, book, shop.key, heading, false, { target: 'source', returnTo: 'QgAAAAAAAAQ' })
  assert.deepEqual(source.tabs[0].anchorRequest, { anchor: heading, target: 'source' })
  const hit = openEntryTab(source, 2, book, shop.key, heading, true, { target: 'insertion' })
  assert.deepEqual(hit.tabs[0].anchorRequest, { anchor: heading, bodySearch: true, target: 'insertion' })
  const address = openAddressTab(hit, book, heading)
  assert.deepEqual(address.tabs[0].anchorRequest, { anchor: heading })
  assert.equal(address.tabs[0].referenceReturn, undefined)
})

test('a created page opens exactly one update tab in the source pane and survives missing tree metadata', () => {
  const other = addTab(parentTab, shop.key)
  const split = { ...other, layout: moveLayout(other.layout, 2, { kind: 'split', pane: 1, edge: 'right' }) }
  const editor = { mode: 'update', sessionId: 'created-request', entry: child } as const
  const next = openPageEditorTab(split, 1, editor)
  assert.equal(next.active, 3)
  assert.deepEqual(panes(next.layout).map(pane => pane.tabs), [[1, 3], [2]])
  assert.equal(next.tabs[0], parentTab.tabs[0])
  const opened = next.tabs.at(-1)!
  assert.deepEqual(opened.selection, reference(child))
  assert.equal(opened.editor, editor)
  assert.equal(opened.parentTab, undefined)
  assert.equal(openPageEditorTab(next, 1, editor), next)
  assert.equal(reconcileTab(opened, [shop], tree), opened)
  assert.equal(reconcileTab(opened, []), opened)
})

test('closing or cancelling creation returns to the originating parent even with intervening tabs', () => {
  const state = beginEditing(addTab(parentTab, shop.key), 1, creating)
  assert.equal(state.active, 3)
  assert.equal(state.tabs[2].parentTab, 1)
  for (const closed of [closeTab(state, 3), exitEditor(state, 3, creating.sessionId)]) {
    assert.equal(closed.active, 1)
    assert.equal(closed.tabs.length, 2)
    assert.equal(closed.tabs[0].position, 200)
  }
  const orphan = exitEditor(closeTab(state, 1), 3, creating.sessionId)
  assert.equal(orphan.active, 3)
  assert.equal(orphan.tabs.at(-1)?.editor, undefined)
  assert.deepEqual(orphan.tabs.at(-1)?.selection, reference(book))
})

test('a late save promotes only its original session and preserves the foreground view', () => {
  const draft = beginEditing(parentTab, 1, creating)
  const target = openEntryTab(draft, 2, book, shop.key, 'section')
  assert.equal(target.active, 3)
  assert.equal(target.tabs[1].editor, creating)
  const promoted = savedEditor(target, 2, creating.sessionId, child)
  assert.equal(promoted.active, 3)
  assert.deepEqual(promoted.tabs[1].editor, { mode: 'update', sessionId: creating.sessionId, entry: child })
  assert.equal(promoted.tabs[0].position, 200)
  assert.deepEqual(promoted.tabs[2].anchorRequest, { anchor: 'section' })
  assert.deepEqual(promoted.tabs[1].selection, reference(child))
  const viewed = exitEditor(promoted, 2, creating.sessionId)
  assert.deepEqual(viewed.tabs[1].selection, reference(child))
  assert.equal(viewed.tabs[1].editor, undefined)

  const reused = beginEditing(closeTab(draft, 2), 1, { ...creating, sessionId: 'other-session' })
  assert.equal(reused.active, 2)
  assert.strictEqual(savedEditor(reused, 2, creating.sessionId, child), reused)
  assert.strictEqual(exitEditor(reused, 2, creating.sessionId), reused)
})

test('opening an edited document from navigation, a copied address, or a second edit action selects its editor', () => {
  const ordinary = openEntryTab(addTab(parentTab, shop.key), 2, book, shop.key, null)
  const split = { ...ordinary, layout: moveLayout(ordinary.layout, 2, { kind: 'split', pane: 1, edge: 'right' }) }
  const editing = beginEditing(split, 1, { mode: 'update', entry: book, sessionId: 'first' })
  const other = selectTab(editing, 2)
  for (const next of [openEntryTab(other, 2, book, shop.key, null), openAddressTab(other, book),
    beginEditing(other, 2, { mode: 'update', entry: book, sessionId: 'second' })]) {
    assert.equal(next.active, 1)
    assert.equal(next.tabs.length, 2)
    assert.deepEqual(next.tabs, editing.tabs)
    assert.equal(next.tabs[0].position, 200)
  }
})

test('an anchor targets the existing editor session from either an address or a document link', () => {
  const editor = { mode: 'update', entry: book, sessionId: 'original' } as const
  const editing = beginEditing(addTab(parentTab, shop.key), 1, editor)
  const other = selectTab(editing, 2)
  const opened = openAddressTab(other, book, heading)
  const first = opened.tabs[0].anchorRequest!
  const again = openEntryTab(opened, 1, book, shop.key, heading)
  const second = again.tabs[0].anchorRequest!
  assert.deepEqual(first, { anchor: heading })
  assert.deepEqual(second, first)
  assert.notStrictEqual(second, first)
  assert.strictEqual(consumeAnchorRequest(again, 1, first), again)
  for (const state of [opened, again, consumeAnchorRequest(again, 1, second)]) {
    assert.equal(state.active, 1)
    assert.strictEqual(state.tabs[0].editor, editor)
    assert.strictEqual(state.tabs[1], other.tabs[1])
    assert.equal(state.tabs[0].position, 200)
  }
  assert.equal(consumeAnchorRequest(again, 1, second).tabs[0].anchorRequest, undefined)
  assert.strictEqual(savedEditor(again, 1, editor.sessionId, { ...book, title: 'Saved' }).tabs[0].anchorRequest, second)
  assert.equal(exitEditor(again, 1, editor.sessionId).tabs[0].anchorRequest, undefined)
  assert.equal(openEntryTab(again, 2, book, shop.key, null).tabs[0].anchorRequest, undefined)
  assert.equal(closeTab(again, 1).tabs[0].anchorRequest, undefined)
})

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

test('repeated anchors navigate the same reading tab while retaining ordinary reading and search positions', () => {
  const searching = updateTab(parentTab, 1, { search: { query: 'heading', workshop: null }, searchTop: 240, showingSearch: true })
  const opened = openAddressTab(addTab(searching, shop.key), book, heading)
  const first = opened.tabs[0].anchorRequest!
  assert.deepEqual(first, { anchor: heading })
  assert.equal(opened.active, 1)
  assert.equal(opened.tabs.length, 2)
  assert.equal(opened.tabs[0].position, 200)
  assert.equal(opened.tabs[0].showingSearch, false)
  assert.equal(opened.tabs[0].searchTop, 240)
  assert.strictEqual(opened.tabs[0].search, searching.tabs[0].search)
  assert.strictEqual(updateTab(opened, 1, { tags: true }).tabs[0].anchorRequest, first)

  const repeated = openEntryTab(opened, 1, book, shop.key, heading)
  const second = repeated.tabs[0].anchorRequest!
  assert.notStrictEqual(second, first)
  assert.deepEqual(second, first)
  assert.strictEqual(consumeAnchorRequest(repeated, 1, first, 300), repeated)
  const consumed = consumeAnchorRequest(repeated, 1, second, 400)
  assert.equal(consumed.tabs[0].anchorRequest, undefined)
  assert.equal(openAddressTab(consumed, book).tabs[0].position, 400)
  assert.equal(updateTab(repeated, 1, { showingSearch: true }).tabs[0].anchorRequest, undefined)

  const fresh = openAddressTab(opened, child, heading)
  assert.equal(fresh.active, 2)
  assert.deepEqual(fresh.tabs[1].selection, reference(child))
  assert.deepEqual(fresh.tabs[1].anchorRequest, { anchor: heading })
  assert.equal(fresh.tabs[1].position, 0)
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
    const editing = beginEditing(parentTab, 1, creating)
    restoreTabs('owner')
    saveTabs('owner', editing)
    assert.deepEqual(restoreTabs('owner'), editing)
    assert.deepEqual(restoreTabs('other'), initialTabs())
    restoreTabs('owner')
    const anchoredReader = openAddressTab(parentTab, book, heading)
    const anchoredEditor = openAddressTab(beginEditing(parentTab, 1, { mode: 'update', entry: book, sessionId: 'anchor' }), book, heading)
    for (const anchored of [anchoredReader, anchoredEditor]) {
      saveTabs('owner', anchored)
      assert.equal(storage.get('sousarc.reader.tabs.v2')!.includes('anchorRequest'), false)
      assert.equal(restoreTabs('owner').tabs[0].anchorRequest, undefined)
      assert.equal(restoreTabs('owner').tabs[0].position, 200)
    }
    const promoted = savedEditor(editing, 2, creating.sessionId, child)
    saveTabs('owner', promoted)
    assert.deepEqual(restoreTabs('owner').tabs[1].editor, promoted.tabs[1].editor)
    for (const editor of [{ ...creating, sessionId: '' }, { ...creating, entry: child }, { mode: 'invalid' }]) {
      const tabs = [editing.tabs[0], { ...editing.tabs[1], editor }]
      storage.set('sousarc.reader.tabs.v2', JSON.stringify({ owner: 'owner', ...editing, tabs }))
      assert.deepEqual(restoreTabs('owner'), initialTabs())
    }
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

test('collection preferences initialize legacy and new tabs while a saved view keeps its own settings', t => {
  const preference = { layout: 'large', sort: 'name-desc' } as const
  const storage = new Map<string, string>()
  const browserStorage = { getItem: (key: string) => storage.get(key) ?? null,
    setItem: (key: string, value: string) => storage.set(key, value), removeItem: (key: string) => storage.delete(key) }
  for (const name of ['localStorage', 'sessionStorage']) {
    const original = Object.getOwnPropertyDescriptor(globalThis, name)
    Object.defineProperty(globalThis, name, { configurable: true, value: browserStorage })
    t.after(() => {
      if (original) Object.defineProperty(globalThis, name, original)
      else Reflect.deleteProperty(globalThis, name)
    })
  }
  t.after(forgetTabs)

  const { collectionDisplay: _display, collectionView: _view, ...legacy } = parentTab.tabs[0]
  browserStorage.setItem('sousarc.reader.tabs.v1', JSON.stringify({ owner: 'reader', active: 1, tabs: [legacy] }))
  saveCollectionDisplay('reader', preference)
  const restored = restoreTabs('reader')
  assert.deepEqual(restored.tabs[0].collectionDisplay, preference)
  const displayed = updateTab(restored, 1, {
    collectionDisplay: defaultCollectionDisplay, collectionView: { open: true, top: 240, origin: 'footer' },
  })
  const added = addTab(displayed, shop.key)
  assert.deepEqual(added.tabs[1].collectionDisplay, preference)
  assert.equal(added.tabs[1].collectionView, null)
  saveTabs('reader', added)
  assert.deepEqual(restoreTabs('reader'), added)
  assert.deepEqual(restoreTabs('other').tabs[0].collectionDisplay, defaultCollectionDisplay)

  assert.equal(openAddressTab(displayed, book).tabs[0].collectionView, null)
  assert.equal(openEntryTab(displayed, 1, child, shop.key, null).tabs[0].collectionView, null)
  assert.equal(beginEditing(displayed, 1, { mode: 'update', sessionId: 'edit', entry: book }).tabs[0].collectionView, null)
  assert.equal(reconcileTab(displayed.tabs[0], [shop], { workshop: shop, entries: [] }).collectionView, null)
})

test('a newly opened browser tab isolates its editor sessions from the opener, while reload restores its own', t => {
  const source = beginEditing(parentTab, 1, creating)
  const snapshot = JSON.stringify({ owner: 'owner', ...source })
  const stored = Object.getOwnPropertyDescriptor(globalThis, 'sessionStorage')
  const browser = Object.getOwnPropertyDescriptor(globalThis, 'window')
  Object.defineProperty(globalThis, 'sessionStorage', { configurable: true, value: {
    getItem: () => snapshot, removeItem: () => {},
  } })
  Object.defineProperty(globalThis, 'window', { configurable: true, value: { opener: {} } })
  let navigation = 'navigate'
  t.mock.method(performance, 'getEntriesByType', () => [{ type: navigation }])
  try {
    assert.deepEqual(restoreTabs('owner'), initialTabs())
    navigation = 'reload'
    assert.deepEqual(restoreTabs('owner'), source)
  } finally {
    forgetTabs()
    if (stored) Object.defineProperty(globalThis, 'sessionStorage', stored)
    else Reflect.deleteProperty(globalThis, 'sessionStorage')
    if (browser) Object.defineProperty(globalThis, 'window', browser)
    else Reflect.deleteProperty(globalThis, 'window')
  }
})
