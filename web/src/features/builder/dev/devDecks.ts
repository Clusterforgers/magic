/** The decks `/dev/builder?deck=` can show; apart from the fixture, so the page's search reads them without it. */
export const DEV_DECKS = [
  'mixed',
  'manual',
  'verified',
  'changed',
  'unchecked',
  'partners',
  'refused',
  'reads',
  'drafts',
] as const

/** One of the decks `/dev/builder` shows. */
export type DevDeck = (typeof DEV_DECKS)[number]
