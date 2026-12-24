// Goal: the turn banner, priority line, mulligan progress and the read-only "what is the game waiting for" line say the right thing in every stage, step and decision kind.
import { describe, expect, it } from 'vitest'
import type { PlayState } from '@/play/store'
import type { DecisionKind, MulliganStatus, Stage, Step } from '@/protocol/generated'
import { clone, must } from '@/test-utils/batches'
import { KINDS } from '@/test-utils/decisions'
import { fixtureState } from './dev/devGame'
import { buildFixture } from './dev/fixture'
import {
  badgeParts,
  badgeText,
  piecesThatFit,
  restPieces,
  badgeTitle,
  bannerText,
  DECISION_LABEL,
  decisionName,
  describeMulligan,
  priorityText,
  replayLine,
  STEP_LABEL,
  WAIT_PHRASE,
  waitingOn,
  waitingText,
} from './turnText'
import type { BannerInput, DecisionName } from './turnText'

const NAMES = ['Alice', 'Bo', 'Cy', 'Dee', 'Eli']
const name = (seat: number): string => NAMES[seat] ?? `Seat ${seat + 1}`

// One of every decision kind, from the shared samples: the type makes a new kind fail to compile there until it has one.
const NAMES_OF_KINDS = Object.keys(KINDS) as DecisionName[]
const STEPS: Step[] = [
  'Untap',
  'Upkeep',
  'Draw',
  'Main1',
  'BeginCombat',
  'DeclareAttackers',
  'DeclareBlockers',
  'FirstStrikeDamage',
  'CombatDamage',
  'EndCombat',
  'Main2',
  'End',
  'Cleanup',
]

const base = fixtureState(buildFixture({ seats: 4 }))

/** The fixture state with the view changed by `edit` and no pending decision. */
function quiet(edit: (view: NonNullable<PlayState['view']>) => void): PlayState {
  const view = clone(must(base.view))
  edit(view)
  return { ...base, view, pending: null }
}

describe('bannerText', () => {
  const turn = (step: Step): BannerInput => ({ stage: 'Turns', turn: 5, round: 3, active: 0, step })

  it.each(STEPS)('names the %s step in the banner with its own label', (step) => {
    expect(STEP_LABEL[step]).not.toBe('')
    expect(bannerText(turn(step), name)).toBe(`Round 3 · Alice · ${STEP_LABEL[step]}`)
  })

  it('has a distinct label for every step', () => {
    expect(new Set(STEPS.map((step) => STEP_LABEL[step])).size).toBe(STEPS.length)
  })

  it('reads like the example: round, player, step', () => {
    expect(
      bannerText({ stage: 'Turns', turn: 12, round: 6, active: 2, step: 'DeclareAttackers' }, name),
    ).toBe('Round 6 · Cy · Declare attackers')
  })

  it.each<[Stage, string]>([
    ['PreGame', 'Setting up the game'],
    ['Mulligan', 'Opening hands'],
    ['Finished', 'The game is over'],
  ])('says what the game is doing in stage %s', (stage, text) => {
    expect(bannerText({ stage, turn: 0, round: 0, active: 0, step: 'Untap' }, name)).toBe(text)
  })
})

describe('a turn whose active player left', () => {
  const left = (active: number, step: Step): BannerInput => ({
    stage: 'Turns',
    turn: 5,
    round: 3,
    active,
    step,
    left: true,
  })

  it.each(STEPS)('names the seat that left in the badge and the banner, with the %s step', (step) => {
    expect(badgeText(left(1, step), 0, name)).toBe(`Bo left · Round 3 · ${STEP_LABEL[step]}`)
    expect(bannerText(left(1, step), name)).toBe(`Round 3 · Bo left · ${STEP_LABEL[step]}`)
  })

  it.each([0, 1, 2])('never says "Your turn" to seat %i, not even the one that left', (viewer) => {
    expect(badgeText(left(viewer, 'Main1'), viewer, name)).not.toContain('Your turn')
  })

  it('waits for nobody to declare attackers', () => {
    const state = fixtureState(buildFixture({ seats: 3, active: 1 }), null)
    state.view = clone(must(state.view))
    state.view.turn = { ...state.view.turn, step: 'DeclareAttackers', active_left: true }
    state.view.priority = null
    state.view.combat.attackers_declared = false
    expect(waitingOn(state)).toEqual({ kind: 'idle', label: 'Waiting for the game' })
  })
})

describe('badgeText', () => {
  const turn = (active: number, step: Step): BannerInput => ({
    stage: 'Turns',
    turn: 5,
    round: 3,
    active,
    step,
  })

  it.each(STEPS)('says "Your turn" with the %s step on the viewer\'s own turn', (step) => {
    expect(badgeText(turn(0, step), 0, name)).toBe(`Your turn · Round 3 · ${STEP_LABEL[step]}`)
  })

  it.each(STEPS)("names the other player and the %s step on an opponent's turn", (step) => {
    expect(badgeText(turn(1, step), 0, name)).toBe(`Bo's turn · Round 3 · ${STEP_LABEL[step]}`)
  })

  it.each([0, 1, 2, 3, 4])('says "Your turn" only for the viewer, seat %i', (viewer) => {
    const words = [0, 1, 2, 3, 4].map((active) => badgeText(turn(active, 'Main1'), viewer, name))
    expect(words.filter((text) => text.startsWith('Your turn'))).toHaveLength(1)
    expect(words[viewer]).toBe('Your turn · Round 3 · Precombat main')
  })

  it.each<[number, string]>([
    [0, 'Your turn · Round 3 · Precombat main'],
    [1, 'Your turn · Round 3 · Precombat main'],
    [2, "Alice and Bo's turn · Round 3 · Precombat main"],
  ])('gives a Two-Headed Giant turn to both players of the team, seen from seat %i', (viewer, text) => {
    expect(badgeText({ ...turn(0, 'Main1'), teammate: 1 }, viewer, name)).toBe(text)
  })

  it.each<[number | null, string]>([
    [0, "Your party's turn · Round 3 · Precombat main"],
    [2, "Your party's turn · Round 3 · Precombat main"],
    [3, "The party's turn · Round 3 · Precombat main"],
    [null, "The party's turn · Round 3 · Precombat main"],
  ])('names the party sharing its turn, seen from seat %s', (viewer, text) => {
    expect(badgeText({ ...turn(0, 'Main1'), party: [0, 1, 2] }, viewer, name)).toBe(text)
  })

  it.each<[number, number, string]>([
    [0, 1, "Bo's turn · you control them · Round 3 · Precombat main"],
    [1, 1, 'Your turn · Alice controls you · Round 3 · Precombat main'],
    [2, 1, "Bo's turn · Alice controls them · Round 3 · Precombat main"],
  ])("says who controls the active player to seat %i on seat %i's turn", (viewer, active, text) => {
    expect(badgeText({ ...turn(active, 'Main1'), controlledBy: 0 }, viewer, name)).toBe(text)
  })

  it('names the active player when the viewer is not known yet', () => {
    expect(badgeText(turn(0, 'Main1'), null, name)).toBe("Alice's turn · Round 3 · Precombat main")
  })

  it.each<[Stage, string]>([
    ['PreGame', 'Setting up the game'],
    ['Mulligan', 'Opening hands'],
    ['Finished', 'The game is over'],
  ])('says what the game is doing in stage %s, whoever is looking', (stage, text) => {
    expect(badgeText({ stage, turn: 0, round: 0, active: 0, step: 'Untap' }, 0, name)).toBe(text)
    expect(badgeText({ stage, turn: 0, round: 0, active: 0, step: 'Untap' }, 1, name)).toBe(text)
  })
})

describe('replayLine', () => {
  const turn = (active: number, step: Step): BannerInput => ({
    stage: 'Turns',
    turn: 5,
    round: 3,
    active,
    step,
  })

  it.each(STEPS.flatMap((step) => [0, 1, 3].map((active) => [active, step] as const)))(
    "names seat %i's turn and the %s step, never a wait",
    (active, step) => {
      const text = replayLine(turn(active, step), name)
      expect(text).toBe(`${name(active)}'s turn · ${STEP_LABEL[step]}`)
      expect(text).not.toMatch(/wait/i)
    },
  )

  it.each<[Partial<BannerInput>, string]>([
    [{ teammate: 1 }, "Alice and Bo's turn · Precombat main"],
    [{ party: [0, 1, 2] }, "The party's turn · Precombat main"],
    [{ left: true }, 'Alice left · Precombat main'],
    [{ controlledBy: 2 }, "Alice's turn · Precombat main"],
  ])('says whose turn it is in the house rules and odd turns (%o)', (extra, text) => {
    expect(replayLine({ ...turn(0, 'Main1'), ...extra }, name)).toBe(text)
  })

  it.each<[Stage, string]>([
    ['PreGame', 'Setting up the game'],
    ['Mulligan', 'Opening hands'],
    ['Finished', 'The game is over'],
  ])('says what the game is doing in stage %s', (stage, text) => {
    expect(replayLine({ stage, turn: 0, round: 0, active: 0, step: 'Untap' }, name)).toBe(text)
  })
})

describe('badgeParts', () => {
  it.each<[string, string, string]>([
    ['Your turn · Round 3 · Precombat main', 'Your turn', ' · Round 3 · Precombat main'],
    ["Alice and Bo's turn · Round 3 · Combat", "Alice and Bo's turn", ' · Round 3 · Combat'],
    [
      "Bo's turn · you control them · Round 3 · Upkeep",
      "Bo's turn",
      ' · you control them · Round 3 · Upkeep',
    ],
    ['Opening hands', 'Opening hands', ''],
  ])('splits "%s" into whose turn it is and the rest', (text, who, rest) => {
    expect(badgeParts(text)).toEqual({ who, rest })
    expect(who + rest).toBe(text)
  })
})

describe('badgeTitle', () => {
  const at = (stage: Stage): BannerInput => ({ stage, turn: 5, round: 3, active: 0, step: 'Main1' })

  it('keeps the turn number, which the badge leaves out, in the tooltip', () => {
    expect(badgeTitle(at('Turns'))).toBe('Turn 5')
  })

  it.each<Stage>(['PreGame', 'Mulligan', 'Finished'])('has none in stage %s', (stage) => {
    expect(badgeTitle(at(stage))).toBeUndefined()
  })
})

describe('priorityText', () => {
  it('says who holds priority and how many have passed', () => {
    expect(priorityText({ holder: 1, passed: [] }, 'Turns', name)).toBe('Bo has priority')
    expect(priorityText({ holder: 1, passed: [0, 2] }, 'Turns', name)).toBe('Bo has priority · 2 passed')
  })

  it('names the whole team that holds priority under shared team turns (CR 805.5)', () => {
    expect(priorityText({ holder: 1, passed: [], team: [3] }, 'Turns', name)).toBe('Bo & Dee have priority')
    expect(priorityText({ holder: 1, passed: [0, 2], team: [] }, 'Turns', name)).toBe(
      'Bo has priority · 2 passed',
    )
  })

  it('says nobody has it during a turn, and nothing outside one', () => {
    expect(priorityText(null, 'Turns', name)).toBe('Nobody has priority')
    for (const stage of ['PreGame', 'Mulligan', 'Finished'] as const)
      expect(priorityText(null, stage, name)).toBe('')
  })
})

describe('describeMulligan', () => {
  it.each<[MulliganStatus, number, string]>([
    ['NeedsHand', 0, 'Waiting for a new hand'],
    ['Deciding', 0, 'Deciding whether to keep'],
    ['Mulliganing', 1, 'Mulligan taken, waiting for the table · 1 mulligan'],
    ['Opening', 0, 'Choosing cards to begin on the battlefield'],
    ['Scrying', 1, 'Looking at the top card of their library · 1 mulligan'],
    ['Kept', 2, 'Kept their hand · 2 mulligans'],
    [{ Bottoming: 1 }, 1, 'Putting 1 card on the bottom · 1 mulligan'],
    [{ Bottoming: 3 }, 3, 'Putting 3 cards on the bottom · 3 mulligans'],
  ])('describes %j after %i mulligans', (status, mulligans, text) => {
    expect(describeMulligan(status, mulligans)).toBe(text)
  })
})

describe('decisionName', () => {
  it.each(NAMES_OF_KINDS)('names a %s decision', (kind) => {
    expect(decisionName(KINDS[kind])).toBe(kind)
    expect(DECISION_LABEL[kind]).not.toBe('')
  })
  it('names a kind it does not know neutrally, not as Discard', () => {
    expect(decisionName({ Foretell: {} } as unknown as DecisionKind)).toBe('Unknown')
  })
})

describe('waitingOn', () => {
  it.each(NAMES_OF_KINDS)("is this seat's own %s decision when one is pending", (kind) => {
    const state: PlayState = { ...base, pending: { id: 3, decision: { player: 0, kind: KINDS[kind] } } }
    const waiting = waitingOn(state)
    expect(waiting).toEqual({ kind: 'you', label: DECISION_LABEL[kind] })
    expect(waitingText(waiting, name)).toBe(`Your decision: ${DECISION_LABEL[kind]}`)
  })

  it('labels a decision kind it does not know as a plain decision', () => {
    const kind = { Foretell: {} } as unknown as DecisionKind
    const state: PlayState = { ...base, pending: { id: 3, decision: { player: 0, kind } } }
    expect(waitingOn(state)).toEqual({ kind: 'you', label: 'A decision' })
  })

  it('waits for the priority holder when it is somebody else', () => {
    const state = quiet((view) => {
      view.priority = { holder: 2, passed: [] }
    })
    expect(waitingOn(state)).toEqual({ kind: 'others', seats: [2] })
    expect(waitingText(waitingOn(state), name)).toBe('Waiting for Cy')
  })

  it('waits for each seat of the team that holds priority but this one', () => {
    const state = quiet((view) => {
      view.priority = { holder: 2, passed: [], team: [0] }
    })
    expect(waitingOn(state)).toEqual({ kind: 'others', seats: [2] })
    const apart = quiet((view) => {
      view.priority = { holder: 1, passed: [], team: [3] }
    })
    expect(waitingOn(apart)).toEqual({ kind: 'others', seats: [1, 3] })
  })

  it('has nothing to wait for when this seat holds priority but its decision has not arrived', () => {
    const state = quiet((view) => {
      view.priority = { holder: 0, passed: [] }
    })
    expect(waitingOn(state)).toEqual({ kind: 'idle', label: 'Waiting for the game' })
  })

  it('waits for the active player to declare attackers', () => {
    const state = quiet((view) => {
      view.priority = null
      view.turn = { ...view.turn, active: 3, step: 'DeclareAttackers' }
      view.combat = { attackers: [], attackers_declared: false, blockers_declared: [] }
    })
    expect(waitingOn(state)).toEqual({ kind: 'others', seats: [3] })
  })

  it('waits for the seats still choosing their opening hand, never for this one or an eliminated one', () => {
    const state = quiet((view) => {
      view.stage = 'Mulligan'
      view.priority = null
      const statuses: MulliganStatus[] = ['Deciding', 'Deciding', { Bottoming: 1 }, 'Scrying']
      view.players.forEach((player, index) => {
        player.mulligan = statuses[index] ?? 'Kept'
      })
      must(view.players[1]).lost = 'Conceded'
    })
    expect(waitingOn(state)).toEqual({ kind: 'others', seats: [2, 3] })
  })

  it('has nothing to wait for once every seat has kept', () => {
    const state = quiet((view) => {
      view.stage = 'Mulligan'
      view.priority = null
    })
    expect(waitingOn(state).kind).toBe('idle')
  })

  it('says the game is over when the stage is Finished or there is a result', () => {
    const over = { kind: 'idle', label: 'The game is over' }
    expect(
      waitingOn(
        quiet((view) => {
          view.stage = 'Finished'
        }),
      ),
    ).toEqual(over)
    expect(
      waitingOn(
        quiet((view) => {
          view.result = 'Draw'
        }),
      ),
    ).toEqual(over)
  })

  it.each(NAMES_OF_KINDS)(
    "names the other seat and its %s decision as the server tells it, over the table's priority",
    (kind) => {
      const state: PlayState = {
        ...quiet((view) => {
          view.priority = { holder: 1, passed: [] }
        }),
        deciding: [{ seat: 2, kind }],
      }
      expect(waitingOn(state)).toEqual({ kind: 'others', seats: [2], what: kind })
      expect(waitingText(waitingOn(state), name)).toBe(`Waiting for Cy ${WAIT_PHRASE[kind]}`)
    },
  )

  it.each(NAMES_OF_KINDS)("puts this seat's own pending %s decision before the others'", (kind) => {
    const state: PlayState = {
      ...base,
      pending: { id: 3, decision: { player: 0, kind: KINDS[kind] } },
      deciding: [
        { seat: 0, kind },
        { seat: 1, kind: 'Mulligan' },
      ],
    }
    expect(waitingOn(state)).toEqual({ kind: 'you', label: DECISION_LABEL[kind] })
  })

  it('waits for the seats still deciding together, once each and never for this one', () => {
    const state: PlayState = {
      ...base,
      pending: null,
      deciding: [
        { seat: 0, kind: 'Mulligan' },
        { seat: 2, kind: 'Mulligan' },
        { seat: 3, kind: 'Mulligan' },
      ],
    }
    expect(waitingText(waitingOn(state), name)).toBe('Waiting for Cy and Dee to keep or mulligan')
  })

  it('names the seats without a deed when they decide different things or a kind it does not know', () => {
    const mixed: PlayState = {
      ...base,
      pending: null,
      deciding: [
        { seat: 1, kind: 'Mulligan' },
        { seat: 2, kind: 'BottomCards' },
      ],
    }
    expect(waitingText(waitingOn(mixed), name)).toBe('Waiting for Bo and Cy')
    const unknown = { ...base, pending: null, deciding: [{ seat: 1, kind: 'Foretell' as DecisionName }] }
    expect(waitingText(waitingOn(unknown), name)).toBe('Waiting for Bo')
  })

  it('has nothing to wait for when the server asks only this seat and its decision has not arrived', () => {
    const state: PlayState = { ...base, pending: null, deciding: [{ seat: 0, kind: 'Priority' }] }
    expect(waitingOn(state)).toEqual({ kind: 'idle', label: 'Waiting for the game' })
  })

  it('says the game is over even while the last word named a seat', () => {
    const state: PlayState = {
      ...quiet((view) => {
        view.result = 'Draw'
      }),
      deciding: [{ seat: 1, kind: 'Priority' }],
    }
    expect(waitingOn(state)).toEqual({ kind: 'idle', label: 'The game is over' })
  })

  it('has nothing to wait for before there is a view', () => {
    expect(waitingOn({ ...base, view: null, pending: null })).toEqual({
      kind: 'idle',
      label: 'Waiting for the game',
    })
  })
})

describe('waitingText', () => {
  it.each([
    [[1], 'Waiting for Bo'],
    [[1, 2], 'Waiting for Bo and Cy'],
    [[1, 2, 3], 'Waiting for Bo, Cy and Dee'],
    [[1, 2, 3, 4], 'Waiting for 4 players'],
  ])('lists %j as "%s"', (seats, text) => {
    expect(waitingText({ kind: 'others', seats }, name)).toBe(text)
  })

  it('prints an idle label as it is', () => {
    expect(waitingText({ kind: 'idle', label: 'The game is over' }, name)).toBe('The game is over')
  })
})

describe('piecesThatFit', () => {
  const words = ' · you control them · Round 3 · Declare blockers'
  const widths = [130, 60, 120]

  it('cuts the rest before each dot and loses no character', () => {
    expect(restPieces(words)).toEqual([' · you control them', ' · Round 3', ' · Declare blockers'])
    expect(restPieces(words).join('')).toBe(words)
    expect(restPieces('')).toEqual([])
  })

  it.each([
    [310, [true, true, true]],
    [309, [true, false, true]],
    [250, [true, false, true]],
    [249, [true, false, false]],
    [129, [false, false, false]],
    [0, [false, false, false]],
  ])('in %i px keeps whole pieces only, the round going before the step', (room, kept) => {
    expect(piecesThatFit(restPieces(words), widths, room)).toEqual(kept)
  })

  it('never keeps more than the room holds, whatever the widths', () => {
    for (let room = 0; room <= 320; room += 7) {
      const kept = piecesThatFit(restPieces(words), widths, room)
      expect(widths.reduce((sum, width, at) => sum + (kept[at] === true ? width : 0), 0)).toBeLessThanOrEqual(
        room,
      )
    }
  })
})
