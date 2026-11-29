import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { defineConfig, type Plugin } from 'vite'
import vue from '@vitejs/plugin-vue'
import { devToken } from './devToken.ts'

// The backend that `iasion serve` runs in development (IASION_LISTEN_ADDR).
const backend = process.env['IASION_DEV_BACKEND'] ?? 'http://localhost:8080'

// Issued on the first proxied request, not when the config loads (Vitest loads it too),
// and again after an hour: a dev token lasts 12 hours, and `./dev up` runs for days.
const tokenLifetime = 60 * 60 * 1000
let token: { value: string; issued: number } | undefined
function currentToken(): string {
  if (!token || Date.now() - token.issued > tokenLifetime) {
    token = { value: devToken(), issued: Date.now() }
  }
  return token.value
}

// Manrope's files name their licence only by its URL, and OFL 1.1, condition 2, wants the
// licence itself with every copy, so the build serves the package's licence text beside
// them. Outside /assets/, because it has no content hash and must not be cached forever.
function manropeLicence(): Plugin {
  const licence = createRequire(import.meta.url).resolve('@fontsource-variable/manrope/LICENSE')
  return {
    name: 'manrope-licence',
    apply: 'build',
    generateBundle() {
      this.emitFile({
        type: 'asset',
        fileName: 'licenses/manrope.txt',
        source: readFileSync(licence, 'utf8'),
      })
    },
  }
}

export default defineConfig(({ command }) => ({
  plugins: [vue(), manropeLicence()],
  build: {
    // Vite would inline small assets, such as Manrope's smaller subsets, as data: URLs,
    // which the Content-Security-Policy refuses (ADR-0043, decision 14). Every asset
    // stays a file of the app's own origin (ADR-0053, decision 8).
    assetsInlineLimit: 0,
  },
  server: {
    port: 5173,
    strictPort: true,
    // Where the repository's mount passes no file events (ADR-0045, decision 2).
    watch: process.env['IASION_DEV_POLL'] ? { usePolling: true, interval: 1000 } : undefined,
    proxy:
      command === 'serve'
        ? {
            // Behind Access in production, the token arrives with every request. In
            // development the proxy adds a dev token (ADR-0038, decision 9), and
            // presents the dev server's own origin as the app's origin, so that the
            // backend's Origin check (ADR-0037, decision 11) passes for this page
            // and still fails for any other.
            '/api': {
              target: backend,
              configure: (proxy) => {
                proxy.on('proxyReq', (request, incoming) => {
                  request.setHeader('cf-access-jwt-assertion', currentToken())
                  if (incoming.headers.origin === 'http://localhost:5173') {
                    request.setHeader('origin', process.env['IASION_PUBLIC_ORIGIN'] ?? '')
                  }
                })
              },
            },
          }
        : undefined,
  },
  test: {
    include: ['src/**/*.test.ts'],
    environment: 'node',
    // Vitest hands tests an empty string for CSS unless told otherwise, even with ?raw;
    // the style tests read the stylesheets as text (ADR-0053, decisions 3 and 5).
    css: { include: [/\.css(\?|$)/] },
  },
}))
