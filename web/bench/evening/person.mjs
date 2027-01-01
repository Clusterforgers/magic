/**
 * A plain player: what they would answer to a question, and the presses that say it on the page. They sit at `table.me`,
 * the first seat where it is left out.
 */
import { exposed } from '../lib/page.mjs'

/** How long a player looks before the first press, in ms, by what is asked: a glance, a choice, a plan. */
const LOOKS = { Priority: 900, PayMana: 900, DeclareAttackers: 2500, DeclareBlockers: 2500, Mulligan: 2500 }
const CHOICE_MS = 1800
/** From one press to the next, in ms. */
const HAND_MS = 450
/** How long the page may take to go on to another question after a press. */
const ANSWERED_MS = 900

const is = (object, type) => object.types?.includes(type) === true
const worth = (object) =>
  (object.power ?? 0) +
  (object.toughness ?? 0) +
  (is(object, 'Planeswalker') ? 6 : 0) +
  (object.mana_cost ? 2 : 0)
const costOf = (object) => JSON.stringify(object.mana_cost ?? '').length
const HARMS =
  /destroy|exile target|damage to|gets? -\d|counter target|sacrifice|return target|tap target|opponent/i

export class Person {
  constructor(page, table, touch) {
    this.page = page
    this.table = table
    this.touch = touch
    this.done = new Map()
    this.presses = []
  }

  objects() {
    return [...this.table.objects.values()]
  }

  object(id) {
    return this.table.objects.get(id) ?? { id, name: `#${id}`, types: [] }
  }

  get me() {
    return this.table.me ?? 0
  }

  hand() {
    return this.objects().filter((one) => one.zone.Hand === this.me)
  }

  creatures(seat) {
    return this.objects().filter(
      (one) => one.zone === 'Battlefield' && one.controller === seat && is(one, 'Creature'),
    )
  }

  /** The step's turn is the player's own, or their team's where it shares one. */
  get own() {
    return (
      this.table.turn.active === this.me ||
      (this.table.shared && !this.table.foes.includes(this.table.turn.active))
    )
  }

  async at(x, y) {
    const { page } = this
    this.presses.push({ t: Date.now(), x, y })
    if (this.touch) await page.touchscreen.tap(x, y)
    else {
      await page.mouse.move(x, y, { steps: 4 })
      await page.mouse.click(x, y)
    }
    await page.waitForTimeout(HAND_MS)
  }

  /** Presses the part of `locator` that lies on top; false where there is none. */
  async press(locator) {
    if ((await locator.count()) === 0) return false
    const spot = () => locator.evaluate(exposed, undefined, { timeout: 2000 }).catch(() => null)
    let at = await spot()
    if (at === null) {
      await locator.scrollIntoViewIfNeeded({ timeout: 1000 }).catch(() => undefined)
      at = await spot()
    }
    if (at === null) return false
    await this.at(at.x, at.y)
    return true
  }

  card(id) {
    return this.page.locator(`button[data-object-id="${id}"]`).first()
  }

  candidate(id) {
    return this.page
      .locator(`button[data-candidate="${id}"], button[data-candidate][data-object-id="${id}"]`)
      .first()
  }

  /** The first of these names among the answers that can be pressed. */
  async button(...names) {
    for (const name of names) {
      const found = this.page
        .locator('[data-decision], [data-region="controls"]')
        .getByRole('button', { name })
        .and(this.page.locator(':not([aria-disabled="true"], [disabled])'))
      if (await this.press(found.first())) return true
    }
    return false
  }

  css(selector) {
    return this.press(this.page.locator(`${selector}:not([aria-disabled="true"], [disabled])`).first())
  }

  current() {
    return this.page.evaluate(
      () => document.querySelector('[data-decision-id]')?.getAttribute('data-decision-id') ?? null,
    )
  }

  async gone(id, ms = ANSWERED_MS) {
    const until = Date.now() + ms
    while (Date.now() < until) {
      if ((await this.current()) !== String(id)) return true
      await this.page.waitForTimeout(50)
    }
    return false
  }

  look(kind) {
    return LOOKS[kind] ?? CHOICE_MS
  }

  /** Answers `question`; a sentence for the record. Throws nothing: a page that gives no way answers "stuck". */
  async answer({ id, kind, options }) {
    await this.page.waitForTimeout(this.look(kind))
    const way = this[kind]
    if (way !== undefined) {
      const said = await way.call(this, options, id)
      if (said !== undefined && (await this.gone(id))) return said
    }
    return this.anyhow(id)
  }

  /** What a player does with a question they do not know: Confirm, else the first choice there is, else No. */
  async anyhow(id) {
    for (let tries = 0; tries < 6; tries += 1) {
      if (await this.gone(id, 200)) return 'answers'
      const pressed =
        // What tells a fallen hero what a Spirit does stands over the table until it is read.
        (await this.button(/^Haunt the fight$/)) ||
        (await this.button(/^Confirm/, /^OK$/, /^Done/, /^(No (target|mode)s?|Find nothing|\w+ none)$/)) ||
        (await this.outcome()) ||
        (await this.css(
          '[data-slot="option-list"] button, [data-slot="mode-list"] button, [data-slot="cost-list"] button',
        )) ||
        (await this.css('[data-decision] button[data-candidate]:not([aria-pressed="true"])')) ||
        (await this.css('button[data-object-id][data-highlight="legal"]')) ||
        (await this.css('[data-answer="yes"], [data-answer="no"]')) ||
        (await this.css('[data-region="controls"] [data-slot="primary-action"]')) ||
        (await this.css('[data-region="controls"] [data-slot="secondary-action"]'))
      if (!pressed) await this.page.waitForTimeout(500)
    }
    return (await this.gone(id, 200)) ? 'answers' : 'stuck'
  }

  /** The first modes in their order, as many as it takes. */
  async ChooseMode(options, id) {
    for (let tries = 0; tries < 6; tries += 1) {
      if (await this.button(/^Confirm/)) return 'modes'
      if (!(await this.css('[data-slot="mode-list"] button:not([aria-pressed="true"])'))) return undefined
      if (await this.gone(id, 300)) return 'modes'
    }
    return undefined
  }

  /** An answer that names its outcome ("Return", "Put into hand"): the filled button of the question's foot. */
  outcome() {
    return this.css('[data-decision] button[data-variant="default"]:not([data-object-id])')
  }

  async Mulligan(options) {
    const lands = this.hand().filter((one) => is(one, 'Land')).length
    const taken = this.table.players?.[this.me]?.mulligans ?? 0
    const back = (lands < 2 || lands > 5) && taken < 1 && options !== null
    await this.button(back ? 'Mulligan' : 'Keep')
    return back ? 'mulligan' : 'keep'
  }

  /** The play a player makes now: a land, then the dearest thing they can pay for that has a use. */
  playOf(options) {
    if (!this.own || !['Main1', 'Main2'].includes(this.table.turn.step) || this.table.stack > 0) return null
    const free = (id) => (this.done.get(`${id}@${this.table.turn.number}`) ?? 0) < 1
    const land = options.playable_lands.find(free)
    if (land !== undefined) return { id: land, play: 'land' }
    const foes = this.table.foes.flatMap((seat) => this.creatures(seat))
    const useful = (object) => {
      if (is(object, 'Instant') || is(object, 'Sorcery'))
        return (
          !/counter target/i.test(object.rules_text ?? '') &&
          (foes.length > 0 || !HARMS.test(object.rules_text ?? ''))
        )
      return true
    }
    const [spell] = options.castable
      .filter((id) => free(id) && useful(this.object(id)))
      .toSorted((a, b) => costOf(this.object(b)) - costOf(this.object(a)))
    if (spell !== undefined) return { id: spell, play: 'cast' }
    const [ability] = (options.abilities ?? []).filter(({ object }) => {
      const one = this.object(object)
      const equip = one.subtypes?.includes('Equipment') && one.attached_to === undefined
      return free(object) && ((equip && this.creatures(this.me).length > 0) || is(one, 'Planeswalker'))
    })
    return ability === undefined ? null : { id: ability.object, play: 'ability' }
  }

  async Priority(options, id) {
    const play = this.playOf(options)
    if (play !== null) {
      const key = `${play.id}@${this.table.turn.number}`
      this.done.set(key, (this.done.get(key) ?? 0) + 1)
      const { name } = this.object(play.id)
      if (await this.press(this.card(play.id))) {
        const chooser = '[data-slot="ability-chooser"]'
        if (
          !(await this.gone(id, 300)) &&
          (await this.page.locator(chooser).count()) > 0 &&
          !(await this.css(`${chooser} [data-play="${play.play}"]`))
        )
          await this.css(`${chooser} button`)
        if (await this.gone(id)) return `${play.play} ${name}`
        await this.page.keyboard.press('Escape')
      }
      return this.Priority(options, id)
    }
    const { step } = this.table.turn
    const attackers = this.creatures(this.me).some(
      (one) => !one.permanent?.tapped && !one.permanent?.summoning_sick,
    )
    const over =
      this.own &&
      this.table.stack === 0 &&
      (step === 'Main2' || step === 'End' || (step === 'Main1' && !attackers))
    const [first, second] = over ? ['secondary', 'primary'] : ['primary', 'secondary']
    const slot = (one) => `[data-region="controls"] [data-slot="${one}-action"]`
    if (!(await this.css(slot(first)))) await this.css(slot(second))
    return over ? 'end turn' : 'pass'
  }

  async PayMana() {
    if (await this.button(/^Confirm payment/, /^Confirm/, /^Cast\b/)) return 'pay'
    await this.button(/^Pay for me/)
    await this.button(/^Confirm/)
    return 'pay'
  }

  async DeclareAttackers(options) {
    const able = options.attackers.map((one) => this.object(one.object))
    const seats = this.table.foes.filter((seat) => this.table.players?.[seat]?.lost === null)
    const wall = (seat) => this.creatures(seat).filter((one) => !one.permanent?.tapped)
    const [weakest] = seats.toSorted((a, b) => wall(a).length - wall(b).length)
    if (weakest === undefined || able.length === 0) {
      await this.button('No attack')
      return 'no attack'
    }
    const biggest = Math.max(0, ...wall(weakest).map((one) => one.power ?? 0))
    const strong = able.filter(
      (one) =>
        (one.power ?? 0) > 0 &&
        (wall(weakest).length === 0 ||
          (one.toughness ?? 0) > biggest ||
          able.length >= wall(weakest).length + 3),
    )
    if (strong.length === 0) {
      await this.button('No attack')
      return 'no attack'
    }
    // The player picks whom to attack first, then the creatures.
    const name = this.table.names[weakest]
    const list = this.page.locator('[data-decision]').getByLabel('Attack at')
    if ((await list.count()) > 0) {
      if ((await list.first().getAttribute('role')) === 'radiogroup')
        await this.press(list.first().getByRole('radio', { name, exact: true }))
      else
        await list
          .first()
          .selectOption({ label: name })
          .catch(() => undefined)
    }
    if (strong.length === able.length) await this.button('Attack with all', 'Choose all attackers')
    else for (const one of strong.slice(0, 6)) await this.press(this.card(one.id))
    if (!(await this.button('Confirm attack', /^Attack/))) await this.button('No attack')
    return `attack ${name} with ${strong.length} of ${able.length}`
  }

  async DeclareBlockers(options) {
    const coming = this.table.combat.attackers.filter(
      (one) => one.target.Player !== undefined && !this.table.foes.includes(one.target.Player),
    )
    const hurt = coming.reduce((sum, one) => sum + (this.object(one.object).power ?? 0), 0)
    const life = this.table.players?.[this.me]?.life ?? 40
    const pairs = []
    const taken = new Set()
    for (const option of options.blockers) {
      const own = this.object(option.object)
      const good = option.can_block.find((id) => {
        const foe = this.object(id)
        const lives = (own.toughness ?? 0) > (foe.power ?? 0)
        const kills = (own.power ?? 0) >= (foe.toughness ?? 0)
        return !taken.has(id) && (lives || (kills && worth(foe) >= worth(own)) || hurt >= life)
      })
      if (good === undefined) continue
      taken.add(good)
      pairs.push([option.object, good])
    }
    if (pairs.length === 0) {
      await this.button('No blocks')
      return 'no blocks'
    }
    for (const [blocker, attacker] of pairs.slice(0, 4)) {
      await this.press(this.card(blocker))
      const asking = this.page.getByRole('combobox', { name: /^Attacker .* blocks$/ })
      const waits = this.page.locator(`button[data-object-id="${attacker}"][data-highlight="legal"]`)
      if ((await asking.count()) > 0 || (await waits.count()) > 0) await this.press(this.card(attacker))
    }
    if (!(await this.button('Confirm blocks', /^Block/))) await this.button('No blocks')
    return `block ${pairs.length}`
  }

  async Discard(options) {
    const cards = options.hand.toSorted((a, b) => costOf(this.object(a)) - costOf(this.object(b)))
    for (const id of cards.slice(0, options.count)) await this.press(this.card(id))
    await this.button(/^Confirm/, /^Discard/)
    return 'discard'
  }

  async BottomCards(options) {
    for (const id of options.hand.slice(0, options.count)) await this.press(this.card(id))
    await this.button(/^Confirm/)
    return 'bottom'
  }

  /** Harm at the best of the others, help for the best of one's own. */
  async ChooseTargets(options, id) {
    const text = this.object(options.source).rules_text ?? ''
    const rank = (target) => {
      if (target.Player !== undefined) return target.Player === this.me ? (HARMS.test(text) ? -50 : 1) : 0
      const object = this.object(target.Object.id)
      const theirs = object.controller !== this.me
      return (theirs === HARMS.test(text) ? 100 : -100) + worth(object)
    }
    const ranked = options.legal.toSorted((a, b) => rank(b) - rank(a))
    const wanted = Math.max(options.min, options.max > 0 && options.min === 0 ? 1 : 0)
    for (const target of ranked.slice(0, wanted)) {
      if (target.Player !== undefined) {
        const seat = target.Player
        const chip = `[data-decision] [aria-label="Legal targets"] button:has-text("${this.table.names[seat]}")`
        if (!(await this.css(chip)))
          await this.press(
            this.page.locator(`section[data-seat="${seat}"], button[data-tile-seat="${seat}"]`).first(),
          )
      } else if (!(await this.press(this.card(target.Object.id))))
        await this.press(this.candidate(target.Object.id))
      if (await this.gone(id, 300)) return 'target'
    }
    await this.button(/^Confirm/, /^None/, /^(No target|Choose none)/)
    return 'target'
  }

  async YesNo(options) {
    if (options.only_no === true) {
      await this.css('[data-answer="no"]')
      return 'no'
    }
    if (!(await this.css('[data-answer="yes"]')) && !(await this.outcome()))
      await this.css('[data-answer="no"]')
    return 'yes'
  }

  /** The fewest cards allowed, or one where a card may be had: the dearest. */
  async ChooseCards(options, id) {
    const wanted = Math.max(options.min, options.max > 0 ? 1 : 0)
    const best = options.from.toSorted((a, b) => worth(this.object(b)) - worth(this.object(a)))
    for (const card of best.slice(0, wanted)) {
      if (!(await this.press(this.candidate(card)))) await this.press(this.card(card))
      if (await this.gone(id, 300)) return 'cards'
    }
    await this.button(/^Confirm/, /^Put/, /^Take/, /^None/)
    return `cards ${wanted} of ${options.from.length}`
  }
}
