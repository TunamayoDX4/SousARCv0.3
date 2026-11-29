import '../style/App.css'
import '../style/Controls.css'
import { useState } from 'react'

import PageMain from './PageMain'
import type { MainTabId } from './PageMain'
import PageHeader from './PageHeader'
import PageFooter from './PageFooter'
import DocNav from './DocNav'
import SideChat from './SideChat'
import { useWorkshopSource } from './documents/useWorkshopSource.ts'
import TooltipLayer from './ui/TooltipLayer.tsx'
import SplitLayout from './ui/SplitLayout.tsx'

function App() {
  const { documents, index, isLoading, error, bodyRevision, reload } = useWorkshopSource()
  const [activeTab, setActiveTab] = useState<MainTabId>('viewer')
  const [isNavOpen, setIsNavOpen] = useState(true)
  const [isChatOpen, setIsChatOpen] = useState(true)
  const [selection, setSelection] = useState<{
    index: typeof index
    keys: Record<MainTabId, string | null>
  }>({ index, keys: { viewer: null, editor: null } })
  let selectedKeys = selection.keys
  // Reconcile before children render, and remember the fallback if a page is removed.
  if (selection.index !== index) {
    const fallback = index.targets[0]?.key ?? null
    selectedKeys = {
      viewer: selectedKeys.viewer !== null && index.byKey.has(selectedKeys.viewer) ? selectedKeys.viewer : fallback,
      editor: selectedKeys.editor !== null && index.byKey.has(selectedKeys.editor) ? selectedKeys.editor : fallback,
    }
    setSelection({ index, keys: selectedKeys })
  }

  const fallback = index.targets[0] ?? null
  const targetsByTab = {
    viewer: index.byKey.get(selectedKeys.viewer ?? '') ?? fallback,
    editor: index.byKey.get(selectedKeys.editor ?? '') ?? fallback,
  }

  function openDocument(key: string) {
    setSelection((previous) => ({ ...previous, keys: { ...previous.keys, [activeTab]: key } }))
  }

  return (
    <>
      <title>SousARC v0.3</title>
      <PageHeader />
      <SplitLayout className="app-workspace" direction="columns" panes={[
        { id: 'navigation', label: 'ナビゲーション', hidden: !isNavOpen,
          initialSize: { type: 'fixed', basis: '16rem' }, minSizeRem: 8,
          content: <DocNav hidden={!isNavOpen} documents={documents} isLoading={isLoading} error={error}
            onReload={reload} selectedKey={targetsByTab[activeTab]?.key ?? null} onOpenDocument={openDocument} /> },
        { id: 'main', label: '本文', minSizeRem: 12,
          content: <PageMain activeTab={activeTab} onSelectTab={setActiveTab} targetsByTab={targetsByTab}
            targets={index.targets} bodyRevision={bodyRevision} isLoadingWorkshop={isLoading} /> },
        { id: 'chat', label: 'チャット', hidden: !isChatOpen,
          initialSize: { type: 'fixed', basis: '16rem' }, minSizeRem: 8,
          content: <SideChat hidden={!isChatOpen} /> },
      ]} />
      <PageFooter isNavOpen={isNavOpen} isChatOpen={isChatOpen}
        onToggleNav={() => setIsNavOpen((open) => !open)}
        onToggleChat={() => setIsChatOpen((open) => !open)} />
      <TooltipLayer />
    </>
  )
}

export default App
