/** Turns the plays of a run into tables: one per flow, a verdict over all, and the flows that got worse. */
import { MEASURES, READERS, measure } from './measures.mjs'
import { interval, mean, verdict } from './stats.mjs'

const round = (value) =>
  value === undefined || Number.isNaN(value) ? '–' : String(Math.round(value * 100) / 100)
const signed = (value) => `${value > 0 ? '+' : ''}${round(value)}`
const span = ({ mean: middle, low, high }) => `${signed(middle)} (${signed(low)} to ${signed(high)})`

/** The plays of one flow on one version at one size, as the mean of each measure. */
function numbers(plays, size) {
  const each = plays.filter((play) => play.ok).map((play) => measure(play, size))
  if (each.length === 0) return {}
  const ids = MEASURES.map((one) => one.id).filter((id) => each.some((one) => one[id] !== undefined))
  return Object.fromEntries(
    ids.map((id) => [id, mean(each.map((one) => one[id]).filter((value) => value !== undefined))]),
  )
}

/** B minus A of every pair of plays of a flow, by measure and size. */
function pairs(flow, sizes) {
  const found = {}
  for (const size of sizes) {
    const { a, b } = flow.plays[size.name]
    for (let index = 0; index < Math.min(a.length, b.length); index += 1) {
      if (!a[index].ok || !b[index].ok) continue
      const [first, second] = [measure(a[index], size), measure(b[index], size)]
      for (const { id } of MEASURES)
        if (first[id] !== undefined && second[id] !== undefined)
          ((found[id] ??= {})[size.name] ??= []).push(second[id] - first[id])
    }
  }
  return found
}

/** What changed in one flow: a verdict per measure, and whether it got worse and by which measures. */
export function judgeFlow(flow, sizes) {
  const found = pairs(flow, sizes)
  const measures = {}
  const worse = []
  for (const one of MEASURES) {
    const bySize = found[one.id]
    if (bySize === undefined) continue
    const all = Object.values(bySize).flat()
    const over = interval(all)
    const word = verdict(over, { better: one.better, matters: one.flow })
    measures[one.id] = { ...over, verdict: word }
    const sign = one.better === 'less' ? 1 : -1
    const at = one.main ? Object.entries(bySize).filter(([, each]) => sign * mean(each) >= one.flow) : []
    // A noisy measure needs many flows to say anything, so it names no flow.
    if ((word === 'worse' && one.noisy !== true) || at.length > 0)
      worse.push({
        id: one.id,
        name: one.name,
        main: one.main,
        sizes: at.map(([name]) => name),
        change: over.mean,
      })
  }
  const lost = sizes.filter(({ name }) => {
    const { a, b } = flow.plays[name]
    return a.some((play) => play.ok) && !b.some((play) => play.ok)
  })
  if (lost.length > 0)
    worse.unshift({
      id: 'finished',
      name: 'Not finished',
      main: true,
      sizes: lost.map((size) => size.name),
      change: -1,
    })
  return { measures, worse }
}

/** The verdict over all flows, by the rules of docs/ui-measure.md (What counts as better). */
export function judge(flows, sizes, readers) {
  const each = flows.map((flow) => ({ flow, ...judgeFlow(flow, sizes) }))
  const measures = {}
  for (const one of MEASURES) {
    const known = each.filter(({ measures: found }) => found[one.id] !== undefined)
    if (known.length === 0) continue
    const over = interval(
      known.map(({ measures: found }) => found[one.id].mean),
      known.map(({ flow }) => flow.weight),
    )
    measures[one.id] = {
      ...over,
      verdict: verdict(over, { better: one.better, matters: one.all }),
      main: one.main,
    }
  }
  for (const one of READERS) {
    const known =
      readers === undefined
        ? []
        : flows.filter((flow) => readers[flow.id]?.a?.[one.id] && readers[flow.id]?.b?.[one.id])
    if (known.length === 0) continue
    const differences = known.map((flow) => readers[flow.id].b[one.id].mean - readers[flow.id].a[one.id].mean)
    const over = interval(
      differences,
      known.map((flow) => flow.weight),
    )
    measures[one.id] = {
      ...over,
      verdict: verdict(over, { better: one.better, matters: one.all }),
      main: one.main,
    }
  }
  const worse = each.filter((one) => one.worse.length > 0)
  const found = Object.values(measures)
  const often = worse.some((one) => one.flow.weight === 3 && one.worse.some((change) => change.main))
  const lost = worse.some((one) => one.worse[0].id === 'finished')
  const [gains, losses] = ['better', 'worse'].map((word) => found.filter((one) => one.verdict === word))
  let word = 'mixed'
  if (lost || (losses.length > 0 && gains.length === 0)) word = 'worse'
  else if (gains.some((one) => one.main) && losses.length === 0 && !often) word = 'better'
  else if (gains.length === 0 && losses.length === 0 && worse.length === 0) word = 'no difference'
  return { verdict: word, measures, each, worse }
}

const nameOf = (id) => [...MEASURES, ...READERS].find((one) => one.id === id)?.name ?? id
const row = (cells) => `| ${cells.join(' | ')} |`
const table = (head, rows) => [row(head), row(head.map(() => '---')), ...rows.map(row)].join('\n')

const failures = (plays) => [...new Set(plays.filter((play) => !play.ok).map((play) => play.failure))]

/** How far a flow stands from the best it could be, in seconds of a player's time, times how often it comes up. */
export function cost(flow, sizes) {
  const each = sizes.map((size) => {
    const found = numbers(flow.plays[size.name].a, size)
    if (found.clicks === undefined) return null
    return {
      clicks: Math.max(0, found.clicks - flow.fewest.clicks),
      questions: Math.max(0, found.questions - flow.fewest.questions),
      windows: found.windows,
      expert: found.expert,
    }
  })
  const known = each.filter((one) => one !== null)
  if (known.length === 0) return { score: Infinity }
  const over = (key) => mean(known.map((one) => one[key]))
  // A press too many costs a press with its travel, a question too many a decision as well.
  const seconds = over('clicks') * 0.8 + over('questions') * 1.35
  const lost = each.length - known.length
  return {
    clicks: over('clicks'),
    questions: over('questions'),
    windows: over('windows'),
    expert: over('expert'),
    lost,
    score: (seconds + lost * 10) * flow.weight,
  }
}

const steps = (plays) => {
  const play = plays.find((one) => one.ok)
  return play === undefined ? 'not finished' : play.steps.map((step) => step.target).join(' → ')
}

/** The Markdown of a run. */
export function write(run, readers) {
  const { versions, sizes, flows } = run
  const lines = [`# ${versions.map((one) => one.label).join(' against ')}`, '']
  versions.forEach((one, index) =>
    lines.push(`- ${'AB'[index]}: \`${one.label}\` (${one.commit.slice(0, 8)}, ${one.date.slice(0, 10)})`),
  )
  lines.push(
    `- ${flows.length} flows at ${sizes.map((size) => size.name).join(', ')}, ${run.repeats} plays each${run.partial ? '; **partial run**' : ''}`,
    '',
  )
  const paired = versions.length === 2
  if (paired) {
    const found = judge(flows, sizes, readers)
    lines.push(
      `**B is ${found.verdict}${found.verdict === 'no difference' ? '' : found.verdict === 'mixed' ? ' against A' : ' than A'}.**`,
      '',
    )
    lines.push(
      table(
        ['Measure (weighted over all flows)', 'B minus A, 95 % interval', 'Verdict'],
        Object.entries(found.measures).map(([id, one]) => [
          `${nameOf(id)}${one.main ? ' *' : ''}`,
          span(one),
          one.verdict,
        ]),
      ),
      '',
      '\\* main measure',
      '',
      `## Flows that got worse (${found.worse.length})`,
      '',
    )
    lines.push(
      found.worse.length === 0
        ? 'None.'
        : table(
            ['Flow', 'Weight', 'Worse in'],
            found.worse.map(({ flow, worse }) => [
              flow.id,
              flow.weight,
              worse
                .map(
                  (one) =>
                    `${one.name} ${one.id === 'finished' ? '' : signed(one.change)}${one.sizes.length > 0 ? ` at ${one.sizes.join(', ')}` : ''}`,
                )
                .join('; '),
            ]),
          ),
      '',
    )
  }
  const ranked = flows.map((flow) => ({ flow, ...cost(flow, sizes) })).sort((a, b) => b.score - a.score)
  const readBy = (flow, id) => {
    const found = readers?.[flow.id]?.a?.[id]
    return found === undefined ? '–' : `${Math.round(found.mean * 100)} %`
  }
  lines.push(
    `## Worst flows of ${paired ? 'A' : versions[0].label}`,
    '',
    'Ranked by presses and questions above the fewest possible, in seconds, times how often the case comes up.',
    '',
    table(
      [
        'Flow',
        'Weight',
        'Presses too many',
        'Questions too many',
        'Windows',
        'Expert time',
        'First click right',
        'Understood',
        'Score',
      ],
      ranked.map((one) => [
        one.flow.id,
        one.flow.weight,
        round(one.clicks),
        round(one.questions),
        round(one.windows),
        one.expert === undefined ? 'not finished' : `${round(one.expert / 1000)} s`,
        readBy(one.flow, 'click'),
        readBy(one.flow, 'asks'),
        one.score === Infinity ? '∞' : round(one.score),
      ]),
    ),
    '',
    '## Each flow',
    '',
  )
  for (const flow of flows) {
    lines.push(
      `### ${flow.id}`,
      '',
      `${flow.goal} Fewest: ${flow.fewest.clicks} presses, ${flow.fewest.questions} questions. Weight ${flow.weight}.`,
      '',
    )
    versions.forEach((_, index) => {
      const side = 'ab'[index]
      const all = sizes.flatMap((size) => flow.plays[size.name][side])
      lines.push(`- ${paired ? `${'AB'[index]}: ` : ''}${steps(all)}`)
      for (const failure of failures(all))
        lines.push(`- ${paired ? `${'AB'[index]} ` : ''}failed: ${failure.split('\n')[0]}`)
    })
    const judged = paired ? judgeFlow(flow, sizes) : null
    const columns = sizes.flatMap((size) =>
      ['a', 'b'].slice(0, versions.length).map((side) => ({ size, side })),
    )
    const values = columns.map(({ size, side }) => numbers(flow.plays[size.name][side], size))
    lines.push(
      '',
      table(
        [
          'Measure',
          ...columns.map(({ size, side }) => `${size.name}${paired ? ` ${side.toUpperCase()}` : ''}`),
          ...(paired ? ['B minus A', 'Verdict'] : []),
        ],
        MEASURES.filter((one) => values.some((found) => found[one.id] !== undefined)).map((one) => [
          `${one.name}${one.unit === '' ? '' : ` (${one.unit})`}`,
          ...values.map((found) => round(found[one.id])),
          ...(paired
            ? judged.measures[one.id] === undefined
              ? ['–', '–']
              : [span(judged.measures[one.id]), judged.measures[one.id].verdict]
            : []),
        ]),
      ),
      '',
    )
    const faults = Object.values(flow.plays)
      .flatMap((one) => one.a)
      .find((play) => play.audit?.length > 0)
    if (!paired && faults !== undefined)
      lines.push(`axe: ${faults.audit.map((one) => `${one.id} ×${one.count}`).join(', ')}`, '')
  }
  return `${lines.join('\n').trimEnd()}\n`
}
