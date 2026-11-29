import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import SplitLayout from '../../../src/app/ui/SplitLayout.tsx'
import '../../../src/style/index.css'

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <SplitLayout direction="rows" panes={[
      { id: 'upper', label: '上ペイン', initialSize: { type: 'flex', weight: 2 },
        content: <SplitLayout direction="columns" panes={[
        { id: 'left', label: '左ペイン', content: '左' },
        { id: 'middle', label: '中央ペイン', content: '中央' },
        { id: 'right', label: '右ペイン', content: '右' },
      ]} /> },
      { id: 'lower', label: '下ペイン', content: <textarea aria-label="保持する入力" /> },
    ]} />
  </StrictMode>,
)
