/**
 * What a player can press to mend a legality issue of the draft: the answers that are clear from the issue alone, each
 * a pure change of the draft. An issue whose answer is the player's own choice (which card to cut) has none.
 */
import type { CardHit, DeckZone, Issue } from '@/protocol/generated'
import { addCard, lineIn, MAX_DECK_CARDS, moveLine, removeLine, setCount, totalOf } from './deckEdit'
import type { Draft } from './deckEdit'

/** One answer to an issue. */
export interface Mend {
  /** The words of its button. */
  label: string
  /** The draft with the issue answered. */
  apply: (draft: Draft) => Draft
}

/** The cards of a Commander deck with its commanders. */
const COMMANDER_SIZE = 100
/** The fewest cards of a main deck in the other formats. */
const MAIN_MIN = 60

const isBasic = (card: Pick<CardHit, 'type_line'>): boolean => /^Basic (Snow )?Land/.test(card.type_line)

const without = (draft: Draft, oracleId: string): Draft =>
  draft.lines
    .filter((line) => line.card.oracle_id === oracleId)
    .reduce((left, line) => removeLine(left, line.zone, oracleId), draft)

/** The draft with `most` copies of `oracleId` over all its zones: the command zone keeps its own first, then the main deck. */
function atMost(draft: Draft, oracleId: string, most: number): Draft {
  const rank = (zone: DeckZone): number => (zone === 'commander' ? 0 : zone === 'main' ? 1 : 2)
  const lines = draft.lines
    .filter((line) => line.card.oracle_id === oracleId)
    .sort((a, b) => rank(a.zone) - rank(b.zone))
  let room = most
  return lines.reduce((left, line) => {
    const kept = Math.min(line.count, room)
    room -= kept
    return setCount(left, line.zone, oracleId, kept)
  }, draft)
}

/** The copies the check allows, as its sentence says them ("only one copy is allowed", "only 4 copies are allowed"). */
export function allowedCopies(message: string): number | null {
  const said = /only (one|\d+) cop(?:y|ies) (?:is|are) allowed/.exec(message)?.[1]
  return said === undefined ? null : said === 'one' ? 1 : Number(said)
}

/** How many cards the draft lacks for its format. */
export function missing(draft: Draft): number {
  const main = totalOf(draft, 'main')
  return draft.format === 'commander' ? COMMANDER_SIZE - main - totalOf(draft, 'commander') : MAIN_MIN - main
}

/** Shares `count` more basic lands over the kinds the main deck has, the one with the fewest copies first. */
function fillLands(draft: Draft, count: number): Draft {
  let filled = draft
  for (let left = Math.min(count, MAX_DECK_CARDS); left > 0; left -= 1) {
    const [fewest] = filled.lines
      .filter((line) => line.zone === 'main' && isBasic(line.card))
      .sort((a, b) => a.count - b.count)
    if (fewest === undefined) return filled
    filled = addCard(filled, fewest.card, 'main')
  }
  return filled
}

const remove = (id: string, name: string): Mend => ({
  label: `Remove ${name}`,
  apply: (draft) => without(draft, id),
})

/** The answers to `issue` in `draft`, the likeliest first; none once the draft no longer has what it is about. */
export const mendsOf = (issue: Issue, draft: Draft): Mend[] =>
  answersTo(issue, draft).filter((mend) => mend.apply(draft) !== draft)

function answersTo(issue: Issue, draft: Draft): Mend[] {
  const { code, zone, oracle_id: id } = issue
  const card = draft.lines.find((line) => line.card.oracle_id === id)?.card
  const inCommand = draft.lines.filter((line) => line.zone === 'commander')
  switch (code) {
    case 'banned':
    case 'not_legal':
    case 'color_identity':
    case 'unknown_card':
      return card === undefined ? [] : [remove(card.oracle_id, card.name)]
    case 'copies': {
      const most = allowedCopies(issue.message)
      if (card === undefined || most === null) return []
      return [
        {
          label: most === 1 ? 'Keep one copy' : `Keep ${most} copies`,
          apply: (now) => atMost(now, card.oracle_id, most),
        },
      ]
    }
    case 'commander_eligibility': {
      if (card === undefined || lineIn(draft, 'commander', card.oracle_id) === undefined) return []
      return [
        {
          label: `Move ${card.name} to the main deck`,
          apply: (now) => moveLine(now, 'commander', card.oracle_id, 'main'),
        },
      ]
    }
    case 'commander_count':
    case 'commander_pair':
      if (inCommand.length < 2) return []
      return inCommand.map((kept) => ({
        label: `Lead with ${kept.card.name}`,
        apply: (now) =>
          inCommand
            .filter((line) => line !== kept)
            .reduce((left, line) => moveLine(left, 'commander', line.card.oracle_id, 'main'), now),
      }))
    case 'no_commander_zone':
      return inCommand.length === 0
        ? []
        : [
            {
              label: 'Move to the main deck',
              apply: (now) =>
                inCommand.reduce(
                  (left, line) => moveLine(left, 'commander', line.card.oracle_id, 'main'),
                  now,
                ),
            },
          ]
    case 'companion_condition':
      if (zone !== 'companion' || id === null || lineIn(draft, 'companion', id) === undefined) return []
      return [{ label: 'Move to the sideboard', apply: (now) => moveLine(now, 'companion', id, 'sideboard') }]
    case 'contraption_deck':
    case 'attraction_deck': {
      if (zone === null || id === null || (lineIn(draft, zone, id)?.count ?? 0) < 2) return []
      return [{ label: 'Keep one copy', apply: (now) => setCount(now, zone, id, 1) }]
    }
    case 'deck_size': {
      const count = missing(draft)
      const basics = draft.lines.filter((line) => line.zone === 'main' && isBasic(line.card))
      if (count <= 0 || basics.length === 0) return []
      const [only] = basics
      const what =
        basics.length === 1 && only !== undefined
          ? only.card.name
          : count === 1
            ? 'basic land'
            : 'basic lands'
      return [{ label: `Add ${count} ${what}`, apply: (now) => fillLands(now, missing(now)) }]
    }
    default:
      return []
  }
}
