import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  plugins: [svelte(), tailwindcss()],
  build: {
    // Small fonts and images stay files. The CSP allows `data:` only for what PDF.js makes.
    assetsInlineLimit: 0,
    // The reader is one large chunk on purpose. Only the reader page loads it.
    chunkSizeWarningLimit: 1200,
    target: 'es2022',
    rollupOptions: {
      output: {
        // A server that does not know `.mjs` would send a type that `nosniff` refuses.
        assetFileNames: (info) => (info.names[0]?.endsWith('.mjs') ? 'assets/[name]-[hash].js' : 'assets/[name]-[hash][extname]'),
      },
    },
  },
  // The reader is imported in a template, where the search for dependencies does not look. Without this, its first visit
  // in development loads all open pages again.
  optimizeDeps: { entries: ['index.html', 'src/pages/*.svelte'] },
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8760',
    },
  },
});
