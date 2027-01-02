# Bots

How the bot brains (`crates/mtg-testkit/src/brain`) decide, what the design draws on, and how they are measured. Server side (seats, slots, deadline): [server.md](server.md), Bot seats.

A player picks a level by these words (`web/src/features/create/botLevels.ts`): Easy plays at random, Normal plays sensibly, Hard thinks ahead, Very Hard thinks longer. The last promises time alone, not better play ([Measured](#measured)).

| Looking for | Section |
| --- | --- |
| Which ideas come from where, and which were rejected | [Sources](#sources), [From chess engines](#from-chess-engines) |
| How long may a bot think? What makes an answer replay? | [Clock](#clock) |
| How is a position scored? What is a held answer worth? | [Worth of a position](#worth-of-a-position) |
| How are plays searched and simulated? | [Search](#search) |
| Whom does a card aim at? How are targets, modes, X and costs chosen? | [Targets and questions](#targets-and-questions) |
| How does it attack and block? | [Combat](#combat) |
| When is a play made, a land searched, spare mana spent? | [Priority and mana](#priority-and-mana) |
| How many times does it run a loop? | [Loops](#loops) |
| What does a Delves boss do differently? | [Boss seats](#boss-seats) |
| Add a rule, or leave one out | [Common sense](#common-sense) |
| Is a change stronger: suite, matches, slips, unplayed cards, overlooked moves | [Measuring](#measuring) |
| What is known about strength, and what was tried and rejected | [Measured](#measured), [Tried and not kept](#tried-and-not-kept) |

## Sources

- **Forge** (`forge-ai`): hand-written policy per effect (`CounterAi`, `DestroyAi`, `PumpAi`), creature value from power, toughness and keywords, attacks it can survive, blocks to survive first, then trades, chumps only against lethal. Strong through many specific rules; beaten by sequencing because nothing looks ahead.
- **Monte Carlo on Magic**: Ward and Cowling (CIG 2009) on rollouts over a rule-based player; Cowling, Ward and Powley (TCIAIG 2012) on ensemble determinization, where the rollout policy matters more than the iterations; Cowling, Powley and Whitehouse, "Information Set Monte Carlo Tree Search" (TCIAIG 2012), one tree across determinizations.
- **Hearthstone and other CCGs** (Santos et al. 2017, Zhang and Buro 2017, Świechowski et al. 2018, Legends of Code and Magic): the cut-off evaluation and a sensible rollout policy dominate; linear feature evaluations tuned by self-play are strong under tight time.
- **Multiplayer**: max^n against the paranoid assumption (Sturtevant and Korf 2000), best reply search (Schadd and Winands 2011); for Commander, pressure the leader, do not overextend into a wipe, avoid kingmaking.
- **Strong Commander play**: hold interaction up and spend it at an opponent's end step; answer by threat (engines, commanders, combo pieces, bombs over mana dorks); use mana fully; chump only to survive; wipe when the opponents' boards are worth more.

## From chess engines

| Technique | Here |
| --- | --- |
| Anytime iterative deepening | the tree search deepens each iteration and always has a leader (`brain/deep.rs`) |
| Time management | `brain/clock.rs`: a budget scaled by importance, a soft limit once the leader is stable, a hard limit within 4.5 s of the question |
| Alpha-beta | rejected: hidden cards make minimax over redealt worlds strategy-fused; opponents reply by policy in each world |
| Late move reductions | the root answers race and the field narrows ([Search](#search)) |
| Move ordering, history | untried answers come in the order of their mean advantage earlier this game (`deep::History`), the heuristic answer first |
| Transposition table | root answers that do the same thing are merged; no table across redealt worlds |
| Quiescence | a search never stops with a spell on the stack or inside combat (`sim::reached`) |
| Mate search | `brain/endgame.rs` ([Search](#search)) |
| Texel tuning | `examples/eval_tune.rs` fits `eval::Terms` to self-play results |
| SPSA | `examples/spsa_tune.rs` tunes `brain/knobs.rs` and evaluation weights by paired games |
| SPRT | `examples/bot_tournament.rs` with `SPRT=elo0,elo1` |
| Opening book | mulligan and land rules (`choices::keep`), ramp first (`knobs.ramp`) |

## Approach

Easy plays a land when it can, else a random legal answer that aims nothing at the wrong side. The other levels are one `HeuristicBot` with different `Settings` (`brain/sim.rs`): heuristics propose, a search on engine copies decides.

- A bot reads the table only through `Seen`: shared zones, its own hand, every count. It reads no teammate's hand either. It plays for its team.
- Every copy a bot searches has the hidden cards, coins and dice redealt (`Engine::redeal`), at every level, so no answer depends on a card the seat cannot know. `tests/game/brain_unseen.rs` asks for the same answer at tables that differ only in those.

### Clock

- Every decision ends within 4.5 s of being asked (`clock::DECISION_CAP`).
- A timed brain runs under a hard stop (`clock::Stop`). The server adds its deadline and a flag it raises when it stops waiting. Every loop checks the stop (`clock::stopped`); the endgame probe has its own stop of 0.4 s. An engine step that runs past the stop is halted inside (`mtg_core::halt`) and its world dropped.
- On a battlefield of 1,000 permanents or more (`clock::THRONG`) a decision ends within 1.5 s: a turn asks as many questions there as anywhere, and a longer look finds nothing more.
- An untimed brain has a limit too, counted in work and not in seconds (`halt::spent`, `clock::WORK`): a walk over a board or a pass over the layers counts by its length, so the thought ends at the same place in every run. One simulation may take a quarter of it. The dearest decision of a game of 61 turns at a table of four with 100 permanents takes less than half of it, 1.3 s. The whole of it is up to 13 s where an ability is looked up among thousands (`CARD='Oath of Gideon' combo_drill 'normal*1:combos=3' 9999 2 all`).
- A decision cut short answers with the best play found so far, else with what the heuristics said, else with an attack by all where that surely kills an opponent, else with the least the rules ask.
- A simulation whose one answer brings more than 1,000 permanents is scored where it stands (`Engine::set_reading`).
- The budget follows importance: up to 3× with lethal in reach, 2.5× over an opposing spell worth answering, 1.5× for combat and big spells, 0.5 to 0.6× for small plays.
- On a crowded board the tree search gets a smaller share (`clock::board_share`): all up to 30 permanents, proportionally less beyond, never under 0.35.
- An untimed brain searches by count and replays with its seed.
- A paced brain (`paced_brain`, `Settings::paced`) turns its clock into work (`Deep::work`): `PACED_WORK`, 1,300 applied answers a second, counted by `bot::applied`. The Delves simulator uses it: a simulated fight replays with its seed and costs a fifteenth of the untimed search. A live thought plays more answers a second than that now ([performance.md](performance.md), Bot thought), so a simulated fight thinks less than a live one.

### Worth of a position

- **Evaluation** (`brain/eval.rs`): life, cards, permanents and mana per team, the threat model's engine values, and interaction in hand at its hold value. A card that draws or makes tokens once is no engine. A permanent is worth more on the table than in hand.
- **Hold value**: 4 plus 1.6 per card in the opponents' hands, up to five cards. Wipes count 1.4 of it, counters 1.0, removal 0.8, fogs 0.6, burn 0.5, tricks 0.35; each further piece half the one before. Spending an answer has to beat keeping it.
- **Threat model** (`brain/threat.rs`): card traits read once from the rules (engines, tutors, counters, removal, wipes, burn, fogs, tricks, flash); a permanent's danger beyond its body; a player's threat (board, engines, hand, mana, life).
- **Whom to attack** (Normal by [the model of who wins](#the-model-of-who-wins); the others by `threat::danger`, `combat::aims`, `knobs::Rule` 113 to 116; Normal's without 113; `Knobs::aim` gives them to the levels that search ahead): with several opponents (`Knobs::archenemy`) attacks, burn and removal go by each one's chance to win, from what the winners of whole games had more of than the others: 0.45 a point of life, 1.7 a mana source, 2.0 a card in hand and 1.3 times the root of the board's worth, ten points for each factor e (`Rule::Contender`; a level that does not search ahead goes by the threat instead). An attack's worth is that chance times the damage that no blocker makes a loss, so blockers count by what they stop and not by their number (`Rule::Through`). A sure kill comes first, low life alone adds nothing. `mtg_engine::rivalry` (two rounds) adds retaliation (0.4 per point dealt to the seat's team) and a mild spread (0.2 per point past the least-hit opponent). The evaluation counts the opponents by the same chance, together as much as counted one by one when the decision was asked, so a simulation gains little by the end of a weak player and most by harm to the likely winner; against one opponent nothing changes (`Rule::Rivals`, `eval::facing`). One simulation chooses how to attack; another opponent is tried only when worth three quarters of the first (`Rule::Steady`). Nothing here reads who sits at a seat or which deck they play: equal boards are equal targets.
- **Walls** (`Rule::Walls`): a creature that cannot attack, or deals no damage, counts half its toughness.
- **Deaths and toughness** (`brain/leavings.rs`, `Rule::Leavings`; `Body::strength`, `Rule::Sturdy`): a creature that leaves something as it dies is worth less to kill and more to trade. One that deals damage by its toughness attacks and blocks by it, and a defender that may attack does.
- **What comes later** (`brain/later.rs`, `Rule` 98, 101 and 109 to 111): a position counts what is set for later turns and shows on no permanent, by one estimate of what an ability brings over the next two or three turns (`aim::use_worth`).
  - A turn on top, a turn to skip, another player's turn in the seat's hands, a loss set for a step to come.
  - Triggers that wait for a step and the cards they bring back.
  - The abilities of a permanent that wait for a state of its own (a Class's level, a stone harnessed, a Case solved, the charge of a Spacecraft, quest counters), in parts as the state comes.
  - The monarch, the initiative, emblems, energy and experience.
- **Needs** (`brain/needs.rs`): what a card is worth to the seat by its lands, colors and mana. It ranks the cards a question shows (found, kept, buried, discarded; a mana source counts more while lands are few), the land to play, spares given for new cards and cards put onto the battlefield from hand.
- **Reading rules** (`brain/rules.rs`): what a rule costs, waits for and does is read off its types, the effects inside choices, later triggers, replacements and granted abilities included. Tests compare the readings with the words of every corpus card file.
- **Tuning** (`brain/knobs.rs`, `eval::Terms`): policy constants and evaluation weights are parameters. A Texel or SPSA fit is kept only when it wins matches without losing suite cases. The hand-set weights stand.

### Search

- **Simulations** (Normal, Hard, Very Hard; `brain/sim.rs`): plays and targets are tried on redealt copies, played on by quick policies and scored by the evaluation. Responses settle the stack; combat plays run to the end of the turn. Hard and Very Hard also simulate attacks and blocks and play on through the next turn's combat.
- **Other seats in a simulation**: at every level they attack, block, assign damage and choose targets by the quick policies. For Hard and Very Hard they also cast, and answer every other question by the quick policies; a seat with a counter in its redealt hand counters a spell that threatens more than the counter's hold value. For Normal the others cast nothing and answer the remaining questions (modes, cards, yes or no) at random (`Settings::fair`, `Search::quick`).
- **Same luck** (`Search::luck`): every play of a decision meets the same luck, so a play never wins by the other seats' dice. A pass on an empty stack is worth the table as it stands.
- **Judged again**: a judgement cut short is judged again on a 250 ms clock (`Settings::quick`), and a planeswalker with nothing judged uses its first ability.
- **Endgame** (Hard, Very Hard; `brain/endgame.rs`): with an opponent in reach, each answer worth trying is played to the end of the turn in three redealt worlds; one that wins in all is played at once.
- **Limits on repeats**: a play made three times this turn (`REPEATS`) is not tried again, an ability that costs mana ten times (`SINKS`). After 40 plays in a turn (`TURN_PLAYS`) a bot makes no more priority plays.
- **Options on demand** (`brain/reading.rs`): working out what a seat may do is most of what a simulated answer costs, and in most windows the quick policies pass whatever is offered. A copy names the windows whose options it reads (`Engine::set_reading`): a rollout those where the quick policies may act and hold a card for it, the tree walk also the seat's own. At the others the engine offers a pass alone, so a rollout costs half as much and plays the same game.
- **Crowds**: a game in the head ends where it stands once the battlefield has grown by 120 permanents (`sim::CROWD`), because tokens that double with every trigger are worth enough by then.

The **tree search** (ISMCTS, `brain/deep.rs`; Hard with `Deep::LIGHT`, Very Hard with `Deep::FULL`):

- **Race** (`brain/race.rs`): the root answers race, the heuristic answer among them, with the policy's tap-out costs charged. Each round plays every answer still open in one redealt world, so answers are compared by their differences in the same worlds, which spread far less than their scores. An answer two standard errors behind the leader drops out, and at most 6, 4, 3 and 2 race on past 15, 30, 50 and 70% of the budget.
- **Tree**: below the root one tree is searched by UCB1. An opponent's blocks, and its counter reply when its redealt hand holds one, are minimizing nodes (paranoid reply). A node belongs to the seat that first chose there.
- **Rollouts** judge each seat's main-phase casts (`Search::judged`: the four costliest castable spells, the stack settled with counters). With more than two seats a rollout plays once round the table. A seat that casts nothing in a main phase uses a loyalty ability (`sim::walker_play`).
- **Overruling the heuristics**: the leader replaces the heuristic answer when it is one standard error of their difference better (`Deep::trust` 0, `Deep::doubt` 1). Spending interaction the heuristics keep, and attacks with more than two seats, need `Deep::guard` (0.05) more. An attack that dies to the crack back is vetoed when the heuristic's does not. Hard casts a permanent with no reason to wait although its look at the next turn, or the tree, sees nothing in it (`Rule::Late`).

### Targets and questions

- **Aim** (`brain/aim`): what a targeted card does to its target is read from its rules (`Aim::Good`, `Bad` or `Either`): a tally of what its effects, static changes, triggers and granted abilities give and take, and for whom. One side has to outweigh the other 1.8 times, so a drawback on a gift does not turn it. A card that pays its caster for the creature's death, a bonus that goads or a Vow is `Either`, and the search decides those.
- **Sides**: `targets::rank_targets` keeps a gift on the seat's own side (teammates and the boss's side included) and harm on the other while a legal target is there, at every level and with the clock run out. A card that finds targets only on the wrong side is held: `aim::misaimed` drops it from Easy's offers, the rollouts and the tree, and a judged play must gain `aim::MISAIMED` (20) more. The same reading aims copies, redirected spells, abilities and moved Auras, and picks the host of an Aura that enters without a target (`aim::placed`). Draw, life, scry and surveil effects aim at the own side first.
- **Burn** of a known amount goes at what it kills, then at a player, then at what it only scratches. A player it may kill is tried beside the creatures ranked above.
- **Sets of targets** (`targets::likely`, `Rule::Sets`): a spell with any number of targets is tried at a few of them beside all, in the tree search and its rollouts too. An amount shared among targets is answered whole: a player it kills, the creatures and planeswalkers worth most that it can kill with the rest at a face, or counters on one, two or all.
- **Modes, costs and X** (`brain/questions.rs`): modes are tried in sets, without those whose target is only on the wrong side; modes that cost mana with every set the mana pays for (`Rule::Priced`). Optional costs go by the engine's index, a gift to the opponent who threatens least. A simulation, a rollout and a tree node look at the modes and extra costs of a play instead of drawing them, and X takes all the mana. A number of a short range is tried at every step.
- **When a question is judged**: what a trick does in combat, and what the modes and costs of an instant do, at the end of the turn; so are a target and an X (`Rule::Reach`) chosen before the seat's own combat.
- **Order**: triggers, replacement effects and cards put back are compared in more than one order.
- **What to give up**: a sacrifice or discard gives up the least. The least valuable permanent is compared with the most valuable ones, which may pay more. A copy, and the legend that stays, is the one worth most to the seat.
- **Names** (`brain/naming.rs`): names, creature types and colors come from the cards in sight; a color choice names the color of the opposing spell on the stack.
- **Payments** (`brain/choices.rs`, `brain/mod.rs`): `Auto` when the game can pay; a cost only an announced mana ability pays (`PayOptions.announced`) activates the first such ability and is asked again. Life the next attacks can take is not paid.
- **Dice, piles, sectors** (`brain/choices.rs`): a reroll takes dice below the middle face (`R706DiceOptions::favoured`); a roll to ignore is the lowest for the own side, the highest for an opponent. Blockers as piles spread the survivors (`R509PilesOptions::spread`); sectors spread in turn (`P170aSectorsOptions::spread`); cards parted for an opponent are parted evenly. The random bot answers within bounds.
- **Opening hands** (`choices::keep`): seven cards keep three to five lands, or two with a spell of mana value two or less; smaller hands keep two to their size less two. After two mulligans only a hand of six or more cards goes back, with at most one land or lands alone. The fourth new hand is kept whatever it holds, also where new hands are free without end (`MOST_NEW_HANDS`).

### Combat

Attacks (`brain/combat.rs`, `brain/clash.rs`):

- Only the attacked player's untapped creatures block. Who may block whom is asked of the engine's rules, in simulations too (`Rule::Evasion`).
- A kill that no block stops is made (`combat::sure_kill`) unless the others kill the seat for it. What it does not need attacks the next player.
- A creature that the aimed player's blockers hold off goes at a player who is open to it while the crack back stays under half the seat's life. A creature whose staying home lessens no attack to come does not stay for it (`Rule::VainGuard`).
- An engine or a commander stays home where a far lesser creature stops it.
- The attack is weighed as a whole (`Rule::Clash`). From nobody and from everybody at each opponent, one creature at a time is sent, kept or aimed elsewhere while that gains, against defenders who block for the most they can get, up to three on one attacker. A kill counts by life, the damage of one commander or poison. The seat then faces the hardest of the next attacks and half of the others', less what the creatures left at home hold back. Normal plays that attack when it is clearly worth more than its own; the searching levels try it first.
- An ability that takes a blocker out of the way is judged by the attack it opens (`Rule::Openers`), a second combat by the end of the turn.
- Hard and Very Hard play the attacks and blocks that come into question on and compare where they end, Normal only in Two-Headed Giant and while several opposing teams are in the game (`Search::compares_fights`, `Settings::combat_search` and `melee`). Among several teams its own life also counts half as much again (`Rule::Beset`), as each opponent may come for it. Of attacks that send alike creatures at the same players one is played, and a choice of one is not played at all (`combat::Compared`).
- An attack that gives up a gift or a truce is judged with it (`brain/truce.rs`, `Rule::Truce`).
- Under an attack tax a declaration is cut to the mana the seat surely has (`bot::affordable_attack`).

Planeswalkers (`brain/walkers.rs`, `Rule::Walkers`, `Rule::Guards`):

- A battle of the seat's own side is attacked by the fewest creatures that take it out and are not eaten on the way, when it is worth more than their damage to the player and no player dies. So is an opposing planeswalker while one side opposes the seat.
- A planeswalker is worth the next three uses of its best ability as `aim::use_worth` reads it.
- With several opponents planeswalkers are left alone: the others gain as much as the seat that pays for it.
- A search weighs that attack, one with every other creature at the player and one at players alone. A planeswalker under attack counts what it is worth when the seat blocks.

Blocks:

- A loss is graded by how far past lethal it is, so several blocks are built toward survival. The tenth poison counter and the last damage of a commander are deaths too (`Rule::OtherDeaths`). A seat whose blocks still leave it dead looks at more of them than its budget of forecasts allows (`Rule::LastStand`).
- Two creatures block together when that kills, three when two do not (`Rule::Triples`); the better of the blocks with and without such gangs is made. What regenerates for open mana is no loss (`Rule::Regrowth`).
- Blocks in a simulation are chosen by arithmetic (`brain/reckon.rs`, `Rule` 73 and 74): one attacker's damage is shared out and each strike counted instead of played out.
- **Combat damage** (`combat::assign_damage`): damage too small for every blocker kills the set of them worth most. An attacker that may ignore its blockers does so when that wins or is worth more than the blockers.

### Priority and mana

- **Interaction policy** (`brain/priority.rs`): a main-phase play that taps below a held counterspell pays its hold value (a quarter for removal and tricks), shared among the opponents and never for a mana source, unless the hand would overflow. Instant-speed answers and flash wait for the opponents' turn. For Normal a play at sorcery speed that takes the mana of an answer in hand has to beat half the answer's worth.
- **Abilities** are plays like spells. A crew or animation before combat is judged by the end of the turn. At an opponent's end step an ability that loses nothing is played. An ability that costs mana is used as often as the mana allows.
- **Plays that change nothing** (`table::same_table`, `Rule::Undone`): an ability used on an empty stack that leaves the table as it is in three redealt worlds is neither proposed nor searched for, unless it shows hidden cards. A Vehicle that is a creature already is not crewed. An Equipment that lies on a creature is moved once in a step.
- **Order of plays**: Normal casts two or three spells that use the mana better than the best one, the spell that another profits from first, and without a land the one that finds cards first. What grows as a land enters is cast before the land. The land on the back of a card is played too, one that is a spell on its front only while the lands out do not pay for what else the seat holds.
- **Judged by what follows** (`brain/openings.rs`): a spell that makes mana, or a play that lets a card be cast from elsewhere, is judged with the best card it opens, and so are its modes and targets. An Equipment moved before combat, and a sorcery that lasts for the turn alone (a stronger team, another combat), are judged by the attack they make.
- **What is lost anyway**: what a fight or a spell on the stack costs the seat anyway is no price of an answer. The life after it is compared with the life after a pass.
- **Restraint**: a spell with X waits for X of three until the ninth land. A table where the seat has most of the power is not swept (`wipes_own`). A repeated process is judged one round at a time.
- **Searches for lands** (`brain/searches.rs`): a permanent given up to find a land (Evolving Wilds, Krosan Verge, Wayfarer's Bauble) is used in the seat's own main phase as soon as nothing is lost by it, first for a color the hand lacks. One that taps for mana or asks for mana waits for the second main phase. A land that makes no mana counts as no mana source. The simulation still holds it back when an opponent gains by it.
- **Spare mana**, in the second main phase and at the end step before the seat's turn. An answer in hand keeps its mana. The rest goes:
  - on cards that replace themselves, a permanent whose worth the evaluation does not see (`last_chance`), an artifact with nothing left to do (`cashed_in`), an idle Equipment and a planeswalker's ability that costs nothing;
  - on putting a card out of reach aside for a later turn (`brain/aside.rs`: foretold, plotted, or suspended when that is not much slower than casting it) and cycling a spare card;
  - on what no zone shows (`brain/untold.rs`): a card searched onto the top of the library, a look at the next draws once a turn, a card back from the graveyard, a trick that draws.

### Combos

`brain/combo` reads the known combos of two and three cards ([data-sources.md](data-sources.md#known-combos)): `table` holds them by card, `decks` tells what is left of each deck, `combo::near` says how near a player is to one, `plan` and `rounds` find a way through the seat's own and `going` aims it.

- **Which count**: a combo that wins counts whole, one that needs more than its cards seven tenths, mere value nothing. One that goes on without end counts seven tenths beside an outlet (a card that turns endless mana into damage, cards or creatures) on the table, in hand or in a known deck, a tenth in a known deck without one, three tenths where the list is not known.
- **What is there**: the player's permanents, graveyard, cards face up in exile, commanders in the command zone, revealed cards and what they have on the stack; of the seat itself its hand and which cards its library still holds. A card in the wrong zone, or a commander's colours that shut one out, end the combo.
- **What is missing**: at most one card. Hard and Very Hard know every deck list, Normal those the table shows (the house rule `open_decks`, an unchanged precon: `SeatBrain::set_lists`), Easy reads none. From a known list the seat counts the copies of the missing card and the tutors not seen yet, in hand and library together; a card the list does not hold, or that is spent, ends the combo. Without the list the card is there as often as decks with the others hold it. Which unseen cards lie in hand, the library's order and face-down cards are read at no level (a card face down counts among the unseen ones of a known list): tables with the same lists that differ in the hands give the same nearness and the same answers (`tests/game/brain_combos.rs`).
- **The mana**: each one the player lacks leaves three quarters of the chance; mana spent this turn is back in the next.

A combo that lay whole before an opponent for a turn, with its mana, and was left alone keeps 65% of its chance.

Every search deals the unseen cards of each player anew from their real hand and library together (`Engine::redeal`), at every level: a wipe or a counterspell comes there as often as the list still holds one, so nothing else is added for them.

**The seat's own.** With a combo whole and paid for, the seat looks for the plays that win in redealt worlds: its cards in some order, or a few turns of the pieces (casts, abilities, the tapping of what makes mana) after which it has more of something and can do the same again. It goes round until the opponents are dead, or up to 100 times for mana, creatures, cards or life, the engine's shortcut running the rounds where it offers one ([Loops](#loops)). While it goes off its effects aim at its own pieces and it names a card its library does not hold. With 12 mana floating it looks for what to spend it on: a play that wins, a permanent whose ability then kills over and over (Walking Ballista), else the play that hurts most or finds the most cards. The look is bounded by its work, not by the clock: 120 simulations to find a round, three looks in vain a turn and five a game with the same pieces, and fewer rounds where each takes longer than the last.

`combo_drill <level> [combos] [seats] [W|E|all]` lays the most played combos before a bot, on the table or with `HELD=1` in hand, and lists those it does not win with. Where no round on an empty stack is found, the seat looks for one in which a play answers its own spell or ability, and holds priority for it; a combo that adds combats is played out by attacks ([Combos that need a reply, and combats](#combos-that-need-a-reply-and-combats)). The drill's table has one creature for a combo that wants something more, no artifacts or hands of the opponents, and a library of lands with Thassa's Oracle and Walking Ballista in it (`BARE=1` leaves them out).

The square of the chance to have one whole soon is the player's peril: a dozen faint chances of a lone card say nothing of who wins. What hangs on a card is the peril it takes along. Each use is a rule that can be left out alone; the knob `Knobs::combos` puts them in play (1 all, 2 those on the combos of others, 3 the seat's own; [Known combos](#known-combos)):

| Rule | Use |
| --- | --- |
| 117 `Nearing` | the threat of a player and whom to attack |
| 118 `Pieces` | an opposing permanent counts by what hangs on it |
| 119 `Stops` | a spell counts by the combo it completes, a tutor by the card it finds |
| 120 `Kept` | an answer in hand is worth more (`Knobs::hold_combo`) |
| 121 `Timely` | an instant waits while a card lacks |
| 122 `Assemble` | the seat finds its missing card, holds what is cast last, and plays the casts, or the round of abilities over and over, that win in two redealt worlds |
| 123 `Shield` | the seat's own pieces are not given up |
| 127 `Echo` | the seat answers its own spells and abilities, and takes what its combo offers as the simulation did |
| 128 `Assault` | a combo that adds combats is played by attacks |

The model of who wins ([below](#the-model-of-who-wins)) reads for every side the chance and the peril of `combo::near`; the best line that is whole and paid for, that lacks a card, that lacks mana and that lies on the table; the copies of the missing card and the tutors the known list still holds (`decks::unseen`); and how likely the others hold an instant answer with the mana open for it. These are apart from the board: a player one card short looks weak in everything else. It is fitted on games with a pilot at the table (`examples/who_wins`), because bots alone seldom carry a combo out and teach that nearness means little.

### Loops

`loop_answer.rs`, every level. A loop that never ends and asks no one to act is a draw. Otherwise one iteration is worth the seat's tokens and life gained plus the opponents' life lost, less the opponents' gains; tokens of a legendary name count nothing. A worthless loop stops.

A worthwhile loop runs until the seat has what it can use (`brain/wanted.rs`, `Rule::Rounds`):

| The loop | Runs |
| --- | --- |
| Takes life from an opponent who has some | until it is gone, with rounds to spare |
| Makes tokens | until they win the seat's next attack with every opposing creature blocking one (within 100 rounds), else until six of the name are there (`FEW`) |
| Only gains life | 100 times |
| Any, in a simulation | 20 times at most |
| Any, for a Delves boss | `BOSS_LOOP_CAP` (5) at most, and never as a draw (`loop_answer_in`) |

- A round that costs the seat life is paid for with at most half of it, unless the loop wins first.
- A loop that grows without end runs once a turn: offered again it is stopped and the "you may" that drives it declined (`declined`).

No loop goes on for ever, whether or not the engine sees it (`Again`):

- An offer is declined once the seat has taken it three times in the same position in a turn, or 30 times from sources of one name (10 in a simulation). Those after which the opponents have less life and library left than before do not count, so a loop that wins runs until it has won.
- An offer that taking one brings back, seen by the triggers it sets off, ends as a loop the engine offers does: with enough tokens, after six rounds that make none and turn no card of the library, before half of the seat's life or library is spent, or with 30 triggers of the name waiting (`WAITING`). Twelve Ondu Spiritdancers that are enchantments each trigger on every copy.
- The same holds for an ability that tokens made this turn use one after the other (`Again::used_up`).
- A source that must be given a target or an object (a Venser, Fervent Forger that copies an opponent's Venser) is given another one on that side after 30 rounds in a turn on objects of one name; without another on that side it goes on. For a target the bound is five when each round has a new source and leaves what the last one took in play; removal that clears a table of tokens is no loop.
- A trigger that comes back while the ones before it still wait on the stack (two Black Bolts, Inhuman King that aim at each other) leaves no player priority in between and is aimed elsewhere after three (`circling`, simulations too).
- Ten attacks of a seat in one turn that take no life, library or permanent from an opponent (`ATTACKS`) are its last: from then on it attacks only with what has to, so combats that bring each other end.

Of twenty or more equal triggers that ask the same yes, option or mode (`brain/together.rs`) the seat thinks over every tenth and answers the others alike, unless it lost life since or has ten cards or fewer left. Targets are chosen one by one. A seat that passes while twenty or more equal triggers that aim at nothing wait to resolve (`Engine::equal_on_top`) lets ten of them go, or an eighth of a larger crowd, before it thinks again: sooner when half its life is gone or its hand changed, and not within its own combo.

### Boss seats

- **Spotlight** (`brain/spotlight.rs`): each boss-side seat attacks and targets the hero it eyes by the engine's rule (`mtg_engine::spotlight_aim`: `attack_aim`, `target_aim`), so bots and the log's `Event::FocusShifted` read one rule. Candidates at another hero are dropped (`combat::keep_bound`, `targets::rank_targets`) except for the engine's exceptions ([delves.md](delves.md), Spotlight). Blocks stay free.
- **Satchel** (`brain/satchel.rs`): each Satchel card waits for its cue (`mtg_core::cue::SatchelCue`), set per card in the content (`cue`) or built in by name for the Drowned Spire. A reusable card's recast waits once its tax passes twice its mana value (two more for an urgent cue) or, for a calm cue, while the hand has a castable spell at least as big.

### Common sense

Rules against plays no person would make are numbered in `knobs::Rule`, each with a line on what it does. A new rule takes a new number there and is read with `follows(Rule::Name)`. Tools switch them by settings (`examples/config`):

- `sense=<n>` plays only those up to `n`; `without=<n>` leaves one out, so one rule is weighed among all the others; `only=<n>` plays one past 79 alone beside those before; `pack=<n>` leaves a group out whole (`knobs::pack_of`).
- `with=<n>` switches one on that is off, beside all the others, and may be given several times (`normal*1:with=136,with=138`).
- A number that names no rule is refused.

A rule stays when neither the games won nor the opponents outlasted lie below even with their whole 95% interval and the lower end of the opponents outlasted is above 48%. It is a gain when a share lies above even with its whole interval.

Cards of the pool that offer or ask something of the seat, by kind:

| Kind | Cards | What the bots do |
| --- | --- | --- |
| Attacks given up for a gift | 5 | `Rule::Truce` |
| Pay, or no attack | 4 | the attack is cut to the mana the seat has |
| Counters that goad or protect | 2 | the search decides |
| Tempting offers | 7 | the search decides |
| Vows and suits | 10 | the search decides (`Aim::Either`) |
| A turn skipped for something | 10 | `Rule::Due` |
| A loss at a step to come | 12 | `Rule::Due`; a Pact is paid |
| Extra turns | 45 | `Rule::Due` |
| Exert, enlist | 32 | `Rule::Effort`, off |
| Unleash | 17 | the search decides |
| May stay tapped | 46 | the search decides |
| An opponent chooses between two harms | 47 | the search decides |
| The seat's lands stay tapped | 5 | `Rule::Bound`, off |
| The seat casts no more spells this turn | 6 | `Rule::Bound`, off |
| Pay to end or ignore an effect | 16 | `Rule::Relief`, off |

## Measuring

All programs are examples of `mtg-testkit` (`cargo run --release -p mtg-testkit --example <name> -- ...`); the head of each file lists its arguments and variables.

| Question | Program |
| --- | --- |
| Does a level answer hand-made positions well? | `bot_suite [level]` |
| Is a change stronger? | `bot_tournament` |
| Does it still make plays no person would make? | `bot_sense` |
| Which plays at priority does it overlook? | `play_gaps` |
| Which cards does it never play? | `unplayed` |
| Which moves would win more often, whatever the bots' own lists say? | `bot_gaps` |
| Are its targets, modes and other questions answered well? | `question_bench` |
| Do the combat rules change declarations, and for the better? | `combat_gaps` |
| Does more search, or another search, pick better? | `search_bench` |
| What does the evaluation not see? | `eval_blind` |
| How true is the evaluation's judgement of every seat, and which falls does it not see coming? | `judgement` |
| Who wins from a position, and does the model tell better than the evaluation? | `who_wins` |
| Where is another play close to the bot's the better one, and can a model of pairs tell? | `pairs` |
| Where does the time of a long game go? | `long_games` |
| How long does a bot think among thousands of permanents? | `crowd_thought` |
| Where do the seats of a deck that wins little lose, turn by turn? | `deck_lives` |

### Levels by name

- `<level>*<share>[:<setting>=<value>,...]` thinks what the level's clock buys at a live table times `share`, whatever the machine's load (`veryhard*1` against `veryhard*0.25`, `hard*0.3` against `hard*0.3:without=70`). `<level>@<share>` thinks on the clock times `share`. The settings are those of the rules above, the policy constants, the tree search and `windows`.
- The tournament also takes `plain-<level>` (without the common-sense rules), `sense-<n>` (Normal with those up to `n`), `main-<level>` and `old-<level>`. `old-<level>` plays the frozen brains of `examples/legacy_brain`, in `bot_suite` too. `main-<level>` is no older bot: it is the present level with three settings at zero (`archenemy`, `rival`, `spread`).

### Windows

A bot whose own combo needs a reply to its own spell or ability holds priority for it (`SeatBrain::holds_priority`): at a live table it turns Full Control on before that spell and off after the reply. Else a live table asks a bot, like any seat without stops, at its own main phases, as attackers and blockers are declared and with another seat's object on the stack, and passes for it everywhere else; the head of `mtg_testkit::windows` has the exceptions. Tests in `mtg-server` hold this rule and the table's own together, for Spirits too.

A bot that reads the table (Normal and above) also holds a stop at the end steps of the others (`END_STEP_STOP` of `mtg-server/src/bots.rs`). It thinks at the one before its own turn (`brain::windows::before_its_turn`), with the heuristics alone, and passes at the others. A pass there goes out at once, so the table keeps its pace and shows nothing of the bot's hand; a play waits like any other (`tests/it/bot_end_step.rs`).

Games that measure bots use these windows, because a bot that waits for a moment it is never asked at never plays what it kept for it.

| Plays with the windows of a live table | Asks at every priority |
| --- | --- |
| The tournament and the slip counter (`WINDOWS=all`: every priority; the slip counter then lists what the seats play where a live table asks no one), `eval_tune`, `search_bench`, `spsa_tune`, `delve_sim`, `brain_matches`, `brain_searches`; elsewhere `PlayOptions::auto_pass` | The suite, whose positions name their own window (four of 190 stand at an opponent's end step, where a live table asks no one); the fuzz and smoke games, which are there to reach every rule of the engine (`windows_games` plays them both ways); the clock, side and loop tests |

### Suite

`brain/suite.rs` holds hand-made positions with their acceptable answers. `bot_suite` scores each level and theme; `tests/game/brain_suite.rs` holds Normal and Hard at 90% or more.

### Matches

- `bot_tournament` plays each deal twice with sides swapped, so equal brains score exactly 50%. About three deals in four go to the same seat whoever plays it, so win rates between bots show judgement only weakly.
- `SPRT=elo0,elo1` stops at 5% error rates, on the scores of the deals played both ways (`match_stats::Pairs`), and in a pod on how often a seat of one side outlasts one of the other.
- Modes: `1v1`, `duels` (the duel decks and themed Commander decks in turn), and with four seats, two per side, `pod` (the duel decks), `cpod` (random Commander decks), `precon` (the real Commander precons of the local card data) and `tables` (the decks of `bot_sense`). `DECKS=interaction` pairs the interaction decks (`Duel::INTERACTION`) with every duel deck, `DECKS=auras` the Aura deck with those that hold Auras.
- In `precon`, `<KIND>=<n>` swaps that many cards of a kind into each deck, so a rare kind comes up often enough to measure (`WALKERS`, `LEAVES`, `STURDY`, `TRUCES`, `TURNS`, `STAGES`, `CROWNS`, `STORES`, `OPENERS`, `AGAINS`, `TOPS`).
- The summary gives Elo with a 95% interval, the longest answer of both sides, what the searches did and how well the evaluation names the winner (`examples/probe`), the budget-cut judgements and the search overrides (`deep::tally`).
- `MISSED=1` simulates every main-phase and end-step pass of the strong side and counts the plays that beat it (`MISSED=fast` planeswalkers only, `MISSED_SHOW=1` names cards).
- A gain is shown when the SPRT accepts it or the 95% interval of the score lies above 50%, without a lost case of the suite. An even result is no gain; the tables under [Measured](#measured) say what stayed all the same and why.
- A rule is measured on seeds it was not made on. Seeds below 1,990,000 are used.

### Whom bots attack

`aim_watch play <mixed|alike> <level> <games> <first seed> <threads> <out.jsonl> [<other level>]` plays four-seat pods and writes for each attack every opponent it could go at with their threat, blockers, life, hand, mana and recent damage, whom it went at, and who won; `report <out.jsonl>...` reads them. `mixed` seats a precon, a tuned deck with ramp, engines and blockers, and two bots with other precons, `alike` four precons. With another level it is a match, each deal played both ways. `aim_watch guest <peaceful|leading> <level> <former level> <games> <first seed> <threads>` seats one player who attacks nobody, or who leads on the board from the start, beside three bots of each level in turn and tells how often they go at it beside an even share.

### Questions and searches

`question_bench` counts the questions beside priority and combat by kind and plays a share of them out against random legal answers in the same redealt worlds. With `VERSUS=<config>` a second bot is asked every decision too, and where the two differ both answers are played out. `REFUSED=1` plays out what a rule of the bot's own put aside against the pass.

`search_bench` plays out every root answer of positions from Normal's games in the same redealt worlds and credits each search what its pick gains over the heuristic answer there, in points of a hundred, with its rollouts and time.

### Sides

`tests/game/brain_sides.rs` casts every Aura and single-target spell of the corpus and the drafts that helps or harms at three tables (an equal creature on each side, a far better one opposite, one only on the wrong side), at every level, judged and with the clock run out. None may go to the wrong side but for its `EXCEPTIONS`, each with a reason. Its ignored `measure` writes the list (`MTG_SIDES_OUT`, `MTG_SIDES_LEVELS`).

### Overlooked plays

`play_gaps <pod|duel|giant> [level] [games] [first seed] [threads]` counts, per 100 games, the turns in which a seat had a play of a listed kind and made none (`SHOW=<n>` names cards).

### Unplayed

`mtg_testkit::unplayed`, `unplayed [cards] [config] [threads]`: each of the most played cards is held in hand, and each permanent laid on the table, at five tables (even, ahead, behind, early, a pod) where it can be paid and has something to aim at on both sides. It lists by what the rules do the cards never cast and the abilities never used.

- `WHY='<name>'` shows what the bot makes of each play of a card.
- `RATCHET=1` writes what Normal used into `crates/mtg-testkit/tests/fixtures/unplayed.tsv`. `tests/game/unplayed.rs` fails when a card or an ability it used is no longer used, a slice of it in each gate.

### Slips

`mtg_testkit::sense`, `bot_sense <pod|duel|giant|precon> <level> [games] [first seed] [threads]`: plays precon, themed and random decks and counts, per 100 games, the plays no person would make. What an answer leads to is played out in three worlds redealt from what its seat knows, and a slip counts when it shows in each, so no bot is blamed for a card or a coin it could not foresee.

- `SHOW=n`, `ONLY=<slip>` and `TRACE=<seed>` show them; `SENSE=0` plays without the common-sense rules and `WITHOUT=70` without that one (the suite too).
- `precon` seats the real Commander precons, each once a round (`DECK=<name>/<name>` seats those named in turn), and adds a line per precon with its wins, the share of opponents it outlasts and the round its commander comes down. `LOG=<dir>` writes each game out as a player would retell it.

### Overlooked moves

`mtg_testkit::overlooked`, `bot_gaps <duel|pod|giant|precon> <level> find [games] [first seed] [threads]`: samples decisions of every sort from whole games and asks of each whether another answer wins more often. The answers come from the engine's options (`wide`: every attacker at every defender, groups and splits, every play offered, targets, modes, numbers, cards, then random ones), never from a list of the bots, and the bots' evaluation has no say.

- A race narrows the field in the same redealt worlds by plain games of three rounds of the table, told by who stands better. The winner is played to the end of the game by the quick policy in fresh worlds, up to 96. It is a finding at 2.5 standard errors.
- `... confirm <file>...` plays findings again by Normal's games in worlds of their own. Under half hold there, so a finding counts once it does.
- Each finding has the decision, the bot's answer, the better one, the gain with its 95% interval, the evaluation's opinion, a command that shows it again (`show`), a kind of move and a cause: A in no list, B judged lower, C cut by a rule, margin, window or the clock.
- `... rank <file>...` adds up what each kind costs, a decision counting for all of its sort in the game.
- `... <mode> normal planted` checks the finder with planted gaps: games without the common-sense rules, decisions the rules answer otherwise, the two answers compared directly, and whether the finder finds a better move where the rules know one. `examples/gap_positions.rs` prints which level makes the better move in hand-made positions.
- What it cannot see: a move whose use the policy that plays on does not know (a foretold card is never cast from exile), and a gain under about ten games in a hundred.

### The same game again

A bot game depends on its seeds alone, whatever its thread has played before. What a thread keeps of a card (`brain/kept.rs`, `Facts`) is keyed by the card's rules, not by its name, and what a brain lends to its thread (`lent`, `lent_ref`) is given back also where a halted answer unwinds. `who_wins same <first seed> <games> <threads>` plays each game alone and after others and names those that differ; `tests/game/brain_same.rs` does it for a few, after halted games too. An answer that is given up for its time does what the rules require, a forced attack included (`brain::given_up`).

### Clock tests

`tests/game/brain_clock.rs` plays timed Hard and Very Hard games and asserts that every answer ends within `clock::DECISION_CAP`, and that an answer stopped 60 ms in (or by the flag) runs at most 250 ms past its stop.

## Measured

Intervals are 95%, over deals played both ways; "equal work" is a paced level (`*<share>`). "Outlasted" is how often a seat of one side outlasts an opponent. Each result compares a level with itself without the thing named, unless it says otherwise. Results not said to have the windows of a live table come from games that ask at every priority: they compare the policies at such a table, where a play kept for an opponent's end step gets its moment.

### Suite scores

| Level | Suite (194 cases, untimed, seed 7) | Abilities (11 of them) | Overlooked plays (36) | Questions of a play (31) | Combat (37) |
| --- | --- | --- | --- | --- | --- |
| Easy | 34% | 5/11 | 7/36 | 8/31 | 17/37 |
| Normal | 96% | 11/11 | 36/36 | 31/31 | 31/37 |
| Hard | 93% | 11/11 | 34/36 | 31/31 | 30/37 |
| Very Hard | 93% | 11/11 | 34/36 | 31/31 | 30/37 |

The longest Very Hard answer in the suite is 1.1 s.

The 15 cases of combos stand beside these: Normal answers 4 and Hard 7, both all 15 with `combos=1`.

### Level against level

- Hard scores 61.6 ± 3.8% against Normal in duels (138 deals: 102 split, 34 won both ways, 2 lost both ways), Very Hard 48 ± 7% against Hard (30 deals).
- Against the legacy brains of the same level on the interaction pairings, untimed: Hard 1v1 59.1% over 232 games (+64 Elo, SPRT H1 accepted); Normal and Very Hard are even.
- Real precons, Normal, 394 pods: the weakest are Built From Scratch (C14), 1 win in 26, and Counter Intelligence (EOC), 0 in 16, where a seat wins 25%. With 182 precons and few games each, no other result stands out from chance.

### Aim over the pool

4,003 castings of cards that help or harm, both creatures there (without `brain/aim` → with it), and the cards cast with only the wrong side to aim at:

| Level | Wrong side, judged | Wrong side, clock run out | Cast with only the wrong side |
| --- | --- | --- | --- |
| Easy | 1392 → 0 | 1392 → 0 | not offered |
| Normal | 491 → 0 | 1319 → 0 | 306 → 2 (Attempted Murder, Goblin Negotiation: all of twenty lands in X) |
| Hard | 424 → 0 | 1319 → 0 | 47 → 0 |
| Very Hard | 369 → 0 | 1319 → 0 | 101 → 3 (Corrupted Conscience, Unwilling Recruit, Goblin Negotiation) |

With `DECKS=auras`, Normal scores 50.3% against Normal without `brain/aim` over 600 games: the aim costs no strength.

### What the search is worth

Race, options on demand and combat damage together (SPRT accepts the gain unless noted):

| Games | Score | Deals |
| --- | --- | --- |
| Hard, Commander pods, on a clock (0.4 of a live one) | 61.0 ± 7.6% | 68 (23 with the combat damage) |
| Hard, duels, `DECKS=auras`, equal work | 55.7 ± 4.2% | 70 |
| Hard, duels, the combat damage alone | 52.7 ± 2.1% | 164 |
| Very Hard, duels, equal work, the race alone | 52.4 ± 4.0% (undecided) | 84 |
| Hard, four-seat pods of the duel decks, equal work | 58.2 ± 7.7% (undecided) | 49 |
| Hard, four-seat pods of the duel decks, on a clock (0.4 of a live one) | 54.9 ± 7.1% (undecided) | 92 |
| Hard, four-seat pods of real precons, on a clock (0.4 of a live one) | 55.9 ± 8.3% (undecided) | 68 |

The last two rows were played with an evaluation that counts several opponents as one (`Weights::rivals`), which the bots do not have. With the evaluation they have there is one small sample for the pods of the duel decks on that clock: 45.8 ± 9.7% (36 deals).

- **Time saved**: on a live clock the mean answer in duels falls from 251 to 56 ms for Very Hard and from 92 to 30 ms for Hard, because a race ends once it is decided, and Hard's in Commander pods from 123 to 91 ms.
- **What time buys**, four times the work against one: Very Hard in duels 53.7 ± 3.6% (150 deals), about 13 Elo a doubling; Hard in four-seat pods 56.4 ± 4.8% (179 deals), about 22 Elo a doubling.
- **What limits the search in duels is the evaluation**, not time: a quarter of the budget picks the same answer in 86% of the searches, the heuristic answer stands in 86%, and the best root answer is worth 0.3 ± 0.2 points of a hundred more than it. The evaluation names the winner of a duel in 46% of the positions before turn 12 and in 57% from then on.
- **In Commander pods it is rollouts**: the best answer is worth 1.7 ± 1.5 points more, and Hard's clock pays for eight rollouts among four answers.
- In timed Commander pods 4 to 18% of Hard's priority judgements run out of budget; the fallback still finds a play in 94% of them.
- **Redealt worlds cost Normal little**: against the same bot simulating at the real table, whose coins and hidden cards it then foresees, it wins 47.3 ± 3.7% of the four-seat precon pods and outlasts 48.1 ± 2.3% (200 deals), and not one of 500 duel deals changes its result. A move takes 1.64 ms of processor time on average against 1.57.

### Strength of the rules

All rules past 52 and the windows of a live table together, against the same level without them (`sense=52,windows=bare`), precons at equal work. Fixes both sides share are not in these numbers.

| Level | Games | Won | Opponents outlasted | Deals |
| --- | --- | --- | --- | --- |
| Normal | duels | 55.6 ± 1.6% | | 799 |
| Normal | Commander pods | 57.0 ± 2.6% | 53.1 ± 1.6% | 599 |
| Hard (`hard*0.3`) | duels | 54.4 ± 2.5% | | 297 |
| Hard (`hard*0.3`) | Commander pods | 52.4 ± 4.2% | 49.0 ± 2.7% | 149 |

By group, on precons unless said; "swapped in" counts the cards of the kind put into each deck:

| Rules | Games | Won | Opponents outlasted | Deals | |
| --- | --- | --- | --- | --- | --- |
| Overlooked plays (53 to 59, from 90), against `sense=52` | Normal, `duels` | 51.6 ± 1.1% | | 1,000 | gain |
| Of these, half the worth of a held answer (94) | Normal, `duels` | 51.4 ± 0.9% | | 800 | gain |
| Asked at the end step before its turn, against `windows=bare` | Normal, duels of every pairing | 51.1 ± 0.6% | | 2,000 | gain |
| Combat (80 to 86) | Normal, duels (`DECKS=all`) | 55.8 ± 2.7% | | 400 games | gain |
| The same | Hard at 0.3, duels | 52.5 ± 3.4% | | 160 games | undecided |
| Truces (89) | Normal, pods, 3 swapped in | 51.5 ± 1.2% | 50.5 ± 0.4% | 300 | gain |
| Turns and losses to come (98) | Normal, pods, 6 swapped in | 51.5 ± 1.9% | 51.1 ± 1.0% | 300 | gain |
| 73, 74, 87 to 89, 98, 100 to 112 | Normal, pods | 53.5 ± 2.8% | 50.7 ± 1.6% | 300 | gain in games won |
| The same, on a live clock | Hard, pods | 53.5 ± 4.4% | 50.9 ± 2.9% | 200 | kept |

The other groups play even and stay for the positions they mend and the slips they prevent. For Normal in 200 to 400 deals: the common-sense rules (49.2 ± 1.3% in duels), sets of targets, modes that cost mana (not one deal of 227 differs), an X judged by the attack, walls, damage by toughness, and rules 87, 100 to 112 by group (the lowest is what no zone shows, 49.2 ± 1.5% won and 49.7 ± 0.8% outlasted). For Hard, rules 50 and 51 together (50.6 ± 2.2% won, 51.0 ± 1.3% outlasted, 300 deals). Known only with wide intervals: the questions of a play (51.5 ± 4.3% over 360 games) and the needs rules (52.5 ± 4.9% over 400 duels). Hard is not measured with the needs rules, and `hard*0.3` splits every one of 47 deals with the rules for overlooked plays.

### Slips and unplayed cards

- Normal over 60 Commander pods, per 100 games, without the common-sense rules and with them: missed kills 110 and 0, plays that hurt their own seat 138 and 27, abilities for nothing 52 and 30, open players spared 263 and 142, wrong names 25 and 3, unblocked deaths 8 and 0. These and the next counts come from detectors that play on at the real table; in redealt worlds they note about a tenth fewer.
- Normal on 100 deals of real precons no rule was made on, per 100 pods, with the rules to 12 and with all: 1181 and 303. The largest falls: fetch lands left uncracked 352 to 1, open players spared 125 to 6, a worse card or target picked 156 to 80, cards that find others held 113 to 38. Unchanged: castable permanents held 33, plays that hurt their own seat about 25.
- Searches for lands (live windows, 100 pods): slips fall from 548 ± 99 to 251 ± 52 per 100 games.
- Plays that change nothing (`hard*0.3`, live windows, 40 pods): from 608 ± 123 to 422 ± 90. A creature made stronger for a turn in which it neither attacks nor blocks counts 15 and 13, too few for a rule of its own.
- Whole sets of targets: 65 ± 53 fewer per 100 pods for Hard (40 pods), 22 ± 22 for Normal (99 pods).
- Rules for overlooked plays: permanents left in hand with the mana for them fall from 183 to 67 turns per 100 duels, slips stay even, and a thought applies 2% more answers.
- Unplayed, the 5,000 most played cards: never cast 73 of 4,238 that could be, cards that wait for a moment 47 of 555, abilities never used 187 of the 889 cards that have one to use. What is left: tutors that put a card in the graveyard or name one (Gamble, Buried Alive), costs paid with cards (Cathartic Reunion), spells that strengthen an attack to come (Sozin's Comet, Savage Order).
- What Normal puts aside by a rule of its own, played out against the pass it gives instead (136 plays): no such rule is shown to give up a play worth making.

### Questions of a play

Rules 60 to 69, Normal with them against without (`sense=59`):

- Answers that differ, both played out in 12 redealt worlds (40 Commander pods, points of a hundred): targets 3.4 ± 2.1 on 3.2 answers a pod, yes or no 7.1 ± 3.6 on 0.3, cards 0.3 ± 3.2 on 0.5, priority −1.5 ± 2.4 on 1.5. Alone, targets judged by the attack they lead to (66) gain 4.9 ± 3.7 and those chosen in combat judged after it (65) 3.6 ± 2.7; the others mend positions and are rare or even.
- Slips fall from 371 to 272 per 100 pods. Normal simulates 3.2 answers a decision instead of 2.2 (1.7 ms instead of 1.5), Very Hard's thoughts take 0.7% more.
- The slip detector errs too: of ten worse choices read, the detector was wrong in five. It judges a choice made before a combat by the turn's end as well, and an X that counts targets ends where they do.

### Attacks at planeswalkers

`Rule::Walkers`, against the same bot without the rule; swapped in are twelve planeswalkers in each precon (`WALKERS=12`). Normal unless said.

| Attack | Games | Won | Opponents outlasted | Deals | Kept |
| --- | --- | --- | --- | --- | --- |
| Worth its loyalty and cost, creatures from home join, blocks for it | pods, swapped in | 46.7 ± 3.9% | 46.9 ± 2.3% | 199 | no |
| Worth its loyalty and cost | pods, swapped in | 49.3 ± 3.8% | 48.2 ± 2.1% | 200 | no |
| The uses shared among the opposing sides, no reading above 20 | pods, swapped in | 51.3 ± 2.3% | 49.4 ± 1.4% | 500 | |
| The same | pods, ordinary | 49.3 ± 1.3% | 49.3 ± 0.7% | 400 | no: below even |
| The same | Hard, pods, swapped in | 47.5 ± 5.4% | 47.2 ± 3.0% | 101 | no |
| The same, only while one side opposes the seat | pods, ordinary | 50.4 ± 0.4% | 50.1 ± 0.1% | 399 | kept |
| The same | pods, swapped in | 50.9 ± 0.9% | 50.3 ± 0.3% | 399 | kept |
| The same | Hard (`hard*0.3`), duels, swapped in | 52.8 ± 2.8% | | 200 | kept |
| The same | Very Hard (`veryhard*0.3`), duels, swapped in | 53.8 ± 4.2% | | 80 | kept: enough to see a large loss alone |
| Blocks for its own planeswalker (`Rule::Guards`), against opponents that attack them | pods, swapped in | 51.7 ± 2.0% | 50.7 ± 1.0% | 400 | kept |
| With several opponents at the planeswalkers of the player the attack goes at alone, against the kept form | pods, swapped in | 49.1 ± 2.4% | 49.6 ± 1.3% | 400 | no: no gain |

Creatures the aimed player's blockers hold off attack another open player already, so an attack at a planeswalker that gives up nothing does not occur with several opponents.

### Whom bots attack, measured

At a table of four (`examples/aim_watch`, attacks beside chance, which is 1; Very Hard is `veryhard*0.3`, `mixed` pods from 1980000), without and with rules 113 to 116:

| | Very Hard, 90 pods without | Very Hard, 60 pods with | Normal, former side of 228 match deals | Normal, changed side |
| --- | --- | --- | --- | --- |
| At the likeliest to win | 0.99 [0.92, 1.05] | 1.40 [1.31, 1.48] | 1.10 [1.05, 1.14] | 1.19 [1.14, 1.24] |
| At the least likely | 1.08 [1.01, 1.15] | 0.66 [0.59, 0.72] | 1.00 [0.97, 1.04] | 0.91 [0.87, 0.96] |
| At the lowest life | 1.11 [1.05, 1.18] | 1.02 [0.95, 1.10] | 1.14 [1.10, 1.18] | 1.14 [1.10, 1.19] |
| At the later winner, first three quarters | 0.89 [0.76, 1.00] | 0.85 [0.70, 1.03] | 0.78 [0.72, 0.84] | 0.86 [0.80, 0.94] |
| At the later winner, last third | 0.63 [0.50, 0.75] | 0.95 [0.78, 1.12] | | |
| On the seat attacked most | 1.05 [1.01, 1.09] | 1.02 [0.97, 1.06] | | |
| Where the seat's last one went | 1.22 [1.14, 1.31] | 1.16 [1.07, 1.25] | 1.26 [1.20, 1.31] | 1.25 [1.19, 1.32] |
| Where another seat's last one went | 1.28 [1.19, 1.37] | 1.00 [0.88, 1.11] | 1.18 [1.13, 1.24] | 1.14 [1.08, 1.20] |
| The precon player's share of both people's | 0.52 [0.46, 0.57] | 0.51 [0.45, 0.56] | | |

- The likeliest to win, by `threat::danger`, wins 1.45 [1.30, 1.59] times as often as chance. The later winner is not met earlier on Very Hard within these intervals; an opponent held down no longer wins, so that line understates pressure at the right one.
- No lean on the precon player shows in pods of bots; the weight falls on whoever is weak or was hit, who may be anyone.
- Causes: the evaluation subtracted every opponent's whole standing, so the end of a weak player outweighed harm to the leader; one simulation chose the victim; blockers counted by number, which takes away 12% of the doubt about Normal's choice, 3% with all four rules; the threat counted little of life, mana and cards.
- Suspicions: spared behind blockers, yes; threat read from the standing board, yes; hit again once hit, yes; the same victim for all bots, yes (1.28). Suite cases `fly_over_the_leaders_giants`, `meet_the_one_who_builds_up`, `spare_the_one_hit_before` and `leave_the_dying_for_the_leader`: `hard*1` and `veryhard*0.3` fail all four without the rules and pass them with them, and Normal passes three. At a larger budget both miss the first, with the rules or without, as they do `remove_the_leaders_threat`, which `hard*1` and `veryhard*0.3` pass. `pressure_the_leader` passes at every level from Normal on. With rule 113 Hard and Very Hard no longer pass `counter_the_leaders_bomb`: in the search the leader turns on the seat whether the spell is countered or not.
- Hard, both sides of 13 match deals (`hard*0.2`): at the likeliest to win 1.18 [0.97, 1.36] and 1.36 [1.21, 1.53], at the least likely 0.96 [0.81, 1.12] and 0.66 [0.54, 0.81].
- Four like decks, Normal with rule 113: at the likeliest 1.12 [0.98, 1.25] in 33 pods without the rules and 1.49 [1.39, 1.58] in 45 with them, on the seat attacked most 1.06 [0.99, 1.15] and 1.01 [0.95, 1.06].
- Slips per 100 pods (`bot_sense`, Normal, 24 pods from 1989500): 225 ± 97 without the rules, 188 ± 81 with them, a difference of 38 ± 97: undecided.
- Removal and other harm to permanents does not lean this way: it goes at the likeliest to win 1.65 [1.48, 1.85] times as often as chance without the rules and 1.76 [1.60, 1.93] with them, at the lowest life 0.85 and 0.71. Planeswalkers stay unattacked while several sides oppose.

| Changed against former bots | Won | Opponents outlasted | Deals | |
| --- | --- | --- | --- | --- |
| Very Hard (`veryhard*0.2`), from 1987000 | 53.3 ± 8.4% | 54.2 ± 5.5% | 60 | kept |
| Very Hard on a clock (0.3 of a live one), from 1989200 | 61.8 ± 15.8% | 48.5 ± 9.1% | 17 | undecided |
| Hard (`hard*0.2`), from 1987000 | 53.8 ± 20.6% | 51.9 ± 13.8% | 13 | undecided |
| Normal without rule 113, from 1988000 | 50.2 ± 3.7% | 50.3 ± 2.1% | 228 | kept |
| Normal with rule 113, from 1988000 | 49.1 ± 4.7% | 47.1 ± 2.8% | 170 | no: it cannot see what an attack at the likely winner costs, so 113 waits for a level that searches ahead |
| Normal without rule 115, from 1988000 | 45.6 ± 8.1% | 42.2 ± 5.0% | 45 | no |
| Very Hard, the opponents at a fixed weight of 3 in the evaluation, from 1985000 | 38.2 ± 13.4% | 43.4 ± 6.7% | 17 | no: too bold against the last opponent |
| Hard (`hard*0.2`), at a fixed weight of 1, from 1986000 | 25.0 ± 33.5% | 27.1 ± 11.7% | 6 | no: too tame |
| Very Hard without rule 115, from 1987000 | 50.0 ± 18.5% | 46.9 ± 11.1% | 8 | no: fails the suite's cases |
| Hard on the live clock, rules 113 to 116 | 50.0 ± 4.5% | 47.2 ± 2.8% | 200 | no |
| Very Hard on the live clock, rules 113 to 116 | 51.5 ± 6.5% | 46.8 ± 4.0% | 100 | no |
| Hard on the live clock without rule 113, from 1993000 | 58.5 ± 6.4% | 53.6 ± 3.9% | 100 | picked for fresh deals |
| Hard on the live clock without rule 114, from 1993000 | 54.0 ± 6.0% | 49.8 ± 3.7% | 100 | not picked |
| Hard on the live clock without rule 115, from 1993000 | 47.0 ± 6.5% | 48.1 ± 4.5% | 100 | not picked |
| Hard on the live clock without rule 116, from 1993000 | 54.0 ± 6.2% | 48.9 ± 4.2% | 100 | not picked |
| Hard on the live clock without rule 113, fresh deals from 1994000 | 51.3 ± 4.2% | 48.3 ± 2.8% | 200 | no: outlasts under 50% |
| Very Hard on the live clock without rule 113, fresh deals from 1995000 | 53.8 ± 6.6% | 48.1 ± 4.2% | 99 | no: outlasts under 50% |

Normal plays with rules 114 to 116, Hard and Very Hard with all four: they win no less with them, outlast one to three opponents in a hundred fewer, and go at the leader instead of the weak, which a table of friends feels more. The knob `aim=0` turns them off for a match (`examples/config`). Attacks beside chance in 60 `mixed` pods each from 1998000 (`hard*0.3`, `veryhard*0.3`):

| | Hard: none | 114 to 116 | 113 to 116 | Very Hard: none | 114 to 116 | 113 to 116 |
| --- | --- | --- | --- | --- | --- | --- |
| At the likeliest to win | 0.97 [0.89, 1.05] | 1.15 [1.05, 1.25] | 1.39 [1.31, 1.47] | 1.02 [0.92, 1.11] | 1.20 [1.12, 1.30] | 1.49 [1.39, 1.59] |
| At the least likely | 1.09 [1.00, 1.18] | 0.93 [0.85, 1.02] | 0.76 [0.68, 0.83] | 1.07 [0.99, 1.16] | 0.86 [0.79, 0.94] | 0.65 [0.57, 0.73] |
| At the lowest life | 1.14 [1.03, 1.23] | 1.13 [1.05, 1.20] | 0.96 [0.87, 1.06] | 1.11 [1.01, 1.19] | 1.14 [1.06, 1.23] | 0.98 [0.90, 1.05] |

### Known combos

The two halves are weighed apart: (a) what a seat does about the combos of others (rules 117 to 121, `combos=2`) and (b) its own (122 and 123, `combos=3`), each against the same bots without (`combos=0`), at paced work. `combo_pilot` seats a pilot (`brain/combo/pilot.rs`: it knows the combos of its deck, digs for them, guards them and plays them out) with a deck of combos bots can play (`pilot_decks.rs`), and bots with decks that hold 14 cheap answers against it. The pilot is the same in every game; each deal is played with either side against it.

The bar, set before the first game with a pilot. A half goes on for a level when all of these hold for that level:

1. (a) The bots win more games against the pilot: the 95% interval of the paired gain lies whole above zero. (b) The seat wins more duels between decks with combos (`bot_tournament` mode `combos`, `DUEL=1`): the 95% interval lies whole above 50%.
2. Games without combos (`nocombos`) lose nothing: the 95% interval does not lie whole below 50%, and its middle is at least 49%.
3. The mean answer takes at most 3% longer in the games without combos.

Hard and Very Hard decide apart from Normal. A level whose interval still holds zero for want of games stays off.

| Half | Level | Games | Result | Deals |
| --- | --- | --- | --- | --- |
| (a) others' | Normal, from 2021000 | against the pilot, which wins 61.5% instead of 62.5% | +1.0 ± 1.9 points won | 800 |
| (a) others' | Hard, from 2020000 | against the pilot, 59.6% instead of 62.3% | +2.7 ± 4.9 points won | 183 |
| (a) others' | Very Hard, from 2024000 | against the pilot, 61.4% instead of 56.6% | -4.8 ± 5.7 points won | 83 |
| (b) its own | Normal, from 2022900 | duels, combos | 46.6 ± 3.6% won | 131 |
| (b) its own | Hard, from 2023100 | duels, combos | 52.6 ± 11.8% won | 19 |
| (b) its own | Hard, from 2027000 | duels, no combos | 50% won, no deal changed, 3.6% less time an answer | 8 |
| (a) others' | Normal, from 2026500 | duels, no combos | 50% won, no deal changed, 1.3% more time an answer | 20 |
| (b) its own | Normal, from 2026500 | duels, no combos | 50% won, no deal changed, 3.5% more time an answer | 20 |

- The bar is not met by either half at any level: the rules stay off (`Knobs::combos` 0). The samples of Hard and Very Hard are too small to tell a small gain from none.
- (a) The defence stops about one in sixty of the wins of the pilot at Normal, which these games do not tell from none. In the games read move by move (`combo_pilot` with `SHOW=2`) the seat mostly holds no answer it could cast at that moment, or none that fits, and once it had tapped out for a creature with the answer in hand.
- (b) Seats that play for their own combo win no more duels, and at Normal rather fewer; two earlier states of the search give 47.9 ± 3.2% (170 deals from 2022000) and 46.4 ± 2.7% (153 from 2022600). Rule 123 alone changes 2 of 44 deals, so what counts is rule 122: going off, the seat's own nearness in the evaluation, the pull on tutors and the cards held back.
- `combo_pilot` gives an answer up after 8 seconds. That happened in the runs of Hard and Very Hard on a loaded machine, so those games do not replay exactly. The games of (a) were played before the search for the seat's own rounds got its bounds; the pilot plays by that search too.
- With a combo whole on the table a bot wins 62 of the 240 most played, against 45 without the rules (`combo_drill`, Normal).

Between bots alone, without a pilot and without known lists, both halves together, Normal against Normal without them (`sense=116`), both sides of every deal at equal work; pods of four or duels:

| State of the rules | Games | Won | Opponents outlasted | Deals |
| --- | --- | --- | --- | --- |
| Peril is the plain chance, from 1996000 | pods, combos | 48.6 ± 3.9% | 48.9 ± 2.2% | 237 |
| The same, from 1996500 | pods, no combos | 50.2 ± 1.0% | 50.0 ± 0.6% | 300 |
| The seat repeats abilities, from 1999000 | pods, combos | 47.1 ± 3.8% | 48.3 ± 2.3% | 227 |
| The same, from 1997000 | duels, combos | 39.2 ± 7.7% | | 37 |
| Peril is the square, from 2001000 | pods, combos | 50.6 ± 5.8% | 48.6 ± 3.4% | 88 |
| The same, from 2003000 | duels, combos | 48.6 ± 3.1% | | 219 |
| The same, from 2005000 | pods, no combos | 50.0 ± 2.7% | 50.5 ± 1.1% | 73 |
| As they are, from 2011000 | duels, combos | 45.6 ± 4.2% | | 91 |
| The same, from 2013000 | pods, combos | 50.0 ± 8.3% | 50.5 ± 5.6% | 24 |
| The same, from 2015000 | pods, no combos | 51.0 ± 2.0% | 50.2 ± 0.9% | 50 |

Between bots nearness does not foretell the winner: in 90 pods without the rules a player whose peril is the plain chance of 0.6 to 0.75 wins 20% of the games where chance gives 29%. Bots seldom carry a combo out, so answers and attacks spent on one are lost; this is why a pilot sits at the table that measures the defence.

#### Mana kept for an answer

Rule 126 (`Knobs::answers` 1, `Knobs::reserve`): a spell that takes the mana of an instant answer in hand costs more by the share of an opponent's combo which that answer meets (`brain/combo/stops.rs`: a counterspell the card still to be cast, removal a piece on the table it may be aimed at and takes away). Rules 117 to 121 (`combos=2`) spend the answer on the piece that the combo hangs on.

The bar, set before the first game on fresh seeds, for `normal*1:answers=1,reserve=40,combos=2` against `normal*1`. All must hold for the form to go on; no match is made longer:

1. `combo_pilot`, duels, 800 deals from 2072000: the bots win more games against the pilot, with the 95% interval of the paired gain whole above zero.
2. `bot_tournament` mode `duels` (duel decks and themed Commander decks, no pilot), 200 deals from 2073000: the middle is at least 49%.
3. The mean answer takes at most 3% longer in the games of 1.

The first condition is not met, so the rules stay off (`Knobs::answers` 0) and the second match is not played: the pilot wins 64.8% instead of 65.6%, a gain of 0.9 ± 2.2 points, with 1.0% less time an answer.

What stands against the pilot as it wins (`ROOM=1`, the share of its 518 and 525 wins; the best seat):

| In the turn the pilot wins | With the rules | Without |
| --- | --- | --- |
| No answer in any hand | 38.0% | 36.2% |
| Never the mana for it | 1.5% | 1.7% |
| Mana spent, and it meets no piece | 17.8% | 16.8% |
| Mana spent, and it meets a piece | 7.5% | 15.8% |
| Mana open, nothing to aim at | 16.8% | 13.1% |
| Castable at nothing that matters | 3.7% | 3.6% |
| Castable at a piece, and let pass | 9.1% | 9.0% |
| One cast in reply | 5.6% | 3.8% |

- Somebody holds an answer in 64% of the pilot's wins, but one that fits lies in hand in about 25%: this is all a better choice can win.
- The rule halves the wins in which the seat has tapped out with an answer that fits. Few of these games turn: the answer stops one piece, and the pilot wins with another or by its creatures.

The same table for what stops a piece alone (a counterspell for the spell, removal that takes the permanent), Normal without the rules, its 124 losses among 200 deals of `combo_pilot` from 2310000:

| In the turn the pilot wins | Share |
| --- | --- |
| No answer in any hand | 41.1% |
| Mana spent: it meets no piece, it meets one | 14.5%, 10.5% |
| Mana open, nothing to aim at | 12.9% |
| Castable at nothing that matters | 10.5% |
| Castable at a piece, and let pass | 8.1% |
| One cast in reply | 2.4% |
| An answer spent on another card in the last three turns | 12.9% |
| An ability on the table that fits, and let pass | 1.6% |

What is let pass is mostly a loop: Exquisite Blood with Starscape Cleric drains one life a trigger, no look at the next plays shows what that comes to, and the seat holds Long Road Home through 38 triggers.

Rule 145 (on trial, `with=145`; `stops::last_chance`): when an opponent has a combo whole and a card of it is on top of the stack, the seat casts what breaks it: a counterspell at that spell, removal at the piece that the combo hangs on, and that in reply to the ability, not before. The bar, set before the first game, for `normal*1:with=145` against `normal*1`; no match is made longer:

1. `combo_pilot`, duels, 800 deals from 2304000: the bots win more games against the pilot, with the 95% interval of the paired gain whole above zero.
2. `bot_tournament` mode `duels`, 200 deals from 2306000, and mode `combos` with `DUEL=1`, 100 deals from 2307000: the middle is at least 49% in each.
3. The mean answer takes at most 3% longer in the duels.

It misses the bar and stays off:

| Match | Deals | Result | Mean answer |
| --- | --- | --- | --- |
| `combo_pilot`, duels | 800 | the pilot wins 65.2% either way, +0.0 ± 0.3 points | 3.6 ms against 4.2 |
| `duels` | 200 | 50.0 ± 0.0% | 2.60 ms against 2.57 |
| `combos`, `DUEL=1` | 100 | 50.0 ± 0.0% | 3.52 ms against 3.51 |

- It changes the course of 10 of the 800 pilot games and the winner of two, one each way. A loop that the seat watches with the right answer in hand is rare: much of what the table calls let pass is a tutor, or a piece while no combo is whole.
- An answer is missing, or its mana, in two losses of three. What could be won is in the deck and in the mana kept open, and keeping it open (rule 126) wins no more games either.

#### Combos that need a reply, and combats

Rule 127: where no round of plays on an empty stack wins, the seat looks for one that answers its own spell or ability (`brain/combo/rounds.rs`): Dualcaster Mage above Twinflame, Basalt Monolith tapped again before its untap ability resolves. A table asks no seat with its own object on top of the stack, so the brain holds priority for as long as its next play is such a reply (`SeatBrain::holds_priority`; at a live table the bot turns Full Control on and off again). A cost or an effect its combo offers is taken as in the simulation that found it. Rule 128: a combo that adds combats is played by one simple way, everything attacks and the pieces are used, when a simulation of that way wins this turn (`brain/combo/assault.rs`). Both belong to the seat's own half (`combos=3`).

`combo_drill` with `BARE=1`, Normal, the 240 most played combos: 83 end in a win with both rules, 73 without them.

The bar for the seat's own half is the one above; the match is `normal*1:combos=3` against `normal*1`, `bot_tournament` mode `combos` with `DUEL=1`, 200 deals from 2077000. It is not met, so the half stays off: 47.8 ± 3.0% won, and an answer takes 52% more time (6.7 against 4.4 ms).

#### Combos whose pieces come back

Rule 143 (`combos=3`): the rounds of `brain/combo/rounds.rs` go on where a piece leaves and comes back as a new object, a copy takes its place, a piece is exiled for mana or a spell is bought back. Effects of the combo are aimed at pieces, two triggers at two of them, and at none once there is enough; a cost is paid with the piece that returns. A combo that draws goes on until what wins lies in hand, and rounds that multiply end once there is enough. Rule 144 (on trial, `with=144`): an effect that untaps permanents untaps the seat's own, what makes mana first (Peregrine Drake); without it the seat untaps none.

`combo_drill normal*1:combos=3` against `normal*1:combos=3,without=143`, 2,734 of the about 3,030 combos the cards can build, each to a win for the seat:

| Combos | Number | Won without rule 143 | Won with it |
| --- | --- | --- | --- |
| Win by themselves | 582 | 169 | 177 |
| The same, with something more | 828 | 253 | 253 |
| Go on without end | 601 | 83 | 204 |
| The same, with something more | 723 | 118 | 159 |
| All | 2,734 | 623 | 793 |
| The 240 most played | 240 | 82 | 104 |

It gains 176 and loses six (Felidar Guardian with Saheeli Rai stops after two rounds). The others are not counted: two thoughts about Astral Dragon with a doubler do not end, and the rest lie after them in the list.

The bar, set before the first game. No match is made longer, and the middle of a match without combos is the share of games won:

1. Rule 143 with the seat's own half, `normal*1:combos=3` against `normal*1`. It goes on when all hold: `bot_tournament` mode `combos` with `DUEL=1`, 200 deals from 2300000, more games won with the whole 95% interval above 50%; `nocombos` with `DUEL=1`, 100 deals from 2301000, the middle at least 49%; the mean answer there at most 3% longer.
2. Rule 144, `normal*1:with=144` against `normal*1`. It goes on when the middle is at least 49% both in `duels`, 200 deals from 2302000, and in `cpod`, 60 deals from 2303000, and the mean answer is at most 3% longer.

Neither goes on:

| Match | Deals | Won | Mean answer |
| --- | --- | --- | --- |
| Rule 143, `combos`, `DUEL=1` | 200 | 49.0 ± 3.4% | 5.6 ms against 3.4 |
| Rule 143, `nocombos`, `DUEL=1` | 100 | 50.0 ± 0.0% | 4.6 ms against 4.6 |
| Rule 144, `duels` | 200 | 50.0 ± 0.0% | 1.08 ms against 1.07 |
| Rule 144, `cpod` | 60 | 49.2 ± 1.6% | 2.53 ms against 2.56 |

- Rule 143 misses it: a bot that can finish these combos wins no more games with the decks that hold them, and thinks longer. It plays where the seat goes for its own combos (`combos=1` or `3`).
- Rule 144 meets the line above, but that line asks less than the bar for play (The model of who wins), which wants more games won or a pilot that wins fewer. It shows neither and stays on trial; a seat that goes for its own combos untaps with it all the same.

#### Blockers out of the way, and planeswalkers that give to all

Rule 124: before combat an instant that holds a blocker off (Blustersquall) is judged by the attack it opens. Rule 125: a planeswalker's ability that costs no loyalty is used when it brings the seat as much as any opponent (Teyo, Geometric Tactician).

The bar, set before the first game: `normal*1` against `normal*1:sense=123`, which lacks both. They stay on when the middle is at least 49% in each of two matches of `bot_tournament`, `duels` with 400 deals from 2074000 and `cpod` with 150 deals from 2075000. Both meet it, each played in two halves, and an answer takes as long as without them:

| Match | Deals | Won, first half | Won, second half |
| --- | --- | --- | --- |
| `duels` | 400 | 50.0 ± 0.0% | 50.0 ± 0.0% |
| `cpod` | 150 | 50.0 ± 1.8% | 50.0 ± 0.0% |

The two rules decide next to no game: they show in the positions of `tests/game/brain_even.rs` and in the unplayed ratchet.

### The model of who wins

`brain/winner` foretells the chance of each side to win. `read` turns the table into 64 numbers a side, each from what the seat may know; `net` gives each side a score from them, and the chances are the shares of the scores, so no seat counts for more than another. `examples/who_wins` plays the games, fits the weights and judges them.

The bar for the model, set before the first held-out game is played. The held-out games have seeds, and so deals, of their own. The seat's own chance is compared with `eval::evaluate` and with `threat::danger`, each turned into chances by the constants that suit it best on the training games, two for every kind of table, number of sides left and stretch of rounds. Every game counts the same, and the 95% intervals are over games. All of these hold, for pods and for duels each:

1. The log loss of the seat's own chance is lower than with either yardstick, with the whole interval.
2. The same holds for the seats that know every list and for those that do not, and without the tables of a pilot.
3. In no stretch of rounds with 200 games or more is it higher with the whole interval, and in most of them it is lower with the whole interval.
4. It names the winner of the table more often than the danger does, with the whole interval.

Told beside it: whether the chance falls on the right side of even, how far the chances lie from the games won, and the chance a pilot who wins is given in the rounds before.

The bar for play, set before the first match. A use of the model goes on for a level when both hold there:

1. The level wins clearly more games against the same bots without it, in pods and in duels: the 95% interval over deals lies whole above 50% in each. Or it stays even in both (the interval holds 50%, its middle is at least 49%) while a pilot wins clearly fewer games against it (the interval of the paired gain lies whole above zero).
2. The mean answer takes at most 3% longer.

A sample too small to tell leaves the use off.

The model has no hidden units: with 4 or 8 of them the loss over five parts of the training games is the same within 0.003. Its weights (`weights.txt`: each number in every game, by the round, without commanders, and with more than two sides left) are fitted to 1,544 games from 2030000. `who_wins make <threads> <folder>` plays them again (about 40 minutes on 4 cores) and writes the weights. A game that runs away or fails gives no positions (6 of the training games, 2 held out).

Held out are 898 games from 2036000: easy, Normal and Hard bots, with creature mirrors, themed decks and decks with combos, two fifths of the duels and a third of the pods with a pilot. The model meets the bar:

| | Log loss | against the evaluation | against the danger | Right side of even | Names the winner |
| --- | --- | --- | --- | --- | --- |
| Duels, 409 games | 0.548 | -0.117 ± 0.029 | -0.060 ± 0.031 | 71.7%, evaluation 55.4%, danger 66.8% | +4.8 ± 2.7 points |
| rounds 1 to 3 | 0.667 | -0.026 ± 0.022 | -0.004 ± 0.022 | 59.5%, 50.0%, 58.5% | +0.7 ± 4.3 |
| rounds 4 to 6 | 0.586 | -0.097 ± 0.032 | -0.043 ± 0.028 | 68.4%, 52.3%, 63.4% | +5.0 ± 3.4 |
| rounds 7 to 9 | 0.433 | -0.189 ± 0.032 | -0.093 ± 0.029 | 79.5%, 62.3%, 74.6% | +4.9 ± 2.7 |
| rounds 10 to 13, 215 games | 0.365 | -0.213 ± 0.042 | -0.148 ± 0.052 | 83.1%, 67.3%, 75.2% | +7.9 ± 3.2 |
| later, 72 games | 0.531 | -0.110 ± 0.205 | -0.138 ± 0.243 | 80.7%, 67.0%, 64.7% | +16.0 ± 8.7 |
| lists known | 0.545 | -0.121 ± 0.030 | -0.063 ± 0.033 | | +5.3 ± 2.9 |
| lists hidden | 0.551 | -0.113 ± 0.029 | -0.057 ± 0.030 | | +4.4 ± 2.6 |
| without a pilot, 245 games | 0.540 | -0.118 ± 0.041 | -0.051 ± 0.045 | | +3.4 ± 2.8 |
| Pods, 489 games | 0.500 | -0.070 ± 0.016 | -0.044 ± 0.015 | 77.0%, 73.5%, 75.0% | +9.4 ± 2.5 |
| rounds 1 to 3 | 0.530 | -0.025 ± 0.015 | -0.025 ± 0.014 | 75.4%, 75.7%, 75.7% | +8.7 ± 3.1 |
| rounds 4 to 6 | 0.528 | -0.041 ± 0.020 | -0.030 ± 0.018 | 75.7%, 74.3%, 74.5% | +9.5 ± 3.4 |
| rounds 7 to 9 | 0.485 | -0.083 ± 0.022 | -0.037 ± 0.020 | 77.9%, 72.9%, 75.1% | +6.1 ± 3.0 |
| rounds 10 to 13, 342 games | 0.449 | -0.159 ± 0.030 | -0.062 ± 0.030 | 78.8%, 68.8%, 76.2% | +4.7 ± 3.0 |
| later, 82 games | 0.399 | -0.182 ± 0.087 | -0.110 ± 0.078 | 81.2%, 69.8%, 79.0% | +3.4 ± 6.1 |
| lists known | 0.489 | -0.078 ± 0.018 | -0.051 ± 0.017 | | +11.5 ± 3.0 |
| lists hidden | 0.511 | -0.063 ± 0.016 | -0.037 ± 0.014 | | +7.2 ± 2.1 |
| without a pilot, 326 games | 0.529 | -0.041 ± 0.013 | -0.013 ± 0.011 | | +2.6 ± 2.0 |

- The chances are honest: by tenths they lie 2.0 points from the games won in duels and 1.2 in pods, too sure at the top (96% told, 92% won; 95% and 88%).
- Most of the gain in pods is the pilot: with one at the table the loss falls by 0.107 ± 0.039 against the danger, without by 0.013 ± 0.011. Among decks with combos and no pilot the model is no better than the danger (duels +0.020 ± 0.106 in 81 games, pods +0.009 ± 0.022 in 81).
- A pilot who wins a pod is given 48% five rounds before the end, 55% three and 64% one round before; the danger gives 27, 30 and 38%, the evaluation 25, 26 and 29%. A pilot who does not win is overrated: 45% five rounds before the end, where the danger gives 26%.

What it does to play:

| Use | Level | Games | Result | Deals | Mean answer |
| --- | --- | --- | --- | --- | --- |
| Aim (`winner_aim` 1) | Normal, from 2047000 | against the pilot, which wins 42.2% instead of 62.9% | 20.7 ± 7.0 points fewer | 232 | +1.8% |
| | Normal, from 2080000, the number of deals fixed before | against the pilot, which wins 54.0% instead of 61.0% | 7.0 ± 6.0 points fewer | 200 | +3.1% |
| | Normal, from 2043000 | pods | 52.3 ± 3.7% won, 50.3 ± 2.2% outlasted | 247 | |
| | Normal, from 2046000 | duels | 50% won, no deal changed: there is one to aim at | 187 | |
| Aim (`winner_aim` 2) | Hard (`hard*0.1`), from 2049000 | against the pilot, which wins 31.0% instead of 52.4% | 21.4 ± 18.3 points fewer | 42 | |
| | Hard (`hard*0.1`), from 2081000, the number of deals fixed before | against the pilot, which wins 53.0% instead of 59.6% | 6.6 ± 6.9 points fewer | 198 | |
| | Hard, from 2083000 | against the pilot, which wins 51.7% instead of 58.7% | 7.0 ± 4.5 points fewer | 499 | |
| | Very Hard, from 2084000 | against the pilot, which wins 51.0% instead of 58.0% | 7.7 ± 5.8 points fewer | 300 | -1.2% |
| At every table | Normal, from 2090000 | pods without combos | 44.8 ± 3.4% won, 45.2 ± 2.1% outlasted | 300 | |
| | Normal, from 2092000 | pods of precons | 49.5 ± 3.4% won, 47.2 ± 2.2% outlasted | 300 | |
| | Hard, from 2087000 | pods without combos | 44.2 ± 5.7% won, 47.0 ± 3.9% outlasted | 100 | |
| Near a combo (`winner_from` 0.25) | Normal, from 2096000 | against the pilot, which wins 53.8% instead of 63.5% | 9.8 ± 4.1 points fewer | 400 | +16% |
| | Hard, from 2100000 | against the pilot, which wins 53.0% instead of 59.4% | 6.4 ± 3.6 points fewer | 500 | -6.5% |
| | Normal, from 2097000 | pods without combos | 50.1 ± 0.1% won | 400 | |
| | Normal, from 2098000 | pods of precons | 50.0 ± 0.0% won | 400 | |
| | Normal, from 2099000 | pods with combos | 49.4 ± 2.3% won, 49.0 ± 1.4% outlasted | 398 | |
| Simulations (`winner` 2) | Normal, from 2040000 | duels | 46.2 ± 2.8% won | 250 | +6% |
| | Normal, from 2042000 | pods | 52.3 ± 12.0% won, 52.8 ± 7.7% outlasted | 22 | |
| The same, half its share and half the evaluation's | Normal, from 2045000 | duels | 47.7 ± 2.9% won | 174 | |
| The same, the answers in hand added | Normal, from 2060100 | duels | 49.1 ± 4.2% won | 106 | +6% |
| Playouts (`winner` 1) | Hard (`hard*0.1`), from 2048000 | duels | 50% won, no deal changed: a rollout or two a search | 54 | |

- **Aim** counts at every level, and only while an opponent is near a known combo (`Knobs::winner_aim` 2, `Knobs::winner_from` 0.25 of `combo::Near::chance`): attacks, burn and removal at a table of several opponents then go by the model's chances, else by the danger. The model goes at who is about to win; at tables without one it aims worse than the danger (44.8 ± 3.4% won), so it has no say there. The limit was chosen on one set of deals out of 0, 0.02, 0.1 and 0.25 and confirmed on others.
- **Simulations** stay off: play in duels is worse, and an answer takes 6% longer. In the suite the seat spends counterspells, removal and wipes on small creatures (183 of 209 cases, 191 without). In the games the model learns from, answers still in hand go with games lost, for a seat that cannot use them loses: the model reads what goes with winning, not what a play changes. With the evaluation's worth of the answers in hand added, 186 cases and even play in too few deals to tell.
- **Playouts** stay off for Hard and Very Hard: too little to tell. At `hard*0.3` a search makes three rollouts, and the suite falls from 187 to 182 cases.

### What a play changes

`pairs` takes decisions from whole games of Normal in which another answer lies within 12 points of the evaluation of the bot's own, at most three others, and plays each to the end of the game in the same redealt worlds. In 16 worlds of the quick policy the other answer that wins most is picked; that one and the bot's own are then played in 24 fresh worlds by Normal at every seat. What the fresh worlds say is free of the luck of the pick.

The model is linear: 212 numbers of the table an answer leads to (the 64 reads of `brain/winner` for the seat, for its opponents and for the likeliest winner among them, and the terms of the evaluation with its own word) less those of the table the bot's answer leads to. It is fitted by ridge regression to the difference in games won (`examples/pairs/fit.rs`), on deals from 2220000 to 2229999 played out by the quick policy. What it reads and its pull to zero are picked on the learning games alone, over five parts of them split by game, before a judged game is read. The model that is judged reads the 20 numbers of the evaluation alone, at every kind of question, with a pull of 0.1: over those parts it does as well as all 212 and costs no time at play, for the evaluation works them out as it is.

The bar for the model, set before the first judged game is read. It is judged on two sets it never sees: the deals from 2230000, played out by the quick policy, which are many, and those from 2200100 to 2205999, whose fresh worlds Normal plays. On the first:

1. of the pairs whose games differ by two standard errors it names the better one more often than the evaluation does, with the whole 95% interval over games;
2. its pick wins more games a decision than the bot's answer, with the whole interval.

On the second the middles of both lie above zero too.

A model that meets all of it goes on to matches, beside the evaluation, with the bar for play of [the model of who wins](#the-model-of-who-wins): 1,000 deals of duels from 2240000, 200 of `tables` from 2244000, none made longer.

The model does not meet the bar, so it plays no match, and neither its weights nor a knob is in the bots. 2,275 decisions of 424 games teach it.

| Judged on | Decisions | Clear pairs | The model names the better | The evaluation | Difference | Points a decision over the bot |
| --- | --- | --- | --- | --- | --- | --- |
| The quick policy's games, 283 | 1,558 | 129 | 81.4 ± 7.7% | 72.9 ± 9.2% | +8.5 ± 8.9 | +0.1 ± 0.2 |
| main phase | 525 | 27 | 63.0 ± 20.2% | 59.3 ± 23.3% | +3.7 ± 16.0 | 0.0 ± 0.4 |
| attacks | 482 | 68 | 83.8 ± 11.0% | 79.4 ± 12.0% | +4.4 ± 16.0 | +0.2 ± 0.4 |
| Normal's games, 69 | 375 | 19 | 68.4 ± 18.6% | 68.4 ± 18.6% | 0.0 ± 0.0 | 0.0 ± 0.4 |

- With all 212 numbers it does worse on the same games: +3.1 ± 8.6 and −0.1 ± 0.2.
- What fails is the gain, not the naming alone: it changes 14% of the answers, and the games say they are worth the same. A gain of 0.2 points a decision or less is not told apart from none by this many games.

How much there is to gain, in duels by Normal's games. "Clearly" is 1.96 standard errors in the fresh worlds, where chance alone gives up to 2.5% on each side.

| Question | Decisions | The other answer clearly better | clearly worse | Points a decision from taking the other when it was ahead in the first worlds |
| --- | --- | --- | --- | --- |
| Whom and with what to attack | 120 | 4.2%, by 22 points | 2.5% | 0.8 ± 0.9 |
| What to block | 25 | 0 | 0 | 0.2 ± 0.3 |
| Main phase: which of two plays | 35 | 5.7%, by 46 points | 0 | 0.6 ± 2.1 |
| Main phase: holds, could play | 46 | 0 | 2.2% | 0.5 ± 0.5 |
| Main phase: plays, could hold | 42 | 0 | 4.8% | 0.0 ± 0.0 |
| Replies, combat and end steps | 69 | 0 | 4.3% | -0.4 ± 0.9 |
| What to target | 38 | 0 | 10.5% | 0.0 ± 0.0 |
| All close answers | 375 | 1.9%, by 29 points | 3.5% | 0.3 ± 0.4 |
| Answers the evaluation reads as further apart (`DEAR=1`) | 90 | 1.1%, by 25 points | 21.1% | 0.6 ± 0.7 |
| Close answers at tables of four, by the quick policy | 80 | 1.2%, by 21 points | 5.0% | 0.4 ± 1.1 |

- There is little to gain from a better choice between close answers: two of them end a game differently in 8% of the worlds, and in two decisions of five not one of 24 worlds changes.
- Where the evaluation reads answers as far apart it is right: the other is clearly worse in a fifth of them and clearly better in one of 90.
- Seven answers in duels are clearly not the best. In five Normal attacks where fewer attackers or none win 17 to 38 games of a hundred more; in two it uses an ability of an artifact where a creature or planeswalker in hand wins 29 and 62 more. `pairs table` names the deals.

The games are made again with `pairs play`: `duel 2220000 285` and `duel 2221000 139` (learning, `QUICK=1`, `16 0` worlds), `duel 2230000 134` and `duel 2232000 149` (judged, the same), `duel 2200100 25`, `duel 2202100 29` and `duel 2204100 15` (`QUICK=1`, `16 24`), `duel 2206000 54` (`DEAR=1 QUICK=1`, `16 24`) and `pod 2212000 17` (`QUICK=all`, `12 24`); then `READS=terms pairs test all 0.1 <learnt,...> <judged>...`.

The five attacks, the seat's answer and the other each played on in 400 fresh worlds instead of 24 (`pairs play duel <deal> 1`, `QUICK=1`, `16 400`; `SHOW=1` prints the table):

| Deal | Table | Normal sends | What it overlooks | Better by |
| --- | --- | --- | --- | --- |
| 2200120, turn 6 | 20 life each, a 2/2 against an untapped 2/1, six cards in hand | the 2/2 | The 2/1 trades with it or strikes back past it | 5 points, 21% against 16% |
| 2202115, turn 5 | 20 life each, a 2/2 flier against a 3/2 | the flier | At home it holds the 3/2 | 7 points, 81% against 74% |
| 2202126, turn 15 | 15 life against 12, two fliers 2/2 and a 2/1 against two 2/1 and a tapped 3/3 | a flier and the 2/1 | The 2/1 is blocked, and at home it holds a 2/1 | 15 points, 75% against 60% |
| 2202128, turn 27 | 22 life against 18, five creatures | four of them | Nothing: one fewer wins as often | 1 point, 71% against 70% |
| 2204112, turn 10 | 8 life against 16, a 2/2 flier, a 1/3 and a 3/3 against a 4/1 trampler, a 2/1 and two 1/1 | the flier and the 1/3 | The 1/3 deals one and holds a 2/1 | 37 points, 61% against 25% |

One cause fits four of them: a small creature goes for a point or two and lies tapped when the creature it would have held back strikes for as much or more. Rule 146 (on trial, `with=146`; `combat::sentries_home`): in a duel such a creature stays home, unless the attack kills. The bar, set before the first game, for `normal*1:with=146` against `normal*1`; no match is made longer: `bot_tournament` mode `duels`, 1,200 deals from 2311000, more games won with the whole 95% interval above 50%; `cpod`, 60 deals from 2313000, the middle at least 49%; the mean answer in each at most 3% longer.

It misses the bar and stays off: the duels give 49.7 ± 0.8%, the pods 49.2 ± 1.6%. Keeping such a creature home is right at these four tables and as often wrong elsewhere.

### Answers of the others

Rule 147 (on trial, `with=147`; `Search::quick`): in Normal's simulations the other seats answer what a play asks them (modes, cards, yes or no) by the quick policies, as in Hard's, not at random. The bar, set before the first game, for `normal*1:with=147` against `normal*1`; no match is made longer: `bot_tournament` mode `duels`, 1,200 deals from 2401000, and `cpod`, 60 deals from 2403000; more games won in one of them with the whole 95% interval above 50%, the middle at least 49% in the other, and the mean answer in each at most 3% longer.

| Games | Won | Opponents outlasted | Deals | Mean answer |
| --- | --- | --- | --- | --- |
| Duels | 50.6 ± 0.6% (the interval begins at 49.96%) | | 1,200 | 4.3% longer |
| Pods | 52.5 ± 3.6% | 50.6 ± 1.4% | 60 | 2.0% longer |

It misses the bar twice, by the interval and by the time of an answer, and stays off. The rule changes the result of 58 of the 1,200 duels and wins 36 of those; the two halves of the match, 49.8 ± 0.8% and 51.3 ± 1.0%, differ by more than either interval.

### Where a deck loses

999 pods of 41 Commander precons with `normal*1` in every seat (`deck_lives 'normal*1' 1000 2400000`; `report.py` reads them). Counter Intelligence is not among the 41. A seat wins 25%; Built From Scratch wins 8.2 ± 5.4%. The shares spread by 10.9 points, of which chance alone makes 4.2.

| Mean of a seat | Five that win least (7 to 9%) | Five that win most (40 to 53%) | r over the decks |
| --- | --- | --- | --- |
| Hands sent back | 0.32 | 0.30 | -0.13 |
| Lands in the hand kept | 3.14 | 3.14 | 0.08 |
| Spells of up to three mana in it | 2.06 | 2.28 | 0.19 |
| Lands on turn 5, on turn 8 | 4.6, 6.4 | 4.7, 6.8 | 0.32, 0.37 |
| Mana spent by turn 7 | 25.5 | 25.4 | 0.01 |
| First creature, round | 3.5 | 2.6 | -0.34 |
| Life lost before it | 1.6 | 0.5 | -0.38 |
| Power on the table on turn 6, on turn 10 | 7.1, 12.8 | 11.8, 20.6 | 0.45, 0.52 |
| Dead by round 8 | 25% | 15% | -0.54 |
| Cards in hand when it dies, of them too dear for its mana | 4.0, 0.3 | 3.5, 0.2 | -0.02, -0.20 |

The decks that win least are weaker; no fault in how their hands or lands are played shows.

- They keep the same hands, send back as many, and spend the same mana. For that mana they have 60% of the power on the table. Over the decks, power on turn 8 goes with 26% of the spread in games won, the hand (hands sent back, lands, cheap spells) with 7%, lands and mana with 10%.
- The late first blocker costs one life of 40 more than in the other decks. A seat whose first creature comes in round 4 wins no less than its deck does otherwise (+3.0 ± 2.9 points), one in round 2 no more (-0.7 ± 2.6).
- Built From Scratch casts as many spells by turn 5 (4.6) as the best decks (4.4) and dies with 2.0 cards in hand, the fewest of the ten. It has 5.0 power on turn 6 and 8.0 on turn 10.
- A hand of two lands wins 2.9 ± 2.3 points less than its deck's mean, one of three to five 1 to 3 points more, a hand sent back once 0.7 ± 3.0 less. Sending back every hand of two lands (30% of the hands) is so worth at most about 0.7 points in 100 games, for weak and strong decks alike: a match of 1,200 deals can't show it, so no rule for it is tried.
- The five are picked by the games they are measured in, so chance widens the gap between the groups. How well a bot uses an artifact or a spell that makes no creature is not in these counts: [Overlooked moves](#overlooked-moves) and `bot_gaps` are for that.

### What a payment gives up

`examples/pay_watch.rs` counts every payment of whole games of Normal: what it takes beside plain mana, whether the spell could be paid without that, and what it cost (a turn that ends one mana short of a card in hand, an attack the tapped creature could have blocked, a second spell not cast). 300 duels from 2510200, 30 pods of the printed lists from 2510600 and 60 mixed pods from 2510800, 13,029 payments:

| The payment takes | Payments | It cost something | Could be paid without | Both |
| --- | --- | --- | --- | --- |
| a source that is sacrificed (Treasure) | 63 | 34 | 0 | 0 |
| a creature or an artifact that helps (convoke, improvise) | 5 | 0 | 0 | 0 |
| life | 31 | 0 | 0 | 0 |
| a creature tapped for its mana | 271 | 29 | 3 | 0 |

| Another way leaves a second card castable that is not cast that turn | Payments |
| --- | --- |
| more help in place of a land | 4 |
| life in place of mana | 2 |
| other plain sources (rule 140) | 47 |

The engine pays with plain mana first and takes the rest only where nothing else pays, so a comparison of Treasures, convoking creatures and life would change 6 payments of 13,029. There is none. Rule 140, which picks among plain sources, covers what is left and is even over 1,000 duels ([Terms and fights on trial](#terms-and-fights-on-trial)). The fixtures hold few convoke cards and Treasures; real precons need the card download.

### Terms and fights on trial

Rules 130 to 136 and 138 to 142 are off (`Knobs::sense` 129); `with=<n>` switches one on.

| Rule | What it does |
| --- | --- |
| 130 `Danger` (`brain/peril.rs`) | life counts for less the nearer one commander's damage is to losing the game, and a commander that gets through for the rest is lethal |
| 131 `Unblocked` | the next attack is read with the engine's rules on who may block whom (fear, shadow, skulk, horsemanship, "can't be blocked") |
| 132 `Trample` | the damage past the blockers of a trampler counts |
| 133 `Graves` (`brain/again.rs`) | a card with flashback, escape, unearth and the like in the graveyard is worth 0.35 of a card, four at most |
| 134 `Volley` (`brain/volley.rs`) | burn in hand is added up for a kill, proven on a copy |
| 135 `Unneeded` | the mana of a counterspell counts a quarter while no opponent holds a card or a commander |
| 136 `Doomed` | a creature that dies in this combat costs next to nothing to sacrifice |
| 138 `Onset` (`brain/charge.rs`) | the triggers of attacking are played on a copy; an attack whose triggers kill goes ahead |
| 139 `Effort` (`brain/charge.rs`) | exert and enlist, where the turn ends better for it |
| 140 `Purse` (`brain/purse.rs`) | of payments that tap as many plain sources, one that leaves the colours of the hand |
| 141 `Relief` | paying to end or ignore an effect is a play like the others |
| 142 `Bound` (`brain/bound.rs`) | lands that stay tapped and a turn without spells cost the mana the hand would take |

The bar, set before the first game, is that of [the model of who wins](#the-model-of-who-wins): `normal*1:with=<n>` against `normal*1`, each deal both ways, 1000 deals of `duels` from 2111000 + 2000 (n − 130), 200 of `tables` from 2140000 + 1000 (n − 130), 60 of `giant` from 2160500 + 1000 (n − 130). A rule goes on when it wins more with the whole 95% interval at a table and its middle is under 49% at none, or when it is even while a pilot wins clearly fewer, and the mean answer takes at most 3% longer. No match is made longer.

| Rule | Duels | Tables | Two-Headed Giant | Answer time in duels |
| --- | --- | --- | --- | --- |
| 130 `Danger` | 50.0 ± 0.3% | 49.8 ± 1.5% | 47.5 ± 4.1% | +0.1% |
| 131 `Unblocked` | 50.0 ± 0.2% | 48.9 ± 1.5% | 48.3 ± 2.3% | -0.5% |
| 132 `Trample` | 49.8 ± 0.4% | 50.1 ± 2.6% | 50.0 ± 0.0% | -1.2% |
| 133 `Graves` | 50.0 ± 0.0% | not played | not played | +0.3% |
| 134 `Volley` | 50.0 ± 0.0% | not played | not played | +0.2% |
| 135 `Unneeded` | 49.9 ± 0.1% | not played | not played | -0.3% |
| 136 `Doomed` | 50.0 ± 0.1% | not played | not played | +0.6% |
| 138 `Onset` | 49.9 ± 0.1% | not played | not played | +0.3% |
| 139 `Effort` | 50.0 ± 0.0% | not played | not played | -0.4% |
| 140 `Purse` | 50.0 ± 0.2% | not played | not played | -0.1% |
| 136 to 139 together (137 is [deleted](#errors-found-in-its-own-games)), 2000 deals of duels | 49.9 ± 0.4% | 49.5 ± 1.5% | 50.0 ± 2.3% | +0.3% |

None meets the bar, so none is on at any level. "Not played" is a match that is open, not an even one. What the matches say:

- The rules decide next to no deal. Of 1000 deals of duels the result changes with the rule in 0 (133, 134), 2 (136, 138), 3 (131), 7 (130) and 15 (132). Of 200 tables 130 changes 9 (4 won).
- The duel decks and themed decks hold few of the cards the rules are for. Rules 141 and 142 have no match, and the real precons are not measured (they need the card download).
- Each of 136, 138 and 139 makes the position of the suite it is for (`sacrifice_what_dies_anyway`, `attack_for_the_triggers_that_kill`, `exert_for_the_second_combat`) and loses none: 193 of 209 each, 196 with all rules, 192 without. Rule 134 kills with two and three Lightning Bolts where no level does (`gap_positions`). `tests/game/brain_trials.rs` holds the positions of each rule.
- 131 costs games at a table of four: its seats outlast the others in 48.7 ± 0.9%. In Two-Headed Giant the middle of 130 and of 131 is under 49% with the interval across even; 132 changes no deal there.
- The evaluation: `eval_blind 130 131 132 133` gives four flashback cards in a graveyard 3.1 instead of 0, a 3/3 with fear 0.27 more. `foresight` on 180 positions of duels: the log loss changes by −0.0007 ± 0.0010 with 130, 0 with 131, −0.0005 ± 0.0033 with 132, +0.0001 ± 0.0004 with 133 and −0.0010 ± 0.0032 with all four; and on 42 positions of Commander tables by 0 with 130 and 131, −0.0012 ± 0.0025 with 132, +0.0001 ± 0.0002 with 133 and −0.0026 ± 0.0047 with all four: no term shows a gain.

### Errors found in its own games

`bot_gaps` over 100 duels from 2500100 and 15 pods from 2510000 (1,157 decisions of Normal, 36 with a better move). "Quick" and "Normal" are games won more of a hundred when the quick policy or Normal plays on from there, over 96 worlds each; `duel normal show <seed> <nth>` shows the position, `pod` for the last. A cause is A in no list, B judged lower, C cut by a rule or a level.

| Move | Position | Quick | Normal | Cause |
| --- | --- | --- | --- | --- |
| attacks with one creature, not with all fourteen | 2500125 222 | +95 ± 4 | +66 ± 10 | A: the model of the blocks stops where no block pays for itself and reads a kill (151) |
| puts back the cards it cannot cast, not the cheap ones | 2500123 83, 2500116 22 | +18 ± 9, +15 ± 10 | +26 ± 9, +9 ± 10 | A: a card on top of the library is judged as lost (148) |
| takes the pile of spells, not that with more cards | 2500104 90 | +22 ± 9 | +21 ± 8 | B: cards in hand count alike (150) |
| attacks with a 6/5 while the blockers are small or tapped | 2500160 83 | +16 ± 9 | +20 ± 9 | C: Normal compares no attacks by playing them on |
| blocks no Groundbreaker that is sacrificed at the end of the turn | 2500106 31 | +22 ± 8 | +18 ± 9 | C: the attacker counts as if it stayed (149) |
| bolts the untapped one of two equal creatures before the attack | 2500161 31 | +10 ± 7 | +15 ± 8 | B: both are worth the same as the stack settles |
| casts Giant Growth on a 4/2 with Rancor before the attack | 2500185 75 | +49 ± 10 | +15 ± 10 | C: a trick waits for combat |
| casts a creature with both lands, not keeping them for a Counterspell | 2500164 31 | +18 ± 9 | +11 ± 9 | C: the mana held for the answer costs more |
| holds a land before combat | 2500100 58 | +20 ± 9 | +10 ± 9 | B: the seventh land counts on the table, not in the hand |
| casts a wipe before its land | 2510004 131 (pod) | +35 ± 8 | -25 ± 15 | no error: the quick policy plays on badly |

Of the 28 in duels ten hold in Normal's games, the tenth an Opt not cast in a combat window that counts as idle (2500104 172); the other kinds are even there or worse (a Prospector's sacrifices in combat -12 ± 8, no card of an opponent's library -39 ± 11), so they are faults of the quick policy.

At a table of four `bot_gaps` looks at 420 decisions of 36 pods from 2600000: 13 have a better move by the quick policy, 118 are given up for their cost. Seven of the eight found in the 15 pods from 2510000 hold no better move in Normal's games over 40 worlds, and the eighth (2510012 606) does not come up any more. What holds is about fights ("Quick" and "Normal" are here the share of the opponents outlasted, in points of a hundred):

| Move of a pod | Position | Quick | Normal | Mended by (below) |
| --- | --- | --- | --- | --- |
| attacks with other creatures at 7 life | 2600021 291 | +33 ± 0 | +28 ± 4 | none |
| does not attack | 2600004 57 | +20 ± 11 | +27 ± 14 | none |
| blocks the largest attacker with two | 2600022 184 | +28 ± 2 | +24 ± 5 | none |
| blocks instead of taking the damage | 2600011 413 | +24 ± 5 | +21 ± 9 | in part: 156 blocks, but another attacker |
| puts a counter on another creature of its own | 2600009 368 | +15 ± 6 | +14 ± 5 | none |
| does not attack where the attack costs it a creature | 2600030 84 | +14 ± 10 | +8 ± 12, not proven | the comparison of fights |

- Six more are not proven in Normal's games, among them every play at priority looked at (2600004 298, 2600010 83, 92, 94 and 154, 2600021 34).
- Somebody else about to win (`WHEN=leader`): 100 decisions of 46 pods from 2602000, none with a better move, 46 given up. Two others who could kill the seat together (`WHEN=exposed`): 52 decisions of 9 pods from 2602500, one with a better move by the quick policy, 24 given up. Whom a seat attacks costs games at one position, 2600021 291.
- Hard and Very Hard answer these positions as Normal does.
- The spells that draw for everybody or for a cost are right in hand. Cast instead of held at five tables they win this many games more of a hundred, on average: Words of Wisdom 1.4, Minds Aglow 1.2, Cut a Deal 1.1, Secret Rendezvous 0.5, Intellectual Offering -1.3, Frantic Search -6.1, Burning Inquiry -7.7 (`WHY='<card>' WORTH=<worlds> unplayed`, 60 to 100 worlds a table).

Rules 148 to 152 each mend one error that `bot_gaps` or `unplayed` finds in games of Normal.

| Rule | What it does |
| --- | --- |
| 148 `PutBack` (`brain/needs.rs`) | cards of the hand that go on top of the library are those the seat cannot use yet, as it draws them again |
| 149 `Passing` (`brain/leavings.rs`) | a creature that leaves in this turn's end step is worth next to nothing in a fight |
| 150 `Prized` (`brain/needs.rs`) | of two piles it has seen, the seat takes the one it can use, not the one with more cards |
| 151 `Chumps` (`brain/clash.rs`) | the defenders an attack is weighed against block to live, also where no block pays for itself |
| 152 `Drawn` (`brain/threat.rs`) | a card a simulation draws unseen counts as what the library holds on average, not as the one that came |

The bar, set before the first game: `normal*1:with=<n>` against `normal*1`, each deal both ways, on decks that hold the cards the rule is for, no match made longer. A plain error is mended when the match does not show that the mend loses games: the middle at least 49% and the 95% interval not wholly under even, in duels and for the five together in pods (60 deals of `cpod` from 2523000), and the mean answer takes at most 3% longer. 148 plays 600 deals of `DECKS=putback` from 2520000, 149 600 of `DECKS=fleeting` from 2530000, 150 600 of `DECKS=putback` from 2535000, 151 600 of `1v1` from 2550000 and 152 600 of `duels` from 2560000. Hard and Very Hard play the five together under the same bar, at a tenth of their clock: 200 deals of `duels` from 2570000 for `hard*0.1`, 100 from 2575000 for `veryhard*0.1`; a level that misses it plays without them.

| Rule | Deals | Won | Answer time |
| --- | --- | --- | --- |
| 148 `PutBack`, `putback` | 600 | 50.3 ± 0.5% | +1% |
| 149 `Passing`, `fleeting` | 600 | 59.3 ± 1.6% | -2% |
| 150 `Prized`, `putback` | 600 | 50.0 ± 0.0%, no deal changes | +1% |
| 151 `Chumps`, the creature mirrors | 600 | 53.1 ± 1.1% | -7% |
| 152 `Drawn`, `duels` | 600 | 49.9 ± 0.7% | +0.1% |
| the five together, `cpod` | 60 | 53.3 ± 5.1%, opponents outlasted 51.5 ± 2.7% | +8% |
| the five together, `hard*0.1`, `duels` | 200 | 50.0 ± 1.4% | -1% |
| the five together, `veryhard*0.1`, `duels` | 100 | 51.0 ± 1.4% | +4% |

- All five win enough to meet the bar at each level; the time is over it in the matches of pods and of Very Hard alone, and not on the same questions (next line). They play at every level with the rules up to 129 (`knobs::ACCEPTED`); `without=<n>` leaves one out.
- The two bots of a match answer other questions, so the time of a match also tells how long and how full its games are. Asked the same questions (`LEVEL=normal WITHOUT=<n> thought_cost`, 9,600 decisions of 24 pods from 2590000), a bot with 152 applies 0.1% more answers than without it and with each of the others the same number; in instructions 152 costs 0.4% and each of the others at most 0.2% (2,400 decisions). Very Hard applies the same number of answers, to 0.01%, and gives the same answers with each and without it (`thought_cost 8 12 2595000 6`, 96 decisions). The 8% in pods and the 4% of Very Hard are of the games. At the levels that search no pod is played.
- 151 is the largest: with as many creatures on both sides the model of the blocks reads an attack by everybody as a kill, and the attackers lie tapped when the defender strikes back.
- 152 is why Normal empties The Aetherspark for two cards where the evaluation reads the +1 higher: the draw is played once, a Murder among the two cards counts 7 points as an answer held, and the best of several plays is the one that drew it. Every play that draws is judged so, not only planeswalkers. An ability of an Equipment that does not attach it is no longer judged by the attack either (`moves_equipment`).
- 152 also ends casts that luck alone decided: Frantic Search, Cut a Deal, Secret Rendezvous, Burning Inquiry and seven more spells that draw score under nothing at every table of the bench with the rule and without it, and were cast where the cards drawn in the simulation were good ones (`tests/fixtures/unplayed.tsv`). Hard still empties The Aetherspark at three tables: it judges a main-phase play to the next turn's combat and casts there the very cards the simulation drew.
- Rule 137, an attack counting on the pump spell in hand, is a matter of judgement with a bar of its own: 1,000 deals of `DECKS=tricks` (ten pump spells) from 2540000, on when it wins more with the whole interval and the mean answer takes at most 3% longer. It scores 50.5 ± 1.4% and an answer takes 42% longer, so it is deleted.

Rules 154 to 156 and the switch `combat=1` each answer one more cause found in those games. 154 and 155 are off. 156 and the comparison play together at Normal among several opponents ([Fights among several opponents](#fights-among-several-opponents)); Hard and Very Hard compare their fights at any table.

| Tried | What it does |
| --- | --- |
| 154 `Stakes` (`brain/priority.rs`) | the mana of an answer is worth no more than the dearest spell an opponent can pay for next: one point for each of their mana sources and the land to come |
| 155 `Ready` (`brain/eval.rs`) | before its own combat the seat reads its attack against the creatures that are untapped now |
| 156 `Beset` (`brain/eval.rs`) | among several opponents the seat's own life counts half as much again, as each of them may come for it |
| `combat=1` (`Settings::combat_search`) | Normal compares its attacks to the end of combat and its blocks to the next turn's combat by playing each on, as Hard does |

The bar, set before the first judged game: `normal*1:with=<n>` against `normal*1`, each deal both ways, no match made longer. A rule goes on at a level where it wins more games with the whole 95% interval, or plays even in pods and duels (the middle at least 49%) while the pilot wins clearly fewer, and the mean answer takes at most 3% longer on the same questions. 155 is judged by the 400 deals it was tried on, the others by fresh ones.

| Match | Deals | Won | Opponents outlasted | Instructions, same questions |
| --- | --- | --- | --- | --- |
| 154, `1v1` with `DECKS=interaction` from 2610000 | 600 | 50.5 ± 1.2% | | |
| 155, `duels` from 2603000 | 400 | 50.0 ± 0.7% | | |
| 156, `tables` from 2620000 | 200 | 52.8 ± 3.9% | 53.1 ± 2.0% | +2.4% |
| 156 again, `tables` from 2700000 | 500 | 49.6 ± 2.4% | 51.4 ± 1.3% | +2.4% |
| `combat=1`, `tables` from 2670000 | 200 | 53.2 ± 3.9% | 52.3 ± 2.1% | |
| `combat=1`, `duels` from 2675000 | 600 | 50.5 ± 1.3% | | |
| a leaner `combat=1`, `tables` from 2710000 | 500 | 49.7 ± 2.3% | 49.9 ± 1.3% | +2.9% |
| `combat=1,with=156` together, `tables` from 2680000 | 300 | 56.0 ± 3.3% | 52.5 ± 2.0% | at least +8.2% |
| the two together again, `tables` from 2720000 | 300 | 55.2 ± 3.4% | 53.0 ± 2.1% | at least +8.2% |

- The two together win more with the whole interval in both matches of fresh deals and miss this bar by their time alone; a third match of fresh deals confirms them (below), where the time they take is told too. Each alone is even in pods.
- The 8.2% is measured on a version that compares fewer attacks and blocks. What the comparison costs splits into 4.3% for attacks, 1.8% for blocks and 2.1% for 156, whose seats face other questions.
- The leaner comparison weighs the chosen attack against staying home, and its blocks to the end of combat, among several opponents alone. It fits the bound and wins nothing, so it is deleted.
- Two more rules are deleted. That a line of two plays casts no card it drew does not keep The Aetherspark at Hard, whose loss is in the play to the next turn, and changes no result in the 89 deals of `hard*0.1` played of 200. That an opponent's losses in a fight count half among several rests on a knob that wins nothing (`rivals=0.3`: 46.5 ± 6.2% of 100 deals of pods), so it is not played.

### Fights among several opponents

Normal follows rule 156 and compares its attacks and blocks by playing them on (`Settings::melee`) while several opposing teams are in the game (`eval::among_several`). In Two-Headed Giant it compares as well (`eval::in_a_melee`) and its life counts as it is. In a duel, against a single team with lives of its own and in a boss fight, and at a table of four once one opponent is left, it plays as without both.

The bars, set before the first game. Every match plays each deal both ways from fresh seeds, and none is made longer.

| Question | Games | Bar |
| --- | --- | --- |
| Normal as it is against `normal*1:melee=0,without=156` | 300 deals of `tables` from 2800000 | on when it wins more with the whole 95% interval over 50%; the time is paid for by work saved elsewhere |
| The same in duels and Two-Headed Giant | 60 deals of `duels` from 2801000, 30 of `giant` from 2802000 | no result changes |
| Two-Headed Giant with the comparison there too (`combat=1,with=156`; 156 counts opposing teams and changes nothing there) | 150 deals of `giant` from 2804000 | on there only when it wins more with the whole interval |
| `hard*0.1:with=156` against `hard*0.1` | 80 deals of `tables` from 2810000 | on at Hard when it wins more with the whole interval and the mean answer takes at most 3% longer on the same questions |
| `veryhard*0.05:with=156` against `veryhard*0.05` | 40 deals of `tables` from 2820000 | the same for Very Hard |
| Two mends of the comparison together: it gives up no kill that blocks cannot stop, and the evaluation counts the hardest next attack of several opponents and half of the others | 300 deals of `tables` from 2805000 | on when they win more with the whole interval and the mean answer takes at most 3% longer on the same questions |
| A seat played as a person who attacks nobody, and one that leads on the board | 20 pods each from 2830000, with the bots as they are and with the former ones | attacked at most as often beside an even share as by the former bots, within the interval, and out of the game no sooner |

| Match | Deals | Won | Opponents outlasted | On |
| --- | --- | --- | --- | --- |
| Normal against the former one, `tables` | 300 | 54.9 ± 3.3% | 54.2 ± 2.1% | yes |
| the same, `duels` | 60 | 50.0 ± 0.0%, no deal changes | | |
| the same, `giant`, where neither then compared | 30 | 50.0 ± 0.0%, no deal changes | | |
| Normal with the comparison against Normal without, `giant` | 150 | 54.0 ± 3.1% | | yes |
| Hard with 156 (`hard*0.1`), `tables` | 80, three games given up after 150 s | 47.8 ± 6.2% | 50.5 ± 3.7% | no |
| Very Hard with 156 (`veryhard*0.05`), `tables` | 40, two games given up after 150 s | 50.0 ± 7.6% | 50.0 ± 5.1% | no |
| Normal with the two mends of its comparison, `tables` | 300 | 48.5 ± 2.9% | 49.0 ± 1.6% | no, deleted |

- Compared, Normal leaves alone most kills of one opponent after which the others could kill the seat (11 of 14 on 200 random boards of four seats, 2 on those of three), which it makes without the comparison. A kill they cannot answer it always makes (`brain_sense`, `no_attack_misses_a_kill_or_throws_creatures_away`). It also keeps a lone flyer home from three boards that could kill it together (`a_crowded_table_does_not_hold_the_flyer`) and does not send both its creatures at the one player without any (`walls_elsewhere_do_not_stop_an_attack`): the evaluation charges the next attack of every opponent in full. The two mends change the first two and win nothing. In the suite Normal scores 190 of 209, the former one 192.
- Of the 5,000 most played cards Normal leaves one ability alone at the bench's tables that it used before on each of three: the exile of Niko, Light of Hope, the colour change of Unctus, Grand Metatect and the untapping of North Pole Patrol, plays worth under one point or changed for another.
- A boss and the heroes play in two teams, so a boss fight has one opposing team and Normal plays it as before; a test holds that in place of a match (`fights_are_compared_where_more_than_two_seats_fight`).

What an answer of Normal takes on the same questions (`LEVEL=normal TIMES=5 thought_cost`, with `COMBAT=0 WITHOUT=156` for the former bot; instructions by `callgrind` over 1,600 decisions, less `--setup`):

| | Former | Every attack played on | Attacks of one shape once |
| --- | --- | --- | --- |
| mean, 9,600 decisions of 24 pods from 2590000 | 0.39 ms | 0.43 ms | 0.43 ms |
| longest of them | 41 ms | 42 ms | 42 ms |
| mean, 4,800 decisions of 12 pods from 2840000 | 0.42 ms | 0.42 ms | 0.40 ms |
| longest of them | 57 ms | 56 ms | 55 ms |
| answers applied, 9,600 decisions | 30,980 | 38,182 | 36,093 |
| instructions, 1,600 decisions | 2,075 M | 2,552 M (+23%) | 2,396 M (+15.5%) |

- Attacks of one shape played once, and a single choice not played at all, give the same answers on all 14,400 decisions. Five sixths of what is left are attacks played on to the end of combat; the forecast of blocks is a small part of it.
- The milliseconds are of a busy machine and differ by a tenth from run to run, the instructions do not. The 15.5% is more than the 8.3% saved elsewhere.
- In a simulation in which no seat plays anything, every player passes at once over an empty stack (`Engine::pass_round`): the same answers on the 19,200 decisions of 48 pods from 2590000 and 2840000, with 21,237 answers applied on the first 9,600 where it took 36,093. Of the instructions, `LEVEL=normal thought_cost 4 400 <seed>` under `callgrind`, inside the thoughts alone:

| | Former bot | Now | Former bot, passing at once | Now, passing at once |
| --- | --- | --- | --- | --- |
| from 2590000 | 2,070 M | 2,386 M (+15.3%) | 2,043 M | 2,356 M (+15.3%) |
| from 2840000 | 1,888 M | 2,119 M (+12.3%) | 1,864 M | 2,092 M (+12.2%) |

- So Normal takes 1.3% fewer instructions, and the comparison still costs 12 to 15%. Two thirds of that are 56 of the 174 attacks played on, those that trigger something with a choice of targets, each played on for every likely target. Reading the other combats off a copy without log or windows tells the same scores and saves nothing: what such a combat costs is its triggers, its blocks and its state checks.
- Passing at once over an object of the stack saves 4% and loses combos: the watch for loops sees too few passes, and `combo_drill` with Dualcaster Mage wins 2 of 14 in place of 4 (`the_seat_answers_itself`).

- In the match of Two-Headed Giant an answer takes 3.8 ms with the comparison and 3.3 ms without, 15% more, on the questions of each side.

How the three other bots treat one seat of a pod, 20 deals each, an even share being 1 (`aim_watch guest`):

| | The seat attacks nobody, now | Former | Difference | The seat leads on the board, now | Former | Difference |
| --- | --- | --- | --- | --- | --- | --- |
| attacks at it beside an even share | 0.84 | 0.83 | 0.02 [-0.17, 0.24] | 1.50 | 1.17 | 0.33 [0.11, 0.63] |
| power sent at it beside an even share | 0.90 | 0.82 | 0.08 [-0.22, 0.41] | 1.49 | 1.23 | 0.26 [0.02, 0.71] |
| turn of the table it falls or wins | 42.6 | 42.7 | -0.2 [-4.7, 4.2] | 25.5 | 24.1 | 1.5 [-0.6, 3.5] |
| opponents it outlasts, of three | 0.90 | 1.10 | -0.20 [-0.55, 0.20] | 2.35 | 2.55 | -0.20 [-0.50, 0.05] |
| games it wins | 0.10 | 0.00 | 0.10 [0.00, 0.25] | 0.60 | 0.70 | -0.10 [-0.30, 0.10] |

- A seat that attacks nobody meets the bar: it is attacked less than its share, no more than by the former bots, and falls no sooner.
- A seat that leads from the start with two 6/6 and three lands misses it: it is attacked half as often again as its share, and more than by the former bots with the whole interval. It is out of the game no sooner and still wins 12 of 20 games. That the leader is attacked most is a reason a player accepts, so the change stays on.
- In one game of a seat that attacks nobody (2830012) Endless Ranks of the Dead makes 6,305 Zombies and the watchdog ends it; it counts as it stood at the last attack.

The errors of fights found in Normal's games have no mend. In the present games, played on in 96 to 100 worlds:

| Position | Better by | What was tried |
| --- | --- | --- |
| 2600004 57, attacks where it should stay home | +21 ± 11 | Played on, both are worth the same to 0.4 points. Hard, which looks through the next turn's combat, attacks as well |
| 2600022 184, two blockers in front of a 12/12 with trample | +24 ± 3 | The bot does not list that block. Listed, it scores 7.5 points under no block: two creatures count more than 6 life of 21 |
| 2600021 291 and 2600009 368 | | The games of these seeds no longer come to the position |

- The gain of `bot_gaps` at a table of four is the share of the opponents outlasted, in points of a hundred, and not games won. The two blockers outlast 24 more and win 1 game of a hundred more: the seat falls later and wins no oftener.
- Two rules were written for them and change neither move, so they have no match and are deleted: a lethal attack to come costs at least what one that leaves a single life does, and attacks of several opponents that kill together count as half of one that kills alone.
- The evaluation reads a lethal attack to come as 30 points, whatever the life. Among several opponents rule 156 reads an attack that leaves 1 life of 37 as 34 points, so the smaller loss can cost more.
- Hard empties The Aetherspark at two of the ten tables of the bench, and no lucky draw is the cause: the play gains 20.6 points in the library as dealt and 15.0 on average over it and three redealt ones. Judging such plays over several libraries changes no answer at the ten tables, so that rule is deleted without a match.

### Judgement of a table

`judgement play` writes what the evaluation says of every seat at each first main phase and, at the end of a seat's turn, which opponent's next attack it reads as deadly; `judgement/report.py` compares that with who won and who fell before their next turn. Each seat judges by what its level may know.

How often the seat that stands best at a first main phase wins the game, in 300 pods of Normal from 2900000 and 100 of Hard (`hard*0.1`, 97 of them decided) from 2901000; chance is 25%, 33% and 50%:

| Seats alive | Notes, Normal | By the evaluation | By `threat::danger` | By life alone | Notes, Hard | By the evaluation | By `threat::danger` | By life alone |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 4, first third of the game | 4,945 | 24% | 24% | 26% | 1,380 | 23% | 23% | 26% |
| 4, second third | 4,887 | 29% | 32% | 33% | 1,386 | 27% | 28% | 29% |
| 4, last third | 2,058 | 43% | 44% | 39% | 633 | 33% | 42% | 43% |
| 3 | 1,971 | 59% | 59% | 46% | 449 | 46% | 48% | 54% |
| 2 | 1,262 | 77% | 71% | 65% | 374 | 72% | 71% | 72% |

With four seats alive the evaluation tells next to nothing for a third of the game, and never more than life alone until the last third.

Falls between a seat's own turns, and what the evaluation called the seat at the end of the turn before (deadly: one opponent's next attack kills it):

| | Normal | Hard |
| --- | --- | --- |
| Falls | 899 | 291 |
| of them called deadly before | 412 (46%) | 143 (49%) |
| Seats called deadly that fell | 412 of 561 (73%) | 143 of 201 (71%) |
| Seats called safe that fell | 487 of 14,248 (3%) | 148 of 3,922 (4%) |
| Safe from each opponent, not from all of them together, and fell | 79 of 343 (23%) | 32 of 141 (23%) |

Seats called safe that fell, by the first cause that holds (`report.py`):

| Cause | Normal | Hard |
| --- | --- | --- |
| Creatures that were there and should have been blocked, of one opponent | 98 | 24 |
| The same creatures grown, of one opponent | 82 | 29 |
| The same two, of several opponents | 76 | 33 |
| Damage and loss outside combat | 58 | 5 |
| Creatures that came since | 47 | 18 |
| A commander's 21 damage | 39 | 7 |
| A bit of everything | 49 | 21 |
| Poison, an empty library, other ends | 29 | 1 |
| A combo of an opponent that was near | 9 | 10 |

- The step at the kill is the largest error: of the seats that faced an attack for 3/4 to all of their life 28% fell, for half to 3/4 15%, for all of it or up to a quarter more 62%, for twice it 84%.
- It trusts blockers too much. An opponent's whole power beside the seat's life tells falls apart better than the damage that gets past the blockers (0.92 against 0.87 of the area under the curve, on the half of the games the fit had not seen). A third of the stopped power on top calls 56% of Normal's falls deadly with 58% of the calls right, and 58% of Hard's with 66%.
- A combo of an opponent is near (a chance of at least a quarter to be done next turn, `combo::near`) at the end of 195 of Normal's 14,809 turns; 30 of these seats fell, 15%. Hard, which knows the lists, sees one at 129 of 4,123, and 20 fell. Where the seat that made them fall had one, the evaluation had counted it in 18 of Normal's 899 falls and 15 of Hard's 291. Falls of several seats in one turn outside combat are the likeliest work of a combo: of 20 with Normal 19 came where no combo or a faint one showed, of 10 with Hard 6.

The bars, set before the first game. Every match plays each deal both ways from fresh seeds, and none is made longer.

| Question | Games | Bar |
| --- | --- | --- |
| Rule 157 `Deadly`: among several opponents the lethal attacks to come cost half of all the seat has, half of what is left for each more, and never less than 30 | 300 deals of `tables` from 2910000, `normal*1:with=157` against `normal*1` | on when it wins more with the whole 95% interval over 50% and the mean answer takes at most 3% longer |
| Rule 158 `Breach`: among several opponents the next attack at the seat counts a third of the power its blockers would stop | 300 deals of `tables` from 2911000, `normal*1:with=158` against `normal*1` | the same |
| Rule 159 `Looming`: among several opponents each attack to come costs the share of all the seat has that seats facing one as hard fell to in the pods from 2900000, from 6% at 3/8 of their life to 84% at twice it | 300 deals of `tables` from 2912000, `normal*1:with=159` against `normal*1` | the same |
| Rule 159 once more, as the first match (52.7 ± 3.0%) missed its bar by 0.3 points; judged by itself, the first 300 deals not counted in | 300 deals of `tables` from 2913000 | the same, the time on the same questions (`thought_cost`) |
| The judgement with a rule that met its bar | 300 pods of Normal from 2902000 and 100 of Hard from 2903000 | truer: a larger share of the falls is called deadly before, and at least half of the calls are right |

| Match, `tables` | Deals | Won | Opponents outlasted | Mean answer | On |
| --- | --- | --- | --- | --- | --- |
| Rule 157 | 300, in two halves: 52.7 ± 2.6%, 48.8 ± 1.6% | 50.7 ± 1.5% | 49.9 ± 0.9% | 5.0 ms against 5.1 | no |
| Rule 158 | 300, in two halves: 47.2 ± 4.2%, 47.5 ± 4.3% | 47.3 ± 3.0% | 49.4 ± 1.7% | 4.3 ms against 4.3 | no |
| Rule 159 | 300 | 52.7 ± 3.0% | 52.9 ± 1.7% | 5.0 ms against 4.7 | no, by 0.3 points |
| Rule 159 once more | 300 | 51.4 ± 2.9% | 51.0 ± 1.7% | 6.8 ms against 6.6, the same instructions on the same questions (-0.4%) | no |

- Before rule 157 death is the smaller loss from 30 life on: 30 points against more for the attack that leaves a single life. With it no attack a seat lives through costs as much as one that kills it, at any life (`death_costs_more_than_a_single_life_left`). That decides no more games.
- Rule 159 wins a little more in both matches and in neither by enough. It stays off; a match long enough to tell two points is bt1t. With it the seat that leads on the board is attacked 1.69 times its share where Normal as it is attacks it 1.57 times, on the same 20 deals, a difference of 0.12 [0.01, 0.28].
- As Normal plays, the leader is attacked 1.66 [1.28, 2.07] times its share on 20 deals from 2830000 (1.09 by the former bot), the same with every simulation passing at once as before.

What each reading says on games it was not made on, 299 pods of Normal from 2902000 (896 falls) and the 97 of Hard above (291 falls):

| | Normal | Hard |
| --- | --- | --- |
| Falls called deadly before, as it is | 397 (44%), 75% of the calls right | 143 (49%), 71% |
| with a third of the stopped power (rule 158) | 485 (54%), 63% | 169 (58%), 66% |
| Falls the curve of rule 159 expects | 884 | 325 |
| Seats it gives 5 to 15% | 8% said, 6% fell | 9%, 5% |
| 15 to 30% | 21%, 19% | 21%, 15% |
| 30 to 50% | 37%, 35% | 36%, 39% |
| 50 to 70% | 61%, 65% | 61%, 63% |
| over 70% | 83%, 80% | 85%, 75% |
| Mean squared error of the curve, and of the step at the kill at its best | 0.038, 0.041 | 0.042, 0.045 |

- The bar for the judgement asks for a rule that met its own; none did, so these numbers describe rules that are off. Hard was not played on further fresh seeds: its column is the second reading of the same 97 games.
- Rule 158 by causes, falls of Normal called safe: creatures that were there 159 to 118, creatures that grew 116 to 101. It is truer in both and plays worse: a seat that fears more keeps more at home.

### Blocks by arithmetic

Rules 73 and 74 against the same bots without them (`pack=5`): the same strength at a tenth of the work on crowded boards. The three pod rows weighed together give 49.9 ± 0.7% outlasted.

| Games | Won | Opponents outlasted | Deals |
| --- | --- | --- | --- |
| Normal, pods | 49.4 ± 1.4% | 49.8 ± 0.8% | 599 |
| Hard (`hard*0.3`), pods | 50.8 ± 3.3% | 51.7 ± 2.0% | 300 |
| Normal, duels | 49.4 ± 1.2% | | 400 |
| Hard on the live clock, pods | 47.8 ± 4.2% | 47.9 ± 2.5% | 200 |

- Where the two block differently, both played out in redealt worlds, arithmetic is worth 1.6 ± 0.8 points of a hundred more (667 declarations of 120 fresh games): nothing up to 9 pairs of attacker and blocker, 7.9 ± 3.7 for 10 to 29 pairs, 14.0 ± 9.1 for 30 and more.
- A quick declaration on a playout board costs 251 M instructions instead of 3,533 M (big board), 106 M instead of 1,077 M (tokens) and 23 M either way (mana rocks).
- Engine answers a second in a playout (`board_cost all 400`, median of 11 runs): big board 6,780, tokens 8,511, mana rocks 6,240, early 36,000 ([performance.md](performance.md), Playouts).

### Long games

A game at a table of four that lasts longer than 150 s is slow in its answers, not endless: every game below comes to its end (`long_games pod`, each config at the seats of both rotations).

| Deal | Turns | Answers | Thought, by rotation | Longest thought |
| --- | --- | --- | --- | --- |
| 2141184 | 35, 40 | 1,574, 1,759 | 2 s, 2 s | 0.1 s, 0.1 s |
| 2142171 | 48, 48 | 2,255, 2,255 | 2 s, 2 s | 0.1 s, 0.1 s |
| 2142096 | 53, 63 | 2,520, 3,245 | 2 s, 12 s | 0.1 s, 0.3 s |
| 2142171 without the rules 148 to 152 | 61 | 3,498 | 24 s | 0.9 s |

The tables hold 50 to 100 permanents, many of them Auras, and a Pearl-Ear, Imperial Advisor. A static ability that gives spells no more than a way to pay does not copy the game for each card in hand ([performance.md](performance.md)); with the copy a single thought there takes up to 9.7 s. The layers try an effect against those alone that touch what it reads ([engine.md](engine.md), Continuous effects); tried against all, a thought takes up to 5.9 s. What an effect was found to do stands for the next round of its layer (`layers::Told`); asked afresh, the longest thought of the last row takes 0.95 s, not 0.87 s. What is left is the work of trying each play at such a table.

A pod of precons (`deck_lives 'normal*1' 1 2400499 1`) has a player whose creature tokens copy themselves with every land: 33, 65, 129 and 257 triggers that resolve one by one. A bot across the table that passes on each after a thought of 0.6 s needs minutes for one land, and the game has no end in 24 minutes. With one thought for ten or more of them (`brain/together.rs`) the game ends after 6,105 answers and 273 s, with 2,086 permanents on the table. 136 other pods from 2400000 on are the same turn for turn.

### Loops at a crowded table

With loops that run until the seat has what it can use, a turn in which 106 Ondu Spiritdancers waited on each other takes 1,512 answers instead of 8,000. At a table made for it (`tests/game/brain_loops.rs`) four seats that each copy what the others make need 555 answers instead of 2,694. In 199 pods of the real precons two games change, and the longest turns stay at 2,524, 578 and 495 answers.

### Tried and not kept

None of these is in the bots:

| Tried | Result |
| --- | --- |
| `Deep::doubt` 0.5 | 46 ± 10% (41 pod deals) |
| Rollouts that stop short of a round of the table, that judge only the seat's own casts, or that try activated abilities | not one result changed in 72 duel deals for the last |
| Hard's number of searches for Normal in place of 40 | 59.6%, but it aimed a Pacifism at its own team in Two-Headed Giant |
| The least valuable of its own first where a permanent of the seat's own has to be given up | 10 ± 10 fewer slips per 100 pods for Normal (298 pods), 8 ± 16 for Hard; with rules 50 and 51 Normal wins 49.0 ± 2.3% (199 deals) |
| Abilities and card-finding instants kept for an end step used in the second main phase instead, once an answer in hand no longer needs the mana | 45.8 ± 4.3% won, 48.9 ± 2.3% outlasted (71 deals) |
| Each attack Hard compares played in four redealt worlds and on once round the table | 49.2 ± 7.7% won, 47.7 ± 4.8% outlasted (61 deals), for six times the simulated answers an attack, though over 400 attack positions its picks are worth 1.7 ± 1.0 points of a hundred more |
| All creatures attack where the attacks to come are lethal whatever stays home | 0.6 ± 1.4 points on 16 attacks, 0.0 ± 0.0 on 36 |
| No target where none need be taken | two answers changed in 30 pods |
| Yes or no, cards and options before combat judged by the attack | 3.9 ± 5.1 points on 17 answers, 5.4 ± 10.3 on 15, −24 on 2 |
| Evaluation fits (`eval_tune`, SPSA over the 32 policy constants) | a lower held-out loss, but even play or lost suite cases |
