import react from '@vitejs/plugin-react'
import { fileURLToPath } from 'node:url'
import { defineConfig, searchForWorkspaceRoot } from 'vite'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  appType: 'mpa',
  server: {
    hmr: { overlay: false },
    fs: {
      allow: [
        searchForWorkspaceRoot(process.cwd()),
        fileURLToPath(new URL('../../../../doc/review/', import.meta.url)),
        fileURLToPath(new URL('../../../../doc/frontend-implementation.md', import.meta.url)),
      ],
    },
  },
  build: {
    rolldownOptions: {
      input: {
        mock: fileURLToPath(new URL('./index.html', import.meta.url)),
        review: fileURLToPath(new URL('./implementation-review/index.html', import.meta.url)),
      },
    },
  },
})
