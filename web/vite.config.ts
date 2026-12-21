import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import path from 'node:path'

/**
 * Split the React runtime into its own chunk.
 *
 * A single bundle was ~750 kB, which trips Vite's 500 kB warning and forces the
 * browser to re-download React on every deploy even when only app code changed.
 * React is a leaf dependency of everything else here, so isolating it is safe.
 *
 * Do not split further: grouping Radix, GSAP, and the rest into separate chunks
 * creates circular imports between chunks, which fails at runtime with
 * "Cannot access 'X' before initialization". Everything that is not React stays
 * in the default chunk, which Rollup orders correctly.
 */
function manualChunks(id: string): string | undefined {
  if (!id.includes('node_modules')) return undefined
  // Normalize Windows separators so the checks match on every platform.
  const normalized = id.replace(/\\/g, '/')
  if (
    normalized.includes('/react/') ||
    normalized.includes('/react-dom/') ||
    normalized.includes('/react-router') ||
    normalized.includes('/scheduler/')
  ) {
    return 'react'
  }
  return undefined
}

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      '@': path.resolve(__dirname, './src'),
    },
  },
  build: {
    outDir: 'dist',
    emptyOutDir: true,
    rollupOptions: {
      output: {
        manualChunks,
      },
    },
  },
  server: {
    proxy: {
      // The API rejects origins other than the served page, so a dev server
      // needs `agentwt serve --allow-origin http://localhost:5173`.
      '/api': 'http://127.0.0.1:7878',
    },
  },
})
