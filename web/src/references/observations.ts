// Page-local observations carry no content. Providers and pickers retain their
// own snapshots only while mounted, and never use an observation as a grant.
type Observer = (key: string, version?: string) => void
const observers = new Set<Observer>()

export function watchSources(observer: Observer) {
  observers.add(observer)
  return () => { observers.delete(observer) }
}

export function reportSource(key: string, version?: string) {
  for (const observer of observers) observer(key, version)
}

// A request may discover indirect dependencies only after a revocation.
// Remember intervening observations until it settles. Tokens are opaque.
export class SourceChanges {
  private readonly observed = new Map<string, string | undefined>()

  record(key: string, version?: string) {
    if (this.observed.has(key) && this.observed.get(key) !== version) version = undefined
    this.observed.set(key, version)
  }

  rejects(key: string, version: string) {
    return this.observed.has(key) && this.observed.get(key) !== version
  }
}
