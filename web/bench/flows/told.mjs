/** What the checks of the flows read off a game, and the tables they start from. */

export const answered = (kind) => (answers) =>
  answers.filter((one) => typeof one === 'object' && one[kind] !== undefined)
export const last = (answers, kind) => answered(kind)(answers).at(-1)?.[kind]
export const on = (view, name, seat) =>
  view.objects.filter(
    (one) =>
      one.zone === 'Battlefield' && one.name === name && (seat === undefined || one.controller === seat),
  )
export const tapped = (one) => one.permanent?.tapped === true
export const life = (view, seat) => view.players[seat].life
export const gone = (view, name, seat) => on(view, name, seat).length === 0

/** Bo's side of a quiet duel. */
export const bo = { hand: ['Forest*3'], battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears'] }
export const duel = (you, across = bo, rest = {}) => ({ seats: [you, across], ...rest })
/** Four seats: you, then Bo, Cy and Di with nothing on their boards to do. */
export const four = (you, across = { hand: ['Forest'], battlefield: ['Forest*2'] }) => ({
  seats: [you, across, across, across],
})
