import { useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import { cn } from '@/lib/utils'
import type { ObjectId, Zone } from '@/protocol/generated'
import {
  boundsOf,
  cardKeysWords,
  cardsAsk,
  cardsProgress,
  cardsRule,
  cardsSpoken,
  cardsTitle,
  countFits,
  distinctCards,
  noneLabel,
  pressedCard,
  takeLabel,
} from '../cardsText'
import { CardChoices } from '../CardChoices'
import { partedAnswer, partedSentence, partingOf, partingRule } from '../asOne'
import { cardsTotalWords, fitsCardsTotal, overTotal } from '../cardsTotal'
import { kindsOf, standTogether, withoutKind } from '../cardKinds'
import { askerWords, yesNoLabels } from '../choiceText'
import { RunDots } from '../detail/RunDots'
import { KeyHint } from '../KeyHint'
import { equalCards, equalNames } from '../equalCards'
import { awayOf, inLibrary } from '../lookText'
import { isAllowed, unpaidWords, xLeftAt, xLeftWords } from '../numberChoice'
import { markCards, useCardMarks, useCardNotes } from '../marks'
import type { CardNotes } from '../marks'
import { clashWarning, TARGETED_BADGE } from '../costTarget'
import type { ClashWarning } from '../costTarget'
import { CostTargetAnswers, CostTargetText } from '../CostTargetWarning'
import { useOwnCardIds } from '../ownCards'
import { usePrompt } from '../PromptContext'
import { costParts } from '../targetParts'
import { TargetParts } from './TargetParts'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useObjects } from '../useCombatNames'
import { QuickSelect } from '../QuickSelect'
import { useAllies } from '../useAllies'
import { QUICK_ROW_REM } from '../cardPrompts'
import { quickButtons } from '../quickSelect'
import { useGame, usePlay } from '@/features/game/gameContext'
import { useHandKeys } from '../handKeys'
import { keepOrder, ordersRest, pressedWords, putsInOrder } from '../putOrder'
import { useAllInSight, useDrawnCards } from '../drawnCards'
import { answersOnPress, answersWhenFull, lastPickAnswers, windowCards } from '../home'
import { useDecisionHome } from '../useDecisionHome'
import { useDefaultFocus, usePromptKeys } from '../usePromptKeys'
import { AlwaysAnswer, useOwnAbility } from './AlwaysAnswer'
import { ScryCards } from './ScryCards'

const NONE: readonly ObjectId[] = []

/** Whether a card that the table draws is pressed where it lies: a permanent, or a card of the viewer's hand. */
const pressedInPlace = (zone: Zone | undefined): boolean =>
  zone === 'Battlefield' || (typeof zone === 'object' && 'Hand' in zone)

/**
 * The pick of cards from a list (a discard, a sacrifice, a search). The cards on offer are drawn from the
 * views, in a grid that scrolls inside itself, and are chosen by a click, Enter or Space, or the number keys; the
 * cards of the table that are on offer are marked the way targets are, and permanents the table draws are pressed there
 * and not listed again. One permanent, or up to one, answers with the press (`answersOnPress`). With room for one a press on another card
 * changes the choice, with room for several a full choice closes the rest, and Confirm waits until the number is
 * legal. A long list and a search of a library get a search box. The choice goes in the order it was made. The
 * server's answer at the deadline is the first `min` cards of the list, so focus starts on the first card, or on the
 * search box of a search of a library. Cards picked for the cost of a spell or ability being announced can be backed
 * out of with Undo or Escape, which pays nothing; there the last card of an exact or full number answers
 * (`answersWhenFull`). With room for several the quick selection buttons (`QuickSelect`) add
 * every card, the viewer's own or their teammates', or take all back. A search whose cards go to two places says
 * which card goes where, in the order of the presses; Swap turns them round. Cards that pay a cost any number of times
 * (`counts`) are asked in place of the number, and the count says what they leave for the X still to come. The cards a yes
 * leads to (`may`, "Sacrifice a creature?") are asked with it: choosing them is the yes, and No stands beside them.
 */
const PickCards: PromptComponent<'ChooseCards'> = ({ options }) => {
  const { answer, asking, counts, may, selection } = usePrompt()
  const { session } = useGame()
  const ability = useOwnAbility(options.source)
  const own = useOwnCardIds()
  const from = useMemo(() => distinctCards(options.from), [options.from])
  const total = from.length
  const { min, max } = options
  const bounds = useMemo(() => boundsOf(min, max, total), [min, max, total])
  const { hi } = bounds

  const known = useObjects(useMemo(() => [options.source, ...from], [options.source, from]))
  const source = known[0]
  const byId = useMemo(() => new Map(from.map((id, place) => [id, known[place + 1]] as const)), [from, known])

  const searching = from.length > 0 && from.every((id) => inLibrary(byId.get(id)?.zone))
  const fromSet = useMemo(() => new Set(from), [from])
  const chosen = useMemo(() => [...selection.ids].filter((id) => fromSet.has(id)), [selection.ids, fromSet])
  // What is chosen including presses the next render has not shown yet, so two quick presses cannot pass the most.
  const latest = useRef<readonly ObjectId[]>(chosen)
  useLayoutEffect(() => {
    latest.current = chosen
  })
  // "With different names" or "with different powers": a card of a name or group a chosen card has is closed until
  // that card is put back, and so is one no kind is left for ("an artifact, a creature and a land"); with a total, a card that would take the chosen ones over it is closed.
  const cardsTotal = options.total
  const sameName = useMemo(() => {
    const shut = overTotal(from, cardsTotal, chosen)
    for (const id of withoutKind(from, options.kinds, chosen)) shut.add(id)
    const groups = options.groups ?? []
    if (groups.length > 0) {
      const groupOf = (id: ObjectId): number | undefined => groups[from.indexOf(id)]
      const taken = new Set(chosen.map(groupOf).filter((group) => group !== undefined))
      for (const id of from) {
        const group = groupOf(id)
        if (!chosen.includes(id) && group !== undefined && taken.has(group)) shut.add(id)
      }
      return shut
    }
    if (options.one_per_name !== true) return shut
    const taken = new Set(chosen.map((id) => byId.get(id)?.name).filter((name) => name !== undefined))
    for (const id of from) {
      const name = byId.get(id)?.name
      if (!chosen.includes(id) && name !== undefined && taken.has(name)) shut.add(id)
    }
    return shut
  }, [options.one_per_name, options.groups, options.kinds, chosen, from, byId, cardsTotal])
  // A pick that takes a target of the same spell or ability is warned of once, never refused (`costTarget.ts`).
  const targeted = options.targeted ?? NONE
  const badges = useMemo(() => new Map(targeted.map((id) => [id, TARGETED_BADGE] as const)), [targeted])
  const labels = useMemo(
    () => equalNames(equalCards(from, byId, badges), (id) => byId.get(id)?.name ?? 'A card'),
    [from, byId, badges],
  )
  const [warning, setWarning] = useState<ClashWarning | null>(null)
  // One permanent to choose, or up to one, is answered by the press on it, as a target is; a card out of a list (a
  // hand, a library, a graveyard) waits for Confirm, and so does a number the player may leave open.
  const onPress =
    answersOnPress(options) &&
    total > 0 &&
    cardsTotal == null &&
    from.every((id) => byId.get(id)?.zone === 'Battlefield')
  const press = (id: ObjectId): void => {
    if (!fromSet.has(id) || sameName.has(id)) return
    setWarning(null)
    if (onPress) {
      latest.current = [id]
      selection.set([id])
      confirm([id])
      return
    }
    const next = pressedCard(latest.current, id, hi)
    if (next === latest.current) return
    latest.current = next
    selection.set(next)
    if (answersWhenFull({ ...options, min: bounds.lo, max: hi }, next.length, total)) confirm(next)
  }

  // A whole quick choice keeps to the total, and to one card per name or group.
  const fitsQuick = (next: readonly ObjectId[]): boolean => {
    if (!fitsCardsTotal(from, cardsTotal, next)) return false
    if (!standTogether(kindsOf(from, options.kinds ?? [], next)) && (options.kinds ?? []).length > 0)
      return false
    const groups = options.groups ?? []
    const keyOf = (id: ObjectId): string | number | undefined =>
      groups.length > 0
        ? groups[from.indexOf(id)]
        : options.one_per_name === true
          ? byId.get(id)?.name
          : undefined
    const keys = next.map(keyOf).filter((key) => key !== undefined)
    return new Set(keys).size === keys.length
  }
  const me = usePlay((state) => state.seat)
  const allies = useAllies()
  const quick = quickButtons<ObjectId>({
    legal: from,
    chosen,
    max: hi,
    same: (a, b) => a === b,
    seatOf: (id) => byId.get(id)?.controller ?? null,
    me,
    allies,
    fits: fitsQuick,
  })
  const setQuick = (next: readonly ObjectId[]): void => {
    latest.current = next
    selection.set(next)
  }

  const closed = hi > 1 && chosen.length >= hi
  const open = useMemo(
    () => (hi === 0 || closed ? NONE : from.filter((id) => !sameName.has(id))),
    [hi, closed, from, sameName],
  )
  const marks = useMemo(() => markCards(own, open, chosen), [own, open, chosen])
  useCardMarks(marks, press, { toggles: true })

  // Permanents are pressed where they lie; only what the table does not draw is a picture here. A phone's window covers
  // the boards, so it holds all of the cards or none.
  const drawn = useDrawnCards(from)
  const inSight = useAllInSight(from)
  const { home } = useDecisionHome()
  const listed = useMemo(() => {
    // Of equal permanents in one stack the table draws the first, and one press takes any of them.
    const stacked = new Set(
      onPress
        ? equalCards(from, byId, badges).flatMap(({ ids }) => (ids.some((id) => drawn.has(id)) ? ids : []))
        : [],
    )
    const away = from.filter(
      (id) => !stacked.has(id) && (!drawn.has(id) || !pressedInPlace(byId.get(id)?.zone)),
    )
    return windowCards(from, away, inSight && away.length === 0, home === 'bar')
  }, [from, drawn, byId, home, onPress, badges, inSight])

  const inHand = useMemo(() => new Set(listed.length === 0 ? from : NONE), [listed, from])
  useHandKeys(inHand, press)

  const first = useRef<HTMLButtonElement>(null)
  // The answer the clock gives a "you may" is No.
  const refusal = useRef<HTMLButtonElement>(null)
  useDefaultFocus(may === undefined ? first : refusal)
  const refuse = (): void => void answer({ YesNo: false })
  usePromptKeys(may === undefined ? {} : { n: refuse })

  // A search whose cards go to two places: the order of the presses is the order of the places.
  const parting = useMemo(() => partingOf(asking), [asking])

  const isLegal = (ids: readonly ObjectId[]): boolean =>
    countFits(ids.length, bounds) &&
    (counts === undefined || isAllowed(counts, ids.length)) &&
    fitsCardsTotal(from, cardsTotal, ids)
  const legal = isLegal(chosen)
  const said = (counts === undefined ? asking?.question : undefined) ?? options.text ?? ''
  // What may be left is asked: "Sacrifice a land?" beside its No.
  const words = may === undefined ? said : said.replace(/\.$/u, '?')
  const ordered = putsInOrder(words, hi)
  const notes = useMemo<CardNotes>(() => {
    const marked = new Map<ObjectId, { label: string; words: string }>(
      targeted.map((id) => [id, { label: TARGETED_BADGE, words: TARGETED_BADGE }] as const),
    )
    if (ordered !== null)
      for (const [place, id] of chosen.entries())
        marked.set(id, { label: pressedWords(ordered, place), words: pressedWords(ordered, place) })
    return marked
  }, [targeted, ordered, chosen])
  useCardNotes(notes)
  // The rest of looked-at cards goes as it lies with the main answer; a button beside it asks for their order.
  const restOrder = ordersRest(words, asking?.text ?? '', hi, total)
  const confirm = (ids: readonly ObjectId[], orderRest = false): void => {
    if (!isLegal(ids)) return
    const clash = clashWarning({
      chosen: ids,
      clashing: targeted,
      source: source?.name,
      objects: (id) => byId.get(id),
      all: targeted.every((id) => ids.includes(id)),
    })
    if (clash !== null) {
      setWarning(clash)
      return
    }
    if (ordered !== null) keepOrder(session, options.source, ids)
    else if (restOrder && !orderRest) keepOrder(session, options.source, 'as they lie')
    answer(partedAnswer(parting, ids))
  }
  const totalWords = cardsTotalWords(from, cardsTotal, chosen)
  const asker = askerWords(source?.name)
  // Cards that say how often a cost is paid are asked in the place of the number, whose question `asking` holds.
  const left = counts === undefined ? undefined : xLeftWords(xLeftAt(counts, chosen.length))
  const unpaid = unpaidWords(counts, chosen.length)
  const heard =
    chosen.length === 0
      ? cardsSpoken(words === '' ? null : cardsRule(bounds, total), cardKeysWords(total))
      : totalWords !== '' && !legal
        ? totalWords
        : cardsProgress(asker, chosen.length, bounds)
  // The question stays while cards are chosen: the count beside the answers and the main answer tell how far they are.
  const text =
    warning !== null ? (
      <CostTargetText warning={warning} />
    ) : parting !== null && chosen.length > 0 ? (
      partedSentence(
        asker,
        chosen.map((id) => byId.get(id)?.name ?? 'A card'),
        parting,
        hi,
      )
    ) : chosen.length > 0 && (unpaid !== '' || hi === 0) ? (
      cardsProgress(asker, chosen.length, bounds, unpaid)
    ) : (
      <>
        {cardsAsk(
          asker,
          parting !== null ? partingRule(parting, bounds) : words === '' ? cardsTitle(bounds, total) : words,
        )}
        {ordered === null
          ? null
          : ordered === 'top'
            ? ' The first you press is drawn first.'
            : ' They lie in the order you press them.'}
        <span className="sr-only"> {heard}</span>
      </>
    )
  // What the main answer does, with the number it waits for until that many are chosen.
  const take = takeLabel(words, Math.max(chosen.length, bounds.lo))
  const none = chosen.length === 0 && bounds.lo === 0 && total > 0
  const progress =
    (total > 0 && hi > 0 ? ` · ${chosen.length} chosen` : '') +
    (totalWords === '' ? '' : ` · ${totalWords}`) +
    (left === undefined ? '' : ` · ${left}`)

  const run = may === undefined ? undefined : asking?.run
  const { no } = yesNoLabels(asking?.yes, asking?.no)
  return (
    <PromptLayout
      text={text}
      meter={run === undefined ? undefined : <RunDots index={run.index} count={run.entries.length} />}
      standing={
        may === undefined || ability === null ? undefined : (
          <AlwaysAnswer ability={ability} noYes={false} onAlways={(yes) => void answer({ YesNo: yes })} />
        )
      }
      // The cards are in the centre overlay where there is no column: a sheet over the hand keeps out of the way.
      folded
      choices={
        <>
          <CardChoices
            quick={<QuickSelect row={quick} onSet={setQuick} />}
            cards={listed}
            chosen={chosen}
            closed={closed}
            shut={sameName}
            labels={labels}
            objects={byId}
            onPress={press}
            label="Cards to choose from"
            keys
            single={hi === 1}
            focusFirst={first}
            search={searching}
            rest={quick.stands ? QUICK_ROW_REM : 0}
            badges={badges}
          />
        </>
      }
    >
      {warning !== null ? (
        <CostTargetAnswers
          anyway="Pay anyway"
          onAnyway={() => answer({ ChooseCards: [...chosen] })}
          onBack={() => setWarning(null)}
        />
      ) : (
        <>
          {onPress ? (
            min === 0 && may === undefined ? (
              <Button
                variant="outline"
                className="h-10 px-4"
                data-slot="no-card"
                onClick={() => void answer({ ChooseCards: [] })}
              >
                {noneLabel(words)}
              </Button>
            ) : null
          ) : !legal &&
            (may !== undefined || lastPickAnswers({ ...options, min: bounds.lo, max: hi })) ? null : (
            // The last card answers a cost, so Confirm comes only for what a button chose. Nothing chosen says what that
            // does, and quietly: a press meant for the main button that stood here a moment ago must not throw the search
            // away. The width holds either word, so nothing moves with the first pick.
            <Button
              variant={none ? 'outline' : 'default'}
              aria-label={none || take === null ? undefined : `Confirm: ${take}`}
              className={cn('h-9 px-4', bounds.lo === 0 && 'min-w-32')}
              disabled={!legal}
              onClick={() => confirm(chosen)}
            >
              {none ? noneLabel(words) : (take ?? 'Confirm')}
            </Button>
          )}
          {restOrder ? (
            <Button
              variant="outline"
              className="h-9 px-4"
              data-slot="order-rest"
              aria-label={`${take ?? 'Confirm'}, then order the rest`}
              disabled={!legal}
              onClick={() => confirm(chosen, true)}
            >
              Order the rest
            </Button>
          ) : null}
          {parting !== null && hi > parting.first ? (
            <Button
              variant="outline"
              className="h-9 px-4"
              data-slot="swap-places"
              disabled={chosen.length <= parting.first}
              // The card chosen last goes to the first place; with two cards that swaps them.
              onClick={() => setQuick([...chosen.slice(-1), ...chosen.slice(0, -1)])}
            >
              Swap
            </Button>
          ) : null}
          {may === undefined ? null : (
            <Button
              ref={refusal}
              variant="outline"
              className="h-auto min-h-10 min-w-24 px-4 whitespace-normal"
              data-answer="no"
              aria-label={no}
              aria-keyshortcuts="N"
              onClick={refuse}
            >
              {no}
              <KeyHint>N</KeyHint>
            </Button>
          )}
          {options.can_cancel === true ? (
            <UndoButton zone={source?.zone} className="h-9 px-4" onUndo={() => void answer('Undo')} />
          ) : null}
        </>
      )}
      {onPress ? (
        // No button answers it, so the place of the buttons says where the answer is.
        listed.length === 0 && warning === null ? (
          <p data-slot="press-hint" aria-hidden="true" className="text-sm text-muted-foreground">
            Press one on the table.
          </p>
        ) : null
      ) : (
        <p
          data-slot="cards-count"
          aria-hidden="true"
          className="text-xs font-medium text-muted-foreground tabular-nums"
        >
          {/* Where the total is what must be reached, a number of cards would only mislead. */}
          {cardsTotal?.least === true ? totalWords : `${cardsRule(bounds, total)}${progress}`}
        </p>
      )}
    </PromptLayout>
  )
}

/**
 * ChooseCards: a pick from a list, or, when the cards are the top of a library and the question is the engine's scry
 * or surveil ("Put any number of the cards on the bottom of your library."), the split of those cards into the pile
 * that stays on top and the pile that goes away (`ScryCards`). Both answer with the cards chosen.
 */
export const ChooseCardsPrompt: PromptComponent<'ChooseCards'> = ({ options }) => {
  const { asking } = usePrompt()
  const parts = useMemo(() => costParts(options, asking), [options, asking])
  const from = useMemo(() => distinctCards(options.from), [options.from])
  const zones = useObjects(from).map((object) => object?.zone)
  const kind = awayOf(options, from.length, zones)
  if (parts !== null) return <TargetParts parts={parts} />
  return kind === null ? <PickCards options={options} /> : <ScryCards options={options} kind={kind} />
}
