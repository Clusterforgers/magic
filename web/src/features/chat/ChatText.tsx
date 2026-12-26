/** The words of a chat line: text, never HTML, with its mana symbols, its cards and a line of only emoji drawn large. */
import { Fragment } from 'react'
import { usePlay } from '@/features/game/gameContext'
import { SymbolText } from '@/features/table/SymbolText'
import { usePreviewHandlers } from '@/features/table/usePreviewHandlers'
import type { ChatPerson, ObjectView } from '@/protocol/generated'
import { isOnlyEmoji } from './emoji'

/** A card of this table named in the talk: its preview as everywhere on the table. */
function KnownCard({ card }: { card: ObjectView }) {
  const handlers = usePreviewHandlers(card.id, undefined, undefined, card)
  return (
    <button
      type="button"
      data-slot="chat-card"
      className="rounded-sm font-medium underline decoration-dotted underline-offset-2 outline-primary focus-visible:outline-2"
      {...handlers}
    >
      {card.name}
    </button>
  )
}

/** A card's name in double brackets: with its preview while the viewer sees a card of that name, else the name alone. */
function CardMention({ name }: { name: string }) {
  const card = usePlay((state) => {
    const wanted = name.toLowerCase()
    return state.view?.objects.find((object) => object.name.toLowerCase() === wanted)
  })
  return card === undefined ? <span className="font-medium">{name}</span> : <KnownCard card={card} />
}

/** The `@name` of somebody the line calls, as it was written. */
function Called({ text }: { text: string }) {
  return (
    <span data-slot="chat-called" className="rounded-sm bg-primary/20 px-0.5 font-semibold text-foreground">
      {text}
    </span>
  )
}

/** Finds `@name` for the people of `calls`, the longer name first; null when the line calls nobody. */
function callPattern(calls: readonly ChatPerson[] | undefined): RegExp | null {
  if (calls === undefined || calls.length === 0) return null
  const names = [...new Set(calls.map((person) => person.name))].sort((a, b) => b.length - a.length)
  const words = names.map((name) => name.replaceAll(/[.*+?^${}()|[\]\\]/g, String.raw`\$&`))
  return new RegExp(String.raw`((?<![\p{L}\p{N}])@(?:${words.join('|')})(?![\p{L}\p{N}]))`, 'iu')
}

/** What somebody wrote, with the people it calls marked. */
export function ChatText({
  text,
  calls,
  plain = false,
}: {
  text: string
  calls?: readonly ChatPerson[] | undefined
  /** In a bubble: no large emoji and no buttons for cards. */
  plain?: boolean
}) {
  const pattern = callPattern(calls)
  if (pattern === null) return <Words text={text} plain={plain} />
  // Every second piece is a call. A split by a pattern without `g` still takes every match.
  return text
    .split(pattern)
    .map((piece, index) =>
      index % 2 === 1 ? (
        <Called key={index} text={piece} />
      ) : (
        <Words key={index} text={piece} plain={plain} />
      ),
    )
}

/** The words between the calls. */
function Words({ text, plain }: { text: string; plain: boolean }) {
  if (plain) return <SymbolText text={text.replaceAll(/\[\[([^[\]]{1,80})\]\]/g, '$1')} />
  if (isOnlyEmoji(text)) return <span className="text-2xl leading-tight">{text}</span>
  // Every second piece is what stood in double brackets.
  return text
    .split(/\[\[([^[\]]{1,80})\]\]/)
    .map((piece, index) => (
      <Fragment key={index}>
        {index % 2 === 1 ? <CardMention name={piece.trim()} /> : <SymbolText text={piece} />}
      </Fragment>
    ))
}
