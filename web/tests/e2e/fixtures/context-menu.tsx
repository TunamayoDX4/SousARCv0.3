import { StrictMode, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { ContextMenu, contextMenuAnchor } from '../../../src/reader/ContextMenu'
import type { MenuAnchor, MenuHit, MenuItem } from '../../../src/reader/contextMenuTypes'
import { registerMenuLayer, resolveMenu } from '../../../src/reader/menuStack'
import '../../../src/theme.css'

function Fixture() {
  const [anchor, setAnchor] = useState<MenuAnchor | null>(null)
  const [revision, setRevision] = useState(0)
  const [result, setResult] = useState('')
  const [bubbled, setBubbled] = useState('')
  const empty = new URLSearchParams(location.search).has('empty')
  useEffect(() => {
    const refresh = () => setRevision(previous => previous + 1)
    window.addEventListener('refresh-menu', refresh)
    return () => window.removeEventListener('refresh-menu', refresh)
  }, [])
  const action = (label: string, disabled = false): MenuItem => ({
    kind: 'action', label, disabled, run: () => setResult(previous => previous + label + '/' + revision),
  })
  const separator: MenuItem = { kind: 'separator' }
  const emptyGroup: MenuItem = { kind: 'submenu', label: 'Empty', items: [separator] }
  const items: MenuItem[] = empty ? [separator, emptyGroup] : [
    separator, emptyGroup, action('Unavailable', true),
    { kind: 'submenu', label: 'Destinations', items: [
      ...(revision ? [action('New destination')] : []),
      { kind: 'submenu', label: 'Recent', items: revision >= 3 ? [] : [action('Library A'), action('Library B')] },
      ...Array.from({ length: 40 }, (_, index): MenuItem => index === 30
        ? { kind: 'submenu', label: 'More locations', items: [action('Library C')] } : action('Location ' + index)),
    ] },
    separator, emptyGroup, separator, action('Rename'),
    { kind: 'submenu', label: 'More', items: [action('Properties')] },
    action('Archive'), emptyGroup, separator,
  ]
  function open(event: MouseEvent<HTMLElement> | KeyboardEvent<HTMLElement>) {
    const next = contextMenuAnchor(event)
    if (next) setAnchor(next)
  }
  return <div style={{ margin: '40px 80px', width: 'max-content', height: 27, overflow: 'hidden' }}
    onKeyDown={event => setBubbled(event.key)} onContextMenu={() => setBubbled('mouse')}>
    <button onContextMenu={open} onKeyDown={open}><span>Trigger</span></button>
    <button style={{ position: 'fixed', left: 16, bottom: 12 }}>Outside</button>
    <span onContextMenu={open}>Reading area</span>
    <output id="result" data-revision={revision}>{result}</output>
    <output id="bubbled">{bubbled}</output>
    {anchor && <ContextMenu anchor={anchor} items={items} onClose={() => setAnchor(null)} />}
  </div>
}

function LayeredFixture() {
  const parent = useRef<HTMLElement>(null)
  const child = useRef<HTMLDivElement>(null)
  const input = useRef<HTMLInputElement>(null)
  const [allowed, setAllowed] = useState(false)
  const [menu, setMenu] = useState<{ anchor: MenuAnchor; hit: MenuHit } | null>(null)
  const [items, setItems] = useState<MenuItem[]>([])
  const [result, setResult] = useState('')

  useEffect(() => {
    const refresh = () => setAllowed(true)
    window.addEventListener('refresh-menu', refresh)
    return () => window.removeEventListener('refresh-menu', refresh)
  }, [])

  useLayoutEffect(() => {
    const action = (id: string, label: string, disabled = false): MenuItem => ({
      kind: 'action', id, label, disabled, run: () => setResult(label),
    })
    const tools = (item: MenuItem): MenuItem => ({ kind: 'submenu', id: 'tools', label: 'Tools', items: [item] })
    const unregisterParent = registerMenuLayer(parent.current!, () => [{ op: 'add', items: [
      action('base', 'Parent action'), { kind: 'separator' }, tools(action('read', 'Read')),
    ] }])
    const unregisterChild = registerMenuLayer(child.current!, () => [{ op: 'add', items: [
      action('base', 'Child action'), tools(action('write', allowed ? 'Write' : 'Write pending', !allowed)),
    ] }])
    const unregisterInput = registerMenuLayer(input.current!, () => [{ op: 'reset' }])
    return () => { unregisterInput(); unregisterChild(); unregisterParent() }
  }, [allowed])

  useLayoutEffect(() => {
    if (menu) setItems(resolveMenu(menu.hit))
  }, [menu, allowed])

  return <section ref={parent} style={{ padding: 40 }} onContextMenu={event => {
    if (!(event.target instanceof Element)) return
    const hit = { element: event.target, x: event.clientX, y: event.clientY, keyboard: false }
    if (!resolveMenu(hit).length) return
    const anchor = contextMenuAnchor(event)
    if (anchor) setMenu({ anchor, hit })
  }}>
    <p>Layer parent</p>
    <div ref={child}><p>Layer child</p><input ref={input} aria-label="Excluded input" defaultValue="Unchanged" /></div>
    <button type="button">Keep focus</button>
    <output id="result">{result}</output>
    {menu && items.length > 0 && <ContextMenu anchor={menu.anchor} items={items} onClose={() => setMenu(null)} />}
  </section>
}

export default function FixtureApp() {
  const layers = new URLSearchParams(location.search).has('layers')
  return <StrictMode>{layers ? <LayeredFixture /> : <Fixture />}</StrictMode>
}
