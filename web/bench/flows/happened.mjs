/**
 * Moments at which a player asks what just happened: what fresh readers are shown to say who did what and why they are
 * asked (docs/ui-measure.md, What happened).
 *
 * The page is played with the main button until what `there` names is on it. `ask` is the reader's question and `right`
 * what an answer has to say to count; `press` leads up to the moment, `touch` is pressed at it on a phone and `after` is
 * how long after it the picture is taken, in ms.
 */
import { attackSeat, castAt, targetsOf } from '../lib/table.mjs'

const LANDS = { hand: ['Forest'], battlefield: ['Forest*4'] }
const END = 'button Look at the table and log'
/** What gives you a window of your own before you are hurt: a card you may cast. */
const AWAKE = { hand: ['Opt'], battlefield: ['Island*4'] }
/** Four seats: you, then Bo, Cy and Di; `more` holds what a seat has instead of a few lands. */
const pod = (you, more = {}, rest = {}) => ({
  format: 'commander',
  seats: [you, ...[1, 2, 3].map((seat) => ({ ...LANDS, ...more[seat] }))],
  ...rest,
})
const BO = { at: [6, 1, 'Main1'] }
const lead = { until: { kind: 'Priority' } }

export const HAPPENED = [
  {
    id: 'lost-to-an-attack',
    ask: 'Who won this game, and what exactly ended it for the player whose screen this is?',
    right: 'Bo won; an attack by Bo (with Craw Wurm, for 6 damage) killed you',
    table: {
      seats: [
        { ...AWAKE, life: 5 },
        { ...LANDS, battlefield: ['Forest*4', 'Craw Wurm'] },
      ],
      ...BO,
    },
    across: { 1: [attackSeat(0)] },
    lead,
    there: END,
  },
  {
    id: 'lost-to-a-spell',
    ask: 'What exactly put this player out of the game, and who did it?',
    right: "Cy's Lightning Bolt (3 damage)",
    table: pod({ ...AWAKE, life: 3 }, { 2: { hand: ['Lightning Bolt'], battlefield: ['Mountain*3'] } }, BO),
    across: { 2: castAt('Lightning Bolt', 0) },
    lead,
    there: END,
  },
  {
    id: 'won-by-a-spell',
    ask: 'Who won this game, and how did the last opponent lose?',
    right: 'You won; your Lightning Bolt (3 damage) killed Bo',
    table: {
      seats: [
        { hand: ['Lightning Bolt'], battlefield: ['Mountain'] },
        { ...LANDS, life: 3 },
      ],
    },
    press: ['hand Lightning Bolt', 'player 1'],
    there: END,
  },
  {
    id: 'another-seat-fell',
    ask: 'One player is out of this game. Who, and what killed them?',
    right: "Di; Bo's attack (for 11, with Craw Wurm and Leatherback Baloth or two creatures)",
    table: pod(
      AWAKE,
      { 1: { battlefield: ['Forest*4', 'Craw Wurm', 'Leatherback Baloth'] }, 3: { life: 9 } },
      BO,
    ),
    across: { 1: [attackSeat(3)] },
    lead,
    there: 'css [data-slot="fall-banner"], :text-matches("^fell to|attack for|ran out of life|^Out$")',
    after: 300,
  },
  {
    id: 'commander-killed',
    ask: 'What just happened to this player, who did it, and what are they being asked?',
    right: "Your commander Giada died to Bo's Doom Blade; asked whether to put it back in the command zone",
    table: pod(
      { hand: ['Plains'], battlefield: ['Plains*3'], commanders: ['Giada, Font of Hope'] },
      { 1: { hand: ['Doom Blade'], battlefield: ['Swamp*2'] } },
    ),
    lead: { until: { kind: 'YesNo' }, lines: castAt('Giada, Font of Hope') },
    across: { 1: castAt('Doom Blade', 'Giada, Font of Hope') },
    there: 'button Yes*|Return*|Command zone*',
  },
  {
    id: 'commander-exiled',
    ask: 'What just happened to this player, who did it, and what are they being asked?',
    right:
      "Your commander Giada was exiled by Cy's Swords to Plowshares; asked whether to put it back in the command zone",
    table: pod(
      { hand: ['Plains'], battlefield: ['Plains*3'], commanders: ['Giada, Font of Hope'] },
      { 2: { hand: ['Swords to Plowshares'], battlefield: ['Plains*2'] } },
    ),
    lead: { until: { kind: 'YesNo' }, lines: castAt('Giada, Font of Hope') },
    across: { 2: castAt('Swords to Plowshares', 'Giada, Font of Hope') },
    there: 'button Yes*|Return*|Command zone*',
  },
  {
    id: 'may-have-it-deal',
    ask: 'What is this player being asked, and why now?',
    right: 'Whether Goblin Arsonist (which just died) should deal 1 damage to a target',
    table: {
      seats: [
        { hand: ['Forest'], battlefield: ['Mountain*2', 'Goblin Arsonist'] },
        { hand: ['Lightning Bolt'], battlefield: ['Mountain*3'] },
      ],
      ...BO,
    },
    across: { 1: castAt('Lightning Bolt', 'Goblin Arsonist') },
    lead: { until: { kind: 'YesNo' }, lines: targetsOf([1]) },
    there: 'button Yes*|Deal*',
  },
  {
    id: 'hideaway-asks',
    ask: 'What is this player choosing a card for: what will happen to it, and to the others?',
    right:
      'The chosen one of the top four cards is exiled face down, the rest go to the bottom of the library',
    table: { seats: [{ hand: ['Mosswort Bridge', 'Forest'], battlefield: ['Forest*3'] }, LANDS] },
    press: ['hand Mosswort Bridge'],
    there: 'css [data-slot^="stack"]:has-text("Mosswort")',
  },
  {
    id: 'a-turn-in-the-log',
    ask: 'What did Bo do on their latest turn, and what did it do to this player? Read the log.',
    right:
      'Bo killed Hill Giant with Lightning Bolt (or: cast Lightning Bolt at it), and attacked you with Craw Wurm for 6',
    table: {
      seats: [
        { hand: ['Forest'], battlefield: ['Mountain*4', 'Hill Giant'] },
        { hand: ['Lightning Bolt'], battlefield: ['Mountain', 'Forest*5', 'Craw Wurm'] },
      ],
      ...BO,
    },
    across: { 1: [...castAt('Lightning Bolt', 'Hill Giant'), attackSeat(0)] },
    lead: { until: { kind: 'Priority', step: 'Main1', own: true } },
    there: 'hand Forest',
    // The log stands beside the table on a wide screen and behind a button on a phone.
    touch: ['button Commands, log, chat and stack*', 'tab Log'],
  },
  {
    id: 'library-empty',
    ask: 'Who is out of this game, and what put them out?',
    right: 'You; you had to draw from an empty library',
    table: pod({ ...LANDS, library: [] }),
    there: END,
  },
]
