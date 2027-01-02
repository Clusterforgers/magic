/** What the site answers about cards, for a bench whose server has no card database: a picture drawn here and the printed card. */
import { cardPicture } from '../../vite.pictures.ts'
import { record, spread } from './table.mjs'

/** How long an answer takes, in ms: from a little to a little more, so they come one by one as they do over a network. */
const ANSWER_MS = [20, 120]

/** The body of `GET /api/cards/{oracle_id}` for a card's Scryfall record. */
function detailOf(card) {
  const faces = card.card_faces ?? [card]
  const colors = card.colors ?? faces[0].colors ?? []
  return {
    card: {
      oracle_id: card.oracle_id,
      name: card.name,
      mana_cost: card.mana_cost ?? faces[0].mana_cost ?? '',
      mana_value: card.cmc ?? 0,
      type_line: card.type_line ?? '',
      colors,
      color_identity: card.color_identity ?? [],
      images: { card: null, faces: [] },
      support: 'verified',
    },
    oracle_text: faces.map((face) => face.oracle_text ?? '').join('\n//\n'),
    keywords: card.keywords ?? [],
    faces: faces.map((face) => ({
      name: face.name,
      mana_cost: face.mana_cost ?? '',
      type_line: face.type_line ?? card.type_line ?? '',
      oracle_text: face.oracle_text ?? '',
      power: face.power ?? null,
      toughness: face.toughness ?? null,
      loyalty: face.loyalty ?? null,
      defense: face.defense ?? null,
      colors: face.colors ?? colors,
    })),
    legalities: {},
    printings: [],
    rulings: [],
    reasons: [],
  }
}

/** Answers the card requests of `context` for the cards of `table` (`lib/table.mjs`). */
export async function cardAnswers(context, table) {
  const names = table.seats.flatMap((seat) =>
    ['hand', 'battlefield', 'graveyard', 'library', 'commanders'].flatMap((zone) => spread(seat[zone])),
  )
  const cards = new Map([...new Set(names)].map((name) => record(name)).map((card) => [card.oracle_id, card]))
  let turn = 0
  const pause = () => {
    turn += 1
    const [least, most] = ANSWER_MS
    return new Promise((done) => setTimeout(done, least + ((turn * 37) % (most - least))))
  }
  await context.route('**/api/images/**', (route) =>
    route.fulfill({
      contentType: 'image/svg+xml',
      headers: { 'cache-control': 'max-age=31536000' },
      body: cardPicture(new URL(route.request().url()).pathname.replace(/\/\d+\/\w+$/, '')),
    }),
  )
  await context.route(/\/api\/cards\/[\w-]+$/u, async (route) => {
    const card = cards.get(new URL(route.request().url()).pathname.split('/').at(-1))
    await pause()
    await (card === undefined
      ? route.fulfill({ status: 404, json: { error: 'not_found', message: 'No such card.' } })
      : route.fulfill({ json: detailOf(card) }))
  })
}
