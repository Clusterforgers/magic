// The paint audit: whether a mark of the table can really be seen. It takes the picture of a page with a mark and
// without it and judges the pixels that changed, so a ring another shadow replaces, a badge another card covers and a
// tint too weak for the eye all fail, whatever the class names and computed styles say. `paint-marks.spec.ts` holds the
// marks of the table to it. It imports types only, so Node can load this file as it stands.
import type { Page } from '@playwright/test'

/** How a mark is drawn, which decides what it has to pass. */
export type MarkForm =
  /** A line around its element: every side of it is painted. */
  | 'ring'
  /** A box with an icon or words: all of it is in view and its content reads. */
  | 'badge'
  /** A change of the whole element (dimmed, faded, tinted): enough of it changes. */
  | 'look'

/** A mark of the table, how to find it and how to take it away. */
export interface Mark {
  name: string
  form: MarkForm
  /** The elements that wear a ring or a look, or the badges themselves. */
  on: string
  /** The style rules that take the mark away and nothing else; a badge is hidden when left out. */
  off?: string
  /** The sides a ring may leave open, because the box ends there by design. */
  open?: readonly Side[]
  /** It may touch a line of another mark that says something else (a tile that has the turn and is on show). */
  meets?: boolean
  /** A dashed line paints a part of each side only: `DASHED_SIDE` is enough. */
  dashed?: boolean
  /** The least share of a look's area that must change by `LOOK_STEP`; `LOOK_SHARE` when left out. */
  share?: number
}

/** A side of a box. */
export type Side = 'top' | 'right' | 'bottom' | 'left'

/** What the pixels of one mark on one element say. */
export interface Paint {
  /** What was judged, for the message: the words or the id of the element. */
  what: string
  /** The share of each side of a ring that is painted at 3:1 or more against what stands there without it. */
  sides: Record<Side, number>
  /** The share of the ring that also stands out by 3:1 from what it touches on one side at least and is no thicker edge of it. */
  apart: number
  /** The share of a badge's box, across and down, that its pixels reach. */
  reach: number
  /** The strongest contrast inside a badge: its sign or words against its ground. */
  ink: number
  /** The strongest contrast of the mark against what stands there without it. */
  contrast: number
  /** The share of the element that changes by `LOOK_STEP` or more. */
  changed: number
  /** How far from the element's edge the mark is strong, in px outward from -6 to 11: the share of the outline at each. */
  profile: number[]
}

/** The least contrast of a mark against what stands around it (WCAG 1.4.11). */
export const MIN_CONTRAST = 3
/**
 * The least contrast of a sign or word on its ground as it is painted: thin strokes blend into the ground, so a pair of
 * colours that `tokens.test.ts` holds to 4.5 is painted at a little less.
 */
export const MIN_INK = 3.5
/** The least share of each side of a ring that is painted: an arrow may cross it, another card may not cover it. */
export const MIN_SIDE = 0.65
/** The least share of each side of a dashed ring that is painted. */
export const DASHED_SIDE = 0.4
/** The least share of a ring that stands apart from the edge it touches; a gap of one px blurs on a half px. */
export const MIN_APART = 0.3
/** The least share of a badge that is in view, each way. */
export const MIN_REACH = 0.75
/** The least share of an element a look changes. */
export const LOOK_SHARE = 0.4
/** The least change of brightness or colour that counts for a look, in steps of 255. */
export const LOOK_STEP = 18
/** The first distance of `Paint.profile`. */
export const PROFILE_FROM = -6

/**
 * Stops every animation, transition and caret, so two pictures of one state are equal, and takes the arrows away: they
 * cross what lies between their ends by design.
 */
export const STILL = `[data-slot="combat-overlay"] { visibility: hidden !important } *, *::before, *::after { animation: none !important; transition: none !important; caret-color: transparent !important }`

interface Found {
  what: string
  /** A card another one lies on, as in a pile of lands: its lower side is not to be seen by design. */
  under: boolean
  x: number
  y: number
  width: number
  height: number
}

/** The layers that lie over the table while they are open. */
const SHEET =
  '[data-slot="choice-host"], [data-slot="choice-overlay"], [role="dialog"], [data-slot="card-preview"]'

/** The boxes of the elements a mark is on that are in the window, at most `most`. */
async function boxesOf(page: Page, selector: string, most: number): Promise<Found[]> {
  return page.evaluate(
    ([on, limit, sheet]) =>
      [...document.querySelectorAll<HTMLElement>(on)]
        .filter((element) => {
          const box = element.getBoundingClientRect()
          if (box.width < 2 || box.height < 2) return false
          if (getComputedStyle(element).visibility === 'hidden') return false
          // A card outside a choice on the board is quiet on purpose, and a card tucked behind its host shows its name.
          const card = element.closest<HTMLElement>('button[data-object-id][data-size]')
          const inside = card !== null && card !== element
          if (inside && card.closest('[data-board-choice]') !== null && card.dataset.highlight === undefined)
            return false
          if (inside && card.closest('[data-board-choice]') !== null && card.dataset.highlight === 'dimmed')
            return false
          // A card that leans in the hand's arc has no straight sides to read.
          if (Math.abs(box.width - element.offsetWidth) > 0.6 && element.matches('button[data-object-id]'))
            return false
          // A covered card says it again on the line that is in view (`HeadMarks`).
          if (inside && element.closest('[data-covered], [data-tucked]') !== null) return false
          // Out of the window or scrolled out of its own box is another matter (`reachAudit.ts`).
          const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 }
          if (middle.x < 0 || middle.y < 0 || middle.x > innerWidth || middle.y > innerHeight) return false
          // A question that a small window opens over the table covers it on purpose.
          const over = document.elementFromPoint(middle.x, middle.y)?.closest(sheet)
          if (over != null && !over.contains(element)) return false
          // A seat tile shows the whole lines of figures that it has room for; the seat's board has them all.
          const figures = element.closest('[data-slot="tile-figures"]')?.getBoundingClientRect()
          if (figures !== undefined && box.top >= figures.bottom - 1) return false
          for (let at = element.parentElement; at !== null; at = at.parentElement) {
            const style = getComputedStyle(at)
            if (!/auto|scroll/.test(style.overflowX + style.overflowY)) continue
            const clip = at.getBoundingClientRect()
            // A row that scrolls sideways fades out over its last 8 px.
            const fade = /auto|scroll/.test(style.overflowX) && style.maskImage !== 'none' ? 8 : -1
            // A badge that its lane's edge cuts while its card is whole is a fault, not a scrolled card.
            const own = inside && at.contains(card) ? card.getBoundingClientRect() : box
            if (own.right > clip.right - fade || own.left < clip.left - 1) return false
            if (own.bottom > clip.bottom + 1 || own.top < clip.top - 1) return false
          }
          return true
        })
        .slice(0, limit)
        .map((element) => {
          const whole = element.getBoundingClientRect()
          const box = { x: whole.x, y: whole.y, width: whole.width, height: whole.height }
          // In a column of overlapping cards only the head of a card under another is in view.
          let under = false
          if (element.matches('button[data-object-id][data-size]'))
            for (const other of element.closest('ul')?.querySelectorAll('li > button[data-object-id]') ??
              []) {
              const top = other.getBoundingClientRect()
              if (Math.abs(top.x - box.x) > 2 || top.y <= box.y + 1 || top.y >= box.y + box.height - 1)
                continue
              box.height = top.y - box.y
              under = true
            }
          const card = element.closest<HTMLElement>('[data-object-id]')
          const name = card?.getAttribute('aria-label')?.split(',')[0] ?? ''
          const words = (element.getAttribute('aria-label') ?? element.textContent ?? '').trim()
          return {
            what: [name, card === element ? '' : words]
              .filter((part) => part !== '')
              .join(': ')
              .slice(0, 60),
            under,
            ...box,
          }
        }),
    [selector, most, SHEET] as const,
  )
}

/** The rules that take a mark away. */
export const offRules = (mark: Mark): string => mark.off ?? `${mark.on} { visibility: hidden !important }`

/** The rules that paint a badge as one flat block, to see how much of its box is in view. */
const flatRules = (mark: Mark): string =>
  `${mark.on} { background: #f0f !important; color: transparent !important; opacity: 1 !important; border-color: #f0f !important }` +
  ` ${mark.on} * { visibility: hidden !important }`

/** Adds rules to the page and answers with how to take them out again. */
async function withRules(page: Page, rules: string): Promise<() => Promise<void>> {
  const style = await page.addStyleTag({ content: rules })
  return async () => {
    await style.evaluate((element) => (element as Element).remove())
  }
}

/** Compares two pictures of a page (PNG, base64) at the boxes of a mark; runs in a page, which can decode them. */
async function compare([on, off, boxes, step, probe]: readonly [
  string,
  string,
  readonly Found[],
  number,
  string,
]) {
  const read = async (data: string) => {
    const blob = await (await fetch(`data:image/png;base64,${data}`)).blob()
    const picture = await createImageBitmap(blob)
    const canvas = new OffscreenCanvas(picture.width, picture.height)
    const context = canvas.getContext('2d', { willReadFrequently: true })
    if (context === null) throw new Error('no canvas')
    context.drawImage(picture, 0, 0)
    return context.getImageData(0, 0, picture.width, picture.height)
  }
  const [a, b, full] = await Promise.all([read(on), read(off), read(probe)])
  const linear = Array.from({ length: 256 }, (_, value) => {
    const part = value / 255
    return part <= 0.04045 ? part / 12.92 : ((part + 0.055) / 1.055) ** 2.4
  })
  const light = (image: ImageData, x: number, y: number): number => {
    const at = (y * image.width + x) * 4
    const part = (index: number) => linear[image.data[at + index] ?? 0] ?? 0
    return 0.2126 * part(0) + 0.7152 * part(1) + 0.0722 * part(2)
  }
  const ratio = (one: number, two: number) => (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05)
  const within = (x: number, y: number) => x >= 0 && y >= 0 && x < a.width && y < a.height
  /** Whether a badge painted in one flat colour shows here: nothing lies over it and no edge cuts it. */
  const bare = (x: number, y: number): boolean => {
    const at = (y * full.width + x) * 4
    return (
      Math.abs((full.data[at] ?? 0) - (b.data[at] ?? 0)) +
        Math.abs((full.data[at + 1] ?? 0) - (b.data[at + 1] ?? 0)) +
        Math.abs((full.data[at + 2] ?? 0) - (b.data[at + 2] ?? 0)) >
      60
    )
  }
  const moved = (x: number, y: number): number => {
    if (!within(x, y)) return 0
    const at = (y * a.width + x) * 4
    let most = 0
    for (let index = 0; index < 3; index += 1)
      most = Math.max(most, Math.abs((a.data[at + index] ?? 0) - (b.data[at + index] ?? 0)))
    return most
  }
  const contrastAt = (x: number, y: number) => (within(x, y) ? ratio(light(a, x, y), light(b, x, y)) : 1)
  const FROM = -6
  const TO = 11

  return boxes.map((box) => {
    const left = Math.round(box.x)
    const top = Math.round(box.y)
    const right = Math.round(box.x + box.width)
    const bottom = Math.round(box.y + box.height)
    // A point `away` px outside the middle of a side, `along` px down that side.
    const at = {
      top: (along: number, away: number) => [left + along, top - 1 - away] as const,
      bottom: (along: number, away: number) => [left + along, bottom + away] as const,
      left: (along: number, away: number) => [left - 1 - away, top + along] as const,
      right: (along: number, away: number) => [right + away, top + along] as const,
    }
    const length = { top: right - left, bottom: right - left, left: bottom - top, right: bottom - top }
    const profile = Array.from({ length: TO - FROM + 1 }, () => 0)
    const sides = { top: 0, right: 0, bottom: 0, left: 0 }
    let around = 0
    let edged = 0
    let painted = 0
    for (const side of ['top', 'right', 'bottom', 'left'] as const) {
      // The corners are round, so the sides are read between them.
      const corner = Math.min(12, Math.floor(length[side] / 5))
      let read = 0
      for (let along = corner; along < length[side] - corner; along += 1) {
        read += 1
        around += 1
        let first: number | null = null
        let last: number | null = null
        for (let away = FROM; away <= TO; away += 1) {
          const [x, y] = at[side](along, away)
          if (contrastAt(x, y) < 3) continue
          profile[away - FROM] = (profile[away - FROM] ?? 0) + 1
          first ??= away
          last = away
        }
        if (first === null || last === null) continue
        sides[side] += 1
        painted += 1
        // What the line touches, up to 2 px off it on either side: it stands apart when both differ from it.
        const [mx, my] = at[side](along, Math.round((first + last) / 2))
        const line = light(a, mx, my)
        const beside = [
          [at[side](along, first - 1), at[side](along, first - 2)],
          [at[side](along, last + 1), at[side](along, last + 2)],
        ].map((near) => Math.max(...near.map(([x, y]) => (within(x, y) ? ratio(line, light(a, x, y)) : 21))))
        if (beside.every((one) => one >= 1.8) && beside.some((one) => one >= 3)) edged += 1
      }
      sides[side] = read === 0 || (side === 'bottom' && box.under) ? 1 : sides[side] / read
    }
    let contrast = 1
    let changed = 0
    let minX = Infinity
    let maxX = -Infinity
    let minY = Infinity
    let maxY = -Infinity
    const lights: number[] = []
    for (let y = top; y < bottom; y += 1)
      for (let x = left; x < right; x += 1) {
        if (!within(x, y)) continue
        if (bare(x, y)) {
          minX = Math.min(minX, x)
          maxX = Math.max(maxX, x)
          minY = Math.min(minY, y)
          maxY = Math.max(maxY, y)
        }
        const step255 = moved(x, y)
        if (step255 >= step) changed += 1
        if (step255 < 10) continue
        contrast = Math.max(contrast, contrastAt(x, y))
        lights.push(light(a, x, y))
      }
    lights.sort((one, two) => one - two)
    const share = (part: number) => lights[Math.min(lights.length - 1, Math.floor(lights.length * part))] ?? 0
    const width = right - left
    const height = bottom - top
    return {
      what: box.what,
      sides,
      apart: painted === 0 ? 0 : edged / painted,
      reach: maxX < minX ? 0 : Math.min((maxX - minX + 1) / width, (maxY - minY + 1) / height),
      ink: lights.length === 0 ? 1 : ratio(share(0.03), share(0.97)),
      contrast,
      changed: changed / Math.max(1, width * height),
      profile: profile.map((count) => (around === 0 ? 0 : count / around)),
    }
  })
}

/** Waits until no card or seat of the page has moved for a quarter of a second (pictures and sizes arrive late). */
async function settled(page: Page): Promise<void> {
  const places = () =>
    page.evaluate(() =>
      [...document.querySelectorAll('[data-object-id], [data-seat], [data-seat-tile]')]
        .map((element) => element.getBoundingClientRect())
        .map(({ x, y, width, height }) => [x, y, width, height].map(Math.round).join())
        .join(' '),
    )
  await page
    .waitForFunction(() => [...document.images].every((image) => image.complete), undefined, {
      timeout: 5000,
    })
    .catch(() => undefined)
  let before = await places()
  let still = 0
  for (let tries = 0; tries < 60 && still < 2; tries += 1) {
    await page.waitForTimeout(125)
    const now = await places()
    still = now === before ? still + 1 : 0
    before = now
  }
}

/** Holds every animation at one moment of it, `ms` after its start, so a mark that moves is judged where it is then. */
export const heldAt = (ms: number): string =>
  `[data-slot="combat-overlay"] { visibility: hidden !important } *, *::before, *::after { animation-play-state: paused !important; animation-delay: -${ms}ms !important; transition: none !important; caret-color: transparent !important }`

/** A picture of the page as it stands, its motion stopped by `STILL` or `heldAt`. */
export async function picture(page: Page): Promise<string> {
  // `disabled` would put an endless animation back to its start.
  return (await page.screenshot({ animations: 'allow', caret: 'hide', scale: 'css' })).toString('base64')
}

/** How far from its box a mark may paint, in px. */
const AROUND = 14

/** The marks in groups that touch nowhere, so one picture without a whole group judges each of them. */
function apart(worn: readonly [Mark, Found[]][]): [Mark, Found[]][][] {
  const near = (one: Found, two: Found) =>
    one.x - AROUND < two.x + two.width &&
    two.x - AROUND < one.x + one.width &&
    one.y - AROUND < two.y + two.height &&
    two.y - AROUND < one.y + one.height
  const groups: [Mark, Found[]][][] = []
  for (const mark of worn) {
    const alone = mark[0].form === 'look'
    const group = alone
      ? undefined
      : groups.find((others) =>
          others.every(
            ([other, boxes]) =>
              other.form !== 'look' && !boxes.some((box) => mark[1].some((own) => near(box, own))),
          ),
        )
    if (group === undefined) groups.push([mark])
    else group.push(mark)
  }
  return groups
}

/**
 * What the pixels say about each element that wears one of `marks` (at most `most` of each), by the place of the mark in
 * the list; a mark nothing wears is left out. `under` keeps other rules in force in every picture; `still` stops the
 * motion (`STILL`, or `heldAt` for one moment of it).
 */
export async function paintsOf(
  page: Page,
  marks: readonly Mark[],
  most = 12,
  under = '',
  still = STILL,
): Promise<Map<Mark, Paint[]>> {
  const found = new Map<Mark, Paint[]>()
  const clean = await withRules(page, still + under)
  const measure = async (): Promise<[Mark, Found[]][]> => {
    const all: [Mark, Found[]][] = []
    for (const mark of marks) {
      const boxes = await boxesOf(page, mark.on, most)
      if (boxes.length > 0) all.push([mark, boxes])
    }
    return all
  }
  let worn: [Mark, Found[]][] = []
  let on = ''
  // A picture that arrived between the measure and the shot moved the cards: both are taken again.
  for (let tries = 0; tries < 6; tries += 1) {
    await settled(page)
    worn = await measure()
    on = await picture(page)
    if (JSON.stringify((await measure()).map((one) => one[1])) === JSON.stringify(worn.map((one) => one[1])))
      break
  }
  if (worn.length === 0) {
    await clean()
    return found
  }
  for (const group of apart(worn)) {
    const back = await withRules(page, group.map(([mark]) => offRules(mark)).join('\n'))
    const off = await picture(page)
    await back()
    let probe = off
    const badges = group.filter(([mark]) => mark.form === 'badge')
    if (badges.length > 0) {
      const flat = await withRules(page, badges.map(([mark]) => flatRules(mark)).join('\n'))
      probe = await picture(page)
      await flat()
    }
    const boxes = group.flatMap((one) => one[1])
    const paints = await page.evaluate(compare, [on, off, boxes, LOOK_STEP, probe] as const)
    for (const [mark, own] of group) found.set(mark, paints.splice(0, own.length))
  }
  await clean()
  return found
}

/** What the pixels say about one arrow. */
export interface ArrowPaint {
  /** The arrow's name on the overlay, such as `attack:71`. */
  what: string
  /** An attack between two other seats: drawn faint on purpose, so `FAINT` is enough. */
  faint: boolean
  /** The share of its line that stands out from the table under it, its edge or its colour. */
  drawn: number
  /** Whether its head stands out so too. */
  head: boolean
}

/** The contrast of an arrow that is no business of the viewer's: to be found by who looks for it. */
export const FAINT = 1.35
/** The least share of an arrow that is to be seen: it crosses cards, and none may swallow it. */
export const MIN_ARROW = 0.8

/** The arrows of the table as they are painted, each read along its line and at its head. */
export async function arrowsOf(page: Page, most = 12): Promise<ArrowPaint[]> {
  const motion = '*, *::before, *::after { animation: none !important; transition: none !important }'
  const clean = await withRules(page, motion)
  await settled(page)
  const lines = await page.evaluate((limit) => {
    // A line runs under the strip between the boards and shows there as a faint copy.
    const strips = [...document.querySelectorAll('[data-slot="shared-sheet"]')].map((strip) =>
      strip.getBoundingClientRect(),
    )
    const seen = (point: DOMPoint) =>
      !strips.some(
        (box) =>
          point.x > box.left - 4 &&
          point.x < box.right + 4 &&
          point.y > box.top - 4 &&
          point.y < box.bottom + 4,
      ) &&
      point.x >= 0 &&
      point.y >= 0 &&
      point.x < innerWidth &&
      point.y < innerHeight
    return [...document.querySelectorAll<SVGGElement>('[data-slot="combat-overlay"] .combat-group')]
      .slice(0, limit)
      .map((group) => {
        const read = (selector: string, count: number) => {
          const path = group.querySelector<SVGPathElement>(selector)
          const matrix = path?.getScreenCTM()
          if (path === null || matrix == null) return []
          const length = path.getTotalLength()
          return Array.from({ length: count }, (_, at) =>
            path.getPointAtLength((length * (at + 0.5)) / count).matrixTransform(matrix),
          )
            .filter(seen)
            .map(({ x, y }) => [x, y] as const)
        }
        return {
          what: group.dataset['line'] ?? '',
          faint: Number(getComputedStyle(group).opacity) < 0.6,
          line: read('.combat-line', 60),
          head: read('.combat-head', 12),
        }
      })
  }, most)
  const on = await picture(page)
  const back = await withRules(page, '[data-slot="combat-overlay"] { visibility: hidden !important }')
  const off = await picture(page)
  await back()
  await clean()
  return page.evaluate(
    async ([with_, without, all, low, full]) => {
      const read = async (data: string) => {
        const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob())
        const context = new OffscreenCanvas(image.width, image.height).getContext('2d')
        if (context === null) throw new Error('no canvas')
        context.drawImage(image, 0, 0)
        return context.getImageData(0, 0, image.width, image.height)
      }
      const [a, b] = await Promise.all([read(with_), read(without)])
      const light = (image: ImageData, x: number, y: number): number => {
        const at = (Math.min(y, image.height - 1) * image.width + Math.min(x, image.width - 1)) * 4
        const part = (index: number, weight: number) => {
          const value = (image.data[at + index] ?? 0) / 255
          return weight * (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4)
        }
        return part(0, 0.2126) + part(1, 0.7152) + part(2, 0.0722)
      }
      const ratio = (one: number, two: number) => (Math.max(one, two) + 0.05) / (Math.min(one, two) + 0.05)
      /** Whether the line or the dark edge beside it stands out near a point of it. */
      const shows = ([x, y]: readonly [number, number], least: number): boolean => {
        for (let dy = -3; dy <= 3; dy += 1)
          for (let dx = -3; dx <= 3; dx += 1) {
            const [px, py] = [Math.max(0, Math.round(x + dx)), Math.max(0, Math.round(y + dy))]
            if (ratio(light(a, px, py), light(b, px, py)) >= least) return true
          }
        return false
      }
      return all.map(({ what, faint, line, head }) => {
        const least = faint ? low : full
        return {
          what,
          faint,
          drawn: line.length === 0 ? 1 : line.filter((point) => shows(point, least)).length / line.length,
          head: head.length === 0 || head.some((point) => shows(point, least)),
        }
      })
    },
    [on, off, lines, FAINT, MIN_CONTRAST] as const,
  )
}

/** Why an arrow cannot be followed, in words; empty when it can. */
export const arrowFaults = ({ what, drawn, head }: ArrowPaint): string[] => [
  ...(drawn < MIN_ARROW ? [`the arrow ${what}: ${percent(drawn)} of its line is to be seen`] : []),
  ...(head ? [] : [`the arrow ${what}: its head is not to be seen`]),
]

const percent = (value: number) => `${Math.round(value * 100)} %`

/** Why a mark cannot be seen as it is painted, in words; empty when it can. */
export function faultsOf(mark: Mark, paint: Paint): string[] {
  const at = `${mark.name} on ${paint.what || 'the page'}`
  const out: string[] = []
  if (mark.form === 'ring') {
    const open = new Set(mark.open ?? [])
    const least = mark.dashed === true ? DASHED_SIDE : MIN_SIDE
    for (const [side, share] of Object.entries(paint.sides) as [Side, number][])
      if (!open.has(side) && share < least)
        out.push(
          `${at}: its ${side} side is painted over ${percent(share)} of its length at ${MIN_CONTRAST}:1`,
        )
    if (out.length === 0 && mark.meets !== true && paint.apart < MIN_APART)
      out.push(`${at}: it melts into the edge beside it (${percent(paint.apart)} stands apart)`)
  } else if (mark.form === 'badge') {
    if (paint.reach < MIN_REACH) out.push(`${at}: only ${percent(paint.reach)} of it is in view`)
    else if (paint.ink < MIN_INK) out.push(`${at}: its sign stands out by ${paint.ink.toFixed(1)}:1`)
    else if (paint.contrast < MIN_CONTRAST)
      out.push(`${at}: it stands out from the card by ${paint.contrast.toFixed(1)}:1`)
  } else if (paint.changed < (mark.share ?? LOOK_SHARE))
    out.push(`${at}: it changes ${percent(paint.changed)} of the element`)
  return out
}

/** How alike two rings are drawn, 0 to 1: the bands they paint around the element, whatever their colour. */
export function alike(one: Paint, two: Paint): number {
  let both = 0
  let either = 0
  for (const [index, share] of one.profile.entries()) {
    // A pixel nearer or farther is the same line to the eye.
    const near = Math.max(...[index - 1, index, index + 1].map((at) => two.profile[at] ?? 0))
    const back = Math.max(...[index - 1, index, index + 1].map((at) => one.profile[at] ?? 0))
    both += Math.min(share, near) + Math.min(two.profile[index] ?? 0, back)
    either += share + (two.profile[index] ?? 0)
  }
  return either === 0 ? 1 : both / either
}

/** Marks the cards that `AskMarks` lights by their id, so that a selector finds them. */
export async function tagAsked(page: Page): Promise<void> {
  await settled(page)
  await page.evaluate(() => {
    const rules = document.querySelector('style[data-slot="ask-marks"]')?.textContent ?? ''
    for (const [, id] of rules.matchAll(/data-object-id='(\d+)'/g))
      for (const card of document.querySelectorAll(
        `[data-slot='table-grid'] button[data-object-id='${id}'][data-size]`,
      ))
        card.setAttribute('data-asked-about', '')
  })
}
