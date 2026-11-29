// The styles in a browser, under the production Content-Security-Policy (ADR-0053):
// Manrope from the app's own origin (decision 8) and the themes (decision 4). The
// tokens themselves, and their contrast, are checked by Vitest.
import { collectErrors, expect, test } from './instance.ts'

test('uses Manrope from its own origin and asks no other site for anything', async ({ page }) => {
  const errors = collectErrors(page)
  const origins = new Set<string>()
  page.on('request', (request) => origins.add(new URL(request.url()).origin))

  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Iasion' })).toBeVisible()

  const manrope = await page.evaluate(async () => {
    await document.fonts.ready
    const loaded: string[] = []
    document.fonts.forEach((face) => {
      if (face.family.includes('Manrope') && face.status === 'loaded') loaded.push(face.family)
    })
    return loaded
  })
  expect(manrope.length).toBeGreaterThan(0)
  expect([...origins]).toEqual([new URL(page.url()).origin])
  expect(errors).toEqual([])
})

// The license notices of the bundled packages, Manrope's among them (ADR-0054,
// decisions 3 and 8; OFL 1.1, condition 2).
test('serves the license notices of the frontend', async ({ request }) => {
  const response = await request.get('/licenses/frontend.txt')
  expect(response.status()).toBe(200)
  expect(response.headers()['content-type']).toContain('text/plain')
  expect(response.headers()['cache-control']).toBe('no-cache')
  const text = await response.text()
  expect(text).toMatch(/^@vue\/runtime-core \d+\.\d+\.\d+$/m)
  expect(text).toContain('The MIT License')
  expect(text).toMatch(/^@fontsource-variable\/manrope \d+\.\d+\.\d+$/m)
  expect(text).toContain('Copyright 2019 The Manrope Project Authors')
  expect(text).toContain('SIL OPEN FONT LICENSE Version 1.1')
})

test('follows the system theme, and data-theme on <html> overrides it', async ({ page }) => {
  const theme = () =>
    page.evaluate(() => {
      const style = getComputedStyle(document.documentElement)
      return { scheme: style.colorScheme, bg: style.getPropertyValue('--bg') }
    })

  await page.emulateMedia({ colorScheme: 'dark' })
  await page.goto('/')
  await expect(page.getByRole('heading', { level: 1, name: 'Iasion' })).toBeVisible()
  const dark = await theme()
  expect(dark.scheme).toBe('dark')

  await page.emulateMedia({ colorScheme: 'light' })
  const light = await theme()
  expect(light.scheme).toBe('light')
  expect(light.bg).not.toBe(dark.bg)

  await page.evaluate(() => (document.documentElement.dataset['theme'] = 'dark'))
  expect(await theme()).toEqual(dark)

  await page.emulateMedia({ colorScheme: 'dark' })
  await page.evaluate(() => (document.documentElement.dataset['theme'] = 'light'))
  expect(await theme()).toEqual(light)
})
