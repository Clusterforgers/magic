/** The measures of docs/ui-measure.md and what counts as a change. Frozen with the baseline. */

const sum = (steps, key) => steps.reduce((total, step) => total + (step[key] ?? 0), 0)

/** The presses of a step: a pointer that only rests or scrolls presses nothing. */
const pressesOf = (step) => step.keys ?? (['rest', 'wheel', 'swipe'].includes(step.how) ? 0 : 1)

/**
 * `of` reads a play (`lib/play.mjs`); `flow` is the change that matters in one flow, `all` the one that matters in the
 * weighted mean of all flows; `main` measures decide whether a version is better, every one of them can make it worse.
 */
export const MEASURES = [
  {
    id: 'clicks',
    name: 'Clicks',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.1,
    main: true,
    of: (play) => play.steps.reduce((total, step) => total + pressesOf(step), 0),
  },
  {
    id: 'questions',
    name: 'Questions one after another',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.1,
    main: true,
    of: (play) => play.questions,
  },
  {
    id: 'windows',
    name: 'Windows opened',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.1,
    main: true,
    of: (play) => sum(play.steps, 'opened'),
  },
  {
    id: 'expert',
    name: 'Expert time',
    unit: 'ms',
    better: 'less',
    flow: 200,
    all: 100,
    main: true,
    of: (play) => play.time,
  },
  {
    id: 'words',
    name: 'New words to read',
    unit: '',
    better: 'less',
    flow: 5,
    all: 2,
    main: false,
    of: (play) => sum(play.steps, 'words'),
  },
  {
    id: 'moved',
    name: 'Boxes that moved',
    unit: '',
    better: 'less',
    flow: 3,
    all: 1,
    main: false,
    of: (play) => sum(play.steps, 'moved'),
  },
  {
    id: 'restless',
    name: 'Boxes moving by themselves',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.1,
    main: false,
    of: (play) => play.moving,
  },
  {
    id: 'shift',
    name: 'Layout shift',
    unit: '',
    better: 'less',
    flow: 0.05,
    all: 0.02,
    main: false,
    of: (play) => sum(play.steps, 'shift'),
  },
  {
    id: 'slow',
    name: 'Frames over 50 ms',
    unit: '',
    better: 'less',
    flow: 3,
    all: 1,
    noisy: true,
    main: false,
    of: (play) => sum(play.steps, 'slow'),
  },
  {
    id: 'response',
    name: 'Click to first change',
    unit: 'ms',
    better: 'less',
    flow: 50,
    all: 20,
    noisy: true,
    main: false,
    of: (play) => median(play.steps.map((step) => step.first).filter((ms) => ms !== null)),
  },
  {
    id: 'access',
    name: 'Accessibility faults (axe)',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.2,
    main: false,
    of: (play) => play.audit?.reduce((total, one) => total + one.count, 0),
  },
  {
    id: 'contrast',
    name: 'Contrast faults (axe)',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.2,
    main: false,
    of: (play) =>
      play.audit?.filter((one) => one.id === 'color-contrast').reduce((total, one) => total + one.count, 0),
  },
  {
    id: 'target',
    name: 'Smallest side pressed',
    unit: 'px',
    better: 'more',
    flow: 4,
    all: 2,
    main: false,
    // A key has no side.
    of: (play) => {
      const sides = play.steps.map((step) => step.size).filter((side) => side !== undefined)
      return sides.length === 0 ? undefined : Math.min(...sides)
    },
  },
  {
    id: 'small',
    name: 'Controls under 44 px (touch)',
    unit: '',
    better: 'less',
    flow: 1,
    all: 0.5,
    touch: true,
    main: false,
    of: (play) => play.small.length,
  },
]

function median(values) {
  if (values.length === 0) return undefined
  const sorted = [...values].sort((a, b) => a - b)
  const half = sorted.length >> 1
  return sorted.length % 2 === 1 ? sorted[half] : (sorted[half - 1] + sorted[half]) / 2
}

/** What the readers' answers are held to (`readers.mjs`): shares of 0 to 1. */
export const READERS = [
  { id: 'click', name: 'First click right', better: 'more', flow: 0.25, all: 0.05, main: true },
  { id: 'asks', name: 'Question understood', better: 'more', flow: 0.25, all: 0.05, main: true },
]

/** The measures of one play by id; one the size does not have is left out. */
export function measure(play, size) {
  const found = MEASURES.filter((one) => one.touch !== true || size.touch)
  return Object.fromEntries(
    found.map((one) => [one.id, one.of(play)]).filter(([, value]) => value !== undefined),
  )
}
