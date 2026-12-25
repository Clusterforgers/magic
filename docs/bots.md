# Bots

How the bot brains (`crates/mtg-testkit/src/brain`) decide, what the design draws on, and how they are measured. Server side (seats, slots, deadline): [server.md](server.md), Bot seats.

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
| Late move reductions | the root answers race: one clearly behind the leader (two standard errors of their difference) drops out, and the field narrows as the budget goes (`brain/race.rs`) |
| Move ordering, history | untried answers come in the order of their mean advantage earlier this game (`deep::History`), the heuristic answer first |
| Transposition table | root answers that do the same thing are merged; no table across redealt worlds |
| Quiescence | a search never stops with a spell on the stack or inside combat (`sim::reached`) |
| Mate search | `brain/endgame.rs` (Endgame below) |
| Texel tuning | `examples/eval_tune.rs` fits `eval::Terms` to self-play results |
| SPSA | `examples/spsa_tune.rs` tunes `brain/knobs.rs` and evaluation weights by paired games |
| SPRT | `examples/bot_tournament.rs` with `SPRT=elo0,elo1` |
| Opening book | mulligan and land rules (`choices::keep`), ramp first (`knobs.ramp`) |

## Approach

- **Clock**: every decision ends within 4.5 s of being asked (`clock::DECISION_CAP`). A timed brain runs under a hard stop (`clock::Stop`; the server adds its deadline and a flag it raises when it stops waiting) that every loop checks (`clock::stopped`): simulation steps, rollouts, judged casts, endgame worlds, block forecasts, tree iterations; the endgame probe has its own 0.4 s stop. On a crowded board the tree search gets a smaller share (`clock::board_share`: all up to 30 permanents, proportionally less beyond, never under 0.35). An untimed brain searches by count and replays with its seed; a paced brain (`paced_brain`, `Settings::paced`, the Delves simulator's) turns its clock into work (`Deep::work`, `PACED_WORK`, 1,300 applied answers a second, counted by `bot::applied`), so a simulated fight thinks as a live table does at a fifteenth of the untimed cost.
- **Team hands**: a bot reads no teammate's hand; each world it searches redeals every other seat's hand (`Engine::redeal`).
- **Threat model** (`brain/threat.rs`): card traits read once from the rules (engines, tutors, counters, removal, wipes, burn, fogs, tricks, flash); a permanent's danger beyond its body; a player's threat (board, engines, hand, mana, life), which picks whom attacks go at. With several opponents (`Knobs::archenemy`) attacks, burn and removal aim by threat, never at low life alone (only a kill that gets past every blocker counts it); opposing life counts flat; `mtg_engine::rivalry` (two rounds) adds retaliation (0.4 per point dealt to the seat's team) and a mild spread (0.2 per point past the least-hit opponent).
- **Boss's side** (`brain/spotlight.rs`, `brain/combat.rs`, `brain/targets.rs`): each boss-side seat attacks and targets the hero it eyes by the engine's rule (`mtg_engine::spotlight_aim`: `attack_aim`, `target_aim`), so bots and the log's `Event::FocusShifted` read one rule; candidates at another hero are dropped (`combat::keep_bound`, `targets::rank_targets`) except for the engine's exceptions ([delves.md](delves.md), Spotlight). Blocks stay free. Under an attack tax a declaration is cut to the mana the seat surely has (`bot::affordable_attack`).
- **Boss's Satchel** (`brain/satchel.rs`): each Satchel card waits for its cue (`mtg_core::cue::SatchelCue`: early turns, behind on board, a kill, lethal, protect, counter, combat, hand low, the heroes' end step, a mana threshold, the eyed hero's permanent, graveyard, board), set per card in the content (`cue`) or built in by name for the Drowned Spire. A reusable card's recast waits once its tax passes twice its mana value (two more for an urgent cue) or, for a calm cue, while the hand has a castable spell at least as big.
- **Evaluation** (`brain/eval.rs`): life, cards, permanents and mana per team, the threat model's engine values, and interaction in hand at its hold value (4 plus 1.6 per card in the opponents' hands, up to five; wipes 1.4 of it, counters 1.0, removal 0.8, fogs 0.6, burn 0.5, tricks 0.35; each further piece half the one before). Spending an answer has to beat keeping it.
- **Aim** (`brain/aim`): what a targeted card does to its target is read from its rules (`Aim::Good`, `Bad` or `Either`): a tally of what its effects, static changes, triggers and granted abilities give and take, and for whom, where one side has to outweigh the other 1.8 times. A drawback on a gift does not turn it; a card that pays its caster for the creature's death, a bonus that goads or a Vow is `Either`, and the search decides those. `targets::rank_targets` keeps a gift on the seat's own side (teammates and the boss's side included) and harm on the other while a legal target is there, at every level and with the clock run out. A card that finds targets only on the wrong side is held: `aim::misaimed` drops it from Easy's offers, the rollouts and the tree, and a judged play must gain `aim::MISAIMED` (20) more. The same reading aims copies, redirected spells, abilities and moved Auras, and picks the host of an Aura that enters without a target (`aim::placed`).
- **Interaction policy** (`brain/priority.rs`): a main-phase play that taps below a held counterspell pays its hold value (a quarter for removal and tricks) unless the hand would overflow; instant-speed answers and flash wait for the opponents' turn; colour choices name the colour of the opposing spell on the stack.
- **Opening hands** (`brain/choices.rs`): seven cards keep three to five lands, or two with a spell of mana value two or less; smaller hands keep two to their size less two.
- **Loops** (`loop_answer.rs`, every level): a loop that never ends and asks no one to act is a draw; otherwise one iteration is worth the seat's tokens and life gained plus the opponents' life lost, less the opponents' gains. A worthwhile loop runs 100 times (to its cap when it ends by itself); a worthless one stops. A Delves boss runs at most `BOSS_LOOP_CAP` (5) and never draws (`loop_answer_in`).
- **Search** (Normal, Hard): plays, attacks, blocks and targets are simulated on engine copies with quick policies for every seat and scored by the evaluation; responses settle the stack, combat plays run to end of turn. In rollouts a seat holding a counter counters a spell that threatens more than the counter's hold value.
- **Abilities** (`brain/priority.rs`, `brain/sim.rs`, `brain/targets.rs`): activated abilities are plays like spells. A judgement cut short is judged again on a 250 ms clock (`Settings::quick`), and a walker with nothing judged uses its first ability. Rollouts use a loyalty ability when they cast nothing in a main phase (`sim::walker_play`). A crew or animation before combat is judged by the end of the turn. At an opponent's end step an ability that loses nothing is played. Draw, life, scry and surveil effects aim at the own side first.
- **Payments** (`brain/choices.rs`, `brain/mod.rs`): `Auto` when the game can pay; a cost only an announced mana ability pays (`PayOptions.announced`) activates the first such ability and is asked again.
- **Dice, piles, sectors** (`brain/choices.rs`): a reroll takes dice below the middle face (`R706DiceOptions::favoured`); a roll to ignore is the lowest for the own side, the highest for an opponent; blockers as piles spread the survivors (`R509PilesOptions::spread`); sectors spread in turn (`P170aSectorsOptions::spread`). The random bot answers within bounds.
- **Endgame** (Hard, Very Hard; `brain/endgame.rs`): with an opponent in reach, each answer worth trying is played to the end of the turn in three redealt worlds; one that wins in all is played at once. A play made three times this turn (`REPEATS`) is not tried again; after 40 plays in a turn it takes no more priority plays.
- **ISMCTS** (Hard with `Deep::LIGHT`, Very Hard with `Deep::FULL`): the root answers race (`brain/race.rs`), the heuristic answer among them and the policy's tap-out costs charged. Each round plays every answer still open in one redealt world, so answers are compared by their differences in the same worlds, which spread far less than their scores; an answer two standard errors behind the leader drops out, and at most 6, 4, 3 and 2 race on past 15, 30, 50 and 70% of the budget. Below the root one tree is searched by UCB1. An opponent's blocks, and its counter reply when its redealt hand holds one, are minimizing nodes (paranoid reply); a node belongs to the seat that first chose there; with more than two seats a rollout plays once round the table. Rollouts judge each seat's main-phase casts (`Search::judged`: the four costliest castable spells, the stack settled with counters). The budget follows importance (up to 3× with lethal in reach, 2.5× over an opposing spell worth answering, 1.5× for combat and big spells, 0.5 to 0.6× for small plays). The leader replaces the heuristic answer when it is one standard error of their difference better (`Deep::trust` 0, `Deep::doubt` 1); spending interaction the heuristics keep, and attacks with more than two seats, need `Deep::guard` (0.05) more. An attack that dies to the crack back is vetoed when the heuristic's does not.
- **Options on demand** (`brain/glance.rs`): working out what a seat may do is most of what a simulated answer costs, and in most windows the quick policies pass whatever is offered. Simulations apply their answers under a filter (`mtg_engine::priority::passing_where`) that offers a pass alone in those windows, so a rollout costs half as much and plays the same game.
- **Combat damage** (`combat::assign_damage`): damage too small for every blocker kills the set of them worth most; an attacker that may ignore its blockers does so when that wins or is worth more than the blockers.
- **Common sense** (`knobs::Rule`): rules against plays no person would make, numbered so that the knob `sense` plays only those up to its number. Attacks: only the attacked player's untapped creatures block, a kill that no block stops is made (`combat::sure_kill`) unless the others kill the seat for it. The attack is not spread over the table: a creature that the aimed player's blockers would eat stays home, since sending it at another player costs 3 to 5 points of the win rate in precon pods. Blocks: a loss is graded by how far past lethal it is, so several blocks are built toward survival. Search: a pass on an empty stack is worth the table as it stands, and every play of a decision meets the same luck (`Search::luck`), so a play never wins by the other seats' dice. Worth: a card that draws or makes tokens once is no engine, a permanent is worth more on the table than in hand, and a sacrifice or discard gives up the least. Choices: names, creature types and colours come from the cards in sight (`brain/naming.rs`), and a hand of no land or lands alone goes back while more than five cards remain.
- **Tuning** (`brain/knobs.rs`, `eval::Terms`): policy constants and evaluation weights are parameters; a Texel or SPSA fit is kept only when it wins matches without losing suite cases. The hand-set weights stand.

## Measuring

- **Suite**: `brain/suite.rs` holds hand-made positions with their acceptable answers; `cargo run --release -p mtg-testkit --example bot_suite [level]` scores each level and theme.
- **Matches** (`examples/bot_tournament.rs`): each deal is played twice with sides swapped, so equal brains score exactly 50%. `DECKS=interaction` pairs the interaction decks (`Duel::INTERACTION`: Izzet, Dimir, Azorius) with every duel deck; `DECKS=auras` plays the Aura deck (`Duel::Selesnya`) against the decks that hold Auras; mode `pod` seats four, two per side; `cpod` deals random Commander decks (`commander_cards::commander_fuzz_setup`). `SPRT=elo0,elo1` stops at 5% error rates, on the scores of the deals played both ways (`match_stats::Pairs`), and in a pod on how often a seat of one side outlasts one of the other; the summary gives Elo with a 95% interval, the longest answer of both sides, what the searches did and how well the evaluation names the winner (`examples/probe`), the budget-cut judgements and the search overrides (`deep::tally`). `old-<level>` plays the frozen brains of `examples/legacy_brain` (`bot_suite` takes them too), `plain-<level>` a level without the common-sense rules and `sense-<n>` Normal with those up to `n`; mode `tables` deals the decks of `bot_sense`. `MISSED=1` simulates every main-phase and end-step pass of the strong side and counts the plays that beat it (`MISSED=fast` walkers only, `MISSED_SHOW=1` names cards).
- **Changed levels** (`examples/config`): `<level>*<share>[:<setting>=<value>,...]` thinks what the level's clock buys at a live table times `share`, whatever the machine's load; `<level>@<share>` thinks on the clock times `share`. The tournament and the suite take them (`veryhard*1` against `veryhard*0.25`).
- **Search** (`examples/search_bench.rs`): plays out every root answer of positions from Normal's games in the same redealt worlds and credits each search what its pick gains over the heuristic answer there, in points of a hundred, with its rollouts and time.
- **Sides**: `tests/game/brain_sides.rs` casts every Aura and single-target spell of the corpus and the drafts that helps or harms at three tables (an equal creature on each side, a far better one opposite, one only on the wrong side), at every level, judged and with the clock run out; none may go to the wrong side but for its `EXCEPTIONS`, each with a reason. Its ignored `measure` writes the list (`MTG_SIDES_OUT`, `MTG_SIDES_LEVELS`).
- **Slips** (`mtg_testkit::sense`): `cargo run --release -p mtg-testkit --example bot_sense -- <pod|duel|giant> <normal|hard|veryhard> [games] [first seed] [threads]` plays precon, themed and random decks and counts, per 100 games, the plays no person would make; `SHOW=n`, `ONLY=<slip>` and `TRACE=<seed>` show them, `SENSE=0` plays without the common-sense rules.
- **Clock**: `tests/game/brain_clock.rs` plays timed Hard and Very Hard games and asserts every answer ends within `clock::DECISION_CAP`, and that an answer stopped 60 ms in (or by the flag) runs at most 250 ms past its stop.

## Measured

| Level | Suite (86 cases, untimed, seed 7) | Abilities (11 of them) |
| --- | --- | --- |
| Easy | 40% | 5/11 |
| Normal | 97% | 11/11 |
| Hard | 97% | 11/11 |
| Very Hard | 97% | 11/11 |

- Aim over the pool (4,003 castings of cards that help or harm, both creatures there; without `brain/aim` → with it), and the cards cast with only the wrong side to aim at:

| Level | Wrong side, judged | Wrong side, clock run out | Cast with only the wrong side |
| --- | --- | --- | --- |
| Easy | 1392 → 0 | 1392 → 0 | not offered |
| Normal | 491 → 0 | 1319 → 0 | 306 → 0 |
| Hard | 424 → 0 | 1319 → 0 | 47 → 0 |
| Very Hard | 369 → 0 | 1319 → 0 | 101 → 2 (Corrupted Conscience, Unwilling Recruit) |

- With `DECKS=auras`, Normal against Normal without `brain/aim` scores 50.3% over 600 games (Elo +2, −26 to +30): the aim costs no strength.
- The suite's longest Very Hard answer is 3.8 s. In timed Commander pods 4 to 18% of Hard's priority judgements run out of budget; the fallback still finds a play in 94% of them.
- Against the legacy brains of the same level on the interaction pairings, untimed: Hard 1v1 59.1% over 232 games (+64 Elo, SPRT H1 accepted); Normal and Very Hard are even.
- Race, options on demand and combat damage together, against the same level without them (95% intervals over deals played both ways; SPRT accepts the gain unless noted):

| Games | Score | Deals |
| --- | --- | --- |
| Hard, Commander pods, on a clock (0.4 of a live one) | 61.0 ± 7.6% | 68 (23 with the combat damage) |
| Hard, duels, `DECKS=auras`, equal work | 55.7 ± 4.2% | 70 |
| Hard, duels, the combat damage alone | 52.7 ± 2.1% | 164 |
| Very Hard, duels, equal work, the race alone | 52.4 ± 4.0% (undecided) | 84 |
| Hard, four-seat pods of the duel decks, equal work | 58.2 ± 7.7% (undecided) | 49 |
| Hard, four-seat pods of the duel decks, on a clock (0.4 of a live one) | 45.8 ± 9.7% (undecided) | 36 |

- The same games take less thinking: on a live clock the mean answer in duels falls from 251 to 56 ms for Very Hard and from 92 to 30 ms for Hard, since a race ends once it is decided, and Hard's in Commander pods from 123 to 91 ms.
- What time buys, four times the work against one: Very Hard in duels 53.7 ± 3.6% (150 deals), about 13 Elo a doubling; Hard in four-seat pods 56.4 ± 4.8% (179 deals), about 22 Elo a doubling.
- Hard scores 61.6 ± 3.8% against Normal in duels (138 deals: 102 split, 34 won both ways, 2 lost both ways), Very Hard 48 ± 7% against Hard (30 deals). About three deals in four go to the same seat whoever plays it, so win rates between bots show judgement only weakly.
- What limits the search in duels is the evaluation, not time: a quarter of the budget picks the same answer in 86% of the searches, the heuristic answer stands in 86%, and the best root answer is worth 0.3 ± 0.2 points of a hundred more than it. The evaluation names the winner of a duel in 46% of the positions before turn 12 and in 57% from then on. In Commander pods it is rollouts: the best answer is worth 1.7 ± 1.5 points more, and Hard's clock pays for eight rollouts among four answers.
- No gain, not kept: `doubt` 0.5 (46 ± 10%, 41 pod deals), rollouts that stop short of a round of the table, rollouts that judge only the seat's own casts, and rollouts that try activated abilities (not one result changed in 72 duel deals).
- Normal keeps 40 simulations: Hard's searches for Normal scored 59.6% but aimed a Pacifism at its own team in Two-Headed Giant.
- Slips per 100 games of Normal (`SENSE=0` against the rules): over 60 Commander pods missed kills 110 and 0, plays that hurt their own seat 138 and 27, abilities for nothing 52 and 30, open players spared 263 and 142, wrong names 25 and 3, unblocked deaths 8 and 0; over 200 duels missed wins 10 and 0, plays that hurt their own seat 5.5 and 3.
- The common-sense rules play even against `plain-normal`: 49.8 ± 4.7% in precon pods and 49.2 ± 1.3% in duels, 200 deals each.
- Evaluation fits so far (`eval_tune`, SPSA over the 32 policy constants) lowered the held-out loss but played even or lost suite cases, so the hand-set values stay.
