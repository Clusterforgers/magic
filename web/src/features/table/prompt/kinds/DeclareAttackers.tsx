import { anchor } from '@/features/learn/anchors'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Check, Link2, Swords, Unlink, UsersRound, X, Zap } from 'lucide-react'
import { Button } from '@/components/ui/button'
import { NativeSelect, NativeSelectOption } from '@/components/ui/native-select'
import { cn } from '@/lib/utils'
import type { AttackerOption, AttackTarget, ObjectId, PlayerId } from '@/protocol/generated'
import { useDefenderStore, usePublishDefenders } from '../../combat/defender'
import { attacksAnswer, useBlockPreview } from '../../combat/forecast'
import { usePublishPending } from '../../combat/pending'
import { usePreviewRequest } from '../../combat/usePreviewRequest'
import { usePreviewTarget } from '../../preview'
import {
  attackLifeOf,
  attackSummary,
  attackTaxOf,
  costLabel,
  costLine,
  costPhrase,
  distinctTargets,
  sameTarget,
  targetKey,
} from '../combatText'
import { ninjutsuNotes } from '../../handReason'
import { useSeatNamer } from '../../names'
import { BarButton } from '../CombatBar'
import { partyWords, teamAttacks } from '../partyAttack'
import { markCards, useCardMarks, useCardNotes } from '../marks'
import type { CardMarks, CardNote, CardNotes } from '../marks'
import { useOwnCardIds } from '../ownCards'
import { usePrompt } from '../PromptContext'
import { PromptLayout } from '../PromptLayout'
import { ForecastTotal } from '../../combat/ForecastTotal'
import { PreviewOutcome } from '../PreviewOutcome'
import type { PromptComponent } from '../types'
import { usePrimaryKey } from '../usePrimaryKey'
import { useObjects, useTargetNames } from '../useCombatNames'
import { useDecisionHome } from '../useDecisionHome'
import { brokenJoins, joinWords } from '../r286Joins'
import { SymbolText } from '../../SymbolText'
import { faceOf } from '../../group'
import { countAt, oneLess, oneMore, pilesOf, shared } from '../attackPiles'
import { AttackShare } from '../AttackShare'

/** The attacker's defender that is `aim`, else its first defender; undefined for an attacker with none. */
function aimedAt(option: AttackerOption, aim: AttackTarget | undefined): AttackTarget | undefined {
  return (
    option.defenders.find((target) => aim !== undefined && sameTarget(target, aim)) ?? option.defenders[0]
  )
}

/** How soon after "Choose all attackers" a press on the button that took its place counts as the same press doubled. */
const SECOND_PRESS_MS = 300

/**
 * DeclareAttackers: creatures that may attack are legal, the rest of the hand and battlefield dimmed. A click, Enter
 * or Space puts a creature in the attack or takes it out; its arrow to the defender says it attacks, no label is
 * written on the card. With several defenders the creature clicked in last is held: a click on a defender (a seat's
 * pod, tile or board, or the card of a planeswalker or battle) sends it there, and that defender is where the next
 * creatures go, as is the one chosen in the list of the bar; the last choice is where the next attack starts. A
 * creature a rule requires to attack starts in the attack, reads "Must attack" and cannot be taken out. With an attacker
 * that has banding, Band starts a band: clicks on attackers pick its members, Done forms it and aims them together (CR
 * 702.22c), and each member reads "Band". With nothing chosen the main button puts every creature in the attack; from
 * then on it sends the attack. No attack sends an empty one.
 */
export const DeclareAttackersPrompt: PromptComponent<'DeclareAttackers'> = ({ options }) => {
  const { home } = useDecisionHome()
  const { id, answer, selection } = usePrompt()
  const seatName = useSeatNamer()
  const own = useOwnCardIds()
  const defenderStore = useDefenderStore()
  // An attacker with no defender cannot attack; a creature listed twice counts once.
  const offered = useMemo(() => {
    const byId = new Map<ObjectId, AttackerOption>()
    for (const option of options.attackers) {
      if (option.defenders.length > 0 && !byId.has(option.object)) byId.set(option.object, option)
    }
    return byId
  }, [options.attackers])
  const legal = useMemo(() => [...offered.keys()], [offered])
  const defenders = useMemo(() => distinctTargets([...offered.values()]), [offered])
  // The planeswalkers and battles on offer, whose cards a click attacks.
  const walkers = useMemo(
    () => defenders.flatMap((target): ObjectId[] => ('Planeswalker' in target ? [target.Planeswalker] : [])),
    [defenders],
  )
  const required = useMemo(
    () => (options.required ?? []).filter((object) => offered.has(object)),
    [options.required, offered],
  )
  const names = useTargetNames(defenders)
  const several = defenders.length > 1

  // The defender chosen now: the one picked, else the one picked last time, else the first.
  const [aimKey, setAimKey] = useState<string | null>(null)
  const wanted = aimKey ?? defenderStore.remembered()
  const aim = defenders.find((target) => targetKey(target) === wanted) ?? defenders[0]
  const [targets, setTargets] = useState<ReadonlyMap<ObjectId, AttackTarget>>(new Map())
  // The creature or pile clicked into the attack last, which a click on a defender sends there.
  const [held, setHeld] = useState<readonly ObjectId[]>([])
  // The equal creatures of the last press, which the bar shares among the defenders.
  const [group, setGroup] = useState<readonly ObjectId[]>([])
  // The bands formed (CR 702.22c), and the members of the band being formed while the player picks them.
  const [formed, setFormed] = useState<readonly (readonly ObjectId[])[]>([])
  const [building, setBuilding] = useState<readonly ObjectId[] | null>(null)
  const bands = useMemo(
    () =>
      formed
        .map((band) => band.filter((member) => selection.ids.has(member)))
        .filter((band) => band.length > 1),
    [formed, selection.ids],
  )
  const pickAim = useCallback(
    (key: string): void => {
      setAimKey(key)
      defenderStore.remember(key)
    },
    [defenderStore],
  )
  // A click on a defender sends the held creature there when it may attack it, and aims the next creatures there.
  const pickTarget = (target: AttackTarget): void => {
    const able = held.filter(
      (object) => offered.get(object)?.defenders.some((to) => sameTarget(to, target)) === true,
    )
    if (able.length > 0) aimAll(able, target)
    setHeld([])
    pickAim(targetKey(target))
  }
  const latestPick = useRef(pickTarget)
  useLayoutEffect(() => {
    latestPick.current = pickTarget
  })
  const seats = useMemo(
    () =>
      several ? defenders.flatMap((target): PlayerId[] => ('Player' in target ? [target.Player] : [])) : [],
    [several, defenders],
  )
  const pickSeat = useCallback((seat: PlayerId): void => latestPick.current({ Player: seat }), [])
  usePublishDefenders(seats, aim !== undefined && 'Player' in aim ? aim.Player : null, pickSeat)

  // The attack as declared so far: creatures in the order they were chosen, each with its defender.
  const declared = useMemo(
    () =>
      [...selection.ids].flatMap((object) => {
        const option = offered.get(object)
        const target = option === undefined ? undefined : (targets.get(object) ?? aimedAt(option, undefined))
        return target === undefined ? [] : [{ object, target }]
      }),
    [selection.ids, offered, targets],
  )
  const declaredIds = useMemo(() => declared.map((entry) => entry.object), [declared])
  // The attack as chosen so far is drawn as lines from each attacker to what it attacks, before anything is sent.
  const drawn = useMemo(() => new Map(declared.map(({ object, target }) => [object, target])), [declared])
  const piles = useMemo(
    () => pilesOf(options.attackers, required, drawn),
    [options.attackers, required, drawn],
  )
  const team = useMemo(() => teamAttacks(options.party), [options.party])
  usePublishPending({ attacks: drawn, team })
  // The engine is asked what the attack would do each time it changes (nobody is blocking yet); its forecast comes
  // back through the seam and is drawn on the seats it would hit.
  const attackMade = useMemo(() => attacksAnswer(drawn), [drawn])
  const previewStatus = usePreviewRequest(id, attackMade)
  const preview = useBlockPreview()

  // The creature under the pointer or the focus: when it cannot attack the defender chosen, the bar says so.
  const shown = usePreviewTarget()?.id
  const [shownCreature] = useObjects(shown === undefined ? [] : [shown])
  const shownOption = shown === undefined ? undefined : offered.get(shown)
  const [instead] = shownOption?.defenders ?? []
  const cannotAim =
    aim === undefined ||
    shownOption === undefined ||
    instead === undefined ||
    shownOption.defenders.some((target) => sameTarget(target, aim))
      ? undefined
      : `${shownCreature?.name ?? 'This creature'} cannot attack ${names.short(aim)}; it attacks ${names.short(instead)} instead.`

  const aimedWalker = aim !== undefined && 'Planeswalker' in aim ? aim.Planeswalker : undefined
  const marks = useMemo<CardMarks>(() => {
    const marked = new Map(markCards(own, legal, declaredIds))
    // With several defenders a planeswalker or battle on offer is clicked to attack it; the one chosen reads pressed.
    if (several) {
      for (const walker of walkers) {
        if (!offered.has(walker)) marked.set(walker, walker === aimedWalker ? 'selected' : 'legal')
      }
    }
    return marked
  }, [own, legal, declaredIds, several, walkers, offered, aimedWalker])
  // What each chosen attacker costs, and the cost line of the bar; nothing while no effect taxes the attack.
  const costs = useMemo(
    () =>
      declared.map(({ object, target }) => {
        const option = offered.get(object)
        return {
          object,
          cost: option === undefined ? [] : attackTaxOf(option, target),
          life: option === undefined ? 0 : attackLifeOf(option, target),
        }
      }),
    [declared, offered],
  )
  const taxed = useMemo(
    () =>
      [...offered.values()].some((option) => (option.tax?.length ?? 0) > 0 || (option.life?.length ?? 0) > 0),
    [offered],
  )
  const waiting = useObjects(own)
  const notes = useMemo<CardNotes>(() => {
    // A Ninja of the hand (or the command zone) pressed before the attack says when its ninjutsu works.
    const map = new Map<ObjectId, CardNote>(
      ninjutsuNotes(waiting.filter((card) => card?.zone !== 'Battlefield')),
    )
    // A creature that is not in the attack yet says what attacking would cost.
    for (const [object, option] of offered) {
      const to = aimedAt(option, aim)
      if (to === undefined || selection.ids.has(object)) continue
      const [cost, life] = [attackTaxOf(option, to), attackLifeOf(option, to)]
      if (costPhrase(cost, life) !== '')
        map.set(object, {
          label: costLabel(cost, life, 'Pay'),
          words: `can attack; attacking ${costPhrase(cost, life)}`,
        })
    }
    for (const { object, target } of declared) {
      const price = costs.find((entry) => entry.object === object)
      const pays = price === undefined ? '' : costPhrase(price.cost, price.life)
      const label = pays === '' || price === undefined ? undefined : costLabel(price.cost, price.life, 'Pay')
      const owed = pays === '' ? '' : `; attacking ${pays}`
      map.set(
        object,
        held.includes(object)
          ? {
              ...(label === undefined ? {} : { label }),
              words: `attacking ${names.long(target)}${owed}; choose a player, planeswalker or battle to send it there`,
              cue: 'active' as const,
            }
          : required.includes(object)
            ? { label: 'Must attack', words: `must attack ${names.long(target)} if able${owed}` }
            : { ...(label === undefined ? {} : { label }), words: `attacking ${names.long(target)}${owed}` },
      )
    }
    // A creature whose join rule the attack breaks says what it needs.
    for (const rule of brokenJoins(
      options.joins,
      declared.map((entry) => entry.object),
    )) {
      map.set(rule.object, { label: rule.alone ? 'Alone' : 'Needs others', words: joinWords(rule, 'attack') })
    }
    // A creature in a band, or picked for the band being formed, says so.
    for (const [members, label, words] of [
      ...bands.map((band) => [band, 'Band', 'attacks in a band'] as const),
      ...(building === null ? [] : [[building, 'In band', 'picked for the new band'] as const]),
    ]) {
      for (const member of members) {
        const before = map.get(member)
        map.set(member, {
          label,
          words: before === undefined ? words : `${before.words}; ${words}`,
          ...(building !== null && members === building ? { cue: 'active' as const } : {}),
        })
      }
    }
    return map
  }, [
    waiting,
    declared,
    names,
    held,
    required,
    offered,
    aim,
    selection.ids,
    costs,
    bands,
    building,
    options.joins,
  ])

  function aimAll(ids: readonly ObjectId[], target: AttackTarget | undefined): void {
    setTargets((current) => {
      const next = new Map(current)
      for (const id of ids) {
        const option = offered.get(id)
        const to = option === undefined ? undefined : aimedAt(option, target)
        if (to !== undefined) next.set(id, to)
      }
      return next
    })
  }
  // The equal creatures of the table that may attack alike, by each of them: the same face, place and price.
  const creatures = useObjects(legal)
  const equals = useMemo(() => {
    const kinds = pilesOf(options.attackers, required, new Map())
    const byFace = new Map<string, ObjectId[]>()
    for (const creature of creatures) {
      const kind = creature === undefined ? undefined : kinds.get(creature.id)
      if (creature === undefined || kind === undefined) continue
      const face = `${kind} ${faceOf(creature)}`
      const alike = byFace.get(face)
      if (alike === undefined) byFace.set(face, [creature.id])
      else alike.push(creature.id)
    }
    return new Map([...byFace.values()].flatMap((ids) => ids.map((id) => [id, ids] as const)))
  }, [creatures, options.attackers, required])
  const choosePile = (ids: readonly ObjectId[]): void => {
    const [first] = ids
    if (first === undefined) return
    setGroup(equals.get(first) ?? [])
    if (selection.has(first)) {
      setHeld([])
      selection.set([...selection.ids].filter((id) => !ids.includes(id)))
      return
    }
    // A rule that lets only so many attack takes as many of the pile.
    const room = options.most === undefined ? ids.length : Math.max(0, options.most - selection.ids.size)
    const sent = ids.slice(0, room)
    aimAll(sent, aim)
    setHeld(several ? sent : [])
    selection.set([...selection.ids, ...sent])
  }
  const choose = (id: ObjectId, _from?: HTMLElement, pile?: readonly ObjectId[]): void => {
    if (pile !== undefined && pile.length > 1) {
      choosePile(pile)
      return
    }
    if (!offered.has(id)) {
      if (walkers.includes(id)) pickTarget({ Planeswalker: id })
      return
    }
    // While a band is being formed, a click on an attacker puts it in the band or takes it out.
    if (building !== null && selection.has(id)) {
      setBuilding(building.includes(id) ? building.filter((member) => member !== id) : [...building, id])
      return
    }
    // A creature a rule requires to attack stays in the attack.
    if (required.includes(id)) return
    setGroup(equals.get(id) ?? [])
    if (selection.has(id)) {
      setHeld(held.filter((other) => other !== id))
    } else {
      aimAll([id], aim)
      if (several) setHeld([id])
    }
    selection.toggle(id)
  }
  useCardMarks(marks, choose, { toggles: true, piles })
  useCardNotes(notes)

  // The creatures a rule requires to attack start in the attack, once, at the defender chosen when they may.
  const started = useRef(false)
  useLayoutEffect(() => {
    if (started.current || required.length === 0) return
    started.current = true
    aimAll(required, aim)
    selection.set(required)
  })

  const left = legal.filter((id) => !selection.has(id))
  // When everything was put in the attack by one press: the same press doubled must not send it.
  const [settling, setSettling] = useState(false)
  useEffect(() => {
    if (!settling) return
    const timer = setTimeout(() => setSettling(false), SECOND_PRESS_MS)
    return () => clearTimeout(timer)
  }, [settling])
  const attackWithAll = (): void => {
    setSettling(true)
    aimAll(left, aim)
    selection.set([...selection.ids, ...left])
  }
  const allAt = (): void => aimAll(declaredIds, aim)
  // The players the group is shared among: planeswalkers and battles are attacked by choice, one at a time.
  const shareAmong = (offered.get(group[0] ?? -1)?.defenders ?? []).filter((target) => 'Player' in target)
  const added = aim === undefined ? undefined : oneMore(group, drawn, aim, defenders)
  const noRoom = options.most !== undefined && declared.length >= options.most
  const more = (): void => {
    const id = added
    if (id === undefined) return
    setHeld([])
    aimAll([id], aim)
    if (!selection.has(id)) selection.set([...selection.ids, id])
  }
  const less = (): void => {
    const id = aim === undefined ? undefined : oneLess(group, drawn, aim)
    if (id === undefined) return
    setHeld([])
    selection.set([...selection.ids].filter((other) => other !== id))
  }
  const share = (): void => {
    setHeld([])
    setTargets((current) => new Map([...current, ...shared(group, shareAmong)]))
    selection.set([...new Set([...selection.ids, ...group])])
  }
  const clear = (): void => {
    setHeld([])
    setGroup([])
    setFormed([])
    setBuilding(null)
    aimAll(required, aim)
    selection.set(required)
  }
  // The required creatures left out of the attack, which the bar names.
  const missing = useMemo(() => required.filter((object) => !selection.has(object)), [required, selection])
  const missingCreatures = useObjects(missing)
  // The declared attackers that may be exerted, each with a toggle in the bar; an exert of a creature taken out of the attack is dropped.
  const [exertedSet, setExerted] = useState<ReadonlySet<ObjectId>>(new Set())
  const exertable = useMemo(
    () => declaredIds.filter((object) => offered.get(object)?.exert === true),
    [declaredIds, offered],
  )
  const exertableCreatures = useObjects(exertable)
  const exerting = exertable.filter((object) => exertedSet.has(object))
  const toggleExert = (object: ObjectId): void =>
    setExerted((current) => {
      const next = new Set(current)
      if (!next.delete(object)) next.add(object)
      return next
    })
  // The declared attackers with enlist (CR 702.154a), each with a button that steps through the creatures it may tap as it
  // attacks: none, then each creature not attacking and not enlisted by another attacker.
  const [enlistedBy, setEnlistedBy] = useState<ReadonlyMap<ObjectId, ObjectId>>(new Map())
  const enlisters = useMemo(
    () => declaredIds.filter((object) => (offered.get(object)?.r114_enlist ?? []).length > 0),
    [declaredIds, offered],
  )
  const enlisterCreatures = useObjects(enlisters)
  const enlistCandidates = useMemo(
    () => [...new Set(enlisters.flatMap((object) => offered.get(object)?.r114_enlist ?? []))],
    [enlisters, offered],
  )
  const enlistCreatures = useObjects(enlistCandidates)
  const enlisting: [ObjectId, ObjectId][] = enlisters.flatMap((object): [ObjectId, ObjectId][] => {
    const tapped = enlistedBy.get(object)
    return tapped !== undefined && !declaredIds.includes(tapped) ? [[object, tapped]] : []
  })
  const nextEnlist = (object: ObjectId): void =>
    setEnlistedBy((current) => {
      const taken = new Set([...current].filter(([other]) => other !== object).map(([, tapped]) => tapped))
      const open = (offered.get(object)?.r114_enlist ?? []).filter(
        (id) => !declaredIds.includes(id) && !taken.has(id),
      )
      const now = current.get(object)
      const at = now === undefined ? -1 : open.indexOf(now)
      const next = new Map(current)
      const following = open[at + 1]
      if (following === undefined) next.delete(object)
      else next.set(object, following)
      return next
    })
  // A band may form once two attackers are declared and one of them has banding or "bands with other" (CR 702.22c).
  const mayBand =
    declaredIds.length > 1 && declaredIds.some((object) => offered.get(object)?.banding === true)
  const startBand = (): void => {
    setHeld([])
    setBuilding([])
  }
  // The new band takes its members from any band they were in, and every member attacks where its first one does.
  const formBand = (): void => {
    if (building === null || building.length < 2) return
    const first = declared.find((entry) => entry.object === building[0])?.target
    aimAll(building, first)
    setFormed((current) => [
      ...current
        .map((band) => band.filter((member) => !building.includes(member)))
        .filter((band) => band.length > 1),
      building,
    ])
    setBuilding(null)
  }
  const elsewhere = aim !== undefined && declared.some(({ target }) => !sameTarget(target, aim))
  const confirm = (): void => {
    if (declared.length === 0 || brokenJoins(options.joins, declaredIds).length > 0) return
    const attackers = declared.map(({ object, target }): [ObjectId, AttackTarget] => [object, target])
    answer(
      exerting.length > 0 || bands.length > 0 || enlisting.length > 0
        ? {
            DeclareExerting: {
              attackers,
              ...(exerting.length > 0 ? { exert: exerting } : {}),
              ...(enlisting.length > 0 ? { r114_enlist: enlisting } : {}),
              ...(bands.length > 0 ? { bands: bands.map((band) => [...band]) } : {}),
            },
          }
        : { DeclareAttackers: attackers },
    )
  }
  // With nothing focused, Enter confirms the attack that is chosen; Space is left alone.
  usePrimaryKey({ space: () => undefined, enter: confirm }, declared.length > 0)

  const heldTarget = declared.find((entry) => held.includes(entry.object))?.target
  const [heldCreature] = useObjects(held.slice(0, 1))
  const text =
    legal.length === 0
      ? 'None of your creatures can attack. Choose No attack to go on.'
      : building !== null
        ? `Choose the attackers that attack together in a band (${building.length} picked), then Done. A band is blocked as a group.`
        : cannotAim !== undefined
          ? cannotAim
          : missing.length > 0
            ? `${missingCreatures.map((object) => object?.name ?? 'A creature').join(', ')} must attack if able.`
            : declared.length > 0
              ? // The arrows and the seats count the attack already, so a creature just pressed is asked about alone.
                several && heldTarget !== undefined
                ? `${held.length > 1 ? `These ${held.length} attack` : `${heldCreature?.name ?? 'It'} attacks`} ${names.short(heldTarget)}. Press a player to switch.`
                : `${attackSummary(
                    declared.map((entry) => entry.target),
                    names,
                  )}.`
              : several && aim !== undefined
                ? `Press creatures to attack ${names.short(aim)}. Press a player to switch.`
                : `Choose the creatures that attack${aim === undefined ? '' : ` ${names.short(aim)}`}, or choose No attack.`
  const [groupCreature] = useObjects(group.slice(0, 1))
  // One of the two "Choose all attackers" is drawn at a time: the main button, or the helper beside a choice begun.
  const allAnchor = anchor('attack.all')
  const cleared = selection.ids.size === required.length && missing.length === 0

  return (
    <PromptLayout
      compact
      text={`${partyWords(options.party, seatName)}${text}`}
      meter={
        // Among several to attack each seat says what it would take; a sum over them says nothing, and takes a line.
        several ? null : (
          <ForecastTotal
            forecast={declared.length === 0 ? null : preview}
            checking={previewStatus === 'checking'}
          />
        )
      }
    >
      {options.most === undefined ? null : (
        <p data-slot="declaration-limit" className="basis-full text-xs text-muted-foreground">
          No more than {options.most} {options.most === 1 ? 'creature' : 'creatures'} can attack this combat.
        </p>
      )}
      {taxed ? (
        <p data-slot="attack-cost" className="basis-full text-xs text-muted-foreground">
          <SymbolText text={costLine(costs, true, options.mana)} />
        </p>
      ) : null}
      {(options.most_at ?? []).map(([target, most]) => (
        <p
          key={JSON.stringify(target)}
          data-slot="defender-limit"
          className="basis-full text-xs text-muted-foreground"
        >
          No more than {most} {most === 1 ? 'creature' : 'creatures'} can attack {names.short(target)} this
          combat.
        </p>
      ))}
      {(options.at_least_one ?? []).map((group) => (
        <p
          key={JSON.stringify(group)}
          data-slot="attack-at-least-one"
          className="basis-full text-xs text-muted-foreground"
        >
          You must attack{' '}
          {group.length === 0 ? '' : `${group.map((target) => names.short(target)).join(' or ')} `}
          with at least one creature this combat.
        </p>
      ))}
      {several && aim !== undefined && home === 'bar' ? (
        // A phone shows one board at a time: every defender is one press away here.
        <div
          role="radiogroup"
          aria-label="Attack at"
          data-slot="attack-at"
          className="flex min-w-0 flex-1 gap-1 overflow-x-auto p-0.5"
        >
          {defenders.map((target) => {
            const on = sameTarget(target, aim)
            return (
              <Button
                key={targetKey(target)}
                role="radio"
                aria-checked={on}
                aria-label={names.long(target)}
                variant="outline"
                className={cn(
                  'h-11 max-w-36 min-w-11 flex-1 shrink-0 px-2',
                  on && 'border-primary bg-primary/15',
                )}
                onClick={() => pickAim(targetKey(target))}
              >
                <span className="truncate">{names.short(target)}</span>
              </Button>
            )
          })}
        </div>
      ) : several && aim !== undefined ? (
        <NativeSelect
          size="sm"
          // Gives way to the buttons beside it, so they share one line: a second one covers the board on a low window.
          className="max-w-44 min-w-28 flex-1"
          aria-label="Attack at"
          value={targetKey(aim)}
          onChange={(event) => pickAim(event.target.value)}
        >
          {defenders.map((target) => (
            <NativeSelectOption key={targetKey(target)} value={targetKey(target)}>
              {names.long(target)}
            </NativeSelectOption>
          ))}
        </NativeSelect>
      ) : null}
      {aim === undefined || group.length < 2 || building !== null ? null : (
        <AttackShare
          name={groupCreature?.name ?? 'creature'}
          total={group.length}
          at={names.short(aim)}
          count={countAt(group, drawn, aim)}
          full={added === undefined || (noRoom && !drawn.has(added))}
          onLess={less}
          onMore={more}
          onShare={shareAmong.length > 1 ? share : undefined}
        />
      )}
      {several && aim !== undefined && elsewhere ? (
        <BarButton
          variant="outline"
          icon={UsersRound}
          label={`All at ${names.short(aim)}`}
          word={`All at ${names.short(aim)}`}
          onClick={allAt}
        />
      ) : null}
      {/* Before Clear, which keeps its place as this comes and goes. */}
      {declared.length === 0 || left.length === 0 ? null : (
        <BarButton
          variant="outline"
          icon={Swords}
          label="Choose all attackers"
          {...allAnchor}
          word="All"
          onClick={attackWithAll}
        />
      )}
      <BarButton
        data-slot="attack-clear"
        variant="outline"
        label="Clear"
        word="Clear"
        disabled={cleared}
        onClick={clear}
      />
      {building === null ? (
        mayBand ? (
          <BarButton
            variant="outline"
            icon={Link2}
            label="Form a band"
            word={bands.length > 0 ? `Band (${bands.length})` : 'Band'}
            onClick={startBand}
          />
        ) : null
      ) : (
        <>
          <BarButton
            variant="secondary"
            icon={Link2}
            label="Done forming the band"
            word="Done"
            disabled={building.length < 2}
            onClick={formBand}
          />
          <BarButton
            variant="outline"
            icon={Unlink}
            label="Stop forming the band"
            word="No band"
            onClick={() => setBuilding(null)}
          />
        </>
      )}
      {exertable.map((object, index) => {
        const name = exertableCreatures[index]?.name ?? 'creature'
        const on = exertedSet.has(object)
        return (
          <BarButton
            key={object}
            variant={on ? 'secondary' : 'outline'}
            icon={Zap}
            label={`Exert ${name}`}
            word={on ? 'Exerting' : 'Exert'}
            aria-pressed={on}
            onClick={() => toggleExert(object)}
          />
        )
      })}
      {enlisters.map((object, index) => {
        const name = enlisterCreatures[index]?.name ?? 'creature'
        const tapped = enlisting.find(([attacker]) => attacker === object)?.[1]
        const tappedName =
          tapped === undefined
            ? undefined
            : (enlistCreatures[enlistCandidates.indexOf(tapped)]?.name ?? 'creature')
        return (
          <BarButton
            key={`enlist-${object}`}
            variant={tapped === undefined ? 'outline' : 'secondary'}
            icon={UsersRound}
            label={
              tappedName === undefined
                ? `Enlist a creature with ${name}`
                : `${name} enlists ${tappedName}; choose the next`
            }
            word={tappedName === undefined ? 'Enlist' : `Enlist ${tappedName}`}
            aria-pressed={tapped !== undefined}
            onClick={() => nextEnlist(object)}
          />
        )
      })}
      {/* The main button chooses everything while nothing is chosen, and sends what is chosen after. */}
      {declared.length === 0 && legal.length > 0 ? (
        <BarButton
          icon={Swords}
          label="Choose all attackers"
          {...allAnchor}
          // How many that is: the creatures that cannot attack stay out of it.
          word={`Choose all (${legal.length})`}
          keepWord
          onClick={attackWithAll}
        />
      ) : (
        <BarButton
          icon={Check}
          label="Confirm attack"
          {...anchor('attack.confirm')}
          word={declared.length > 1 ? `Attack (${declared.length})` : 'Attack'}
          keepWord
          // As wide for one attacker as for nine, so No attack beside it stands still.
          className="min-w-27"
          disabled={declared.length === 0 || brokenJoins(options.joins, declaredIds).length > 0}
          style={settling ? { pointerEvents: 'none' } : undefined}
          onClick={() => {
            if (!settling) confirm()
          }}
        />
      )}
      {/* A rule that requires an attacker, or one attacker at some defenders, leaves no empty attack to choose. */}
      {required.length > 0 || (options.at_least_one ?? []).length > 0 ? null : (
        <BarButton
          variant="outline"
          icon={X}
          label="No attack"
          {...anchor('attack.none')}
          word="No attack"
          keepWord
          onClick={() => answer({ DeclareAttackers: [] })}
        />
      )}
      {declared.length === 0 ? null : (
        <PreviewOutcome
          slot="attack-outcome"
          heading="If you attack like this"
          forecast={preview}
          status={previewStatus}
        />
      )}
    </PromptLayout>
  )
}
