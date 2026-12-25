/** The admin of a spec that registers its own accounts. */
import { execFileSync } from 'node:child_process'
import { ACCOUNTS_DATABASE_URL } from './ports'

/**
 * Marks an account as the admin in the scratch database. The server sets the flag only at start, from
 * `MTG_ADMIN_USERNAME`, and the account has to exist by then; a spec that registers its own admin sets the flag the
 * way the server does. Uses `psql`, or the one in the local `magic-db-1` container when the host has none.
 */
export function makeAdmin(username: string): void {
  const url = new URL(ACCOUNTS_DATABASE_URL ?? '')
  const sql = `update users set is_admin = true where username = '${username}'`
  try {
    execFileSync('psql', [url.href, '-c', sql], { stdio: 'pipe' })
  } catch {
    const database = url.pathname.slice(1)
    execFileSync('docker', ['exec', 'magic-db-1', 'psql', '-U', url.username, '-d', database, '-c', sql], {
      stdio: 'pipe',
    })
  }
}
