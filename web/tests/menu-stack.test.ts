import assert from 'node:assert/strict'
import { test } from 'node:test'
import type { MenuItem, MenuHit } from '../src/reader/contextMenuTypes.ts'
import { composeMenu, menuSnapshot, registerMenuLayer, resolveMenu } from '../src/reader/menuStack.ts'

const action = (id: string, label = id): MenuItem => ({ kind: 'action', id, label, run() {} })
const submenu = (id: string, items: MenuItem[], label = id): MenuItem => ({ kind: 'submenu', id, label, items })
const separator: MenuItem = { kind: 'separator' }

test('matching IDs update in place and merge descendants without modifying the layer definitions', () => {
  const original = action('copy')
  const rename = action('rename')
  const oldPaste = action('paste')
  const initial = [original, submenu('tools', [rename, oldPaste])]
  const newCopy = { ...action('copy', 'Copy document'), disabled: true }
  const newPaste = action('paste', 'Paste document')
  const archive = action('archive')
  const close = action('close')
  assert.deepEqual(composeMenu([
    { op: 'add', items: initial },
    { op: 'add', items: [close, newCopy, submenu('tools', [newPaste, archive], 'Document tools')] },
  ]), [newCopy, submenu('tools', [rename, newPaste, archive], 'Document tools'), close])
  assert.deepEqual(initial, [original, submenu('tools', [rename, oldPaste])])
})

test('ordered reset and recursive removal clean up empty groups and separators', () => {
  const copy = action('copy')
  const paste = action('paste')
  const empty = submenu('empty', [separator, submenu('nested', [action('remove')])])
  assert.deepEqual(composeMenu([
    { op: 'add', items: [action('discard')] },
    { op: 'reset' },
    { op: 'add', items: [separator, copy, separator, empty, separator] },
    { op: 'remove', ids: ['remove', 'paste'] },
    { op: 'add', items: [paste, separator] },
  ]), [copy, separator, paste])
  assert.deepEqual(composeMenu([{ op: 'add', items: [paste] }, { op: 'reset' }]), [])
})

test('snapshot normalizes legacy rows and includes only the public JSON fields', () => {
  const legacy: MenuItem = { kind: 'action', label: 'Legacy', run() {} }
  const deleteItem = { ...action('delete'), danger: true, disabled: true }
  assert.deepEqual(menuSnapshot([separator, legacy, legacy, separator, separator,
    submenu('tools', [separator, deleteItem, separator]), submenu('empty', [separator]), separator]), {
    items: [
      { kind: 'action', id: '', label: 'Legacy', disabled: false, danger: false },
      { kind: 'action', id: '', label: 'Legacy', disabled: false, danger: false },
      { kind: 'separator' },
      { kind: 'submenu', id: 'tools', label: 'tools', disabled: false, items: [
        { kind: 'action', id: 'delete', label: 'delete', disabled: true, danger: true },
      ] },
    ],
  })
  assert.equal(menuSnapshot([separator, submenu('empty', [separator])]), null)
})

test('resolves ancestor layers first and cleans up each registration independently', () => {
  const parent = { parentElement: null } as HTMLElement
  const child = { parentElement: parent } as Element
  const hit: MenuHit = { element: child, x: 12, y: 34, keyboard: true }
  const replaced = action('same', 'child')
  const earlier = registerMenuLayer(child, actual => {
    assert.equal(actual, hit)
    return [{ op: 'add', items: [replaced] }]
  })
  const keep = action('keep')
  const outer = registerMenuLayer(parent, () => [{ op: 'add', items: [action('same', 'parent'), keep] }])
  const reset = registerMenuLayer(child, () => [{ op: 'reset' }])
  assert.deepEqual(resolveMenu(hit), [])
  reset()
  assert.deepEqual(resolveMenu(hit), [replaced, keep])
  outer()
  earlier()
  earlier()
  assert.deepEqual(resolveMenu(hit), [])
})

test('delegated dynamic descendants follow DOM depth even when registered first', () => {
  const parent = { parentElement: null } as HTMLElement
  const middle = { parentElement: parent, matches: (_selector: string) => false } as HTMLElement
  const a = action('a'), b = action('b'), c = action('c')
  const unregister = registerMenuLayer(parent, () => [{ op: 'add', items: [c] }], 'hr')
  registerMenuLayer(parent, () => [{ op: 'add', items: [a] }])
  registerMenuLayer(middle, () => [{ op: 'add', items: [b] }])
  const hit = { element: middle, x: 1, y: 2, keyboard: false }
  assert.deepEqual(resolveMenu(hit), [a, b])
  const element = { parentElement: middle, matches: (selector: string): boolean => selector === 'hr' } as Element
  assert.deepEqual(resolveMenu({ ...hit, element }), [a, b, c])
  unregister()
  assert.deepEqual(resolveMenu({ ...hit, element }), [a, b])
})
