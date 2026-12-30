import { rootDiagnostics } from '../browserDiagnostics.ts'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import ReviewPage from './ReviewPage.tsx'
import '../style/ImplementationReview.css'

createRoot(document.getElementById('review-root')!, rootDiagnostics).render(
  <StrictMode><ReviewPage /></StrictMode>,
)
