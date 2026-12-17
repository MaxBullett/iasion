// End-to-end tests against the built backend serving the built frontend (ADR-0043,
// decision 10): Chromium and Firefox, each at desktop width and at 360 px. Each test
// gets an instance of its own from the fixture in e2e/instance.ts (ADR-0047); run them
// with `cargo xtask e2e`, which runs the Chromium projects unless told `--all`
// (ADR-0070).
import { defineConfig, devices } from '@playwright/test'
import { devToken } from './devToken.ts'

const phone = { width: 360, height: 740 }

export default defineConfig({
  testDir: 'e2e',
  // Every test has an instance of its own and depends on no other (ADR-0047), so tests
  // of one file run in parallel too, and CI's shards split by test, not by file.
  fullyParallel: true,
  forbidOnly: !!process.env['CI'],
  reporter: process.env['CI'] ? [['list'], ['html', { open: 'never' }]] : 'list',
  use: {
    // What Cloudflare Access adds to every request it lets through (ADR-0037).
    extraHTTPHeaders: { 'cf-access-jwt-assertion': devToken() },
    trace: 'retain-on-failure',
  },
  projects: [
    { name: 'chromium', use: { ...devices['Desktop Chrome'] } },
    { name: 'chromium-phone', use: { ...devices['Desktop Chrome'], viewport: phone } },
    { name: 'firefox', use: { ...devices['Desktop Firefox'] } },
    { name: 'firefox-phone', use: { ...devices['Desktop Firefox'], viewport: phone } },
  ],
})
