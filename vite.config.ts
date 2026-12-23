import { svelte } from '@sveltejs/vite-plugin-svelte';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/target/**'] }
  },
  // The two web views the app runs in: WebView2, which updates itself, and WebKitGTK 2.52, which matches Safari 26.
  build: { target: ['chrome130', 'safari26'] },
  // Stores use runes, which need Svelte's browser build even though the tests run in Node.
  resolve: process.env.VITEST ? { conditions: ['browser'] } : undefined,
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts'],
    setupFiles: ['src/lib/test-setup.ts'],
    env: { VITE_MOCK: '1' }
  }
});
