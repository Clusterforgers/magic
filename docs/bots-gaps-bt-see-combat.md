# What the bots overlook in combat

Working list of the pack `bt-see-combat`: what a seat may declare or do in combat, which of it each level compares, and what falls out. Attacks on planeswalkers and battles are not part of it. Files are under `crates/mtg-testkit/src/brain/`. Kinds: **A** never offered, **B** offered but not seen (no term, or beyond the horizon), **C** cut by a rule, a margin or the clock. N, H, V: Normal, Hard, Very Hard; Easy is random and stays so.

## What is compared

| Answer the engine asks for | Normal | Hard, Very Hard |
|---|---|---|
| Declare attackers | one attack from rules: `combat::sure_kill`, else `safe_attack` with `at_the_open` and `engines_home`; nothing is simulated | `attack_candidates` (none, all at the aim, the quick attack, it plus or minus one creature) and `endgame::forced_win`, played out by `deep::ismcts` |
| Declare blockers | `greedy_blocks`: from no block, the single or pair that raises `forecast_score` most, until none does | the same as first of `block_candidates` (greedy, none, the greedy without one block), played out |
| Priority in combat | `priority::window` gives a turn at declare blockers and at another seat's declare attackers; never at the beginning of combat or at the own declare attackers step | the same windows |
| Damage among blockers | `assign_damage`: lethal by worth | the same |
| Exert, enlist, bands | never declared (`HeuristicBot`) | the same |
| Inside a simulation | – | `safe_attack`, `quick_blocks` without gangs, no trick, ability or regeneration in combat |

## Gaps

Positions are in `suite/clash.rs` (theme `Combat`); the failing levels are those of the bot without rules 80 to 89 (seed 1). The position after the slash is the one beside it where the same move is wrong, which every level passes.

| # | Overlooked | Kind | Where | Position / beside it | Fails |
|---|---|---|---|---|---|
| 1 | A swarm past few blockers: each attacker is judged alone, so one 4/4 holds five 3/3 | A (N) | `combat::quick_attack` (`free_at`, `punishes`) | `swarm_past_the_lone_giant` / `no_swarm_of_two_into_two_giants` | N |
| 2 | Two blockers that kill an attacker together | B | `quick_attack`; `quick_blocks` (`gangs` is false in every simulation) | `no_attack_into_a_double_block` / `attack_into_three_who_cannot_kill` | N |
| 3 | Evasion beyond flying: "can't be blocked", protection, fear, shadow, intimidate, skulk, landwalk | C | `seen::Body::blockable_by`, read by `punishes`, `trades_up`, `sure_damage`, `eval::pressure` | `send_the_unblockable` / `keep_the_blockable_home`; `protection_walks_past` / `protection_from_another_colour_does_not` | N; N H V |
| 4 | Menace against one blocker | C | `punishes`; `sure_damage` counts it as stopped by one | `menace_past_the_lone_giant` / `no_menace_into_two_giants` | N |
| 5 | First strike of the attacker | C | `punishes` | `first_strike_attacks_the_small` / `no_even_trade_with_a_pup` | N |
| 6 | An attack split to kill two players | A | `attack_candidates` (all at one, the quick attack ±1 at the same one); `surplus` wants `TO_SPARE` past the kill | `kill_two_players_at_once` / `both_at_the_one_both_kill` | N H V |
| 7 | Attackers held at home against teams that kill the seat whether they stay or not: `crack_back` adds up every opposing team | C | `combat::safe_attack`, also in every simulation | `a_crowded_table_does_not_hold_the_flyer` / `the_last_wall_stays_home` | N |
| 8 | Where a forced attacker goes | A | `quick_attack` sends it at the one aim; `at_the_open` skips it | `the_forced_attacker_goes_where_it_lives` | N H V |
| 9 | Triggers of attacking that kill or pay for the attack | B (N) | `safe_attack` reads bodies alone | `attack_for_the_triggers_that_kill` / `no_attack_for_triggers_that_do_not` | N |
| 10 | Dying to the tenth poison counter or a commander's 21st damage | A | `forecast_score` counts life; no block for it is among `block_candidates` | `block_the_tenth_poison` / `take_the_first_poison`; `chump_the_twenty_first_damage` / `no_chump_before_the_twenty_first` | N H V |
| 11 | Killing by them | B | `focus`, `lethal`, `sure_damage`, `sure_kill` count life | `deal_the_tenth_poison`; `finish_with_the_commander` | N H V; N |
| 12 | Three blockers on one attacker when no two kill it | A | `scored_blocks` adds one or a pair, each of which must gain | `three_blocks_kill_the_colossus` / `no_three_blocks_for_nothing` | N H V |
| 13 | A blocker that is regenerated once it blocks | B | `forecast_score` counts it as lost; the ability is offered only after blocks | `skeletons_block_and_regenerate` / `skeletons_without_mana_do_not_block` | N H V |
| 14 | An ability before combat that takes a blocker away | C | `priority::judge_plays` drops plays whose effect does not last, sorceries apart (`strikes`) | `tap_the_blocker_first` | N |
| 15 | Making the big attacker unblockable, for the win or for six | C, B | the same; `rollout` never activates it before combat | `passage_for_the_win`; `passage_for_six` | N; N H V |
| 16 | An attack that counts on a trick in hand | B | rollouts pass in every combat window | `attack_with_the_trick_up` / `no_attack_without_the_mana` | N H V |
| 17 | Sacrificing a creature that dies in this combat anyway, for a small gain | C | the gain of a counter is under the margin of an answer in combat | `sacrifice_what_dies_anyway` | N H V |
| 18 | Exert, enlist and bands | A | `HeuristicBot` never declares `Answer::DeclareExerting` | `exert_for_the_second_combat` | N H V |
| 19 | The block that saves the seat in a wide combat | C | `plan_blocks`: 40 forecasts are used up before every attacker is met | `the_budget_alone_does_not_meet_a_wide_attack` (`tests/game/brain_clash.rs`) / – | N |

Gap 10 against the finder's "blocks an infect creature at nine poison" (`gap_positions` of `bt-miss`), which every level from Normal passes: there a 1/1 blocks a 1/1, an even trade the bots make at any poison. In `block_the_tenth_poison` the only blocker is a 5/1 flyer worth far more than the attacker, so the block is right only because the tenth counter kills. That the counter kills is what is overlooked.

Read and found played: the swap of a ninja for an unblocked attacker (`the_ninja_comes_in`), crewing, animated lands and equipment moved before combat (`crew_the_copter_and_attack`, `animate_the_manland_and_attack`, `equip_before_combat`).

## How often, and what it is worth

`examples/combat_gaps.rs` lets Normal without rules 80 to 89 play and asks at each declaration what Normal with them declares. Changed declarations per 100 games:

| Change | 200 duels | 60 pods of precon lists, themed and random decks | 60 Commander pods |
|---|---|---|---|
| fewer attackers (gaps 2, 7) | 152 | 172 | 287 |
| more attackers (gaps 1, 5, 9) | 23 | 137 | 182 |
| more attackers that the evasion lets past (gaps 3, 4) | 84 | 60 | 82 |
| an attack where there was none (gaps 1, 3, 7) | 38 | 258 | 190 |
| other creatures | 4 | 45 | 77 |
| the same creatures at other opponents (gaps 6, 8) | 0 | 333 | 382 |
| blocks (gaps 10, 12, 13) | 2 | 22 | 15 |

By frequency and cost: double blocks not foreseen (2), evasion and menace misread (3, 4), swarms and attackers held for nothing (1, 7), whom to attack (6), then the deaths by poison and commander damage (10, 11), which are rare and lose the game each time. Gaps 14 to 18 are rarer.

## Mended

| Rule | Gaps | Positions mended (Normal) |
|---|---|---|
| 80 `Clash` (`brain/clash.rs`) | 1 to 8, 11 | 11 |
| 81 `OtherDeaths` | 10 | 2 |
| 82 `Triples` | 12 | 1 |
| 83 `Regrowth` | 13 | 1 |
| 84 `Openers` | 14 | 1 |
| 85 `Evasion` | 3 to 5 in simulations, 15 with 84 | 4, and `passage_for_the_win` with 84 |
| 86 `LastStand` | 19 | a combat of seven attackers |

No rule breaks a position another passes (`tests/game/brain_clash.rs`). Suite of 123, seed 7: Normal 101 to 118, Hard 108 to 113.

The final build, rules 70 to 73 as they are on both sides, fresh seeds, sides swapped, no draws:

| Games | Score |
|---|---|
| Normal, duels (`DECKS=all`), against `sense=79` | 55.8 ± 2.7% of 400 |
| Normal, duels, against `without=80` | 52.2 ± 2.4% of 400 (undecided) |
| Normal, pods of `tables`, against `sense=79` | 50 of 90 won, 56 ± 10% (undecided) |
| Hard at 0.3 of its budget, duels, against `sense=79` | 52.5 ± 3.4% of 160 (undecided) |

The same rules before that merge, without rule 70 on both sides: Normal 55.2 ± 2.0% of 600 duels. Earlier builds of rule 80 (the modelled defender only gathered gangs, a sure kill could be given up), without 86:

| Games | Score |
|---|---|
| Normal, duels, rules 80 to 85 | 54.5 ± 2.2% of 600 |
| Normal, duels, rule 80 alone | 55.8 ± 2.6% of 400 |
| Normal, duels, rule 85 beside the others | 49.8 ± 0.5% of 400 |
| Normal, pods, rules 80 to 84 | 51.9 ± 6.1% of 160 |
| Normal, pods, rules 80 to 85, one deal unfinished | 82 of 159 |
| Hard at 0.3 of its budget, duels, rules 80 to 85 | 51.0 ± 3.7% of 200 |

Rules 81 to 84 and 86 come up too seldom for a tournament (in 200 duels 82 changed four blocks, 81 and 83 none); they stay for their positions.

Slips per 100 pods (`bot_sense pod normal 60 790000`), before and with the rules: 498 and 280 in all. In combat: `MissesWinningAttack` 10 and 0, `MissesKill` 5 and 0, `RisksEngine` 2 and 0, `ChumpAttack` 0 and 3 (two swarms), `DiesUnblocked` 0 and 2 (a seat that plays on below 0 life). Most of the rest is `ManaSpentEarly` (192 and 45), which comes from few games and is not the rules' doing.

Cost: rule 80 adds one attack to the search's list and to the tree's, and none for Normal, which weighs up to 600 declarations without a simulation; 160 rollouts of Very Hard apply 48,428 answers with the rules and 48,429 without, at the same speed.

Tried and left out: rule 80 only where it sends more or other creatures (the whole scores 51.7 ± 2.6% against it, undecided), and only where it sends fewer (52.5 ± 1.5%, the whole is better), 400 duels each.

## For the long run

`cargo run --release -p mtg-testkit --example bot_tournament -- normal 'normal*1:sense=79' 1000 tables 900000`, the same with `cpod`, and `veryhard*0.3 'veryhard*0.3:sense=79' 400 1v1 910000`; for one rule `without=<n>` in place of `sense=79`. `cargo run --release -p mtg-testkit --example combat_gaps -- pod 100 920000 4 4` plays each changed declaration on in four worlds.

## Found on the way

- `combat::r115_note_attack_power` overflowed on several attackers of enormous power: mended.
- `forecast_score` read a life total past every count as a gain, so nothing was blocked: mended, with a test over sizes.
- A debug build stops in `fold/mod.rs` ("changed what the layers kept over it make"), with the bots before these rules too: the layers kept over an event differ from those a new pass makes. `SENSE=79 bot_sense pod normal 1 731003 1` shows it; seen at pods 731003, 731038 and 860005 (both sides, `bot_tournament normal 'normal*1:sense=79' 2 tables 860005`) and at Commander pods 732024 and 732057 (`combat_gaps cpod 1 <seed> 1 0`).

## Unproven

- **The missing windows** (`priority::window` is idle at the beginning of combat and at the own declare attackers step): the bot loses the pump of a lone attacker before blocks, which is seldom right, and tapping a blocker at the beginning of combat, which the main phase does as well. The live table does not ask there either. No position shows a loss.
- **Taxes on attacks**: `affordable_attack` keeps to what can be paid, but what else the mana would do in the second main phase is not weighed.
- **A chump block at a high life total** with a token that does nothing else: whether it is right depends on the deck.
- **Blocks at a creature whose combat damage triggers**: `forecast_score` has no term for the trigger. Hard sees it in its simulation. No position is written.
- **Damage divided among blockers** is by worth (`assign_damage`), which two older cases hold.

## For others

- `eval.rs`: `pressure` reads evasion by flying alone (gap 3), and the evaluation has no term for commander damage dealt to an opponent or near 21 on the seat (gap 10), nor for a scry or surveil that a sacrifice brings (gap 17).
- Blocks that save a planeswalker are `Rule::Walkers`.
