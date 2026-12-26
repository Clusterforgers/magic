# Bot gaps: every question beside priority and combat

What a bot compares when it answers a question that is no priority, attack, block or mulligan, and what falls out. A: never offered. B: compared, but what it brings is in no term of the evaluation or beyond the horizon. C: cut by a rule, a margin, the clock or by chance. Files are in `crates/mtg-testkit/src/brain`; "quick" is `choices::quick_choice`, the answer inside every simulation; "searched" is `choices::searched_choice` over `choices::candidates`, one simulation each to `Horizon::Settle`.

## Who compares what

The table shows the bot without rules 60 to 69 (`normal*1:sense=59`).

| Question | Easy | Normal, Hard, Very Hard | Inside simulations |
| --- | --- | --- | --- |
| Targets (`ChooseTargets`) | random on the right side (`aim::narrowed`) | Normal 3 and Hard 6 single targets, or a few sets (`HeuristicBot::searched_targets`, `targets::target_sets`); the tree races the same lists (`deep::candidates`, only while at most one is asked for) | searched to the depth of the level (`Search::branch`), else the first ranked |
| Modes | random | sets of up to 6 fitting modes, 14 at most (`choices::mode_sets`) | random (`RandomBot::modes`) |
| Optional costs | random | none, each, all (`choices::candidates`) | random (`RandomBot::costs`) |
| Number, X | random | every one of a short range, else ends and middle (`choices::numbers`) | random (`RandomBot::number`) |
| Shared amount | random | targets one at a time; shares: four random ones | random (`RandomBot::share_out`) |
| Cards | random | by rule where the question is known (`choices::pick_cards`), sides, singles of 8, else three random sets | `pick_cards` |
| Order of cards | random | random, nothing compared | random |
| Order of triggers | as they came | as they came | as they came |
| Replacement effects | the first | the first | the first |
| Scry, discard, bottom | random | by `needs`, nothing compared | the same rule |
| Yes or no | random | both, yes first; "Pay" no first | yes unless it takes the last life |
| Option (player, colour, label, side of a coin) | random | kinds, then the first six | kinds, own colour, threatening colour, else random |
| Name | none | read off the table (`naming.rs`) | the same |
| Dice, piles, sectors | random | by rule, nothing compared | the same |
| Loop | `loop_answer.rs` at every level | the same | capped |
| Payment | by the engine (`PayChoice::Auto`) | by the engine | by the engine |

## How often, and what it costs

`examples/question_bench.rs` over 220 games of Normal without the rules (100 Commander pods from seed 5100, 120 duels from seed 7000; precon, themed and random decks): one question in 8 (duels: 5) is played out against ten random legal answers in the same eight redealt worlds. The gain is in points of a hundred, scored in worlds the better answer was not chosen in; the last column is gain times questions a game.

| Question | A pod | Gain a question | Gain a pod | A duel | Gain a question | Gain a duel |
| --- | --- | --- | --- | --- | --- | --- |
| Targets | 24.1 | 1.77 ± 1.26 | 42.5 | 5.41 | 1.70 ± 1.21 | 9.2 |
| Cards | 12.9 | 2.85 ± 2.17 | 36.7 | 1.77 | 2.30 ± 2.01 | 4.1 |
| Yes or no | 19.5 | 0.95 ± 0.85 | 18.5 | 2.83 | 0.84 ± 1.01 | 2.4 |
| Option | 4.8 | 1.35 ± 1.16 | 6.5 | 0.57 | 1.09 ± 1.25 | 0.6 |
| Optional costs | 0.6 | 8.62 ± 15.4 | 5.3 | 0.13 | −0.34 ± 0.54 | 0 |
| Modes | 1.3 | 1.77 ± 3.98 | 2.2 | 0.08 | 0 | 0 |
| Discard to hand size | 1.3 | 1.12 ± 1.41 | 1.4 | 0.35 | 0.34 ± 0.58 | 0.1 |
| Scry | 0.9 | 1.10 ± 1.76 | 1.0 | 0.20 | −0.13 ± 0.18 | 0 |
| Bottom of the library | 0.2 | 0 | 0 | 0.46 | 2.06 ± 1.94 | 0.9 |
| Number, X | 1.2 | 0.13 ± 0.61 | 0.2 | 0.21 | 0 | 0 |
| Order of cards | 0.3 | 0 | 0 | 0.25 | 1.05 ± 1.24 | 0.3 |
| Order of triggers | 4.4 | not judged | – | 0.38 | not judged | – |
| Replacement effects | 0.05 | not judged | – | 0 | – | – |
| Names | 0.1 | 0 | 0 | 0.03 | 0 | 0 |

Only targets, cards, and yes or no stand clearly above chance. The choice of cards after Fact or Fiction in duels is overstated: who picks between the piles shows in no simulation.

## The gaps

Proof names the position in `brain/suite/picks.rs`; the position beside it, where the same answer is wrong, follows after "against".

| | Kind | Gap | Proof | State |
| --- | --- | --- | --- | --- |
| 1 | A | An amount shared among targets: single targets and four random shares, never two kills or the rest at the face (`choices::candidates`, `bot.rs` `share_out`) | `split_the_bolt_over_two`, `share_the_arc_by_toughness`, `share_the_arc_with_the_walker` against `keep_the_bolt_whole_for_the_flyer`, `all_of_the_arc_for_the_win` | rule 60 |
| 2 | A | A gift: `candidates` names an optional cost by its place in the list, the engine by `OptionalCost::index`, so a gift is refused and dropped | `promise_the_gift_to_save_the_board` against `no_gift_where_the_spell_is_enough` | rule 61 |
| 3 | C | Modes, extra costs and X inside a simulation, a rollout and a tree node are drawn at random (`quick_choice`), so a charm is judged by a mode nobody would take | `the_charm_that_saves_the_board` against `the_charm_that_wins`; Hard: `promise_the_gift_to_save_the_board` | rule 62 |
| 4 | A | Triggers and replacement effects go in the order they come; cards go back in a random order | `add_before_doubling_whatever_came_first` against `add_before_doubling`; triggers and cards unproven | rule 63 |
| 5 | C | What a permanent enters as a copy of, and which legend stays, goes by who has it, not by what the seat gains (`choices::pick_cards`) | `copy_our_own_best`, `keep_the_grown_legend` against `copy_their_better_one` | rule 64 |
| 6 | B | A trick in combat, and the modes and costs of an instant, are judged once the stack is empty, before the damage (`Horizon::Settle`) | `pump_the_creature_that_fights` holds without it too; `no_gift_where_the_spell_is_enough` | rule 65 |
| 7 | B | A target for Equipment, an Aura or a pump before the seat's own combat is judged before the attack it is for | unproven, from the census (Relic Axe, Startle, Voltage Surge) | rule 66 |
| 8 | A | No target where none need be taken ("up to one") is never compared (`HeuristicBot::searched_targets`) | unproven | open; tried and left out: it changed two answers in 30 pods |
| 9 | C | Cards given up in a fixed number: the ranked ones and three random sets | `sacrifice_the_one_that_pays` against `sacrifice_the_least_one`; the first is found by luck, in some deals | rule 68 |
| 10 | C | Burn is ranked by what its target is worth, not by whether it dies (`targets::worth`); past the first three the kill is not compared | `burn_the_one_that_dies`, `burn_the_better_one_that_dies`, `burn_the_walker_that_dies` against `burn_the_creature_beside_the_walkers` | rule 69 |
| 11 | C | Cards that leave the hand go by `needs` alone, a random set is not even compared (`Rule::LeastLoss`): discard, scry, bottom | unproven | open |
| 12 | C | A search of the library compares the eight dearest cards (`choices::singles`): a cheap last piece of a win or answer is past the cut | unproven | open |
| 13 | A | An option past the first six is never compared (`candidates`): the seventh seat of a large table, a creature type `naming::kinds` does not name | unproven | open |
| 14 | A | Mana is paid by the engine (`PayChoice::Auto`): which creature is tapped, which treasure or life goes is never compared | unproven | open |
| 15 | A | Two targets and more of one side: the best few of the ranking, never another pair | unproven | open |
| 16 | B | Yes or no, cards and options before the seat's own combat are judged before the attack, as targets were (`choices::moment`) | unproven | open; tried and left out: 48 pods from 6200, yes or no 3.9 ± 5.1 on 17 answers, cards 5.4 ± 10.3 on 15, options −24 on 2 |

## What each rule gains

`question_bench` with `VERSUS`: Normal with the rules plays Commander pods, the other bot is asked every decision too, and where the two differ both answers are played out in the same 12 redealt worlds. Points of a hundred for each answer that differs, with a 95% interval.

| Left out | Pods | Answers that differ a pod | Gain an answer | Gain a pod |
| --- | --- | --- | --- | --- |
| all (`sense=59`), targets | 40 from 6000 | 3.15 | 3.39 ± 2.09 | 10.7 |
| all, yes or no | 40 | 0.30 | 7.12 ± 3.59 | 2.1 |
| all, cards | 40 | 0.47 | 0.33 ± 3.15 | 0.2 |
| all, costs | 40 | 0.07 | 11.0 ± 7.1 | 0.8 |
| all, options and modes | 40 | 0.43 | 2.8 ± 3.5 | 1.2 |
| all, priority | 40 | 1.52 | −1.49 ± 2.43 | −2.3 |
| 60, targets | 30 from 6100 | 0.30 | 3.02 ± 3.57 | 0.9 |
| 61, costs | 30 | 0.13 | −7.6 ± 8.1 | −1.0 |
| 63, triggers | 30 | 0.07 | −0.04 ± 0.05 | 0 |
| 65, targets | 30 | 0.60 | 3.63 ± 2.72 | 2.2 |
| 66, targets | 30 | 2.30 | 4.92 ± 3.69 | 11.3 |
| 68, cards | 30 | 0.60 | 5.04 ± 5.89 | 3.0 |
| 69, targets | 30 | 0.47 | 0.69 ± 3.69 | 0.3 |

Rules 65 and 66 gain beyond chance; 60, 61, 62, 63, 64, 68 and 69 mend positions and are rare or even in games.

## Slips

`bot_sense pod normal 100 420000`, slips per 100 pods with the rules against without: 372 against 321. `WorsePick` 80 against 50, `WorseChoice` 13 against 3, `ZeroForX` 11 against 5, `PermanentHeld` 68 against 47 (in 9 and 12 pods), `AbilityForgotten` 29 against 38, `CommanderHeld` 8 against 18 (in 1 and 3). Over 40 pods `WorsePick` is 92 with all rules, 77 without rule 66 and 75 without any, so most of its rise comes from rule 66, which judges a target after the attack where the detector judges it before. The rises of `WorseChoice` and `ZeroForX` are unexplained: neither goes with rule 66.

## What the evaluation does not see

`examples/eval_blind.rs` gives one of two even seats a thing and prints what `eval::evaluate` changes; a card in hand is worth 2.2. `eval.rs` is not changed here.

| Thing | Change | What a bot cannot judge by it |
| --- | --- | --- |
| Energy (8) | 0 | a "you may pay energy", a mode that gives it |
| Experience counters (5) | 0 | whether to take one or a card |
| An emblem that draws a card each upkeep | 0 | the last ability of a planeswalker, past the turns a search plays |
| A graveyard of four cards with flashback | 0 | mill, discard with flashback, what to exile from whose graveyard |
| The monarch | 0 | becoming it, and who may take it |
| The initiative | 0 | the same |
| Commander damage | in `threat::engine_value` only, as the danger of the commander that dealt it | how close a player is to losing by it; read, not shown in a position |

A question whose answers differ only in these is answered by its order: the first on a tie. The searches of Hard and Very Hard see their effect as far as a rollout goes, one round of the table.
