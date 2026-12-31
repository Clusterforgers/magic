/** Where `pnpm e2e` puts its servers: away from the defaults (web 5173, server 8080) so a dev stack can run beside it. */
export const WEB_PORT = Number(process.env.E2E_WEB_PORT ?? 5301)
export const SERVER_PORT = Number(process.env.E2E_SERVER_PORT ?? 8301)

export const WEB_URL = `http://127.0.0.1:${WEB_PORT}`
export const SERVER_URL = `http://127.0.0.1:${SERVER_PORT}`

/**
 * A Vite dev server for the specs that look at `/dev/table`: that route is in development builds only, so the
 * preview of the production build cannot serve it. Beside the preview's port by default.
 */
export const DEV_WEB_PORT = Number(process.env.E2E_DEV_WEB_PORT ?? WEB_PORT + 1000)
export const DEV_WEB_URL = `http://127.0.0.1:${DEV_WEB_PORT}`

/**
 * An empty scratch Postgres database for the account spec, from `E2E_DATABASE_URL`. Only when it is set does the
 * config start a second server on it (the server migrates it on boot) and a second web preview in front of that;
 * without it `pnpm e2e` stays hermetic, with no database at all, and the account spec is skipped.
 */
export const ACCOUNTS_DATABASE_URL: string | undefined =
  process.env.E2E_DATABASE_URL === '' ? undefined : process.env.E2E_DATABASE_URL

/**
 * The clock of the active player's decisions, in seconds, from `E2E_ACTIVE_SECS`. Only when it is set does the main
 * server run that clock and a timer bank (`E2E_EXTENSION_SECS`, default 4 s); `bank.spec.ts` is skipped without it.
 */
export const ACTIVE_SECS: string | undefined = process.env.E2E_ACTIVE_SECS || undefined
export const EXTENSION_SECS: string = process.env.E2E_EXTENSION_SECS || '4'

/** The second pair of ports, used only with `E2E_DATABASE_URL`. */
export const ACCOUNTS_WEB_PORT = Number(process.env.E2E_ACCOUNTS_WEB_PORT ?? 5302)
export const ACCOUNTS_SERVER_PORT = Number(process.env.E2E_ACCOUNTS_SERVER_PORT ?? 8302)

export const ACCOUNTS_WEB_URL = `http://127.0.0.1:${ACCOUNTS_WEB_PORT}`
export const ACCOUNTS_SERVER_URL = `http://127.0.0.1:${ACCOUNTS_SERVER_PORT}`

/** Whether the dev table server runs too (`E2E_DEAL=1`), behind a dev web server of its own: `dev-flows.spec.ts` needs both. */
export const DEAL: boolean = process.env.E2E_DEAL === '1'
export const DEAL_SERVER_PORT = Number(process.env.E2E_DEAL_SERVER_PORT ?? 8303)
export const DEAL_DOOR_PORT = Number(process.env.E2E_DEAL_DOOR_PORT ?? 8399)
export const DEAL_WEB_PORT = Number(process.env.E2E_DEAL_WEB_PORT ?? 5303)

export const DEAL_SERVER_URL = `http://127.0.0.1:${DEAL_SERVER_PORT}`
export const DEAL_DOOR_URL = `http://127.0.0.1:${DEAL_DOOR_PORT}`
export const DEAL_WEB_URL = `http://127.0.0.1:${DEAL_WEB_PORT}`
