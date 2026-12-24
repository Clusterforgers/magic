import { useContext, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Button } from '@/components/ui/button'
import type { ObjectId } from '@/protocol/generated'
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
  pressedCard,
} from '../cardsText'
import { CardChoices } from '../CardChoices'
import { useJustOpened } from '../carryOver'
import { ChoiceOverlayContext } from '../choiceOverlay'
import { useDrawnCards } from '../drawnCards'
import { likelyFirst } from '../searchOrder'
import { useCoarsePointer } from '../../useCoarsePointer'
import { cardsTotalWords, fitsCardsTotal, overTotal } from '../cardsTotal'
import { askerWords } from '../choiceText'
import { equalCards, equalNames } from '../equalCards'
import { inLibrary, splitOf } from '../lookText'
import { markCards, useCardMarks, useCardNotes } from '../marks'
import type { CardNotes } from '../marks'
import { clashWarning, TARGETED_BADGE } from '../costTarget'
import type { ClashWarning } from '../costTarget'
import { CostTargetAnswers, CostTargetText } from '../CostTargetWarning'
import { useOwnCardIds } from '../ownCards'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { useObjects } from '../useCombatNames'
import { QuickSelect } from '../QuickSelect'
import { useAllies } from '../useAllies'
import { QUICK_ROW_REM } from '../cardPrompts'
import { quickButtons } from '../quickSelect'
import { usePlay } from '@/features/game/gameContext'
import { answersWhenFull } from '../home'
import { useDefaultFocus } from '../usePromptKeys'
import { ScryCards } from './ScryCards'

const NONE: readonly ObjectId[] = []
/** Up to this many cards are pressed on the table alone; more get the window with its search. */
const ON_TABLE_MOST = 12

/**
 * The pick of cards from a list (a discard, a sacrifice, a search). The cards on offer are drawn from the
 * views, in a grid that scrolls inside itself, and are chosen by a click, Enter or Space, or the number keys; the
 * cards of the table that are on offer are marked the way targets are. With room for one a press on another card
 * changes the choice, with room for several a full choice closes the rest, and Confirm waits until the number is
 * legal. A long list and a search of a library get a search box. The choice goes in the order it was made. The
 * server's answer at the deadline is the first `min` cards of the list, so focus starts on the first card, or on the
 * search box of a search of a library. Cards picked for the cost of a spell or ability being announced can be backed
 * out of with Undo or Escape, which pays nothing; there the last card of an exact or full number answers
 * (`answersWhenFull`). With room for several the quick selection buttons (`QuickSelect`) add
 * every card, the viewer's own or their teammates', or take all back. Cards the table draws are pressed there with no
 * window; a search lists the likely cards first, and one for a single card is answered by the press.
 */
const PickCards: PromptComponent<'ChooseCards'> = ({ options }) => {
  const { answer, asking, selection } = usePrompt()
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
  // that card is put back; with a total, a card that would take the chosen ones over it is closed.
  const cardsTotal = options.total
  const sameName = useMemo(() => {
    const shut = overTotal(from, cardsTotal, chosen)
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
  }, [options.one_per_name, options.groups, chosen, from, byId, cardsTotal])
  // A pick that takes a target of the same spell or ability is warned of once, never refused (`costTarget.ts`).
  const targeted = options.targeted ?? NONE
  const badges = useMemo(() => new Map(targeted.map((id) => [id, TARGETED_BADGE] as const)), [targeted])
  const labels = useMemo(
    () => equalNames(equalCards(from, byId, badges), (id) => byId.get(id)?.name ?? 'A card'),
    [from, byId, badges],
  )
  const [warning, setWarning] = useState<ClashWarning | null>(null)
  const overlay = useContext(ChoiceOverlayContext)
  const touch = useCoarsePointer()
  // A search for one card is answered by the press itself where a pointer shows the card before it is pressed; a finger
  // sees it by its first press, so its second one sends. A number key only marks (`docs/ui-design.md`, Decisions).
  const takesOne = searching && hi === 1
  const justOpened = useJustOpened()
  const press = (id: ObjectId, byKey = false): void => {
    if (!fromSet.has(id) || sameName.has(id)) return
    setWarning(null)
    if (takesOne && !byKey && latest.current.includes(id)) {
      if (!justOpened()) confirm([id])
      return
    }
    const next = pressedCard(latest.current, id, hi)
    if (next === latest.current) return
    latest.current = next
    selection.set(next)
    if (takesOne && !byKey && !touch && !justOpened()) confirm(next)
    else if (answersWhenFull({ ...options, min: bounds.lo, max: hi }, next.length, total)) confirm(next)
  }

  // A whole quick choice keeps to the total, and to one card per name or group.
  const fitsQuick = (next: readonly ObjectId[]): boolean => {
    if (!fitsCardsTotal(from, cardsTotal, next)) return false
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

  // The likely cards of a search stand first, under the number keys.
  const seat = usePlay((state) => state.seat)
  const table = usePlay((state) => state.objectsById)
  const listed = useMemo(() => {
    if (!searching) return from
    const mine = Object.values(table).filter((object) => object !== undefined && object.controller === seat)
    return likelyFirst(from, byId, {
      lands: mine.filter((object) => object.zone === 'Battlefield' && object.types.includes('Land')),
      hand: mine.filter((object) => typeof object.zone === 'object' && 'Hand' in object.zone),
    })
  }, [searching, from, byId, table, seat])
  // Cards the table draws are pressed there, with no window over them; a phone draws too few of them at once.
  const drawn = useDrawnCards(from)
  const onTable =
    overlay !== null &&
    !overlay.phone &&
    !searching &&
    total > 0 &&
    total <= ON_TABLE_MOST &&
    drawn.size === total

  const closed = hi > 1 && chosen.length >= hi
  const open = useMemo(
    () => (hi === 0 || closed ? NONE : from.filter((id) => !sameName.has(id))),
    [hi, closed, from, sameName],
  )
  const marks = useMemo(() => markCards(own, open, chosen), [own, open, chosen])
  useCardMarks(marks, (id) => press(id), { toggles: true })

  const first = useRef<HTMLButtonElement>(null)
  useDefaultFocus(first)

  const isLegal = (ids: readonly ObjectId[]): boolean =>
    countFits(ids.length, bounds) && fitsCardsTotal(from, cardsTotal, ids)
  const legal = isLegal(chosen)
  const notes = useMemo<CardNotes>(
    () => new Map(targeted.map((id) => [id, { label: TARGETED_BADGE, words: TARGETED_BADGE }] as const)),
    [targeted],
  )
  useCardNotes(notes)
  const confirm = (ids: readonly ObjectId[]): void => {
    if (!isLegal(ids)) return
    const clash = clashWarning({
      chosen: ids,
      clashing: targeted,
      source: source?.name,
      objects: (id) => byId.get(id),
      all: targeted.every((id) => ids.includes(id)),
    })
    if (clash === null) answer({ ChooseCards: [...ids] })
    else setWarning(clash)
  }
  // A search that may find nothing says so on its button until a card is chosen.
  const finds = !searching || !legal || chosen.length > 0
  const asker = askerWords(source?.name)
  const words = asking?.question ?? options.text ?? ''
  const text =
    warning !== null ? (
      <CostTargetText warning={warning} />
    ) : chosen.length === 0 ? (
      <>
        {cardsAsk(asker, words === '' ? cardsTitle(bounds, total) : words)}
        <span className="sr-only">
          {' '}
          {cardsSpoken(words === '' ? null : cardsRule(bounds, total), cardKeysWords(total))}
        </span>
      </>
    ) : (
      cardsProgress(asker, chosen.length, bounds)
    )
  const totalWords = cardsTotalWords(from, cardsTotal, chosen)
  const progress =
    (total > 0 && hi > 0 ? ` · ${chosen.length} chosen` : '') + (totalWords === '' ? '' : ` · ${totalWords}`)

  return (
    <PromptLayout
      text={text}
      // The cards are in the centre overlay where there is no column: a sheet over the hand keeps out of the way.
      folded
      choices={
        onTable ? (
          <QuickSelect row={quick} onSet={setQuick} />
        ) : (
          <CardChoices
            quick={<QuickSelect row={quick} onSet={setQuick} />}
            cards={listed}
            chosen={chosen}
            closed={closed}
            shut={sameName}
            labels={labels}
            objects={byId}
            onPress={press}
            onDone={() => {
              if (chosen.length === 0 || !legal) return false
              confirm(chosen)
              return true
            }}
            label="Cards to choose from"
            keys
            single={hi === 1}
            focusFirst={first}
            search={searching}
            rest={quick.stands ? QUICK_ROW_REM : 0}
            badges={badges}
          />
        )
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
          <Button
            className="h-9 px-4"
            disabled={!legal}
            {...(finds ? {} : { 'aria-label': 'Confirm: take nothing' })}
            onClick={() => confirm(chosen)}
          >
            {finds ? 'Confirm' : 'Take nothing'}
          </Button>
          {options.can_cancel === true ? (
            <UndoButton zone={source?.zone} className="h-9 px-4" onUndo={() => void answer('Undo')} />
          ) : null}
        </>
      )}
      <p
        data-slot="cards-count"
        aria-hidden="true"
        className="text-xs font-medium text-muted-foreground tabular-nums"
      >
        {cardsRule(bounds, total)}
        {progress}
      </p>
    </PromptLayout>
  )
}

/**
 * ChooseCards: a pick from a list, or, when the question splits the cards in two (a surveil, two piles; `splitOf`), two
 * trays (`ScryCards`). Both answer with the cards chosen.
 */
export const ChooseCardsPrompt: PromptComponent<'ChooseCards'> = ({ options }) => {
  const from = useMemo(() => distinctCards(options.from), [options.from])
  const zones = useObjects(from).map((object) => object?.zone)
  const split = splitOf(options, from.length, zones)
  return split === null ? <PickCards options={options} /> : <ScryCards options={options} split={split} />
}
