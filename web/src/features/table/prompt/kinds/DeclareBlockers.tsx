import { anchor } from '@/features/learn/anchors'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Check, Shield } from 'lucide-react'
import { useShallow } from 'zustand/react/shallow'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { usePlay } from '@/features/game/gameContext'
import type { ObjectId, ObjectView } from '@/protocol/generated'
import { powerToughness } from '../../cardModel'
import { attackersOfViewer } from '../../combat/attacked'
import { blocksAnswer, useBlockPreview } from '../../combat/forecast'
import { withOwedBlocks } from '../../combat/owedBlocks'
import { usePublishPending } from '../../combat/pending'
import { usePreviewRequest } from '../../combat/usePreviewRequest'
import { useSeatNamer } from '../../names'
import { NO_IDS } from '../../selectors'
import { blockersByAttacker, blockersNeeded, blockSummary, unblockedText, uniqueNames } from '../combatText'
import { BarButton } from '../CombatBar'
import { blockPilesOf } from '../attackPiles'
import { markCards, useCardMarks, useCardNotes } from '../marks'
import type { CardNotes } from '../marks'
import { useOwnCardIds } from '../ownCards'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { ForecastTotal } from '../../combat/ForecastTotal'
import { PreviewOutcome } from '../PreviewOutcome'
import type { PromptComponent } from '../types'
import { usePrimaryKey } from '../usePrimaryKey'
import { useObjects } from '../useCombatNames'
import { brokenJoins, joinWords } from '../r286Joins'

/** A blocker and the attacker it blocks. */
type Block = readonly [ObjectId, ObjectId]

/**
 * DeclareBlockers: creatures that may block are legal, the rest of the hand and battlefield dimmed. A click on a
 * blocker chooses it (one click blocks when it can block a single attacker), a click on an attacker then gives it the
 * block, a click on a blocker that blocks takes the block back, and another blocker chosen and the same attacker
 * clicked make a double block. A creature that may block several attackers stays chosen while it may block one more, a
 * click on an attacker it blocks takes that block back, and another click on it is the end of its blocks. The arrows say who blocks whom; no label is written on a card, except what an attacker
 * that needs several blockers still lacks and that no creature of the viewer can block an attacker aimed at them. A creature a rule requires to block reads "Must block", starts on the
 * attacker it can block alone, cannot take its block back and keeps Confirm waiting until it blocks. Confirm sends the pairs, No blocks an empty answer.
 */
export const DeclareBlockersPrompt: PromptComponent<'DeclareBlockers'> = ({ options }) => {
  const { id, answer, selection } = usePrompt()
  const own = useOwnCardIds()
  const seatName = useSeatNamer()

  // A blocker that may block nothing cannot block; a creature listed twice counts once.
  const offered = useMemo(() => {
    const byId = new Map<ObjectId, readonly ObjectId[]>()
    for (const option of options.blockers) {
      if (option.can_block.length > 0 && !byId.has(option.object)) byId.set(option.object, option.can_block)
    }
    return byId
  }, [options.blockers])
  const legal = useMemo(() => [...offered.keys()], [offered])
  // How many attackers a creature may block beyond the first.
  const extra = useMemo(
    () => new Map(options.blockers.map((option): [ObjectId, number] => [option.object, option.extra ?? 0])),
    [options.blockers],
  )
  const attackers = useMemo(() => [...new Set([...offered.values()].flat())], [offered])
  const required = useMemo(
    () => [...new Set(options.required ?? [])].filter((object) => offered.has(object)),
    [options.required, offered],
  )
  // Attackers that need several blockers (menace) are blocked by that many or by none.
  const minimums = useMemo(() => {
    const needed = new Map<ObjectId, number>()
    for (const [attacker, count] of options.min_blockers ?? []) {
      if (count > 1 && attackers.includes(attacker)) needed.set(attacker, count)
    }
    return needed
  }, [options.min_blockers, attackers])
  // Attackers that are aimed elsewhere are dimmed while an attacker is being chosen, so the ones to click stand out.
  const inCombat = usePlay(useShallow((state) => state.view?.combat.attackers.map((a) => a.object) ?? NO_IDS))
  const attackersShown = useMemo(() => [...new Set([...attackers, ...inCombat])], [attackers, inCombat])
  const involved = useMemo(() => [...legal, ...attackers], [legal, attackers])
  const objects = useObjects(involved)
  // Attackers at the viewer's side that no creature of theirs may block: a press on one does nothing, so it says why.
  const atYou = usePlay(useShallow(attackersOfViewer))
  const beyond = useMemo(
    () => (legal.length === 0 ? [] : atYou.filter((attacker) => !attackers.includes(attacker))),
    [legal, atYou, attackers],
  )
  const byId = useMemo(() => {
    const found = new Map<ObjectId, ObjectView>()
    for (const object of objects) if (object !== undefined) found.set(object.id, object)
    return found
  }, [objects])
  const blockerNames = useMemo(
    () => uniqueNames(legal.map((id) => ({ id, name: byId.get(id)?.name ?? 'a creature' }))),
    [legal, byId],
  )
  const attackerNames = useMemo(
    () => uniqueNames(attackers.map((id) => ({ id, name: byId.get(id)?.name ?? 'an attacker' }))),
    [attackers, byId],
  )

  // The blocks in the order they were made; a creature that blocks several attackers stands in several pairs.
  const [made, setMade] = useState<readonly Block[]>([])
  const pairs = useMemo(() => new Set(made), [made])
  const blocked = useMemo(() => {
    const held = new Map<ObjectId, ObjectId[]>()
    for (const [blocker, attacker] of made) held.set(blocker, [...(held.get(blocker) ?? []), attacker])
    return held
  }, [made])
  // Whether a creature could block one more attacker: it blocks none, or fewer than it may.
  const free = useCallback(
    (blocker: ObjectId): boolean => (blocked.get(blocker)?.length ?? 0) <= (extra.get(blocker) ?? 0),
    [blocked, extra],
  )
  // A required blocker that can block one attacker only starts on it, once.
  const started = useRef(false)
  useLayoutEffect(() => {
    if (started.current || required.length === 0) return
    started.current = true
    const sole = required.flatMap((blocker): Block[] => {
      const can = offered.get(blocker) ?? []
      const [only] = can
      return can.length === 1 && only !== undefined ? [[blocker, only]] : []
    })
    if (sole.length > 0) setMade(sole)
  }, [required, offered])
  // The required blockers that block nothing yet, which Confirm waits for.
  const unblocking = useMemo(() => required.filter((blocker) => !blocked.has(blocker)), [required, blocked])
  const unblockingCreatures = useObjects(unblocking)
  // The blocks are drawn as lines while they are only a choice, and they put the table's forecast out of date.
  usePublishPending({ blocks: pairs })
  // The attackers with some blockers but fewer than they need: Confirm waits for them.
  const blockerLists = useMemo(() => blockersByAttacker(pairs), [pairs])
  const short = useMemo(
    () =>
      [...minimums].filter(([attacker, needed]) => {
        const have = blockerLists.get(attacker)?.length ?? 0
        return have > 0 && have < needed
      }),
    [minimums, blockerLists],
  )
  // The attackers a rule says must be blocked, with no blocker yet while a creature that could block them is free.
  // A creature that can't block alone serves only beside another blocker, so it does not count while it would be alone:
  // declaring no blocks stays open then.
  const unserved = useMemo(() => {
    const alone = new Set(options.cant_alone ?? [])
    const idle = [...offered.keys()].filter((blocker) => !blocked.has(blocker))
    const partnered = blocked.size > 0 || idle.length > 1
    const serves = (blocker: ObjectId, attacker: ObjectId): boolean =>
      free(blocker) && blocked.get(blocker)?.includes(attacker) !== true
    const plain = (options.must_be_blocked ?? []).filter(
      (attacker) =>
        attackers.includes(attacker) &&
        !blockerLists.has(attacker) &&
        [...offered].some(
          ([blocker, can]) =>
            can.includes(attacker) && serves(blocker, attacker) && (partnered || !alone.has(blocker)),
        ),
    )
    // An attacker that must be blocked by a creature of a kind waits for one of those creatures, whoever else blocks it.
    const byKind = (options.must_be_blocked_by ?? [])
      .filter(
        ([attacker, able]) =>
          attackers.includes(attacker) &&
          !plain.includes(attacker) &&
          !(blockerLists.get(attacker) ?? []).some((blocker) => able.includes(blocker)) &&
          able.some((blocker) => offered.has(blocker) && serves(blocker, attacker)),
      )
      .map(([attacker]) => attacker)
    // An attacker listed several times must be blocked by that many creatures: it waits while it has fewer and a
    // free creature could join.
    const owed = new Map<ObjectId, number>()
    for (const attacker of options.must_be_blocked ?? []) owed.set(attacker, (owed.get(attacker) ?? 0) + 1)
    const byMany = [...owed]
      .filter(
        ([attacker, count]) =>
          count > 1 &&
          attackers.includes(attacker) &&
          !plain.includes(attacker) &&
          !byKind.includes(attacker) &&
          (blockerLists.get(attacker)?.length ?? 0) < count &&
          [...offered].some(([blocker, can]) => can.includes(attacker) && serves(blocker, attacker)),
      )
      .map(([attacker]) => attacker)
    return [...new Set([...plain, ...byKind, ...byMany])]
  }, [
    options.must_be_blocked,
    options.must_be_blocked_by,
    options.cant_alone,
    attackers,
    blockerLists,
    offered,
    blocked,
    free,
  ])
  // The engine is asked what the blocks would do each time they change; its forecast comes back through the seam.
  const blocksMade = useMemo(() => blocksAnswer(pairs), [pairs])
  const previewStatus = usePreviewRequest(id, blocksMade)
  const preview = useBlockPreview()
  const [picked] = selection.ids
  const choosing = picked !== undefined && offered.has(picked) ? picked : undefined
  const choices = useMemo(
    () => (choosing === undefined ? [] : (offered.get(choosing) ?? [])),
    [offered, choosing],
  )
  const blockerName = (id: ObjectId): string => blockerNames.get(id) ?? 'a creature'
  const attackerName = (id: ObjectId): string => attackerNames.get(id) ?? 'an attacker'
  const controllerOf = useCallback(
    (id: ObjectId): string => {
      const controller = byId.get(id)?.controller
      return controller === undefined ? 'an opponent' : seatName(controller)
    },
    [byId, seatName],
  )
  const attackerLabel = (id: ObjectId): string => {
    const object = byId.get(id)
    const stats = object === undefined ? null : powerToughness(object)
    return `${attackerName(id)}${stats === null ? '' : ` ${stats}`} (${controllerOf(id)})`
  }

  const marks = useMemo(() => {
    if (choosing === undefined) return markCards(own, legal, blocked.keys())
    return markCards([...own, ...attackersShown], [...legal, ...choices], [...blocked.keys(), choosing])
  }, [own, legal, attackersShown, choices, blocked, choosing])

  // The blockers whose join rule the blocks break: Confirm waits for them.
  const broken = useMemo(() => brokenJoins(options.joins, [...blocked.keys()]), [options.joins, blocked])
  const notes = useMemo<CardNotes>(() => {
    const written = new Map<ObjectId, { label?: string; words: string; cue?: 'active' }>()
    for (const [blocker, at] of blocked) {
      const held = at.map((attacker) => {
        return `${byId.get(attacker)?.name ?? 'an attacker'}, ${controllerOf(attacker)}'s`
      })
      const words = `blocking ${held.join(', and ')}`
      written.set(blocker, required.includes(blocker) ? { label: 'Must block', words } : { words })
    }
    for (const blocker of unblocking) {
      written.set(blocker, { label: 'Must block', words: 'must block an attacker if able' })
    }
    for (const attacker of unserved) {
      written.set(attacker, { label: 'Must be blocked', words: 'must be blocked if able' })
    }
    for (const [attacker, blockers] of blockerLists) {
      const names = blockers.map((id) => byId.get(id)?.name ?? 'a creature')
      const lacking = (minimums.get(attacker) ?? 0) - blockers.length
      written.set(
        attacker,
        lacking > 0
          ? {
              label: `Needs ${lacking} more`,
              words: `blocked by ${names.join(' and ')}, needs ${lacking} more ${lacking === 1 ? 'blocker' : 'blockers'}`,
            }
          : { words: `blocked by ${names.join(' and ')}` },
      )
    }
    // An attacker that needs several blockers says so before anyone is put on it.
    for (const [attacker, needed] of minimums) {
      if (blockerLists.has(attacker)) continue
      written.set(attacker, { label: `Needs ${needed}+ blockers`, words: `needs ${blockersNeeded(needed)}` })
    }
    for (const attacker of beyond) {
      written.set(attacker, { label: 'No block', words: 'none of your creatures can block it' })
    }
    for (const rule of broken) {
      written.set(rule.object, {
        label: rule.alone ? 'Alone' : 'Needs others',
        words: joinWords(rule, 'block'),
      })
    }
    if (choosing !== undefined) {
      const most = extra.get(choosing) ?? 0
      written.set(choosing, {
        words:
          most > 0 ? `choose the attackers it blocks, ${most + 1} at most` : 'choose the attacker it blocks',
        cue: 'active',
      })
    }
    return written
  }, [
    blocked,
    blockerLists,
    minimums,
    byId,
    choosing,
    controllerOf,
    required,
    unblocking,
    unserved,
    beyond,
    broken,
    extra,
  ])

  const without = (blocker: ObjectId, attacker?: ObjectId): Block[] =>
    made.filter(([held, at]) => held !== blocker || (attacker !== undefined && at !== attacker))
  const pair = (blocker: ObjectId, attacker: ObjectId): void => {
    const several = extra.get(blocker) ?? 0
    if (several === 0) {
      setMade([...without(blocker), [blocker, attacker]])
      selection.clear()
      return
    }
    // A creature that may block several takes the attacker on, or lets go of it, and stays chosen while it may block more.
    const held = blocked.get(blocker) ?? []
    if (held.includes(attacker)) setMade(without(blocker, attacker))
    else if (held.length <= several) {
      setMade([...made, [blocker, attacker]])
      if (held.length === several || held.length + 1 >= (offered.get(blocker)?.length ?? 0)) selection.clear()
    }
  }
  const unpair = (blocker: ObjectId): void => {
    setMade(without(blocker))
    selection.clear()
  }
  const choose = (id: ObjectId): void => {
    const can = offered.get(id)
    if (can !== undefined) {
      const [only] = can
      const several = (extra.get(id) ?? 0) > 0
      // A required blocker keeps its block; it may only be moved to another attacker.
      if (blocked.has(id) && !required.includes(id) && !several) unpair(id)
      else if (blocked.has(id)) {
        if (choosing === id || can.length < 2) selection.clear()
        else selection.set([id])
      } else if (choosing === id) selection.clear()
      else if (can.length === 1 && only !== undefined) pair(id, only)
      else selection.set([id])
      return
    }
    if (choosing !== undefined && choices.includes(id)) pair(choosing, id)
  }
  const piles = useMemo(
    () =>
      blockPilesOf(options.blockers, attackersShown, {
        alone: new Set([
          ...blocked.keys(),
          ...blockerLists.keys(),
          ...required,
          ...unserved,
          ...(choosing === undefined ? [] : [choosing]),
        ]),
        choices,
      }),
    [options.blockers, attackersShown, blocked, blockerLists, required, unserved, choosing, choices],
  )
  useCardMarks(marks, choose, { toggles: true, piles })
  useCardNotes(notes)

  // Escape lets go of the blocker that was chosen.
  useEffect(() => {
    if (choosing === undefined) return undefined
    const onKey = (event: KeyboardEvent): void => {
      if (event.key === 'Escape' && !event.defaultPrevented) selection.clear()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [choosing, selection])

  const ready =
    pairs.size > 0 &&
    short.length === 0 &&
    unblocking.length === 0 &&
    unserved.length === 0 &&
    broken.length === 0
  const confirm = (): void => {
    if (ready) answer({ DeclareBlockers: withOwedBlocks(options, pairs) })
  }
  // With nothing focused, Enter confirms the blocks that are chosen; Space is left alone.
  usePrimaryKey({ space: () => undefined, enter: confirm }, ready)

  const [firstShort] = short
  // A rule may have this player choose how another player's creatures block (CR 509.1a): the creatures offered are theirs.
  const firstBlocker = legal.find((object) => !own.includes(object))
  const chosenFor = firstBlocker === undefined ? undefined : byId.get(firstBlocker)?.controller
  const lead = chosenFor === undefined ? '' : `You choose how ${seatName(chosenFor)}'s creatures block. `
  const text =
    lead +
    (legal.length === 0
      ? 'None of your creatures can block. Choose No blocks to go on.'
      : choosing !== undefined
        ? (extra.get(choosing) ?? 0) > 0
          ? `Choose the attackers ${blockerName(choosing)} blocks, ${(extra.get(choosing) ?? 0) + 1} at most. Click it again when done.`
          : `Choose the attacker ${blockerName(choosing)} blocks.`
        : unblocking.length > 0
          ? `${unblockingCreatures.map((object) => object?.name ?? 'A creature').join(', ')} must block if able.`
          : unserved.length > 0 && pairs.size === 0
            ? `${unserved.map(attackerName).join(', ')} must be blocked if able.`
            : firstShort !== undefined
              ? `${attackerName(firstShort[0])} needs ${blockersNeeded(firstShort[1])}. Choose another creature to block it, or take its block back.`
              : pairs.size === 0
                ? 'Choose a blocker, then the attacker it blocks.'
                : `${blockSummary(blocked.size, blockerLists.size)}.${unblockedText(
                    attackers
                      .filter((id) => !blockerLists.has(id))
                      .map((id) => byId.get(id)?.name ?? 'an attacker'),
                  )}`)

  return (
    <PromptLayout
      compact
      text={text}
      meter={<ForecastTotal forecast={preview} checking={previewStatus === 'checking'} />}
    >
      {options.most === undefined ? null : (
        <p data-slot="declaration-limit" className="basis-full text-xs text-muted-foreground">
          No more than {options.most} {options.most === 1 ? 'creature' : 'creatures'} can block this combat.
        </p>
      )}
      {choosing === undefined ? null : (
        // An attacker whose seat is not drawn cannot be clicked, so it can be picked here too.
        <NativeSelect
          size="sm"
          className="max-w-44"
          aria-label={`Attacker ${blockerName(choosing)} blocks`}
          value=""
          onChange={(event) => {
            const attacker = Number(event.target.value)
            if (choices.includes(attacker)) pair(choosing, attacker)
          }}
        >
          <NativeSelectOption value="">Choose attacker…</NativeSelectOption>
          {choices.map((attacker) => (
            <NativeSelectOption key={attacker} value={attacker}>
              {attackerLabel(attacker)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      )}
      <BarButton
        icon={Check}
        label="Confirm blocks"
        {...anchor('block.confirm')}
        word="Block"
        keepWord
        disabled={!ready}
        onClick={confirm}
      />
      <BarButton
        variant="outline"
        icon={Shield}
        label="No blocks"
        {...anchor('block.none')}
        word="No blocks"
        keepWord
        disabled={required.length > 0 || unserved.length > 0}
        onClick={() => answer({ DeclareBlockers: [] })}
      />
      {minimums.size === 0 ? null : (
        <ul aria-label="Attackers that need several blockers" data-slot="block-minimums" className="sr-only">
          {[...minimums].map(([attacker, needed]) => {
            const have = blockerLists.get(attacker)?.length ?? 0
            return (
              <li key={attacker} data-short={(have > 0 && have < needed) || undefined}>
                {attackerLabel(attacker)} needs {blockersNeeded(needed)}
                {have > 0 && have < needed ? `: ${have} of ${needed} chosen` : ''}
              </li>
            )
          })}
        </ul>
      )}
      {preview === null && pairs.size === 0 ? null : (
        <PreviewOutcome
          slot="block-outcome"
          heading={pairs.size === 0 ? 'If you do not block' : 'If you block like this'}
          forecast={preview}
          status={previewStatus}
        />
      )}
    </PromptLayout>
  )
}
