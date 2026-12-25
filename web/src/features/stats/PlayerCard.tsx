import { Link } from '@tanstack/react-router'
import { UserIcon } from 'lucide-react'
import { Pill } from '@/components/Pill'
import { ColourPips, CommanderArt } from '@/features/delves/CommanderArt'
import { gamesText } from '@/features/games/format'
import type { PlayerStats } from '@/protocol/generated'
import { mainDeck, target } from './model'
import type { Friend } from './model'
import { flavourOf } from './titles'
import type { Title } from './titles'
import { lettersOf } from './words'

/** The picture of a player: the commander they bring most, else a ground in their deck's colours. */
export function PlayerArt({ stats, className }: { stats: PlayerStats; className?: string }) {
  const deck = mainDeck(stats)
  const cards = (deck?.commanders ?? []).flatMap((card) =>
    card.oracle_id === undefined ? [] : [{ oracleId: card.oracle_id, name: card.name }],
  )
  return (
    <CommanderArt
      cards={cards}
      colours={lettersOf(deck?.colors ?? [])}
      icon={UserIcon}
      className={className}
    />
  )
}

/**
 * A player as a card of the game: name and colours, the picture of their commander, "Legendary Player — Token Hoarder"
 * with the number behind it, whom they hit hardest and a line from a real game. The whole card opens their page. On a
 * phone the picture is a strip, so that two friends fit the window.
 */
export function PlayerCard({ friend, title }: { friend: Friend; title: Title }) {
  const { user, you, stats } = friend
  const deck = mainDeck(stats)
  const prey = target(stats)
  const flavour = title.id === 'new' ? null : flavourOf(stats, title)
  return (
    <article
      data-slot="player-card"
      className="relative flex flex-col gap-1.5 rounded-xl border-4 border-card-back-edge bg-raised p-1.5 ring-1 ring-brass transition-colors duration-fast ease-out hover:bg-accent has-[a:focus-visible]:outline-2 has-[a:focus-visible]:outline-offset-2 has-[a:focus-visible]:outline-ring sm:gap-2 sm:p-2"
    >
      <header className="flex min-h-9 items-center gap-2 rounded-md border border-brass/60 bg-surface px-3 py-1">
        <h3 className="min-w-0 truncate font-display text-base font-bold">
          <Link
            to="/stats/$playerId"
            params={{ playerId: user }}
            className="outline-none after:absolute after:inset-0"
          >
            {user}
          </Link>
        </h3>
        {you ? <Pill>you</Pill> : null}
        <span className="ml-auto flex shrink-0">
          {deck === undefined ? null : <ColourPips colours={lettersOf(deck.colors)} />}
        </span>
      </header>
      <PlayerArt stats={stats} className="h-12 rounded-sm sm:h-28" />
      <p className="truncate rounded-md border border-brass/60 bg-surface px-3 py-1 text-sm font-semibold">
        <span className="font-normal text-muted-foreground">Legendary Player —</span> {title.title}
      </p>
      <div className="flex flex-1 flex-col gap-1.5 rounded-sm bg-surface px-3 py-2 text-sm">
        <p className="text-pretty">{title.why}</p>
        {flavour === null ? null : <p className="text-muted-foreground italic">{flavour}</p>}
        <p className="mt-auto flex flex-wrap justify-between gap-x-3 border-t pt-1.5 text-xs text-muted-foreground">
          <span>{prey === null ? null : `Hits ${prey.user} the hardest`}</span>
          <span>{gamesText(stats.games)}</span>
        </p>
      </div>
    </article>
  )
}
