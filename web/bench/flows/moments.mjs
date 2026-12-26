/**
 * The questions and moments a four-seat Commander game brings most often, each stopped where the player has to press:
 * what fresh readers are shown (docs/ui-measure.md, Moments).
 *
 * `steps` lead up to the moment and are not judged; `press` are the presses that are right there, the first of them the
 * shortest way. `means` says what the screen asks and what the right press leads to, for whoever judges the words.
 * `times` is how often it comes up for one player in one game, by the plays a precon game has.
 */
import { activate, attackSeat, castAt, choose } from '../lib/table.mjs'

const PAY = 'button Confirm payment'
/** The payment with one way: a version that makes it at once leaves the step out. */
export const PAID = `${PAY} once`
const FOREIGN = [6, 1, 'Main1']

/** Three opponents in the middle of a game. */
const BO = {
  life: 34,
  hand: ['Forest*4'],
  battlefield: ['Forest*5', 'Sol Ring', 'Centaur Courser', 'Grizzly Bears'],
  graveyard: ['Giant Growth', 'Forest'],
  commanders: ['Mirri, Weatherlight Duelist'],
}
const CY = {
  life: 38,
  hand: ['Island*5'],
  battlefield: ['Island*3', 'Plains*3', 'Serra Angel', 'Silvercoat Lion'],
  graveyard: ['Opt'],
  commanders: ['Giada, Font of Hope'],
}
const DI = {
  life: 29,
  hand: ['Swamp*3'],
  battlefield: ['Swamp*4', 'Mountain*2', 'Hill Giant', 'Goblin Piker'],
  graveyard: ['Doom Blade', 'Swamp'],
  commanders: ['Sorin, Vampire Lord'],
}
/** A table of four: your side, and what another seat has besides. */
const pod = (you, { at, ...more } = {}) => ({
  format: 'commander',
  ...(at === undefined ? {} : { at }),
  seats: [
    { life: 36, ...you },
    { ...BO, ...more[1] },
    { ...CY, ...more[2] },
    { ...DI, ...more[3] },
  ],
})
const COMBAT = { at: [5, 0, 'BeginCombat'] }
const THEIRS = { at: [6, 1, 'BeginCombat'] }

const seat = (n) => ({ until: { kind: n } })

export const MOMENTS = [
  {
    id: 'opening-hand',
    times: 1,
    size: '390x844',
    goal: 'This opening hand is good. You want to play with it.',
    means: 'Keep these seven cards or take a new hand; the press keeps it and the game starts.',
    table: {
      format: 'commander',
      opening: true,
      seats: [
        { library: ['Forest*3', 'Grizzly Bears*2', 'Llanowar Elves', 'Giant Growth', 'Forest*20'] },
        { library: ['Forest*30'] },
        { library: ['Forest*30'] },
        { library: ['Forest*30'] },
      ],
    },
    press: ['button Keep'],
  },
  {
    id: 'main-phase-land',
    times: 7,
    size: '1400x900',
    goal: 'It is your turn. Play a land.',
    means: 'Your main phase: play cards or go on; the press puts the Forest onto the battlefield.',
    table: pod({
      hand: ['Forest', 'Craw Wurm', 'Murder', 'Serra Angel'],
      battlefield: ['Forest*3', 'Swamp*2', 'Llanowar Elves'],
    }),
    press: ['hand Forest'],
  },
  {
    id: 'pay-for-it',
    times: 12,
    size: '390x844',
    goal: 'You are casting Centaur Courser. Finish casting it.',
    means: 'How the spell is paid is laid out; the press pays with these lands and casts it.',
    table: pod({
      hand: ['Centaur Courser', 'Murder', 'Swamp'],
      battlefield: ['Forest*3', 'Swamp*3', 'Sol Ring'],
    }),
    steps: ['hand Centaur Courser'],
    press: [PAY],
  },
  {
    id: 'pay-otherwise',
    times: 3,
    size: '1400x900',
    goal: 'You are casting Serra Angel. You want to pay for it, but keep the untapped Swamp and tap an Island instead.',
    means:
      'The lands that pay are marked; a press on another land, or on one that pays, changes the payment.',
    table: pod({
      hand: ['Serra Angel', 'Murder'],
      battlefield: ['Plains*3', 'Swamp*2', 'Island*2', 'Silvercoat Lion'],
    }),
    steps: ['hand Serra Angel'],
    press: ['card Island #1', 'card Island #2', 'card Swamp #1', 'card Swamp #2'],
  },
  {
    id: 'target-creature',
    times: 6,
    size: '1400x900',
    goal: "You are casting Doom Blade. Destroy Cy's Serra Angel with it.",
    means:
      'Choose the creature to destroy; the press takes Serra Angel as the target and the payment comes next.',
    table: pod({ hand: ['Doom Blade', 'Swamp'], battlefield: ['Swamp*3', 'Forest*2', 'Craw Wurm'] }),
    steps: ['hand Doom Blade'],
    press: ['card Serra Angel @2'],
  },
  {
    id: 'target-creature-phone',
    times: 6,
    size: '390x844',
    goal: "You are casting Doom Blade. Destroy Cy's Serra Angel with it.",
    means: 'Choose the creature to destroy; the press takes Serra Angel as the target.',
    table: pod({ hand: ['Doom Blade', 'Swamp'], battlefield: ['Swamp*3', 'Forest*2', 'Craw Wurm'] }),
    steps: ['hand Doom Blade'],
    press: ['pick Serra Angel', 'card Serra Angel @2'],
  },
  {
    id: 'target-player',
    times: 2,
    size: '390x844',
    goal: 'You are casting Lightning Bolt. Deal the 3 damage to Di.',
    means: 'Choose who or what is dealt 3 damage; the press takes Di as the target.',
    table: pod({ hand: ['Lightning Bolt', 'Mountain'], battlefield: ['Mountain*4', 'Hill Giant'] }),
    steps: ['hand Lightning Bolt'],
    press: [
      'css [data-slot="player-targets"] button:has-text("Di"), [data-slot="player-answers"] button:has-text("Di")',
      'css button[data-tile-seat="3"]',
    ],
  },
  {
    id: 'own-spell-waits',
    times: 10,
    size: '1400x900',
    goal: 'You have cast Craw Wurm. You want it on the battlefield.',
    means: 'Your spell waits on the stack; the press lets it resolve, if nobody answers it.',
    table: pod({ hand: ['Craw Wurm', 'Giant Growth'], battlefield: ['Forest*7', 'Llanowar Elves'] }),
    steps: ['hand Craw Wurm', PAY],
    press: ['css [data-slot="primary-action"]'],
  },
  {
    id: 'their-spell',
    times: 14,
    size: '390x844',
    goal: "Bo casts a creature. You don't mind it and have nothing to say against it.",
    means: "Bo's spell waits for you; the press lets it resolve.",
    table: pod(
      { hand: ['Counterspell', 'Serra Angel'], battlefield: ['Island*5', 'Plains*2'] },
      { at: FOREIGN, 1: { hand: ['Craw Wurm'], battlefield: ['Forest*6', 'Centaur Courser'] } },
    ),
    across: { 1: castAt('Craw Wurm') },
    press: ['css [data-slot="primary-action"]'],
  },
  {
    id: 'their-spell-counter',
    times: 3,
    size: '1400x900',
    goal: 'Bo casts Craw Wurm. Stop it.',
    means: "Bo's spell waits for you; the press casts your Counterspell.",
    table: pod(
      { hand: ['Counterspell', 'Serra Angel', 'Island'], battlefield: ['Island*4', 'Plains*2'] },
      { at: FOREIGN, 1: { hand: ['Craw Wurm'], battlefield: ['Forest*6', 'Centaur Courser'] } },
    ),
    across: { 1: castAt('Craw Wurm') },
    press: ['hand Counterspell'],
  },
  {
    id: 'to-combat',
    times: 6,
    size: '390x844',
    goal: 'You have played your cards. Now you want to attack.',
    means: 'Your main phase; the press moves on to combat, where attackers are chosen.',
    table: pod({
      hand: ['Craw Wurm', 'Giant Growth'],
      battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears'],
    }),
    press: ['css [data-slot="primary-action"]'],
  },
  {
    id: 'attack-first',
    times: 6,
    size: '1400x900',
    goal: 'Attack Di with your Centaur Courser. Keep the others home.',
    means: 'Choose who attacks; the press makes Centaur Courser an attacker, whom it attacks is chosen next.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Hill Giant'] },
      COMBAT,
    ),
    press: ['card Centaur Courser @0'],
  },
  {
    id: 'attack-whom',
    times: 6,
    size: '390x844',
    goal: 'Attack Di with your Centaur Courser.',
    means: 'Centaur Courser attacks; whom is the question, and the press sends it at Di.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Hill Giant'] },
      COMBAT,
    ),
    steps: ['card Centaur Courser @0'],
    press: [
      'css [data-region="controls"] select, [data-slot="attack-at"] [aria-label^="Di"]',
      'css button[data-tile-seat="3"]',
    ],
  },
  {
    id: 'attack-confirm',
    times: 6,
    size: '1400x900',
    goal: 'Your Centaur Courser is to attack Bo, and nothing else. Do it.',
    means: 'The attack is laid out; the press declares it.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears', 'Hill Giant'] },
      COMBAT,
    ),
    steps: ['card Centaur Courser @0', 'player 1'],
    press: ['button Confirm*', 'css [data-slot="primary-action"]'],
  },
  {
    id: 'attack-nobody',
    times: 5,
    size: '390x844',
    goal: "You are asked to attack. You don't want to attack anybody this turn.",
    means: 'Choose attackers; the press attacks with nothing.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Grizzly Bears'] },
      COMBAT,
    ),
    press: ['button No attack|No attacks|None|Attack with nothing'],
  },
  {
    id: 'block-first',
    times: 5,
    size: '1400x900',
    goal: "Bo attacks you. Block Bo's Hill Giant with your Centaur Courser.",
    means: 'Choose who blocks; the press takes Centaur Courser as a blocker.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Llanowar Elves'] },
      { ...THEIRS, 1: { battlefield: ['Mountain*5', 'Hill Giant', 'Goblin Piker'] } },
    ),
    across: { 1: [attackSeat(0)] },
    press: ['card Centaur Courser @0'],
  },
  {
    id: 'block-which',
    times: 4,
    size: '390x844',
    goal: "Two creatures attack you. Your Centaur Courser is to block Bo's Hill Giant.",
    means: 'Centaur Courser blocks; which attacker is the question, and the press puts it before Hill Giant.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser', 'Llanowar Elves'] },
      { ...THEIRS, 1: { battlefield: ['Mountain*5', 'Goblin Piker', 'Hill Giant'] } },
    ),
    across: { 1: [attackSeat(0)] },
    steps: ['card Centaur Courser @0'],
    press: ['card Hill Giant @1', 'css [data-region="controls"] select'],
  },
  {
    id: 'block-nobody',
    times: 5,
    size: '390x844',
    goal: "Bo attacks you. Don't block, take the damage.",
    means: 'Choose blockers; the press blocks nothing.',
    table: pod(
      { hand: ['Craw Wurm'], battlefield: ['Forest*4', 'Llanowar Elves'] },
      { ...THEIRS, 1: { battlefield: ['Mountain*5', 'Hill Giant'] } },
    ),
    across: { 1: [attackSeat(0)] },
    press: ['button No blocks|No block'],
  },
  {
    id: 'end-the-turn',
    times: 7,
    size: '1400x900',
    goal: 'You are done. Give the turn to the next player.',
    means: 'Your main phase; the press ends the turn.',
    table: pod(
      { hand: ['Craw Wurm', 'Murder'], battlefield: ['Forest*4', 'Centaur Courser'] },
      { at: [5, 0, 'Main2'] },
    ),
    press: ['button End turn*'],
  },
  {
    id: 'discard-to-seven',
    times: 1,
    size: '390x844',
    goal: 'You have one card too many. Throw away a Forest.',
    means: 'Eight cards at the end of the turn: one is discarded; the press marks a Forest for it.',
    table: pod(
      {
        hand: ['Craw Wurm*3', 'Forest*3', 'Serra Angel*2'],
        battlefield: ['Forest*4'],
      },
      { at: [5, 0, 'Main2'] },
    ),
    steps: ['css [data-slot="primary-action"]'],
    press: ['hand Forest', 'hand Forest #2', 'hand Forest #3'],
  },
  {
    id: 'scry-one',
    times: 2,
    size: '1400x900',
    goal: 'You look at the top card of your library. You do not want to draw this Island: put it on the bottom.',
    means: 'Where the card goes, top or bottom; the press sends it to the bottom.',
    table: pod({
      hand: ['Opt', 'Serra Angel'],
      battlefield: ['Island*3', 'Plains*2'],
      library: ['Island', 'Serra Angel', 'Plains*10'],
    }),
    steps: ['hand Opt', PAID],
    press: ['button Send Island*'],
  },
  {
    id: 'surveil-two',
    times: 2,
    size: '390x844',
    goal: 'You look at the top two cards of your library. Put Serra Angel into your graveyard and leave Island where it is.',
    means:
      'Which cards stay on top and which go to the graveyard; the press sends Serra Angel to the graveyard.',
    table: pod({
      hand: ['Notion Rain', 'Craw Wurm'],
      battlefield: ['Island*3', 'Swamp*2'],
      library: ['Serra Angel', 'Island', 'Plains*10'],
    }),
    steps: ['hand Notion Rain', PAY],
    press: ['pick Serra Angel', 'button Serra Angel, on top*'],
  },
  {
    id: 'search-one',
    times: 4,
    size: '390x844',
    goal: 'You search your library for a basic land. Take a Swamp.',
    means: 'Choose the land that comes onto the battlefield; the press picks a Swamp.',
    table: pod({
      hand: ['Rampant Growth', 'Murder'],
      battlefield: ['Forest*3'],
      library: ['Forest*6', 'Grizzly Bears*4', 'Swamp*2', 'Craw Wurm*3', 'Forest*6'],
    }),
    steps: ['hand Rampant Growth', PAID],
    press: ['pick Swamp'],
  },
  {
    id: 'search-two',
    times: 2,
    size: '1400x900',
    goal: 'You found a Forest and an Island. The Island is to go to your hand and the Forest onto the battlefield. Finish.',
    means: 'Which of the two goes where is laid out; the press takes them.',
    table: pod({
      hand: ['Cultivate', 'Murder'],
      battlefield: ['Forest*4'],
      library: ['Forest*6', 'Island*2', 'Craw Wurm*3', 'Swamp*3'],
    }),
    steps: ['hand Cultivate', PAID, 'pick Forest', 'pick Island'],
    press: ['button Confirm*'],
  },
  {
    id: 'may-destroy',
    times: 3,
    size: '1400x900',
    goal: "Your Reclamation Sage has entered. Destroy Bo's Sol Ring with it.",
    means:
      'The ability already aims at the only artifact; whether to destroy it is the question, and the press destroys it.',
    table: pod({ hand: ['Reclamation Sage', 'Forest'], battlefield: ['Forest*5'] }),
    steps: ['hand Reclamation Sage', PAID],
    press: ['css [data-answer=yes]', 'button Destroy*'],
  },
  {
    id: 'trigger-order',
    times: 3,
    size: '1400x900',
    goal: 'Two of your creatures trigger. Blood Artist is to happen first, then Zulaport Cutthroat, as it is laid out. Go on.',
    means: 'In which order your two abilities happen; the press takes the order as it lies.',
    table: pod({
      hand: ['Swamp'],
      battlefield: ['Swamp*4', 'Zulaport Cutthroat', 'Blood Artist', 'Llanowar Elves', 'Goblin Bombardment'],
    }),
    lead: {
      ...seat('OrderTriggers'),
      lines: [...activate('Goblin Bombardment', 0, 1), choose('Llanowar Elves')],
    },
    press: ['button Confirm*'],
  },
  {
    id: 'pay-or-they-draw',
    times: 8,
    size: '390x844',
    goal: 'Bo has Rhystic Study. You cast a spell and do not want Bo to draw a card for it.',
    means: 'Pay 1 mana, or Bo may draw a card; the press pays.',
    table: pod(
      { hand: ['Grizzly Bears', 'Craw Wurm'], battlefield: ['Forest*5'] },
      { 1: { battlefield: ['Island*5', 'Rhystic Study', 'Centaur Courser'] } },
    ),
    steps: ['hand Grizzly Bears', PAID],
    press: ['css [data-answer=yes]', 'button Pay*'],
  },
  {
    id: 'choose-a-mode',
    times: 3,
    size: '390x844',
    goal: 'You are casting Boros Charm. Use it to deal 4 damage.',
    means: 'Which of the three things the spell does; the press takes the 4 damage.',
    table: pod({ hand: ['Boros Charm', 'Plains'], battlefield: ['Mountain*2', 'Plains*2', 'Hill Giant'] }),
    steps: ['hand Boros Charm'],
    press: ['row 4 damage'],
  },
  {
    id: 'kicked-or-not',
    times: 1,
    size: '1400x900',
    goal: 'You are casting Burst Lightning. Pay more for it, so that it deals 4 damage.',
    means: 'With or without the extra cost; the press takes the dearer one.',
    table: pod({ hand: ['Burst Lightning', 'Mountain'], battlefield: ['Mountain*6'] }),
    steps: ['hand Burst Lightning'],
    press: ['row With kicker'],
  },
  {
    id: 'choose-x',
    times: 2,
    size: '390x844',
    goal: 'You are casting Blaze, which deals X damage. Make it 3.',
    means: 'How large X is; the press makes it 3.',
    table: pod({ hand: ['Blaze', 'Mountain'], battlefield: ['Mountain*6'] }),
    steps: ['hand Blaze'],
    press: ['button 3, total cost*'],
  },
  {
    id: 'sacrifice-for-it',
    times: 3,
    size: '1400x900',
    goal: 'You are casting Village Rites, which needs a sacrificed creature. Give up Llanowar Elves.',
    means: 'Which creature is sacrificed as a cost; the press gives up Llanowar Elves.',
    table: pod({ hand: ['Village Rites', 'Swamp'], battlefield: ['Swamp*3', 'Llanowar Elves', 'Craw Wurm'] }),
    steps: ['hand Village Rites'],
    press: ['card Llanowar Elves @0'],
  },
  {
    id: 'cast-commander',
    times: 2,
    size: '390x844',
    goal: 'Cast your commander, Giada, Font of Hope.',
    means: 'Your main phase; the press begins to cast the commander from the command zone.',
    table: pod(
      {
        hand: ['Plains', 'Serra Angel'],
        battlefield: ['Plains*4', 'Silvercoat Lion'],
        commanders: ['Giada, Font of Hope'],
      },
      { 2: { commanders: ['Sorin, Vampire Lord'] } },
    ),
    press: ['hand Giada'],
  },
  {
    id: 'use-an-ability',
    times: 5,
    size: '1400x900',
    goal: 'Put your Swiftfoot Boots on Centaur Courser.',
    means: 'Your main phase; the press opens or begins the equip ability of the Boots.',
    table: pod({
      hand: ['Forest', 'Craw Wurm'],
      battlefield: ['Forest*4', 'Swiftfoot Boots', 'Centaur Courser'],
    }),
    press: ['card Swiftfoot Boots @0'],
  },
  {
    id: 'planeswalker-line',
    times: 2,
    size: '390x844',
    goal: 'Use Garruk to make a 3/3 Beast.',
    means: "Which of Garruk's abilities to use; the press makes the Beast.",
    table: pod({ hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*4', 'Garruk Wildspeaker'] }),
    steps: ['card Garruk Wildspeaker @0'],
    press: ['row Beast'],
  },
  {
    id: 'whose-graveyard',
    times: 2,
    size: '1400x900',
    goal: "Look through the cards in Di's graveyard.",
    means: 'Your main phase; the press opens the graveyard of Di.',
    table: pod({ hand: ['Forest', 'Craw Wurm'], battlefield: ['Forest*4', 'Centaur Courser'] }),
    press: ['button Graveyard* @3'],
  },
  {
    id: 'pick-a-pile',
    times: 1,
    size: '390x844',
    goal: 'Your cards were split into two piles. Take the pile with Serra Angel in it.',
    means:
      'Which pile goes to your hand, the other to the graveyard; the press takes the one with Serra Angel.',
    table: pod({
      hand: ['Fact or Fiction'],
      battlefield: ['Island*4'],
      library: ['Serra Angel', 'Lightning Bolt', 'Island', 'Craw Wurm', 'Opt', 'Island*10'],
    }),
    across: {
      1: [{ on: 'ChooseCards', answer: ({ from }) => ({ ChooseCards: from.slice(0, 2) }) }],
    },
    steps: ['hand Fact or Fiction', PAID, 'button Bo*'],
    press: ['css [data-answer]:has-text("Serra Angel")'],
  },
  {
    id: 'which-opponent',
    times: 2,
    size: '1400x900',
    goal: 'You cast Fact or Fiction: it shows five cards and an opponent splits them into two piles for you. Let Cy do it.',
    means: 'Which opponent splits the cards; the press takes Cy.',
    table: pod({
      hand: ['Fact or Fiction'],
      battlefield: ['Island*4'],
      library: ['Serra Angel', 'Lightning Bolt', 'Island', 'Craw Wurm', 'Opt', 'Island*10'],
    }),
    steps: ['hand Fact or Fiction', PAID],
    press: ['button Cy*', 'player 2'],
  },
  {
    id: 'pick-a-color',
    times: 2,
    size: '390x844',
    goal: 'You tap Birds of Paradise for mana. You need red.',
    means: 'Which colour of mana it makes; the press adds red.',
    table: pod({ hand: ['Hill Giant'], battlefield: ['Birds of Paradise', 'Forest*3'] }),
    steps: ['card Birds of Paradise'],
    press: ['button Add red mana'],
  },
  {
    id: 'creature-type',
    times: 1,
    size: '1400x900',
    goal: 'Your Roaming Throne enters. Choose Elf for it.',
    means: 'Which creature type; the press chooses Elf.',
    table: pod({
      hand: ['Roaming Throne'],
      battlefield: ['Forest*4', 'Llanowar Elves*2', 'Centaur Courser'],
    }),
    steps: ['hand Roaming Throne', PAY],
    press: ['button Elf'],
  },
  {
    id: 'order-the-top',
    times: 1,
    size: '390x844',
    goal: 'You look at the top three cards of your library and put them back in any order. You want to draw Serra Angel first.',
    means: 'In which order the cards go back; the press puts Serra Angel first.',
    table: pod({
      hand: ['Ponder', 'Island'],
      battlefield: ['Island*2', 'Plains*3'],
      library: ['Island', 'Plains', 'Serra Angel', 'Island', 'Plains*10'],
    }),
    steps: ['hand Ponder', PAID],
    press: ['button Put Serra Angel first'],
  },
]
