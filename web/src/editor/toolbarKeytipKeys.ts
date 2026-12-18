type Mode = 'idle' | 'keytips' | 'picker'
type KeyAction = { type: 'tab' | 'key'; key: string } | { type: 'toggle' | 'escape' | 'consume' | 'dismiss' }
const tableAltTapMs = 500

export function ignoresKeytipEvent(event: KeyboardEvent) {
  return event.defaultPrevented || event.isComposing || event.keyCode === 229 ||
    event.key === 'AltGraph' || event.getModifierState('AltGraph')
}

function chordKey(event: KeyboardEvent) {
  if (/^[a-z0-9]$/i.test(event.key)) return event.key.toLowerCase()
  // Option can generate a non-ASCII character for an otherwise supported chord.
  const physical = /^(?:Key([A-Z])|(?:Digit|Numpad)([0-9]))$/.exec(event.code)
  return (physical?.[1] || physical?.[2])?.toLowerCase()
}

export function createToolbarKeytipKeys() {
  let altTap: { startedAt: number; inCell: boolean } | undefined
  let altChord = false
  const consumed = new Set<string>()

  function reset() {
    altTap = undefined
    altChord = false
    consumed.clear()
  }

  function consumesRepeat(event: KeyboardEvent) {
    return event.repeat && !ignoresKeytipEvent(event) && consumed.has(event.code || event.key)
  }

  function down(event: KeyboardEvent, mode: Mode, isTabKey: (key: string) => boolean, inCell = false): KeyAction | undefined {
    if (ignoresKeytipEvent(event)) {
      altTap = undefined
      return
    }
    const identity = event.code || event.key
    const pickerKey = mode === 'picker' && ['ArrowUp', 'ArrowDown', 'Home', 'End'].includes(event.key)
    if (!pickerKey && consumesRepeat(event)) return { type: 'consume' }
    if (!event.repeat) consumed.delete(identity)
    const modified = event.ctrlKey || event.metaKey || event.shiftKey
    if (event.key === 'Alt') {
      if (!event.repeat) {
        altTap = modified ? undefined : { startedAt: event.timeStamp, inCell }
        altChord = false
      }
      return
    }
    altTap = undefined
    if (event.altKey && !modified && mode !== 'picker') {
      if (inCell && event.key === 'Enter') {
        altChord = true
        if (mode !== 'idle') return { type: 'dismiss' }
        return
      }
      const key = chordKey(event)
      if (key && isTabKey(key)) {
        altChord = true
        consumed.add(identity)
        return event.repeat ? { type: 'consume' } : { type: 'tab', key }
      }
    }
    if (mode === 'idle' || event.ctrlKey || event.metaKey || event.altKey) return
    if (event.key === 'Escape') {
      consumed.add(identity)
      return event.repeat ? { type: 'consume' } : { type: 'escape' }
    }
    if ([...event.key].length === 1 || event.key === 'Enter' || pickerKey) {
      consumed.add(identity)
      if (event.repeat && !pickerKey) return { type: 'consume' }
      return { type: 'key', key: event.key.toLowerCase() }
    }
    if (['Tab', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) {
      return { type: 'dismiss' }
    }
    return undefined
  }

  function up(event: KeyboardEvent): KeyAction | undefined {
    if (event.key === 'Alt') {
      const tap = altTap
      const chord = altChord
      altTap = undefined
      altChord = false
      if (ignoresKeytipEvent(event) || event.ctrlKey || event.metaKey || event.shiftKey) return
      if (tap) return { type: tap.inCell && event.timeStamp - tap.startedAt >= tableAltTapMs ? 'consume' : 'toggle' }
      if (chord) return { type: 'consume' }
    }
    if (consumed.delete(event.code || event.key) && !ignoresKeytipEvent(event)) return { type: 'consume' }
    return undefined
  }

  return { down, up, reset, consumesRepeat }
}
