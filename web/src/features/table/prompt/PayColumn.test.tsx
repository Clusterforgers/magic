/** Goal: the payment in the Stack column groups the mana sources by what a tap gives (Sol Ring two colourless, a Signet with its cost, a Treasure and a Command Tower of any colour, a bounce land both mana) with their marks (restricted mana, life, energy, another permanent), equal permanents share a row with a count, a row has a button for each kind its source makes, a row in use says what it pays and offers Untap and its other kinds, the circles count what is paid, floating mana the pool keeps says so, and a source of many options of several pips (a Gilded Lotus) keeps its name whole beside buttons that wrap and is offered when its surplus would float. */
import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { GameContext } from '@/features/game/gameContext'
import { GameTable } from '@/features/table/GameTable'
import { TableOptionsContext } from '@/features/table/tableOptions'
import type { Answer, ManaOption } from '@/protocol/generated'
import { must } from '@/test-utils/batches'
import { source } from '@/test-utils/mana'
import { TEST_VIEWPORT } from '@/test-utils/tableHarness'
import { fixtureGame } from '../dev/devGame'
import { groupByMade, groupWords } from './PayColumn'

/** The payment of the scene, emptied to pay by hand unless `laidOut`. */
function open(name = 'pay-sources', laidOut = false) {
  const game = fixtureGame({ seats: 2, prompt: name })
  const answer = vi.spyOn(game.session, 'answer')
  render(
    <GameContext value={game}>
      <TableOptionsContext value={{ viewport: TEST_VIEWPORT }}>
        <GameTable />
      </TableOptionsContext>
    </GameContext>,
  )
  const clear = screen.queryAllByRole('button', { name: 'Clear, to pay by hand' })[0]
  if (!laidOut && clear !== undefined) fireEvent.click(clear)
  return { answer, user: userEvent.setup() }
}
const column = (): HTMLElement => must(document.querySelector<HTMLElement>('[data-slot="pay-column"]'))
const rows = (): HTMLElement[] => [...column().querySelectorAll<HTMLElement>('[data-slot="pay-source-row"]')]
const row = (name: string): HTMLElement =>
  must(rows().find((el) => el.textContent?.startsWith(name.slice(0, 1) + name)))
const labels = (): (string | null)[] =>
  [...column().querySelectorAll('[data-slot="pay-group-label"]')].map((label) =>
    label.getAttribute('aria-label'),
  )
const tap = (name: RegExp): HTMLElement => within(column()).getByRole('button', { name })
const paid = (): string | null =>
  must(document.querySelector('[data-slot="pay-meter"]')).getAttribute('aria-label')
const captions = (): string[] =>
  [...column().querySelectorAll('[data-slot="pay-caption"]')].map((caption) => caption.textContent ?? '')

describe('the order of the sources', () => {
  const states = (): string[] =>
    rows().map((el) => {
      if (el.querySelector('[data-slot="pay-untap"], button[aria-label^="Untap"]') !== null) return 'pays'
      return el.querySelector('[data-slot="row-why"]') === null ? 'helps' : 'idle'
    })

  it.each(['pay', 'pay-sources', 'pay-hybrid', 'pay-crowd', 'pay-lotus'])(
    'puts what pays first, then what could help, then the rest in %s',
    (name) => {
      open(name, true)
      const rank = ['pays', 'helps', 'idle']
      const first = rows().map((_, at) => at)
      const groups = [...column().querySelectorAll<HTMLElement>('[data-slot="pay-group"]')]
      const all = states()
      // A group stands where its best row does.
      const best = groups.map((group) =>
        Math.min(
          ...first.filter((at) => group.contains(must(rows()[at]))).map((at) => rank.indexOf(must(all[at]))),
        ),
      )
      expect(best).toEqual([...best].sort((a, b) => a - b))
    },
  )

  it('keeps every row in its place while the payment changes', async () => {
    const { user } = open('pay-sources', true)
    const before = labels()
    await user.click(must(screen.queryAllByRole('button', { name: 'Clear, to pay by hand' })[0]))
    expect(labels()).toEqual(before)
    await user.click(must(within(column()).getAllByRole('button', { name: /^Tap / })[0]))
    expect(labels()).toEqual(before)
  })
})

describe('the sources of ?prompt=pay-sources', () => {
  it('groups them by what a tap gives: basic lands, Sol Ring, a Signet, a Treasure, a Command Tower and a bounce land', () => {
    open()
    expect(labels()).toEqual(
      expect.arrayContaining([
        'Makes 2 colorless',
        'Makes white and black, costs 1 generic',
        'Makes one mana of any color, you choose, sacrifice',
        'Makes one mana of any color, you choose',
        'Makes white and blue',
      ]),
    )
    // A source of one kind has one button; a source of any colour one for each.
    expect(within(row('Sol Ring')).getAllByRole('button')).toHaveLength(1)
    expect(
      within(row('Command Tower'))
        .getAllByRole('button')
        .map((button) => button.getAttribute('aria-label')),
    ).toEqual(['white', 'blue', 'black', 'red', 'green'].map((colour) => `Tap Command Tower for ${colour}`))
  })

  it('adds a source with a press, counts it in the circles and takes it back with Untap', async () => {
    const { user } = open()
    expect(paid()).toBe('0 of 4 paid')
    await user.click(tap(/^Tap Sol Ring for 2 colorless/))
    expect(row('Sol Ring')).toHaveAttribute('data-used')
    expect(row('Sol Ring')).toHaveTextContent('paying')
    expect(paid()).toBe('2 of 4 paid')
    expect(captions().filter((caption) => caption === 'Sol Ring')).toHaveLength(2)
    await user.click(tap(/^Untap Sol Ring/))
    expect(row('Sol Ring')).not.toHaveAttribute('data-used')
    expect(paid()).toBe('0 of 4 paid')
  })

  it('takes the colour of a source of any colour from its row, and changes it there without untapping', async () => {
    const { user } = open()
    await user.click(tap(/^Tap Command Tower for blue/))
    expect(
      within(column()).getByRole('button', { name: 'Remove blue from Command Tower' }),
    ).toBeInTheDocument()
    expect(row('Command Tower')).toHaveTextContent('paying')
    await user.click(tap(/^Switch Command Tower to green/))
    expect(
      within(column()).getByRole('button', { name: 'Remove green from Command Tower' }),
    ).toBeInTheDocument()
    expect(within(column()).queryByRole('button', { name: 'Remove blue from Command Tower' })).toBeNull()
    // A source of one kind has no other kind to switch to.
    await user.click(tap(/^Tap Sol Ring for/))
    expect(within(row('Sol Ring')).queryByRole('button', { name: /^Switch/ })).toBeNull()
  })

  it('pays {2}{W}{G} with Sol Ring, a Treasure for white and a Command Tower for green, and sends three taps', async () => {
    const { user, answer } = open()
    await user.click(tap(/^Tap Sol Ring for/))
    await user.click(tap(/^Tap Treasure for white/))
    await user.click(tap(/^Tap Command Tower for green/))
    expect(paid()).toBe('4 of 4 paid')
    await user.click(screen.getByRole('button', { name: 'Confirm payment' }))
    const [sent] = answer.mock.calls[0] as [Answer]
    const payment =
      typeof sent === 'object' &&
      'PayMana' in sent &&
      typeof sent.PayMana === 'object' &&
      'Manual' in sent.PayMana
        ? sent.PayMana.Manual
        : null
    expect(payment?.taps).toHaveLength(3)
  })

  it('says why a row is off: a Signet waits for the mana of its own cost', async () => {
    const { user } = open()
    expect(row('Orzhov Signet')).toHaveAttribute('data-off')
    expect(row('Orzhov Signet')).toHaveTextContent('Tap another source for its cost first')
    await user.click(tap(/^Tap Sol Ring for/))
    expect(row('Orzhov Signet')).not.toHaveAttribute('data-off')
  })
})

/** The viewer's untapped permanent on the board whose spoken name starts with `name`, marked for the payment. */
const onBoard = (name: RegExp): HTMLElement =>
  must(
    [...document.querySelectorAll<HTMLElement>('button[data-object-id][data-highlight]')].find((card) =>
      name.test(card.getAttribute('aria-label') ?? ''),
    ),
  )

describe('a press on a card of the board pays with it', () => {
  it.each<[string, RegExp, string | null, string]>([
    ['a basic land', /^(Plains|Forest), Basic Land/, null, '1 of 4 paid'],
    ['a land of any colour', /^Command Tower,/, 'green', '1 of 4 paid'],
    ['a land of two colours', /^Azorius Chancery,/, null, '2 of 4 paid'],
    ['Sol Ring', /^Sol Ring,/, null, '2 of 4 paid'],
  ])('%s: the card is pressed, its row lit or used, and the circles fill', async (_, name, colour, after) => {
    const { user } = open()
    const card = onBoard(name)
    expect(card).toHaveAttribute('data-highlight', 'legal')
    await user.click(card)
    if (colour !== null) {
      // A source of several kinds lights its row in the column, which asks for the kind.
      const lit = must(document.querySelector<HTMLElement>('[data-slot="pay-source-row"][data-lit]'))
      await user.click(within(lit).getByRole('button', { name: `Add ${colour} mana` }))
    }
    expect(card).toHaveAttribute('aria-pressed', 'true')
    expect(paid()).toBe(after)
    // A second press takes it back.
    await user.click(card)
    expect(card).toHaveAttribute('aria-pressed', 'false')
    expect(paid()).toBe('0 of 4 paid')
  })

  it('takes a Signet once its own cost is paid by a land pressed before it', async () => {
    const { user } = open()
    await user.click(onBoard(/^Sol Ring,/))
    const signet = onBoard(/^Orzhov Signet,/)
    await user.click(signet)
    expect(signet).toHaveAttribute('aria-pressed', 'true')
    expect(row('Orzhov Signet')).toHaveAttribute('data-used')
  })

  it.each([
    ['opens with the game payment laid out', true],
    ['lays it out again with "Pay for me"', false],
  ])('%s, and Confirm sends it', async (_name, laidOut) => {
    const { user, answer } = open('pay-sources', laidOut)
    if (!laidOut) await user.click(screen.getByRole('button', { name: 'Pay for me' }))
    expect(answer).not.toHaveBeenCalled()
    expect(paid()).toBe('4 of 4 paid')
    await user.click(screen.getByRole('button', { name: 'Confirm payment' }))
    expect(answer).toHaveBeenCalledWith({ PayMana: { Manual: expect.anything() } })
  })
})

describe('the marks of ?prompt=pay-marks', () => {
  it.each<[string, string, string]>([
    ['Ancient Ziggurat', 'only', 'mana only for creature spells'],
    ['Mana Confluence', 'life', 'pays 1 life'],
    ['Aether Hub', 'energy', 'pays 1 energy for some mana'],
    ['Springleaf Drum', 'tap', 'taps 1 more permanent'],
  ])('marks the group of %s', (name, mark, words) => {
    open('pay-marks')
    const group = must(row(name).closest('[data-slot="pay-group"]'))
    const label = must(group.querySelector('[data-slot="pay-group-label"]'))
    expect([...label.querySelectorAll('[data-mark]')].map((el) => el.getAttribute('data-mark'))).toEqual([
      mark,
    ])
    expect(label.getAttribute('aria-label')).toContain(words)
  })

  it('marks the green that the pool keeps to the end of the turn', () => {
    open('pay-marks')
    expect(
      within(within(column()).getByRole('group', { name: 'Floating mana' })).getByRole('button', {
        name: /^Spend green from your pool/,
      }),
    ).toHaveAccessibleName(/kept: 1 until end of turn$/)
  })
})

describe('a source of many options of several pips, ?prompt=pay-lotus', () => {
  const COLOURS = ['white', 'blue', 'black', 'red', 'green']

  it.each(['pay-lotus', 'pay-lotus-six'])(
    '%s: the name stands whole beside a wrapping line of five buttons of three pips each',
    (prompt) => {
      open(prompt)
      const lotus = row('Gilded Lotus')
      const name = must(lotus.querySelector('[data-slot="row-name"]'))
      expect(name).toHaveTextContent('Gilded Lotus')
      expect(name).not.toHaveClass('truncate')
      const options = must(lotus.querySelector<HTMLElement>('[data-slot="pay-row-options"]'))
      // The buttons wrap onto lines of their own under the name where they do not fit beside it.
      expect(options).toHaveClass('flex-wrap')
      expect(must(lotus.querySelector('[data-slot="pay-row-body"]'))).toHaveClass('flex-wrap')
      const buttons = within(options).getAllByRole('button')
      expect(buttons.map((button) => button.getAttribute('aria-label'))).toEqual(
        COLOURS.map((colour) => `Tap Gilded Lotus for 3 ${colour}`),
      )
      for (const button of buttons) {
        const pips = within(button).getByRole('img')
        expect(pips).toHaveClass('flex-nowrap')
        expect(pips.children).toHaveLength(3)
      }
    },
  )

  it.each<[string, string]>([
    ['pay-lotus', '1 of 1 paid'],
    ['pay-lotus-six', '3 of 6 paid'],
  ])(
    '%s: every colour of the Lotus is offered, its surplus floating, and a press pays',
    async (prompt, after) => {
      const { user } = open(prompt)
      const lotus = row('Gilded Lotus')
      expect(lotus).not.toHaveAttribute('data-off')
      for (const button of within(lotus).getAllByRole('button')) {
        expect(button).toHaveAttribute('aria-disabled', 'false')
      }
      await user.click(tap(/^Tap Gilded Lotus for 3 blue/))
      expect(row('Gilded Lotus')).toHaveAttribute('data-used')
      expect(paid()).toBe(after)
    },
  )

  it('pays {1} with the Lotus alone and sends its one tap', async () => {
    const { user, answer } = open('pay-lotus')
    await user.click(tap(/^Tap Gilded Lotus for 3 red/))
    await user.click(screen.getByRole('button', { name: 'Confirm payment' }))
    const [sent] = answer.mock.calls[0] as [Answer]
    expect(sent).toMatchObject({ PayMana: { Manual: { taps: [expect.anything()] } } })
  })
})

describe('the groups', () => {
  const forest = (object: number): ManaOption[] => [source(object, 'G')]
  const sources = new Map<number, readonly ManaOption[]>([
    [1, forest(1)],
    [2, forest(2)],
    [3, [{ ...source(3, 'C'), count: 2 }]],
    [4, [source(4, 'W', 0), source(4, 'U', 1)]],
    [5, [{ ...source(5, 'W'), also: ['Blue'], cost: [{ Generic: 1 }] }]],
  ])
  const names: Record<number, string> = {
    1: 'Forest',
    2: 'Forest',
    3: 'Sol Ring',
    4: 'Fountain',
    5: 'Signet',
  }
  const nameOf = (id: number): string => names[id] ?? 'a permanent'

  it('puts equal permanents on one row and every kind of source in its own group', () => {
    const groups = groupByMade(sources, nameOf)
    expect(groups.map((group) => group.rows.map((one) => [one.name, one.ids]))).toEqual([
      [['Forest', [1, 2]]],
      [['Sol Ring', [3]]],
      [['Fountain', [4]]],
      [['Signet', [5]]],
    ])
    expect(groups.map((group) => groupWords(group.gives, group.marks))).toEqual([
      'Makes green',
      'Makes 2 colorless',
      'Makes white or blue, you choose',
      'Makes white and blue, costs 1 generic',
    ])
  })
})
