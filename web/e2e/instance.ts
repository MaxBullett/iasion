// Each end-to-end test gets an instance of its own (ADR-0047): a copy of the migrated
// template database and an `iasion serve` on free ports, started before the test and
// stopped after it. A test that passes drops its database; one that fails keeps it for
// inspection (ADR-0070). `cargo xtask e2e` builds the binary and migrates the template, and
// passes both in through IASION_E2E_SERVER and IASION_E2E_TEMPLATE.
import { execFileSync, spawn, type ChildProcess } from 'node:child_process'
import { createServer } from 'node:net'
import { fileURLToPath } from 'node:url'
import {
  test as base,
  expect,
  type APIRequestContext,
  type Page,
  type TestInfo,
} from '@playwright/test'

export { expect }

const root = fileURLToPath(new URL('../..', import.meta.url))

function setting(name: string): string {
  const value = process.env[name]
  if (!value) throw new Error(`${name} is not set; run the tests with cargo xtask e2e`)
  return value
}

/** `url` with its database name replaced by `name`. */
function withDatabase(url: string, name: string): string {
  const parsed = new URL(url)
  parsed.pathname = `/${name}`
  return parsed.toString()
}

/** A database name of the test's own: lowercase letters, digits and underscores. */
function databaseName(info: TestInfo): string {
  const id = info.testId.toLowerCase().replace(/[^a-z0-9]/g, '_')
  return `iasion_e2e_${id}_${info.retry}`.slice(0, 63)
}

/** Runs `sql` as the superuser on the maintenance database. */
/**
 * psql's environment: the server sends warnings and errors only. `DROP DATABASE IF
 * EXISTS` of a database that is not there is a notice, one per test otherwise.
 */
const quietPsql = { ...process.env, PGOPTIONS: '-c client_min_messages=warning' }

function admin(sql: string) {
  execFileSync(
    'psql',
    [
      '--quiet',
      '--no-psqlrc',
      '-v',
      'ON_ERROR_STOP=1',
      '--dbname',
      withDatabase(setting('DATABASE_URL'), 'postgres'),
    ],
    { input: sql, stdio: ['pipe', 'ignore', 'inherit'], env: quietPsql },
  )
}

/** A port nothing listens on right now. */
function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = createServer()
    server.unref()
    server.on('error', reject)
    server.listen(0, '127.0.0.1', () => {
      const address = server.address()
      server.close(() =>
        typeof address === 'object' && address
          ? resolve(address.port)
          : reject(new Error('no port')),
      )
    })
  })
}

/**
 * Waits until `server` itself says it listens, which it does once it has bound its ports.
 * An answer at its address would not do: when another worker's server took the port, that
 * one answers, and two tests share an instance.
 */
function waitUntilListening(server: ChildProcess): Promise<void> {
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error('iasion serve did not listen within 20 seconds')),
      20_000,
    )
    let output = ''
    server.stdout?.on('data', (chunk: Buffer) => {
      // Read on after it listens too: a full pipe would block the server.
      if (output.includes('listening')) return
      output += chunk.toString()
      if (!output.includes('listening')) return
      clearTimeout(timer)
      resolve()
    })
    server.once('exit', (code) => {
      clearTimeout(timer)
      reject(new Error(`iasion serve exited with ${code}`))
    })
  })
}

/** Copies the template, as init-roles.sh creates the instance's database. */
function createDatabase(name: string) {
  const template = setting('IASION_E2E_TEMPLATE')
  admin(
    [
      `DROP DATABASE IF EXISTS ${name} WITH (FORCE);`,
      `CREATE DATABASE ${name} TEMPLATE ${template} OWNER iasion_owner;`,
      `REVOKE ALL ON DATABASE ${name} FROM PUBLIC;`,
      `GRANT CONNECT ON DATABASE ${name} TO iasion_app;`,
    ].join('\n'),
  )
}

/**
 * Drops a test's database without waiting for it: the worker goes on to its next test.
 * `WITH (FORCE)` ends the stopped server's connections. A drop cut short when the run
 * ends leaves a database the next run drops (ADR-0047, decision 2).
 */
function dropDatabase(name: string) {
  const psql = spawn(
    'psql',
    [
      '--quiet',
      '--no-psqlrc',
      '--dbname',
      withDatabase(setting('DATABASE_URL'), 'postgres'),
      '--command',
      `DROP DATABASE IF EXISTS ${name} WITH (FORCE);`,
    ],
    { stdio: ['ignore', 'ignore', 'inherit'], env: quietPsql },
  )
  psql.unref()
}

/**
 * Starts `iasion serve` on the test's database. A free port can be taken by another
 * worker between finding it and the server binding it, so a server that exits before
 * it listens is started again on other ports.
 */
async function startServer(database: string): Promise<{ origin: string; server: ChildProcess }> {
  for (let attempt = 1; ; attempt++) {
    const [port, healthPort] = [await freePort(), await freePort()]
    const origin = `http://127.0.0.1:${port}`
    const server = spawn(setting('IASION_E2E_SERVER'), ['serve'], {
      cwd: root,
      env: {
        ...process.env,
        IASION_DATABASE_URL: withDatabase(setting('IASION_DATABASE_URL'), database),
        IASION_LISTEN_ADDR: `127.0.0.1:${port}`,
        IASION_HEALTH_ADDR: `127.0.0.1:${healthPort}`,
        IASION_PUBLIC_ORIGIN: origin,
        IASION_WEB_DIR: 'web/dist',
        RUST_LOG: 'warn,iasion::serve=info',
      },
      stdio: ['ignore', 'pipe', 'inherit'],
    })
    try {
      await waitUntilListening(server)
      return { origin, server }
    } catch (error) {
      server.kill('SIGTERM')
      if (server.exitCode === null || attempt === 3) throw error
    }
  }
}

/** The origin of the running test's instance. A worker runs one test at a time. */
let currentOrigin: string | undefined

export const test = base.extend<{ baseURL: string }>({
  // Replaces the configured base URL with the test's own instance.
  baseURL: async ({}, use, info) => {
    const database = databaseName(info)
    createDatabase(database)
    const { origin, server } = await startServer(database)
    try {
      currentOrigin = origin
      await use(origin)
    } finally {
      currentOrigin = undefined
      server.kill('SIGTERM')
    }
    if (info.status === info.expectedStatus) dropDatabase(database)
  },
})

/** Runs first setup through the API, as the setup email (S-001), in EUR unless said. */
export async function setUpHousehold(
  request: APIRequestContext,
  setup: { memberName: string; timeZone: string; currency?: string },
) {
  if (!currentOrigin) throw new Error('setUpHousehold runs inside a test')
  // Commands must come from the app's own origin (ADR-0037, decision 11).
  const response = await request.post('/api/household', {
    data: {
      member_name: setup.memberName,
      time_zone: setup.timeZone,
      currency: setup.currency ?? 'EUR',
    },
    headers: { origin: currentOrigin },
  })
  expect(response.status(), await response.text()).toBe(201)
}

/**
 * Sends a command through the API as the member first setup mapped, from the app's
 * own origin, and returns the created resource. For what a test needs to exist
 * before it starts.
 */
export async function create(request: APIRequestContext, path: string, data: object) {
  if (!currentOrigin) throw new Error('create runs inside a test')
  const response = await request.post(path, { data, headers: { origin: currentOrigin } })
  expect(response.status(), await response.text()).toBe(201)
  return (await response.json()) as { id: string; name: string }
}

/** Sends a command as `create` does and returns the answer, whatever its status. */
export async function command(request: APIRequestContext, path: string, data: object) {
  if (!currentOrigin) throw new Error('command runs inside a test')
  return request.post(path, { data, headers: { origin: currentOrigin } })
}

/** Console errors and uncaught exceptions, which include violations of the CSP. */
export function collectErrors(page: Page): string[] {
  const errors: string[] = []
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  page.on('pageerror', (error) => errors.push(error.message))
  return errors
}
