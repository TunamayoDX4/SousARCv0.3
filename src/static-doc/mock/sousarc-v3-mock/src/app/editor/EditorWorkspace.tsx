import { useState } from 'react'
import type { DocumentTarget } from '../documents/types.ts'
import DocumentEditor from './DocumentEditor.tsx'

interface EditorWorkspaceProps {
  active: boolean
  target: DocumentTarget | null
  targets: DocumentTarget[]
  revision: number
  isLoadingWorkshop: boolean
}

function EditorWorkspace({ active, target, targets, revision, isLoadingWorkshop }: EditorWorkspaceProps) {
  const [visited, setVisited] = useState<DocumentTarget[]>([])
  const current = active && target?.bodyPath ? target : null

  // Register a first visit before committing children, then retain the keyed
  // editor. This small mock keeps drafts without snapshots on every input.
  let sessions = visited
  if (current && !visited.some((session) => session.key === current.key)) {
    sessions = [...visited, current]
    setVisited(sessions)
  }

  return (
    <div className="editor-workspace">
      {sessions.map((session) => {
        const latest = targets.find((candidate) => candidate.key === session.key) ?? session
        return (
          <div className="editor-session" key={session.key}
            hidden={!active || target?.key !== session.key || !target.bodyPath}>
            <DocumentEditor target={latest} path={latest.bodyPath ?? session.bodyPath!} revision={revision} />
          </div>
        )
      })}
      {!target?.bodyPath && (
        <p className="document-placeholder" role="status">
          {target ? '本文はまだ登録されていません。'
            : isLoadingWorkshop ? '読み込み中…' : '表示する文書がありません。'}
        </p>
      )}
    </div>
  )
}

export default EditorWorkspace
