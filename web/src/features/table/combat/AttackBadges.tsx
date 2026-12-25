import { Swords } from 'lucide-react'
import type { CSSProperties } from 'react'
import { useContext } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { PlayerId } from '@/protocol/generated'
import { useSeatNamer } from '../names'
import { seatHue } from '../podFigures'
import { ATTACK_BADGES_BY_DEFAULT, TableOptionsContext } from '../tableOptions'
import { useSeatAttacks } from './attacked'
import type { AttackGroup } from './plan'

/** What a badge says to a screen reader and in its tooltip: "Bo attacks you with 3 creatures: Grizzly Bears, …". */
export function attackWords(group: AttackGroup, from: string, names: readonly string[], at?: string): string {
  const count = group.attackers.length
  const what = `${count} creature${count === 1 ? '' : 's'}`
  const verb = group.pending ? 'would attack' : 'attacks'
  return `${from} ${verb}${at === undefined ? '' : ` ${at}`} with ${what}: ${names.join(', ')}`
}

/** The look of a badge, in the hue of the seat that attacks. */
const BADGE = cn(
  'inline-flex h-6 min-w-6 shrink-0 items-center justify-center gap-1 rounded-full border-2 bg-background px-1.5 text-xs font-semibold tabular-nums',
  'border-[oklch(0.6_0.14_var(--seat-hue,78))] text-[oklch(0.42_0.12_var(--seat-hue,78))] dark:border-[oklch(0.74_0.13_var(--seat-hue,78))] dark:text-[oklch(0.88_0.09_var(--seat-hue,78))]',
)

/**
 * The attacks at a seat as badges on its pod or tile, one per attacking seat in that seat's colour ("⚔ 3", the next "2"), dashed
 * while the attack is still being chosen. They stand in for lines that would cross the table from a board to a pod
 * (boss mode draws the lines as well); nothing is drawn while nobody attacks the seat. On the viewer's own pod they
 * name "you" for a screen reader. `merged` counts all of them in one badge, for a pod whose name would lose its letters.
 */
export function AttackBadges({ seat, merged = false }: { seat: PlayerId; merged?: boolean }) {
  const on = useContext(TableOptionsContext).attackBadges ?? ATTACK_BADGES_BY_DEFAULT
  return on ? <Badges seat={seat} merged={merged} /> : null
}

function Badges({ seat, merged }: { seat: PlayerId; merged: boolean }) {
  const { groups, cardName } = useSeatAttacks(seat)
  const name = useSeatNamer()
  const viewer = usePlay((state) => (state.view?.spectator === true ? null : state.seat))
  if (groups.length === 0) return null
  // On another seat's pod the badge needs no defender; on the viewer's own it says who is attacked.
  const at = seat === viewer ? 'you' : undefined
  const wordsOf = (group: AttackGroup): string =>
    attackWords(
      group,
      group.from === undefined ? 'A player' : name(group.from),
      group.attackers.map(cardName),
      at,
    )
  const [lead] = groups
  if (merged && lead !== undefined && groups.length > 1) {
    const words = groups.map(wordsOf).join('. ')
    return (
      <span
        data-slot="attack-badge"
        data-pending={groups.every((group) => group.pending) || undefined}
        role="img"
        aria-label={words}
        title={words}
        // Several seats have no one hue: the badge keeps the neutral one, not that of the pod around it.
        style={{ '--seat-hue': 78 } as CSSProperties}
        className={cn(BADGE, groups.every((group) => group.pending) && 'border-dashed')}
      >
        <Swords aria-hidden="true" className="size-3.5" />
        {groups.reduce((sum, group) => sum + group.attackers.length, 0)}
      </span>
    )
  }
  return (
    <>
      {groups.map((group, place) => {
        const words = wordsOf(group)
        return (
          <span
            key={`${group.from ?? 'unknown'}:${group.pending}`}
            data-slot="attack-badge"
            data-from={group.from}
            data-pending={group.pending || undefined}
            role="img"
            aria-label={words}
            title={words}
            style={
              group.from === undefined ? undefined : ({ '--seat-hue': seatHue(group.from) } as CSSProperties)
            }
            className={cn(BADGE, group.pending && 'border-dashed')}
          >
            {/* The swords stand once: the badges beside the first are further attackers, and the name keeps its room. */}
            {place === 0 ? <Swords aria-hidden="true" className="size-3.5" /> : null}
            {group.attackers.length}
          </span>
        )
      })}
    </>
  )
}
