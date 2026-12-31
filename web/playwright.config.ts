import { defineConfig } from '@playwright/test'
import type { PlaywrightTestConfig } from '@playwright/test'
import {
  ACCOUNTS_DATABASE_URL,
  ACTIVE_SECS,
  EXTENSION_SECS,
  ACCOUNTS_SERVER_PORT,
  ACCOUNTS_SERVER_URL,
  ACCOUNTS_WEB_PORT,
  ACCOUNTS_WEB_URL,
  DEAL,
  DEAL_DOOR_PORT,
  DEAL_DOOR_URL,
  DEAL_SERVER_PORT,
  DEAL_SERVER_URL,
  DEAL_WEB_PORT,
  DEAL_WEB_URL,
  DEV_WEB_PORT,
  DEV_WEB_URL,
  SERVER_PORT,
  SERVER_URL,
  WEB_PORT,
  WEB_URL,
} from './e2e/ports'
import { ACCOUNTS_SEED, GAME_SEED } from './e2e/seeds'
import { scaled } from './src/test-utils/loadFactor'

// Both servers are started here and are new for every run (in-memory store, built-in demo decks). Set E2E_REUSE=1 to
// keep servers that are already listening on the two ports, which saves the build while a spec is being written.
const reuseExistingServer = process.env.E2E_REUSE === '1'

// The servers pass for an idle seat at once. Their default wait of 0.25 to 0.7 s for each idle seat of a combat or
// response window (`MTG_DWELL_MS`) would take the full game from about 8 s to between 29 and 35 s of the 60 s a test has.
const NO_DWELL = '0'

// With `E2E_DATABASE_URL` set to an empty scratch database a second pair starts: a server on that database (accounts
// need Postgres) and a web preview in front of it, which `e2e/accounts.spec.ts` uses. They start after the first
// pair, so the preview finds the build the first one made. Without it nothing here touches a database.
const accountServers: Extract<PlaywrightTestConfig['webServer'], unknown[]> =
  ACCOUNTS_DATABASE_URL === undefined
    ? []
    : [
        {
          command: 'cargo run --quiet -p mtg-server',
          cwd: '..',
          env: {
            MTG_BIND: `127.0.0.1:${ACCOUNTS_SERVER_PORT}`,
            RUST_LOG: 'warn',
            DATABASE_URL: ACCOUNTS_DATABASE_URL,
            MTG_DWELL_MS: NO_DWELL,
            MTG_SEED: ACCOUNTS_SEED,
            // Serves the boss's concession `delves.spec.ts` uses to end a fight; a production server never sets it.
            MTG_TEST_HOOKS: '1',
            // Every spec registers its accounts from 127.0.0.1, so a full run passes the 10 an address may make in
            // 15 minutes; a production server keeps that limit (`pg_accounts.rs`).
            MTG_REGISTER_PER_IP: '10000',
          },
          url: `${ACCOUNTS_SERVER_URL}/healthz`,
          reuseExistingServer,
          gracefulShutdown: { signal: 'SIGTERM' as const, timeout: 5_000 },
          timeout: 600_000,
        },
        {
          command: `pnpm exec vite preview --host 127.0.0.1 --port ${ACCOUNTS_WEB_PORT} --strictPort`,
          env: { MTG_SERVER_URL: ACCOUNTS_SERVER_URL },
          url: ACCOUNTS_WEB_URL,
          reuseExistingServer,
          timeout: 60_000,
        },
      ]

// `E2E_DEAL=1` starts the dev table server and a dev web in front of it, which deals the flows of `e2e/dev-flows.spec.ts`.
const dealServers: typeof accountServers = DEAL
  ? [
      {
        command: 'cargo run --quiet -p mtg-server --example dev_table',
        cwd: '..',
        env: {
          MTG_BIND: `127.0.0.1:${DEAL_SERVER_PORT}`,
          MTG_DEV_TABLE_BIND: `127.0.0.1:${DEAL_DOOR_PORT}`,
          RUST_LOG: 'warn',
          DATABASE_URL: '',
          MTG_DWELL_MS: NO_DWELL,
          MTG_SEED: GAME_SEED,
          // A game of every flow, and those of a second try.
          MTG_MAX_GAMES: '400',
        },
        url: `${DEAL_DOOR_URL}/dev-table/flows`,
        reuseExistingServer,
        gracefulShutdown: { signal: 'SIGTERM' as const, timeout: 5_000 },
        timeout: 600_000,
      },
      {
        command: `pnpm exec vite --host 127.0.0.1 --port ${DEAL_WEB_PORT} --strictPort`,
        env: { MTG_SERVER_URL: DEAL_SERVER_URL, MTG_DEV_TABLE_URL: DEAL_DOOR_URL },
        url: DEAL_WEB_URL,
        reuseExistingServer,
        timeout: 60_000,
      },
    ]
  : []

export default defineConfig({
  testDir: './e2e',
  // A busy machine opens a page of the dev server slowly: the limits stretch by its load, as those of the unit tests do.
  timeout: scaled(60_000),
  expect: { timeout: scaled(5_000) },
  workers: 1,
  reporter: [['list']],
  // A failed test keeps its trace (`test-results/<test>/trace.zip`, `pnpm exec playwright show-trace`), so a flake that
  // does not come back in solo runs can still be named.
  outputDir: 'test-results',
  use: {
    trace: 'retain-on-failure',
    baseURL: WEB_URL,
    viewport: { width: 1600, height: 1000 },
    actionTimeout: scaled(15_000),
    // NixOS cannot run the browser Playwright downloads; docs/web.md says which chromium to point this at.
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
  webServer: [
    {
      command: 'cargo run --quiet -p mtg-server',
      cwd: '..',
      // An empty DATABASE_URL beats the default in .cargo/config.toml: the e2e server keeps its games in memory.
      env: {
        MTG_BIND: `127.0.0.1:${SERVER_PORT}`,
        RUST_LOG: 'warn',
        DATABASE_URL: '',
        MTG_DWELL_MS: NO_DWELL,
        MTG_SEED: GAME_SEED,
        // The practice bot answers at once, so a lesson's walk waits on no beat.
        MTG_TUTORIAL_BEAT_MS: '0',
        ...(ACTIVE_SECS === undefined
          ? {}
          : { MTG_ACTIVE_SECS: ACTIVE_SECS, MTG_EXTENSION_SECS: EXTENSION_SECS }),
      },
      url: `${SERVER_URL}/healthz`,
      reuseExistingServer,
      gracefulShutdown: { signal: 'SIGTERM', timeout: 5_000 },
      // A cold build of the workspace is slow; a warm one answers within a second.
      timeout: 600_000,
    },
    {
      // E2E_BUILT=1: `dist` is built already, as runs side by side share it (docs/testing.md).
      command: `${process.env['E2E_BUILT'] === '1' ? '' : 'pnpm build && '}pnpm exec vite preview --host 127.0.0.1 --port ${WEB_PORT} --strictPort`,
      // The preview server keeps the browser's Host header when it proxies /api and /ws to this server.
      env: { MTG_SERVER_URL: SERVER_URL },
      url: WEB_URL,
      reuseExistingServer,
      timeout: 180_000,
    },
    {
      // The dev server serves `/dev/table`, which a production build leaves out (`fit.spec.ts`).
      command: `pnpm exec vite --host 127.0.0.1 --port ${DEV_WEB_PORT} --strictPort`,
      env: { MTG_SERVER_URL: SERVER_URL },
      url: DEV_WEB_URL,
      reuseExistingServer,
      timeout: 60_000,
    },
    ...accountServers,
    ...dealServers,
  ],
})
