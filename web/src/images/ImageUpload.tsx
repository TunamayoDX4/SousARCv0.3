import { useEffect, useId, useLayoutEffect, useRef, useState, type DragEvent } from 'react'
import { measureSummary } from '../editor/measureDescriptions.ts'
import { ImageMetadataFields, ImagePreview } from './ImageLibraryFields.tsx'
import { ImageLibraryError, imageErrorMessage, uploadImage, type ImageMetadata } from './imageLibraryApi.ts'
import { formatImageBytes, imageFileAccept, imageFileProblem, imageMetadataProblem, initialImageMetadata } from './imageLibraryModel.ts'
import { imageUrl, type AccountImage } from './types.ts'

type UploadState = { phase: 'ready' }
  | { phase: 'uploading'; progress?: number }
  | { phase: 'failed'; message: string; retryOnly: boolean }

type PendingUpload = { requestId: string; file: File; metadata: ImageMetadata; state: UploadState }
type UploadEntry = PendingUpload | { requestId: string; image: AccountImage }

type Props = {
  hidden: boolean
  maxBytes?: number
  listedImages: AccountImage[]
  onBusy: (busy: boolean) => void
  onFinish: (latest?: AccountImage) => void
  onSelect?: (image: AccountImage) => void
  onBack: () => void
}

function LocalPreview({ file }: { file: File }) {
  const [url, setUrl] = useState<string>()
  useEffect(() => {
    const objectUrl = URL.createObjectURL(file)
    setUrl(objectUrl)
    return () => URL.revokeObjectURL(objectUrl)
  }, [file])
  return url && <ImagePreview src={url} />
}

function uploadFileIssue(entry: PendingUpload, maxBytes: number | undefined) {
  return entry.state.phase === 'failed' && entry.state.retryOnly ? '' : imageFileProblem(entry.file, maxBytes)
}

function UploadForm({ entry, issue, busy, onChange, onSend, onRemove }: {
  entry: PendingUpload
  issue: string
  busy: boolean
  onChange: (metadata: ImageMetadata) => void
  onSend: () => void
  onRemove: () => void
}) {
  const { file, metadata, state } = entry
  const retryOnly = state.phase === 'failed' && state.retryOnly
  return <>
    <div className="image-library__upload-preview">{!issue && <LocalPreview file={file} />}</div>
    <form aria-label={file.name} onSubmit={event => {
      event.preventDefault()
      if (!issue) onSend()
    }}>
      <strong>{file.name}</strong> <small>{formatImageBytes(file.size)}</small>
      {issue ? <p role="alert">{issue}</p> : <fieldset disabled={busy || retryOnly}>
        <ImageMetadataFields value={metadata} onChange={onChange} />
      </fieldset>}
      {state.phase === 'uploading' && <div className="image-library__progress">
        <progress aria-label={file.name + ' のアップロード進捗'} max={100} value={state.progress} />
        <span role="status">{state.progress === 100 ? '登録結果を待っています。'
          : state.progress === undefined ? '処理中…' : state.progress + '%'}</span>
      </div>}
      {!issue && state.phase === 'failed' && <p role="alert">{state.message}</p>}
      <div className="image-library__actions">
        {!issue && <button type="submit" disabled={busy}>{state.phase === 'failed' ? '再試行' : 'アップロード'}</button>}
        <button type="button" disabled={busy} onClick={onRemove}>取り除く</button>
      </div>
    </form>
  </>
}

export function ImageUpload({ hidden, maxBytes, listedImages, onBusy, onFinish, onSelect, onBack }: Props) {
  const headingId = useId()
  const heading = useRef<HTMLHeadingElement>(null)
  const [entries, setEntries] = useState<UploadEntry[]>([])
  const [busy, setBusy] = useState(false)
  const [dragging, setDragging] = useState(false)
  const dragDepth = useRef(0)
  const request = useRef<AbortController>(null)
  useEffect(() => () => request.current?.abort(), [])
  useLayoutEffect(() => {
    if (!hidden) heading.current?.focus({ preventScroll: true })
  }, [hidden])

  function enqueue(files: FileList) {
    if (request.current || !files.length) return
    const incoming = Array.from(files, file => ({ file, requestId: crypto.randomUUID() }))
    setEntries(current => {
      const ids = new Set(listedImages.map(image => image.id))
      for (const entry of current) ids.add('file' in entry ? entry.metadata.id : entry.image.id)
      return [...current, ...incoming.map(({ file, requestId }): PendingUpload => {
        const metadata = initialImageMetadata(file.name, ids)
        ids.add(metadata.id)
        return { requestId, file, metadata, state: { phase: 'ready' } }
      })]
    })
  }

  function change(requestId: string, update: (entry: PendingUpload) => UploadEntry) {
    setEntries(current => current.map(entry =>
      'file' in entry && entry.requestId === requestId ? update(entry) : entry))
  }

  function remove(requestId: string) {
    setEntries(current => current.filter(entry => entry.requestId !== requestId))
  }

  function dragOver(event: DragEvent) {
    if (!event.dataTransfer.types.includes('Files')) return
    event.preventDefault()
    event.dataTransfer.dropEffect = busy ? 'none' : 'copy'
  }

  function drop(event: DragEvent) {
    if (!event.dataTransfer.types.includes('Files')) return
    event.preventDefault()
    dragDepth.current = 0
    setDragging(false)
    enqueue(event.dataTransfer.files)
  }

  function cancel() {
    if (!request.current) return
    request.current.abort()
    request.current = null
    setEntries(current => current.map(entry => {
      if (!('file' in entry) || entry.state.phase !== 'uploading') return entry
      return { ...entry, state: { phase: 'failed', retryOnly: true,
        message: '送信を中止しました。登録済みか確認するには同じ内容で再試行してください。' } }
    }))
    setBusy(false)
    onBusy(false)
    onFinish()
  }

  async function send(items: PendingUpload[]) {
    if (request.current || !items.length) return
    const controller = new AbortController()
    request.current = controller
    const { signal } = controller
    setBusy(true)
    onBusy(true)
    let submitted = false
    let latest: AccountImage | undefined
    try {
      for (const entry of items) {
        if (signal.aborted) return
        const { requestId, file, metadata, state } = entry
        const setState = (state: UploadState) => change(requestId, current => ({ ...current, state }))
        const retryOnly = state.phase === 'failed' && state.retryOnly
        const localError = retryOnly ? '' : imageFileProblem(file, maxBytes) || await imageMetadataProblem(metadata, measureSummary)
        if (signal.aborted) return
        if (localError) {
          setState({ phase: 'failed', message: localError, retryOnly: false })
          continue
        }
        setState({ phase: 'uploading' })
        submitted = true
        try {
          const image = await uploadImage(requestId, file, metadata, signal, progress => {
            if (!signal.aborted) setState({ phase: 'uploading', progress })
          })
          if (!signal.aborted) {
            latest = image
            change(requestId, () => ({ requestId, image }))
          }
        } catch (error) {
          if (signal.aborted) return
          // 応答が失われた場合は、同じ内容と request_id で登録結果を確認する。
          const retryOnly = error instanceof ImageLibraryError
            && (error.code === 'connection' || error.code === 'unavailable')
          setState({ phase: 'failed', message: imageErrorMessage(error), retryOnly })
        }
      }
    } finally {
      if (request.current === controller) request.current = null
      if (!signal.aborted) {
        setBusy(false)
        onBusy(false)
        if (submitted) onFinish(latest)
      }
    }
  }

  const pending = entries.filter((entry): entry is PendingUpload => 'file' in entry && !uploadFileIssue(entry, maxBytes))
  return <section hidden={hidden} aria-labelledby={headingId} className="image-library__upload">
    <div className="image-library__actions">
      <h3 id={headingId} ref={heading} tabIndex={-1}>画像アップロード</h3>
      <button type="button" disabled={busy} onClick={() => {
        setEntries(current => current.filter(entry => 'file' in entry))
        onBack()
      }}>画像一覧に戻る</button>
    </div>
    <div className="image-library__drop" data-dragging={dragging}
      onDragEnter={event => {
        if (event.dataTransfer.types.includes('Files') && !busy) {
          event.preventDefault()
          dragDepth.current++
          setDragging(true)
        }
      }}
      onDragOver={dragOver}
      onDragLeave={() => {
        dragDepth.current = Math.max(0, dragDepth.current - 1)
        if (!dragDepth.current) setDragging(false)
      }}
      onDrop={drop}>
      <label className="image-library__choose">画像ファイルを選択
        <input type="file" accept={imageFileAccept} multiple disabled={busy} onChange={event => {
          if (event.currentTarget.files) enqueue(event.currentTarget.files)
          event.currentTarget.value = ''
        }} />
      </label>
      <p>ここに画像をドロップすることもできます。PNG、JPEG、GIF、WebP に対応しています。</p>
    </div>
    {busy && <button type="button" onClick={cancel}>アップロードを中止</button>}
    {pending.length > 1 && <button type="button" disabled={busy} onClick={() => void send(pending)}>
      まとめてアップロード（{pending.length}件）
    </button>}
    {entries.length > 0 && <ol className="image-library__uploads">
      {entries.map(entry => <li key={entry.requestId}>
        {'image' in entry ? <>
          <div className="image-library__upload-preview"><ImagePreview src={imageUrl(entry.image.key)} lazy /></div>
          <div>
            <strong>{entry.image.display_name}</strong>
            <p role="status">アップロードしました。</p>
            <div className="image-library__actions">
              {onSelect && <button type="button" className="image-library__primary" disabled={busy} onClick={() => onSelect(entry.image)}>選択</button>}
              <button type="button" disabled={busy} onClick={() => remove(entry.requestId)}>完了表示を閉じる</button>
            </div>
          </div>
        </> : <UploadForm entry={entry} issue={uploadFileIssue(entry, maxBytes)} busy={busy}
          onSend={() => void send([entry])} onRemove={() => remove(entry.requestId)}
          onChange={metadata => change(entry.requestId, current => ({ ...current, metadata, state: { phase: 'ready' } }))} />}
      </li>)}
    </ol>}
  </section>
}
