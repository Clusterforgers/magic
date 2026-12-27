// Goal: the seconds of a turn are those a question stands and those the seat waits for the others: a question ends with what settles it, an answer or a yield ("End turn"), whatever else is sent meanwhile.
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { expect, it } from 'vitest'
import { summary } from './report.mjs'

const asked = (t) => ({ t, what: 'asked', kind: 'Priority', answers: 2, turn: 1, active: 0 })
const sent = (t, type) => ({ t, what: 'sent', type })
const next = (t) => ({ t, what: 'events', turn: 2, active: 1 })

it.each([
  ['an answer', [asked(0), sent(2000, 'Answer'), next(12000)], 2, 10],
  ['a yield', [asked(0), sent(2000, 'Yield'), next(12000), asked(12000), sent(13000, 'Answer')], 3, 10],
  ['a stop set meanwhile', [asked(0), sent(1000, 'SetStop'), sent(5000, 'Answer'), asked(9000)], 5, 4],
])('%s', (_what, lines, standing, waited) => {
  const file = path.join(mkdtempSync(path.join(tmpdir(), 'evening-')), 'record.jsonl')
  writeFileSync(file, lines.map((line) => JSON.stringify(line)).join('\n'))
  const told = summary(file, { id: 'game', size: 1400 })
  expect([told.asked, told.waited]).toEqual([standing, waited])
})
