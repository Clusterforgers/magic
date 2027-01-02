/**
 * The printed faces of the cards on the battlefield, read once per card from `GET /api/cards/{oracle_id}` and shared
 * by every copy, so a picture can show where power, toughness or loyalty moved away from the printed value and name
 * the front of a card that shows its back.
 */
import { useMemo, useSyncExternalStore } from 'react'
import { cardsApi } from '@/net/cards'
import type { CardDetail, ObjectView } from '@/protocol/generated'
import { showsBackFace } from './cardModel'
import type { Printed, PrintedStats } from './overlay'

/** Reads one card's detail; the cards API by default. */
export type DetailFetcher = (oracleId: string) => Promise<CardDetail>

/** One printed face: its stats and its name. */
type PrintedFace = PrintedStats & { name: string }

/** What is known of a card: its faces, or how far the read of it is. */
type Entry = readonly PrintedFace[] | 'loading' | 'unavailable'

/** How long a card whose read failed waits until the next one, in ms. */
export const RETRY_MS = 30_000

let fetcher: DetailFetcher = (id) => cardsApi.get(id)
const known = new Map<string, Entry>()
const listeners = new Set<() => void>()
let version = 0

/** Replaces the fetcher and forgets what was read (tests, the dev table). */
export function setDetailFetcher(next: DetailFetcher): void {
  fetcher = next
  known.clear()
}

function ask(oracleId: string): void {
  known.set(oracleId, 'loading')
  const settle = (value: readonly PrintedFace[] | 'unavailable'): void => {
    known.set(oracleId, value)
    version += 1
    for (const listener of listeners) listener()
  }
  fetcher(oracleId).then(
    (detail) =>
      settle(
        detail.faces.map(({ name, power, toughness, loyalty, defense }) => ({
          name,
          power,
          toughness,
          loyalty,
          defense,
        })),
      ),
    () => {
      settle('unavailable')
      // One lost request is not the last word on a card: whoever still shows it then asks again.
      setTimeout(() => {
        if (known.get(oracleId) !== 'unavailable') return
        known.delete(oracleId)
        version += 1
        for (const listener of listeners) listener()
      }, RETRY_MS)
    },
  )
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

const snapshot = (): number => version

/** What is known of one card; a part that reads it redraws for that card alone, not for every card that arrives. */
function useEntry(oracleId: string | undefined): Entry | undefined {
  const read = (): Entry | undefined => (oracleId === undefined ? undefined : known.get(oracleId))
  const entry = useSyncExternalStore(subscribe, read, read)
  if (oracleId === undefined || entry !== undefined) return entry
  ask(oracleId)
  return 'loading'
}

/** The printed stats of the face a permanent shows; 'none' off the battlefield and for an object with no card. */
export function usePrinted(object: ObjectView): Printed {
  const oracleId = object.zone === 'Battlefield' ? object.identity?.oracle_id : undefined
  const entry = useEntry(oracleId)
  if (entry === undefined) return 'none'
  if (entry === 'loading' || entry === 'unavailable') return entry
  return entry[object.face ?? 0] ?? entry[0] ?? 'unavailable'
}

/** The names of the faces of a Room (its two doors), in the order of the card; undefined for any other object, and while unknown. */
export function useDoorFaces(object: ObjectView | undefined): readonly string[] | undefined {
  const entry = useEntry(object?.permanent?.doors === undefined ? undefined : object.identity?.oracle_id)
  return useMemo(
    () =>
      entry === undefined || entry === 'loading' || entry === 'unavailable'
        ? undefined
        : entry.map((face) => face.name),
    [entry],
  )
}

/** A number that changes whenever a printed face arrives, so a reader of `knownDoorFaces` redraws. */
export function usePrintedVersion(): number {
  return useSyncExternalStore(subscribe, snapshot, snapshot)
}

/** The names of the faces of a Room as far as they are known now; asks for them once when not yet requested. */
export function knownDoorFaces(object: ObjectView): readonly string[] | undefined {
  const id = object.identity?.oracle_id
  let entry = id === undefined ? undefined : known.get(id)
  if (id !== undefined && entry === undefined) {
    ask(id)
    entry = 'loading'
  }
  return entry === undefined || entry === 'loading' || entry === 'unavailable'
    ? undefined
    : entry.map((face) => face.name)
}

/** The name of the front face of a card a permanent shows as its back face; undefined for any other, and while unknown. */
export function useFrontFaceName(object: ObjectView | undefined): string | undefined {
  const entry = useEntry(
    object === undefined || !showsBackFace(object) ? undefined : object.identity?.oracle_id,
  )
  return entry === undefined || entry === 'loading' || entry === 'unavailable' ? undefined : entry[0]?.name
}
