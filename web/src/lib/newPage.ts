/**
 * A page opened before a release: the parts of its code that load later are gone from the server, which serves a newer
 * page. A load that fails asks which page is served (`comeThrough`); a newer one is taken by itself as soon as nothing
 * is half done here (`holdPage`), so no answer is lost. A connection that is gone is waited for.
 */
import { useSyncExternalStore } from 'react'

/** What the server says about the page this tab runs. */
export type Served = 'same' | 'new' | 'unreachable'

/** The entry of a page: the module script the build names after its content. */
const ENTRY = /<script\b[^>]*\btype="module"[^>]*\bsrc="([^"]+)"/

/** How often a load is tried while the server still serves this very page. */
export const TRIES = 3
/** How long to wait before a load is tried again, and between two looks whether the page is free, in ms. */
export const RETRY_MS = 1500
/** A page taken anew does not take the same page again within this time, in ms. */
const AGAIN_MS = 30_000
/** The `sessionStorage` key of the page this tab took last. */
const TAKEN_KEY = 'magic.page.taken'

const pause = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms))

/** The entry in the text of a page, or null for a text that is none. */
export function entryOf(html: string): string | null {
  return ENTRY.exec(html)?.[1] ?? null
}

/** The entry this tab runs. */
function ownEntry(): string | null {
  return document.querySelector('script[type="module"][src]')?.getAttribute('src') ?? null
}

/** The entry of the page the server serves now; null when it cannot be read. */
async function servedEntry(): Promise<string | null> {
  try {
    const response = await fetch('/', { cache: 'no-store' })
    return response.ok ? entryOf(await response.text()) : null
  } catch {
    return null
  }
}

const holds = new Set<() => boolean>()

/** Keeps this page while `half` says something is half done on it; returns what ends that. */
export function holdPage(half: () => boolean): () => void {
  holds.add(half)
  return () => {
    holds.delete(half)
  }
}

/** Whether a line somebody typed waits in a field. */
function typed(): boolean {
  const fields = document.querySelectorAll<HTMLInputElement | HTMLTextAreaElement>(
    'textarea, input:not([type]), input[type="text"], input[type="search"]',
  )
  return [...fields].some((field) => !field.readOnly && !field.disabled && field.value.trim() !== '')
}

/** Whether something is half done on this page: an answer, a deck, a line in a field. */
export function pageHeld(): boolean {
  return typed() || [...holds].some((half) => half())
}

let waits = false
const watchers = new Set<() => void>()

function setWaits(value: boolean): void {
  if (waits === value) return
  waits = value
  for (const tell of watchers) tell()
}

/** Whether a newer page waits for something half done on this one. */
export function useNewPageWaits(): boolean {
  return useSyncExternalStore(
    (tell) => {
      watchers.add(tell)
      return () => watchers.delete(tell)
    },
    () => waits,
  )
}

/** The page this tab took last, and when. */
function lastTaken(): { entry: string; at: number } | null {
  try {
    const value: unknown = JSON.parse(window.sessionStorage.getItem(TAKEN_KEY) ?? 'null')
    if (typeof value !== 'object' || value === null || !('entry' in value) || !('at' in value)) return null
    return { entry: String(value.entry), at: Number(value.at) }
  } catch {
    return null
  }
}

let taking: Promise<void> | null = null

/** Loads the newer page once nothing is half done on this one. */
async function takePage(entry: string, reload: () => void): Promise<void> {
  while (pageHeld()) {
    setWaits(true)
    await pause(RETRY_MS / 3)
  }
  setWaits(false)
  try {
    window.sessionStorage.setItem(TAKEN_KEY, JSON.stringify({ entry, at: Date.now() }))
  } catch {
    // A blocked storage only loses the guard against taking a page twice.
  }
  reload()
}

/** Asks the server which page it serves; a newer one is taken as soon as this page is free. */
async function look(reload: () => void): Promise<Served> {
  const [own, served] = [ownEntry(), await servedEntry()]
  if (served === null) return 'unreachable'
  if (own === null || served === own) return 'same'
  const last = lastTaken()
  // Two servers of a release in progress may give the old page and the new one in turn.
  if (last !== null && last.entry === served && Date.now() - last.at < AGAIN_MS) return 'unreachable'
  taking ??= takePage(served, reload)
  return 'new'
}

/** Takes the newer page the server serves, once nothing is half done on this one; nothing when this is the newest. */
export async function takeNewerPage(reload: () => void = () => location.reload()): Promise<void> {
  await look(reload)
}

/**
 * What `load` brings, however long it takes: while the connection is gone it is tried again, and when the server
 * serves a newer page it stays open until that page is taken. It fails only when this very page lacks the code.
 */
export async function comeThrough<T>(
  load: () => Promise<T>,
  reload: () => void = () => location.reload(),
): Promise<T> {
  for (let failed = 1; ;) {
    try {
      return await load()
    } catch (error) {
      const served = await look(reload)
      if (served === 'new') return new Promise<T>(() => undefined)
      if (served === 'same') {
        if (failed >= TRIES) throw error
        failed += 1
      }
      await pause(RETRY_MS)
    }
  }
}
