/**
 * A prompt-driven player. Every seat runs its own loop: wait for the next decision prompt (`[data-decision]` with a
 * new `data-decision-id`), read what the page offers, answer it with real clicks, repeat until the game-over screen.
 * Nothing sleeps: the loop waits on the page itself, and a run that stops moving fails with the last thing each seat saw.
 */
import { errors } from '@playwright/test'
import type { Locator, Page } from '@playwright/test'
import type { Player } from './lobby'

/** How a seat plays. */
export interface Style {
  /** Block the first attacker with every creature that can block (a gang block); otherwise answer "No blocks". */
  blocks: boolean
  /** Confirm the payment the game lays out; otherwise clear it and tap sources by hand until the cost is covered. */
  autoPay: boolean
  /** In a priority window with nothing to play press "End turn" (the server passes for the rest of the turn); otherwise continue. */
  yields: boolean
  /** Take a mulligan on an opening hand with fewer than two or more than five lands; otherwise always keep. */
  mulligans?: boolean
  /** The players to attack, most wanted first: with several defenders the seat attacks the first of them that is one; otherwise the table's own pick. */
  aim?: readonly string[]
  /** The name of this seat's commander: once it was cast and stands on the battlefield at the seat's turn, it goes back to the command zone through the manual menu, so that it is cast again and pays the tax. */
  recall?: string
}

export interface Card {
  id: string
  label: string
  land: boolean
}

export interface Control {
  label: string
  disabled: boolean
}

/** What one decision prompt shows, read in a single step so it cannot change halfway. */
export interface Seen {
  over: false
  /** The decision kind: `data-decision`. */
  kind: string
  /** The decision id: `data-decision-id`, new for every decision even when the kind repeats. */
  id: string
  /** The turn badge, such as "Ada's turn · Round 3 · End step": where in the game the decision is asked. */
  banner: string
  /** The turn number of the badge (`data-turn`), which counts every turn of every seat; 0 before the first. */
  turn: number
  text: string
  buttons: Control[]
  /** Cards of this seat's hand the prompt marks legal. */
  hand: Card[]
  /** This seat's commanders in the command zone the prompt marks legal (cast from the end of the hand dock). */
  command: Card[]
  /** Cards on this seat's battlefield the prompt marks legal. */
  board: Card[]
  /** The zone chips (graveyard, exile) that hold a card the prompt marks legal, as "graveyard 1". */
  zones: string[]
}

type Observed = { over: true } | Seen

/**
 * Runs in the page. Gives the game-over screen, or the decision prompt unless its id is `answered`, or null while
 * there is neither. A prompt marks its cards before it is drawn (layout effects), so a read between two tasks is whole.
 */
export function look(arg: { me: string; answered: string | null }): Observed | null {
  if (document.querySelector('#over-title') !== null) return { over: true }
  const root = document.querySelector<HTMLElement>('[data-decision]')
  const id = root?.dataset['decisionId']
  if (root === null || id === undefined || id === arg.answered) return null
  // The sentence arrives in a deferred render after the prompt's first one, so that a screen reader announces it. A
  // read before then has nothing to parse ("0 of 2 chosen"), and Discard would pick no cards. A prompt drawn in the centre
  // overlay (the opening hands) carries its kind there too, outside the band's line.
  const text = document.querySelector('[data-decision] [data-slot="prompt-text"]')?.textContent ?? ''
  if (text === '') return null
  const legal = (scope: string): Card[] =>
    Array.from(
      document.querySelectorAll<HTMLElement>(`${scope} button[data-object-id][data-highlight="legal"]`),
    ).map((element) => {
      const label = element.getAttribute('aria-label') ?? ''
      return { id: element.dataset['objectId'] ?? '', label, land: /\bLand\b/.test(label) }
    })
  return {
    over: false,
    kind: root.dataset['decision'] ?? '',
    id,
    banner: document.querySelector('[data-slot="banner"]')?.textContent ?? '',
    turn: Number(document.querySelector<HTMLElement>('[data-slot="banner"]')?.dataset['turn'] ?? 0),
    text,
    // The band's answers and what the prompt draws in the Stack column or the decision sheet, which carry the kind too.
    buttons: Array.from(document.querySelectorAll<HTMLButtonElement>('[data-decision] button')).map(
      (button) => ({
        // The accessible name, as `getByRole` reads it: the combat bar's buttons show "All" and are named "Choose all attackers".
        label: (button.getAttribute('aria-label') ?? button.textContent ?? '').trim(),
        disabled: button.disabled || button.getAttribute('aria-disabled') === 'true',
      }),
    ),
    hand: legal(`ul[aria-label="${arg.me}'s hand"]`),
    command: legal(`ul[aria-label="${arg.me}'s commanders in the command zone"]`),
    board: legal(`section[aria-label="${arg.me}'s battlefield"]`),
    zones: Array.from(document.querySelectorAll<HTMLElement>('[data-zone][data-legal]')).map(
      (zone) => `${zone.dataset['zone'] ?? '?'} ${zone.dataset['legal'] ?? '?'}`,
    ),
  }
}

/**
 * Runs in the page while a blocker is chosen. Gives the cards marked legal that are not among the blockers `own`: the
 * attackers the chosen blocker may block, in the order the table draws them.
 */
export function attackersOffered(own: readonly string[]): string[] {
  const ids = Array.from(
    document.querySelectorAll<HTMLElement>('button[data-object-id][data-highlight="legal"]'),
  )
  return ids
    .map((element) => element.dataset['objectId'] ?? '')
    .filter((id) => id !== '' && !own.includes(id))
}

/**
 * A priority window with nothing to play: no card of the hand, the command zone, the graveyard or the exile and no
 * ability on the battlefield is legal, so it can be passed and nothing else. An untapped land is marked legal for its
 * mana ability, which is never a play (`can_act`, [ui-design.md](../../docs/ui-design.md)), so a land alone leaves the
 * window idle; a land that names an ability to activate (a sacrifice outlet, a cycling land) is a play, like any other
 * legal permanent. The server asks only a seat with a play, a stop, Full Control or a by-hand clause to apply.
 */
export const isIdle = (seen: Seen): boolean =>
  seen.kind === 'Priority' &&
  seen.hand.length === 0 &&
  seen.command.length === 0 &&
  seen.zones.length === 0 &&
  seen.board.every((permanent) => permanent.land && !hasAbility(permanent))

/** How often a play is chosen in one window before the run leaves it alone: a play that comes back unanswered is tried once more. */
const MAX_TRIES = 2

/** The state shared by both seats' loops: the step budget, the stall clock and the trail kept for a failure. */
export class Run {
  steps = 0
  /** Decisions answered, by kind. */
  readonly kinds = new Map<string, number>()
  /** Priority windows each seat (by name) was asked about with no card, commander or ability to play; a seat with no stop and Full Control off is asked none. */
  readonly idle = new Map<string, number>()
  /** Where each seat (by name) was asked those windows, as the turn banner says it. */
  readonly idleAt = new Map<string, string[]>()
  /** Times each seat (by name) pressed "End turn" to have the server pass for it until the turn ended. */
  readonly yields = new Map<string, number>()
  readonly trail: string[] = []
  /** The card each seat (by name) last played or cast, so that a cancelled cast can be remembered. */
  readonly lastPlay = new Map<string, string>()
  /** The turn each seat (by name) last cast its commander from the command zone in. */
  readonly castOn = new Map<string, number>()
  /** The seats (by name) that sent their commander back by hand (`Style.recall`). */
  readonly recalled = new Set<string>()
  /** Cards whose cast was cancelled (no legal target, a cost that cannot be met): the driver does not try them again. */
  readonly skip = new Set<string>()
  /** Times each play was chosen in a window, by `card id@banner`: a play that comes back to the same window unanswered is not tried a third time there. */
  readonly attempts = new Map<string, number>()
  /** The plays that came back to the same window with no prompt, as "Cy: Spectral Steel at Your turn · 19 · Precombat main". */
  readonly unanswered: string[] = []
  /** Set by the first loop that fails, so the other stops instead of waiting out the stall limit. */
  failure: Error | null = null
  /** Set by a hook to end every seat's loop at its next decision, for a run that plays some turns and not to the end. */
  done = false
  private lastProgress = Date.now()

  readonly maxSteps: number
  readonly stallMs: number

  constructor(maxSteps: number, stallMs: number) {
    this.maxSteps = maxSteps
    this.stallMs = stallMs
  }

  /** Counts one answered decision; fails once the budget is spent. */
  step(who: string, kind: string, line: string): void {
    this.steps += 1
    this.kinds.set(kind, (this.kinds.get(kind) ?? 0) + 1)
    this.lastProgress = Date.now()
    this.trail.push(`${String(this.steps).padStart(4)} ${who} ${kind}: ${line}`)
    if (this.steps > this.maxSteps) {
      throw new Error(`No winner after ${this.maxSteps} decisions. Last steps:\n${this.tail()}`)
    }
  }

  /** Whether `play` may be chosen in the window `banner`: not skipped, and not yet chosen twice there. */
  fresh(play: Card, banner: string): boolean {
    return !this.skip.has(play.id) && (this.attempts.get(`${play.id}@${banner}`) ?? 0) < MAX_TRIES
  }

  /** Counts a choice of `play` in the window `banner`; the last try allowed there is written to `unanswered`. */
  tried(who: string, play: Card, banner: string): void {
    const key = `${play.id}@${banner}`
    const count = (this.attempts.get(key) ?? 0) + 1
    this.attempts.set(key, count)
    if (count === MAX_TRIES) this.unanswered.push(`${who}: ${play.label.split(',')[0]} at ${banner}`)
  }

  /** Throws when the other loop failed, a page threw, or nobody has answered anything for `stallMs`. */
  check(player: Player): void {
    if (this.failure !== null) throw new Error(`stopping, the other seat failed: ${this.failure.message}`)
    const [thrown] = player.errors
    if (thrown !== undefined) throw new Error(`${player.name}'s page threw: ${thrown}`)
    if (Date.now() - this.lastProgress > this.stallMs) {
      throw new Error(`No decision was answered for ${this.stallMs} ms. Last steps:\n${this.tail()}`)
    }
  }

  /** "364 decisions (Priority 280, PayMana 30, ...), idle windows: Ada 0, Bo 31, turns ended: Bo 12". */
  summary(): string {
    const kinds = [...this.kinds].map(([kind, count]) => `${kind} ${count}`).join(', ')
    const idle = [...this.idle].map(([name, count]) => `${name} ${count}`).join(', ')
    const ended = [...this.yields].map(([name, count]) => `${name} ${count}`).join(', ')
    return `${this.steps} decisions (${kinds})${idle === '' ? '' : `, idle windows: ${idle}`}${
      ended === '' ? '' : `, turns ended: ${ended}`
    }`
  }

  private tail(): string {
    return this.trail.slice(-12).join('\n')
  }
}

/** How long one wait on the page lasts before the loop checks that the run is still healthy. */
const POLL_MS = 2_000

async function nextDecision(player: Player, answered: string | null, run: Run): Promise<Observed> {
  for (;;) {
    if (run.done) return { over: true }
    run.check(player)
    try {
      const handle = await player.page.waitForFunction(
        look,
        { me: player.name, answered },
        { timeout: POLL_MS },
      )
      return (await handle.jsonValue()) as Observed
    } catch (error) {
      if (!(error instanceof errors.TimeoutError)) throw error
    }
  }
}

/** The decision shown right now, or null; unlike `nextDecision` this does not wait. */
async function seeNow(player: Player): Promise<Seen | null> {
  const seen = await player.page.evaluate(look, { me: player.name, answered: null })
  return seen === null || seen.over ? null : seen
}

interface Turn {
  player: Player
  style: Style
  seen: Seen
  run: Run
}

/** Waits up to `ms` for the decision shown now to satisfy `ready`; returns it, or null when it did not in time. */
async function watch(player: Player, ready: (seen: Seen) => boolean, ms = 3_000): Promise<Seen | null> {
  const end = Date.now() + ms
  for (;;) {
    const seen = await seeNow(player)
    if (seen !== null && ready(seen)) return seen
    if (Date.now() > end) return null
    await player.page.waitForTimeout(100)
  }
}

/** Whether the card's spoken name says it has an ability to activate, so that a click on it may open the chooser beside its play. */
export const hasAbility = (card: Card): boolean => /\bActivate\b/.test(card.label)

/** Whether the card can be cast or played: a hand card that is legal for its ability alone (cycling) says it is "not castable". */
export const isPlayable = (card: Card): boolean => !/, not castable/.test(card.label)

const named = (card: Card): string => card.label.split(',')[0] ?? card.label
const prompt = (page: Page): Locator => page.locator('[data-decision]')
// A window over the table repeats the home's answers after it: the first is the home's.
const button = (page: Page, name: string): Locator =>
  prompt(page).getByRole('button', { name, exact: true }).first()
/** The Confirm of the trays, which goes on to say what it does ("Confirm: Keep it on top"). */
const confirmTrays = (page: Page): Locator =>
  prompt(page)
    .getByRole('button', { name: /^(Confirm|No modes|Find nothing|\w+ (none|nothing)$)/ })
    .first()
/** The prompt's Cancel ("Cancel the spell", "Cancel the ability"): backs out of the spell or ability being announced. */
const undo = (page: Page): Locator => prompt(page).locator('[data-slot="undo"]').first()
/**
 * The Priority prompt's primary button: its words depend on the moment ("Next: Combat", "Continue"...), its slot does
 * not. The prompt draws it in the controls dock at the bottom right of the table, away from the prompt's own line.
 */
const primary = (page: Page): Locator => page.locator('[data-region="controls"] [data-slot="primary-action"]')
/** "End turn" beside the primary button; in the last window of one's own turn it is drawn alone. */
const endTurn = (page: Page): Locator =>
  page.locator('[data-region="controls"] [data-slot="secondary-action"]')
const card = (page: Page, id: string): Locator => page.locator(`button[data-object-id="${id}"]`)

/**
 * Presses `target` at a point where it lies on top, as a player presses the part of a card they see: a land of a
 * fanned pile shows only its name line above the next, so its centre belongs to the card over it.
 */
export async function pressShown(target: Locator): Promise<void> {
  await target.scrollIntoViewIfNeeded()
  const point = await target.evaluate((element) => {
    const box = element.getBoundingClientRect()
    for (const down of [0.5, 0.08, 0.2, 0.8, 0.92]) {
      for (const across of [0.5, 0.2, 0.8]) {
        const x = box.left + box.width * across
        const y = box.top + box.height * down
        const hit = document.elementFromPoint(x, y)
        if (hit !== null && element.contains(hit)) return { x, y }
      }
    }
    return null
  })
  if (point === null) await target.click()
  else await target.page().mouse.click(point.x, point.y)
}
const enabled = (seen: Seen, label: string): boolean =>
  seen.buttons.some((control) => control.label === label && !control.disabled)

/** Whether the question `id` is gone a moment after a press on it: the press answered. */
async function answeredBy(page: Page, id: string | null): Promise<boolean> {
  return page
    .waitForFunction(
      (was) => document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') !== was,
      id,
      { timeout: 400 },
    )
    .then(
      () => true,
      () => false,
    )
}

/** The dock takes no pass or End turn for 300 ms after a payment (`justPaid`), so that one press does not do both. */
const AFTER_PAYMENT_MS = 350

/**
 * Presses one of the payment prompt's "pay for me" buttons. The server refuses a payment the seat's mana cannot make
 * ("That answer is not allowed") and the prompt stays, so a prompt that is still the same after two seconds is
 * backed out of with Cancel.
 */
async function payFor(page: Page, label: string, id: string, done: string): Promise<string> {
  await button(page, label).click()
  const moved = await page
    .waitForFunction(
      (was) => document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') !== was,
      id,
      { timeout: 2_000 },
    )
    .then(
      () => true,
      () => false,
    )
  if (moved) {
    await page.waitForTimeout(AFTER_PAYMENT_MS)
    return done
  }
  // "Pay for me" lays the game's payment out for a Confirm when "Always pay for me" is off.
  const confirm = button(page, 'Confirm payment')
  if ((await confirm.count()) > 0 && (await confirm.isEnabled())) {
    await confirm.click()
    await page.waitForTimeout(AFTER_PAYMENT_MS)
    return done
  }
  await undo(page).click()
  return 'cancels casting, the server refused the payment'
}

/**
 * With several defenders, picks the first of `wanted` the "Attack at" list offers and returns its name; null when the
 * list is not there (one defender) or offers none of them, which leaves the table's pick.
 */
export async function aimAt(page: Page, wanted: readonly string[]): Promise<string | null> {
  const list = prompt(page).getByLabel('Attack at')
  if (wanted.length === 0 || (await list.count()) === 0) return null
  // On a phone every defender is a button of one row.
  if ((await list.getAttribute('role')) === 'radiogroup') {
    for (const candidate of wanted) {
      const one = list.getByRole('radio', { name: candidate, exact: true })
      if ((await one.count()) === 0) continue
      await one.click()
      return candidate
    }
    return null
  }
  const offered = await list.locator('option').allTextContents()
  const name = wanted.find((candidate) => offered.includes(candidate))
  if (name === undefined) return null
  await list.selectOption({ label: name })
  return name
}

/**
 * Sends the commander `name` from the battlefield back to the command zone with the card's manual menu (a right
 * click, Move to, Command zone). Returns false while the commander is not on the battlefield.
 */
async function recallCommander(player: Player, name: string): Promise<boolean> {
  const { page } = player
  const commander = page
    .locator(
      `section[aria-label="${player.name}'s battlefield"] button[data-object-id][aria-label^="${name}"]`,
    )
    .first()
  if ((await commander.count()) === 0) return false
  await commander.click({ button: 'right' })
  await page.locator('[data-item="move-Command"]').click()
  return true
}

/**
 * A card with an ability beside its play (cycling beside the cast) opens a chooser at the card instead of answering.
 * Waits until the chooser is up or the next decision has come, and picks `play` (`land` or `cast`) in the chooser.
 * Gives the words the trail adds: " from the chooser", or nothing when the click answered at once.
 */
export async function pickPlay(page: Page, was: string, play: 'land' | 'cast'): Promise<string> {
  const outcome = await page
    .waitForFunction(
      (id) =>
        document.querySelector('[data-slot="ability-chooser"]') !== null
          ? 'chooser'
          : document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') !== id
            ? 'moved'
            : false,
      was,
      { timeout: POLL_MS },
    )
    .then(
      (handle) => handle.jsonValue(),
      (error: unknown) => {
        if (error instanceof errors.TimeoutError) return 'none'
        throw error
      },
    )
  if (outcome !== 'chooser') return ''
  await page.locator(`[data-slot="ability-chooser"] [data-play="${play}"]`).click()
  return ' from the chooser'
}

/** Presses what a question of several parts still asks for, until it is answered; says how many presses it took. */
async function pressRest(page: Page, asked: string | null): Promise<string> {
  for (let more = 0; more < 6; more += 1) {
    if (await answeredBy(page, asked)) return more === 0 ? '' : ` and ${more} more`
    const open = await legalTargets(page)
    if ((await open.count()) === 0) return more === 0 ? '' : ` and ${more} more`
    await pressShown(open.first())
  }
  return ' and 6 more'
}

/**
 * The targets a ChooseTargets prompt offers to press. A player and a card the table does not draw are buttons of the
 * "Legal targets" group; a card on the table is pressed there, where it wears the legal mark. While the choice overlay
 * is open (a long list, or every choice on a phone) it lies dimmed over the boards, so only its own buttons are pressed.
 */
export async function legalTargets(page: Page): Promise<Locator> {
  const group =
    '[data-decision] [role="group"][aria-label="Legal targets"] button:not([disabled]):not([aria-disabled="true"])'
  if ((await page.locator('[data-slot="choice-overlay"][data-decision="ChooseTargets"]').count()) > 0)
    return page.locator(group)
  const board =
    ':is([data-area="opponents"], [data-area="own"], [data-area="hand"]) button[data-object-id][data-highlight="legal"]'
  return page.locator(`${group}, ${board}`)
}

/** Confirms the first answer for each of several cards, where they are asked as one question. */
async function answersEach(page: Page): Promise<boolean> {
  const confirm = page.locator('[data-slot="each-confirm"]')
  if ((await confirm.count()) === 0) return false
  await confirm.click()
  return true
}

/** Each decision kind's answer; the string says what was done, for the trail. */
const ANSWERS: Record<string, (turn: Turn) => Promise<string>> = {
  async Mulligan({ player, style, seen }) {
    // A hand of real decks can have no land at all, and a game on it plays nothing: such a hand (or one that is all
    // lands) goes back, as a player would do.
    if (style.mulligans && enabled(seen, 'Mulligan')) {
      const labels = await player.page
        .locator(`ul[aria-label="${player.name}'s hand"] button[data-object-id]`)
        .evaluateAll((cards) => cards.map((element) => element.getAttribute('aria-label') ?? ''))
      const lands = labels.filter((label) => /\bLand\b/.test(label)).length
      if (labels.length > 0 && (lands < 2 || lands > 5)) {
        await button(player.page, 'Mulligan').click()
        return `takes a mulligan: ${lands} lands in ${labels.length} cards`
      }
    }
    await button(player.page, 'Keep').click()
    return 'keeps the opening hand'
  },

  async Priority({ player, style, seen: first, run }) {
    let seen = first
    const turn = seen.turn
    let recalled = ''
    const castOn = run.castOn.get(player.name)
    if (
      style.recall !== undefined &&
      !run.recalled.has(player.name) &&
      castOn !== undefined &&
      turn > castOn &&
      seen.banner.startsWith('Your turn') &&
      (await recallCommander(player, style.recall))
    ) {
      run.recalled.add(player.name)
      recalled = `sends ${style.recall} back to the command zone, `
      // The prompt marks the commander in the command zone again if it can be cast; give the table a moment to say so.
      seen = (await watch(player, (now) => now.command.length > 0)) ?? seen
    }
    // Lands first, so the mana is there for the creature that follows, then a commander; with nothing to play, go on.
    // A hand card that is legal for its ability alone (cycling) is left in the hand: the run casts and plays.
    const fresh = (candidate: Card): boolean => run.fresh(candidate, seen.banner)
    const open = seen.hand.filter((candidate) => fresh(candidate) && isPlayable(candidate))
    const commander = seen.command.find(fresh)
    const play = open.find((candidate) => candidate.land) ?? commander ?? open[0]
    if (play === undefined) {
      if (style.yields && (await endTurn(player.page).count()) > 0) {
        await endTurn(player.page).click()
        run.yields.set(player.name, (run.yields.get(player.name) ?? 0) + 1)
        return `${recalled}ends the turn`
      }
      // The last window of one's own turn has no primary button: "End turn" alone moves on.
      if ((await primary(player.page).count()) === 0) {
        await endTurn(player.page).click()
        return `${recalled}ends the turn`
      }
      await primary(player.page).click()
      return `${recalled}continues`
    }
    run.lastPlay.set(player.name, play.id)
    run.tried(player.name, play, seen.banner)
    if (play === commander) run.castOn.set(player.name, turn)
    await card(player.page, play.id).click()
    // With an ability beside the play, one that cannot be paid too, the click opens a chooser and the cast or the land
    // is picked in it.
    const chooser = await pickPlay(player.page, seen.id, play.land ? 'land' : 'cast')
    return `${recalled}${play.land ? 'plays' : 'casts'} ${named(play)}${chooser}`
  },

  async PayMana({ player, style, seen }) {
    const { page } = player
    // The payment opens laid out: Confirm pays it.
    if (style.autoPay && enabled(seen, 'Confirm payment')) {
      return payFor(page, 'Confirm payment', seen.id, 'pays automatically')
    }
    // By hand: clear it, then tap the first source the prompt offers until "Confirm payment" lights up.
    let now: Seen | null = seen
    const clear = button(page, 'Clear, to pay by hand')
    if ((await clear.count()) > 0) {
      await clear.click()
      now = await seeNow(player)
    }
    const tapped: string[] = []
    while (now !== null && now.id === seen.id) {
      if (enabled(now, 'Confirm payment')) {
        await button(page, 'Confirm payment').click()
        await page.waitForTimeout(AFTER_PAYMENT_MS)
        return `pays by hand with ${tapped.join(', ')}`
      }
      const source = now.board[0]
      if (source === undefined) break
      // The head of the card: a land of a fanned pile shows only its name line above the next.
      await card(page, source.id).click({ position: { x: 10, y: 6 } })
      // A land that makes more than one kind of mana asks which: a coloured choice is taken before a colourless one.
      const pressed = card(page, source.id).and(page.locator('[aria-pressed="true"]'))
      // Its row in the Stack column lights and offers a button for each kind that still helps.
      const row = '[data-slot="pay-source-row"][data-lit] [data-slot="pay-tap"]:not([aria-disabled="true"])'
      const choices = page.locator(row)
      await pressed.or(choices.first()).first().waitFor()
      if (await choices.first().isVisible()) {
        const coloured = page.locator(`${row}:not([aria-label*="colorless" i])`)
        await ((await coloured.count()) > 0 ? coloured : choices).first().click()
        await pressed.waitFor()
      }
      tapped.push(named(source))
      now = await seeNow(player)
    }
    // After some picks the prompt offers to pay the rest instead of paying everything automatically.
    const rest = now !== null && enabled(now, 'Pay the rest for me') ? 'Pay the rest for me' : 'Pay for me'
    if (now !== null && enabled(now, rest)) {
      return payFor(page, rest, seen.id, 'pays automatically (nothing left to tap by hand)')
    }
    await undo(page).click()
    return 'cancels casting, the cost could not be met'
  },

  async DeclareAttackers({ player, style, seen }) {
    if (!enabled(seen, 'Choose all attackers')) {
      await button(player.page, 'No attack').click()
      return 'has nothing to attack with'
    }
    const at = await aimAt(player.page, style.aim ?? [])
    await button(player.page, 'Choose all attackers').click()
    await button(player.page, 'Confirm attack').click()
    return `attacks ${at ?? 'with everything'}`
  },

  async DeclareBlockers({ player, style, seen }) {
    if (!style.blocks || seen.board.length === 0) {
      await button(player.page, 'No blocks').click()
      return 'does not block'
    }
    // Every blocker goes on the first attacker; two or more on one attacker make its controller split the damage.
    const { page } = player
    const own = seen.board.map((blocker) => blocker.id)
    // "Attacker X blocks": the list drawn while a blocker waits for the attacker it blocks.
    const asking = page.getByRole('combobox', { name: /^Attacker .* blocks$/ })
    let target: string | undefined
    for (const blocker of seen.board) {
      await card(page, blocker.id).click()
      // The card is marked selected once the click took. A creature that can block one attacker blocks it at once;
      // any other is chosen and waits for a click on the attacker it blocks.
      await page.locator(`button[data-object-id="${blocker.id}"][data-highlight="selected"]`).waitFor()
      if ((await asking.count()) === 0) continue
      const choices = await page.evaluate(attackersOffered, own)
      const attacker = target !== undefined && choices.includes(target) ? target : choices[0]
      if (attacker === undefined)
        throw new Error(`${named(blocker)} waits for an attacker that no card offers`)
      target ??= attacker
      await card(page, attacker).click()
      await asking.waitFor({ state: 'detached' })
    }
    await button(player.page, 'Confirm blocks').click()
    return `blocks with ${seen.board.map(named).join(', ')}`
  },

  async AssignDamage({ player }) {
    // The prompt starts from a legal split (lethal damage in order, the rest to the last blocker).
    await button(player.page, 'Confirm').click()
    return 'confirms the suggested damage split'
  },

  Discard: chooseCards,
  BottomCards: chooseCards,

  // The questions of real cards. A prompt the web has not built yet ("ChooseNumber") is not here: the run fails on it
  // with the prompt's words, which is the finding.
  async ChooseTargets({ player }) {
    const { page } = player
    const legal = await legalTargets(page)
    const confirm = prompt(page).getByRole('button', { name: /^(Confirm targets|Choose none)$/ })
    const asked = await prompt(page).getAttribute('data-decision-id')
    const count = await legal.count()
    if (count === 0) {
      await undo(page).click()
      return 'has no legal target and cancels'
    }
    const names: string[] = []
    for (let index = 0; index < count; index += 1) {
      const target = legal.nth(index)
      // A card picture is named by its label, a player's button by its words.
      names.push(((await target.getAttribute('aria-label')) ?? (await target.textContent()) ?? '').trim())
      // One target, or up to one, answers on its press: there is no Confirm to wait for.
      const onPress = (await confirm.count()) === 0
      await pressShown(target)
      // Nor for the last one of a full choice that can be taken back, which answers too.
      if (await answeredBy(page, asked)) return `targets ${names.join(', ')}`
      if (onPress) return `targets ${names.join(', ')}${await pressRest(page, asked)}`
      // Targets with shares: what is left goes to those chosen.
      const rest = page.locator('[data-slot="give-rest"]')
      if ((await rest.count()) > 0 && (await rest.isEnabled())) await rest.click()
      if (await confirm.isEnabled()) break
    }
    await confirm.click()
    return `targets ${names.join(', ')}`
  },

  async YesNo({ player }) {
    if (await answersEach(player.page)) return 'answers for each card'
    // A question only No answers (a payment that cannot be made) disables Yes.
    const yes = prompt(player.page).locator('[data-answer="yes"]')
    if ((await yes.count()) > 0 && (await yes.isEnabled())) {
      await yes.click()
      return 'says yes'
    }
    const back = prompt(player.page).getByRole('button', { name: 'Return to the command zone' })
    if ((await back.count()) > 0) {
      await back.click()
      return 'returns the commander'
    }
    await prompt(player.page).locator('[data-answer="no"]').click()
    return 'says no'
  },

  async ChooseMode({ player }) {
    const { page } = player
    const modes = prompt(page).locator('[data-slot="mode-list"] button')
    const confirm = button(page, 'Confirm modes')
    const asked = await prompt(page).getAttribute('data-decision-id')
    const total = await modes.count()
    // The first modes that can be taken, until Confirm lights up: a single-mode choice answers at once, "choose two"
    // takes two, and a mode with no legal target is passed over.
    for (let index = 0; index < total; index += 1) {
      const mode = modes.nth(index)
      if (!(await mode.isEnabled())) continue
      await mode.click()
      if (await answeredBy(page, asked)) return `takes modes up to ${index + 1}`
      if ((await confirm.count()) > 0 && (await confirm.isEnabled())) {
        await confirm.click()
        return `takes modes up to ${index + 1}`
      }
    }
    await undo(page).click()
    return 'cancels the spell, too few modes can be taken'
  },

  async ChooseOption({ player }) {
    if (await answersEach(player.page)) return 'answers for each card'
    const mana = prompt(player.page).locator('[data-slot="mana-mix"] button')
    if ((await mana.count()) > 0) {
      await mana.first().click()
      return 'takes all of the mana of the first kind'
    }
    await prompt(player.page).locator('[data-slot="option-list"] button').first().click()
    return 'takes the first option'
  },

  async ChooseCards({ player }) {
    // As few cards as the prompt allows: none for a scry or a "may", the minimum for a discard-like choice.
    const confirm = confirmTrays(player.page)
    const asked = await prompt(player.page).getAttribute('data-decision-id')
    // Cards out of a list are pictures; permanents are pressed where they lie.
    const listed = prompt(player.page).locator('button[data-candidate]')
    const picks =
      (await listed.count()) > 0
        ? listed
        : player.page.locator(
            ':is([data-area="opponents"], [data-area="own"], [data-area="hand"]) button[data-object-id]:is([data-highlight="legal"], [data-highlight="selected"])',
          )
    // One permanent, or up to one, answers with its press: "Sacrifice none" stands there or no button at all.
    const none = player.page.locator('[data-slot="no-card"]')
    if ((await none.count()) > 0) {
      await none.click()
      return 'chooses none'
    }
    const total = await picks.count()
    let chosen = 0
    while (chosen < total && !((await confirm.count()) > 0 && (await confirm.isEnabled()))) {
      await pressShown(picks.nth(chosen))
      chosen += 1
      if (await answeredBy(player.page, asked)) return `chooses ${chosen} of ${total} cards`
      // A card that pays and its target are one question: the target is pressed next.
      if ((await confirm.count()) === 0) {
        const rest = await pressRest(player.page, asked)
        if (rest !== '') return `chooses ${chosen} of ${total} cards${rest}`
      }
    }
    await confirm.click()
    return `chooses ${chosen} of ${total} cards`
  },

  async ChooseNumber({ player }) {
    // A few numbers are a button each: the second one, X = 1.
    const few = prompt(player.page).locator('[data-slot="number-buttons"] button')
    if ((await few.count()) > 0) {
      const one = few.nth(Math.min(1, (await few.count()) - 1))
      const value = await one.textContent()
      await one.click()
      return `chooses ${value ?? ''}`
    }
    // One more than the prompt starts on (X = 1 for an X spell), when the prompt allows it.
    const more = prompt(player.page).getByRole('button', { name: 'More', exact: true })
    if ((await more.count()) > 0 && (await more.isEnabled())) await more.click()
    const confirm = prompt(player.page).locator('[data-slot="number-confirm"]')
    if (await confirm.isDisabled()) await prompt(player.page).getByRole('button', { name: 'Less' }).click()
    const value = await prompt(player.page).locator('input').first().inputValue()
    await confirm.click()
    return `chooses ${value}`
  },

  async ChooseCosts({ player }) {
    // The optional costs (kicker, buyback, a gift) are left alone: the button with none taken, or the first line, which is
    // the cast without the only one while that can be chosen.
    const lines = prompt(player.page).locator('[data-slot="cost-list"] button:not([aria-pressed])')
    if ((await lines.count()) > 0) {
      await lines.first().click()
      return 'pays no optional cost'
    }
    await prompt(player.page).locator('[data-slot="costs-confirm"]').click()
    return 'pays no optional cost'
  },

  async DivideAmount({ player }) {
    // The prompt starts from the even split, which is legal.
    await button(player.page, 'Confirm').click()
    return 'confirms the even split'
  },

  async RemoveCounters({ player }) {
    // Nothing is chosen at the start: every row gives all it may until the total is reached.
    const confirm = prompt(player.page).locator('[data-slot="remove-confirm"]')
    const more = prompt(player.page).getByRole('button', { name: /^More for / })
    for (let row = 0; row < (await more.count()); row += 1) {
      while (!(await confirm.isEnabled()) && (await more.nth(row).getAttribute('aria-disabled')) !== 'true') {
        await more.nth(row).click()
      }
    }
    await confirm.click()
    return 'removes the first counters'
  },

  async ChooseReplacement({ player }) {
    await prompt(player.page).locator('[data-slot="replacement-effect"]').first().click()
    return 'takes the first replacement effect'
  },

  async OrderCards({ player }) {
    await confirmTrays(player.page).click()
    return 'keeps the order of the cards'
  },

  async Scry({ player }) {
    await confirmTrays(player.page).click()
    return 'keeps every card of the scry on top'
  },

  async OrderTriggers({ player }) {
    await button(player.page, 'Confirm order').click()
    return 'keeps the order of the triggers'
  },
}

/** Discard and BottomCards: toggle as many offered cards as the prompt counts ("0 of 2 chosen"), then Confirm. */
async function chooseCards({ player, seen }: Turn): Promise<string> {
  const need = Number(/(\d+) of (\d+) chosen/.exec(seen.text)?.[2] ?? 0)
  const chosen = seen.hand.slice(0, need)
  if (chosen.length < need)
    throw new Error(`${seen.kind} wants ${need} cards, the hand offers ${chosen.length}`)
  for (const pick of chosen) await card(player.page, pick.id).click()
  await button(player.page, 'Confirm').click()
  return `${seen.kind === 'Discard' ? 'discards' : 'bottoms'} ${chosen.map(named).join(', ') || 'nothing'}`
}

/** What a spec may do around each decision of a run that does not play to the end. */
export interface Hooks {
  /** Called with the decision a seat is about to answer, before it is; screenshots and the end of the run go here. */
  before?(player: Player, seen: Seen, run: Run): Promise<void>
  /** Answers the decision with the spec's own clicks and says what it did; undefined leaves it to the driver. */
  answer?(player: Player, seen: Seen, run: Run): Promise<string | undefined>
}

/** Answers this seat's decisions until the game-over screen shows or a hook sets `run.done`. */
async function drive(player: Player, style: Style, run: Run, hooks: Hooks): Promise<void> {
  let answered: string | null = null
  for (;;) {
    const seen = await nextDecision(player, answered, run)
    if (seen.over) return
    await hooks.before?.(player, seen, run)
    if (run.done) return
    if (isIdle(seen)) {
      run.idle.set(player.name, (run.idle.get(player.name) ?? 0) + 1)
      run.idleAt.set(player.name, [...(run.idleAt.get(player.name) ?? []), seen.banner])
    }
    const own = await hooks.answer?.(player, seen, run)
    const answer = ANSWERS[seen.kind]
    if (own === undefined && answer === undefined)
      throw new Error(
        `${player.name} faces ${seen.kind} (${seen.text}; buttons: ${seen.buttons.map((b) => b.label).join(' | ')}), which the driver cannot answer`,
      )
    const line = own ?? (await answer?.({ player, style, seen, run })) ?? ''
    const tried = run.lastPlay.get(player.name)
    if (/cancel/.test(line) && tried !== undefined) run.skip.add(tried)
    run.step(player.name, seen.kind, `#${seen.id} ${line}`)
    answered = seen.id
  }
}

/** Plays both seats to the game-over screen at once; rejects with the trail if a seat gets stuck or the budget runs out. */
export async function playToTheEnd(
  seats: readonly { player: Player; style: Style }[],
  run: Run,
  hooks: Hooks = {},
): Promise<void> {
  await Promise.all(
    seats.map(async ({ player, style }) => {
      try {
        await drive(player, style, run, hooks)
      } catch (error) {
        const failure = error instanceof Error ? error : new Error(String(error))
        run.failure ??= failure
        throw failure
      }
    }),
  )
}
