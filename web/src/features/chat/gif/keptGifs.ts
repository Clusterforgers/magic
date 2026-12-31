/**
 * The GIFs somebody finds again (docs/chat.md, GIFs): favourites, which an account keeps on the server and a guest in
 * this browser, and the ones last used, which stay in this browser and are kept apart for each account.
 */
import { useEffect } from 'react'
import { useStore } from 'zustand'
import { createStore } from 'zustand/vanilla'
import { useAuth } from '@/features/auth/context'
import { DeckError } from '@/net/decks'
import { favouriteGifsApi } from './favouriteGifsApi'
import type { FavouriteGif } from '@/protocol/generated'
import { gifName } from './gifName'
import { readKept } from './media'

/** How many of the last used stay. */
export const MOST_USED = 12

/** The most favourites (`MAX_FAVOURITE_GIFS` of the server); a guest has the same. */
export const MOST_FAVOURITES = 200

/** How long the account's list counts as fresh when the picker opens, in ms: another device may have added to it. */
const FRESH_MS = 60_000

/** Whose GIFs: the id of an account, or null for a guest. */
type Owner = string | null

/** What is known of the reader's GIFs. */
export interface KeptGifs {
  /** Whose they are; undefined until somebody asked. */
  owner: Owner | undefined
  /** The favourites, the newest first. */
  favourites: readonly FavouriteGif[]
  /** `loading` until the account's list has come once; `failed` when it could not be had. */
  status: 'loading' | 'ready' | 'failed'
  /** The last used, the newest first. */
  used: readonly FavouriteGif[]
  /** Why the last change was not kept, in a sentence, or null. */
  problem: string | null
}

const NONE: KeptGifs = { owner: undefined, favourites: [], status: 'loading', used: [], problem: null }

/** The reader's GIFs; `openKept` fills it. */
export const keptGifs = createStore<KeptGifs>(() => NONE)

/** The key of the browser's storage for `owner`. */
export const keptKey = (owner: Owner): string => `mtg.gifs.${owner ?? 'guest'}`

interface Stored {
  favourites: FavouriteGif[]
  used: FavouriteGif[]
}

// What a browser that keeps nothing holds for this page.
const unkept = new Map<string, Stored>()

function readStored(owner: Owner): Stored {
  const key = keptKey(owner)
  try {
    const kept = JSON.parse(window.localStorage.getItem(key) ?? '{}') as Partial<
      Record<keyof Stored, unknown>
    >
    const gifs = (value: unknown): FavouriteGif[] =>
      Array.isArray(value) ? value.map(readKept).filter((gif) => gif !== null) : []
    return unkept.get(key) ?? { favourites: gifs(kept?.favourites), used: gifs(kept?.used) }
  } catch {
    return unkept.get(key) ?? { favourites: [], used: [] }
  }
}

/** Changes what this browser holds for `owner`, starting from what another tab may have written. */
function changeStored(owner: Owner, change: (was: Stored) => Partial<Stored>): Stored {
  const was = readStored(owner)
  const next = { ...was, ...change(was) }
  try {
    window.localStorage.setItem(keptKey(owner), JSON.stringify(owner === null ? next : { used: next.used }))
  } catch {
    unkept.set(keptKey(owner), next)
  }
  return next
}

const without = (gifs: readonly FavouriteGif[], id: string): FavouriteGif[] =>
  gifs.filter(({ gif }) => gif.id !== id)

let asked = 0
// The changes on their way: they reach the server in the order they were made, and no list read meanwhile counts.
let changes: Promise<unknown> = Promise.resolve()
let pending = 0

/** Makes the GIFs of `owner` known: at once from this browser, for an account also from the server. */
export function openKept(owner: Owner): void {
  const state = keptGifs.getState()
  const stored = readStored(owner)
  const same = state.owner === owner
  if (owner === null) {
    keptGifs.setState({ ...stored, owner, status: 'ready', ...(same ? {} : { problem: null }) })
    return
  }
  keptGifs.setState(same ? { used: stored.used } : { ...NONE, owner, used: stored.used })
  if (same && state.status !== 'failed' && Date.now() - asked < FRESH_MS) return
  asked = Date.now()
  favouriteGifsApi.list().then(
    (favourites) => {
      if (keptGifs.getState().owner !== owner) return
      if (pending === 0) keptGifs.setState({ favourites, status: 'ready' })
      else
        void changes.then(() => {
          asked = 0
          if (keptGifs.getState().owner === owner) openKept(owner)
        })
    },
    () => {
      if (keptGifs.getState().owner === owner && keptGifs.getState().status === 'loading')
        keptGifs.setState({ status: 'failed' })
    },
  )
}

/** How long a reason stays, in ms. */
const TOLD_MS = 6000

function tell(problem: string): void {
  keptGifs.setState({ problem })
  setTimeout(() => {
    if (keptGifs.getState().problem === problem) keptGifs.setState({ problem: null })
  }, TOLD_MS)
}

const FULL = `You keep ${MOST_FAVOURITES} GIFs, the most there can be. Take one away first.`

function problemWords(error: unknown, name: string, keeping: boolean): string {
  const code = error instanceof DeckError ? error.code : null
  if (code === 'gif_limit') return FULL
  const what = `${name} was not ${keeping ? 'kept' : 'taken away'}.`
  if (code === 'rate_limited') return `${what} That were many changes: wait a moment.`
  if (code === 'unauthenticated') return `${what} Sign in again to change your favourites.`
  return `${what} The server cannot be reached now.`
}

/** Makes `kept` a favourite, or takes it back when it is one. */
export function toggleFavourite(kept: FavouriteGif): void {
  const { owner, favourites } = keptGifs.getState()
  if (owner === undefined) return
  const { id } = kept.gif
  const place = favourites.findIndex(({ gif }) => gif.id === id)
  const keeping = place < 0
  if (keeping && favourites.length >= MOST_FAVOURITES) {
    tell(FULL)
    return
  }
  const turned = (was: readonly FavouriteGif[]): FavouriteGif[] =>
    keeping ? [kept, ...without(was, id)] : without(was, id)
  if (owner === null) {
    const { favourites: now } = changeStored(owner, (was) => ({ favourites: turned(was.favourites) }))
    keptGifs.setState({ favourites: now, problem: null })
    return
  }
  keptGifs.setState({ favourites: turned(favourites), problem: null })
  pending += 1
  changes = changes
    .then(() => (keeping ? favouriteGifsApi.keep(kept) : favouriteGifsApi.takeAway(id)))
    .catch((error: unknown) => {
      const state = keptGifs.getState()
      if (state.owner !== owner) return
      const back = without(state.favourites, id)
      if (!keeping) back.splice(place, 0, kept)
      keptGifs.setState({ favourites: back })
      tell(problemWords(error, gifName(kept.gif), keeping))
    })
    .finally(() => {
      pending -= 1
    })
}

/** Remembers that `kept` was sent. */
export function noteUsed(kept: FavouriteGif): void {
  const { owner } = keptGifs.getState()
  if (owner === undefined) return
  const { used } = changeStored(owner, (was) => ({
    used: [kept, ...without(was.used, kept.gif.id)].slice(0, MOST_USED),
  }))
  keptGifs.setState({ used })
}

/** Forgets that the GIF `id` was used. */
export function forgetUsed(id: string): void {
  const { owner } = keptGifs.getState()
  if (owner === undefined) return
  keptGifs.setState({ used: changeStored(owner, (was) => ({ used: without(was.used, id) })).used })
}

/** Forgets everything known, for a test. */
export function resetKept(): void {
  asked = 0
  unkept.clear()
  keptGifs.setState(NONE, true)
}

/**
 * Opens the GIFs of whoever is signed in, once it is known who that is; without `fresh` what is known already is
 * enough.
 */
export function useOpenKept(fresh = true): void {
  const owner = useAuth(({ status, user }) =>
    status === 'loading' ? undefined : status === 'signed-in' ? (user?.id ?? null) : null,
  )
  useEffect(() => {
    if (owner !== undefined && (fresh || keptGifs.getState().owner !== owner)) openKept(owner)
  }, [owner, fresh])
}

/** Whether the GIF `id` is a favourite. */
export const useIsFavourite = (id: string): boolean =>
  useStore(keptGifs, ({ favourites }) => favourites.some(({ gif }) => gif.id === id))

/** Why the last change was not kept, or null. */
export const useKeptProblem = (): string | null => useStore(keptGifs, ({ problem }) => problem)
