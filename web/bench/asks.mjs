/**
 * What the questions of real cards say on the page (docs/ui-measure.md, What a question says).
 *
 *   cargo run -p mtg-protocol --example question_words asks 2000 asks.jsonl
 *   node web/bench/asks.mjs --asks asks.jsonl --out words.jsonl [--url http://localhost:5173] [--sizes 1400x900,390x844]
 *
 * `--shots <dir>` with `--pick 3,17` takes pictures of those lines instead of reading all of them. The page is `/dev/asks`
 * of a development server: the real table, drawn at the moment the engine asked.
 */
import { appendFileSync, createReadStream, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { parseArgs } from 'node:util'
import { chromium } from '@playwright/test'

const { values: options } = parseArgs({
  options: {
    asks: { type: 'string' },
    out: { type: 'string' },
    url: { type: 'string', default: 'http://localhost:5173' },
    sizes: { type: 'string', default: '1400x900,390x844' },
    shots: { type: 'string' },
    pick: { type: 'string' },
    pages: { type: 'string', default: '3' },
    theme: { type: 'string' },
  },
})
if (options.asks === undefined) throw new Error('usage: node web/bench/asks.mjs --asks <file> --out <file>')

/** What the page says at the question `id`: read in the page, without what only a screen reader hears. */
function read() {
  const seen = (box) => {
    if (box === null) return ''
    const copy = box.cloneNode(true)
    // A symbol is drawn: its printed form stands for it.
    for (const symbol of copy.querySelectorAll('[data-symbol]'))
      symbol.replaceWith(symbol.querySelector('.sr-only')?.textContent ?? '')
    for (const part of copy.querySelectorAll('.sr-only, [aria-hidden="true"], svg, kbd')) {
      const label = part.getAttribute('aria-label')
      if (label) part.replaceWith(label)
      else part.remove()
    }
    for (const symbol of copy.querySelectorAll('[role="img"][aria-label]'))
      symbol.replaceWith(symbol.getAttribute('aria-label'))
    return copy.textContent.replace(/\s+/gu, ' ').trim()
  }
  const line = document.querySelector('[data-slot="decision-line"]')
  const within = (slot) => line?.querySelector(`[data-slot="${slot}"]`) ?? null
  const question = within('prompt-text')
  const quote = document.querySelector('[data-slot="asked-quote"]')
  const cut = (box) =>
    box !== null && (box.scrollHeight > box.clientHeight + 1 || box.scrollWidth > box.clientWidth + 1)
  const quoted = quote?.querySelector('[data-slot="asked-quote-words"]') ?? quote
  const buttons = [...document.querySelectorAll('[data-slot="prompt-actions"] button')]
  const choices = document.querySelector('[data-slot="prompt-choices"], [data-slot="choice-overlay"]')
  return {
    home: line?.dataset.home ?? null,
    chip: seen(within('asker-chip')),
    question: seen(question),
    cut: cut(question),
    quote: seen(quoted),
    quoteCut: cut(quoted),
    buttons: buttons.map((button) => (button.disabled ? '(off) ' : '') + seen(button)),
    choices: [...(choices?.querySelectorAll('button') ?? [])]
      .map((button) => seen(button) || button.getAttribute('aria-label') || '')
      .slice(0, 8),
  }
}

const picked = options.pick === undefined ? null : new Set(options.pick.split(',').map(Number))
const lines = []
let at = 0
for await (const line of createInterface({ input: createReadStream(options.asks) })) {
  at += 1
  if (picked === null || picked.has(at)) lines.push({ at, line })
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM_PATH ?? '/opt/pw-browsers/chromium',
})
if (options.out !== undefined) writeFileSync(options.out, '')
if (options.shots !== undefined) mkdirSync(options.shots, { recursive: true })

for (const size of options.sizes.split(',')) {
  const [width, height] = size.split('x').map(Number)
  const phone = width < 500 || height < 500
  let next = 0
  const work = async () => {
    const context = await browser.newContext({
      viewport: { width, height },
      hasTouch: phone,
      isMobile: phone,
      reducedMotion: 'reduce',
      ...(options.theme === undefined ? {} : { colorScheme: options.theme }),
    })
    // A flow carries out its payments itself: the table makes one that nothing else needs the mana of (docs/ui-design.md).
    await context.addInitScript(() =>
      localStorage.setItem('mtg.autoChoices', JSON.stringify({ pay_settled: false })),
    )
    const page = await context.newPage()
    if (options.theme !== undefined)
      await page.addInitScript((theme) => localStorage.setItem('theme', theme), options.theme)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    const open = async () => {
      await page.goto(`${options.url}/dev/asks`)
      await page.waitForFunction(() => document.documentElement.dataset.asks === 'ready')
    }
    await open()
    while (next < lines.length) {
      const { at: id, line } = lines[next]
      next += 1
      const record = JSON.parse(line)
      let said = null
      try {
        await page.evaluate(
          ([id, record]) => document.dispatchEvent(new CustomEvent('dev-ask', { detail: { id, record } })),
          [id, record],
        )
        await page.waitForFunction(
          (id) => {
            const line = document.querySelector(`[data-slot="decision-line"][data-decision-id="${id}"]`)
            return (line?.querySelector('[data-slot="prompt-text"]')?.textContent ?? '') !== ''
          },
          id,
          { timeout: 5000 },
        )
        await page.waitForTimeout(options.shots === undefined ? 40 : 700)
        said = await page.evaluate(read)
      } catch (error) {
        said = { failed: `${error.message.split('\n')[0]} ${errors.join(' | ')}`.trim() }
        errors.length = 0
        await open()
      }
      if (options.shots !== undefined)
        await page.screenshot({
          path: path.join(options.shots, `${String(id).padStart(5, '0')}-${size}.png`),
        })
      const { rank, card, kind, decision, asking } = record
      if (options.out !== undefined)
        appendFileSync(
          options.out,
          `${JSON.stringify({
            at: id,
            size,
            rank,
            card,
            kind,
            ...said,
            engine: Object.values(decision.kind)[0]?.text ?? Object.values(decision.kind)[0]?.wording,
            words: asking?.question,
            yes: asking?.yes,
            text: asking?.text,
            clause:
              asking?.clause === undefined
                ? undefined
                : asking.text?.slice(asking.clause[0], asking.clause[1]),
            foreign: asking?.foreign,
          })}\n`,
        )
    }
    await context.close()
  }
  await Promise.all(Array.from({ length: Number(options.pages) }, work))
}
await browser.close()
console.log(`${lines.length} questions read`)
