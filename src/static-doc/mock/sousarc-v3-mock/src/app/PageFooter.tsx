interface PageFooterProps {
  isNavOpen: boolean
  isChatOpen: boolean
  onToggleNav: () => void
  onToggleChat: () => void
}

function PageFooter({ isNavOpen, isChatOpen, onToggleNav, onToggleChat }: PageFooterProps) {
  const navAction = `ナビゲーションを${isNavOpen ? '閉じる' : '開く'}`
  const chatAction = `チャットを${isChatOpen ? '閉じる' : '開く'}`

  return (
    <footer aria-label="ペイン表示">
      <button type="button" className="pane-toggle" onClick={onToggleNav}
        aria-controls="doc-nav" aria-expanded={isNavOpen} aria-label={navAction}
        data-tooltip={navAction} data-tooltip-side="top">
        <span aria-hidden="true">🧭</span>
      </button>
      <button type="button" className="pane-toggle" onClick={onToggleChat}
        aria-controls="side-chat" aria-expanded={isChatOpen} aria-label={chatAction}
        data-tooltip={chatAction} data-tooltip-side="top">
        <span aria-hidden="true">🗨</span>
      </button>
    </footer>
  )
}

export default PageFooter
