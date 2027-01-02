import { useCallback, useEffect, useMemo, useState } from 'react'
import { Button } from '@/components/ui/button'
import { usePlay } from '@/features/game/gameContext'
import type {
  Answer,
  AnnouncedStep,
  BarredTarget,
  ObjectId,
  Target,
  TargetOptions,
} from '@/protocol/generated'
import { usePublishDefenders } from '../../combat/defender'
import { useSeatNamer } from '../../names'
import { barredTargetWords, withBarredNotes } from '../barredTargets'
import { CardChoices } from '../CardChoices'
import { NUMBER_KEYS, numberKey } from '../choiceText'
import { CostTargetAnswers, CostTargetText } from '../CostTargetWarning'
import { clashWarning, PAYS_COST_BADGE } from '../costTarget'
import type { ClashWarning } from '../costTarget'
import { publishBadges } from '../detail/boardBadges'
import { useOpenClauses } from '../detail/openClauses'
import { useDrawnCards, useAllInSight } from '../drawnCards'
import { equalCards, equalNames } from '../equalCards'
import { windowCards } from '../home'
import { KeyHint } from '../KeyHint'
import { markCards, useCardMarks } from '../marks'
import type { CardNotes } from '../marks'
import { useOwnCardIds } from '../ownCards'
import { PlayerFace } from '../PlayerFace'
import { PromptContext, usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import {
  openClauses,
  partFor,
  partsAnswer,
  partsClause,
  partsFull,
  partsReady,
  partsSentence,
  partRoles,
  partTip,
  paidTargets,
  pressedTarget,
  targetParts,
} from '../targetParts'
import type { Chosen, TargetPart } from '../targetParts'
import { TargetSeat } from '../TargetSeat'
import { distinctTargets, objectWords, opponentsFirst, subjectWords, targetKey } from '../targetText'
import { useTargetTips } from '../targetTip'
import { twinNumbers } from '../twins'
import { UndoButton } from '../UndoButton'
import { useAllies } from '../useAllies'
import { useObjects } from '../useCombatNames'
import { useDecisionHome } from '../useDecisionHome'
import { usePromptKeys } from '../usePromptKeys'

/** Where the steps back of the chips this question adds begin, far past those of any announcement. */
const LOCAL_BACK = 1_000_000

/** On a card one kind has taken and another may take too. */
const AGAIN_BADGE = 'Chosen once'

const idsOf = (targets: readonly Target[]): ObjectId[] =>
  targets.flatMap((target) => ('Object' in target ? [target.Object.id] : []))

/**
 * ChooseTargets for a spell or an ability with several kinds of targets ("Destroy target artifact. Return target card to
 * your hand."): the question of one target with more of it. Every legal target of every kind is marked, a press gives it
 * to the first kind still open that takes it, its chip stands with the other steps and takes it back, and the sentence
 * keeps the questions still open. The press that fills the last one answers; where fewer are allowed, Confirm does.
 * The card that pays a cost and the target after it are asked the same way (`costParts`).
 */
export function TargetParts({ parts }: { parts: readonly TargetPart[] }) {
  const prompt = usePrompt()
  const { answer, asking, id: decisionId } = prompt
  const own = useOwnCardIds()
  const seatName = useSeatNamer()
  const me = usePlay((state) => state.seat)
  const allies = useAllies()
  const { home } = useDecisionHome()
  const [chosen, setChosen] = useState<Chosen>(() => parts.map(() => []))
  const [pending, setPending] = useState<{ warning: ClashWarning; chosen: Chosen } | null>(null)

  const legal = useMemo(() => distinctTargets(parts.flatMap(({ options }) => options.legal)), [parts])
  // A target one kind cannot take is barred only where no other kind takes it.
  const barred = useMemo<BarredTarget[]>(() => {
    const open = new Set(legal.map(targetKey))
    return parts.flatMap(({ options }) =>
      (options.barred ?? []).filter((one) => !open.has(targetKey(one.target))),
    )
  }, [parts, legal])
  const paid = useMemo(() => [...new Set(parts.flatMap(({ options }) => options.paid ?? []))], [parts])
  const objectIds = useMemo(() => idsOf(legal), [legal])
  const barredIds = useMemo(() => idsOf(barred.map(({ target }) => target)), [barred])
  const first = parts[0]?.options
  const sourceId = first?.source
  const known = useObjects(
    useMemo(
      () => [...(sourceId === undefined ? [] : [sourceId]), ...objectIds, ...barredIds],
      [sourceId, objectIds, barredIds],
    ),
  )
  const byId = useMemo(
    () => new Map(known.flatMap((object) => (object === undefined ? [] : [[object.id, object] as const]))),
    [known],
  )
  const source = sourceId === undefined ? undefined : byId.get(sourceId)
  const openIds = useMemo(
    () => idsOf(legal.filter((target) => partFor(parts, chosen, target) !== undefined)),
    [legal, parts, chosen],
  )
  const heldIds = useMemo(() => idsOf(chosen.flat()), [chosen])
  // A card that is chosen and still open takes the next press for another kind: it is lit as open, not ticked as done.
  const again = useMemo(() => heldIds.filter((id) => openIds.includes(id)), [heldIds, openIds])
  const chosenIds = useMemo(() => heldIds.filter((id) => !again.includes(id)), [heldIds, again])
  const costIds = useMemo(
    () => parts.flatMap(({ options, pays }) => (pays === true ? idsOf(options.legal) : [])),
    [parts],
  )
  const badges = useMemo(
    () =>
      costIds.length > 0
        ? partRoles(parts, chosen)
        : new Map([
            ...paid.map((id) => [id, PAYS_COST_BADGE] as const),
            ...again.map((id) => [id, AGAIN_BADGE] as const),
          ]),
    [parts, chosen, costIds, paid, again],
  )
  const cardLabels = useMemo(() => {
    const names = equalNames(equalCards(objectIds, byId, badges), (id) => byId.get(id)?.name ?? 'an object')
    return new Map(
      objectIds.map((id) => {
        const object = byId.get(id)
        const name = names.get(id) ?? 'an object'
        return [id, object === undefined ? name : objectWords(object, name, seatName)] as const
      }),
    )
  }, [objectIds, byId, badges, seatName])
  const twins = useMemo(
    () =>
      twinNumbers(
        equalCards(objectIds, byId, badges).map(({ head }) => head),
        byId,
      ),
    [objectIds, byId, badges],
  )
  const notes = useMemo<CardNotes>(
    () =>
      withBarredNotes(
        new Map(
          // A label on every card that can pay would hide its name on a phone: its foot says it (`publishBadges`).
          [...badges].map(
            ([id, words]) => [id, costIds.length > 0 ? { words } : { label: words, words }] as const,
          ),
        ),
        barred,
      ),
    [badges, barred, costIds],
  )
  const say = useCallback((target: Target) => partTip(parts, chosen, target), [parts, chosen])
  useTargetTips(decisionId, legal, notes, say)
  useEffect(() => {
    if (costIds.length === 0) return
    publishBadges(
      [...badges].flatMap(([id, words]) =>
        words === PAYS_COST_BADGE ? [{ id, label: 'pays', tone: 'pays' as const }] : [],
      ),
    )
    return () => publishBadges([])
  }, [badges, costIds])

  useOpenClauses(useMemo(() => openClauses(parts, chosen), [parts, chosen]))

  const change = (next: Chosen): void => {
    setPending(null)
    setChosen(next)
  }
  const send = (next: Chosen): void => {
    const joint = parts.some(({ pays }) => pays === true)
    const targets = next.filter((_, at) => parts[at]?.pays !== true).flat()
    const ids = idsOf(targets)
    const warning = clashWarning({
      chosen: ids,
      clashing: joint ? idsOf(paidTargets(parts, next)) : paid,
      source: source?.name,
      objects: (id) => byId.get(id),
      all: ids.length === targets.length && ids.every((id) => paid.includes(id)),
    })
    if (warning === null) answer(partsAnswer(parts, next))
    else setPending({ warning, chosen: next })
  }
  const choose = (target: Target): void => {
    const next = pressedTarget(parts, chosen, target)
    if (next === chosen) return
    change(next)
    if (partFor(parts, chosen, target) !== undefined && partsFull(parts, next)) send(next)
  }
  const onCard = (id: ObjectId): void => {
    const target = legal.find((one) => 'Object' in one && one.Object.id === id)
    if (target !== undefined) choose(target)
  }

  const shut = useMemo(() => {
    const open = new Set([...openIds, ...chosenIds])
    return new Set(objectIds.filter((id) => !open.has(id)))
  }, [objectIds, openIds, chosenIds])
  const marks = useMemo(
    () => markCards([...own, ...barredIds, ...shut], openIds, chosenIds),
    [own, barredIds, shut, openIds, chosenIds],
  )
  useCardMarks(marks, onCard, { toggles: true })
  const drawn = useDrawnCards(objectIds)
  const inSight = useAllInSight(objectIds)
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

  const players = useMemo(
    () =>
      opponentsFirst(
        legal.flatMap((target) => ('Player' in target ? [target] : [])),
        me,
        allies,
      ),
    [legal, me, allies],
  )
  const holdsSeat = (seat: number): boolean =>
    chosen.some((own) => own.some((target) => 'Player' in target && target.Player === seat))
  const lastSeat = players.findLast(({ Player }) => holdsSeat(Player))?.Player ?? null
  usePublishDefenders(
    useMemo(() => players.map(({ Player }) => Player), [players]),
    lastSeat,
    (seat) => choose({ Player: seat }),
  )
  const keyed = offTable.length === 0
  const canPress = (target: { Player: number }): boolean =>
    holdsSeat(target.Player) || partFor(parts, chosen, target) !== undefined
  usePromptKeys(
    Object.fromEntries(
      (keyed ? players : []).slice(0, NUMBER_KEYS.length).flatMap((target, place) => {
        const key = numberKey(place)
        return key === undefined || !canPress(target) ? [] : [[key, () => choose(target)] as const]
      }),
    ),
  )
  const playerButtons = players.map((target, place) => {
    const key = keyed ? numberKey(place) : undefined
    const { Player: seat } = target
    return (
      <Button
        key={seat}
        size="sm"
        variant="outline"
        aria-pressed={holdsSeat(seat)}
        aria-keyshortcuts={key}
        disabled={!canPress(target)}
        onClick={() => choose(target)}
      >
        <PlayerFace seat={seat} />
        <span className="min-w-0 truncate">{seat === me ? `${seatName(seat)} (you)` : seatName(seat)}</span>
        {home === 'bar' ? <TargetSeat seat={seat} /> : null}
        {key === undefined ? null : <KeyHint>{key}</KeyHint>}
      </Button>
    )
  })

  // The chips of what is chosen here stand after those of the steps before, and take a kind's targets back.
  const api = useMemo(() => {
    const here = chosen.flatMap((targets, at): AnnouncedStep[] =>
      targets.length === 0
        ? []
        : [
            {
              back: LOCAL_BACK + at,
              chose:
                parts[at]?.pays === true
                  ? { Cards: { cards: idsOf(targets), text: parts[at].question ?? '' } }
                  : { Targets: [...targets] },
            },
          ],
    )
    return {
      ...prompt,
      ...(here.length === 0 ? {} : { clause: partsClause(parts, chosen) }),
      paying: parts.flatMap(({ pays }, at) => (pays === true ? [LOCAL_BACK + at] : [])),
      asking: { ...asking, steps: [...(asking?.steps ?? []), ...here] },
      answer: (given: Answer): boolean => {
        if (typeof given !== 'object' || !('Back' in given) || given.Back < LOCAL_BACK)
          return prompt.answer(given)
        const from = given.Back - LOCAL_BACK
        setPending(null)
        setChosen((now) => now.map((targets, at) => (at === from ? [] : targets)))
        return true
      },
    }
  }, [prompt, asking, chosen, parts])

  const nameOf = (target: Target): string =>
    'Player' in target ? seatName(target.Player) : (byId.get(target.Object.id)?.name ?? 'an object')
  const sentence = partsSentence(subjectWords(source?.name, first?.triggered === true), parts, chosen)
  const why = barredTargetWords(barred, nameOf)
  const ready = partsReady(parts, chosen)
  const none = chosen.every((targets) => targets.length === 0)
  const inBar = home === 'bar' && offTable.length === 0
  return (
    <PromptContext.Provider value={api}>
      <PromptLayout
        text={
          pending === null ? (
            [sentence, why].filter(Boolean).join(' ')
          ) : (
            <CostTargetText warning={pending.warning} />
          )
        }
        folded
        choices={
          <CardChoices
            cards={offTable}
            chosen={chosenIds}
            closed={false}
            shut={shut}
            labels={cardLabels}
            objects={byId}
            onPress={onCard}
            label="Legal targets"
            badges={badges}
            twins={twins}
            lead={
              players.length === 0 || inBar ? undefined : (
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
        }
      >
        {inBar && players.length > 0 && pending === null ? (
          <div role="group" aria-label="Players" data-slot="player-answers">
            {playerButtons}
          </div>
        ) : null}
        {pending !== null ? (
          <CostTargetAnswers
            anyway="Target anyway"
            onAnyway={() => answer(partsAnswer(parts, pending.chosen))}
            onBack={() => {
              change(parts.map(() => []))
            }}
          />
        ) : ready ? (
          <Button
            variant={none ? 'outline' : 'default'}
            className="h-10 min-w-34 px-4"
            onClick={() => send(chosen)}
          >
            {none ? 'Choose none' : 'Confirm targets'}
          </Button>
        ) : null}
        {first?.can_cancel === true && pending === null ? (
          <UndoButton zone={source?.zone} onUndo={() => void prompt.answer('Undo')} />
        ) : null}
      </PromptLayout>
    </PromptContext.Provider>
  )
}

/** The targets of every kind a spell or ability asks for, as one question (`targetParts`). */
export function SeveralKinds({ options }: { options: TargetOptions }) {
  const { asking } = usePrompt()
  const parts = useMemo(() => targetParts(options, asking), [options, asking])
  return parts === null ? null : <TargetParts parts={parts} />
}
