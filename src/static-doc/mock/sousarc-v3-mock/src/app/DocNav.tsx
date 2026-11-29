import '../style/DocNav.css'
import DocTree from './doc-nav/DocTree.tsx'
import type { WorkshopDocuments } from './documents/types.ts'

interface DocNavProps {
  hidden: boolean
  documents: WorkshopDocuments | null
  isLoading: boolean
  error: string | null
  selectedKey: string | null
  onReload: () => void
  onOpenDocument: (key: string) => void
}

function DocNav({ hidden, documents, isLoading, error, selectedKey, onReload, onOpenDocument }: DocNavProps) {
  let statusMessage = ''
  if (isLoading) {
    statusMessage = '読み込み中…'
  } else if (error) {
    statusMessage = `文書を読み込めませんでした。${error}`
  } else if (documents?.books.length === 0) {
    statusMessage = '文書はありません。'
  }

  return (
    <nav id="doc-nav" hidden={hidden}>
      <div id="doc-nav-tabs" className="tab-selector">
        <div className="tab-item">
          <input type="radio" id="work-shop" name="doc-nav-tab" defaultChecked/>
          <label htmlFor="work-shop">WorkShop</label>
        </div>
        <div className="tab-item">
          <input type="radio" id="tags" name="doc-nav-tab" />
          <label htmlFor="tags">Tags</label>
        </div>
      </div>
      <div id="doc-nav-body">
        <section id="work-shop-content">
          <div className="collapse-item">
            <input type="checkbox" className="collapse-button" id="doc-nav-collapse-button" />
            <label htmlFor="doc-nav-collapse-button">
              表示条件
            </label>
            <section className="collapse-content" id="doc-nav-disp-cond">
              <input type="text" id="doc-nav-disp-cond-input" aria-label="文書の表示条件" />
              <div id="doc-nav-disp-cond-mode">
                <input type="radio" id="doc-nav-disp-cond-mode-exact" name="doc-nav-disp-cond-mode" />
                <label htmlFor="doc-nav-disp-cond-mode-exact">完全</label>
                <input type="radio" id="doc-nav-disp-cond-mode-contains" name="doc-nav-disp-cond-mode" defaultChecked />
                <label htmlFor="doc-nav-disp-cond-mode-contains">部分</label>
                <input type="radio" id="doc-nav-disp-cond-mode-regex" name="doc-nav-disp-cond-mode" />
                <label htmlFor="doc-nav-disp-cond-mode-regex">正規表現</label>
              </div>
              <div id="doc-nav-disp-target">
                <input type="checkbox" id="doc-nav-disp-target-id" defaultChecked />
                <label htmlFor="doc-nav-disp-target-id">ID</label>
                <input type="checkbox" id="doc-nav-disp-target-title" defaultChecked />
                <label htmlFor="doc-nav-disp-target-title">タイトル</label>
              </div>
            </section>
          </div>
          <div id="doc-nav-actions">
            <button type="button" id="doc-nav-reload" className="ui-button" onClick={onReload}
              disabled={isLoading} aria-label="文書を再読み込み"
              aria-controls="doc-nav-workshop-books document-body" data-tooltip="文書を再読み込み">
              <svg width="1.4rem" height="1.4rem" viewBox="0 0 24 24" fill="none"
                stroke="currentColor" strokeWidth="2" strokeLinecap="round"
                strokeLinejoin="round" aria-hidden="true">
                <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8M21 3v5h-5" />
                <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16M8 16H3v5" />
              </svg>
            </button>
          </div>
          <p className={`doc-nav-message${error ? ' error' : ''}`}
            role={error ? 'alert' : 'status'}>{statusMessage}</p>
          <section id="doc-nav-workshop-books" aria-busy={isLoading}>
            {documents && documents.books.length > 0 && (
              <DocTree books={documents.books} workshopTitle={documents.workshop.workshop_title}
                selectedKey={selectedKey} onOpenDocument={onOpenDocument} />
            )}
          </section>
        </section>
      </div>
    </nav>
  )
}

export default DocNav
