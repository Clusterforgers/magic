// Goal: each legality issue with a clear answer offers it in words, the answer changes the draft so that the issue is gone, and an issue that is the player's own choice, or no longer true, offers none.
import { describe, expect, it } from 'vitest'
import { cardHit } from '@/features/decks/fakeDecks'
import type { CardHit, DeckZone, Issue, IssueCode } from '@/protocol/generated'
import type { Draft } from './deckEdit'
import { allowedCopies, mendsOf, missing } from './mends'

const hit = (name: string, type_line = 'Creature'): CardHit => cardHit(name, { type_line, oracle_id: name })
const SWAMP = hit('Swamp', 'Basic Land — Swamp')
const ISLAND = hit('Island', 'Basic Land — Island')
type Row = [DeckZone, CardHit, number]
const deck = (format: string, rows: Row[]): Draft => ({
  name: 'Lantern Parade',
  format,
  notes: '',
  lines: rows.map(([zone, card, count]) => ({ zone, card, count, printingId: null })),
})
const issue = (code: IssueCode, over: Partial<Issue> = {}): Issue => ({
  code,
  message: '',
  zone: null,
  oracle_id: null,
  name: null,
  ...over,
})
const rowsOf = (draft: Draft): string[] =>
  draft.lines.map((line) => `${line.zone} ${line.count} ${line.card.name}`).sort()

const LEAD = hit('Lead')
const OTHER = hit('Other')

describe('the answers to an issue', () => {
  it.each<[string, Draft, Issue, string[], string[]]>([
    [
      'a banned card in two zones',
      deck('modern', [
        ['main', OTHER, 3],
        ['sideboard', OTHER, 1],
      ]),
      issue('banned', { oracle_id: 'Other' }),
      ['Remove Other'],
      [],
    ],
    [
      'a card of another color',
      deck('commander', [
        ['commander', LEAD, 1],
        ['main', OTHER, 1],
      ]),
      issue('color_identity', { oracle_id: 'Other' }),
      ['Remove Other'],
      ['commander 1 Lead'],
    ],
    [
      'a second copy',
      deck('commander', [
        ['commander', LEAD, 1],
        ['main', LEAD, 2],
      ]),
      issue('copies', { oracle_id: 'Lead', message: 'Lead: 3 copies, but only one copy is allowed' }),
      ['Keep one copy'],
      ['commander 1 Lead'],
    ],
    [
      'a fifth and a sixth copy',
      deck('modern', [
        ['sideboard', OTHER, 3],
        ['main', OTHER, 3],
      ]),
      issue('copies', { oracle_id: 'Other', message: 'Other: 6 copies, but only 4 copies are allowed' }),
      ['Keep 4 copies'],
      ['main 3 Other', 'sideboard 1 Other'],
    ],
    [
      'a commander that cannot lead',
      deck('commander', [['commander', OTHER, 1]]),
      issue('commander_eligibility', { oracle_id: 'Other' }),
      ['Move Other to the main deck'],
      ['main 1 Other'],
    ],
    [
      'two that cannot pair',
      deck('commander', [
        ['commander', LEAD, 1],
        ['commander', OTHER, 1],
      ]),
      issue('commander_pair'),
      ['Lead with Lead', 'Lead with Other'],
      ['commander 1 Lead', 'main 1 Other'],
    ],
    [
      'a command zone in Modern',
      deck('modern', [['commander', LEAD, 1]]),
      issue('no_commander_zone'),
      ['Move to the main deck'],
      ['main 1 Lead'],
    ],
    [
      'a companion that asks too much',
      deck('modern', [['companion', LEAD, 1]]),
      issue('companion_condition', { zone: 'companion', oracle_id: 'Lead' }),
      ['Move to the sideboard'],
      ['sideboard 1 Lead'],
    ],
    [
      'a Contraption twice',
      deck('modern', [['contraptions', OTHER, 2]]),
      issue('contraption_deck', { zone: 'contraptions', oracle_id: 'Other' }),
      ['Keep one copy'],
      ['contraptions 1 Other'],
    ],
    [
      'too few cards with one kind of land',
      deck('commander', [
        ['commander', LEAD, 1],
        ['main', SWAMP, 97],
      ]),
      issue('deck_size'),
      ['Add 2 Swamp'],
      ['commander 1 Lead', 'main 99 Swamp'],
    ],
    [
      'too few cards with two kinds of land',
      deck('modern', [
        ['main', SWAMP, 30],
        ['main', ISLAND, 25],
      ]),
      issue('deck_size'),
      ['Add 5 basic lands'],
      ['main 30 Island', 'main 30 Swamp'],
    ],
  ])('%s', (_name, draft, found, labels, after) => {
    const mends = mendsOf(found, draft)
    expect(mends.map((mend) => mend.label)).toEqual(labels)
    const mended = mends[0]?.apply(draft) ?? draft
    expect(rowsOf(mended)).toEqual(after)
    // The issue stands on the page until the next check: its button goes with the answer.
    expect(mendsOf(found, mended)).toEqual([])
  })

  it.each<[string, Draft, Issue]>([
    ['too many cards', deck('commander', [['main', SWAMP, 120]]), issue('deck_size')],
    ['too few cards without a basic land', deck('commander', [['main', OTHER, 1]]), issue('deck_size')],
    ['no commander', deck('commander', [['main', OTHER, 1]]), issue('commander_count')],
    ['a full sideboard', deck('modern', [['sideboard', OTHER, 20]]), issue('sideboard_size')],
    ['a card that is gone', deck('modern', []), issue('banned', { oracle_id: 'Other' })],
    [
      'a sentence without the number',
      deck('modern', [['main', OTHER, 5]]),
      issue('copies', { oracle_id: 'Other', message: 'too many' }),
    ],
  ])('has none for %s', (_name, draft, found) => {
    expect(mendsOf(found, draft)).toEqual([])
  })

  it.each([
    ['Bolt: 5 copies, but only 4 copies are allowed', 4],
    ['Ring: 2 copies, but only one copy is allowed', 1],
    ['Bolt is banned in Modern', null],
  ])('reads the copies allowed in "%s"', (message, most) => {
    expect(allowedCopies(message)).toBe(most)
  })

  it('counts the commanders as part of a Commander deck only', () => {
    const rows: Row[] = [
      ['commander', LEAD, 1],
      ['main', SWAMP, 59],
      ['sideboard', OTHER, 9],
    ]
    expect([missing(deck('commander', rows)), missing(deck('modern', rows))]).toEqual([40, 1])
  })
})
