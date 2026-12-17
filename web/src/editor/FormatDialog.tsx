import { useRef, useState, type ReactNode } from 'react'
import type { Command } from 'prosemirror-state'
import { boxLabels, type BoxKind } from '../reader/types.ts'
import { ColorPickerWidget } from '../widgets/ColorPickerWidget.tsx'
import { WindowWidget } from '../widgets/WindowWidget.tsx'
import { insertFrame, updateFrame } from './blockFrames.ts'
import { applyRuby, applyColor, colorSelection, rubySelection } from './inlineFormats.ts'
import { validLabel, type FrameOptions } from './formatTypes.ts'
import type { FormatRequest } from './formatActions.ts'
import { toolbarCommands } from './toolbarCommands.ts'
import './formatDialog.css'

interface Props {
  request: FormatRequest
  apply: (command: Command) => void
  close: () => void
}

function FormatForm({ title, children, onSubmit, onRemove, close, invalid }: {
  title: string; children: ReactNode; onSubmit: () => void; onRemove?: () => void; close: () => void; invalid: boolean
}) {
  const composing = useRef(false)
  return <WindowWidget mode="modal" title={title} onClose={close} className="editor-format-window">
    <form className="editor-format-form" onCompositionStart={() => { composing.current = true }}
      onCompositionEnd={() => { composing.current = false }}
      onKeyDown={event => {
        if ((event.key === 'Enter' || event.key === 'Escape') &&
            (composing.current || event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)) {
          event.preventDefault()
        }
      }}
      onSubmit={event => {
        event.preventDefault()
        if (!composing.current && !invalid) onSubmit()
      }}>
      {children}
      <div className="editor-format-actions">
        {onRemove && <button type="button" onClick={onRemove}>解除</button>}
        <button type="button" onClick={close}>キャンセル</button>
        <button type="submit" disabled={invalid}>適用</button>
      </div>
    </form>
  </WindowWidget>
}

function RubyForm({ base, reading, apply, close }: Pick<Props, 'apply' | 'close'> & { base: string; reading: string | null }) {
  const [value, setValue] = useState(reading ?? '')
  return <FormatForm title="ルビ" invalid={!validLabel(value)} close={close}
    onSubmit={() => apply(applyRuby(value))} onRemove={reading ? () => apply(applyRuby(null)) : undefined}>
    <label>読み<input autoFocus value={value} onChange={event => setValue(event.target.value)} /></label>
    <div className="editor-ruby-example" aria-label="プレビュー">
      <ruby>{base}<rt>{value}</rt></ruby>
    </div>
  </FormatForm>
}

function FrameForm({ request: { state, pos, format }, close, apply }: Props) {
  const attrs = pos === undefined ? null : state.doc.nodeAt(pos)?.attrs
  const [title, setTitle] = useState<string>(attrs?.title ?? '')
  const [kind, setKind] = useState<BoxKind>(attrs?.kind ?? 'plain')
  const [closed, setClosed] = useState<boolean>(attrs?.default_close ?? true)
  const label = title.trim() ? title : null
  const options: FrameOptions = format === 'box' ? { type: format, title: label, kind }
    : { type: 'collapse', title: label, default_close: closed }
  return <FormatForm title={toolbarCommands[format].label} close={close} invalid={label !== null && !validLabel(label)}
    onSubmit={() => apply(pos === undefined ? insertFrame(options) : updateFrame(pos, options))}
    onRemove={pos === undefined ? undefined : () => apply(updateFrame(pos, null))}>
    <label>タイトル<input autoFocus value={title} onChange={event => setTitle(event.target.value)}
      placeholder={format === 'collapse' ? '詳細' : kind === 'plain' ? '省略可' : boxLabels[kind]} /></label>
    {format === 'collapse'
      ? <label className="editor-frame-check"><input type="checkbox" checked={closed}
          onChange={event => setClosed(event.target.checked)} />初期状態を閉じる</label>
      : <label>種類<select value={kind} onChange={event => setKind(event.target.value as BoxKind)}>
          {Object.entries(boxLabels).map(([value, text]) => <option key={value} value={value}>{text}</option>)}
        </select></label>}
    {pos !== undefined && <p>解除すると中の本文を残して枠を外します。</p>}
  </FormatForm>
}

export function FormatDialog(props: Props) {
  const { request: { state, format }, apply, close } = props
  switch (format) {
    case 'box': case 'collapse': return <FrameForm {...props} />
    case 'ruby': {
      const selection = rubySelection(state)
      return selection && <RubyForm {...selection} apply={apply} close={close} />
    }
    default: {
      const foreground = format === 'text_color'
      const other = colorSelection(state, foreground ? 'background_color' : 'text_color')
      const fixed = other && other !== 'mixed' ? other : undefined
      return <ColorPickerWidget title={toolbarCommands[format].label} value={colorSelection(state, format) ?? null}
        onApply={color => apply(applyColor(format, color))} onClose={close}
        preview={candidate => <span style={{ color: foreground ? candidate ?? undefined : fixed,
          backgroundColor: foreground ? fixed : candidate ?? undefined }}>SousARC 文字見本</span>} />
    }
  }
}
