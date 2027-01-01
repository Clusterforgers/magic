import type { Skip } from './index'

// A capitalised word right before or right after a match, joined by a space or a hyphen; "Di's" before it is a player.
const NAME_BEFORE = /\p{Lu}[\p{L}'’]*(?<!['’]s)[ -]$/u
const NAME_AFTER = /^[ -]\p{Lu}/u

/** Whether the match at `from` to `to` is one word of a longer name in `text`: the "Storm" of "Storm-Kiln Artist". */
export const inName: Skip = (text, from, to) =>
  /^\p{Lu}/u.test(text.slice(from)) &&
  (NAME_BEFORE.test(text.slice(0, from)) || NAME_AFTER.test(text.slice(to)))
