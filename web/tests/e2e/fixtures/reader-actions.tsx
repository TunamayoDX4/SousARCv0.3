import { createRoot } from 'react-dom/client'
import Reader from '../../../src/reader/Reader'
import '../../../src/theme.css'

createRoot(document.getElementById('root')!).render(
  <div className="signed-in"><Reader owner="owner" displayName="Owner" accountControls={null} /></div>,
)
