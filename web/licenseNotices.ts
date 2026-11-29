// The license notices of the packages in the built frontend (ADR-0054, decisions 3, 5
// and 6), written into the build as licenses/frontend.txt. The server's are written by
// `cargo xtask notices` in the same format (xtask/src/notices.rs).
import { readdirSync, readFileSync, statSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'
import type { Plugin } from 'vite'

export interface Package {
  name: string
  version: string
  /** The texts of its license and notice files, in file name order. */
  texts: string[]
}

const header = `Third-party software in the frontend of Iasion: the packages with code or
files in it, and the license and notice files they ship. Each text is written once,
under the packages that ship it.`

// Modules that tools add to the bundle under a virtual ID, by the package they come
// from. A virtual module not listed here fails the build, so that none goes unnamed.
const virtualModules: [prefix: string, packageName: string][] = [
  ['\0vite/', 'vite'],
  ['\0plugin-vue:', '@vitejs/plugin-vue'],
]

const rule = '='.repeat(80)
const thinRule = '-'.repeat(80)

/** `LICENSE*`, `LICENCE*`, `UNLICENSE`, `COPYING*` or `NOTICE*`, in any case. */
export function isLicenseFile(name: string): boolean {
  return /^(licen[cs]e|unlicense|copying|notice)/i.test(name)
}

/** Unix line ends, no byte order mark, no trailing spaces, no blank lines at either end. */
export function normalize(text: string): string {
  return text
    .replace(/^\uFEFF/, '')
    .split(/\r?\n/)
    .map((line) => line.trimEnd())
    .join('\n')
    .replace(/^\n+|\n+$/g, '')
}

/**
 * The notices file: the header, then one entry per distinct text, under the packages
 * that ship it. Packages and entries are in name order, so the same build gives the
 * same file.
 */
export function formatNotices(heading: string, packages: Package[]): string {
  const bare = packages.find((p) => p.texts.length === 0)
  if (bare) {
    throw new Error(
      `notices: ${bare.name} ${bare.version} has no license file (ADR-0054, decision 6)`,
    )
  }
  const sorted = [...packages]
    .sort((a, b) => compare(a.name, b.name) || compare(a.version, b.version))
    .filter(
      (p, i, all) => i === 0 || p.name !== all[i - 1]?.name || p.version !== all[i - 1]?.version,
    )
  const entries = new Map<string, Package[]>()
  for (const p of sorted) {
    for (const text of p.texts) {
      const members = entries.get(text) ?? []
      if (!members.includes(p)) members.push(p)
      entries.set(text, members)
    }
  }
  let out = `${heading}\n`
  for (const [text, members] of entries) {
    out += `\n${rule}\n\n`
    for (const p of members) out += `${p.name} ${p.version}\n`
    out += `\n${thinRule}\n\n${text}\n`
  }
  return out
}

// By code unit, like Rust's string order, so both files sort alike.
function compare(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0
}

/** The directory of the package a module file belongs to: the nearest package.json with a name. */
function packageDirectory(file: string): string {
  let directory = dirname(file)
  for (;;) {
    const manifest = join(directory, 'package.json')
    try {
      const { name } = JSON.parse(readFileSync(manifest, 'utf8')) as { name?: unknown }
      if (typeof name === 'string') return directory
    } catch {
      // No package.json here, or one without a name (such as dist/esm/package.json).
    }
    const parent = dirname(directory)
    if (parent === directory) throw new Error(`notices: no package for ${file}`)
    directory = parent
  }
}

function readPackage(directory: string): Package {
  const { name, version } = JSON.parse(readFileSync(join(directory, 'package.json'), 'utf8')) as {
    name: string
    version: string
  }
  const files = readdirSync(directory)
    .filter(isLicenseFile)
    .flatMap((entry) => {
      const path = join(directory, entry)
      return statSync(path).isDirectory()
        ? readdirSync(path)
            .sort()
            .map((inner) => join(path, inner))
            .filter((inner) => statSync(inner).isFile())
        : [path]
    })
    .sort()
  return { name, version, texts: files.map((file) => normalize(readFileSync(file, 'utf8'))) }
}

/**
 * The package directories of the bundle's module IDs: files under node_modules, and
 * the virtual modules that tools add. The app's own files are Iasion's.
 */
export function packageDirectories(
  moduleIds: Iterable<string>,
  resolve: (name: string) => string,
): Set<string> {
  const directories = new Set<string>()
  for (const id of moduleIds) {
    if (id.startsWith('\0')) {
      const known = virtualModules.find(([prefix]) => id.startsWith(prefix))
      if (!known)
        throw new Error(`notices: virtual module ${JSON.stringify(id)} has no package listed`)
      directories.add(packageDirectory(resolve(known[1])))
    } else if (id.includes('/node_modules/')) {
      directories.add(packageDirectory(id.split('?')[0] ?? id))
    }
  }
  return directories
}

export function licenseNotices(): Plugin {
  const require = createRequire(import.meta.url)
  return {
    name: 'license-notices',
    apply: 'build',
    generateBundle(_options, bundle) {
      const moduleIds = Object.values(bundle).flatMap((output) =>
        output.type === 'chunk' ? output.moduleIds : [],
      )
      const packages = [...packageDirectories(moduleIds, (name) => require.resolve(name))].map(
        readPackage,
      )
      this.emitFile({
        type: 'asset',
        fileName: 'licenses/frontend.txt',
        source: formatNotices(header, packages),
      })
    },
  }
}
