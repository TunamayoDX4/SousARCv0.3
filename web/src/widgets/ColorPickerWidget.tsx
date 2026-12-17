import { useId, useState } from 'react'
import type { KeyboardEvent } from 'react'
import { WindowWidget } from './WindowWidget.tsx'
import { colorCandidate, standardColorPalette } from './colorPickerModel.ts'
import type { ColorPickerProps } from './colorPickerTypes.ts'
import './color-picker-widget.css'

const swatchMoves: Record<string, number | undefined> = {
  ArrowLeft: -1, ArrowRight: 1, ArrowUp: -8, ArrowDown: 8,
}

function moveSwatchFocus(event: KeyboardEvent<HTMLButtonElement>) {
  const step = swatchMoves[event.key]
  if (!step || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.nativeEvent.isComposing) return
  const swatches = [...event.currentTarget.parentElement!.querySelectorAll('button')]
  const next = swatches[swatches.indexOf(event.currentTarget) + step]
  event.preventDefault()
  event.stopPropagation()
  next?.focus()
}

export function ColorPickerWidget({ title, value, palettes = [], preview, onApply, onClose }: ColorPickerProps) {
  const [draft, setDraft] = useState<string | null | undefined>(value === 'mixed' ? undefined : value ?? undefined)
  const errorId = useId()
  const candidate = colorCandidate(draft)
  const invalid = typeof draft === 'string' && candidate === undefined
  const standardName = standardColorPalette.colors.find(({ color }) => color === candidate)?.label
  const placeholder = draft === null ? '未指定' : draft === undefined && value === 'mixed' ? '複数の色' : '#rrggbb'

  return <WindowWidget mode="modal" className="color-picker-widget" title={title} onClose={onClose}>
    <form className="color-picker__form" onSubmit={event => {
      event.preventDefault()
      event.stopPropagation()
      if (candidate !== undefined) onApply(candidate)
    }}>
      {[standardColorPalette, ...palettes].map(({ name, colors }, index) => <fieldset key={index}>
        <legend>{name}</legend>
        <div className="color-picker__swatches">
          {colors.map(({ label, color }, colorIndex) => {
            const hex = colorCandidate(color)
            if (!hex) return null
            return <button key={colorIndex} type="button" className="color-picker__swatch"
              aria-label={label} title={`${label} ${hex}`} aria-pressed={candidate === hex}
              onClick={() => setDraft(hex)} onKeyDown={moveSwatchFocus}>
              <span aria-hidden="true" style={{ backgroundColor: hex }} />
            </button>
          })}
        </div>
      </fieldset>)}
      <div className="color-picker__inputs">
        <label className="color-picker__hex">
          HEX
          <input type="text" value={draft ?? ''} placeholder={placeholder} spellCheck={false}
            autoComplete="off" autoCapitalize="off" aria-invalid={invalid} aria-describedby={invalid ? errorId : undefined}
            onChange={event => setDraft(event.target.value)} />
        </label>
        <input className="color-picker__native" type="color" aria-label="色を選択" title="色を選択"
          value={candidate ?? '#000000'}
          onChange={event => setDraft(event.target.value)} />
      </div>
      {invalid && <p id={errorId} className="color-picker__error">16進数で3桁または6桁の色を入力してください（例 #36c）。</p>}
      <div className="color-picker__preview" role="group" aria-label="見本">
        <span aria-hidden="true">見本{standardName && <small>{standardName}</small>}</span>
        <div>{preview(candidate ?? null)}</div>
      </div>
      <div className="color-picker__actions">
        <button type="button" onClick={() => setDraft(null)}>色を解除</button>
        <button type="button" onClick={onClose}>キャンセル</button>
        <button type="submit" disabled={candidate === undefined}>適用</button>
      </div>
    </form>
  </WindowWidget>
}
