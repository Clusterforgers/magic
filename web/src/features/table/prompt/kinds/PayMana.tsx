import { anchor } from '@/features/learn/anchors'
import { useContext, useEffect, useId, useMemo, useRef, useState } from 'react'
import { useShallow } from 'zustand/react/shallow'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import { useGame, usePlay } from '@/features/game/gameContext'
import type { AbilityRef, AtStake, ManaOption, ManaType, ObjectId } from '@/protocol/generated'
import { SymbolText } from '../../SymbolText'
import { abilityKey, abilityLine, keywordDoing, spoken } from '../activations'
import { LIFE_PER_SYMBOL, manaWords } from '../../manaSymbols'
import { SideContext } from '../../sideContext'
import { markCards, useCardMarks } from '../marks'
import { useOwnCardIds } from '../ownCards'
import { PayColumn, PayMeter } from '../PayColumn'
import { paySlots } from '../paySlots'
import {
  askedText,
  costReasons,
  LAST_LIFE_ASKED,
  leftOverWords,
  otherUses,
  payText,
  proposalNote,
  spendWords,
} from '../payText'
import {
  allowed,
  completable,
  completion,
  covers,
  fittingOptions,
  fromPayment,
  lifeChoices,
  leftOver,
  lifeOf,
  MANA_TYPES,
  optionKey,
  owed,
  toPayment,
  withoutSpend,
} from '../payment'
import type { LifeSymbols, Spend, Whole } from '../payment'
import { PaymentSummary } from '../PaymentSummary'
import type { RestrictedEntry } from '../PaymentSummary'
import { offersOf } from '../offers'
import { lastTapOf, swapOptions, takenInstead, withSwap } from '../paySwap'
import { usesWords } from '../spendRules'
import { judged, stakeWords } from '../stakes'
import { countedOptions, insteadOf, NONE_PICKED, payableOf, payOpening, tapped } from '../payOpening'
import { useCarryOver } from '../carryOver'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { useDecisionHome } from '../useDecisionHome'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { publishBadges } from '../detail/boardBadges'
import { paysWords } from '../payText'

const focusCard = (id: ObjectId): void =>
  document.querySelector<HTMLElement>(`button[data-object-id="${id}"]`)?.focus()

/** The payment so far, in order of choice, the symbols life pays, and the sentence about the last change to it. */
interface Chosen {
  spends: readonly Spend[]
  life: LifeSymbols
  note: string
}

/** One list for every payment that puts nothing at stake. */
const NOTHING_AT_STAKE: readonly AtStake[] = []

/** Why "Pay for me" is off: the game found no payment (or only one that takes the last life). */
export const AUTO_REASON = 'The game finds no way to pay this cost with what you have.'

/**
 * PayMana: what the spell costs, the floating mana, and what is still owed. Untapped permanents with a mana ability
 * are legal; a click adds one (a permanent with several kinds of mana asks which), a click on a chosen one takes it
 * back. Mana that would be wasted is not offered, so a payment is complete when nothing is owed. It opens with the game's
 * payment (`options.proposal`) laid out: Confirm pays it, a press on another source takes that one instead of one the
 * game chose, and Clear empties it to pay by hand (docs/ui-design.md, Flows of several steps). A Phyrexian symbol
 * has a switch that pays 2 life for it instead of mana (within the life total and what the options allow). Confirm
 * sends the chosen payment; with nothing chosen "Pay for me" lays the game's payment out again, and after some picks "Pay the rest for me" adds what is owed the same way; with "Always
 * pay for me" on, both pay at once as the game chooses; Undo or Escape (only when the options allow
 * it) gives up on the cast, and the permanents picked stay untapped since nothing is paid until Confirm. A mana
 * ability that does more than add mana (Vexing Puzzlebox's roll, `options.announced`) is a button and a legal card:
 * it is activated at once and the payment is asked again with its mana floating.
 */
export const PayManaPrompt: PromptComponent<'PayMana'> = ({ options: given }) => {
  const options = countedOptions(given)
  const { answer, asking, selection } = usePrompt()
  const atStake = asking?.at_stake ?? NOTHING_AT_STAKE
  const { session } = useGame()
  const { spell, cost, pool } = options
  const announced = useMemo(() => options.announced ?? [], [options.announced])
  const own = useOwnCardIds()
  const start = payOpening(options)
  const { byPermanent, inPool, pieces, reach } = start
  const named = useMemo(
    () => [
      spell,
      ...byPermanent.keys(),
      ...announced.map((ref) => ref.object),
      ...atStake.map((one) => one.object),
      ...pieces.flatMap((one) =>
        one.kind === 'convoke'
          ? [one.creature]
          : one.kind === 'improvise'
            ? [one.artifact]
            : one.kind === 'delve'
              ? [one.card]
              : [],
      ),
    ],
    [spell, byPermanent, pieces, announced, atStake],
  )
  const names = usePlay(useShallow((state) => named.map((id) => state.objectsById[id]?.name)))
  const nameOf = (id: ObjectId): string =>
    names[named.indexOf(id)] ?? (id === spell ? 'the spell' : 'a permanent')
  const creatures = usePlay(
    useShallow((state) => named.map((id) => state.objectsById[id]?.types.includes('Creature') === true)),
  )
  const isCreature = (id: ObjectId): boolean => creatures[named.indexOf(id)] === true
  // An ability's payment is not what the rules on its source's own cost are about.
  const why = usePlay((state) => (options.ability === undefined ? costReasons(state.objectsById[spell]) : ''))
  const spellZone = usePlay((state) => state.objectsById[spell]?.zone)
  // What the payment is for, named in the band: the keyword of the ability activated ("Plainscycling"), or a cast.
  const activating = options.ability
  const keyword = usePlay((state) =>
    activating === undefined ? undefined : keywordDoing(activating, state.objectsById[activating.object]),
  )
  const isAbility = activating !== undefined || options.spend?.kind === 'Ability'
  const doing = isAbility
    ? (keyword ?? 'Activating')
    : options.spend?.kind === 'Spell'
      ? 'Casting'
      : undefined

  // The game's payment, laid out from the first look; none where the game found none.
  const [opening] = useState((): Chosen => {
    const { whole } = start
    return {
      spends: start.paying.spends,
      life: start.paying.life,
      note: whole === undefined ? '' : proposalNote(whole, nameOf, isCreature),
    }
  })
  const [{ spends, life, note }, setChosen] = useState(opening)
  // The payment as laid out, while it stands so: its sources draw dashed and turned with "pays U".
  const [laidOut, setLaidOut] = useState<readonly Spend[] | null>(
    opening.spends.length > 0 ? opening.spends : null,
  )
  // The sources pressed instead of laid out ones, which a further press leaves alone.
  const [picked, setPicked] = useState(NONE_PICKED)
  const proposed = laidOut !== null && laidOut === spends
  useEffect(() => {
    publishBadges(
      proposed
        ? spends.flatMap((spend) =>
            spend.kind === 'tap'
              ? [
                  {
                    id: spend.option.source.object,
                    label: paysWords(spend.option),
                    tone: 'proposed' as const,
                  },
                ]
              : [],
          )
        : [],
    )
  }, [proposed, spends])
  useEffect(() => () => publishBadges([]), [])
  // "Always pay for me" makes "Pay for me" pay at once; without it the game's payment is proposed for a Confirm.
  const payAtOnce = usePlay((state) => state.autoChoices.auto_pay === true)
  const payAll = usePlay((state) => state.autoChoices.auto_pay_all === true)
  // The payment is final: the press that answered the question before it must not reach it.
  const waiting = useCarryOver(session)
  const confirmRef = useRef<HTMLButtonElement>(null)
  const autoReasonId = useId()
  const [choosing] = selection.ids
  const fitting = (id: ObjectId, given: readonly Spend[] = spends): ManaOption[] =>
    fittingOptions(cost, pool, given, byPermanent.get(id) ?? [], life, reach)
  const choices = choosing === undefined ? [] : fitting(choosing)
  const chooser = choices.length > 1 ? choosing : undefined

  // While the game's payment stands, the sources that could be tapped instead of one of its own, each with its abilities that fit.
  const paying = useMemo(() => ({ spends, life, proposed, picked }), [spends, life, proposed, picked])
  const opened = proposed && spends === start.paying.spends && picked === NONE_PICKED
  const instead = useMemo(
    () => (opened ? start.instead : insteadOf(options, start, paying)),
    [opened, start, options, paying],
  )
  const legal = useMemo(
    () => (opened ? start.legal : payableOf(options, start, paying, instead)),
    [opened, start, options, paying, instead],
  )
  const taken = useMemo(() => tapped(spends), [spends])
  // A source whose mana ability does more than add mana (a roll, a discard) is activated at once, apart from the
  // payment, which is asked again with its mana in the pool.
  const { activatable } = start
  const lines = usePlay(
    useShallow((state) => announced.map((ref) => abilityLine(ref, state.objectsById[ref.object]))),
  )
  const activate = (ref: AbilityRef): void => void answer({ PayMana: { Activate: ref } })
  const marks = useMemo(
    () => markCards(own, [...legal, ...activatable], chooser === undefined ? taken : [...taken, chooser]),
    [own, legal, activatable, taken, chooser],
  )

  const heldRestricted: RestrictedEntry[] = (pool.restricted ?? []).map((restricted, index) => ({
    index,
    mana: restricted.mana,
    words: `only for ${usesWords(restricted.only)}`,
    usable: inPool.some(
      (spend) =>
        spend.kind === 'restricted' &&
        spend.index === index &&
        allowed(cost, pool, spends, spend, life, reach),
    ),
  }))
  const offerRows = offersOf(pieces, spends, nameOf, (spend) =>
    allowed(cost, pool, spends, spend, life, reach),
  )
  const canSpend = (mana: ManaType): boolean =>
    allowed(cost, pool, spends, { kind: 'pool', mana }, life, reach)
  const owedNow = owed(cost, spends, life)
  const covered = covers(cost, spends, life)
  const lifeSwitches = lifeChoices(cost, spends, life, options.max_life)
  const lifeCanPay = lifeSwitches.some((choice) => !choice.paid && choice.available)
  const canAdd =
    legal.length > 0 ||
    MANA_TYPES.some(canSpend) ||
    heldRestricted.some((one) => one.usable) ||
    offerRows.some((row) => row.offers.some((offer) => offer.choices.some((choice) => choice.usable))) ||
    lifeCanPay
  const paidLife = lifeOf(life)
  const wordsOf = (index: number): string => {
    const symbol = cost[index]
    return symbol === undefined ? 'mana' : manaWords(symbol)
  }

  const add = (spend: Spend): void => {
    // Checked against the latest payment, so two quick clicks cannot add what no longer fits.
    setChosen((now) =>
      allowed(cost, pool, now.spends, spend, now.life, reach)
        ? { ...now, spends: [...now.spends, spend], note: `Added ${spendWords(spend, nameOf)}.` }
        : now,
    )
    selection.clear()
  }
  const removeAt = (index: number): void => {
    setChosen((now) => {
      const gone = now.spends[index]
      return gone === undefined
        ? now
        : {
            ...now,
            spends: withoutSpend(now.spends, index),
            note: `Removed ${spendWords(gone, nameOf)}.`,
          }
    })
    selection.clear()
  }
  // While the game's payment stands: `option` instead of one of its sources. The rest stays laid out.
  const takeInstead = (option: ManaOption): boolean => {
    const next = proposed ? takenInstead(cost, pool, spends, picked, option, life, reach) : undefined
    const now = next?.at(-1)
    if (next === undefined || now === undefined) return false
    setChosen({ spends: next, life, note: `Now ${spendWords(now, nameOf)}.` })
    setLaidOut(next)
    setPicked(new Set([...picked, now]))
    return true
  }
  const clear = (): void => {
    setChosen({ spends: [], life: [], note: 'Cleared the payment.' })
    setPicked(NONE_PICKED)
    selection.clear()
  }
  // The game's payment laid out as if picked by hand: the sources read pressed and the circles fill, and Confirm pays it.
  const propose = (whole: Whole): void => {
    setChosen({ spends: whole.spends, life: whole.life, note: proposalNote(whole, nameOf, isCreature) })
    setLaidOut(whole.spends)
    setPicked(NONE_PICKED)
    selection.clear()
    requestAnimationFrame(() => confirmRef.current?.focus())
  }
  const payForMe = (): void => {
    const whole =
      payAtOnce || options.proposal === undefined
        ? undefined
        : fromPayment(options.proposal, cost, pool, options.sources)
    if (whole === undefined) answer({ PayMana: 'Auto' })
    else propose(whole)
  }
  const payTheRest = (): void => {
    const preferred = new Set((options.proposal?.taps ?? []).map((tap) => `${tap.object}:${tap.ability}`))
    const whole = payAtOnce
      ? undefined
      : completion(cost, pool, spends, life, reach, (option) =>
          preferred.has(`${option.source.object}:${option.source.ability}`),
        )
    if (whole === undefined) answer({ PayMana: { Complete: toPayment(spends, life) } })
    else propose(whole)
  }
  const toggleLife = (index: number): void => {
    setChosen((now) => {
      const paying = !now.life.includes(index)
      const next = paying ? [...now.life, index] : now.life.filter((other) => other !== index)
      // Checked against the latest payment too: life only changes to a payment the engine could still accept.
      const flip = lifeChoices(cost, now.spends, now.life, options.max_life).find(
        (choice) => choice.index === index,
      )
      if (flip?.available !== true) return now
      const word = wordsOf(index)
      return {
        ...now,
        life: next,
        note: paying
          ? `Paying ${LIFE_PER_SYMBOL} life instead of ${word}.`
          : `No longer paying ${LIFE_PER_SYMBOL} life instead of ${word}.`,
      }
    })
    selection.clear()
  }

  const act = (id: ObjectId): void => {
    const announcedRef = activatable.includes(id) ? announced.find((ref) => ref.object === id) : undefined
    if (announcedRef !== undefined) {
      activate(announcedRef)
      return
    }
    const chosen = lastTapOf(spends, id)
    // A source that can be used again (Cadaverous Bloom) is, while that helps; else the press takes a use back.
    if (chosen >= 0 && fitting(id).length === 0) {
      removeAt(chosen)
      return
    }
    if (chooser === id) {
      selection.clear()
      return
    }
    const [other] = instead.get(id) ?? []
    if (other !== undefined && takeInstead(other)) return
    const here = fitting(id)
    const [only] = here
    if (only === undefined) return
    if (here.length === 1) add({ kind: 'tap', option: only })
    else selection.set([id])
  }
  useCardMarks(marks, act, { toggles: true })

  // The colour of a card that was pressed on the board: the keyboard goes back to the card.
  const pick = (option: ManaOption): void => {
    add({ kind: 'tap', option })
    focusCard(option.source.object)
  }
  const closeChooser = (): void => {
    selection.clear()
    if (chooser !== undefined) focusCard(chooser)
  }

  const swaps = useMemo(
    () =>
      new Map(
        taken.flatMap((id): [ObjectId, ManaOption[]][] => {
          const abilities = byPermanent.get(id) ?? []
          if (abilities.length < 2) return []
          const found = swapOptions(cost, pool, spends, lastTapOf(spends, id), abilities, life, reach)
          return found.length > 0 ? [[id, found]] : []
        }),
      ),
    [taken, byPermanent, cost, pool, spends, life, reach],
  )
  const swap = (option: ManaOption): void => {
    const id = option.source.object
    setChosen((now) => {
      const at = lastTapOf(now.spends, id)
      const fits = swapOptions(cost, pool, now.spends, at, byPermanent.get(id) ?? [], now.life, reach).some(
        (other) => optionKey(other) === optionKey(option),
      )
      return fits
        ? {
            ...now,
            spends: withSwap(now.spends, at, option),
            note: `Now ${spendWords({ kind: 'tap', option }, nameOf)}.`,
          }
        : now
    })
    focusCard(id)
  }
  // A card of the board that waits for its colour is answered in its row: a folded sheet opens for it.
  const side = useContext(SideContext)
  const openSheet = side?.setSheetFolded
  useEffect(() => {
    if (chooser !== undefined) openSheet?.(false)
  }, [chooser, openSheet])

  const hasLife = lifeSwitches.length > 0
  // What a source gives beyond the cost stays in the pool: said before the Confirm that taps it.
  const left = covered ? leftOverWords(leftOver(cost, spends, life)) : ''
  // What is at stake: what the payment as it stands leaves no mana for of what the player holds, and what it uses up.
  const stake = useMemo(
    () => (covered ? judged(atStake, options.sources, spends) : []),
    [covered, atStake, options.sources, spends],
  )
  const stakeSaid = stakeWords(stake, nameOf)
  const loses = stake.some((one) => !one.kept)
  const uses = covered ? otherUses({ spends }, nameOf, isCreature).trim() : ''
  const text = payText({
    spell: nameOf(spell),
    ability: isAbility ? (keyword ?? 'an ability') : undefined,
    cost,
    owed: owedNow,
    chosen: spends.length + life.length,
    covered,
    canAdd,
    auto: options.auto_available,
    cancel: options.can_cancel,
    attack: options.attack === true,
    block: options.block === true,
    note: [note, stakeSaid, left].filter((part) => part !== '').join(' '),
    life: hasLife ? { paid: paidLife, after: options.life - paidLife, may: lifeCanPay } : undefined,
  })
  const nothingChosen = spends.length === 0 && life.length === 0
  const restCanBePaid = completable(cost, pool, spends, life, reach)
  // Why "Always pay for me" left this payment to the player.
  const asked =
    options.asked === undefined
      ? ''
      : payAll && options.asked !== 'NoPayment'
        ? LAST_LIFE_ASKED
        : askedText(options.asked, nameOf)
  const slots = paySlots(cost, spends, life)
  // The cost is drawn once: a phone's bar holds the chip and the meter, a panel the circles of its column.
  const home = useDecisionHome().home
  const inBar = home === 'bar'
  // The dock draws no column (its sources are pressed on the board): each announced ability is a button by the meter.
  const dockActivate =
    home === 'dock' && announced.length > 0
      ? announced.map((ref, at) => {
          const line = lines[at] ?? 'its mana ability'
          const name = nameOf(ref.object)
          return (
            <Button
              key={`${ref.object}-${abilityKey(ref)}`}
              size="sm"
              variant="outline"
              data-slot="pay-activate"
              className="max-w-full min-w-0 shrink"
              title={`${name}: ${line}`}
              aria-label={`Activate ${name}: ${spoken(line)}`}
              onClick={() => activate(ref)}
            >
              <span className="truncate">Activate {name}</span>
            </Button>
          )
        })
      : null
  // The dock draws no column either to say what is at stake, what stays in the pool and why the cost is another: the
  // meter's line does. A phone's bar says there what its folded sheet would hide of the choice.
  const asides = home === 'dock' ? [stakeSaid, uses, left, why] : inBar ? [stakeSaid, uses] : []
  const aside = asides.filter((part) => part !== '').join(' ')
  return (
    <PromptLayout
      text={text}
      quiet
      doing={doing}
      meter={
        home === 'panel' ? null : dockActivate === null && aside === '' ? (
          <PayMeter slots={slots} />
        ) : (
          <>
            <PayMeter slots={slots} />
            {aside === '' ? null : (
              <span
                data-slot="pay-aside"
                title={spoken(aside)}
                // A phone has no tip to read the rest of a cut line in, so it takes a second line.
                className={cn(
                  'min-w-0 flex-1 text-xs leading-tight',
                  inBar ? 'line-clamp-2' : 'truncate',
                  loses && 'font-medium text-foreground',
                )}
              >
                <SymbolText text={aside} />
              </span>
            )}
            {dockActivate}
          </>
        )
      }
      choices={
        <PayColumn
          track={!inBar}
          slots={slots}
          spends={spends}
          covered={covered}
          note={note}
          left={left}
          stake={inBar ? '' : stakeSaid}
          why={why}
          nameOf={nameOf}
          sources={byPermanent}
          fitting={(id) => instead.get(id) ?? fitting(id)}
          taken={taken}
          asking={chooser}
          swaps={swaps}
          onTap={(option) => {
            if (option.source.object === chooser) pick(option)
            else if (!takeInstead(option)) add({ kind: 'tap', option })
          }}
          onCancelAsk={closeChooser}
          onSwap={swap}
          onRemove={removeAt}
          onClear={proposed ? undefined : clear}
        >
          {nothingChosen && !options.auto_available ? (
            <p id={autoReasonId} data-slot="pay-auto-reason" className="text-muted-foreground text-sm">
              {AUTO_REASON}
            </p>
          ) : null}
          {(nothingChosen || proposed) && payAtOnce && asked !== '' ? (
            <p data-slot="pay-asked" className="text-muted-foreground text-sm">
              {asked}
            </p>
          ) : null}
          <PaymentSummary
            aside
            cost={cost}
            owed={owedNow}
            covered={covered}
            pool={pool}
            spends={spends}
            nameOf={nameOf}
            canSpend={canSpend}
            onSpendPool={(mana) => add({ kind: 'pool', mana })}
            restricted={heldRestricted}
            offerRows={offerRows}
            onOffer={add}
            onSpendRestricted={(index) => {
              const spend = inPool.find((one) => one.kind === 'restricted' && one.index === index)
              if (spend !== undefined) add(spend)
            }}
            onRemove={removeAt}
            onClear={clear}
            life={
              hasLife
                ? {
                    total: options.life,
                    paid: paidLife,
                    choices: lifeSwitches,
                    words: wordsOf,
                    onToggle: toggleLife,
                  }
                : undefined
            }
          />
          {announced.length === 0 ? null : (
            <div data-slot="pay-group" className="grid gap-1.5">
              <p className="mt-1 text-xs leading-4 font-semibold text-muted-foreground">
                Activates at once, then the cost is asked again
              </p>
              <ul className="grid list-none gap-1.5">
                {announced.map((ref, at) => {
                  const line = lines[at] ?? 'its mana ability'
                  const name = nameOf(ref.object)
                  return (
                    <li
                      key={`${ref.object}-${abilityKey(ref)}`}
                      data-interactive=""
                      className="detail-row grid-cols-[minmax(0,1fr)_auto] py-1 pr-1"
                    >
                      <span className="grid min-w-0">
                        <span className="truncate text-[0.8125rem] leading-[1.125rem] font-semibold">
                          {name}
                        </span>
                        <span className="truncate text-xs leading-4 text-muted-foreground" title={line}>
                          {line}
                        </span>
                      </span>
                      <Button
                        size="sm"
                        variant="outline"
                        data-slot="pay-activate"
                        title={`${name}: ${line}`}
                        aria-label={`Activate ${name}: ${spoken(line)}`}
                        onClick={() => activate(ref)}
                      >
                        Activate
                      </Button>
                    </li>
                  )
                })}
              </ul>
            </div>
          )}
        </PayColumn>
      }
    >
      <Button
        ref={confirmRef}
        data-slot="pay-confirm"
        {...anchor('pay.confirm')}
        aria-label="Confirm payment"
        aria-keyshortcuts="Enter"
        // Drawn as ready while it waits: it takes no press for a moment, which nobody aiming at it notices.
        disabled={!covered || waiting}
        data-waiting={(covered && waiting) || undefined}
        className="h-10 px-4 data-waiting:opacity-100"
        onClick={() => answer({ PayMana: { Manual: toPayment(spends, life) } })}
      >
        Confirm
      </Button>
      {nothingChosen ? (
        <Button
          className="h-10 px-4"
          variant="outline"
          data-slot="pay-auto"
          {...anchor('pay.auto')}
          disabled={!options.auto_available}
          aria-describedby={options.auto_available ? undefined : autoReasonId}
          onClick={payForMe}
        >
          Pay for me
        </Button>
      ) : null}
      {options.auto_available && !nothingChosen && !covered && restCanBePaid ? (
        <Button
          className="h-10 px-4 max-sm:min-w-fit max-sm:px-2 max-sm:text-[0.8125rem]"
          variant="outline"
          data-slot="pay-rest"
          aria-label="Pay the rest for me"
          onClick={payTheRest}
        >
          <span>
            Pay the rest<span className="max-sm:hidden"> for me</span>
          </span>
        </Button>
      ) : null}
      <Button
        className="h-10 px-3"
        variant="ghost"
        {...(proposed ? anchor('pay.clear') : {})}
        data-slot="pay-undo"
        aria-label={proposed ? 'Clear, to pay by hand' : 'Undo the last choice'}
        disabled={spends.length === 0}
        onClick={() => (proposed ? clear() : removeAt(spends.length - 1))}
      >
        {proposed ? 'Clear' : 'Undo'}
      </Button>
      {options.can_cancel ? (
        options.attack === true || options.block === true ? (
          <Button
            className="h-10 px-4"
            variant="outline"
            data-slot="pay-cancel"
            onClick={() => answer({ PayMana: 'Cancel' })}
          >
            {options.attack === true ? 'Back to attackers' : 'Back to blockers'}
          </Button>
        ) : (
          <UndoButton
            zone={spellZone}
            ability={isAbility ? true : options.spend?.kind === 'Spell' ? false : undefined}
            onUndo={() => void answer('Undo')}
          />
        )
      ) : null}
    </PromptLayout>
  )
}
