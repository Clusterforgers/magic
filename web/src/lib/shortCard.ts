/** The name of a card as it is said at the table. */

/** The front name of a card, as people say it: "Atraxa" for "Atraxa, Praetors' Voice". */
export function shortCard(card: string): string {
  const front = card.split(' // ')[0] ?? card
  const comma = front.indexOf(', ')
  return comma > 0 ? front.slice(0, comma) : front
}
