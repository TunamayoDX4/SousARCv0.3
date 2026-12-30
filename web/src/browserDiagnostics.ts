// Install before application modules run, including in the search worker.
globalThis.addEventListener('error', event => {
  if (!(event instanceof ErrorEvent)) return
  event.preventDefault()
  console.error('web.runtime.failure')
})
globalThis.addEventListener('unhandledrejection', event => {
  event.preventDefault()
  console.error('web.promise.failure')
})

export const rootDiagnostics = {
  onUncaughtError: () => console.error('web.render.failure'),
  onCaughtError: () => console.error('web.render.caught'),
  onRecoverableError: () => console.warn('web.render.recovered'),
}
