import { defineConfig } from 'vite'

export default defineConfig({
  // Keep the optional Lindera glue in a same-origin chunk loaded by the module worker.
  worker: { format: 'es' },
  optimizeDeps: { exclude: ['lindera-wasm'] },
})
