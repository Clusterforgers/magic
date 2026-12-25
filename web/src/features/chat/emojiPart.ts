import { lazyPart } from '@/features/table/lazyPart'

/** Every emoji by group; its code comes with the first opening, as the emoji themselves do. */
export const EMOJI = lazyPart(() => import('./EmojiPicker').then((module) => module.EmojiPicker))
