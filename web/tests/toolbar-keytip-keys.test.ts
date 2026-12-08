import assert from 'node:assert/strict'
import { test } from 'node:test'
import { createToolbarKeytipKeys } from '../src/editor/toolbarKeytipKeys.ts'

const isTabKey = (key: string) => ['b', 'd', 'i', 't', '0', '1', '2', '3'].includes(key)

function event(key: string, options: Partial<KeyboardEvent> = {}): KeyboardEvent {
  return { key, code: '', getModifierState: () => false, ...options } as KeyboardEvent
}

test('Alt reveals keytips on release, direct Alt chords consume the matching releases', () => {
  const keys = createToolbarKeytipKeys()
  assert.equal(keys.down(event('Alt', { altKey: true }), 'idle', isTabKey), undefined)
  assert.deepEqual(keys.up(event('Alt')), { type: 'toggle' })
  assert.deepEqual(keys.down(event('D'), 'keytips', isTabKey), { type: 'key', key: 'd' })
  assert.deepEqual(keys.up(event('D')), { type: 'consume' })

  keys.down(event('Alt', { altKey: true }), 'idle', isTabKey)
  assert.deepEqual(keys.down(event('0', { altKey: true }), 'idle', isTabKey), { type: 'tab', key: '0' })
  assert.deepEqual(keys.up(event('0', { altKey: true })), { type: 'consume' })
  assert.deepEqual(keys.up(event('Alt')), { type: 'consume' })
  assert.deepEqual(keys.down(event('Dead', { code: 'KeyI', altKey: true }), 'idle', isTabKey),
    { type: 'tab', key: 'i' })
})

test('ordinary shortcuts, composing keys and AltGraph retain ownership', () => {
  const keys = createToolbarKeytipKeys()
  const altDown = event('Alt', { altKey: true })
  for (const key of [
    event('ArrowLeft', { altKey: true }),
    event('d', { altKey: true, ctrlKey: true }),
    event('d', { altKey: true, isComposing: true }),
    event('d', { altKey: true, keyCode: 229 }),
    event('d', { altKey: true, getModifierState: name => name === 'AltGraph' }),
  ]) {
    keys.down(altDown, 'idle', isTabKey)
    assert.equal(keys.down(key, 'idle', isTabKey), undefined)
    assert.equal(keys.up(event('Alt')), undefined)
  }
  keys.down(altDown, 'idle', isTabKey)
  keys.reset()
  assert.equal(keys.up(event('Alt')), undefined)
})

test('held keys cannot advance a second level or leak into the body after a command', () => {
  const keys = createToolbarKeytipKeys()
  for (const key of ['1', 'p', 'Enter']) {
    assert.deepEqual(keys.down(event(key), 'keytips', isTabKey), { type: 'key', key: key.toLowerCase() })
    assert.deepEqual(keys.down(event(key, { repeat: true }), 'keytips', isTabKey), { type: 'consume' })
    assert.deepEqual(keys.down(event(key, { repeat: true }), 'idle', isTabKey), { type: 'consume' })
    assert.deepEqual(keys.up(event(key)), { type: 'consume' })
    assert.equal(keys.down(event(key), 'idle', isTabKey), undefined)
  }
  assert.deepEqual(keys.down(event('Escape'), 'keytips', isTabKey), { type: 'escape' })
  assert.deepEqual(keys.down(event('Tab'), 'keytips', isTabKey), { type: 'dismiss' })
})

test('the picker handles arrow keys and their repeats while ordinary keytips allow arrow navigation', () => {
  const keys = createToolbarKeytipKeys()
  assert.deepEqual(keys.down(event('ArrowDown'), 'keytips', isTabKey), { type: 'dismiss' })
  assert.deepEqual(keys.down(event('ArrowDown'), 'picker', isTabKey), { type: 'key', key: 'arrowdown' })
  assert.deepEqual(keys.down(event('ArrowDown', { repeat: true }), 'picker', isTabKey),
    { type: 'key', key: 'arrowdown' })
  assert.deepEqual(keys.down(event('ArrowDown', { repeat: true }), 'idle', isTabKey), { type: 'consume' })
  assert.deepEqual(keys.up(event('ArrowDown')), { type: 'consume' })
})
