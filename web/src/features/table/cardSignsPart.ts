import { lazyPart } from './lazyPart'

/** The dialog with the signs on the cards; its code loads with the first opening, so the table does not carry it. */
export const CARD_SIGNS = lazyPart(() => import('./CardSigns').then((module) => module.CardSigns))
