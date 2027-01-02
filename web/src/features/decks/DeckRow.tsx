import { Link } from '@tanstack/react-router'
import { PencilIcon, Trash2Icon } from 'lucide-react'
import { memo, useState } from 'react'
import { Pill } from '@/components/Pill'
import { Button, buttonVariants } from '@/components/ui/button'
import { keptDecks } from '@/features/builder/keptDraft'
import { CardPicture, HoverPicture } from '@/features/cards/CardPicture'
import { PlayDeck } from '@/features/quickplay/PlayDeck'
import { timeSince } from '@/lib/timeSince'
import type { DecksApi } from '@/net/decks'
import type { DeckListItem } from '@/protocol/generated'
import { DeckMarker } from './DeckMarker'
import { DeckMenu } from './DeckMenu'
import type { GroupChoice } from './DeckMenu'
import { DECK_DRAG_FROM_TYPE, DECK_DRAG_TYPE } from './groups/drag'
import { UNGROUPED } from './groups/grouping'
import { LegalityPill } from './LegalityPill'
import { notLegalText } from './legality'
import { cardsText, checkNote, formatLabel, hasUnvalidated, unvalidatedLink } from './format'
import { ToRead } from './ToRead'

interface DeckRowProps {
  deck: DeckListItem
  api: DecksApi
  /** The time the ages are counted to, in milliseconds since the epoch. */
  now: number
  onDelete: (deck: DeckListItem) => void
  /** Starts a game with the deck; the button that asked takes the focus back. */
  onPlay: (deck: DeckListItem, opener: HTMLElement) => void
  /** Asks whom to play the deck against. */
  onChoose: (deck: DeckListItem, opener: HTMLElement) => void
  /** Whether Play starts without asking. */
  atOnce: boolean
  /** The deck's game is being made. */
  starting: boolean
  /** The account's groups; absent while they are unknown, and then the row offers no Groups menu. */
  groups?: readonly GroupChoice[]
  /** The ids of the groups the deck sits in. */
  memberOf?: readonly string[]
  /** The group whose section draws the row, or null in Ungrouped: where a drag starts. */
  section?: string | null
  /** The deck joins the group (`member`) or leaves it. */
  onToggleGroup?: (deck: DeckListItem, group: string, member: boolean) => void
  /** Asks for a new group the deck joins. */
  onNewGroup?: (deck: DeckListItem) => void
}

const NO_GROUPS: readonly string[] = []

/**
 * One deck of the list: its commanders' pictures, its name (a link to the builder), the marker beside it (an icon and a
 * word, or "Changed since the last check"), one line with the commanders, format, card count and age, one that says what
 * the state means for this deck where there is something to say, and the actions
 * Play, Edit and Delete, the rest in a menu. Memoised: a dialog opening over the list draws no row again.
 */
export const DeckRow = memo(function DeckRow({
  deck,
  api,
  now,
  onDelete,
  onPlay,
  onChoose,
  atOnce,
  starting,
  groups,
  memberOf = NO_GROUPS,
  section = null,
  onToggleGroup,
  onNewGroup,
}: DeckRowProps) {
  // A drag needs a group to land on.
  const movable = groups !== undefined && groups.length > 0 && onToggleGroup !== undefined
  const note = checkNote(deck)
  const [unsaved] = useState(() => keptDecks().has(deck.id))
  const link = unvalidatedLink(deck.summary.counts)
  const told = note !== null || deck.summary.to_read > 0 || hasUnvalidated(deck.summary.counts)
  return (
    <li
      data-deck={deck.id}
      data-state={deck.state}
      draggable={movable}
      onDragStart={
        movable
          ? (event) => {
              event.dataTransfer.setData(DECK_DRAG_TYPE, deck.id)
              event.dataTransfer.setData(DECK_DRAG_FROM_TYPE, section ?? UNGROUPED)
              event.dataTransfer.effectAllowed = 'copyMove'
            }
          : undefined
      }
      // A row out of view is neither laid out nor painted until it scrolls near; it keeps the height it last had.
      className="surface grid gap-2 p-3 [contain-intrinsic-size:auto_9rem] [content-visibility:auto] sm:grid-cols-[1fr_auto] sm:items-center sm:gap-3 sm:px-4 sm:[contain-intrinsic-size:auto_5rem]"
    >
      <div className="flex min-w-0 items-center gap-3">
        {deck.commanders.length === 0 ? null : (
          <div data-slot="commander-pictures" className="flex shrink-0 gap-1">
            {deck.commanders.map((card) => (
              <HoverPicture
                key={card.oracle_id}
                pin
                oracleId={card.oracle_id}
                name={card.name}
                info={{ typeLine: card.type_line }}
                className="shrink-0"
              >
                <CardPicture
                  oracleId={card.oracle_id}
                  name={card.name}
                  size="small"
                  alt=""
                  quiet
                  className="w-10"
                />
              </HoverPicture>
            ))}
          </div>
        )}
        <div className="grid min-w-0 gap-1">
          <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
            <p className="min-w-0 text-base font-semibold [overflow-wrap:anywhere]">
              <Link
                to="/decks/$deckId"
                params={{ deckId: deck.id }}
                // A finger gets 44 px of the row's own room around the one line of the name.
                className="relative underline-offset-4 hover:underline pointer-coarse:after:absolute pointer-coarse:after:inset-x-0 pointer-coarse:after:-inset-y-3"
              >
                {deck.name}
              </Link>
            </p>
            <DeckMarker state={deck.state} />
            {unsaved ? <Pill tone="warning">Unsaved changes</Pill> : null}
            {deck.summary.legal ? null : (
              <LegalityPill label={notLegalText(deck.format, deck.summary.issues)} />
            )}
          </div>
          <div className="flex flex-wrap gap-x-1 text-sm text-muted-foreground">
            {deck.commanders.length === 0 ? null : (
              <ul aria-label="Commanders" data-slot="commanders" className="flex flex-wrap gap-x-1">
                {deck.commanders.map((card) => (
                  <li key={card.oracle_id} data-commander={card.oracle_id} className="min-w-0">
                    <span
                      data-slot="card-name"
                      className="font-medium text-foreground [overflow-wrap:anywhere]"
                    >
                      {card.name}
                    </span>{' '}
                    <span aria-hidden="true" className="max-sm:hidden">
                      ·
                    </span>
                  </li>
                ))}
              </ul>
            )}
            <p>
              {formatLabel(deck.format)} · {cardsText(deck.summary.counts.total)} · Saved{' '}
              <time dateTime={deck.updated_at} title={deck.updated_at}>
                {timeSince(deck.updated_at, now)}
              </time>
            </p>
          </div>
          {told ? (
            <div className="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm">
              {note === null ? null : <p>{note}</p>}
              {deck.summary.to_read === 0 ? null : (
                <ToRead count={deck.summary.to_read} target={{ deck: deck.id }} />
              )}
              {hasUnvalidated(deck.summary.counts) ? (
                <Link
                  to="/review"
                  search={{ deck: deck.id }}
                  aria-label={`${link} in ${deck.name}`}
                  className="relative hit-area inline-flex min-h-6 w-fit items-center text-sm text-muted-foreground underline-offset-4 hover:underline"
                >
                  {link}
                </Link>
              ) : null}
            </div>
          ) : null}
        </div>
      </div>
      <div className="flex items-center gap-2">
        <PlayDeck
          name={deck.name}
          atOnce={atOnce}
          starting={starting}
          onStart={(from) => onPlay(deck, from)}
          onChoose={(from) => onChoose(deck, from)}
        />
        <Link
          to="/decks/$deckId"
          params={{ deckId: deck.id }}
          aria-label={`Edit ${deck.name}`}
          className={buttonVariants({ variant: 'outline', size: 'sm' })}
        >
          <PencilIcon aria-hidden="true" />
          Edit
        </Link>
        <DeckMenu
          deck={deck}
          api={api}
          grouping={
            groups !== undefined && onToggleGroup !== undefined && onNewGroup !== undefined
              ? {
                  groups,
                  memberOf,
                  onToggle: (group, member) => onToggleGroup(deck, group, member),
                  onNewGroup: () => onNewGroup(deck),
                }
              : undefined
          }
        />
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label={`Delete ${deck.name}`}
          onClick={() => onDelete(deck)}
        >
          <Trash2Icon aria-hidden="true" />
        </Button>
      </div>
    </li>
  )
})
