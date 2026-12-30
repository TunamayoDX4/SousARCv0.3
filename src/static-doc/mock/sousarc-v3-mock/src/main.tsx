import { rootDiagnostics } from './browserDiagnostics.ts'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './style/index.css'
import App from './app/App.tsx'

createRoot(document.getElementById('root')!, rootDiagnostics).render(
  <StrictMode>
    <App />
  </StrictMode>,
)
