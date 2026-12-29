import { defineConfig } from 'vite'

export default defineConfig({
  base: './',
  // Keep the optional Lindera glue in a same-origin chunk loaded by the module worker.
  worker: { format: 'es' },
  optimizeDeps: { exclude: ['lindera-wasm'] },
  // Keep the UI runtime cacheable across changes to the editor and reader.
  build: {
    rolldownOptions: {
      output: {
        codeSplitting: {
          groups: [
            { name: 'react-runtime', test: /[\\/]node_modules[\\/](react|react-dom|scheduler)[\\/]/ },
            { name: 'prosemirror', test: /[\\/]node_modules[\\/]prosemirror-[^\\/]+[\\/]/ },
          ],
        },
      },
    },
  },
})
