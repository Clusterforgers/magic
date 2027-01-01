import { Crown, Swords } from 'lucide-react'
import { useMemo } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { ObjectId, ObjectView, PlayerId, PlayerView } from '@/protocol/generated'
import {
  briefName,
  damageFraction,
  damageLevel,
  damageWords,
  shortName,
  taxChip,
  taxWords,
} from './commander'
import type { DamageLevel } from './commander'
import { CHIP, LEVEL_TONE } from './PodParts'
import type { ChipDensity } from './PodParts'
import { playerOf } from './selectors'
import { SymbolText } from './SymbolText'
import { WordsMark } from './WordsMark'

type Objects = Readonly<Record<ObjectId, ObjectView>>

/** One chip of a commander: its text, its spoken words and, for damage, how close it is to lethal. */
export interface CommanderChip {
  key: number
  text: string
  /** The figure alone, for a corner with no room for a name: "+4" for tax, "14/21" for damage. */
  figure: string
  /** The commander's name as a chip writes it: "Meren". */
  name: string
  /** The short form a narrow line pod writes: "+4", "Tymna 6/21". */
  brief: string
  words: string
  level?: DamageLevel
}

const SHAPE: Record<ChipDensity, string> = {
  panel: cn(CHIP, 'justify-start px-1.5'),
  line: cn(CHIP, 'gap-0.5 px-1'),
  tile: 'inline-flex shrink-0 items-center gap-0.5 rounded px-0.5 text-xs font-medium',
}

/** The tax chips of a seat: one per commander that was cast or carries tax, named after it when the seat has two. */
export function taxChips(player: PlayerView | undefined, objects: Objects): CommanderChip[] {
  const commanders = player?.commanders ?? []
  return commanders.flatMap((commander): CommanderChip[] => {
    const text = taxChip(commander)
    if (text === null) return []
    const name = objects[commander.object]?.name ?? 'Commander'
    const figure = commander.tax > 0 ? `+${commander.tax}` : `${commander.casts}×`
    return [
      {
        key: commander.object,
        text: commanders.length > 1 ? `${shortName(name)} · ${text}` : text,
        figure,
        name: briefName(name),
        brief: commanders.length > 1 ? `${briefName(name)} ${figure}` : figure,
        words: taxWords(name, commander),
      },
    ]
  })
}

/**
 * The commander damage chips of the seat that took it: "Atraxa 14/21", one per commander, highest first, named by the
 * server wherever the commander is (a hand or a library too).
 */
export function damageChips(player: PlayerView | undefined, objects: Objects): CommanderChip[] {
  const lethal = player?.commander_lethal
  return [...(player?.commander_damage ?? [])]
    .sort((a, b) => b.damage - a.damage || a.commander - b.commander)
    .map((entry): CommanderChip => {
      const name = entry.name || (objects[entry.commander]?.name ?? 'A commander')
      return {
        key: entry.commander,
        text: `${shortName(name)} ${damageFraction(entry.damage, lethal)}`,
        figure: damageFraction(entry.damage, lethal),
        name: briefName(name),
        brief: `${briefName(name)} ${damageFraction(entry.damage, lethal)}`,
        words: damageWords(name, entry.damage, lethal),
        level: damageLevel(entry.damage, lethal),
      }
    })
}

/** The tax and damage chips of a seat, worked out again only when its view or the objects change. */
export function useCommanderChips(seat: PlayerId): { tax: CommanderChip[]; damage: CommanderChip[] } {
  const player = usePlay((state) => playerOf(state, seat))
  const objects = usePlay((state) => state.objectsById)
  return useMemo(
    () => ({ tax: taxChips(player, objects), damage: damageChips(player, objects) }),
    [player, objects],
  )
}

/** The damage chips that warn: the commanders close to killing the seat. */
export function nearLethal(chips: readonly CommanderChip[]): CommanderChip[] {
  return chips.filter((chip) => chip.level !== undefined && chip.level !== 'plain')
}

interface ChipsProps {
  chips: readonly CommanderChip[]
  density: ChipDensity
  className?: string
  /** Write the figure alone ("14/21"); the name stays in the chip's spoken name and tooltip. */
  compact?: boolean
  /** A line pod: the chip never shrinks and writes its short form (`CommanderChip.brief`) in a pod under 28 rem. */
  brief?: boolean
  /** In a crowded row the figure stands without the name, for a seat that something else may kill too. */
  terse?: boolean
}

/** The words of a chip that has a short form: both are drawn and the pod's width shows one. */
const FULL = 'tabular-nums @max-md:hidden'
const BRIEF = 'hidden tabular-nums @max-md:inline'

/** Tax chips, each an image named in words ("Atraxa: cast 2 times from the command zone, tax 4 mana"). */
export function TaxChips({ chips, density, className, compact = false, brief = false }: ChipsProps) {
  return chips.map((chip) => (
    <span
      key={chip.key}
      role="img"
      aria-label={chip.words}
      title={chip.words}
      data-slot="commander-tax"
      data-give="1"
      className={cn(
        SHAPE[density],
        density !== 'tile' && 'bg-muted',
        brief ? 'shrink-0' : 'min-w-0 max-w-full',
        'text-muted-foreground',
        className,
      )}
    >
      <Crown aria-hidden="true" className="size-3.5 shrink-0" />
      <span aria-hidden="true" className={brief ? FULL : 'min-w-0 truncate tabular-nums'}>
        {compact ? chip.figure : <SymbolText text={chip.text} />}
      </span>
      {brief ? (
        <span aria-hidden="true" data-slot="chip-brief" className={BRIEF}>
          {chip.brief}
        </span>
      ) : null}
    </span>
  ))
}

/** Commander damage chips, toned by how close each is to lethal and named in words. */
export function DamageChips({
  chips,
  density,
  className,
  compact = false,
  brief = false,
  terse = false,
}: ChipsProps) {
  return chips.map((chip) => {
    const level = chip.level ?? 'plain'
    return (
      <WordsMark
        key={chip.key}
        words={[chip.words]}
        title="Commander damage"
        // What the chip shows comes first, so it can be called by it.
        name={density === 'tile' ? chip.words : `${chip.name} ${chip.figure}: ${chip.words}`}
        slot="commander-damage"
        // One hit from the end, it is the last chip of its row to give way.
        data={{
          'data-level': level,
          'data-give': level === 'danger' ? '-2' : undefined,
          'data-terse': terse ? '' : undefined,
        }}
        plain={density === 'tile'}
        className={cn(
          SHAPE[density],
          // A figure alone is whole or not there (`PodRow` counts it); only a commander's name gives way.
          brief || compact ? 'shrink-0' : 'min-w-0 max-w-full',
          LEVEL_TONE[level],
          level !== 'plain' && 'font-semibold',
          className,
        )}
      >
        <Swords aria-hidden="true" className="size-3.5 shrink-0" />
        {/* A long name gives way, never the figure; in the list of a pod it is whole (`data-words`, `podRow.css`). */}
        {compact ? null : (
          // On a tile that a phone's strip makes narrow the figure stands alone, so what may kill the seat is never counted away.
          <span
            aria-hidden="true"
            data-words=""
            className={cn('min-w-0 truncate', density === 'tile' && '@max-[9.5rem]/tile:hidden')}
          >
            {chip.name}{' '}
          </span>
        )}
        <span aria-hidden="true" className="shrink-0 tabular-nums">
          {chip.figure}
        </span>
      </WordsMark>
    )
  })
}
