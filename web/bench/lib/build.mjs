/** Builds a version of the app from a git ref and serves it. */
import { execFile, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  readFileSync,
  renameSync,
  rmSync,
  writeFileSync,
} from 'node:fs'
import { createServer } from 'node:net'
import os from 'node:os'
import path from 'node:path'
import { promisify } from 'node:util'

const run = promisify(execFile)
const WEB = path.resolve(import.meta.dirname, '../..')
const ROOT = path.resolve(WEB, '..')
/** Checkouts and builds, outside the repository; `MTG_BENCH_CACHE` moves them. */
export const CACHE = process.env.MTG_BENCH_CACHE ?? path.join(os.homedir(), '.cache/magic-bench')
const EXAMPLE = 'crates/mtg-server/examples/bench_table.rs'
const BIG = { maxBuffer: 64 * 1024 * 1024 }
/** The most memory a program started here may map, in KiB: a runaway stops instead of taking the machine. */
const MEMORY_KIB = 12_000_000

const git = async (...args) => (await run('git', ['-C', ROOT, ...args], BIG)).stdout.trim()
const limited = (command) => ['-c', `ulimit -v ${MEMORY_KIB}; exec ${command}`]

const digest = (...parts) => {
  const hash = createHash('sha256')
  for (const part of parts) hash.update(part).update('\0')
  return hash.digest('hex').slice(0, 16)
}

/**
 * What a version is made of: its commit, an optional patch over it, and the keys its builds are kept under. `fast`: a
 * server with the engine optimised, for tables where bots think.
 */
export async function describe(ref, patch, { fast = false } = {}) {
  const commit = await git('rev-parse', '--verify', `${ref}^{commit}`)
  const change = patch === undefined ? '' : readFileSync(patch, 'utf8')
  const tree = (await git('ls-tree', commit))
    .split('\n')
    .filter((line) => !/\t(docs|scripts|deploy|ui-shots)$/.test(line))
  const rust = tree.filter((line) => /\t(crates|Cargo\.\w+|rust-toolchain\.toml|\.cargo)$/.test(line))
  const web = (await git('ls-tree', `${commit}:web`))
    .split('\n')
    .filter((line) => !/\t(e2e|bench)$/.test(line))
  return {
    ref,
    commit,
    patch,
    fast,
    date: await git('show', '-s', '--format=%cI', commit),
    // A patch touches the web alone, so it never builds a server again.
    serverKey: `server-${fast ? 'fast-' : ''}${digest(rust.join('\n'), readFileSync(path.join(ROOT, EXAMPLE)))}`,
    webKey: `web-${digest(web.join('\n'), change)}`,
  }
}

/** Every version is built in one checkout, so the second build of a compiler or a package manager finds the first's work. */
async function checkout(version) {
  const source = path.join(CACHE, 'source')
  mkdirSync(CACHE, { recursive: true })
  if (!existsSync(path.join(source, '.git'))) {
    await git('worktree', 'prune')
    await git('worktree', 'add', '--detach', source, version.commit)
  }
  const here = (...args) => run('git', ['-C', source, ...args], BIG)
  await here('reset', '-q', '--hard')
  await here('checkout', '-q', '--detach', version.commit)
  if (version.patch !== undefined) await here('apply', path.resolve(version.patch))
  return source
}

/** Builds what the cache does not hold yet and returns where it stands. */
export async function build(version, say = () => undefined) {
  const web = path.join(CACHE, version.webKey)
  const server = path.join(CACHE, version.serverKey)
  if (!existsSync(web)) {
    say(`building the web of ${version.ref}`)
    const source = path.join(await checkout(version), 'web')
    await run('bash', limited('pnpm install --frozen-lockfile --prefer-offline'), { cwd: source, ...BIG })
    const made = `${web}.part`
    rmSync(made, { recursive: true, force: true })
    // The app as it ships, and the same pages with the development routes, which a shipped build leaves out. Node maps
    // far more than it uses, so its heap is limited instead of its address space.
    const NODE_OPTIONS = '--max-old-space-size=6000 --disable-wasm-trap-handler'
    const env = { ...process.env, NODE_OPTIONS }
    const vite = path.join(source, 'node_modules/vite/bin/vite.js')
    await run('node', [vite, 'build', '--outDir', path.join(made, 'app')], { cwd: source, env, ...BIG })
    const dev = { ...env, NODE_ENV: 'development' }
    const args = [vite, 'build', '--mode', 'development', '--outDir', path.join(made, 'dev')]
    await run('node', args, { cwd: source, env: dev, ...BIG })
    cpSync(path.join(source, 'src/protocol/generated/index.ts'), path.join(made, 'protocol.ts'))
    renameSync(made, web)
  }
  if (!existsSync(server)) {
    say(`building the server of ${version.ref}`)
    const source = await checkout(version)
    mkdirSync(path.dirname(path.join(source, EXAMPLE)), { recursive: true })
    copyFileSync(path.join(ROOT, EXAMPLE), path.join(source, EXAMPLE))
    const env = { ...process.env, SQLX_OFFLINE: 'true', CARGO_TARGET_DIR: path.join(CACHE, 'target') }
    // Unoptimised: a table asks little of the engine, and the optimised crates take most of a cold build.
    const slow = version.fast ? [] : ['core', 'engine', 'cards', 'protocol', 'testkit']
    const plain = slow.map((name) => `--config profile.dev.package.mtg-${name}.opt-level=0`).join(' ')
    await run('bash', limited(`cargo build --quiet ${plain} -p mtg-server --example bench_table`), {
      cwd: source,
      env,
      ...BIG,
    })
    copyFileSync(path.join(CACHE, 'target/debug/examples/bench_table'), `${server}.part`)
    renameSync(`${server}.part`, server)
  }
  writeFileSync(path.join(web, 'built-from'), `${version.commit} ${version.patch ?? ''}\n`)
  const protocol = /PROTOCOL_VERSION = (\d+)/.exec(readFileSync(path.join(web, 'protocol.ts'), 'utf8'))
  return { web, server, protocol: Number(protocol?.[1] ?? 1) }
}

const freePort = () =>
  new Promise((resolve, reject) => {
    const probe = createServer()
    probe.on('error', reject)
    probe.listen(0, '127.0.0.1', () => {
      const { port } = probe.address()
      probe.close(() => resolve(port))
    })
  })

async function answers(url, child, log) {
  for (let tries = 0; tries < 600; tries += 1) {
    if (child.exitCode !== null) throw new Error(`${url} stopped: ${log.join('').slice(-2000)}`)
    try {
      await fetch(url)
      return
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 100))
    }
  }
  throw new Error(`${url} never answered: ${log.join('').slice(-2000)}`)
}

/**
 * Serves a built version: its game server, its app and its development pages. `stop()` ends all three. `settings` are
 * the server's own (`docs/server.md`, Configuration) in place of the bench's.
 */
export async function serve(built, settings = {}) {
  const children = []
  const start = async (command, args, options, url) => {
    const child = spawn(command, args, { stdio: ['ignore', 'pipe', 'pipe'], ...options })
    children.push(child)
    const log = []
    for (const stream of [child.stdout, child.stderr])
      stream.on('data', (text) => {
        log.push(String(text))
        if (log.length > 200) log.shift()
      })
    await answers(url, child, log)
  }
  const [game, orders, app, dev] = await Promise.all([freePort(), freePort(), freePort(), freePort()])
  const at = (port) => `http://127.0.0.1:${port}`
  const env = {
    ...process.env,
    MTG_BIND: `127.0.0.1:${game}`,
    BENCH_BIND: `127.0.0.1:${orders}`,
    RUST_LOG: 'warn',
    DATABASE_URL: '',
    MTG_DWELL_MS: '0',
    MTG_SEED: '1',
    MTG_TUTORIAL_BEAT_MS: '0',
    MTG_MAX_GAMES: '5000',
    // No clock answers for a seat while it is measured.
    MTG_RESPONSE_SECS: '0',
    MTG_BLOCK_SECS: '0',
    MTG_THINK_SECS: '0',
    // An unoptimised engine needs a deeper stack than a thread has by default to read some cards.
    RUST_MIN_STACK: String(64 * 1024 * 1024),
    ...settings,
  }
  const stop = () => {
    for (const child of children) child.kill('SIGTERM')
  }
  try {
    await start('bash', limited(built.server), { env }, `${at(game)}/healthz`)
    const vite = path.join(WEB, 'node_modules/vite/bin/vite.js')
    for (const [port, dir] of [
      [app, 'app'],
      [dev, 'dev'],
    ]) {
      const args = [vite, 'preview', '--host', '127.0.0.1', '--port', String(port), '--strictPort']
      args.push('--outDir', path.join(built.web, dir))
      await start('node', args, { cwd: WEB, env: { ...process.env, MTG_SERVER_URL: at(game) } }, at(port))
    }
  } catch (error) {
    stop()
    throw error
  }
  return { server: at(game), orders: at(orders), web: at(app), dev: at(dev), protocol: built.protocol, stop }
}
