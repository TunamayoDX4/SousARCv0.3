import { StrictMode, useEffect, useState, type KeyboardEvent, type MouseEvent } from 'react'
import { createRoot } from 'react-dom/client'
import { ContextMenu, contextMenuAnchor } from '../../../src/reader/ContextMenu'
import type { MenuAnchor, MenuItem } from '../../../src/reader/contextMenuTypes'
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

createRoot(document.getElementById('root')!).render(<StrictMode><Fixture /></StrictMode>)
