/** Chromium's own record of a stretch of page work: main-thread time by kind, and how much of the page each step touched. */

const CATEGORIES = ['devtools.timeline', 'disabled-by-default-devtools.timeline']

/** Which share an event's own time counts for; events not named here count for the one around them. */
const SHARE = {
  FunctionCall: 'script',
  EvaluateScript: 'script',
  'v8.compile': 'script',
  'v8.run': 'script',
  V8: 'script',
  RunMicrotasks: 'script',
  FireAnimationFrame: 'script',
  TimerFire: 'script',
  EventDispatch: 'script',
  FireIdleCallback: 'script',
  MinorGC: 'gc',
  MajorGC: 'gc',
  'V8.GC_SCAVENGER': 'gc',
  UpdateLayoutTree: 'style',
  RecalculateStyles: 'style',
  Layout: 'layout',
  PrePaint: 'paint',
  UpdateLayer: 'paint',
  UpdateLayerTree: 'paint',
  Layerize: 'paint',
  Paint: 'paint',
  Commit: 'paint',
  HitTest: 'layout',
}

/** Records while `work` runs; answers its shares in ms and its counts. */
export async function traced(cdp, work) {
  const events = []
  const take = ({ value }) => events.push(...value)
  cdp.on('Tracing.dataCollected', take)
  await cdp.send('Tracing.start', {
    transferMode: 'ReportEvents',
    traceConfig: { includedCategories: CATEGORIES, recordMode: 'recordContinuously' },
  })
  const result = await work()
  const complete = new Promise((resolve) => cdp.once('Tracing.tracingComplete', resolve))
  await cdp.send('Tracing.end')
  await complete
  cdp.off('Tracing.dataCollected', take)
  return { result, events, ...shares(events) }
}

/** The own time of every kind of main-thread event of the busiest renderer, and the counts of style and layout. */
export function shares(events) {
  const busy = new Map()
  const lane = (event) => `${event.pid}/${event.tid}`
  for (const event of events)
    if (event.ph === 'X' && (event.name === 'FunctionCall' || event.name === 'UpdateLayoutTree'))
      busy.set(lane(event), (busy.get(lane(event)) ?? 0) + 1)
  const [main] = [...busy].sort((a, b) => b[1] - a[1])[0] ?? []
  const own = { script: 0, style: 0, layout: 0, paint: 0, gc: 0 }
  const counts = { styled: 0, styles: 0, layouts: 0, laid: 0, paints: 0, raster: 0 }
  const open = []
  const mine = events
    .filter((event) => event.ph === 'X' && lane(event) === main)
    .sort((a, b) => a.ts - b.ts || b.dur - a.dur)
  for (const event of mine) {
    while (open.length > 0 && open.at(-1).end <= event.ts) open.pop()
    const share = SHARE[event.name]
    const around = open.at(-1)
    if (event.name === 'UpdateLayoutTree') {
      counts.styles += 1
      counts.styled += event.args?.elementCount ?? 0
    } else if (event.name === 'Layout') {
      counts.layouts += 1
      counts.laid += event.args?.beginData?.dirtyObjects ?? 0
    } else if (event.name === 'Paint') counts.paints += 1
    if (share === undefined) continue
    own[share] += event.dur / 1000
    if (around !== undefined) own[around.share] -= event.dur / 1000
    open.push({ end: event.ts + event.dur, share })
  }
  for (const event of events)
    if (event.ph === 'X' && event.name === 'RasterTask') counts.raster += event.dur / 1000
  return { own, counts }
}
