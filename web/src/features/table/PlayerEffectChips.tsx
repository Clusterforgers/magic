/**
 * The effects on a seat on its pod: one chip per emblem and per rule in force on the player (can't lose, hexproof,
 * no maximum hand size), each an icon and a few words, with what it does on hover or a press. A tile names the
 * effect that hinders its seat most and counts the others with what else it has no room for.
 */
import {
  Award,
  Ban,
  Castle,
  Crown,
  DoorOpen,
  Eye,
  Ghost,
  Hand,
  Heart,
  Mountain,
  Shield,
  Sparkles,
} from 'lucide-react'
import type { ComponentProps } from 'react'
import type { LucideIcon } from 'lucide-react'
import { usePlay } from '@/features/game/gameContext'
import { cn } from '@/lib/utils'
import type { Color, ObjectId, PlayerView } from '@/protocol/generated'
import { costPips } from './cardModel'
import { Pip } from './ManaPips'
import { DENSITY } from './PodParts'
import type { ChipDensity } from './PodParts'
import { memo, useContext } from 'react'
import { BossBarContext } from './campaign/useBossAbilities'
import { BLESSING_KEY, designationFacts, seatEffects, tileEffects, withoutBossBar } from './playerEffects'
import type { EffectFacts, EffectIcon, EffectTone } from './playerEffects'
import { useStable } from './useStable'
import { usePreviewHandlers } from './usePreviewHandlers'
import { useSeatNamer } from './names'
import { WordsMark } from './WordsMark'

const ICON: Record<EffectIcon, LucideIcon> = {
  shield: Shield,
  ban: Ban,
  heart: Heart,
  eye: Eye,
  hand: Hand,
  land: Mountain,
  emblem: Award,
  keyword: Sparkles,
  spirit: Ghost,
  boss: Crown,
  city: Castle,
  dungeon: DoorOpen,
}

// The tone tints the icon only; the words on the chip say the effect, so the colour is never the only cue.
const TONE: Record<EffectTone, string> = {
  help: 'text-success',
  hinder: 'text-destructive',
  neutral: 'text-muted-foreground',
}

/** Each colour of a seat's costs with the one it stands for this round, as pips: "(R)→(G)". */
function DrawnColors({ colors }: { colors: readonly (readonly [Color, Color])[] }) {
  const pip = (color: Color) => costPips([{ Colored: color }])[0]
  return (
    <span aria-hidden="true" data-slot="drawn-colors" className="flex items-center gap-1.5">
      {colors.map(([from, to]) => {
        const [a, b] = [pip(from), pip(to)]
        return a === undefined || b === undefined ? null : (
          <span key={from} className="flex items-center gap-px">
            <Pip pip={a} sizeClass="size-4 text-xs" />
            <span className="text-xs text-muted-foreground">→</span>
            <Pip pip={b} sizeClass="size-4 text-xs" />
          </span>
        )
      })}
    </span>
  )
}

/** A chip's name aloud: the words on it first, then what it means. */
function spokenEffect({ label, detail }: EffectFacts): string {
  return detail.startsWith(label) ? detail : `${label}. ${detail}`
}

/**
 * An emblem's chip: a button whose hover or focus shows the emblem in the card preview, a relic of a Delves fight in
 * its frame, and whose press pins it there.
 */
function EmblemChip({
  effect,
  object,
  density,
  terse = false,
}: {
  effect: EffectFacts
  object: ObjectId
  density: Exclude<ChipDensity, 'tile'>
  terse?: boolean
}) {
  const Icon = ICON[effect.icon]
  const handlers = usePreviewHandlers(object)
  return (
    <button
      type="button"
      {...handlers}
      aria-label={spokenEffect(effect)}
      data-object-id={object}
      data-slot="player-effect"
      data-effect={effect.key}
      data-tone={effect.tone}
      data-terse={terse ? '' : undefined}
      className={cn(
        DENSITY[density].chip,
        'relative hit-area max-w-full min-w-6 shrink-0 px-1 text-foreground hover:brightness-110',
      )}
    >
      <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon, TONE[effect.tone])} />
      <span aria-hidden="true" data-words="" className="truncate">
        {effect.label}
      </span>
    </button>
  )
}

function EffectChip({
  effect,
  density,
  terse = false,
}: {
  effect: EffectFacts
  density: Exclude<ChipDensity, 'tile'>
  terse?: boolean
}) {
  if (effect.object !== undefined)
    return <EmblemChip effect={effect} object={effect.object} density={density} terse={terse} />
  const Icon = ICON[effect.icon]
  return (
    <WordsMark
      words={[effect.detail]}
      name={spokenEffect(effect)}
      title={effect.label}
      slot="player-effect"
      data={{
        'data-effect': effect.key,
        'data-tone': effect.tone,
        'data-terse': terse && effect.colors === undefined ? '' : undefined,
      }}
      className={cn(DENSITY[density].chip, 'shrink-0', 'max-w-full px-1 text-foreground')}
    >
      <Icon aria-hidden="true" className={cn('shrink-0', DENSITY[density].icon, TONE[effect.tone])} />
      {effect.colors === undefined ? (
        <span aria-hidden="true" data-words="" className="truncate">
          {effect.label}
        </span>
      ) : (
        <DrawnColors colors={effect.colors} />
      )}
    </WordsMark>
  )
}

/** The city's blessing in a word beside the seat's name: it lasts for the game, so it takes no room among the chips that change. */
export function BlessingMark({ player, owner }: { player: PlayerView; owner: string }) {
  const fact = designationFacts(player, owner).find((one) => one.key === BLESSING_KEY)
  return fact === undefined ? null : (
    <span className="flex shrink-0">
      <EffectChip effect={fact} density="line" />
    </span>
  )
}

/** The city's blessing in a tile's name row, where the row has room for the word; the tile's spoken name says it anyway. */
export function BlessingWord({ player }: { player: PlayerView }) {
  if (player.citys_blessing !== true) return null
  const Icon = ICON.city
  return (
    <span
      aria-hidden="true"
      data-slot="tile-blessing"
      className={cn(DENSITY.tile.chip, 'hidden shrink-0 text-xs @min-[13rem]/name:inline-flex')}
    >
      <Icon aria-hidden="true" className={cn('shrink-0', DENSITY.tile.icon, TONE.help)} />
      Blessing
    </span>
  )
}

/** Every effect on `player` but the city's blessing, which a pod says in its name row (`BlessingMark`); nothing while there is none. */
export const PlayerEffectChips = memo(function PlayerEffectChips({
  owner,
  player,
  density = 'line',
  terse = false,
  pickable = false,
}: {
  owner: string
  player: PlayerView
  density?: ChipDensity
  /** The seat of a tile can be picked now: a press on a relic picks it too. */
  pickable?: boolean
  /** A pod of two lines: where the row is full an effect stands as its sign, so what hinders is never the one left out. */
  terse?: boolean
}) {
  const namer = useSeatNamer()
  const barred = useContext(BossBarContext) && player.boss != null
  const effects = usePlay(
    useStable((state) => {
      const all = seatEffects(player, state.objectsById, owner, namer)
      return barred ? withoutBossBar(all) : all
    }),
  )
  if (effects.length === 0) return null
  if (density !== 'tile') {
    return effects
      .filter((effect) => effect.key !== BLESSING_KEY)
      .map((effect) => <EffectChip key={effect.key} effect={effect} density={density} terse={terse} />)
  }
  // A tile is one button: its marks are no controls of their own, and its name says every effect. The colours a hero's
  // costs stand for this round stay in sight as pips, since every cast hangs on them.
  const drawn = effects.find((effect) => effect.colors !== undefined)
  const [first, ...rest] = tileEffects(
    effects.filter((effect) => effect !== drawn && effect.key !== BLESSING_KEY),
  )
  return (
    <>
      {drawn?.colors === undefined ? null : (
        <span title={drawn.detail} className={DENSITY.tile.chip}>
          <DrawnColors colors={drawn.colors} />
        </span>
      )}
      {first === undefined ? null : <TileEffect effect={first} pickable={pickable} />}
      {rest.map((effect) => (
        <TileEffect key={effect.key} effect={effect} pickable={pickable} later />
      ))}
    </>
  )
})

interface TileEffectProps {
  effect: EffectFacts
  /** All but the first of a tile, the first of the row to give way. */
  later?: boolean
  /** The tile's seat can be picked now, so a press anywhere on it picks the seat. */
  pickable: boolean
}

/** One effect of a tile in its few words. A press on an emblem or a relic opens its card. */
function TileEffect({ effect, later, pickable }: TileEffectProps) {
  return effect.object === undefined || pickable ? (
    <TileEffectMark effect={effect} later={later} />
  ) : (
    <TileEmblem effect={effect} object={effect.object} later={later} />
  )
}

/** An emblem or relic of a tile: hover shows its card and a press pins it, while the rest of the tile shows the seat's board. */
function TileEmblem({ effect, object, later }: Omit<TileEffectProps, 'pickable'> & { object: ObjectId }) {
  const { onFocus: _focus, onBlur: _blur, ...handlers } = usePreviewHandlers(object)
  return (
    <TileEffectMark
      effect={effect}
      later={later}
      {...handlers}
      data-object-id={object}
      onClick={(event) => {
        event.stopPropagation()
        handlers.onClick(event)
      }}
    />
  )
}

function TileEffectMark({
  effect,
  later = false,
  ...mark
}: Omit<TileEffectProps, 'pickable'> & ComponentProps<'span'>) {
  const Icon = ICON[effect.icon]
  return (
    <span
      {...mark}
      role="img"
      aria-label={spokenEffect(effect)}
      title={effect.detail}
      data-slot="player-effect"
      data-effect={effect.key}
      data-give={later ? '2' : undefined}
      className={cn(DENSITY.tile.chip, 'text-foreground')}
    >
      <Icon aria-hidden="true" className={cn('shrink-0', DENSITY.tile.icon, TONE[effect.tone])} />
      <span aria-hidden="true">{effect.label}</span>
    </span>
  )
}
