// wasm-bindgen's MIME fallback logs the original streaming error. Select the
// byte fallback before calling the generated loader when the server omits the MIME type.
export function createWasmLoader(init: (input: { module_or_path: Response | ArrayBuffer }) => Promise<unknown>, url: URL) {
  let loading: Promise<unknown> | undefined
  async function load() {
    const response = await fetch(url)
    if (!response.ok) throw new Error('WASM download failed')
    const module_or_path = response.headers.get('Content-Type') === 'application/wasm' ? response : await response.arrayBuffer()
    return init({ module_or_path })
  }
  return () => loading ??= load().catch(() => {
    loading = undefined
    throw new Error('WASM initialization failed')
  })
}
