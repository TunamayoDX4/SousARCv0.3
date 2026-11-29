import { useEffect, useRef } from 'react'
import type { KeyboardEvent } from 'react'
import '../style/PageMain.css'
import DocumentViewer from './documents/DocumentViewer.tsx'
import EditorWorkspace from './editor/EditorWorkspace.tsx'
import type { DocumentTarget } from './documents/types.ts'

export type MainTabId = 'viewer' | 'editor'

const tabs = [
  { id: 'viewer', domId: 'tab0', label: 'Tab0', mode: 'ビューア' },
  { id: 'editor', domId: 'tab1', label: 'Tab1', mode: '編集' },
] as const

interface PageMainProps {
  activeTab: MainTabId
  onSelectTab: (tab: MainTabId) => void
  targetsByTab: Record<MainTabId, DocumentTarget | null>
  targets: DocumentTarget[]
  bodyRevision: number
  isLoadingWorkshop: boolean
}

function PageMain({ activeTab, onSelectTab, targetsByTab, targets, bodyRevision, isLoadingWorkshop }: PageMainProps) {
  const tabRefs = useRef<Record<MainTabId, HTMLButtonElement | null>>({ viewer: null, editor: null })
  const viewerPane = useRef<HTMLElement>(null)
  const viewer = targetsByTab.viewer

  useEffect(() => {
    if (viewerPane.current) viewerPane.current.scrollTop = 0
  }, [viewer?.key])

  function navigateTab(event: KeyboardEvent<HTMLButtonElement>, tab: MainTabId) {
    let next: MainTabId
    if (event.key === 'Home') next = 'viewer'
    else if (event.key === 'End') next = 'editor'
    else if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') next = tab === 'viewer' ? 'editor' : 'viewer'
    else return
    event.preventDefault()
    onSelectTab(next)
    tabRefs.current[next]?.focus()
  }

  return (
    <main>
      <section className="tab-view-block">
        <div className="main-tab-bar">
          <div className="tab-selector main-tab-selector" role="tablist" aria-label="文書の表示モード">
            {tabs.map((tab) => (
              <button key={tab.id} type="button" id={tab.domId} role="tab"
                className="tab-item main-tab" aria-label={`${tab.label} ${tab.mode}`}
                data-tooltip={targetsByTab[tab.id]?.title ?? '文書なし'}
                aria-selected={activeTab === tab.id} aria-controls={`panel-${tab.id}`}
                tabIndex={activeTab === tab.id ? 0 : -1}
                ref={(element) => { tabRefs.current[tab.id] = element }}
                onClick={() => onSelectTab(tab.id)} onKeyDown={(event) => navigateTab(event, tab.id)}>
                <span className="main-tab-label">{tab.label} <span className="main-tab-mode">{tab.mode}</span></span>
              </button>
            ))}
          </div>
          <span className="tooltip-trigger" data-tooltip="このモックは2タブ固定です">
            <button type="button" id="new-tab" className="tab-item main-tab-add" aria-label="新しいタブ" disabled>+</button>
          </span>
        </div>
        <section className="main-panels" id="document-body" aria-label="文書作業領域">
          <section id="panel-viewer" className="tab-content viewer-panel" role="tabpanel"
            aria-labelledby="tab0" hidden={activeTab !== 'viewer'} ref={viewerPane}>
            {viewer?.bodyPath ? (
              <DocumentViewer key={`${viewer.key}:${viewer.bodyPath}`} path={viewer.bodyPath}
                title={viewer.title} revision={bodyRevision} />
            ) : (
              <p className="document-placeholder" role="status">
                {viewer ? '本文はまだ登録されていません。'
                  : isLoadingWorkshop ? '読み込み中…' : '表示する文書がありません。'}
              </p>
            )}
          </section>
          <section id="panel-editor" className="tab-content editor-panel" role="tabpanel"
            aria-labelledby="tab1" hidden={activeTab !== 'editor'}>
            <EditorWorkspace active={activeTab === 'editor'} target={targetsByTab.editor} targets={targets}
              revision={bodyRevision} isLoadingWorkshop={isLoadingWorkshop} />
          </section>
        </section>
      </section>
    </main>
  )
}

export default PageMain
