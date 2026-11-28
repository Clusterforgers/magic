/**
 * The first choice waiting for the player, each as a scene of its own: the loot's card and relic picks as cards, the
 * goblin trader's wares, the campfire's paths (rest, reforge, temper a commander), the Mirror Pool's copy, an event
 * as a story card with its choices, and the card or relic an event's bargain takes.
 */
import {
  CoinsIcon,
  FlameIcon,
  CopyIcon,
  CrownIcon,
  FlaskConicalIcon,
  GemIcon,
  HammerIcon,
  HeartPulseIcon,
  ScrollTextIcon,
  SparklesIcon,
  StoreIcon,
  Trash2Icon,
} from 'lucide-react'
import type { LucideIcon } from 'lucide-react'
import { useState } from 'react'
import type { MouseEvent, ReactNode } from 'react'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { cn } from '@/lib/utils'
import type { CustomCardView, DelveContent, Hero, Offer, Pick, Upgrade } from '@/protocol/generated'
import { beat } from './beat'
import { TickingCount } from './TickingCount'
import { CustomCardFrame } from './CustomCardFrame'
import { customCard, isRisky, MAX_LIFE, maxLifeOf } from './model'
import { EventScene } from './EventScene'
import { heroFacts } from './eventEffects'
import { NamedCard } from './NamedCard'
import type { FindCard } from './findCard'
import { UPGRADE_PRICE, upgradeWords } from './upgrades'

/** Prices the server charges (`mtg-campaign`, run.rs). */
export const CARD_PRICE = 35
export const DRAUGHT_PRICE = 30
/** Life a campfire rest and a draught heal (`docs/delves.md`, Shape). */
export const REST_HEAL = 20
export const DRAUGHT_HEAL = 15

/** A scene of the run: an emblem, a title, a line of what it is and the player's gold, over the dungeon's stone. */
function Scene({
  label,
  icon: Icon,
  title,
  blurb,
  gold,
  children,
}: {
  label: string
  icon: LucideIcon
  title: string
  blurb?: ReactNode
  gold?: number
  children: ReactNode
}) {
  return (
    <section
      aria-label={label}
      data-scene={label}
      className="grid gap-4 rounded-xl border bg-delve-stone p-4 shadow-e1 motion-safe:animate-in motion-safe:fade-in motion-safe:slide-in-from-bottom-2 motion-safe:duration-slow sm:p-6"
    >
      <div className="flex flex-wrap items-center gap-3">
        <span className="grid size-12 shrink-0 place-items-center rounded-full border-2 border-delve bg-surface text-delve">
          <Icon aria-hidden="true" className="size-6" />
        </span>
        <div className="grid min-w-0 flex-1 gap-1">
          <h2 className="text-lg font-semibold">{title}</h2>
          {blurb ? <p className="text-sm text-muted-foreground">{blurb}</p> : null}
        </div>
        {gold === undefined ? null : (
          <span className="inline-flex items-center gap-1 rounded-full border border-relic bg-surface px-3 py-1 text-sm font-semibold">
            <CoinsIcon aria-hidden="true" className="size-4 text-relic" />
            <TickingCount value={gold} className="font-semibold" /> gold
          </span>
        )}
      </div>
      {children}
    </section>
  )
}

/** A big choice of the campfire: an icon, a name, what it does and its button. */
function Path({
  icon: Icon,
  title,
  text,
  action,
  primary,
  busy,
  onPick,
}: {
  icon: LucideIcon
  title: string
  text: string
  action: string
  primary?: boolean
  busy: boolean
  onPick: () => void
}) {
  return (
    <div className="grid content-between gap-3 rounded-xl border bg-surface p-4 shadow-e1">
      <div className="flex items-start gap-3">
        <Icon aria-hidden="true" className="size-8 shrink-0 text-delve" />
        <div className="grid gap-1">
          <h3 className="font-semibold">{title}</h3>
          <p className="text-sm text-muted-foreground">{text}</p>
        </div>
      </div>
      <Button variant={primary ? 'default' : 'outline'} disabled={busy} onClick={onPick}>
        {action}
      </Button>
    </div>
  )
}

const NO_CARDS: readonly string[] = []

/** The campfire's third path: one of the commander upgrades drawn for the hero, each with its words. */
function Temper({
  upgrades,
  busy,
  onTake,
}: {
  upgrades: readonly Upgrade[]
  busy: boolean
  onTake: (i: number) => void
}) {
  return (
    <div data-slot="temper" className="grid content-start gap-3 rounded-xl border bg-surface p-4 shadow-e1">
      <div className="flex items-start gap-3">
        <CrownIcon aria-hidden="true" className="size-8 shrink-0 text-delve" />
        <div className="grid gap-1">
          <h3 className="font-semibold">Temper</h3>
          <p className="text-sm text-muted-foreground">Upgrade your commander for the rest of the run.</p>
        </div>
      </div>
      <ul className="grid gap-2">
        {upgrades.map((upgrade, i) => {
          const words = upgradeWords(upgrade)
          return (
            <li key={words}>
              <Button
                variant="outline"
                className="h-auto w-full justify-start py-2 text-left whitespace-normal"
                disabled={busy}
                onClick={() => onTake(i)}
              >
                {words}
              </Button>
            </li>
          )
        })}
      </ul>
    </div>
  )
}

/** The Mirror Pool's choice: a card of the deck or Satchel to copy into the Satchel, found by name, or none. */
function MirrorPool({
  cards,
  busy,
  onPick,
}: {
  cards: readonly string[]
  busy: boolean
  onPick: (pick: Pick) => void
}) {
  return (
    <Scene
      label="Mirror Pool"
      icon={CopyIcon}
      title="The Mirror Pool"
      blurb="Choose a card of your deck or Satchel: a copy joins your Satchel for the rest of the run."
    >
      <CardFinder
        cards={cards}
        list="Cards to copy"
        verb="Copy"
        busy={busy}
        onChoose={(name) => onPick({ Duplicate: name })}
      />
      {cards.length === 0 ? (
        <p className="text-sm text-muted-foreground">The water shows nothing to copy.</p>
      ) : null}
      <Button variant="ghost" className="justify-self-start" disabled={busy} onClick={() => onPick('Skip')}>
        Leave the pool
      </Button>
    </Scene>
  )
}

/** A name filter over a list of card names, each a button; with `chosen` (empty for none yet) each is a toggle. */
function CardFinder({
  cards,
  list,
  verb,
  chosen,
  busy,
  onChoose,
}: {
  cards: readonly string[]
  /** The list's accessible name. */
  list: string
  /** What a press does to the card, for its accessible name: "Copy". */
  verb: string
  chosen?: string
  busy: boolean
  onChoose: (name: string) => void
}) {
  const [filter, setFilter] = useState('')
  const shown = cards.filter((name) => name.toLowerCase().includes(filter.trim().toLowerCase()))
  return (
    <>
      <Input
        type="search"
        aria-label="Find a card"
        placeholder="Find a card"
        value={filter}
        onChange={(event) => setFilter(event.target.value)}
        className="max-w-xs"
      />
      <ul aria-label={list} className="grid max-h-80 gap-1 overflow-y-auto sm:grid-cols-2 lg:grid-cols-3">
        {shown.map((name) => (
          <li key={name}>
            <Button
              variant={chosen === name ? 'destructive' : 'outline'}
              size="sm"
              className="w-full justify-start"
              disabled={busy}
              aria-pressed={chosen === undefined ? undefined : chosen === name}
              onClick={() => onChoose(name)}
              aria-label={`${verb} ${name}`}
            >
              {name}
            </Button>
          </li>
        ))}
      </ul>
    </>
  )
}

/** An event's price of a card: one of the deck or Satchel to give up for the rest of the run, chosen, then confirmed. */
function DiscardScene({
  cards,
  busy,
  onPick,
}: {
  cards: readonly string[]
  busy: boolean
  onPick: (pick: Pick) => void
}) {
  const [chosen, setChosen] = useState<string>()
  return (
    <Scene
      label="Give up a card"
      icon={Trash2Icon}
      title="Give up a card"
      blurb="The bargain is struck. Choose a card of your deck or Satchel: it is gone for the rest of the run."
    >
      <CardFinder
        cards={cards}
        list="Cards to give up"
        verb="Choose"
        chosen={chosen ?? ''}
        busy={busy}
        onChoose={setChosen}
      />
      {cards.length === 0 ? (
        <p className="text-sm text-muted-foreground">You hold no card to give up.</p>
      ) : null}
      <Button
        variant="destructive"
        className="justify-self-start"
        disabled={busy || chosen === undefined}
        onClick={() => {
          if (chosen === undefined) return
          // A second Discard offer may follow: it starts with no card chosen.
          setChosen(undefined)
          onPick({ Discard: chosen })
        }}
      >
        {chosen === undefined ? 'Choose a card to give up' : `Give up ${chosen}`}
      </Button>
    </Scene>
  )
}

/** An event's price of a relic: one of the hero's relics to give up, as cards with their rarity. */
function SurrenderScene({
  relics,
  busy,
  onTake,
}: {
  relics: readonly CustomCardView[]
  busy: boolean
  onTake: (i: number) => void
}) {
  return (
    <Scene
      label="Give up a relic"
      icon={GemIcon}
      title="Give up a relic"
      blurb="The bargain is struck. Choose one of your relics: it is gone for the rest of the run."
    >
      <ul className="grid grid-cols-2 gap-3 sm:flex sm:flex-wrap sm:gap-4">
        {relics.map((relic, i) => (
          <li key={`${relic.id}-${i}`}>
            <CustomCardFrame card={relic}>
              <Button
                size="sm"
                className="flex-1"
                variant="destructive"
                disabled={busy}
                onClick={() => onTake(i)}
                aria-label={`Give up ${relic.name}`}
              >
                Give up
              </Button>
            </CustomCardFrame>
          </li>
        ))}
      </ul>
    </Scene>
  )
}

export function DelveOffer({
  offer,
  gold,
  life,
  content,
  busy,
  find,
  mirror = NO_CARDS,
  hero,
  partyVotes = false,
  onPick,
}: {
  offer: Offer
  gold: number
  /** The hero's life, for what a rest would heal. */
  life?: number
  content: DelveContent
  busy: boolean
  /** Finds offered cards' pictures; the card search by default. */
  find?: FindCard
  /**
   * The cards the Mirror Pool may copy and a Discard may give up: the deck's nonland cards and the Satchel
   * (`DelveView.mirror`).
   */
  mirror?: readonly string[]
  /** The hero the offer is for, whose life cap, relics and commander gate an event's choices. */
  hero?: Hero
  /** Whether taking a risky relic asks the party first (`docs/delves.md`, Party votes). */
  partyVotes?: boolean
  onPick: (pick: Pick) => void
}) {
  const take = (i: number) => onPick({ Take: i })
  // A buy beats the offer pressed in the frame of the press, before the trader answers.
  const buy = (event: MouseEvent<HTMLElement>, i: number) => {
    beat(event.currentTarget.closest('[data-slot="shop-offer"]'))
    take(i)
  }
  if (offer === 'Duplicate') {
    return <MirrorPool cards={mirror} busy={busy} onPick={onPick} />
  }
  if (offer === 'Discard') {
    return <DiscardScene cards={mirror} busy={busy} onPick={onPick} />
  }
  if ('Surrender' in offer) {
    const relics = offer.Surrender.relics.map((id) => customCard(content, id))
    return <SurrenderScene relics={relics} busy={busy} onTake={take} />
  }
  if ('Campfire' in offer) {
    const { upgrades } = offer.Campfire
    const healed = life === undefined ? null : Math.min(hero ? maxLifeOf(hero) : MAX_LIFE, life + REST_HEAL)
    return (
      <Scene
        label="Campfire"
        icon={FlameIcon}
        title="Campfire"
        blurb="The party catches its breath. Choose one."
      >
        <div className={cn('grid gap-3 sm:grid-cols-2', upgrades.length > 0 && 'lg:grid-cols-3')}>
          <Path
            icon={HeartPulseIcon}
            title="Rest"
            text={
              healed === null || life === undefined
                ? `Heal ${REST_HEAL} life.`
                : `Heal ${REST_HEAL} life: ${life} → ${healed}.`
            }
            action="Rest"
            primary
            busy={busy}
            onPick={() => onPick('Rest')}
          />
          <Path
            icon={HammerIcon}
            title="Reforge"
            text="Pick a new card for your Satchel."
            action="Reforge"
            busy={busy}
            onPick={() => onPick('Reforge')}
          />
          {upgrades.length > 0 ? <Temper upgrades={upgrades} busy={busy} onTake={take} /> : null}
        </div>
      </Scene>
    )
  }
  if ('Cards' in offer) {
    return (
      <Scene
        label="Card pick"
        icon={SparklesIcon}
        title="Pick a card"
        blurb="It joins your Satchel: in every fight you may cast it like a card in hand."
      >
        <ul className="grid grid-cols-2 gap-3 sm:flex sm:flex-wrap sm:gap-4">
          {offer.Cards.cards.map((name, i) => (
            <li key={name}>
              <NamedCard name={name} find={find}>
                <Button size="sm" disabled={busy} onClick={() => take(i)} aria-label={`Take ${name}`}>
                  Take
                </Button>
              </NamedCard>
            </li>
          ))}
        </ul>
        <Button variant="ghost" className="justify-self-start" disabled={busy} onClick={() => onPick('Skip')}>
          Skip for 10 gold
        </Button>
      </Scene>
    )
  }
  if ('Relics' in offer) {
    const relics = offer.Relics.relics.map((id) => customCard(content, id))
    return (
      <Scene
        label="Relic pick"
        icon={GemIcon}
        title="Pick a relic"
        blurb={
          partyVotes
            ? 'Take one for free. Relics last the whole run. Dangerous ones help the boss too: the party votes on them.'
            : 'Take one for free. Relics last the whole run. Dangerous ones help the boss too.'
        }
      >
        <ul className="grid grid-cols-2 gap-3 sm:flex sm:flex-wrap sm:gap-4">
          {relics.map((relic, i) => (
            <li key={relic.id}>
              <CustomCardFrame card={relic}>
                <Button
                  size="sm"
                  className="flex-1"
                  variant={isRisky(relic) ? 'destructive' : 'default'}
                  disabled={busy}
                  onClick={() => take(i)}
                  aria-label={
                    partyVotes && isRisky(relic) ? `Ask the party for ${relic.name}` : `Take ${relic.name}`
                  }
                >
                  {partyVotes && isRisky(relic) ? 'Ask the party' : 'Take'}
                </Button>
              </CustomCardFrame>
            </li>
          ))}
        </ul>
        <Button variant="ghost" className="justify-self-start" disabled={busy} onClick={() => onPick('Skip')}>
          Take none
        </Button>
      </Scene>
    )
  }
  if ('Shop' in offer) {
    return (
      <Scene
        label="Shop"
        icon={StoreIcon}
        title="Goblin trader"
        blurb="“Shiny things for shiny coins.” Buy as much as your purse allows."
        gold={gold}
      >
        <ul className="grid grid-cols-2 gap-3 sm:flex sm:flex-wrap sm:gap-4">
          {offer.Shop.items.map((item, i) => {
            if (item === 'Draught') {
              const short = gold < DRAUGHT_PRICE
              return (
                <li key="draught" data-slot="shop-offer" className="flex w-full flex-col gap-2 sm:w-44">
                  <div className="grid aspect-[5/7] place-items-center rounded-xl border-2 border-success bg-surface shadow-e1">
                    <FlaskConicalIcon aria-hidden="true" className="size-12 text-success" />
                  </div>
                  <p className="text-sm font-medium leading-tight">Healing draught</p>
                  <p className="text-xs text-muted-foreground">Heal {DRAUGHT_HEAL} life.</p>
                  <Button
                    size="sm"
                    variant="outline"
                    className="mt-auto"
                    disabled={busy || short}
                    onClick={(event) => buy(event, i)}
                    aria-label={`Healing draught: ${DRAUGHT_HEAL} life (${DRAUGHT_PRICE} gold)`}
                  >
                    {short ? `Needs ${DRAUGHT_PRICE} gold` : `Buy · ${DRAUGHT_PRICE} gold`}
                  </Button>
                </li>
              )
            }
            if ('Upgrade' in item) {
              const { upgrade, sold } = item.Upgrade
              const words = upgradeWords(upgrade)
              const short = gold < UPGRADE_PRICE
              return (
                <li key={words} data-slot="shop-offer" className="flex w-full flex-col gap-2 sm:w-44">
                  <div
                    className={cn(
                      'grid aspect-[5/7] place-items-center rounded-xl border-2 border-delve bg-surface shadow-e1',
                      sold && 'opacity-60',
                    )}
                  >
                    <CrownIcon aria-hidden="true" className="size-12 text-delve" />
                  </div>
                  <p className="text-sm font-medium leading-tight">Commander upgrade</p>
                  <p className="text-xs text-muted-foreground">{words}.</p>
                  <Button
                    size="sm"
                    variant="outline"
                    className="mt-auto"
                    disabled={busy || sold || short}
                    onClick={(event) => buy(event, i)}
                    aria-label={sold ? `${words} (sold)` : `${words} (${UPGRADE_PRICE} gold)`}
                  >
                    {sold ? 'Sold' : short ? `Needs ${UPGRADE_PRICE} gold` : `Buy · ${UPGRADE_PRICE} gold`}
                  </Button>
                </li>
              )
            }
            if ('Card' in item) {
              const short = gold < CARD_PRICE
              return (
                <li key={item.Card.name} data-slot="shop-offer" className="flex flex-col">
                  <NamedCard
                    name={item.Card.name}
                    sold={item.Card.sold}
                    find={find}
                    className="flex-1 grid-rows-[auto_auto_1fr] [&>button]:self-end"
                  >
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={busy || item.Card.sold || short}
                      onClick={(event) => buy(event, i)}
                      aria-label={
                        item.Card.sold ? `${item.Card.name} (sold)` : `${item.Card.name} (${CARD_PRICE} gold)`
                      }
                    >
                      {item.Card.sold
                        ? 'Sold'
                        : short
                          ? `Needs ${CARD_PRICE} gold`
                          : `Buy · ${CARD_PRICE} gold`}
                    </Button>
                  </NamedCard>
                </li>
              )
            }
            const relic = customCard(content, item.Relic.id)
            const short = gold < item.Relic.price
            return (
              <li key={item.Relic.id} data-slot="shop-offer" className="flex flex-col gap-2">
                <CustomCardFrame card={relic} className={cn('flex-1', item.Relic.sold && 'opacity-60')} />
                <Button
                  size="sm"
                  variant="outline"
                  disabled={busy || item.Relic.sold || short}
                  onClick={(event) => buy(event, i)}
                  aria-label={item.Relic.sold ? 'Sold' : `Buy (${item.Relic.price} gold)`}
                >
                  {item.Relic.sold
                    ? 'Sold'
                    : short
                      ? `Needs ${item.Relic.price} gold`
                      : `Buy · ${item.Relic.price} gold`}
                </Button>
              </li>
            )
          })}
        </ul>
        <Button
          variant="outline"
          className="justify-self-start"
          disabled={busy}
          onClick={() => onPick('Skip')}
        >
          Leave the shop
        </Button>
      </Scene>
    )
  }
  const event = content.events.find((e) => e.id === offer.Event.event)
  return (
    <Scene label="Event" icon={ScrollTextIcon} title={event?.title ?? 'An event'} gold={gold}>
      <EventScene
        event={event}
        hero={hero ? heroFacts(hero) : { gold, life: life ?? Number.MAX_SAFE_INTEGER }}
        busy={busy}
        onPick={take}
      />
    </Scene>
  )
}
