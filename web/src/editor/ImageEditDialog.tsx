import { useId, useRef, useState } from 'react'
import type { Command } from 'prosemirror-state'
import { ImageLibrary } from '../images/ImageLibrary.tsx'
import type { ImageSettings } from '../images/types.ts'
import { useMeasurement } from '../reader/Overview.tsx'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { canInsertImage, changeImagePlacement, changeSelectedImage, imagePlacement, insertImage, replaceSelectedImage, selectedImage, type ImagePlacement, type ImageRequest } from './imageActions.ts'
import { readImageSettings } from './imageBlock.ts'
import { defaultImageSettings, imageAltLimit, imageDescriptionLimit, imageTextIssue, validImageThumbnail } from './imageSettings.ts'
import { measureSummary } from './measureDescriptions.ts'
import './formatDialog.css'
import './imageBlock.css'
import './imagePlacement.css'

function ImageSettingsForm({ initial, inserting, initialPlacement, blockAllowed, apply, close }: {
  initial: ImageSettings; inserting: boolean; initialPlacement: ImagePlacement; blockAllowed: boolean
  apply: (settings: ImageSettings, placement: ImagePlacement) => void; close: () => void
}) {
  const [placement, setPlacement] = useState(initialPlacement)
  const { thumbnail: initialThumbnail, ...rest } = initial
  const [settings, setSettings] = useState(rest)
  const [thumbnailEnabled, setThumbnailEnabled] = useState(!!initialThumbnail)
  const [width, setWidth] = useState(initialThumbnail?.width ?? '')
  const [height, setHeight] = useState(initialThumbnail?.height ?? '')
  const composing = useRef(false)
  const id = useId()
  const alt = useMeasurement(settings.alt, measureSummary, 0)
  const description = useMeasurement(settings.element_description, measureSummary, 0)
  const thumbnail = thumbnailEnabled ? { ...(width && { width }), ...(height && { height }) } : undefined
  const error = alt.phase === 'error' || description.phase === 'error'
  const issue = error ? 'テキストの長さを計測できませんでした。'
    : imageTextIssue(settings, alt.phase === 'ready' ? alt.value : 0, description.phase === 'ready' ? description.value : 0)
      || (!validImageThumbnail(thumbnail) ? '幅か高さを、0 より大きい数値と px または em で指定してください。' : '')
  const ready = alt.phase === 'ready' && description.phase === 'ready' && !issue

  return <WindowWidget mode="modal" title="画像の設定" onClose={close} className="editor-format-window">
    <form className="editor-format-form editor-image-form" aria-describedby={issue ? id : undefined}
      onCompositionStart={() => { composing.current = true }} onCompositionEnd={() => { composing.current = false }}
      onKeyDown={event => {
        if ((event.key === 'Enter' || event.key === 'Escape') &&
            (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)) event.preventDefault()
      }}
      onSubmit={event => {
        event.preventDefault()
        if (ready && !composing.current) apply({ ...settings, ...(thumbnail && { thumbnail }) }, placement)
      }}>
      <fieldset className="editor-image-placement" aria-describedby={!blockAllowed ? `${id}-placement` : undefined}>
        <legend>配置</legend>
        <label><input type="radio" name={`${id}-placement`} checked={placement === 'inline'}
          onChange={() => setPlacement('inline')} />インライン画像</label>
        <label><input type="radio" name={`${id}-placement`} checked={placement === 'block'} disabled={!blockAllowed}
          onChange={() => setPlacement('block')} />ブロック画像</label>
        {!blockAllowed && <p id={`${id}-placement`}>セル内にはインライン画像のみ配置できます。</p>}
      </fieldset>
      <label><span id={`${id}-alt`}>Alt</span>
        <input autoFocus aria-labelledby={`${id}-alt`} aria-describedby={`${id}-alt-count`}
          value={settings.alt} onChange={event => setSettings({ ...settings, alt: event.target.value })} />
        <small id={`${id}-alt-count`}>{alt.phase === 'ready' ? alt.value : '—'} / {imageAltLimit}（半角換算）</small>
      </label>
      <label><span id={`${id}-description`}>画像要素の説明</span>
        <textarea rows={3} aria-labelledby={`${id}-description`} aria-describedby={`${id}-description-count`}
          value={settings.element_description}
          onChange={event => setSettings({ ...settings, element_description: event.target.value })} />
        <small id={`${id}-description-count`}>{description.phase === 'ready' ? description.value : '—'} / {imageDescriptionLimit}（半角換算）</small>
      </label>
      <label className="editor-frame-check"><input type="checkbox" checked={settings.viewer_enabled}
        onChange={event => setSettings({ ...settings, viewer_enabled: event.target.checked })} />ビューワを利用</label>
      <label className="editor-frame-check"><input type="checkbox" checked={thumbnailEnabled}
        onChange={event => setThumbnailEnabled(event.target.checked)} />サムネイルを利用</label>
      {thumbnailEnabled && <div className="editor-image-dimensions">
        <label>幅<input value={width} placeholder="320px" onChange={event => setWidth(event.target.value)} /></label>
        <label>高さ<input value={height} placeholder="20em" onChange={event => setHeight(event.target.value)} /></label>
      </div>}
      {issue && <p id={id} role="status">{issue}</p>}
      {error && <button type="button" onClick={() => { alt.retry(); description.retry() }}>長さを再計測</button>}
      <div className="editor-format-actions">
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={!ready}>{inserting ? '挿入' : '適用'}</button>
      </div>
    </form>
  </WindowWidget>
}

export function ImageEditDialog({ request, apply, close }: {
  request: ImageRequest; apply: (command: Command) => void; close: () => void
}) {
  const [newImage, setNewImage] = useState<ImageSettings | null>(null)
  const { action, state } = request
  if (action === 'insert' && newImage) {
    return <ImageSettingsForm initial={newImage} inserting initialPlacement="inline"
      blockAllowed={canInsertImage(state, 'block')} apply={(settings, placement) => apply(insertImage(settings, placement))} close={close} />
  }
  if (action === 'settings') {
    const selection = selectedImage(state)
    return selection && <ImageSettingsForm initial={readImageSettings(selection.node.attrs)} inserting={false}
      initialPlacement={imagePlacement(selection.node)} blockAllowed={changeImagePlacement('block')(state)}
      apply={(settings, placement) => apply(changeSelectedImage(settings, placement))} close={close} />
  }
  return <ImageLibrary onClose={close} onSelect={image => {
    if (action === 'replace') apply(replaceSelectedImage(image.key))
    else setNewImage(defaultImageSettings(image))
  }} />
}
