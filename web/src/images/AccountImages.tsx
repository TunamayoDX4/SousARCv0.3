import { useEffect, useState, type RefObject } from 'react'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import type { ImageLibrary } from './ImageLibrary.tsx'

// Keep the upload and catalog code out of the sign-in and reading bundle.
export function AccountImages({ onClose, returnFocusRef }: {
  onClose: () => void
  returnFocusRef: RefObject<HTMLElement | null>
}) {
  const [Library, setLibrary] = useState<typeof ImageLibrary>()
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    let current = true
    void import('./ImageLibrary.tsx').then(
      module => { if (current) setLibrary(() => module.ImageLibrary) },
      () => { if (current) setFailed(true) },
    )
    return () => { current = false }
  }, [])
  if (Library) return <Library onClose={onClose} returnFocusRef={returnFocusRef} />
  return <WindowWidget title="画像管理" mode="modal" onClose={onClose} returnFocusRef={returnFocusRef}>
    {failed ? <p role="alert">画像管理を読み込めませんでした。閉じてからもう一度開いてください。</p>
      : <p role="status">画像管理を読み込み中…</p>}
  </WindowWidget>
}
