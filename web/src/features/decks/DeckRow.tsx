import { Link } from '@tanstack/react-router'
import { PencilIcon, PlayIcon, Trash2Icon } from 'lucide-react'
import { memo } from 'react'
import { Button, buttonVariants } from '@/components/ui/button'
import { CardPicture, HoverPicture } from '@/features/cards/CardPicture'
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
 * One deck of the list: its name (a link to the builder), the marker beside it (an icon and a word, or "Changed since
 * the last check"), format, card count and age, a line that says what the state means for this deck, and the actions
 * Play and Edit, the rest in a menu. Memoised: a dialog opening over the list draws no row again.
 */
export const DeckRow = memo(function DeckRow({
  deck,
  api,
  now,
  onDelete,
  onPlay,
  groups,
  memberOf = NO_GROUPS,
  section = null,
  onToggleGroup,
  onNewGroup,
}: DeckRowProps) {
  // A drag needs a group to land on.
  const movable = groups !== undefined && groups.length > 0 && onToggleGroup !== undefined
  const note = checkNote(deck)
  const link = unvalidatedLink(deck.summary.counts)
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
      className="surface grid gap-2 p-3 [contain-intrinsic-size:auto_14rem] [content-visibility:auto] sm:grid-cols-[1fr_auto] sm:items-center sm:gap-3 sm:p-4"
    >
      <div className="grid min-w-0 gap-1">
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1">
          <p className="min-w-0 text-base font-semibold [overflow-wrap:anywhere]">
            <Link
              to="/decks/$deckId"
              params={{ deckId: deck.id }}
              className="underline-offset-4 hover:underline"
            >
              {deck.name}
            </Link>
          </p>
          <DeckMarker state={deck.state} />
          {deck.summary.legal ? null : (
            <LegalityPill label={notLegalText(deck.format, deck.summary.issues)} />
          )}
        </div>
        {deck.commanders.length === 0 ? null : (
          <ul aria-label="Commanders" data-slot="commanders" className="flex flex-wrap gap-x-4 gap-y-2 py-1">
            {deck.commanders.map((card) => (
              <li
                key={card.oracle_id}
                data-commander={card.oracle_id}
                className="flex min-w-0 items-center gap-2"
              >
                <HoverPicture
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
                <span data-slot="card-name" className="min-w-0 text-sm font-medium [overflow-wrap:anywhere]">
                  {card.name}
                </span>
              </li>
            ))}
          </ul>
        )}
        <p className="text-sm text-muted-foreground">
          {formatLabel(deck.format)} · {cardsText(deck.summary.counts.total)} · Saved{' '}
          <time dateTime={deck.updated_at} title={deck.updated_at}>
            {timeSince(deck.updated_at, now)}
          </time>
        </p>
        {note === null ? null : <p className="text-sm">{note}</p>}
        {deck.summary.to_read === 0 ? null : (
          <p className="text-sm">
            <ToRead count={deck.summary.to_read} target={{ deck: deck.id }} />
          </p>
        )}
        {hasUnvalidated(deck.summary.counts) ? (
          <Link
            to="/review"
            search={{ deck: deck.id }}
            aria-label={`${link} in ${deck.name}`}
            className="w-fit text-sm text-muted-foreground underline-offset-4 hover:underline"
          >
            {link}
          </Link>
        ) : null}
      </div>
      <div className="flex items-center gap-2">
        <Button
          type="button"
          size="sm"
          variant="row"
          aria-haspopup="dialog"
          aria-label={`Play ${deck.name}`}
          onClick={(event) => onPlay(deck, event.currentTarget)}
        >
          <PlayIcon aria-hidden="true" />
          Play
        </Button>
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
          onDelete={() => onDelete(deck)}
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
          className="max-sm:hidden"
          onClick={() => onDelete(deck)}
        >
          <Trash2Icon aria-hidden="true" />
        </Button>
      </div>
    </li>
  )
})
