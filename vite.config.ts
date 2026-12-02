import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

// `TAURI_DEV_HOST` is set when developing on a remote machine; see the Tauri dev-server guide.
const host = process.env.TAURI_DEV_HOST

export default defineConfig({
  plugins: [vue()],
  // Keep the terminal output readable next to cargo's.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  envPrefix: ['VITE_', 'TAURI_ENV_*'],
  build: {
    // WebView2 is evergreen Chromium.
    target: 'chrome120',
    minify: !process.env.TAURI_ENV_DEBUG ? 'esbuild' : false,
    sourcemap: !!process.env.TAURI_ENV_DEBUG,
  },
})
