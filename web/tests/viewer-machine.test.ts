import assert from 'node:assert/strict'
import { test } from 'node:test'
import { scale, transition } from '../src/images/viewerMachine.ts'
import type { ViewerAction, ViewerStack, Viewing } from '../src/images/viewerState.ts'

const natural = { width: 800, height: 600 }
const viewport = { width: 400, height: 300 }
const centre = { x: 0, y: 0 }
const fit: Viewing = { kind: 'viewing', natural, viewport, zoom: 'fit', offset: centre }
const original: Viewing = { ...fit, zoom: 1 }
const down = { type: 'down', pointerId: 7, point: centre, button: 0, buttons: 1 } as const
const move = { type: 'move', pointerId: 7, point: { x: 20, y: -12 }, buttons: 1 } as const
const up = { ...down, type: 'up', buttons: 0 } as const
const shifted = { ...original, offset: move.point }

function run(stack: ViewerStack, ...actions: ViewerAction[]) {
  return actions.reduce(transition, stack)
}

function activeGestures(zoom = 1) {
  const view = { ...original, zoom }
  return [transition([{ ...view, offset: move.point }], down), run([view], down, move)]
}

function ratio(stack: ViewerStack) {
  const [view] = stack
  assert.ok(view?.kind === 'viewing')
  return scale(view)
}

test('only open starts loading and controls wait for the image to load', () => {
  const opened = transition([], { type: 'open' })
  assert.deepEqual(opened, [{ kind: 'loading', viewport: { width: 0, height: 0 } }])
  const loading = transition(opened, { type: 'resize', viewport })
  assert.deepEqual(loading, [{ kind: 'loading', viewport }])
  const controls: ViewerAction[] = [
    down, move, up, { type: 'interrupt' }, { type: 'zoom', steps: 1 },
    { type: 'pan', delta: move.point }, { type: 'reset', zoom: 1 },
  ]
  for (const action of controls) assert.deepEqual(transition(loading, action), loading)
  const ready = transition(loading, { type: 'loaded', natural })
  assert.deepEqual(ready, [fit])
  assert.equal(ratio(ready), 0.5)
  for (const action of [...controls, { type: 'resize', viewport }, { type: 'loaded', natural }] as const) {
    assert.deepEqual(transition([], action), [])
  }
})

test('fit uses the limiting dimension after measurement and resize', () => {
  assert.equal(scale({ ...fit, viewport: { width: 0, height: 0 } }), 1)
  const narrow = transition([fit], { type: 'resize', viewport: { width: 200, height: 300 } })
  assert.equal(ratio(narrow), 0.25)
  assert.equal(ratio(transition(narrow, { type: 'resize', viewport: { width: 800, height: 300 } })), 0.5)
})

test('close and error discard loading, the view and any active gesture', () => {
  for (const type of ['close', 'error'] as const) {
    for (const stack of [[], transition([], { type: 'open' }), [original], ...activeGestures()] as const) {
      assert.deepEqual(transition(stack, { type }), [])
    }
  }
})

test('a left click zooms at release, a right click reverses it and a middle click centres fit', () => {
  const point = { x: 40, y: -20 }
  const enlarged = run([original], { ...down, point: { x: 38, y: -20 } }, { ...up, point })
  assert.deepEqual(enlarged, [{ ...original, zoom: 1.25, offset: { x: -10, y: 5 } }])
  assert.deepEqual(run(enlarged, { ...down, point, button: 2, buttons: 2 }, { ...up, point, button: 2 }), [original])
  assert.deepEqual(run(enlarged, { ...down, button: 1, buttons: 4 }, { ...up, button: 1 }), [fit])
})

test('the four-pixel threshold uses distance from the press and includes the final sample', () => {
  const pressed = transition([original], down)
  assert.deepEqual(pressed, [original, { kind: 'pressed', pointerId: 7, button: 0, start: centre }])
  const near = transition(pressed, { ...move, point: { x: 2, y: 2 } })
  assert.deepEqual(near, pressed)
  const point = { x: 3, y: 3 }
  const drag = transition(near, { ...move, point })
  assert.deepEqual(drag, [{ ...original, offset: point }, { kind: 'panning', pointerId: 7, previous: point }])
  assert.deepEqual(transition(drag, up), [original])
  const edge = { x: 0, y: -4 }
  assert.deepEqual(transition(pressed, { ...up, point: edge }), [{ ...original, offset: edge }])
})

test('middle and right drags cancel the click even when released back at the start', () => {
  const point = { x: 4, y: 0 }
  for (const [button, buttons] of [[1, 4], [2, 2]]) {
    const pressed = transition([shifted], { ...down, button, buttons })
    assert.deepEqual(transition(pressed, { ...move, buttons, point: { x: 3, y: 0 } }), pressed)
    assert.deepEqual(transition(pressed, { ...move, buttons: buttons | 1, point: centre }), [shifted])
    const cancelled = transition(pressed, { ...move, point, buttons })
    assert.deepEqual(cancelled, [shifted])
    assert.deepEqual(transition(cancelled, { ...up, button }), [shifted])
    assert.deepEqual(transition(pressed, { ...up, button, point }), [shifted])
  }
})

test('only a single matching button can start or continue a gesture', () => {
  for (const [button, buttons] of [[-1, 1], [3, 8], [0, 0], [0, 2], [0, 3], [1, 2], [2, 4]]) {
    assert.deepEqual(transition([original], { ...down, button, buttons }), [original], `button=${button}, buttons=${buttons}`)
  }
  for (const active of activeGestures()) {
    for (const buttons of [0, 2, 3]) {
      assert.deepEqual(transition(active, { ...move, buttons, point: centre }), [shifted])
    }
    assert.deepEqual(transition(active, { ...up, button: 2 }), [shifted])
    assert.deepEqual(transition(active, { ...up, buttons: 2 }), [shifted])
  }
})

test('interrupt drops only the gesture, tolerates repeats and permits an immediate new drag', () => {
  const preserved = { ...shifted, zoom: 2 }
  for (const active of activeGestures(2)) {
    for (const action of [{ type: 'interrupt' }, { type: 'interrupt', pointerId: 7 }] as const) {
      const idle = transition(active, action)
      assert.deepEqual(idle, [preserved])
      const repeated = run(idle, action, move, up)
      assert.deepEqual(repeated, [preserved])
      const resumed = run(repeated, down, { ...up, point: move.point })
      assert.deepEqual(resumed, [{ ...preserved, offset: { x: 40, y: -24 } }])
    }
  }
})

test('a new press replaces a stale press or drag even when the pointer ID is reused', () => {
  const point = { x: 60, y: 40 }
  for (const active of activeGestures()) {
    for (const pointerId of [7, 8]) {
      const fresh = transition(active, { ...down, pointerId, point })
      assert.deepEqual(fresh, [shifted, { kind: 'pressed', pointerId, button: 0, start: point }])
      const clicked = transition(fresh, { ...up, pointerId, point })
      assert.deepEqual(clicked, [{ ...original, zoom: 1.25, offset: { x: 10, y: -25 } }])
    }
  }
})

test('late move, up and interrupt from the previous pointer cannot disturb its replacement', () => {
  const pressed = run([original], down, { ...down, pointerId: 8 })
  const drag = transition(pressed, { ...move, pointerId: 8 })
  for (const active of [pressed, drag]) {
    assert.deepEqual(run(active, { ...move, point: { x: 80, y: 6 } }, up, { type: 'interrupt', pointerId: 7 }), active)
  }
  assert.deepEqual(transition(drag, { ...up, pointerId: 8, point: { x: 22, y: -10 } }),
    [{ ...original, offset: { x: 22, y: -10 } }])
})

test('view commands and actual size changes end a gesture before applying their effect', () => {
  const wider = { width: 780, height: 300 }
  const commands: [ViewerAction, Viewing][] = [
    [{ type: 'pan', delta: { x: -40, y: 0 } }, { ...original, offset: { x: -20, y: -12 } }],
    [{ type: 'pan', delta: { x: 500, y: -500 } }, { ...original, offset: { x: 200, y: -150 } }],
    [{ type: 'zoom', steps: 1 }, { ...original, zoom: 1.25, offset: { x: 25, y: -15 } }],
    [{ type: 'reset', zoom: 1 }, original],
    [{ type: 'reset', zoom: 'fit' }, fit],
    [{ type: 'resize', viewport: wider }, { ...original, viewport: wider, offset: { x: 10, y: -12 } }],
  ]
  for (const active of activeGestures()) {
    assert.deepEqual(transition(active, { type: 'resize', viewport: { ...viewport } }), active)
    for (const [action, expected] of commands) {
      const idle = transition(active, action)
      assert.deepEqual(idle, [expected], action.type)
      assert.deepEqual(run(idle, move, up), [expected])
    }
  }
})

test('zoom accepts fractional steps, preserves its anchor and respects fit and original scale limits', () => {
  const half = { type: 'zoom', steps: 0.5, anchor: { x: 40, y: 8 } } as const
  const zoomed = transition([shifted], half)
  assert.ok(Math.abs(ratio(zoomed) - Math.sqrt(1.25)) < 1e-12)
  assert.deepEqual(transition([shifted], { ...half, steps: 1 }), [{ ...original, zoom: 1.25, offset: { x: 15, y: -17 } }])
  const small = { ...fit, natural: { width: 200, height: 150 } }
  for (const [view, min, max] of [[fit, 1 / 16, 8], [small, 1 / 8, 16]] as const) {
    assert.equal(ratio(transition([view], { type: 'zoom', steps: -100 })), min)
    assert.equal(ratio(transition([view], { type: 'zoom', steps: 100 })), max)
  }
})
