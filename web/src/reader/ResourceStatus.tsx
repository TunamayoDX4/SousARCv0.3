export function ResourceStatus({ phase, name, retry }: {
  phase: 'idle' | 'loading' | 'ready' | 'error' | 'missing'
  name: string
  retry: () => void
}) {
  if (phase === 'loading') return <p className="reader-status" role="status">{name}を読み込み中…</p>
  if (phase === 'error' || phase === 'missing') {
    return (
      <div className="reader-status">
        <p role="alert">{name}を読み込めませんでした。</p>
        <button type="button" onClick={retry}>再試行</button>
      </div>
    )
  }
  return null
}
