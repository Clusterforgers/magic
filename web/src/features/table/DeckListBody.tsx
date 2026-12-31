/** The body of a seat's deck list (`DeckListDialog`): its groups with their pictures, then the tokens it can make. */
import { EyeIcon } from 'lucide-react'
import { CardImage } from '@/features/cards/CardImage'
import { CardPicture, HoverPicture } from '@/features/cards/CardPicture'
import { cardImageUrl, missKeyOf } from '@/features/cards/images'
import { useImageChoice } from '@/features/cards/imageSetting'
import type { ListCard, SeatList, TokenPicture } from '@/protocol/generated'
import { listSections, seenWords, tokenLabel, tokenSource } from './deckLists'
import type { SeenOf } from './deckLists'

/** A group's cells: pictures 76 px wide side by side, wrapping within the group. */
const ROW = 'flex flex-wrap gap-2 *:w-[76px]'

const CHIP =
  'inline-flex items-center gap-0.5 rounded-md bg-background/90 px-1 text-xs font-semibold tabular-nums shadow-e1'

/**
 * One line: the picture (large on hover, pinned by a press) with its copies, or its name with Text only. An eye marks a
 * card everybody has seen this game, with how many of its copies.
 */
function Line({ card, seen }: { card: ListCard; seen: number }) {
  const images = useImageChoice()
  const copies = card.count > 1 ? `×${card.count}` : null
  const mark = seen === 0 ? null : seenWords(seen, card.count)
  const words = `${card.count > 1 ? `${card.count} ` : ''}${card.name}${mark === null ? '' : `, ${mark}`}`
  if (images === 'text' || card.identity === undefined) {
    return (
      <li data-slot="deck-line" className="flex items-baseline gap-1 text-sm">
        {copies === null ? null : <span className="tabular-nums text-muted-foreground">{card.count}</span>}
        <span>{card.name}</span>
        {mark === null ? null : (
          <span
            data-slot="deck-seen"
            className="inline-flex items-center gap-1 text-xs text-muted-foreground"
          >
            <EyeIcon aria-hidden="true" className="size-3.5 self-center" />
            {mark}
          </span>
        )}
      </li>
    )
  }
  const printingId = card.identity.printing_id ?? null
  return (
    <li data-slot="deck-line" aria-label={words} className="relative">
      <HoverPicture
        oracleId={card.identity.oracle_id}
        printingId={printingId}
        name={card.name}
        pin
        className="block"
      >
        <CardPicture
          oracleId={card.identity.oracle_id}
          printingId={printingId}
          name={card.name}
          size="small"
          alt={card.name}
          pulse
          className="w-full"
        />
      </HoverPicture>
      {mark === null ? null : (
        <span
          aria-hidden="true"
          data-slot="deck-seen"
          className={`${CHIP} pointer-events-none absolute bottom-1 left-1 h-4`}
        >
          <EyeIcon className="size-3.5" />
          {card.count === 1 ? null : seen}
        </span>
      )}
      {copies === null ? null : (
        <span aria-hidden="true" className={`${CHIP} pointer-events-none absolute right-1 bottom-1`}>
          {copies}
        </span>
      )}
    </li>
  )
}

/** A token the deck can make: its picture over a tile that names it, and its name and size under it. */
function Token({ token }: { token: TokenPicture }) {
  const images = useImageChoice()
  const label = tokenLabel(token)
  if (images === 'text') {
    return (
      <li data-slot="deck-token" className="text-sm">
        {label}
      </li>
    )
  }
  const source = tokenSource(token)
  return (
    <li data-slot="deck-token" className="grid gap-1">
      <CardImage
        src={cardImageUrl(source, 0, 'small')}
        missKey={missKeyOf(source, 0, 'small')}
        alt={label}
        className="aspect-[5/7] w-full"
      >
        <span
          aria-hidden="true"
          className="grid size-full place-items-center rounded-[4.75%/3.393%] border bg-muted p-1 text-center text-xs text-muted-foreground"
        >
          {label}
        </span>
      </CardImage>
      <span
        aria-hidden="true"
        data-slot="deck-token-name"
        className="truncate text-center text-xs text-muted-foreground"
      >
        {label}
      </span>
    </li>
  )
}

/** The body of a list: its groups, then its tokens. */
export function ListBody({ list, seen, owner }: { list: SeatList; seen: SeenOf; owner: string }) {
  const marked = list.cards.reduce((sum, card) => sum + seen(card), 0)
  const images = useImageChoice()
  const grid = images === 'text' ? 'grid gap-0.5' : ROW
  return (
    <div data-slot="deck-list" data-whole={list.whole} className="flex flex-wrap gap-x-6 gap-y-4">
      {marked === 0 ? null : (
        <p
          data-slot="deck-seen-words"
          className="flex basis-full items-center gap-1.5 text-sm text-muted-foreground"
        >
          <EyeIcon aria-hidden="true" className="size-4 shrink-0" />
          Everybody has seen {marked} of these cards this game.
        </p>
      )}
      {listSections(list.cards).map((section) => (
        <section
          key={section.group}
          aria-label={`${section.heading} (${section.copies})`}
          className="grid min-w-0 content-start gap-2"
        >
          <h3 className="text-sm font-medium">
            {section.heading} <span className="text-muted-foreground tabular-nums">{section.copies}</span>
          </h3>
          <ul className={grid}>
            {section.cards.map((card) => (
              <Line
                key={`${card.name}:${card.identity?.printing_id ?? card.identity?.oracle_id ?? ''}`}
                card={card}
                seen={seen(card)}
              />
            ))}
          </ul>
        </section>
      ))}
      {list.tokens.length === 0 ? null : (
        <section
          data-slot="deck-tokens"
          aria-label={`Tokens ${owner} can make`}
          className="grid min-w-0 basis-full content-start gap-2"
        >
          <h3 className="text-sm font-medium">
            Tokens <span className="text-muted-foreground tabular-nums">{list.tokens.length}</span>
          </h3>
          <ul className={grid}>
            {list.tokens.map((token, at) => (
              <Token key={at} token={token} />
            ))}
          </ul>
        </section>
      )}
    </div>
  )
}
