import { rootDiagnostics } from './browserDiagnostics.ts'
import { createRoot } from 'react-dom/client'
import App from './App'
import { currentContextMenu } from './reader/ContextMenu'
import type { MenuSnapshot } from './reader/contextMenuTypes'
import { menuSnapshot, resolveMenu } from './reader/menuStack'

declare global {
  interface Window {
    sousarcDebug?: {
      contextMenuAt(x: number, y: number): MenuSnapshot | null
      currentContextMenu(): MenuSnapshot | null
    }
  }
}

if (import.meta.env.DEV) {
  window.sousarcDebug = {
    contextMenuAt(x, y) {
      const element = document.elementFromPoint(x, y)
      return element ? menuSnapshot(resolveMenu({ element, x, y, keyboard: false })) : null
    },
    currentContextMenu,
  }
}

createRoot(document.getElementById('root')!, rootDiagnostics).render(<App />)
