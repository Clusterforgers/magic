/** Goal: `?prompt=targets|targets-two|targets-trigger|targets-barred|targets-many|order|yesno|option|option-players|reassemble|mode|mode-two|mode-trigger` and those on a clock hand the viewer, at every seat count, a decision the wire parser accepts and whose players and cards are on the table, a spell that can be taken back and a triggered ability that cannot, and each can be drawn and answered on the dev table, which clears it; the reassembly asks through a Contraption of the viewer's on the battlefield, with or without `?states=1`. */
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { TableOptionsContext } from '@/features/table/tableOptions'
import { parseMessage } from '@/net/parse'
import { must } from '@/test-utils/batches'
import { fixtureGame } from './devGame'

const TARGETS = [
  'targets',
  'targets-two',
  'targets-trigger',
  'targets-barred',
  'targets-clock',
  'targets-many',
  'targets-many-clock',
] as const
const ORDERS = ['order', 'order-clock'] as const

describe.each(TARGETS)('?prompt=%s', (prompt) => {
  it.each([2, 4, 12])('faces a target decision of real players and cards at %i seats', (seats) => {
    const { pending, view } = fixtureGame({ seats, prompt }).session.store.getState()
    const { decision, id } = must(pending)
    const kind = decision.kind
    if (!('ChooseTargets' in kind)) throw new Error('not a target decision')
    const options = kind.ChooseTargets
    expect(decision.player).toBe(0)
    expect(options.legal.length).toBeGreaterThan(0)
    const ids = new Set(must(view).objects.map((o) => o.id))
    expect(ids.has(options.source)).toBe(true)
    for (const target of options.legal) {
      if ('Player' in target) expect(target.Player).toBeLessThan(seats)
      else expect(ids.has(target.Object.id)).toBe(true)
    }
    expect(options.max).toBeLessThanOrEqual(options.legal.length)
    expect(parseMessage({ type: 'Decision', id, decision }).ok).toBe(true)
  })

  it('is drawn on the table and answered, which clears it', async () => {
    const game = fixtureGame({ seats: 2, prompt })
    render(
      <GameContext value={game}>
        <TableOptionsContext value={{}}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>,
    )
    const user = userEvent.setup()
    expect(document.querySelector('[data-decision="ChooseTargets"]')).not.toBeNull()
    // The first legal target: a player or a picture in the prompt, else a card pressed on the table; the group is there only when it
    // holds something.
    const group = screen.queryByRole('group', { name: 'Legal targets' })
    const first =
      (group === null ? undefined : within(group).queryAllByRole('button')[0]) ??
      document.querySelector<HTMLElement>('[data-area] button[data-highlight="legal"]')
    if (prompt !== 'targets-two') await user.click(must(first))
    // One target answers on its press; several wait for Confirm.
    const confirm = screen.queryByRole('button', { name: /^(Confirm targets|Choose none)$/ })
    if (confirm !== null) await user.click(confirm)
    expect(document.querySelector('[data-decision]')).toBeNull()
    expect(game.session.store.getState().pending).toBeNull()
  })
})

/** The prompt names of each question kind. */
const QUESTIONS = [
  { kind: 'YesNo', prompts: ['yesno', 'yesno-clock'] },
  { kind: 'ChooseOption', prompts: ['option', 'option-players', 'option-clock', 'reassemble'] },
  { kind: 'ChooseMode', prompts: ['mode', 'mode-barred', 'mode-two', 'mode-trigger', 'mode-clock'] },
] as const

/** Answers the question in `line` as a person would: Yes, the first option or mode, or two modes, the second of which answers. */
async function answerQuestion(user: ReturnType<typeof userEvent.setup>, line: HTMLElement, prompt: string) {
  if (prompt.startsWith('yesno')) return user.click(within(line).getByRole('button', { name: 'Yes' }))
  // The options and modes: short ones in the band, the rest in the Stack column, which carries the kind too.
  const choices = [
    ...document.querySelectorAll<HTMLElement>(
      '[data-decision] [data-slot="prompt-choices"] button[aria-keyshortcuts]',
    ),
  ]
  await user.click(must(choices[0]))
  if (prompt !== 'mode-two') return
  await user.click(must(choices[1]))
}

describe.each(QUESTIONS.flatMap(({ kind, prompts }) => prompts.map((prompt) => ({ kind, prompt }))))(
  '?prompt=$prompt',
  ({ kind, prompt }) => {
    it.each([2, 4, 12])(
      'faces a %s decision whose source and players are on the table at %i seats',
      (seats) => {
        const { pending, view } = fixtureGame({ seats, prompt }).session.store.getState()
        const { decision, id } = must(pending)
        expect(kind in decision.kind).toBe(true)
        expect(decision.player).toBe(0)
        const ids = new Set(must(view).objects.map((o) => o.id))
        const options = (decision.kind as Record<string, Record<string, unknown>>)[kind] ?? {}
        expect(ids.has(options.source as number)).toBe(true)
        for (const entry of (options.options as { Player?: number }[] | undefined) ?? []) {
          if (entry.Player !== undefined) expect(entry.Player).toBeLessThan(seats)
        }
        expect(parseMessage({ type: 'Decision', id, decision }).ok).toBe(true)
      },
    )

    it('is drawn on the table and answered by a button, which clears it', async () => {
      const game = fixtureGame({ seats: 2, prompt })
      render(
        <GameContext value={game}>
          <TableOptionsContext value={{}}>
            <GameTable />
          </TableOptionsContext>
        </GameContext>,
      )
      const user = userEvent.setup()
      await answerQuestion(
        user,
        must(document.querySelector<HTMLElement>(`[data-decision="${kind}"]`)),
        prompt,
      )
      expect(document.querySelector('[data-decision]')).toBeNull()
      expect(game.session.store.getState().pending).toBeNull()
    })

    it('runs on a response clock only when asked to', () => {
      const clock = fixtureGame({ seats: 2, prompt }).session.store.getState().clock
      expect(clock !== null).toBe(prompt.endsWith('-clock'))
    })
  },
)

describe('the mode decisions', () => {
  it('give a spell a way out and a triggered ability none', () => {
    const can = (prompt: string): boolean | undefined => {
      const kind = fixtureGame({ seats: 2, prompt }).session.store.getState().pending?.decision.kind
      return kind !== undefined && 'ChooseMode' in kind ? kind.ChooseMode.can_cancel : undefined
    }
    expect([can('mode'), can('mode-two'), can('mode-trigger')]).toEqual([true, true, false])
  })
})

describe('the reassembly', () => {
  it.each([{ seats: 2 }, { seats: 4 }, { seats: 4, states: true as const }, { seats: 4, boss: 1 }])(
    'asks through one Contraption of the viewer on the battlefield at %j',
    (options) => {
      const { pending, view } = fixtureGame({ ...options, prompt: 'reassemble' }).session.store.getState()
      const kind = must(pending).decision.kind
      if (!('ChooseOption' in kind)) throw new Error('not an option decision')
      const source = must(view).objects.find((o) => o.id === kind.ChooseOption.source)
      expect(source?.zone).toBe('Battlefield')
      expect(source?.controller).toBe(must(view).viewer)
      expect(source?.subtypes).toContain('Contraption')
      expect(source?.types).not.toContain('Creature')
      const assembled = must(view).objects.filter((o) => o.permanent?.sprocket != null && o.controller === 0)
      expect(assembled).toHaveLength(1)
    },
  )
})

describe('the target decisions', () => {
  it('give a spell a way out and a triggered ability none', () => {
    const spell = fixtureGame({ seats: 2, prompt: 'targets' }).session.store.getState().pending
    const trigger = fixtureGame({ seats: 2, prompt: 'targets-trigger' }).session.store.getState().pending
    const options = (kind: object | undefined) =>
      kind !== undefined && 'ChooseTargets' in kind
        ? (kind.ChooseTargets as { can_cancel: boolean; triggered?: boolean })
        : undefined
    expect(options(spell?.decision.kind)?.can_cancel).toBe(true)
    expect(options(trigger?.decision.kind)).toMatchObject({ can_cancel: false, triggered: true })
  })

  it('offer an "any target" list of more than twelve creatures and every player at four seats', () => {
    const { pending } = fixtureGame({ seats: 4, prompt: 'targets-many' }).session.store.getState()
    const kind = must(pending).decision.kind
    if (!('ChooseTargets' in kind)) throw new Error('not a target decision')
    const objects = kind.ChooseTargets.legal.filter((target) => 'Object' in target)
    const players = kind.ChooseTargets.legal.filter((target) => 'Player' in target)
    expect(objects.length).toBeGreaterThan(12)
    expect(players).toHaveLength(4)
  })

  it('run on a response clock when asked to', () => {
    for (const prompt of ['targets-clock', 'order-clock']) {
      expect(fixtureGame({ seats: 2, prompt }).session.store.getState().clock).not.toBeNull()
    }
    expect(fixtureGame({ seats: 2, prompt: 'targets' }).session.store.getState().clock).toBeNull()
  })
})

describe.each(ORDERS)('?prompt=%s', (prompt) => {
  it.each([2, 4, 12])('faces an order decision of real triggers at %i seats', (seats) => {
    const { pending, view } = fixtureGame({ seats, prompt }).session.store.getState()
    const { decision, id } = must(pending)
    const kind = decision.kind
    if (!('OrderTriggers' in kind)) throw new Error('not an order decision')
    const ids = new Set(must(view).objects.map((o) => o.id))
    expect(kind.OrderTriggers.triggers.length).toBeGreaterThanOrEqual(2)
    for (const trigger of kind.OrderTriggers.triggers) expect(ids.has(trigger.source.id)).toBe(true)
    expect(parseMessage({ type: 'Decision', id, decision }).ok).toBe(true)
  })

  it('is drawn on the table and answered, which clears it', async () => {
    const game = fixtureGame({ seats: 2, prompt })
    render(
      <GameContext value={game}>
        <TableOptionsContext value={{}}>
          <GameTable />
        </TableOptionsContext>
      </GameContext>,
    )
    const user = userEvent.setup()
    expect(document.querySelector('[data-decision="OrderTriggers"]')).not.toBeNull()
    await user.click(must(screen.getAllByRole('button', { name: 'Confirm order' })[0]))
    expect(document.querySelector('[data-decision]')).toBeNull()
    expect(game.session.store.getState().pending).toBeNull()
  })
})
