import { StrictMode, useRef, useState, type Dispatch, type SetStateAction } from 'react'
import { createRoot } from 'react-dom/client'
import { ContextMenu, contextMenuAnchor } from '../../../src/reader/ContextMenu'
import type { MenuAnchor } from '../../../src/reader/contextMenuTypes'
import { WindowWidget } from '../../../src/widgets/WindowWidget'
import '../../../src/theme.css'

function Fixture() {
  const [floating, setFloating] = useState(false)
  const [second, setSecond] = useState(false)
  const [modal, setModal] = useState(false)
  const [modalChild, setModalChild] = useState(false)
  const [busy, setBusy] = useState(false)
  const [long, setLong] = useState(false)
  const [closes, setCloses] = useState(0)
  const [menu, setMenu] = useState<MenuAnchor | null>(null)
  const outside = useRef<HTMLInputElement>(null)

  function close(setOpen: Dispatch<SetStateAction<boolean>>) {
    setCloses(count => count + 1)
    setOpen(false)
  }

  return <div style={{ padding: 12 }}>
    <button onClick={() => setFloating(true)}>Open floating</button>
    <button onClick={() => setModal(true)}>Open modal</button>
    <label>Background editor <input ref={outside} /></label>
    <output aria-label="Close calls">{closes}</output>
    {floating && <WindowWidget title="Floating" mode="floating" className="test-floating"
      onClose={() => close(setFloating)} actions={<button>Floating action</button>}>
      <label>Window editor <input /></label>
      <button onClick={() => setSecond(true)}>Open another</button>
      <button onClick={() => setLong(true)}>Expand body</button>
      {long && <div style={{ height: 1200 }} />}
      {long && <p>End of body</p>}
      {second && <WindowWidget title="Second" mode="floating" onClose={() => close(setSecond)}>
        <button onKeyDown={event => setMenu(contextMenuAnchor(event))}>Open menu</button>
        {menu && <ContextMenu anchor={menu} items={[{ kind: 'action', label: 'Menu item', run: () => {} }]}
          onClose={() => setMenu(null)} />}
      </WindowWidget>}
    </WindowWidget>}
    {modal && <WindowWidget title="Modal" mode="modal" returnFocusRef={outside}
      closeDisabled={busy} onClose={() => close(setModal)}>
      <label>Title input <input autoFocus /></label>
      <button onClick={() => setBusy(value => !value)}>Toggle busy</button>
      <button onClick={() => setModalChild(true)}>Open child modal</button>
      {modalChild && <WindowWidget title="Child modal" mode="modal" onClose={() => close(setModalChild)}>
        <p>Child body</p>
      </WindowWidget>}
    </WindowWidget>}
  </div>
}

createRoot(document.getElementById('root')!).render(<StrictMode><Fixture /></StrictMode>)
