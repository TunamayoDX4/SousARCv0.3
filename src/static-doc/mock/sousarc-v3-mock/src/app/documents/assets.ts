// Keep only URLs in the bundle; opening or reloading a document fetches its source.
export const workshopAssetUrls = Object.fromEntries(
  Object.entries(import.meta.glob<string>('../../assets/workshops/sousarc/**/*.json', {
    query: '?url&no-inline',
    import: 'default',
    eager: true,
  })).map(([path, url]) => [path.replace('../../assets/workshops/sousarc/', ''), url]),
)
