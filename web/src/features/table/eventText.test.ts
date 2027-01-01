// Goal: every kind of log event, public and hidden, reads as one plain sentence with the right names, and the quiet ones (priority, mana, untaps) are marked minor; an attach event names the host it comes from when the caller knows it.
import { describe, expect, it } from 'vitest'
import type {
  AimWhy,
  ContinuousEffect,
  Event,
  EventView,
  HiddenEvent,
  LaterArrivals,
  RuleEffect,
  Snapshot,
  StateRule,
} from '@/protocol/generated'
import { describeEvent } from './eventText'
import { joinWords } from './nameWords'
import type { EventNames } from './eventText'
import type { HostRef } from '@/play/hosts'

const SEATS = ['Ana', 'Bo', 'Cy']
const CARDS: Record<number, string> = {
  1: 'Grizzly Bears',
  2: 'Hill Giant',
  3: 'Forest',
  4: 'Lightning Bolt',
  5: 'Serra Angel',
  6: 'Jace Beleren',
}
const names: EventNames = {
  seat: (seat) => SEATS[seat] ?? `Seat ${seat + 1}`,
  card: (id) => CARDS[id] ?? 'a card',
}

/** The name of every variant of a union whose members are strings or objects with one key. */
type VariantName<E> = E extends string ? E : E extends object ? keyof E : never

const PUBLIC: Record<VariantName<Event>, [Event, string]> = {
  OptionTaken: [{ OptionTaken: { player: 1, option: { Label: 'time' } } }, 'Bo chooses time'],
  FirstPlayerChosen: [{ FirstPlayerChosen: { player: 1 } }, 'Bo goes first'],
  CommanderColorChosen: [
    { CommanderColorChosen: { player: 1, object: 3, color: 'Blue' } },
    'Bo chooses blue for Forest',
  ],
  ColorsCircled: [
    { ColorsCircled: { player: 1, object: 3, colors: ['White', 'Blue'] } },
    'Bo circles white and blue on Forest',
  ],
  LibraryShuffled: [{ LibraryShuffled: { player: 0, order: [] } }, 'Ana shuffles their library'],
  R111GraveyardOrdered: [
    { R111GraveyardOrdered: { player: 1, order: [3, 4] } },
    'Bo reorders their graveyard',
  ],
  Ce8GraveTogether: [
    { Ce8GraveTogether: { player: 1, cards: [3, 4] } },
    "2 cards go to Bo's graveyard at the same time",
  ],
  AttractionDeckShuffled: [
    { AttractionDeckShuffled: { player: 0, order: [3, 4] } },
    'Ana shuffles their Attraction deck',
  ],
  RolledToVisit: [
    { RolledToVisit: { player: 1, result: 6, visited: [5, 6] } },
    'Bo rolls 6 to visit their Attractions: 2 are visited',
  ],
  MulliganPhaseBegan: ['MulliganPhaseBegan', 'The mulligan phase begins'],
  HandDealt: [{ HandDealt: { player: 0, cards: [1, 2, 3, 4, 5, 6, 3] } }, 'Ana is dealt 7 cards'],
  R115HandExiled: [
    { R115HandExiled: { player: 0, exiled: [1, 2, 3], drawn: [4, 5, 6] } },
    'Ana exiles their hand and draws 3 cards',
  ],
  MulliganDeclared: [{ MulliganDeclared: { player: 1 } }, 'Bo decides to mulligan'],
  MulliganTaken: [{ MulliganTaken: { player: 1, library_order: [] } }, 'Bo mulligans'],
  MulliganKept: [{ MulliganKept: { player: 0 } }, 'Ana keeps their hand'],
  OpeningCardsPlayed: [
    { OpeningCardsPlayed: { player: 0, cards: [] } },
    'Ana begins the game with no cards on the battlefield',
  ],
  CardsBottomed: [
    { CardsBottomed: { player: 0, cards: [1, 2] } },
    'Ana puts 2 cards on the bottom of their library',
  ],
  LibraryBottomed: [
    { LibraryBottomed: { player: 0, cards: [1, 2], random: false } },
    'Ana puts 2 cards on the bottom of their library',
  ],
  LibraryInserted: [
    { LibraryInserted: { player: 0, cards: [1], below: 2 } },
    'Ana puts 1 card beneath the top 2 cards of their library',
  ],
  ChosenAtRandom: [{ ChosenAtRandom: { cards: [3] } }, 'Forest is picked at random'],
  PlayersChosenAtRandom: [{ PlayersChosenAtRandom: { players: [1] } }, 'Bo is picked at random'],
  KindChosenAtRandom: [
    { KindChosenAtRandom: { object: 1, kind: { Other: 'flying' } } },
    'A flying counter is picked at random for Grizzly Bears',
  ],
  Entered: [
    { Entered: { object: 3, tapped: true, controller: 1 } },
    "Forest enters tapped under Bo's control",
  ],
  Attached: [{ Attached: { object: 3, to: 1 } }, 'Forest becomes attached to Grizzly Bears'],
  ChosenAsAttached: [
    { ChosenAsAttached: { object: 3, chosen: { Color: 'Red' } } },
    'Forest becomes attached, choosing red',
  ],
  R112Grouped: [{ R112Grouped: { object: 3 } }, 'Forest made players guess or group into piles'],
  R111ChoiceKept: [
    { R111ChoiceKept: { object: 3, chosen: { Name: 'Lightning Bolt' } } },
    'Forest keeps its choice, choosing Lightning Bolt',
  ],
  R110ChoseSecretly: [
    { R110ChoseSecretly: { object: 3, chosen: { Player: 1 } } },
    'For Forest, you secretly chose Bo',
  ],
  R110ChoiceRevealed: [
    { R110ChoiceRevealed: { object: 3, chosen: { Player: 1 } } },
    'Forest reveals its secret choice: Bo',
  ],
  AttachedToPlayer: [{ AttachedToPlayer: { object: 3, player: 1 } }, 'Forest enchants Bo'],
  Unattached: [{ Unattached: { object: 3 } }, 'Forest comes off'],
  Paired: [{ Paired: { object: 3, with: 1 } }, 'Forest is paired with Grizzly Bears'],
  Unpaired: [{ Unpaired: { object: 3, with: 1 } }, 'Forest is no longer paired with Grizzly Bears'],
  JoinedAttack: [{ JoinedAttack: { object: 3, target: { Player: 0 } } }, 'Forest enters attacking Ana'],
  AttackRedirected: [{ AttackRedirected: { object: 3, target: { Player: 0 } } }, 'Forest now attacks Ana'],
  RemovedFromCombat: [{ RemovedFromCombat: { object: 3 } }, 'Forest is removed from combat'],
  AttackersBlocked: [{ AttackersBlocked: { attackers: [3] } }, 'Forest becomes blocked'],
  R6400Unblocked: [{ R6400Unblocked: { attacker: 3 } }, 'Forest becomes unblocked'],
  R6400Blocks: [{ R6400Blocks: { blocker: 3, attacker: 1 } }, 'Forest blocks Grizzly Bears'],
  R115BlockMoved: [{ R115BlockMoved: { blocker: 3, to: 1 } }, 'Forest is blocking Grizzly Bears'],
  ManualAction: [
    { ManualAction: { player: 0, action: { Move: { object: 3, to: 'Graveyard' } } } },
    'Ana moves Forest to the graveyard (by hand)',
  ],
  Transformed: [{ Transformed: { object: 3, face: 1 } }, 'Forest transforms'],
  Flipped: [{ Flipped: { object: 3 } }, 'Forest flips'],
  Prepared: [{ Prepared: { object: 3 } }, 'Forest becomes prepared'],
  Unprepared: [{ Unprepared: { object: 3 } }, 'Forest is no longer prepared'],
  Suspected: [{ Suspected: { object: 3 } }, 'Forest becomes suspected'],
  Unsuspected: [{ Unsuspected: { object: 3 } }, 'Forest is no longer suspected'],
  Solved: [{ Solved: { object: 3 } }, 'Forest is solved'],
  Harnessed: [{ Harnessed: { object: 3 } }, 'Forest is harnessed'],
  BecameCopy: [
    { BecameCopy: { object: 3, of: { id: 5, counter: 0 } } },
    'Forest becomes a copy of Serra Angel',
  ],
  SpellCopied: [
    { SpellCopied: { object: 9, of: { id: 5, counter: 0 }, controller: 0 } },
    'Ana copies Serra Angel',
  ],
  AbilityCopied: [
    { AbilityCopied: { object: 9, of: { id: 5, counter: 0 }, controller: 0 } },
    'Ana copies the ability of Serra Angel',
  ],
  TargetsChanged: [
    { TargetsChanged: { object: { id: 5, counter: 0 }, controller: 0, added: [] } },
    'The targets of Serra Angel change',
  ],
  R112UntapTypeChosen: [
    { R112UntapTypeChosen: { player: 0, kind: 'Creature' } },
    'Ana untaps only creatures this step',
  ],
  R112XChanged: [
    { R112XChanged: { object: { id: 5, counter: 0 }, x: 4 } },
    'The value of X of Serra Angel becomes 4',
  ],
  CopyEnded: [{ CopyEnded: { object: 3 } }, 'Forest stops being a copy'],
  CardCopied: [{ CardCopied: { object: 9, of: { id: 5, counter: 0 }, owner: 0 } }, 'Ana copies Serra Angel'],
  CopyCeased: [{ CopyCeased: { object: 3 } }, 'Forest ceases to exist'],
  DayNightChanged: [{ DayNightChanged: { to: 'Night' } }, 'It becomes night'],
  MonarchChanged: [{ MonarchChanged: { player: 1 } }, 'Bo becomes the monarch'],
  EmblemCreated: [{ EmblemCreated: { object: 9, owner: 1 } }, 'Bo gets an emblem'],
  R6051EmblemEnded: [{ R6051EmblemEnded: { object: 9 } }, 'An emblem that lasted the turn ends'],
  Proliferated: [{ Proliferated: { player: 1 } }, 'Bo proliferates'],
  Learned: [{ Learned: { player: 1 } }, 'Bo learns'],
  EvidenceCollected: [{ EvidenceCollected: { player: 1 } }, 'Bo collects evidence'],
  Investigated: [{ Investigated: { player: 1 } }, 'Bo investigates'],
  Bent: [{ Bent: { player: 1, element: 'Earth' } }, 'Bo earthbends'],
  IgnoredEffect: [
    { IgnoredEffect: { player: 1, source: { id: 3, counter: 0 } } },
    'Bo pays to ignore the effect of Forest this turn',
  ],
  Discovered: [{ Discovered: { player: 1, value: 3, card: 3 } }, 'Bo discovers 3, finding Forest'],
  DreadManifested: [{ DreadManifested: { player: 0, card: null } }, 'Ana manifests dread'],
  GiftGiven: [{ GiftGiven: { player: 0, to: 1 } }, 'Ana gives Bo a gift'],
  R6401Mentored: [{ R6401Mentored: { player: 0, mentor: 5, mentored: 3 } }, 'Serra Angel mentors Forest'],
  UpkeepSettled: [
    { UpkeepSettled: { player: 1, object: 3, echo: false, paid: false } },
    "Bo doesn't pay the cumulative upkeep of Forest",
  ],
  Foraged: [{ Foraged: { player: 1 } }, 'Bo forages'],
  R115CountersPutBy: [{ R115CountersPutBy: { player: 1 } }, 'Bo puts the counters that follow'],
  DieRolled: [
    { DieRolled: { player: 1, sides: 20, result: 14, natural: 13 } },
    'Bo rolls a d20: 14 (rolled 13)',
  ],
  R6402DieChanged: [
    { R6402DieChanged: { player: 1, source: { id: 5, counter: 0 }, from: 4, to: 5 } },
    'Bo changes a die result from 4 to 5 with Serra Angel',
  ],
  R706DiceRerolled: [
    { R706DiceRerolled: { player: 1, source: { id: 5, counter: 0 }, from: [2] } },
    'Bo rerolls a 2 with Serra Angel',
  ],
  R706DieIgnored: [
    { R706DieIgnored: { roller: 1, chooser: 0, effect: 3, result: 6 } },
    'Ana has Bo ignore a roll of 6',
  ],
  R706VisitAsks: [{ R706VisitAsks: { player: 1 } }, 'Bo rolls to visit their Attractions'],
  R509PilesAssigned: [
    {
      R509PilesAssigned: {
        player: 1,
        piles: [
          [5, [7]],
          [6, []],
        ],
      },
    },
    "Bo's piles go to the attackers at random: 1 with creatures",
  ],
  CoinFlipped: [
    { CoinFlipped: { player: 1, won: true, call: 'Tails', side: 'Tails' } },
    'Bo calls tails, the coin comes up tails: Bo wins the flip',
  ],
  ManualRolled: [
    { ManualRolled: { player: 1, kind: { Die: { sides: 20 } }, result: 14 } },
    'Bo rolls a d20: 14',
  ],
  Clashed: [{ Clashed: { player: 1, opponent: 2, won: false } }, 'Bo loses a clash with Cy'],
  VotesFinished: [
    {
      VotesFinished: {
        ballots: [
          [1, 0],
          [2, 1],
        ],
      },
    },
    'The players finish voting',
  ],
  CitysBlessingGained: [{ CitysBlessingGained: { player: 1 } }, "Bo gets the city's blessing"],
  EnduringStoryGained: [{ EnduringStoryGained: { player: 1 } }, 'Bo gets an enduring story'],
  RadiationBegan: [
    { RadiationBegan: { player: 1, object: 90 } },
    "Radiation will mill Bo's cards at their main phases",
  ],
  Ce8WorldsTogether: [
    { Ce8WorldsTogether: { objects: [3, 5] } },
    'Forest, Serra Angel become world permanents at the same time',
  ],
  SpeedChanged: [{ SpeedChanged: { player: 1, speed: 2 } }, "Bo's speed becomes 2"],
  RingTempted: [
    { RingTempted: { player: 1, level: 2, bearer: 3 } },
    'The Ring tempts Bo (level 2) and chooses Forest as their Ring-bearer',
  ],
  RingBearerLost: [{ RingBearerLost: { player: 1 } }, 'Bo loses their Ring-bearer'],
  Ventured: [
    {
      Ventured: {
        player: 1,
        object: 9,
        dungeon: 'Lost Mine of Phandelver',
        room: 0,
        room_name: 'Cave Entrance',
      },
    },
    'Bo ventures into Cave Entrance (Lost Mine of Phandelver)',
  ],
  DungeonCompleted: [{ DungeonCompleted: { player: 1, object: 9 } }, 'Bo completes a dungeon'],
  InitiativeTaken: [{ InitiativeTaken: { player: 1, object: 9 } }, 'Bo takes the initiative'],
  Explored: [{ Explored: { object: 3, player: 1 } }, 'Forest explores'],
  Connived: [{ Connived: { object: 3, player: 1 } }, 'Forest connives'],
  Exerted: [{ Exerted: { object: 3, player: 1 } }, 'Forest is exerted'],
  ExertEnded: [{ ExertEnded: { object: 3, player: 1 } }, 'Forest is no longer exerted'],
  Amassed: [{ Amassed: { object: 3, player: 1 } }, 'Bo amasses'],
  PrizeClaimed: [{ PrizeClaimed: { player: 1, attraction: 3 } }, 'Bo claims the prize of Forest'],
  StickerSheetsChosen: [
    { StickerSheetsChosen: { player: 0, sheets: [0, 2, 4] } },
    'Ana plays with 3 sticker sheets',
  ],
  StickerPut: [{ StickerPut: { player: 1, object: 3, sheet: 0, sticker: 2 } }, 'Bo puts a sticker on Forest'],
  Monstrous: [{ Monstrous: { object: 3, player: 1 } }, 'Forest becomes monstrous'],
  Devoured: [{ Devoured: { object: 3, count: 2 } }, 'Forest devours 2'],
  Renowned: [{ Renowned: { object: 3, player: 1 } }, 'Forest becomes renowned'],
  Enlisted: [{ Enlisted: { object: 3, enlisted: 1, player: 1 } }, 'Forest enlists Grizzly Bears'],
  Exploited: [{ Exploited: { object: 3, sacrificed: 1, player: 1 } }, 'Forest exploits Grizzly Bears'],
  Fought: [{ Fought: { object: 3, other: 1 } }, 'Forest fights Grizzly Bears'],
  Crewed: [
    { Crewed: { object: 3, player: 1, creatures: [1, 2] } },
    'Forest is crewed by Grizzly Bears and Hill Giant',
  ],
  TurnedFaceUp: [{ TurnedFaceUp: { object: 3, player: 1 } }, 'Bo turns Forest face up'],
  TurnedFaceDown: [{ TurnedFaceDown: { object: 3, player: 1 } }, 'Bo turns Forest face down'],
  R6008Listed: [
    { R6008Listed: { object: 4, noted: 'Lightning Bolt' } },
    'Lightning Bolt lies face down as the creature an effect lists, noting the name Lightning Bolt',
  ],
  R406TurnedUp: [{ R406TurnedUp: { object: 3 } }, 'Forest is turned face up in exile'],
  R707Kept: [{ R707Kept: { object: 3, controller: 1 } }, 'Forest waits in exile as the spell it was'],
  R707PutBack: [
    { R707PutBack: { object: 3, player: 1 } },
    'Bo puts Forest back onto the stack as the spell it was',
  ],
  FaceDownLooked: [{ FaceDownLooked: { object: 3, player: 1 } }, 'Bo looks at Forest'],
  FirstDrawRevealed: [
    { FirstDrawRevealed: { player: 1, card: 3, sources: [1] } },
    'Bo reveals Forest as the first card they drew this turn',
  ],
  DoorUnlocked: [{ DoorUnlocked: { object: 3, door: 1, player: 1 } }, 'Bo unlocks a door of Forest'],
  DoorLocked: [{ DoorLocked: { object: 3, door: 1, player: 1 } }, 'Bo locks a door of Forest'],
  Mutated: [{ Mutated: { object: 3, spell: 9, over: true, player: 1 } }, 'Bo mutates a creature over Forest'],
  Melded: [
    { Melded: { object: 3, with: 1, name: 'Brisela, Voice of Nightmares' } },
    'Forest and Grizzly Bears meld into Brisela, Voice of Nightmares',
  ],
  CardParted: [
    { CardParted: { permanent: 3, card: 1, to: { Command: 1 } } },
    "Grizzly Bears goes to Bo's command zone apart from Forest",
  ],
  Adapted: [{ Adapted: { object: 3, player: 1 } }, 'Forest adapts'],
  ClassLevelGained: [{ ClassLevelGained: { object: 3, player: 1, level: 2 } }, 'Forest becomes level 2'],
  Bolstered: [{ Bolstered: { object: 3, player: 1 } }, 'Bo bolsters'],
  CommanderStayed: [{ CommanderStayed: { object: 3 } }, 'Forest stays out of the command zone'],
  CompanionRevealed: [{ CompanionRevealed: { player: 1 } }, 'Bo reveals a companion'],
  CompanionBrought: [{ CompanionBrought: { player: 1, object: 3 } }, 'Bo puts a companion into their hand'],
  MulliganPhaseEnded: ['MulliganPhaseEnded', 'The mulligan phase ends'],
  P170aSectorsLost: ['P170aSectorsLost', 'The sectors are lost: no space sculptor is left'],
  P170aSectorsAssigned: [
    {
      P170aSectorsAssigned: {
        player: 1,
        sectors: [
          [3, 'Alpha'],
          [3, 'Gamma'],
        ],
      },
    },
    'Bo assigns sectors: Forest to alpha, Forest to gamma',
  ],
  P170bContraptionDeckShuffled: [
    { P170bContraptionDeckShuffled: { player: 1, order: [3] } },
    'Bo shuffles their Contraption deck',
  ],
  P170bAssembled: [
    { P170bAssembled: { player: 1, contraption: 3, sprocket: 2 } },
    'Bo assembles Forest on sprocket 2',
  ],
  P170bSprocketMoved: [
    { P170bSprocketMoved: { player: 1, sprocket: 3 } },
    'Bo moves their sprocket marker to sprocket 3',
  ],
  P170bCranked: [{ P170bCranked: { player: 1, sprocket: 1, contraptions: [3] } }, 'Bo cranks Forest'],
  P170bReassembled: [
    { P170bReassembled: { player: 1, moved: [3, 2] } },
    'Bo reassembles Forest onto sprocket 2',
  ],
  TurnBegan: [{ TurnBegan: { number: 3, active: 1 } }, "Turn 3 begins: Bo's turn"],
  ExtraTurnAdded: [{ ExtraTurnAdded: { player: 1 } }, 'Bo takes an extra turn after this one'],
  ExtraTurnSkipped: [{ ExtraTurnSkipped: { player: 1 } }, 'Bo skips an extra turn'],
  PlayerControlGained: [
    { PlayerControlGained: { player: 1, by: 0, extra_turn: true } },
    'Ana will control Bo during their next turn, then takes an extra turn',
  ],
  GameRestarted: [{ GameRestarted: { by: 0, kept: [3] } }, 'Ana restarts the game, keeping Forest in exile'],
  SpellControlGained: [{ SpellControlGained: { object: 3, player: 1 } }, 'Bo gains control of Forest'],
  PhasesAdded: [
    { PhasesAdded: { steps: ['BeginCombat', 'Main2'] } },
    '2 additional phase(s) follow this phase',
  ],
  StepAdded: [{ StepAdded: { step: 'Upkeep' } }, 'An additional upkeep follows this step'],
  StepBegan: [{ StepBegan: { step: 'DeclareAttackers' } }, 'Declare attackers begins'],
  NothingToDo: [{ NothingToDo: { player: 0, kind: 'Attack' } }, 'Ana has no possible attackers'],
  PilesReopened: [{ PilesReopened: { player: 1, stand: 0 } }, 'Bo makes a pile again'],
  AnnouncementRewound: [
    { AnnouncementRewound: { player: 0, object: 3, reason: 'Mana' } },
    'Ana cannot play Forest: not enough mana',
  ],
  PriorityGranted: [{ PriorityGranted: { player: 0 } }, 'Ana receives priority'],
  PriorityPassed: [{ PriorityPassed: { player: 1 } }, 'Bo passes priority'],
  LandPlayed: [{ LandPlayed: { player: 0, object: 3 } }, 'Ana plays Forest'],
  TookBack: [{ TookBack: { player: 0, kind: 'Cast', name: 'Shock' } }, 'Ana took back casting Shock'],
  WentBack: [{ WentBack: { player: 1, step: 'End', active: 0 } }, "Bo went back to Ana's end step"],
  LoopRepeated: [
    {
      LoopRepeated: {
        player: 0,
        cards: ['Kiki-Jiki, Mirror Breaker', 'Pestermite'],
        iterations: 50,
        total: { tokens: [{ controller: 0, name: 'Pestermite', count: 50 }] },
        events: 1200,
      },
    },
    'Kiki-Jiki, Mirror Breaker and Pestermite loop repeated 50 times by Ana: +50 Pestermite tokens for Ana',
  ],
  LoopDrawn: [
    { LoopDrawn: { cards: ['Polyraptor', 'Aether Flash'] } },
    'Polyraptor and Aether Flash would loop forever with no one able to stop it: the game is a draw',
  ],
  LoopOffered: [
    {
      LoopOffered: {
        player: 0,
        options: {
          cards: ['Kiki-Jiki, Mirror Breaker', 'Pestermite'],
          per_iteration: {},
          mandatory: false,
          bounded: false,
          max: 10000,
          asked: 0,
          can_draw: false,
        },
        cycle: { start: 7, answers: [] },
      },
    },
    'Ana is asked how many times to repeat the loop',
  ],
  LoopStopped: [{ LoopStopped: { player: 1 } }, 'Bo plays on by hand instead of repeating the loop'],
  SpellCast: [{ SpellCast: { player: 1, object: 4 } }, 'Bo casts Lightning Bolt'],
  SpellPaid: [{ SpellPaid: { object: 4, words: ['kicked'] } }, 'Lightning Bolt was cast, kicked'],
  SpellResolved: [{ SpellResolved: { object: 4 } }, 'Lightning Bolt resolves'],
  PermanentTapped: [{ PermanentTapped: { object: 3 } }, 'Forest becomes tapped'],
  PermanentUntapped: [{ PermanentUntapped: { object: 3 } }, 'Forest becomes untapped'],
  PermanentPhasedOut: [{ PermanentPhasedOut: { object: 3, controller: 0 } }, 'Forest phases out'],
  PermanentPhasedIn: [{ PermanentPhasedIn: { object: 3 } }, 'Forest phases in'],
  ManaAbilityActivated: [
    { ManaAbilityActivated: { player: 0, source: { id: 3, counter: 0 } } },
    'Ana activates a mana ability of Forest',
  ],
  ManaUndone: [{ ManaUndone: { player: 0, source: 3 } }, 'Ana untaps Forest and takes its mana back'],
  ManaAdded: [{ ManaAdded: { player: 0, mana: 'Green', source: 3 } }, 'Ana adds {G} from Forest'],
  ManaSpent: [{ ManaSpent: { player: 0, mana: ['Green', 'Red', 'Colorless'] } }, 'Ana spends {G}{R}{C}'],
  ManaPoolEmptied: [{ ManaPoolEmptied: { player: 0 } }, "Ana's mana pool empties"],
  ManaBurned: [{ ManaBurned: { player: 0, amount: 3 } }, "Ana's unspent mana burns"],
  LibraryRefilled: [
    { LibraryRefilled: { player: 0, order: [] } },
    'Ana shuffles their graveyard into their library',
  ],
  LifePaid: [{ LifePaid: { player: 1, amount: 4 } }, 'Bo pays 4 life'],
  CardDrawn: [{ CardDrawn: { player: 0, object: 3 } }, 'Ana draws Forest'],
  DrewFromEmptyLibrary: [{ DrewFromEmptyLibrary: { player: 1 } }, 'Bo tries to draw from an empty library'],
  FailedDrawsChecked: [{ FailedDrawsChecked: { player: 1 } }, 'The failed draws of Bo have been looked at'],
  R109DrawReplaced: [{ R109DrawReplaced: { player: 1 } }, 'A draw of Bo is replaced'],
  CardDiscarded: [{ CardDiscarded: { player: 0, object: 2 } }, 'Ana discards Hill Giant'],
  Cycled: [{ Cycled: { player: 0, object: 2 } }, 'Ana cycles Hill Giant'],
  AttackersDeclared: [
    {
      AttackersDeclared: {
        player: 1,
        attackers: [
          [1, { Player: 0 }],
          [2, { Player: 0 }],
        ],
      },
    },
    'Bo attacks Ana with Grizzly Bears and Hill Giant',
  ],
  AttackersChosen: [
    { AttackersChosen: { player: 1, attackers: [[1, { Player: 0 }]] } },
    'Bo chooses to attack Ana with Grizzly Bears',
  ],
  R5081AttackersChosen: [
    { R5081AttackersChosen: { chooser: 0, attackers: [1, 2] } },
    'Ana chooses Grizzly Bears and Hill Giant to attack',
  ],
  AttackChoicesRefused: [
    { AttackChoicesRefused: { reason: 'a creature can’t attack alone' } },
    "The team's attack is refused (a creature can’t attack alone); each player chooses again",
  ],
  FocusShifted: [
    { FocusShifted: { player: 2, eyed: 0, instead: 1, why: 'Unreachable' } },
    "Cy attacks Bo instead of Ana: Ana can't be attacked",
  ],
  BandFormed: [
    { BandFormed: { player: 1, attackers: [1, 2] } },
    'Bo bands Grizzly Bears and Hill Giant together',
  ],
  BlockersDeclared: [
    { BlockersDeclared: { player: 0, blocks: [[2, 1]] } },
    'Ana blocks Grizzly Bears with Hill Giant',
  ],
  DamageAssigned: [
    {
      DamageAssigned: {
        attacker: 5,
        assignment: [
          [1, 3],
          [2, 2],
        ],
      },
    },
    'Serra Angel assigns 3 to Grizzly Bears and 2 to Hill Giant',
  ],
  DamageDealt: [
    { DamageDealt: { source: 4, target: { Player: 1 }, amount: 3 } },
    'Lightning Bolt deals 3 damage to Bo',
  ],
  CombatEnded: ['CombatEnded', 'Combat ends'],
  DamageCleared: ['DamageCleared', 'Damage wears off'],
  EffectCreated: [
    {
      EffectCreated: {
        effect: effect(objects(1), { ModifyPowerToughness: { power: 2, toughness: -1 } }, 'UntilEndOfTurn'),
      },
    },
    'Grizzly Bears gets +2/-1 until end of turn',
  ],
  EffectExpired: [{ EffectExpired: { id: 1 } }, 'An effect ends'],
  RuleCreated: [
    { RuleCreated: { effect: ruleEffect({ CantGainLife: [0, 1] }, 'UntilEndOfTurn') } },
    "Ana and Bo can't gain life until end of turn",
  ],
  RuleExpired: [{ RuleExpired: { id: 1 } }, 'A rule change ends'],
  Regenerated: [{ Regenerated: { object: 1 } }, 'Grizzly Bears regenerates'],
  DamageRemoved: [{ DamageRemoved: { object: 1 } }, 'Grizzly Bears has all its damage removed'],
  ShieldUsed: [{ ShieldUsed: { id: 2, left: 3 } }, 'A prevention shield has 3 left'],
  DamagePrevented: [
    { DamagePrevented: { source: 4, target: { Player: 1 }, amount: 3 } },
    '3 damage Lightning Bolt would deal to Bo is prevented',
  ],
  CreatureDied: [{ CreatureDied: { object: 1, cause: 'LethalDamage' } }, 'Grizzly Bears dies'],
  PlayerLost: [{ PlayerLost: { player: 1, reason: 'ZeroLife' } }, 'Bo ran out of life'],
  BecameSpirit: [{ BecameSpirit: { player: 1, emblem: 9 } }, 'Bo fell and rises as a Spirit'],
  SpiritRevived: [{ SpiritRevived: { player: 1, life: 10 } }, 'Bo returns to life with 10 life'],
  PhaseBegan: [{ PhaseBegan: { player: 1, emblem: 9 } }, 'Bo enters a card'],
  SchemeSetInMotion: [{ SchemeSetInMotion: { player: 1, emblem: 9 } }, 'Bo sets a card in motion'],
  ObjectLeftGame: [{ ObjectLeftGame: { object: 2 } }, 'Hill Giant leaves the game'],
  GameEnded: [{ GameEnded: { result: { Winner: 0 } } }, 'Ana wins the game'],
  AbilityPutOnStack: [
    {
      AbilityPutOnStack: {
        object: 90,
        source: { id: 5, counter: 0 },
        snapshot: snapshotOf(5),
        ability: 0,
        controller: 1,
      },
    },
    "Serra Angel's ability goes on the stack",
  ],
  AbilityActivated: [
    { AbilityActivated: { player: 1, source: { id: 5, counter: 0 }, ability: 0 } },
    'Bo activates Serra Angel',
  ],
  AbilityTriggered: [
    {
      AbilityTriggered: {
        source: { id: 6, counter: 0 },
        ability: 1,
        controller: 0,
        cause: { subjects: [], snapshots: [] },
        snapshot: snapshotOf(6),
      },
    },
    "Jace Beleren's ability triggers",
  ],
  TriggersOrdered: [
    { TriggersOrdered: { player: 1, order: [1, 0] } },
    'Bo puts their triggered abilities in order',
  ],
  TriggerRemoved: [
    {
      TriggerRemoved: { source: { id: 6, counter: 0 }, ability: 1, cause: { subjects: [], snapshots: [] } },
    },
    'A triggered ability of Jace Beleren is removed',
  ],
  DelayedTriggerCreated: [
    {
      DelayedTriggerCreated: {
        id: 0,
        source: { id: 6, counter: 0 },
        snapshot: snapshotOf(6),
        controller: 0,
        ability: 0,
        when: null,
        once: true,
        this_turn: false,
        effects: [],
        bindings: [],
      },
    },
    'A delayed ability of Jace Beleren is set up',
  ],
  DelayedTriggerExpired: [{ DelayedTriggerExpired: { id: 0 } }, 'A delayed ability ends without triggering'],
  ResolutionBegan: [{ ResolutionBegan: { object: 4 } }, 'Lightning Bolt resolves'],
  ChoiceMade: [
    { ChoiceMade: { player: 0, choice: { Cards: [1, 2] } } },
    'Ana chooses Grizzly Bears and Hill Giant',
  ],
  StepDone: [{ StepDone: { position: [1], bound: [], snapshots: [] } }, 'A step of the resolution is done'],
  R115Continued: [
    {
      R115Continued: {
        source: { id: 3, counter: 0 },
        controller: 0,
        effects: [],
        position: [1],
        bound: [],
        snapshots: [],
      },
    },
    'A replacement goes on as part of the resolution',
  ],
  Remembered: [
    {
      Remembered: {
        source: { id: 3, counter: 0 },
        slot: 'exiled',
        objects: [{ id: 1, counter: 1 }],
        values: [],
        replace: false,
      },
    },
    'A source remembers objects',
  ],
  ResolutionEnded: [
    { ResolutionEnded: { object: 4, outcome: 'Resolved' } },
    'Lightning Bolt finishes resolving',
  ],
  ConditionsFailed: [
    { ConditionsFailed: { object: 4, conditions: ['you control a Wizard'] } },
    'Lightning Bolt does nothing: it is not true that you control a Wizard',
  ],
  AbilityLeftToTable: [
    { AbilityLeftToTable: { source: { id: 6, counter: 0 }, controller: 0, text: 'Draw a card.' } },
    "Jace Beleren's ability could not be run by the game: apply its text by hand",
  ],
  ByHandDue: [
    {
      ByHandDue: { source: { id: 6, counter: 0 }, controller: 0, text: 'Whenever a creature dies, juggle.' },
    },
    'Jace Beleren has a line to apply by hand now: “Whenever a creature dies, juggle.”',
  ],
  ZoneChanged: [
    { ZoneChanged: { object: 1, from: 'Battlefield', to: { Graveyard: 0 }, cause: 'Destroyed' } },
    'Grizzly Bears is destroyed',
  ],
  LifeGained: [{ LifeGained: { player: 0, amount: 3 } }, 'Ana gains 3 life'],
  LifeLost: [{ LifeLost: { player: 1, amount: 2 } }, 'Bo loses 2 life'],
  CountersChanged: [
    { CountersChanged: { on: { Object: { id: 1, counter: 0 } }, counter: '+1/+1', delta: 2 } },
    'Grizzly Bears gets 2 +1/+1 counters',
  ],
  TokenCreated: [
    { TokenCreated: { object: 91, controller: 2, name: 'Treasure' } },
    'Cy creates a Treasure token',
  ],
  CardConjured: [
    { CardConjured: { object: 92, owner: 1, zone: { Hand: 1 }, name: 'Lightning Bolt' } },
    "Bo conjures Lightning Bolt into Bo's hand",
  ],
  Sought: [{ Sought: { player: 1, count: 2 } }, 'Bo seeks 2 cards'],
  LibraryLooked: [
    { LibraryLooked: { player: 0, cards: [1, 2, 3] } },
    'Ana looks at 3 cards of their library',
  ],
  HandLooked: [
    { HandLooked: { player: 0, of: 1, cards: [1, 2] } },
    "Ana looks at Bo's hand: Grizzly Bears and Hill Giant",
  ],
  CardsFound: [{ CardsFound: { player: 1, zone: { Library: 1 }, cards: [3] } }, 'Bo finds 1 card'],
  Scried: [{ Scried: { player: 0, top: [1], bottom: [2, 3] } }, 'Ana scries 3'],
  Surveilled: [{ Surveilled: { player: 0, top: [1], graveyard: [2, 3] } }, 'Ana surveils 3'],
  Revealed: [{ Revealed: { player: 0, cards: [1, 2] } }, 'Ana reveals Grizzly Bears and Hill Giant'],
}

/** The ways the pipeline's events that need more than one sentence differ, each next to its text. */
const MORE: [Event, string][] = [
  [
    { ExtraTurnAdded: { player: 1, no_power_up: true } },
    "Bo takes an extra turn after this one, during which power-up abilities can't be activated",
  ],
  [
    { PermanentPhasedOut: { object: 3, controller: 0, until: { id: 4, counter: 0 }, tapped: true } },
    'Forest phases out until Lightning Bolt leaves the battlefield',
  ],
  [{ Mutated: { object: 3, spell: 9, over: false, player: 1 } }, 'Bo mutates a creature under Forest'],
  [
    { ResolutionEnded: { object: 4, outcome: 'Fizzled' } },
    'Lightning Bolt does nothing: its targets are gone',
  ],
  [{ ResolutionEnded: { object: 4, outcome: 'Countered' } }, 'Lightning Bolt is countered'],
  [
    { ResolutionEnded: { object: 4, outcome: 'Lapsed' } },
    'Lightning Bolt does nothing: its condition is no longer true',
  ],
  [{ ConditionsFailed: { object: 4 } }, 'Lightning Bolt does nothing: none of its conditions holds'],
  [
    { ConditionsFailed: { object: 4, conditions: ['you control a Wizard', 'it is your turn'] } },
    'Lightning Bolt does nothing: none of these is true: you control a Wizard; it is your turn',
  ],
  [
    { ZoneChanged: { object: 1, from: 'Battlefield', to: { Graveyard: 0 }, cause: 'Sacrificed' } },
    'Grizzly Bears is sacrificed',
  ],
  [
    { ZoneChanged: { object: 3, from: { Library: 0 }, to: { Hand: 0 }, cause: 'Moved' } },
    "Forest goes to Ana's hand",
  ],
  [
    { ZoneChanged: { object: 1, from: { Library: 1 }, to: { Graveyard: 1 }, cause: 'Milled' } },
    'Bo mills Grizzly Bears',
  ],
  [{ ZoneChanged: { object: 3, from: 'Battlefield', to: 'Exile', cause: 'Moved' } }, 'Forest goes to exile'],
  [{ ZoneChanged: { object: 3, from: { Hand: 0 }, to: 'Exile', cause: 'Foretold' } }, 'Forest is foretold'],
  [{ ZoneChanged: { object: 3, from: { Hand: 0 }, to: 'Exile', cause: 'Plotted' } }, 'Forest is plotted'],
  [
    { ZoneChanged: { object: 3, from: { Library: 0 }, to: 'Battlefield', cause: { Manifested: { by: 0 } } } },
    'Forest is manifested',
  ],
  [
    { ZoneChanged: { object: 3, from: { Library: 1 }, to: 'Battlefield', cause: { Cloaked: { by: 0 } } } },
    'Forest is cloaked',
  ],
  [{ ConditionsFailed: { object: 4 } }, 'Lightning Bolt does nothing: none of its conditions holds'],
  [
    { ConditionsFailed: { object: 4, conditions: ['you control a Wizard', 'it is your turn'] } },
    'Lightning Bolt does nothing: none of these is true: you control a Wizard; it is your turn',
  ],
  [
    {
      ZoneChanged: {
        object: 3,
        from: { Graveyard: 0 },
        to: 'Battlefield',
        cause: { PutFaceDown: { by: 0 } },
      },
    },
    'Forest is put onto the battlefield face down',
  ],
  [
    {
      ZoneChanged: {
        object: 3,
        from: { Graveyard: 0 },
        to: 'Exile',
        cause: { Haunting: { of: { id: 9, counter: 1 } } },
      },
    },
    'Forest is exiled haunting a creature',
  ],
  [
    {
      ZoneChanged: {
        object: 3,
        from: { Library: 0 },
        to: 'Exile',
        cause: { Hideaway: { by: { id: 9, counter: 1 } } },
      },
    },
    'Forest is exiled face down',
  ],
  [
    {
      ZoneChanged: {
        object: 3,
        from: { Library: 0 },
        to: 'Exile',
        cause: { Sealed: { by: { id: 9, counter: 1 } } },
      },
    },
    'Forest is exiled face down',
  ],
  [
    {
      ZoneChanged: {
        object: 3,
        from: 'Battlefield',
        to: 'Exile',
        cause: { ExiledUntil: { by: { id: 9, counter: 1 } } },
      },
    },
    'Forest is exiled for a while',
  ],
  [
    { ZoneChanged: { object: 3, from: 'Stack', to: 'Battlefield', cause: 'Moved' } },
    'Forest enters the battlefield',
  ],
  [{ ChoiceMade: { player: 1, choice: { Cards: [] } } }, 'Bo chooses nothing'],
  [{ ChoiceMade: { player: 1, choice: { Number: 3 } } }, 'Bo chooses 3'],
  [{ ChoiceMade: { player: 1, choice: { YesNo: true } } }, 'Bo answers yes'],
  [{ OptionTaken: { player: 1, option: { Label: 'Counters on seat 1' } } }, 'Bo chooses “Counters on Ana”'],
  [{ ChoiceMade: { player: 1, choice: { YesNo: false } } }, 'Bo answers no'],
  [{ ChoiceMade: { player: 1, choice: { Vote: 1 } } }, 'Bo chooses in secret'],
  [{ ChoiceMade: { player: 1, choice: { SecretNumber: 4 } } }, 'Bo secretly chooses 4'],
  [
    {
      ChoiceMade: {
        player: 1,
        choice: {
          Counters: [
            { on: 10, counter: '+1/+1', count: 2 },
            { on: 10, counter: 'charge', count: 1 },
          ],
        },
      },
    },
    'Bo chooses 2 +1/+1 counters from a card and 1 charge counter from a card to remove',
  ],
  [
    {
      ChoiceMade: {
        player: 1,
        choice: {
          Division: [
            [{ Player: 0 }, 120],
            [{ Player: 1 }, 0],
            [{ Object: { id: 3, counter: 0 } }, 80],
          ],
        },
      },
    },
    'Bo sends the tokens: 120 at Ana and 80 at Forest',
  ],
  [{ ChoiceMade: { player: 1, choice: { Order: [1, 2] } } }, 'Bo puts 2 cards in order'],
  [{ ChoiceMade: { player: 1, choice: { Option: 0 } } }, 'Bo chooses option 1'],
  [
    { CoinFlipped: { player: 1, won: false, call: 'Tails', side: 'Heads', coins: ['Heads', 'Heads'] } },
    'Bo calls tails and flips two coins: heads and heads; Bo keeps heads and loses the flip',
  ],
  [
    { CoinFlipped: { player: 1, won: false, call: 'Heads', side: 'Tails', uncalled: true } },
    'Bo flips a coin: tails',
  ],
  [
    {
      CoinFlipped: {
        player: 1,
        won: true,
        call: 'Heads',
        side: 'Heads',
        coins: ['Tails', 'Heads'],
        uncalled: true,
      },
    },
    'Bo flips two coins: tails and heads; Bo keeps heads',
  ],
  [
    {
      CoinFlipped: {
        player: 1,
        won: true,
        call: 'Heads',
        side: 'Heads',
        coins: ['Tails', 'Heads', 'Tails', 'Tails'],
      },
    },
    'Bo calls heads and flips four coins: tails, heads, tails and tails; Bo keeps heads and wins the flip',
  ],
  [{ ChoiceMade: { player: 1, choice: { Replacement: 1 } } }, 'Bo chooses which effect applies first'],
  [{ CountersChanged: { on: { Player: 1 }, counter: 'poison', delta: -1 } }, 'Bo loses a poison counter'],
  [{ CountersChanged: { on: { Player: 1 }, counter: 'poison', delta: 3 } }, 'Bo gets 3 poison counters'],
  [
    { CountersChanged: { on: { Player: 0 }, counter: { Other: 'energy' }, delta: 2 } },
    'Ana gets 2 energy counters',
  ],
  [
    { CountersChanged: { on: { Object: { id: 1, counter: 0 } }, counter: '-1/-1', delta: 1 } },
    'Grizzly Bears gets a -1/-1 counter',
  ],
  [
    { CountersChanged: { on: { Object: { id: 1, counter: 0 } }, counter: '+1/+1', delta: -2 } },
    'Grizzly Bears loses 2 +1/+1 counters',
  ],
  [
    { CountersChanged: { on: { Object: { id: 1, counter: 1 } }, counter: 'loyalty', delta: 3 } },
    'Grizzly Bears gets 3 loyalty counters',
  ],
  [
    { CountersChanged: { on: { Object: { id: 1, counter: 1 } }, counter: 'loyalty', delta: -1 } },
    'Grizzly Bears loses a loyalty counter',
  ],
  ...(
    [
      ['Unnamed', ''],
      ['ZeroLoyalty', ' (0 loyalty)'],
      ['LegendRule', ' (legend rule)'],
      ['UnattachedAura', ', attached to nothing'],
      ['ZeroDefense', ' (0 defense)'],
      ['ExtraRole', ' (a newer Role)'],
      ['WorldRule', ' (a newer world)'],
      [{ Died: 'ZeroToughness' }, ' (0 toughness)'],
      [{ Died: 'LethalDamage' }, ' (lethal damage)'],
      [{ Died: 'Deathtouch' }, ' (deathtouch)'],
    ] satisfies [StateRule, string][]
  ).map(([rule, why]): [Event, string] => [
    { ZoneChanged: { object: 1, from: 'Battlefield', to: { Graveyard: 0 }, cause: { StateBased: rule } } },
    `Grizzly Bears goes to the graveyard${why}`,
  ]),
  [
    {
      ZoneChanged: {
        object: 1,
        from: 'Battlefield',
        to: 'Exile',
        cause: { StateBased: { Died: 'LethalDamage' } },
      },
    },
    'Grizzly Bears goes to exile (lethal damage)',
  ],
]

function snapshotOf(id: number): Snapshot {
  return {
    id,
    counter: 0,
    controller: 0,
    owner: 0,
    zone: 'Battlefield',
    characteristics: { types: 4, colors: 0, power: 1, toughness: 1, abilities: [] },
    counters: [],
    attachments: [],
  }
}

const HIDDEN: Record<VariantName<HiddenEvent>, [HiddenEvent, string]> = {
  CardDrawn: [{ CardDrawn: { player: 1 } }, 'Bo draws a card'],
  CardConjured: [{ CardConjured: { player: 1 } }, 'Bo conjures a card'],
  AnnouncementRewound: [{ AnnouncementRewound: { player: 1 } }, 'Bo could not finish a play'],
  LoopOffered: [{ LoopOffered: { player: 1 } }, 'Bo is asked how many times to repeat the loop'],
  HandDealt: [{ HandDealt: { player: 1, count: 7 } }, 'Bo is dealt 7 cards'],
  R115HandExiled: [
    { R115HandExiled: { player: 1, exiled: [1, 2], count: 2 } },
    'Bo exiles their hand and draws 2 cards',
  ],
  LibraryShuffled: [{ LibraryShuffled: { player: 1 } }, 'Bo shuffles their library'],
  AttractionDeckShuffled: [{ AttractionDeckShuffled: { player: 1 } }, 'Bo shuffles their Attraction deck'],
  P170bContraptionDeckShuffled: [
    { P170bContraptionDeckShuffled: { player: 1 } },
    'Bo shuffles their Contraption deck',
  ],
  LibraryRefilled: [
    { LibraryRefilled: { player: 1, count: 5 } },
    'Bo shuffles their graveyard into their library',
  ],
  MulliganTaken: [{ MulliganTaken: { player: 1 } }, 'Bo mulligans'],
  CardsBottomed: [
    { CardsBottomed: { player: 1, count: 1 } },
    'Bo puts 1 card on the bottom of their library',
  ],
  CardsInserted: [
    { CardsInserted: { player: 1, count: 1, below: 1 } },
    'Bo puts 1 card beneath the top 1 card of their library',
  ],
  ObjectLeftGame: ['ObjectLeftGame', 'A card leaves the game'],
  Remembered: [{ Remembered: { count: 1 } }, 'A source remembers objects'],
  LibraryLooked: [{ LibraryLooked: { player: 1, count: 2 } }, 'Bo looks at 2 cards of their library'],
  HandLooked: [{ HandLooked: { player: 1, of: 0, count: 2 } }, "Bo looks at 2 cards of Ana's hand"],
  CardsFound: [{ CardsFound: { player: 1, count: 1 } }, 'Bo finds 1 card'],
  PickedAtRandom: [{ PickedAtRandom: { count: 1 } }, '1 card from a hidden zone is picked at random'],
  Scried: [{ Scried: { player: 1, top: 1, bottom: 1 } }, 'Bo scries 2'],
  Surveilled: [{ Surveilled: { player: 1, top: 1, graveyard: 2 } }, 'Bo surveils 3'],
  ZoneChanged: [
    { ZoneChanged: { from: { Library: 1 }, to: { Hand: 1 }, cause: 'Moved' } },
    "A card goes to Bo's hand",
  ],
  ChoiceMade: [{ ChoiceMade: { player: 1 } }, 'Bo chooses'],
  ManualMove: [
    { ManualMove: { player: 1, to: 'LibraryTop' } },
    'Bo moves a card to the top of the library (by hand)',
  ],
  ManualArrange: [
    { ManualArrange: { player: 1, top: 1, bottom: 1, graveyard: 0 } },
    'Bo puts back the top 2 cards of their library: 1 on top, 1 on the bottom (by hand)',
  ],
  ManualTutor: [
    { ManualTutor: { player: 1 } },
    'Bo puts a card from their library into their hand and shuffles (by hand)',
  ],
  StepDone: [{ StepDone: { position: [2] } }, 'A step of the resolution is done'],
  AbilityTriggered: [
    { AbilityTriggered: { source: { id: 6, counter: 0 }, ability: 1, controller: 0 } },
    "Jace Beleren's ability triggers",
  ],
  AbilityPutOnStack: [
    { AbilityPutOnStack: { object: 90, source: { id: 6, counter: 0 }, controller: 0 } },
    "Jace Beleren's ability goes on the stack",
  ],
  AbilityLeftToTable: [
    { AbilityLeftToTable: { source: { id: 6, counter: 0 }, controller: 1 } },
    "Jace Beleren's ability could not be run by the game: Bo applies it by hand",
  ],
  TriggerRemoved: [
    { TriggerRemoved: { source: { id: 6, counter: 0 }, ability: 1 } },
    'A triggered ability of Jace Beleren is removed',
  ],
  DelayedTriggerCreated: [
    { DelayedTriggerCreated: { source: { id: 6, counter: 0 }, controller: 0 } },
    'A delayed ability of Jace Beleren is set up',
  ],
}

function objects(...ids: number[]): ContinuousEffect['selector'] {
  return { Objects: ids.map((id) => ({ id, counter: 0 })) }
}

function group(what: unknown[]): LaterArrivals {
  return { what, controller: 0, source: { id: 2, counter: 0 } }
}

function ruleEffect(
  rule: RuleEffect['rule'],
  duration: RuleEffect['duration'],
  source: RuleEffect['source'] = null,
): RuleEffect {
  return { id: 1, rule, duration, source, controller: 0, turn: 3 }
}

function effect(
  selector: ContinuousEffect['selector'],
  modification: ContinuousEffect['modification'],
  duration: ContinuousEffect['duration'],
  source: ContinuousEffect['source'] = null,
): ContinuousEffect {
  return {
    id: 1,
    layer: 'PtModify',
    selector,
    modification,
    duration,
    timestamp: 1,
    source,
    controller: 0,
    turn: 1,
  }
}

const say = (event: Event): string => describeEvent({ Public: event }, names).text

describe('describeEvent', () => {
  it('names the ability whose triggering made a trigger trigger', () => {
    const event: Event = {
      AbilityTriggered: {
        source: { id: 6, counter: 0 },
        ability: 1,
        controller: 0,
        cause: {
          subjects: [{ Object: { id: 5, counter: 0 } }],
          snapshots: [],
          event: { Moved: { object: 5, to: 'Battlefield' } },
          ability: { object: 5, ability: 0 },
        },
        snapshot: snapshotOf(6),
      },
    }
    expect(say(event)).toBe("Jace Beleren's ability triggers as Serra Angel's ability triggers")
  })

  it('says a control of a player that lasts while a spell resolves', () => {
    const event: Event = { PlayerControlGained: { player: 1, by: 0, while_resolving: 3 } }
    expect(say(event)).toBe('Ana controls Bo while Forest resolves')
  })

  it('names the attacker a token enters blocking', () => {
    const event: Event = { TokenCreated: { object: 93, controller: 1, name: 'Cat Soldier', blocking: 1 } }
    expect(say(event)).toBe('Bo creates a Cat Soldier token blocking Grizzly Bears')
  })

  it('leaves the Ring-bearer out when the player controls no creature', () => {
    expect(say({ RingTempted: { player: 1, level: 1 } })).toBe('The Ring tempts Bo (level 1)')
  })

  it.each(Object.entries(PUBLIC))('says the public event %s in one sentence', (_name, [event, text]) => {
    expect(describeEvent({ Public: event }, names).text).toBe(text)
  })

  it.each(Object.entries(HIDDEN))('says the hidden event %s in one sentence', (_name, [event, text]) => {
    expect(describeEvent({ Hidden: event }, names).text).toBe(text)
  })

  it('tells the others who hid a card and nothing about it', () => {
    const hidden: HiddenEvent = {
      ZoneChanged: { from: { Library: 1 }, to: 'Exile', cause: { Hideaway: { by: { id: 9, counter: 1 } } } },
    }
    expect(describeEvent({ Hidden: hidden }, names)).toEqual({
      text: 'Bo hides a card face down',
      minor: false,
    })
  })

  it('tells the others who foretold and nothing about the card', () => {
    const hidden: HiddenEvent = { ZoneChanged: { from: { Hand: 1 }, to: 'Exile', cause: 'Foretold' } }
    expect(describeEvent({ Hidden: hidden }, names)).toEqual({ text: 'Bo foretells a card', minor: false })
  })

  it.each(MORE)('says the pipeline event %j in the right words', (event, text) => {
    expect(describeEvent({ Public: event }, names).text).toBe(text)
  })

  it('marks the bookkeeping of a resolution minor and what happened to the game not', () => {
    const minor = (event: Event): boolean => describeEvent({ Public: event }, names).minor
    expect(minor({ StepDone: { position: [1], bound: [], snapshots: [] } })).toBe(true)
    expect(minor({ ResolutionBegan: { object: 4 } })).toBe(true)
    expect(minor({ LifeGained: { player: 0, amount: 1 } })).toBe(false)
    expect(minor({ ResolutionEnded: { object: 4, outcome: 'Fizzled' } })).toBe(false)
  })

  it('covers every variant of both unions, one line each', () => {
    const lines: EventView[] = [
      ...Object.values(PUBLIC).map(([event]): EventView => ({ Public: event })),
      ...Object.values(HIDDEN).map(([event]): EventView => ({ Hidden: event })),
    ]
    expect(lines).toHaveLength(Object.keys(PUBLIC).length + Object.keys(HIDDEN).length)
    for (const line of lines) expect(describeEvent(line, names).text.length).toBeGreaterThan(3)
  })

  it('names the mana a cumulative upkeep was paid with', () => {
    expect(
      say({ UpkeepSettled: { player: 1, object: 3, echo: false, paid: true, r119_mana: ['Black', 'Red'] } }),
    ).toBe('Bo pays the cumulative upkeep of Forest with {B}{R}')
  })

  it('says steps added on their own after a phase are steps, not phases', () => {
    expect(say({ PhasesAdded: { steps: ['Upkeep', 'Upkeep'], lone: true } })).toBe(
      '2 additional upkeep step(s) follow this phase',
    )
  })

  it('says the value a spell chose as it was cast', () => {
    expect(
      say({
        SpellCast: {
          player: 0,
          object: 99,
          choices: { cost_taken: { r110_chosen: { CreatureType: 'Elf' } } },
        },
      }),
    ).toBe('Ana casts a card, choosing Elf')
  })

  it('names an object it does not know "a card" rather than print an id', () => {
    expect(say({ SpellCast: { player: 0, object: 99 } })).toBe('Ana casts a card')
    expect(say({ DamageDealt: { source: 99, target: { Object: 98 }, amount: 1 } })).toBe(
      'a card deals 1 damage to a card',
    )
  })

  it('falls back to "Seat n" for a seat with no name', () => {
    expect(say({ PriorityPassed: { player: 7 } })).toBe('Seat 8 passes priority')
  })
})

describe('a door unlocked', () => {
  const event: Event = { DoorUnlocked: { object: 3, door: 1, player: 1 } }
  const door = (name: string | undefined): EventNames => ({ ...names, door: () => name })
  it.each<[string, EventNames, string]>([
    ['names the door when known', door('Elegant Rotunda'), 'Bo unlocks Elegant Rotunda'],
    ['falls back to the Room', door(undefined), 'Bo unlocks a door of Forest'],
  ])('%s', (_case, given, text) => {
    expect(describeEvent({ Public: event }, given).text).toBe(text)
  })
})

describe('minor lines', () => {
  const QUIET: Event[] = [
    { PriorityGranted: { player: 0 } },
    { PriorityPassed: { player: 0 } },
    { ManaAdded: { player: 0, mana: 'Red', source: null } },
    { ManaPoolEmptied: { player: 0 } },
    { PermanentUntapped: { object: 3 } },
    { Cycled: { player: 0, object: 2 } },
    { StepBegan: { step: 'Upkeep' } },
    { ShieldUsed: { id: 2, left: 3 } },
    'DamageCleared',
  ]
  const LOUD: Event[] = [
    { SpellCast: { player: 0, object: 4 } },
    { CreatureDied: { object: 1, cause: 'ZeroToughness' } },
    { Regenerated: { object: 1 } },
    { DamageRemoved: { object: 1 } },
    { TurnBegan: { number: 1, active: 0 } },
    { PlayerLost: { player: 1, reason: 'Conceded' } },
    { CountersChanged: { on: { Player: 1 }, counter: 'poison', delta: 1 } },
  ]

  it.each(QUIET)('draws %j quietly', (event) => {
    expect(describeEvent({ Public: event }, names).minor).toBe(true)
  })

  it.each(LOUD)('draws %j in full', (event) => {
    expect(describeEvent({ Public: event }, names).minor).toBe(false)
  })
})

describe('events with more than one shape', () => {
  it.each<[AimWhy, string]>([
    ['Unreachable', "Cy attacks Bo instead of Ana: Ana can't be attacked"],
    ['Overwhelming', 'Cy attacks Bo instead of Ana: Bo is the greatest threat'],
    [{ Deadly: { boss: 2 } }, "Cy attacks Bo instead of Ana: Bo's creatures could kill Cy"],
    ['Futile', 'Cy attacks Bo instead of Ana: every attack at Ana would be blocked and lost'],
    ['Lethal', 'Cy attacks Bo instead of Ana: the attack kills Bo'],
  ])('names why the boss side leaves the hero it eyes (%j)', (why, text) => {
    expect(say({ FocusShifted: { player: 2, eyed: 0, instead: 1, why } })).toBe(text)
  })

  it.each<[AimWhy, string]>([
    ['Unreachable', "Cy targets Bo with Lightning Bolt instead of Ana: Ana can't be targeted"],
    ['Overwhelming', 'Cy targets Bo with Lightning Bolt instead of Ana: Bo is the greatest threat'],
    [
      { Deadly: { boss: 2 } },
      "Cy targets Bo with Lightning Bolt instead of Ana: Bo's creatures could kill Cy",
    ],
  ])('names why a spell or ability of the boss side leaves the hero it eyes (%j)', (why, text) => {
    expect(say({ FocusShifted: { player: 2, eyed: 0, instead: 1, why, source: 4 } })).toBe(text)
  })

  it('tells attackers and blockers apart in NothingToDo', () => {
    expect(say({ NothingToDo: { player: 1, kind: 'Block' } })).toBe('Bo has no possible blockers')
  })

  it('tells an activation taken back from a cast', () => {
    expect(say({ AnnouncementRewound: { player: 0, object: 3, reason: 'Mana', activated: true } })).toBe(
      'Ana cannot activate Forest: not enough mana',
    )
  })

  it('leaves out the source of mana that has none', () => {
    expect(say({ ManaAdded: { player: 0, mana: 'Blue', source: null } })).toBe('Ana adds {U}')
  })

  it('names the unspent mana a rule keeps or changes', () => {
    expect(say({ ManaPoolEmptied: { player: 0, kept: ['Red'] } })).toBe("Ana's mana pool empties except {R}")
    expect(say({ ManaPoolEmptied: { player: 0, becomes: 'Colorless' } })).toBe(
      "Ana's unspent mana becomes {C}",
    )
  })

  it('says when nobody attacks or blocks', () => {
    expect(say({ AttackersDeclared: { player: 1, attackers: [] } })).toBe("Bo doesn't attack")
    expect(say({ BlockersDeclared: { player: 0, blocks: [] } })).toBe("Ana doesn't block")
  })

  it('groups attackers by what they attack, in the order the targets appear', () => {
    expect(
      say({
        AttackersDeclared: {
          player: 2,
          attackers: [
            [1, { Player: 0 }],
            [5, { Planeswalker: 6 }],
            [2, { Player: 0 }],
          ],
        },
      }),
    ).toBe('Cy attacks Ana with Grizzly Bears and Hill Giant; and Jace Beleren with Serra Angel')
  })

  it.each([
    [
      'AttackersDeclared',
      'attackers',
      [
        [1, { Player: 0 }],
        [2, { Player: 0 }],
      ],
      'Cy attacks Ana with Grizzly Bears; Bo attacks Ana with Hill Giant',
    ],
    ['AttackersDeclared', 'attackers', [[2, { Player: 0 }]], 'Bo attacks Ana with Hill Giant'],
    [
      'BlockersDeclared',
      'blocks',
      [
        [2, 5],
        [1, 5],
      ],
      'Bo blocks Serra Angel with Hill Giant; Cy blocks Serra Angel with Grizzly Bears',
    ],
  ])('names each player of a team with their own creatures in %s of %s %j', (kind, list, pairs, text) => {
    const event = { [kind]: { player: 2, [list]: pairs } } as unknown as Event
    const fighter = (id: number): number => (id === 2 ? 1 : 2)
    expect(describeEvent({ Public: event }, { ...names, fighter }).text).toBe(text)
  })

  it('counts attackers of one name', () => {
    const attackers = [1, 2, 1, 1].map((id): [number, { Player: number }] => [id, { Player: 0 }])
    expect(say({ AttackersDeclared: { player: 2, attackers } })).toBe(
      'Cy attacks Ana with Grizzly Bears ×3 and Hill Giant',
    )
  })

  it('lists several blocks', () => {
    expect(
      say({
        BlockersDeclared: {
          player: 0,
          blocks: [
            [2, 1],
            [5, 1],
          ],
        },
      }),
    ).toBe('Ana blocks Grizzly Bears with Hill Giant and Serra Angel')
  })

  it('says a creature with no toughness left died of that', () => {
    expect(say({ CreatureDied: { object: 1, cause: 'ZeroToughness' } })).toBe(
      'Grizzly Bears dies with 0 toughness',
    )
  })

  it.each([
    ['LethalDamage', 'Grizzly Bears dies'],
    ['Deathtouch', 'Grizzly Bears dies to deathtouch'],
    ['ZeroToughness', 'Grizzly Bears dies with 0 toughness'],
  ] as const)('says why a creature died of %s', (cause, text) => {
    expect(say({ CreatureDied: { object: 1, cause } })).toBe(text)
  })

  it.each([
    ['ZeroLife', 'Bo ran out of life'],
    ['EmptyLibrary', 'Bo had to draw from an empty library'],
    ['Poison', 'Bo had too many poison counters'],
    ['Conceded', 'Bo conceded'],
    ['OpponentReachedLife', 'Bo lost to a player at the winning life total'],
    ['CommanderDamage', 'Bo lost to commander damage'],
  ] as const)('says why a player lost: %s', (reason, text) => {
    expect(say({ PlayerLost: { player: 1, reason } })).toBe(text)
  })

  it("says a format loss in the format's words", () => {
    expect(say({ PlayerLost: { player: 1, reason: { Format: 'commander damage' } } })).toBe(
      'Bo lost: commander damage',
    )
  })

  it('says a draw', () => {
    expect(say({ GameEnded: { result: 'Draw' } })).toBe('The game ends in a draw')
  })

  it("says a team's win by its label", () => {
    expect(say({ GameEnded: { result: { Team: 1 } } })).toBe('Team 2 wins the game')
  })

  it.each([
    [
      effect('AllCreatures', { AddType: 'Artifact' }, 'UntilEndOfTurn'),
      'All creatures become artifact too until end of turn',
    ],
    [
      effect({ CreaturesControlledBy: 1 }, { SetColors: 0b00101 }, 'WhileSourceOnBattlefield', {
        id: 6,
        counter: 0,
      }),
      'Creatures controlled by Bo become white and black while Jace Beleren stays',
    ],
    [
      effect(
        { Arriving: group([{ Type: 'Creature' }, { ControlledBy: 'You' }]) },
        { AddType: 'Artifact' },
        'UntilEndOfTurn',
      ),
      'Creatures Ana controls become artifact too until end of turn',
    ],
    [
      effect(
        { Arriving: group([{ Type: 'Creature' }, { Not: { Subtype: 'Wall' } }]) },
        { AddType: 'Artifact' },
        'UntilEndOfTurn',
      ),
      'What Hill Giant names become artifact too until end of turn',
    ],
    [
      effect(objects(2), { AddColors: 0b00100 }, 'UntilEndOfTurn'),
      'Hill Giant becomes black in addition to its other colors until end of turn',
    ],
    [
      effect(objects(2), { SetColors: 0 }, 'UntilEndOfTurn'),
      'Hill Giant becomes colorless until end of turn',
    ],
    [effect(objects(2), { SetPower: 0 }, 'UntilEndOfTurn'), 'Hill Giant becomes 0 power until end of turn'],
    [
      effect(objects(2), { SetToughness: 4 }, 'UntilEndOfTurn'),
      'Hill Giant becomes 4 toughness until end of turn',
    ],
    [
      effect(objects(2), { SetPowerToughness: { power: 0, toughness: 1 } }, 'UntilEndOfTurn'),
      'Hill Giant becomes 0/1 until end of turn',
    ],
    [
      effect(objects(2), { ModifyPowerToughness: { power: 1, toughness: 1 } }, 'UntilEndOfTurn'),
      'Hill Giant gets +1/+1 until end of turn',
    ],
    [
      effect(objects(2), { AddKeyword: 'Haste' }, 'UntilEndOfTurn'),
      'Hill Giant gains haste until end of turn',
    ],
    [
      effect(objects(1, 2), { AddKeyword: 'FirstStrike' }, 'UntilEndOfCombat'),
      'Grizzly Bears and Hill Giant gain first strike until end of combat',
    ],
    [effect(objects(2), { AddKeyword: { Ward: '{2}' } }, 'Forever'), 'Hill Giant gains ward'],
    [
      effect(objects(2, 3), 'R612ExchangeTextBoxes', 'Forever'),
      'Hill Giant and Forest exchange their text boxes',
    ],
    [
      effect(objects(2), { AddKeywords: ['Flying', 'Trample'] }, 'Forever'),
      'Hill Giant gains flying and trample',
    ],
    [
      effect(objects(2), { RemoveKeyword: 'Flying' }, 'UntilEndOfTurn'),
      'Hill Giant loses flying until end of turn',
    ],
    [
      effect(objects(2), { RemoveKeywordKind: 'Landwalk' }, 'UntilEndOfTurn'),
      'Hill Giant loses all landwalk abilities until end of turn',
    ],
    [
      effect(objects(2), { RemoveKeywordKind: 'BandsWithOther' }, 'UntilEndOfTurn'),
      'Hill Giant loses all "bands with other" abilities until end of turn',
    ],
    [
      effect(objects(1, 2), { RemoveKeywordKind: 'Ward' }, 'UntilEndOfTurn'),
      'Grizzly Bears and Hill Giant lose ward until end of turn',
    ],
    [
      effect(objects(2), { LockKeyword: 'Flying' }, 'UntilEndOfTurn'),
      "Hill Giant loses flying and can't have or gain it until end of turn",
    ],
    [effect('AllCreatures', 'LoseAbilities', 'Forever'), 'All creatures lose all abilities'],
    [
      effect('AllCreatures', 'LoseAbilitiesExceptMana', 'Forever'),
      'All creatures lose all abilities except mana abilities',
    ],
    [
      effect(objects(2), 'SwitchPowerToughness', 'UntilEndOfTurn'),
      'Hill Giant has power and toughness switched until end of turn',
    ],
    [effect(objects(2), 'CantBlock', 'UntilEndOfTurn'), "Hill Giant can't block until end of turn"],
    [
      effect(objects(2), 'DoesntUntap', 'UntilEndOfTurn'),
      "Hill Giant doesn't untap during their controller's untap step until end of turn",
    ],
    [effect(objects(2), 'CantBeBlocked', 'UntilEndOfTurn'), "Hill Giant can't be blocked until end of turn"],
    [
      effect(objects(2), 'BlockedByAll', 'UntilEndOfTurn'),
      "Hill Giant can't be blocked unless all creatures defending player controls block it until end of turn",
    ],
    [
      effect(objects(2), 'CantAttack', 'TheirNextTurn'),
      "Hill Giant can't attack during that player's next turn",
    ],
    [
      effect(objects(2), 'CantBeTurnedFaceUp', 'UntilEndOfTurn'),
      "Hill Giant can't be turned face up until end of turn",
    ],
    [effect(objects(2), 'R119CantBeBeamedUp', 'Forever'), "Hill Giant can't be beamed up"],
    [effect(objects(2), 'R3034CantBeEnchanted', 'Forever'), "Hill Giant can't be enchanted"],
    [
      effect(objects(2), 'R1012ControlKept', 'Forever'),
      "Hill Giant can't come under another player's control",
    ],
    [
      effect(objects(2), 'AddAllCreatureTypes', 'UntilEndOfTurn'),
      'Hill Giant becomes every creature type until end of turn',
    ],
    [
      effect(objects(2), { SetTypes: 1 << 6 }, 'UntilEndOfTurn'),
      'Hill Giant becomes only land until end of turn',
    ],
    [
      effect(
        objects(2),
        { CantBeBlockedBy: { by: [], controller: 0, source: { id: 1, counter: 0 } } },
        'UntilEndOfTurn',
      ),
      "Hill Giant can't be blocked by some creatures until end of turn",
    ],
    [
      effect(
        objects(2),
        { CanBlockOnly: { only: [], controller: 0, source: { id: 1, counter: 0 } } },
        'UntilEndOfTurn',
      ),
      'Hill Giant can block only some creatures until end of turn',
    ],
    [
      effect(objects(2), { MinBlockers: 2 }, 'UntilEndOfTurn'),
      "Hill Giant can't be blocked except by 2 or more creatures until end of turn",
    ],
    [
      effect(objects(2), { MaxBlockers: 1 }, 'UntilEndOfTurn'),
      "Hill Giant can't be blocked by more than 1 creature until end of turn",
    ],
    [
      effect(objects(2), { BlocksAdditional: 1 }, 'UntilEndOfTurn'),
      'Hill Giant can block an additional creature each combat until end of turn',
    ],
    [
      effect(objects(2), { BlocksAdditional: 2 }, 'UntilEndOfTurn'),
      'Hill Giant can block an additional 2 creatures each combat until end of turn',
    ],
    [
      effect(objects(2), { CantAttackYou: { you: 1, attacked: 'Both' } }, 'UntilEndOfTurn'),
      "Hill Giant can't attack Bo or planeswalkers Bo controls until end of turn",
    ],
    [
      effect(objects(2), { CantAttackYou: { you: 0, attacked: 'Player' } }, 'UntilEndOfTurn'),
      "Hill Giant can't attack Ana until end of turn",
    ],
    [
      effect(objects(2), { R6601CantAttackPlayers: { players: [0, 1] } }, 'UntilEndOfTurn'),
      "Hill Giant can't attack Ana and Bo or planeswalkers they control until end of turn",
    ],
    [
      effect(objects(2), { CantAttackOwner: { attacked: 'Both' } }, 'UntilEndOfTurn'),
      "Hill Giant can't attack its owner or planeswalkers its owner controls until end of turn",
    ],
    [
      effect(objects(2), { SetName: 'Hollow One' }, 'UntilEndOfTurn'),
      'Hill Giant is named Hollow One until end of turn',
    ],
    [
      effect(
        objects(2),
        { ChangeText: { from: { Color: 'Black' }, to: { Subtype: 'Island' } } },
        'UntilEndOfTurn',
      ),
      'Hill Giant has "black" changed to "Island" in its text until end of turn',
    ],
    [
      effect(objects(2), { ChangeText: { from: 'Lc4EveryColor', to: { Color: 'Green' } } }, 'UntilEndOfTurn'),
      'Hill Giant has every color word changed to "green" in its text until end of turn',
    ],
    [
      effect(
        objects(2),
        {
          R114StickerAbilities: [{ at: { player: 0, sheet: 0, sticker: 1 }, body: { Keyword: 'Flying' } }],
        },
        'UntilEndOfTurn',
      ),
      'Hill Giant has the abilities of ability stickers on other objects until end of turn',
    ],
    [
      effect(objects(2), 'CantBeBlockedUnlessAttackingOwner', 'UntilEndOfTurn'),
      "Hill Giant can't be blocked unless it's attacking its owner or a permanent its owner controls until end of turn",
    ],
    [
      effect(objects(2), { AddSupertype: 'Legendary' }, 'UntilEndOfTurn'),
      'Hill Giant becomes legendary too until end of turn',
    ],
    [
      effect(objects(2), { AddSubtype: 'Elf' }, 'UntilEndOfTurn'),
      'Hill Giant becomes Elf too until end of turn',
    ],
    [effect(objects(2), { R2051RemoveSubtype: 'Aura' }, 'Forever'), 'Hill Giant loses Aura'],
    [
      effect(objects(2), { SetCreatureTypes: ['Weird'] }, 'UntilEndOfTurn'),
      'Hill Giant becomes Weird until end of turn',
    ],
    [effect(objects(2), { Cle2SetArtifactTypes: ['Treasure'] }, 'Forever'), 'Hill Giant becomes Treasure'],
    [
      effect(objects(2), { SetLandTypes: ['Mountain'] }, 'UntilEndOfTurn'),
      'Hill Giant becomes Mountain until end of turn',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'UntilEndOfTurn'),
      'Hill Giant changes controller until end of turn',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'WhileYouControlSource', { id: 6, counter: 0 }),
      'Hill Giant changes controller while its controller controls Jace Beleren',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'WhileSourceTapped', { id: 6, counter: 0 }),
      'Hill Giant changes controller while Jace Beleren stays tapped',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'Ce7UntilSourceLeaves', { id: 6, counter: 0 }),
      'Hill Giant changes controller until Jace Beleren leaves the battlefield',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'WhileYouControlSourceTapped', { id: 6, counter: 0 }),
      'Hill Giant changes controller while its controller controls Jace Beleren and it stays tapped',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'UntilCastFromExile', { id: 6, counter: 0 }),
      'Hill Giant changes controller until Jace Beleren is cast from exile',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'Clread17UntilExilesAnother', { id: 6, counter: 0 }),
      'Hill Giant changes controller until another card is exiled with Jace Beleren',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'UntilCreatureSpellCast', { id: 6, counter: 0 }),
      'Hill Giant changes controller until a player casts a creature spell',
    ],
    [
      effect(objects(2), { SetController: 1 }, 'WhileTapped', { id: 6, counter: 0 }),
      'Hill Giant changes controller while it stays tapped',
    ],
    [
      effect(
        objects(2),
        { CantAttackYou: { you: 0, attacked: 'Both' } },
        { WhileHasCounter: { Other: 'vow' } },
      ),
      "Hill Giant can't attack Ana or planeswalkers Ana controls while it has a vow counter",
    ],
    [
      effect(objects(1, 2), { CantAttackYou: { you: 0, attacked: 'Player' } }, { WhileHasCounter: 'charge' }),
      "Grizzly Bears and Hill Giant can't attack Ana while each has a charge counter",
    ],
    [
      effect(objects(2), { AddKeyword: 'Flying' }, { UntilEndOfTurnOrRolled: 1 }),
      'Hill Giant gains flying until end of turn, or until any player rolls a 1',
    ],
    [
      effect(objects(2), 'CantAttack', { R109ThatCombat: 1 }),
      "Hill Giant can't attack during the added combat phase",
    ],
    [
      effect(objects(2), { AddSubtype: 'Aura' }, { UntilPaid: '{W}' }),
      'Hill Giant becomes Aura too until its controller pays {W} to end it',
    ],
    [
      effect(objects(2), { LoseAbility: { object: 2, ability: 0 } }, { UntilPaid: '{1}' }),
      'Hill Giant loses one of its abilities until its controller pays {1} to end it',
    ],
    [
      effect(objects(2), { SetController: 1 }, { R113While: { All: [] } }),
      'Hill Giant changes controller for as long as its condition holds',
    ],
    [
      effect(objects(2), { SetController: 1 }, { R6112bWhileAttached: { R111Object: 3 } }),
      'Hill Giant changes controller for as long as that attachment stays attached',
    ],
    [
      effect(objects(2), { SetController: 1 }, { R611WhileOnTop: { Bound: 'top' } }),
      'Hill Giant changes controller until end of turn, for as long as that card stays on top of its library',
    ],
    [
      effect(objects(2), 'R2013AllCreatureNames', 'Forever'),
      "Hill Giant has every nonlegendary creature card's name",
    ],
    [
      effect(objects(2), 'CantAttack', 'Clread23UntilEndOfNextTurn'),
      "Hill Giant can't attack until the end of the next turn",
    ],
    [
      effect(objects(2), { SetController: 1 }, 'NextUntapStep'),
      "Hill Giant changes controller through its controller's next untap step",
    ],
    [
      effect(objects(1, 2), { ModifyPowerToughness: { power: 3, toughness: 3 } }, 'UntilYourNextTurn'),
      "Grizzly Bears and Hill Giant get +3/+3 until their controller's next turn",
    ],
    [
      effect(objects(2), { Goaded: { by: 1 } }, 'UntilYourNextEndStep'),
      "Hill Giant is goaded until their controller's next end step",
    ],
    [
      effect(objects(2), { Goaded: { by: 1 } }, 'R513UntilNextEndStep'),
      'Hill Giant is goaded until the next end step',
    ],
    [
      effect(objects(2), { Goaded: { by: 1 } }, 'Clread23UntilEndOfNextTurn'),
      'Hill Giant is goaded until the end of the next turn',
    ],
    [
      effect(objects(2), { Goaded: { by: 1 } }, 'UntilYourNextTurn'),
      "Hill Giant is goaded until their controller's next turn",
    ],
    [
      effect(objects(1, 2), { Goaded: { by: 1 } }, 'UntilEndOfTurn'),
      'Grizzly Bears and Hill Giant are goaded until end of turn',
    ],
  ])('says what an effect does (%#)', (created, text) => {
    expect(say({ EffectCreated: { effect: created } })).toBe(text)
  })

  it.each([
    [
      ruleEffect({ MustAttackPlayers: [[{ id: 1, counter: 0 }, 0]] }, 'UntilEndOfTurn'),
      'Grizzly Bears must attack Ana if able until end of turn',
    ],
    [
      ruleEffect(
        { MustAttackAt: { creatures: [], players: [1], at: { id: 2, counter: 0 }, turn_of: [1] } },
        'UntilEndOfTurn',
      ),
      'Creatures Bo controls must attack Hill Giant if able until end of turn',
    ],
    [
      ruleEffect({ MustAttack: [{ id: 1, counter: 0 }] }, 'UntilEndOfTurn'),
      'Grizzly Bears must attack if able until end of turn',
    ],
    [
      ruleEffect(
        {
          Arriving: {
            rule: { MustBlock: [] },
            group: group([{ Type: 'Creature' }, { ControlledBy: 'Opponents' }]),
            attacked: null,
          },
        },
        'UntilEndOfTurn',
      ),
      "Creatures Ana's opponents control must block if able until end of turn",
    ],
    [
      ruleEffect(
        { Arriving: { rule: { MustAttackPlayers: [] }, group: group([{ Type: 'Creature' }]), attacked: 1 } },
        'UntilEndOfTurn',
      ),
      'Creatures must attack Bo if able until end of turn',
    ],
    [
      ruleEffect(
        {
          MustBlock: [
            { id: 1, counter: 0 },
            { id: 2, counter: 0 },
          ],
        },
        'UntilEndOfCombat',
      ),
      'Grizzly Bears and Hill Giant must block if able until end of combat',
    ],
    [
      ruleEffect({ CantBeCountered: [{ id: 4, counter: 0 }] }, 'Forever'),
      "Lightning Bolt can't be countered",
    ],
    [
      ruleEffect(
        { EntersWith: { spell: { id: 4, counter: 0 }, counters: 1, keyword: null, this_turn: false } },
        'UntilEndOfTurn',
      ),
      'Lightning Bolt enters with 1 additional +1/+1 counter until end of turn',
    ],
    [
      ruleEffect(
        { EntersWith: { spell: { id: 4, counter: 0 }, counters: 0, keyword: 'Haste', this_turn: true } },
        'Forever',
      ),
      'Lightning Bolt gains haste until end of turn',
    ],
    [
      ruleEffect({ LifeFloor: { players: [0], floor: 1 } }, 'Forever'),
      "Damage can't reduce Ana below 1 life",
    ],
    [
      ruleEffect({ RadiationGainsLife: [0] }, 'Forever'),
      'Radiation makes Ana gain life rather than lose life',
    ],
    [
      ruleEffect(
        { MayCastRather: { casts: [[1, { id: 4, counter: 0 }]], cost: [{ Generic: 2 }] } },
        'Forever',
      ),
      'Bo may cast Lightning Bolt for a different cost',
    ],
    [
      ruleEffect({ ManaProduced: { what: [], who: [0, 1], change: { Times: 2 } } }, 'UntilEndOfTurn'),
      'Taps for mana by Ana and Bo produce changed mana until end of turn',
    ],
    [
      ruleEffect({ CantDraw: [1] }, 'UntilYourNextTurn'),
      "Bo can't draw cards until their controller's next turn",
    ],
    [ruleEffect({ DrawFromBottom: [1] }, 'Forever'), 'Draws by Bo come from the bottom of the library'],
    [
      ruleEffect({ CantSearch: [0, 1, 2] }, 'WhileSourceOnBattlefield', { id: 6, counter: 0 }),
      "Ana, Bo and Cy can't search libraries while Jace Beleren stays",
    ],
    [ruleEffect('GraveyardCardsUntargetable', 'Forever'), "Cards in graveyards can't be targeted"],
    [ruleEffect('DamageAsWither', 'Forever'), 'Damage is dealt as though its source had wither'],
    [ruleEffect('ManaBurn', 'Forever'), 'Unspent mana makes its player lose that much life'],
    [ruleEffect('ReverseTurnOrder', 'Forever'), 'Turn order is reversed'],
    [ruleEffect('Planar', 'Forever'), 'A rule about the planar die or planeswalking is in force'],
    [
      ruleEffect({ AttackAsThoughHasteAt: [1] }, 'Forever'),
      'Creatures can attack Bo as though they had haste',
    ],
    [ruleEffect({ CantLoseGame: { who: [0], winless: [1] } }, 'Forever'), "Ana can't lose the game"],
    [
      ruleEffect({ CantLoseGame: { who: [0], winless: [], life_only: true } }, 'Forever'),
      "Ana can't lose the game for having 0 or less life",
    ],
    [ruleEffect({ CantCastSpells: { who: [1, 2], turn: 0 } }, 'Forever'), "Bo and Cy can't cast spells"],
    [
      ruleEffect({ ToughnessAssignsDamage: [0] }, 'Forever'),
      'Creatures of Ana deal combat damage by toughness',
    ],
    [
      ruleEffect({ VoteAgain: [0] }, 'WhileSourceOnBattlefield', { id: 6, counter: 0 }),
      'Ana may vote an additional time while Jace Beleren stays',
    ],
    [
      ruleEffect({ RevealTop: [2] }, 'UntilEndOfTurn'),
      'Cy play with the top card of their library revealed until end of turn',
    ],
    [
      ruleEffect({ RevealHand: [1, 2] }, 'UntilEndOfTurn'),
      'Bo and Cy play with their hands revealed until end of turn',
    ],
    [
      ruleEffect({ R119PlaysRevealed: [{ id: 3, counter: 0 }] }, 'UntilYourNextTurn'),
      "Forest stays revealed in its owner's hand and can't be played until their controller's next turn",
    ],
    [
      ruleEffect(
        {
          MayCast: {
            who: [0],
            what: [],
            from: 'Exile',
            free: false,
            flash: false,
            only: [{ id: 4, counter: 1 }],
            play: true,
          },
        },
        'UntilEndOfTurn',
      ),
      'Ana may play Lightning Bolt until end of turn',
    ],
    [
      ruleEffect(
        {
          MayCast: {
            who: [0],
            what: [],
            from: 'Exile',
            free: false,
            flash: false,
            only: [
              { id: 1, counter: 1 },
              { id: 2, counter: 1 },
            ],
            play: false,
          },
        },
        'UntilEndOfYourNextTurn',
      ),
      "Ana may cast Grizzly Bears and Hill Giant until the end of their controller's next turn",
    ],
    [
      ruleEffect(
        {
          MayCast: {
            who: [0],
            what: [],
            from: 'Exile',
            free: false,
            flash: false,
            only: [
              { id: 1, counter: 1 },
              { id: 2, counter: 1 },
            ],
            play: false,
          },
        },
        'UntilEndOfCombatOnYourNextTurn',
      ),
      "Ana may cast Grizzly Bears and Hill Giant until end of combat on their controller's next turn",
    ],
    [
      ruleEffect({ TriggerAgain: { cause: null, source: null } }, 'Forever'),
      'Triggered abilities trigger an additional time',
    ],
    [
      ruleEffect(
        { SpellCost: { applies_to: ['Spell'], change: 'Increase', mana: '{1}' } },
        'UntilYourNextTurn',
      ),
      "Some spells cost {1} more to cast until their controller's next turn",
    ],
    [
      ruleEffect({ BlockLimitEach: { most: 1, who: [1] } }, 'UntilEndOfCombat'),
      "Bo can't block with more than 1 creature until end of combat",
    ],
    [
      ruleEffect(
        { BlockTax: { blockers: [], attackers: [], mana: [{ Generic: 2 }], life: 0 } },
        'UntilEndOfTurn',
      ),
      "Some creatures can't block unless their controller pays {2} for each until end of turn",
    ],
    [
      ruleEffect(
        { AttackTax: { players: [1], attacked: 'Both', creatures: [], mana: [], life: 2 } },
        'UntilYourNextTurn',
      ),
      "Creatures can't attack Bo unless their controller pays 2 life for each until their controller's next turn",
    ],
    [
      ruleEffect(
        {
          PreventDamage: {
            to: null,
            source: [],
            combat: null,
            left: 1,
            once: false,
            redirect: { Object: { id: 2, counter: 0 } },
          },
        },
        'UntilEndOfTurn',
      ),
      'The next 1 damage is dealt to Hill Giant instead until end of turn',
    ],
    [
      ruleEffect(
        { PreventDamage: { to: null, source: [], combat: null, left: 3, once: false } },
        'UntilEndOfTurn',
      ),
      'The next 3 damage is prevented until end of turn',
    ],
  ])('says what a change to a rule does (%#)', (created, text) => {
    expect(say({ RuleCreated: { effect: created } })).toBe(text)
  })
})

describe('joinWords', () => {
  it.each([
    [[], ''],
    [['A'], 'A'],
    [['A', 'B'], 'A and B'],
    [['A', 'B', 'C'], 'A, B and C'],
  ])('joins %j as "%s"', (items, text) => {
    expect(joinWords(items)).toBe(text)
  })
})

describe('the choice a permanent enters with', () => {
  it.each<[Event, string]>([
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Color: 'Red' } } },
      "Forest enters under Ana's control, choosing red",
    ],
    [
      {
        Entered: { object: 3, tapped: false, controller: 0, chosen: { Colors: ['Red', 'Green'] } },
      },
      "Forest enters under Ana's control, choosing red and green",
    ],
    [
      {
        Entered: { object: 3, tapped: false, controller: 0, chosen: { ColorAndType: ['Blue', 'Merfolk'] } },
      },
      "Forest enters under Ana's control, choosing blue and Merfolk",
    ],
    [
      {
        Entered: { object: 3, tapped: false, controller: 0, chosen: { R115ColorAndPlayer: ['Red', 1] } },
      },
      "Forest enters under Ana's control, choosing red and Bo",
    ],
    [
      {
        Entered: {
          object: 3,
          tapped: false,
          controller: 0,
          chosen: { R121NameAndType: ['Grizzly Bears', 'Bear'] },
        },
      },
      "Forest enters under Ana's control, choosing Grizzly Bears and Bear",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Players: [0, 1] } } },
      "Forest enters under Ana's control, choosing Ana and Bo",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Player: 1 } } },
      "Forest enters under Ana's control, choosing Bo",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Chapter: 2 } } },
      "Forest enters under Ana's control, reading ahead to chapter 2",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { LandType: 'Swamp' } } },
      "Forest enters under Ana's control, choosing Swamp",
    ],
    [
      {
        Entered: { object: 3, tapped: false, controller: 0, chosen: { LandTypes: ['Plains', 'Island'] } },
      },
      "Forest enters under Ana's control, choosing Plains, then Island",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { CardType: 'Creature' } } },
      "Forest enters under Ana's control, choosing creature",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Name: 'Llanowar Elves' } } },
      "Forest enters under Ana's control, choosing Llanowar Elves",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Number: 7 } } },
      "Forest enters under Ana's control, choosing 7",
    ],
    [
      { Entered: { object: 3, tapped: false, controller: 0, chosen: { Word: 'odd' } } },
      "Forest enters under Ana's control, choosing odd",
    ],
    [
      {
        Entered: { object: 3, tapped: false, controller: 0, chosen: { Words: ['first strike', 'lifelink'] } },
      },
      "Forest enters under Ana's control, choosing first strike and lifelink",
    ],
  ])('%j reads "%s"', (event, text) => {
    expect(say(event)).toBe(text)
  })
})

describe('an attachment that moves', () => {
  const attach = { Attached: { object: 3, to: 2 } } as const
  const onPlayer = { AttachedToPlayer: { object: 3, player: 1 } } as const
  const say = (event: Event, was?: HostRef | null): string =>
    describeEvent({ Public: event }, names, undefined, was).text

  it.each<[string, Event, HostRef | null | undefined, string]>([
    ['from a creature to another', attach, { card: 1 }, 'Forest moves from Grizzly Bears to Hill Giant'],
    ['from a player to a creature', attach, { player: 0 }, 'Forest moves from Ana to Hill Giant'],
    ['from nothing to a creature', attach, null, 'Forest is attached to Hill Giant'],
    ['with no word of where it hung', attach, undefined, 'Forest becomes attached to Hill Giant'],
    ['to the same creature again', attach, { card: 2 }, 'Forest becomes attached to Hill Giant'],
    ['from a creature to a player', onPlayer, { card: 1 }, 'Forest moves from Grizzly Bears to Bo'],
    ['from a player to another', onPlayer, { player: 0 }, 'Forest moves from Ana to Bo'],
    ['from nothing to a player', onPlayer, null, 'Forest enchants Bo'],
    ['to the same player again', onPlayer, { player: 1 }, 'Forest enchants Bo'],
    ['and loses its host', { Unattached: { object: 3 } }, { card: 1 }, 'Forest comes off'],
  ])('says an attachment that moves %s', (_name, event, was, text) => {
    expect(say(event, was)).toBe(text)
  })

  it('leaves every other event as it was, whatever host is given', () => {
    expect(say({ Entered: { object: 3, tapped: false, controller: 1 } }, { card: 1 })).toBe(
      "Forest enters under Bo's control",
    )
  })
})

describe('a take-back in the log', () => {
  it.each([
    ['Cast', 'Shock', 'Ana took back casting Shock'],
    ['Activation', 'Prodigal Sorcerer', 'Ana took back activating Prodigal Sorcerer'],
    ['Land', 'Forest', 'Ana took back playing Forest'],
  ] as const)('%s: names the card and what was undone', (kind, name, words) => {
    expect(describeEvent({ Public: { TookBack: { player: 0, kind, name } } }, names)).toEqual({
      text: words,
      minor: false,
    })
  })
})

describe('a die that does not count', () => {
  it.each([
    ['a player has it ignored', 3, 'Ana has Bo ignore a roll of 2'],
    ['a rule ignores the lowest', null, 'Bo ignores the lowest roll, 2'],
  ])('%s', (_name, effect, text) => {
    const ignored: Event = { R706DieIgnored: { roller: 1, chooser: 0, effect, result: 2 } }
    expect(describeEvent({ Public: ignored }, names)).toEqual({ text, minor: false })
  })
})
