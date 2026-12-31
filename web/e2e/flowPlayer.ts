import type { Page } from '@playwright/test'
import { Person } from '../bench/evening/person.mjs'
import type { Question, Seen, Wire } from '../bench/evening/person.mjs'
import { readFrame } from '../bench/lib/frame.mjs'

/** Between two presses, in ms: past the guard that keeps a press on Confirm from passing too (`carryOver.ts`). */
const HAND_MS = 330
/** The most times one card is played in a flow: each of its ways once (a planeswalker's abilities). */
const PLAYS = 3
/** How long the table may ask the seat nothing before the flow counts as left hanging, in ms. */
const SILENCE_MS = 15_000

interface PriorityOptions {
  playable_lands: number[]
  castable: number[]
  abilities?: { object: number }[]
  faces?: { object: number }[]
}

/** The table, and the question the seat was asked last and has not answered. */
export interface Watched {
  seen: Seen
  asked: Question | null
  over: boolean
  /** What the server refused. */
  refused: string[]
}

/** Reads the seat's own socket. */
export function watchTable(page: Page): Watched {
  const seen: Seen = {
    names: [],
    foes: [],
    shared: false,
    objects: new Map(),
    turn: { number: 0, active: 0, step: 'Untap' },
    combat: { attackers: [] },
    stack: 0,
    players: undefined,
  }
  const watched: Watched = { seen, asked: null, over: false, refused: [] }
  const take = (table: unknown): void => {
    const view = table as Pick<Seen, 'turn' | 'combat'> & {
      players: { name?: string }[]
      stack: { count: number }
    }
    Object.assign(seen, {
      turn: view.turn,
      combat: view.combat,
      players: view.players,
      stack: view.stack.count,
      names: view.players.map((player) => player.name ?? ''),
      foes: view.players.map((_, seat) => seat).filter((seat) => seat !== 0),
    })
  }
  page.on('websocket', (socket) => {
    socket.on('framesent', ({ payload }) => {
      const message = JSON.parse(String(payload)) as { type: string }
      if (message.type.startsWith('Answer')) watched.asked = null
    })
    socket.on('framereceived', ({ payload }) => {
      const message = readFrame(payload)
      if (message.type === 'Snapshot') {
        const state = message['state'] as { objects: Wire[] }
        take(state)
        seen.objects = new Map(state.objects.map((one) => [one.id, one]))
      } else if (message.type === 'Events') {
        take(message['table'])
        for (const id of message['gone'] as number[]) seen.objects.delete(id)
        for (const one of message['objects'] as Wire[]) seen.objects.set(one.id, one)
      } else if (message.type === 'Decision') {
        const { kind } = message['decision'] as { kind: Record<string, Record<string, unknown>> }
        const [entry] = Object.entries(kind)
        if (entry !== undefined)
          watched.asked = { id: message['id'] as number, kind: entry[0], options: entry[1] }
      } else if (message.type === 'GameOver') watched.over = true
      else if (message.type === 'Error') watched.refused.push(JSON.stringify(message))
    })
  })
  return watched
}

/** Plays all a hand and a board offer, each once, with presses on the page alone. */
export class FlowPlayer extends Person {
  private readonly played = new Map<number, number>()

  /** A bench measures how a player looks; a flow is only played. */
  override look(): number {
    return 40
  }

  override async at(x: number, y: number): Promise<void> {
    if (this.touch) await this.page.touchscreen.tap(x, y)
    else await this.page.mouse.click(x, y)
    await this.page.waitForTimeout(HAND_MS)
  }

  /** Every card is played once and every ability in turn; then the seat passes. */
  async Priority(options: PriorityOptions, id: number): Promise<string> {
    const offered = [
      ...options.castable,
      ...(options.faces ?? []).map((face) => face.object),
      ...(options.abilities ?? []).map((ability) => ability.object),
      ...(this.table.stack === 0 ? options.playable_lands : []),
    ]
    const land = (card: number): boolean => options.playable_lands.includes(card)
    // A named card is what the flow is about; a land's mana is never pressed for itself.
    const next = offered.find((card) => (this.played.get(card) ?? 0) < (land(card) ? 1 : PLAYS))
    if (next === undefined) return this.pass()
    const times = this.played.get(next) ?? 0
    this.played.set(next, times + 1)
    if (await this.press(this.card(next))) {
      const ways = this.page.locator(
        '[data-slot="ability-chooser"] button:not([aria-disabled="true"], [disabled])',
      )
      if (!(await this.gone(id, 250)) && (await ways.count()) > 0) {
        if (times < (await ways.count())) await this.press(ways.nth(times))
        else {
          this.played.set(next, PLAYS)
          await this.page.keyboard.press('Escape')
        }
      }
      if (await this.gone(id)) return `plays ${this.object(next).name}`
      await this.page.keyboard.press('Escape')
    }
    return this.Priority(options, id)
  }

  /** A number from 4 down, so that X counts for something; past the numbers with a button of their own, the one proposed. */
  async ChooseNumber(): Promise<string | undefined> {
    for (const number of [4, 3, 2, 1, 0]) {
      const button = this.page
        .locator('[data-slot="number-buttons"] button:not([aria-disabled="true"], [disabled])')
        .filter({ hasText: new RegExp(`^${number}(?!\\d)`) })
      if (await this.press(button.first())) return `number ${number}`
    }
    return (await this.css('[data-slot="number-confirm"]')) ? 'the number proposed' : undefined
  }

  /** A card the player looked at, one the search finds, or what they typed where the catalog cannot be searched. */
  async ChooseName(): Promise<string | undefined> {
    const shown = '[data-slot="name-looked"] button, [data-slot="name-hits"] button'
    if (await this.css(shown)) return 'a name'
    await this.page.locator('[data-slot="name-form"] input').fill('Storm Crow')
    await this.page.waitForTimeout(1000)
    const named = (await this.css(shown)) || (await this.button(/^Name what I typed/))
    return named ? 'a name' : undefined
  }

  /** The answers the bench player has no way of its own for, then what anybody would press. */
  override async anyhow(id: number): Promise<string> {
    // A card read instead of chosen covers the question on a phone.
    await this.press(this.page.getByRole('button', { name: 'Close preview' }).first())
    // What is left to divide goes to those chosen; mana comes in one color.
    if (await this.button(/^(Split the rest|Give all \d|Destroy (both|all \d))/))
      await this.button(/^Confirm/)
    else if (!(await this.button(/^All \d/))) await this.css('[data-slot="replacement-effect"]')
    return super.anyhow(id)
  }

  private async pass(): Promise<string> {
    const action = (name: string): string => `[data-region="controls"] [data-slot="${name}-action"]`
    if (!(await this.css(action('primary')))) await this.css(action('secondary'))
    return 'passes'
  }
}

/** What came of a flow: how each question was answered, and the one that could not be. */
export interface Played {
  answers: string[]
  stuck: string | null
}

/** Answers whatever `page` is asked until `done`: the other person of a flow, who is no part of what it tries. */
export async function playAlong(
  page: Page,
  watched: Watched,
  touch: boolean,
  done: () => boolean,
): Promise<void> {
  const player = new FlowPlayer(page, watched.seen, touch)
  while (!done()) {
    const question = watched.asked
    if (question !== null && (await player.current()) === String(question.id)) await player.answer(question)
    else await page.waitForTimeout(40)
  }
}

/** Plays from the first question until the turn after the one the flow begins in, or the end of the game. */
export async function playFlow(page: Page, watched: Watched, touch: boolean): Promise<Played> {
  const player = new FlowPlayer(page, watched.seen, touch)
  const answers: string[] = []
  let first: number | null = null
  let heard = Date.now()
  for (;;) {
    if (watched.over) return { answers, stuck: null }
    const question = watched.asked
    const { turn } = watched.seen
    if (question === null || (await player.current()) !== String(question.id)) {
      if (first !== null && turn.number > first + 1) return { answers, stuck: null }
      const what = question === null ? 'nothing is asked' : `${question.kind} is not shown`
      if (Date.now() - heard > SILENCE_MS) return { answers, stuck: what }
      await page.waitForTimeout(40)
      continue
    }
    first ??= turn.number
    if (turn.number > first && question.kind === 'Priority') return { answers, stuck: null }
    const said = await player.answer(question)
    answers.push(`${question.kind}: ${said}`)
    if (said === 'stuck')
      return { answers, stuck: `${question.kind} ${JSON.stringify(question.options).slice(0, 400)}` }
    heard = Date.now()
  }
}
