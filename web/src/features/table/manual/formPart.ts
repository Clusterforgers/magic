import { lazyPart } from '../lazyPart'

/** The form of an action that asks for more (a number, a target), opened from the menu: its code loads apart from the table. */
export const FORM = lazyPart(() => import('./ManualForm').then((module) => module.ManualForm))
