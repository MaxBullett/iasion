// The format of the frontend's license notices (ADR-0054, decisions 3, 5 and 6). It
// matches the server's, which xtask/src/notices.rs tests the same way.
import { describe, expect, test } from 'vitest'
import {
  formatNotices,
  isLicenseFile,
  normalize,
  packageDirectories,
  type Package,
} from './licenseNotices.ts'

const rule = '='.repeat(80)
const thinRule = '-'.repeat(80)
const pkg = (name: string, version: string, texts: string[]): Package => ({ name, version, texts })

describe('formatNotices', () => {
  test('writes a text shared by packages once, under all of them', () => {
    expect(formatNotices('Header.', [pkg('b', '1.0.0', ['MIT']), pkg('a', '2.0.0', ['MIT'])])).toBe(
      `Header.\n\n${rule}\n\na 2.0.0\nb 1.0.0\n\n${thinRule}\n\nMIT\n`,
    )
  })

  test('lists a package with several files under each text, in name order', () => {
    expect(
      formatNotices('Header.', [
        pkg('a', '1.0.0', ['MIT a', 'Apache']),
        pkg('b', '1.0.0', ['MIT b', 'Apache']),
      ]),
    ).toBe(
      `Header.\n\n${rule}\n\na 1.0.0\n\n${thinRule}\n\nMIT a\n` +
        `\n${rule}\n\na 1.0.0\nb 1.0.0\n\n${thinRule}\n\nApache\n` +
        `\n${rule}\n\nb 1.0.0\n\n${thinRule}\n\nMIT b\n`,
    )
  })

  test('sorts scoped packages by code unit, as the server notices do', () => {
    const notices = formatNotices('Header.', [
      pkg('vue-router', '5.5.1', ['B']),
      pkg('@vue/shared', '3.5.46', ['A']),
    ])
    expect(notices.indexOf('@vue/shared')).toBeLessThan(notices.indexOf('vue-router'))
  })

  test('lists a package found twice once', () => {
    const notices = formatNotices('Header.', [
      pkg('a', '1.0.0', ['MIT', 'MIT']),
      pkg('a', '1.0.0', ['MIT']),
    ])
    expect(notices.match(/^a 1\.0\.0$/gm)).toHaveLength(1)
  })

  test('fails for a package without a license file, naming it', () => {
    expect(() => formatNotices('Header.', [pkg('bare', '0.1.0', [])])).toThrow('bare 0.1.0')
  })
})

test('normalizes texts so that copies compare equal', () => {
  expect(normalize('\uFEFF\r\nMIT License  \r\n\r\nCopyright\r\n\r\n')).toBe(
    'MIT License\n\nCopyright',
  )
})

test('recognizes license and notice files', () => {
  for (const name of [
    'LICENSE',
    'LICENSE-MIT',
    'license.md',
    'LICENCE',
    'UNLICENSE',
    'COPYING',
    'NOTICE',
    'LICENSES',
  ]) {
    expect(isLicenseFile(name), name).toBe(true)
  }
  for (const name of ['README.md', 'package.json', 'dist']) {
    expect(isLicenseFile(name), name).toBe(false)
  }
})

describe('packageDirectories', () => {
  const resolve = (name: string) => `/nowhere/${name}`

  test("leaves out the app's own modules", () => {
    expect(
      packageDirectories(['/workspace/web/src/main.ts', '/workspace/web/index.html'], resolve),
    ).toEqual(new Set())
  })

  test('fails for a virtual module with no package listed', () => {
    expect(() => packageDirectories(['\0some-tool:helper'], resolve)).toThrow('some-tool:helper')
  })
})
