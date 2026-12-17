import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { measureSummary } from '../editor/measureDescriptions.ts'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { ImageMetadataFields, ImagePreview } from './ImageLibraryFields.tsx'
import { ImageUpload } from './ImageUpload.tsx'
import { deleteImage, ImageLibraryError, imageErrorMessage, listImages, saveImageMetadata, type ImageMetadata } from './imageLibraryApi.ts'
import { appendImagePage, formatImageBytes, imageMetadataInput, imageMetadataProblem, replaceListedImage } from './imageLibraryModel.ts'
import { imageUrl, type AccountImage, type ImageList } from './types.ts'
import './image-library.css'

type Props = {
  onClose: () => void
  returnFocusRef?: RefObject<HTMLElement | null>
  onSelect?: (image: AccountImage) => void
}

type Usage = Pick<ImageList, 'used_bytes' | 'reserved_bytes' | 'quota_bytes' | 'max_upload_bytes'>
type ImageAction =
  | { kind: 'edit'; image: AccountImage; metadata: ImageMetadata }
  | { kind: 'delete'; image: AccountImage }

function ImageUsage({ usage }: { usage: Usage }) {
  const { used_bytes, reserved_bytes, quota_bytes, max_upload_bytes } = usage
  return <section className="image-library__usage" aria-label="画像の使用量">
    <span>使用量 {formatImageBytes(used_bytes)} / {formatImageBytes(quota_bytes)}</span>
    {quota_bytes > 0 && <progress aria-label="保存容量の使用量（予約分を含む）"
      value={Math.min(used_bytes + reserved_bytes, quota_bytes)} max={quota_bytes} />}
    {reserved_bytes > 0 && <span>予約中 {formatImageBytes(reserved_bytes)}</span>}
    <span>1ファイルの上限 {formatImageBytes(max_upload_bytes)}</span>
  </section>
}

function ImageDetails({ image }: { image: AccountImage }) {
  return <>
    <div className="image-library__detail-preview"><ImagePreview src={imageUrl(image.key)} /></div>
    <h3>{image.display_name}</h3>
    <dl className="image-library__metadata">
      <dt>画像 ID</dt><dd>{image.id}</dd>
      <dt>サイズ</dt><dd>{image.width} × {image.height} px、{formatImageBytes(image.size_bytes)}</dd>
      {image.description && <><dt>説明</dt><dd className="image-library__description">{image.description}</dd></>}
    </dl>
  </>
}

export function ImageLibrary({ onClose, onSelect, returnFocusRef }: Props) {
  const searchId = useId()
  const [searchInput, setSearchInput] = useState('')
  const [query, setQuery] = useState('')
  const [list, setList] = useState<ImageList | null>(null)
  const [usage, setUsage] = useState<Usage>()
  const [loading, setLoading] = useState(true)
  const [listError, setListError] = useState('')
  const [selectedKey, setSelectedKey] = useState<string>()
  const [action, setAction] = useState<ImageAction>()
  const [actionError, setActionError] = useState<{ message: string; refresh?: boolean }>()
  const [notice, setNotice] = useState('')
  const [saving, setSaving] = useState(false)
  const [uploadOpen, setUploadOpen] = useState(false)
  const [uploadStarted, setUploadStarted] = useState(false)
  const [uploading, setUploading] = useState(false)
  const read = useRef<AbortController>(null)
  const write = useRef<AbortController>(null)
  const uploadButton = useRef<HTMLButtonElement>(null)
  const selected = list?.images.find(image => image.key === selectedKey) ?? list?.images[0]

  const load = useCallback(async (q: string, cursor?: string) => {
    read.current?.abort()
    const controller = new AbortController()
    read.current = controller
    setLoading(true)
    setListError('')
    try {
      const page = await listImages(q, cursor, controller.signal)
      if (controller.signal.aborted) return
      const { used_bytes, reserved_bytes, quota_bytes, max_upload_bytes } = page
      setUsage({ used_bytes, reserved_bytes, quota_bytes, max_upload_bytes })
      setList(previous => cursor && previous ? appendImagePage(previous, page) : page)
    } catch (error) {
      if (!controller.signal.aborted) setListError(imageErrorMessage(error))
    } finally {
      if (!controller.signal.aborted) {
        read.current = null
        setLoading(false)
      }
    }
  }, [])

  useEffect(() => {
    void load('')
    return () => {
      read.current?.abort()
      write.current?.abort()
    }
  }, [load])
  useLayoutEffect(() => {
    if (uploadStarted && !uploadOpen) uploadButton.current?.focus({ preventScroll: true })
  }, [uploadStarted, uploadOpen])

  function changeAction(next?: ImageAction) {
    setAction(next)
    setActionError(undefined)
    setNotice('')
  }

  function search(q: string) {
    setQuery(q)
    setSelectedKey(undefined)
    setList(null)
    changeAction()
    void load(q)
  }

  async function commit(next: ImageAction) {
    if (write.current) return
    const controller = new AbortController()
    write.current = controller
    const { signal } = controller
    setSaving(true)
    setActionError(undefined)
    try {
      if (next.kind === 'edit') {
        const message = await imageMetadataProblem(next.metadata, measureSummary)
        if (signal.aborted) return
        if (message) {
          setActionError({ message })
          return
        }
        const saved = await saveImageMetadata(next.image, next.metadata, signal)
        if (signal.aborted) return
        setList(current => replaceListedImage(current, saved))
        setSelectedKey(saved.key)
        setNotice('画像情報を保存しました。')
      } else {
        await deleteImage(next.image, signal)
        if (signal.aborted) return
        setList(current => current && { ...current, images: current.images.filter(image => image.key !== next.image.key) })
        setSelectedKey(undefined)
        setNotice('画像を削除しました。')
      }
      setAction(undefined)
      void load(query)
    } catch (error) {
      if (!signal.aborted) {
        setActionError({
          message: imageErrorMessage(error),
          refresh: error instanceof ImageLibraryError && (error.code === 'conflict' || error.code === 'not_found'),
        })
      }
    } finally {
      write.current = null
      if (!signal.aborted) setSaving(false)
    }
  }

  function uploadFinished(latest?: AccountImage) {
    if (latest) {
      setQuery('')
      setSearchInput('')
      setSelectedKey(latest.key)
      changeAction()
    }
    void load(latest ? '' : query)
  }

  return <WindowWidget mode="modal" title={onSelect ? '画像の選択' : '画像管理'} onClose={onClose}
    returnFocusRef={returnFocusRef} closeDisabled={saving || uploading} className="image-library">
    {usage && <ImageUsage usage={usage} />}
    <div hidden={uploadOpen}>
      <div className="image-library__controls">
        <form role="search" aria-label="登録済み画像の検索" onSubmit={event => {
          event.preventDefault()
          search(searchInput.trim())
        }}>
          <label htmlFor={searchId}>画像を検索</label>
          <div className="image-library__actions">
            <input id={searchId} type="search" placeholder="画像 ID・画像名" value={searchInput} disabled={saving}
              onChange={event => setSearchInput(event.target.value)} />
            <button type="submit" disabled={saving}>検索</button>
            {(searchInput || query) && <button type="button" disabled={saving} onClick={() => {
              setSearchInput('')
              search('')
            }}>クリア</button>}
          </div>
        </form>
        <button type="button" ref={uploadButton} disabled={saving} onClick={() => {
          changeAction()
          setUploadStarted(true)
          setUploadOpen(true)
        }}>画像をアップロード</button>
      </div>
      {loading && <p role="status">画像を読み込んでいます…</p>}
      {listError && <div className="image-library__actions">
        <p role="alert">{listError}</p>
        <button type="button" disabled={saving} onClick={() => void load(query)}>一覧を再取得</button>
      </div>}
      {notice && <p role="status">{notice}</p>}
      {list?.images.length === 0 && !loading && !listError && <p>
        {query ? '検索条件に一致する画像がありません。' : '登録済みの画像はありません。'}
      </p>}
      {selected && <div className="image-library__catalog">
        <div>
          <ul className="image-library__list" aria-label="登録済み画像">
            {list?.images.map(image => <li key={image.key}>
              <button type="button" aria-pressed={image.key === selected.key} disabled={saving} onClick={() => {
                if (image.key === selected.key) return
                setSelectedKey(image.key)
                changeAction()
              }}>
                <div className="image-library__thumb"><ImagePreview src={imageUrl(image.key)} lazy /></div>
                <span><strong>{image.display_name}</strong><small>{image.id}</small></span>
              </button>
            </li>)}
          </ul>
          {list?.next_cursor && <button type="button" disabled={loading || saving}
            onClick={() => void load(query, list.next_cursor ?? undefined)}>さらに表示</button>}
        </div>
        <section className="image-library__detail" aria-label="画像情報">
          <ImageDetails image={action?.image ?? selected} />
          {!action && <div className="image-library__actions">
            {onSelect && <button type="button" className="image-library__primary" disabled={loading} onClick={() => onSelect(selected)}>選択</button>}
            <button type="button" disabled={loading} onClick={() => changeAction({
              kind: 'edit', image: selected, metadata: imageMetadataInput(selected),
            })}>編集</button>
            <button type="button" disabled={loading} className="image-library__danger"
              onClick={() => changeAction({ kind: 'delete', image: selected })}>削除</button>
          </div>}
          {action?.kind === 'edit' && <form aria-label="画像情報の編集" onSubmit={event => {
            event.preventDefault()
            void commit(action)
          }}>
            <fieldset disabled={saving}>
              <ImageMetadataFields value={action.metadata} onChange={metadata => setAction({ ...action, metadata })} />
              <div className="image-library__actions">
                <button type="submit" disabled={actionError?.refresh}>保存</button>
                <button type="button" onClick={() => changeAction()}>キャンセル</button>
              </div>
            </fieldset>
          </form>}
          {action?.kind === 'delete' && <div>
            <p>「{action.image.display_name}」を削除しますか？ 削除後、参照している文書には代替テキストと画像要素の説明が表示されます。</p>
            <div className="image-library__actions">
              <button type="button" disabled={saving} onClick={() => changeAction()}>キャンセル</button>
              <button type="button" disabled={saving || actionError?.refresh} className="image-library__danger"
                onClick={() => void commit(action)}>削除する</button>
            </div>
          </div>}
          {actionError && <div>
            <p role="alert">{actionError.message}</p>
            {actionError.refresh && <button type="button" onClick={() => search(query)}>
              {action?.kind === 'edit' ? '入力を破棄して一覧を再取得' : '一覧を再取得'}
            </button>}
          </div>}
          {saving && <p role="status">画像の変更を処理しています…</p>}
        </section>
      </div>}
    </div>
    {uploadStarted && <ImageUpload hidden={!uploadOpen} maxBytes={usage?.max_upload_bytes} listedImages={list?.images ?? []}
      onBusy={setUploading} onFinish={uploadFinished} onBack={() => setUploadOpen(false)} onSelect={onSelect} />}
  </WindowWidget>
}
