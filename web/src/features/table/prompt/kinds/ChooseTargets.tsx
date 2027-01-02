import { takeLabel } from '../cardsText'
import { anchor } from '@/features/learn/anchors'
import { Check } from 'lucide-react'
import { useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import { CHOSEN_BUTTON } from '../../ChosenMark'
import { usePlay } from '@/features/game/gameContext'
import type { BarredTarget, ObjectId, Target, TargetChoice } from '@/protocol/generated'
import { costPips } from '../../cardModel'
import { SIZE } from '../../cardSize'
import { ManaPips } from '../../ManaPips'
import { useSeatNamer } from '../../names'
import { CardChoices } from '../CardChoices'
import { uniqueNames } from '../combatText'
import { equalCards, equalNames } from '../equalCards'
import { ShareRow } from '../ShareRow'
import {
  givenOf,
  joins,
  lethalFor,
  pressedShare,
  restGiven,
  restWords,
  sharedNoun,
  shareOf,
  sharesFit,
  sharesSentence,
  shareTip,
  shareWords,
  spareOf,
  withShare,
} from '../shares'
import type { ShareRule, Shares } from '../shares'
import { KeyHint } from '../KeyHint'
import { NUMBER_KEYS, numberKey } from '../choiceText'
import { usePromptKeys } from '../usePromptKeys'
import { barredTargetWords, withBarredNotes } from '../barredTargets'
import { markCards, useCardMarks } from '../marks'
import { useOwnCardIds } from '../ownCards'
import { totalFor } from '../numberChoice'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import {
  opponentsFirst,
  distinctTargets,
  likelySeats,
  fitsTaxes,
  fitsTotal,
  objectWords,
  sameTarget,
  subjectWords,
  targetKey,
  countedSentence,
  targetsProgress,
  targetsSentence,
  totalWords,
  fewerWords,
} from '../targetText'
import type { PromptComponent } from '../types'
import { UndoButton } from '../UndoButton'
import { PlayerFace } from '../PlayerFace'
import { TargetSeat } from '../TargetSeat'
import { laterPart } from '../../later'
import { QuickSelect } from '../QuickSelect'
import { useAllies } from '../useAllies'
import { QUICK_ROW_REM } from '../cardPrompts'
import { answersOnPress, answersWhenFull, lastPickAnswers, windowCards } from '../home'
import { useDecisionHome } from '../useDecisionHome'
import { useAllInSight, useDrawnCards } from '../drawnCards'
import { useTargetTips } from '../targetTip'
import { usePublishDefenders } from '../../combat/defender'
import { quickButtons } from '../quickSelect'
import { useObjects } from '../useCombatNames'
import { twinNumbers } from '../twins'
import { clashWarning, PAYS_COST_BADGE } from '../costTarget'
import type { ClashWarning } from '../costTarget'
import { CostTargetAnswers, CostTargetText } from '../CostTargetWarning'
import type { CardNotes } from '../marks'

const NO_IDS: readonly ObjectId[] = []
const NONE_BARRED: readonly BarredTarget[] = []

/**
 * One kind of target: the legal objects on the table are marked and a click, Enter or Space on one chooses it (again, takes
 * it back); every legal target is also offered under the sentence: a player as a button, an object as its card
 * picture (`CardChoices`), because a permanent may sit in a group, a graveyard, exile or the stack, where the table
 * draws no card to press. The chosen targets are listed with a button each to
 * take them back, Undo takes back the last one, and Confirm sends them once there are enough. A spell or an ability
 * can be backed out of with its Undo button or Escape, since nothing is paid yet; a triggered ability cannot, so it has
 * none and waits for a target. With room for several the quick selection buttons (`QuickSelect`) add every legal
 * target, the viewer's own or their teammates', or take all back. Targets that share an amount
 * (`divide`) take one of it with each press; the share stands on the target, with "dies" where it is lethal, a row each
 * changes it by number, and one button gives what is left. With a most for the total mana value the sentence tells the total so far, and a
 * target that would go over it is neither marked nor taken. Targets that X counts (`counts`) are asked in its place: the
 * sentence says the X and the total cost they make. A target that would leave a later one nothing to take (`barred`) is
 * dimmed on the table, says what is missing at its foot and when pressed, and the sentence names it.
 */
const OneSpecification: PromptComponent<'ChooseTargets'> = ({ options }) => {
  const { answer, asking, counts, id: decisionId } = usePrompt()
  const own = useOwnCardIds()
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const { min, max } = options
  // Targets that share an amount take their shares with the press (`shares.ts`); a single one takes it all.
  const divide = max > 1 ? (options.divide ?? undefined) : undefined
  const rule = useMemo<ShareRule>(
    () => ({ total: divide?.total ?? Number.POSITIVE_INFINITY, min, max, upTo: divide?.up_to === true }),
    [divide, min, max],
  )
  const noun = divide === undefined ? '' : sharedNoun(divide)
  // One target, or up to one, answers on the press: no Confirm (`answersOnPress`).
  const onPress = answersOnPress(options)
  const triggered = options.triggered === true

  const allies = useAllies()
  const legal = useMemo(() => distinctTargets(options.legal), [options.legal])
  const legalIds = useMemo(
    () => legal.flatMap((target) => ('Object' in target ? [target.Object.id] : [])),
    [legal],
  )
  const barred = options.barred ?? NONE_BARRED
  const barredIds = useMemo(
    () => barred.flatMap(({ target }) => ('Object' in target ? [target.Object.id] : [])),
    [barred],
  )
  const known = useObjects(
    useMemo(() => [options.source, ...legalIds, ...barredIds], [options.source, legalIds, barredIds]),
  )
  const source = known[0]
  const byId = useMemo(
    () => new Map(known.flatMap((object) => (object === undefined ? [] : [[object.id, object] as const]))),
    [known],
  )
  // Whose the targets are at the start: a permanent that changes hands moves none of them under the pointer.
  const [holders] = useState(
    () =>
      new Map(
        legal.flatMap((target) => {
          const seat = 'Object' in target ? byId.get(target.Object.id)?.controller : undefined
          return seat === undefined || !('Object' in target) ? [] : [[target.Object.id, seat] as const]
        }),
      ),
  )
  const harms = asking?.harms === true
  const seats = useMemo(() => likelySeats(harms, holders.values(), me, allies), [harms, holders, me, allies])
  // What harms its target offers the opponents' first, so the likely one is in sight at once.
  const offered = useMemo(() => {
    if (seats.length === 0) return legal
    const place = (target: Target): number => {
      const seat = 'Object' in target ? holders.get(target.Object.id) : undefined
      return seat === undefined ? seats.length : seats.indexOf(seat)
    }
    return legal.toSorted((a, b) => place(a) - place(b))
  }, [legal, seats, holders])
  const objectIds = useMemo(
    () => offered.flatMap((target) => ('Object' in target ? [target.Object.id] : [])),
    [offered],
  )

  // A target the cost of the same spell or ability takes is marked, and warned of once before it is sent (`costTarget.ts`).
  const paid = options.paid ?? NO_IDS
  const badges = useMemo(() => new Map(paid.map((id) => [id, PAYS_COST_BADGE] as const)), [paid])
  // Each legal target as its button names it; objects with the same name are numbered, equal ones together.
  const labels = useMemo(() => {
    const nameOf = (id: ObjectId): string => byId.get(id)?.name ?? 'an object'
    const names =
      divide === undefined
        ? equalNames(equalCards(objectIds, byId, badges), nameOf)
        : uniqueNames(objectIds.map((id) => ({ id, name: nameOf(id) })))
    const words = new Map<string, string>()
    for (const target of offered) {
      if ('Player' in target) {
        const name = seatName(target.Player)
        words.set(targetKey(target), target.Player === me ? `${name} (you)` : name)
        continue
      }
      const { id } = target.Object
      const object = byId.get(id)
      const name = names.get(id) ?? 'an object'
      words.set(targetKey(target), object === undefined ? name : objectWords(object, name, seatName))
    }
    return words
  }, [offered, objectIds, byId, seatName, me, divide, badges])
  const paidNotes = useMemo<CardNotes>(
    () =>
      withBarredNotes(
        new Map(paid.map((id) => [id, { label: PAYS_COST_BADGE, words: PAYS_COST_BADGE }] as const)),
        barred,
      ),
    [paid, barred],
  )
  // The targets in the order they were chosen, each with its share (one where nothing is divided), and the choices before.
  const [picked, setPicked] = useState<Shares>([])
  const [past, setPast] = useState<readonly Shares[]>([])
  const change = (next: Shares): void => {
    setPending(null)
    if (next === picked) return
    setPast([...past, picked])
    setPicked(next)
  }
  const notes = useMemo<CardNotes>(() => {
    if (divide === undefined) return paidNotes
    const all = new Map(paidNotes)
    for (const [target, share] of picked) {
      if (!('Object' in target)) continue
      const words = shareWords(share, lethalFor(divide, options.legal, target))
      all.set(target.Object.id, {
        label: words,
        words: `${share} ${noun}${words.endsWith('dies') ? ', dies' : ''}`,
      })
    }
    return all
  }, [divide, paidNotes, picked, options.legal, noun])
  const say = useMemo(
    () =>
      divide === undefined
        ? undefined
        : (target: Target) =>
            shareTip(
              noun,
              lethalFor(divide, options.legal, target),
              shareOf(picked, target),
              spareOf(picked, rule),
            ),
    [divide, noun, options.legal, picked, rule],
  )
  useTargetTips(decisionId, offered, notes, say)
  const [pending, setPending] = useState<{ warning: ClashWarning; targets: Shares } | null>(null)
  const answerOf = (shares: Shares): TargetChoice =>
    divide === undefined || shares.length === 0
      ? { Targets: shares.map(([target]) => target) }
      : { Shares: shares.map(([target, share]) => [target, share]) }
  const send = (shares: Shares): void => {
    const targets = shares.map(([target]) => target)
    const ids = targets.flatMap((target) => ('Object' in target ? [target.Object.id] : []))
    const warning = clashWarning({
      chosen: ids,
      clashing: paid,
      source: source?.name,
      objects: (id) => byId.get(id),
      all: ids.length === targets.length && ids.every((id) => paid.includes(id)),
    })
    if (warning === null) answer({ ChooseTargets: answerOf(shares) })
    else setPending({ warning, targets: shares })
  }
  const labelOf = (target: Target): string => labels.get(targetKey(target)) ?? 'a target'
  // Targets on the table are pressed there; only the ones it does not draw (a graveyard, the stack, exile) are pictures
  // here, or all of them where the window covers the boards.
  const drawn = useDrawnCards(objectIds)
  const inSight = useAllInSight(objectIds)
  const { home } = useDecisionHome()
  const offTable = useMemo(
    () =>
      windowCards(
        objectIds,
        objectIds.filter((id) => !drawn.has(id)),
        inSight,
        home === 'bar',
      ),
    [objectIds, drawn, inSight, home],
  )
  // Twins are numbered over every legal object, as the labels are, so a picture and its label agree.
  const twins = useMemo(
    () =>
      twinNumbers(
        divide === undefined ? equalCards(objectIds, byId, badges).map(({ head }) => head) : objectIds,
        byId,
      ),
    [divide, objectIds, byId, badges],
  )
  const self = usePlay((state) => state.seat)
  const players = useMemo(
    () =>
      opponentsFirst(
        offered.flatMap((target) => ('Player' in target ? [target] : [])),
        self,
        allies,
      ),
    [offered, self, allies],
  )
  const cardLabels = useMemo(
    () =>
      new Map(
        offered.flatMap((target) =>
          'Object' in target
            ? [[target.Object.id, labels.get(targetKey(target)) ?? 'a target'] as const]
            : [],
        ),
      ),
    [offered, labels],
  )

  const chosen = useMemo(() => picked.map(([target]) => target), [picked])
  const has = (target: Target): boolean => shareOf(picked, target) > 0
  // With room for one a click on another target changes the choice; with room for several a full choice is closed.
  const closed = max > 1 && !joins(picked, rule)
  // A most for the total mana value, or for what the targets add to the cost: a target that would take the chosen ones
  // over it cannot be added.
  const total = options.total ?? undefined
  const fits = (target: Target, current: readonly Target[]): boolean =>
    fitsTotal(options.legal, total, current, target) && fitsTaxes(options.ce7_why, current, target)
  const pick = (target: Target): void => {
    if (divide !== undefined) {
      if (has(target) || fits(target, chosen)) change(pressedShare(picked, target, rule))
    } else if (has(target)) change(picked.filter(([other]) => !sameTarget(other, target)))
    else if (max === 1) change([[target, 1]])
    else if (fits(target, chosen) && chosen.length < max) change([...picked, [target, 1]])
  }
  // The press of a target answers when it is the only one to choose; otherwise it is added to the choice.
  const choose = (target: Target): void => {
    if (onPress) {
      send([[target, 1]])
      return
    }
    // The press that gives out the last of a shared amount answers while the cast can be taken back; a trigger's shares
    // wait for Confirm.
    if (divide !== undefined && options.can_cancel === true && (has(target) || fits(target, chosen))) {
      const next = pressedShare(picked, target, rule)
      if (givenOf(next) > givenOf(picked) && givenOf(next) === rule.total && sharesFit(next, rule)) {
        send(next)
        return
      }
    }
    pick(target)
    // The last target of an exact or full number answers while the cast can be taken back (`answersWhenFull`).
    if (
      divide === undefined &&
      !has(target) &&
      !closed &&
      fits(target, chosen) &&
      answersWhenFull(options, chosen.length + 1, offered.length)
    )
      send([...picked, [target, 1]])
  }
  // A player target is pressed on its pod or tile too, which wear the legal mark and a "Target" tag (`promptBand.css`).
  const playerSeats = useMemo(
    () => players.flatMap((target) => ('Player' in target ? [target.Player] : [])),
    [players],
  )
  const lastPlayer = chosen.findLast((target) => 'Player' in target)
  usePublishDefenders(
    playerSeats,
    lastPlayer !== undefined && 'Player' in lastPlayer ? lastPlayer.Player : null,
    (seat) => choose({ Player: seat }),
  )
  // A Focus tile says how many legal targets its board holds that the table does not draw.
  const tileCounts = useMemo(() => {
    const counts = new Map<number, number>()
    for (const id of objectIds) {
      const seat = byId.get(id)?.controller
      if (seat === undefined || drawn.has(id) || byId.get(id)?.zone !== 'Battlefield') continue
      counts.set(seat, (counts.get(seat) ?? 0) + 1)
    }
    return counts
  }, [objectIds, byId, drawn])

  const chosenIds = useMemo(
    () => chosen.flatMap((target) => ('Object' in target ? [target.Object.id] : [])),
    [chosen],
  )
  const fittingIds = useMemo(
    () =>
      offered.flatMap((target) =>
        'Object' in target &&
        fitsTotal(options.legal, total, chosen, target) &&
        fitsTaxes(options.ce7_why, chosen, target)
          ? [target.Object.id]
          : [],
      ),
    [offered, options.legal, options.ce7_why, total, chosen],
  )
  const marks = useMemo(
    () =>
      markCards(barredIds.length === 0 ? own : [...own, ...barredIds], closed ? [] : fittingIds, chosenIds),
    [own, barredIds, closed, fittingIds, chosenIds],
  )
  const onCard = (id: ObjectId): void => {
    const target = offered.find((candidate) => 'Object' in candidate && candidate.Object.id === id)
    if (target !== undefined) choose(target)
  }
  useCardMarks(marks, onCard, { toggles: true })

  const subject = subjectWords(source?.name, triggered)
  const wording = options.wording ?? ''
  const sofar = { subject, wording, question: asking?.question, min, max, chosen: chosen.length }
  const sentence =
    counts !== undefined
      ? countedSentence(subject, wording, chosen.length, max, home === 'bar')
      : divide === undefined
        ? targetsSentence(sofar)
        : sharesSentence(subject, wording, noun, picked, rule)
  // The total so far, and why the engine offers fewer targets than the card allows.
  const barredName = (target: Target): string =>
    'Player' in target ? seatName(target.Player) : (byId.get(target.Object.id)?.name ?? 'an object')
  const totalText = [
    totalWords(options.legal, total, chosen),
    fewerWords(options.ce7_why),
    barredTargetWords(barred, barredName),
  ]
    .filter((words) => words !== '')
    .join(' ')
  const quick = quickButtons<Target>({
    legal: offered,
    chosen,
    // Shares are given press by press: there is no whole group to choose.
    max: divide === undefined ? max : 1,
    same: sameTarget,
    seatOf: (target) =>
      'Player' in target ? target.Player : (byId.get(target.Object.id)?.controller ?? null),
    me,
    allies,
    fits: (next) => {
      let current = chosen
      for (const target of next.slice(chosen.length)) {
        if (!fits(target, current)) return false
        current = [...current, target]
      }
      return true
    },
  })
  const rest =
    divide === undefined || givenOf(picked) === rule.total
      ? picked
      : restGiven(picked, rule, (target) => lethalFor(divide, options.legal, target))
  const shareBadges = useMemo(() => {
    if (divide === undefined) return badges
    const all = new Map<ObjectId, string>(badges)
    for (const [target, share] of picked) {
      if ('Object' in target)
        all.set(target.Object.id, shareWords(share, lethalFor(divide, options.legal, target)))
    }
    return all
  }, [divide, badges, picked, options.legal])
  const price =
    counts?.cost === undefined || chosen.length === 0
      ? undefined
      : totalFor(counts.cost, counts.per_x ?? 0, chosen.length)
  const asked =
    price !== undefined ? (
      <>
        {sentence} Total cost{' '}
        <ManaPips
          pips={costPips(price)}
          sizeClass={SIZE.compact.pip}
          label="Total cost"
          className="inline-flex align-middle"
        />
      </>
    ) : totalText === '' ? (
      sentence
    ) : (
      `${sentence} ${totalText}`
    )
  const heard =
    counts === undefined && divide === undefined && asking?.question !== undefined
      ? targetsProgress(sofar)
      : ''
  const text =
    pending !== null ? (
      <CostTargetText warning={pending.warning} />
    ) : heard === '' ? (
      asked
    ) : (
      <>
        {asked}
        <span className="sr-only"> {heard}</span>
      </>
    )

  // Over the rows of the shares where the panel shows them, else beside Confirm.
  const giveRest =
    divide === undefined || chosen.length === 0 ? null : (
      <Button
        size={home === 'panel' ? 'sm' : 'default'}
        variant="outline"
        data-slot="give-rest"
        aria-disabled={rest === picked || undefined}
        className="aria-disabled:opacity-50 pointer-coarse:h-11"
        onClick={() => change(rest)}
      >
        {restWords(picked, rest, divide.total, (target) => lethalFor(divide, options.legal, target))}
      </Button>
    )

  // A phone's bar has no line for a list over its answers. Where a press on a player answers, the players stand among
  // the answers; otherwise the pods and the cards take the presses, say what each has, and Undo takes a press back.
  // The players take the number keys where no list of cards has them.
  const keyed = offTable.length === 0
  usePromptKeys(
    Object.fromEntries(
      (keyed ? players : []).slice(0, NUMBER_KEYS.length).flatMap((target, place) => {
        const key = numberKey(place)
        const open = has(target) || (!closed && fits(target, chosen))
        return key === undefined || !open ? [] : [[key, () => choose(target)] as const]
      }),
    ),
  )
  const noRoom = home === 'bar' && offTable.length === 0
  const playerButtons = players.map((target, place) => {
    const chosenNow = has(target)
    const key = keyed ? numberKey(place) : undefined
    return (
      <Button
        key={targetKey(target)}
        size="sm"
        variant="outline"
        aria-pressed={chosenNow}
        aria-keyshortcuts={key}
        disabled={(closed || !fits(target, chosen)) && !chosenNow}
        onClick={() => choose(target)}
        className={chosenNow ? CHOSEN_BUTTON : undefined}
      >
        {chosenNow ? <Check aria-hidden="true" strokeWidth={3} /> : null}
        {'Player' in target ? <PlayerFace seat={target.Player} /> : null}
        <span className="min-w-0 truncate">{labelOf(target)}</span>
        {'Player' in target && home === 'bar' && !noRoom ? <TargetSeat seat={target.Player} /> : null}
        {divide !== undefined && chosenNow ? ` · ${shareOf(picked, target)}` : null}
        {key === undefined ? null : <KeyHint>{key}</KeyHint>}
      </Button>
    )
  })
  const playersAnswer = noRoom && onPress && pending === null
  // Where the last press answers there is nothing to confirm; only what a button chose for the player waits for it.
  const ready = divide === undefined ? chosen.length >= min : sharesFit(picked, rule)
  const answersLast = divide === undefined ? lastPickAnswers(options) : options.can_cancel === true

  // What the main answer does, with the number it waits for until that many are chosen.
  const take = divide === undefined ? takeLabel(asking?.question ?? '', Math.max(chosen.length, min)) : null

  return (
    <PromptLayout
      text={text}
      // The targets are on the table or in the centre overlay: a sheet over the hand keeps out of the way.
      folded
      choices={
        <>
          {tileCounts.size === 0 ? null : (
            <style data-slot="tile-target-counts">
              {[...tileCounts]
                .map(
                  ([seat, count]) =>
                    `[data-seat-tile='${seat}']::after{content:'${count} ${count === 1 ? 'target' : 'targets'} here'}`,
                )
                .join('')}
            </style>
          )}
          <CardChoices
            quick={<QuickSelect row={quick} onSet={(next) => change(next.map((target) => [target, 1]))} />}
            cards={offTable}
            chosen={chosenIds}
            closed={closed}
            labels={cardLabels}
            objects={byId}
            onPress={onCard}
            label="Legal targets"
            badges={shareBadges}
            twins={twins}
            single={max === 1}
            alone={divide !== undefined}
            {...(harms ? { seats } : {})}
            rest={quick.stands ? QUICK_ROW_REM : 0}
            lead={
              players.length === 0 || noRoom ? undefined : (
                // The players stand on a line of their own over the cards, so a player never reads as a card.
                <div
                  role="group"
                  aria-label="Players"
                  data-slot="player-targets"
                  className="flex flex-wrap items-center gap-2"
                >
                  <span aria-hidden="true" className="text-xs text-muted-foreground">
                    Players
                  </span>
                  {playerButtons}
                </div>
              )
            }
          />
          {home === 'panel' ? giveRest : null}
          {divide === undefined || chosen.length === 0 || noRoom ? null : (
            <ul
              aria-label="Your targets and their shares"
              data-slot="chosen-shares"
              // A low dock has no room under the question: the card shows its share, a press gives more, Undo takes it back.
              className="grid low:hidden max-h-64 basis-full gap-1.5 overflow-y-auto"
            >
              {picked.map(([target, share]) => {
                const words = shareWords(share, lethalFor(divide, options.legal, target))
                return (
                  <ShareRow
                    key={targetKey(target)}
                    target={target}
                    label={labelOf(target)}
                    share={share}
                    min={0}
                    max={share + spareOf(picked, rule)}
                    note={words.endsWith('dies') ? 'dies' : undefined}
                    onChange={(wanted) => change(withShare(picked, target, wanted, rule))}
                  />
                )
              })}
            </ul>
          )}
          {divide !== undefined || chosen.length === 0 || noRoom ? null : (
            <ul
              aria-label="Your targets"
              data-slot="chosen-targets"
              className="grid max-h-44 basis-full gap-1 overflow-y-auto"
            >
              {chosen.map((target) => (
                <li key={targetKey(target)} className="flex items-center justify-between gap-2 text-sm">
                  <span className="min-w-0">{labelOf(target)}</span>
                  <Button
                    size="sm"
                    variant="ghost"
                    aria-label={`Remove ${labelOf(target)}`}
                    onClick={() => pick(target)}
                  >
                    Remove
                  </Button>
                </li>
              ))}
            </ul>
          )}
        </>
      }
    >
      {playersAnswer && players.length > 0 ? (
        <div role="group" aria-label="Players" data-slot="player-answers">
          {playerButtons}
        </div>
      ) : null}
      {pending !== null ? (
        <CostTargetAnswers
          anyway="Target anyway"
          onAnyway={() => answer({ ChooseTargets: answerOf(pending.targets) })}
          onBack={() => setPending(null)}
        />
      ) : onPress ? (
        // One target answers on its press; "up to one" may still choose none.
        min === 0 ? (
          <Button
            variant="outline"
            className="h-10 px-4"
            data-slot="no-target"
            onClick={() => answer({ ChooseTargets: { Targets: [] } })}
          >
            {options.keeps === true ? 'Keep the target' : 'Choose none'}
          </Button>
        ) : null
      ) : (
        <>
          {!ready && answersLast ? null : (
            <Button
              {...anchor('targets.confirm')}
              aria-label={
                take === null || counts !== undefined || (chosen.length === 0 && min === 0)
                  ? undefined
                  : `Confirm targets: ${take}`
              }
              // Choosing none is quiet, so it is not taken for the way on.
              variant={chosen.length === 0 && min === 0 ? 'outline' : 'default'}
              className="h-10 min-w-34 px-4"
              disabled={!ready}
              onClick={() => send(picked)}
            >
              {counts !== undefined
                ? `Confirm X = ${chosen.length}`
                : chosen.length === 0 && min === 0
                  ? 'Choose none'
                  : (take ?? 'Confirm targets')}
            </Button>
          )}
          {home === 'panel' ? null : giveRest}
          <Button
            variant="outline"
            className="h-10 px-4"
            disabled={divide === undefined ? chosen.length === 0 : past.length === 0}
            onClick={() => {
              setPicked(divide === undefined ? picked.slice(0, -1) : (past.at(-1) ?? []))
              setPast(past.slice(0, -1))
              setPending(null)
            }}
          >
            Undo
          </Button>
        </>
      )}
      {options.can_cancel && pending === null ? (
        <UndoButton zone={source?.zone} onUndo={() => void answer('Undo')} />
      ) : null}
    </PromptLayout>
  )
}

/** The question of several kinds of target, which few cards ask: it loads right behind the table. */
const SEVERAL_KINDS = laterPart('SeveralKinds')

/** ChooseTargets: one kind of target, or every kind the spell or ability asks for in one question (`SeveralKinds`). */
export const ChooseTargetsPrompt: PromptComponent<'ChooseTargets'> = ({ options }) => {
  const { asking } = usePrompt()
  return (asking?.later ?? []).length === 0 ? (
    <OneSpecification options={options} />
  ) : (
    <SEVERAL_KINDS.Part options={options} />
  )
}
