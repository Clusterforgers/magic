/** The small set of reactions that stands one press away (docs/chat.md): none of them taunts. */

/** One reaction of the set: the emoji and the word a reader hears. */
export interface SetReaction {
  emoji: string
  word: string
}

/** The set, in the order it is drawn. */
export const REACTION_SET: readonly SetReaction[] = [
  { emoji: '👍', word: 'Nice' },
  { emoji: '👏', word: 'Well played' },
  { emoji: '😂', word: 'Haha' },
  { emoji: '😮', word: 'Wow' },
  { emoji: '😬', word: 'Oops' },
  { emoji: '😢', word: 'Sad' },
  { emoji: '❤️', word: 'Love it' },
  { emoji: '🎉', word: 'Hooray' },
]
