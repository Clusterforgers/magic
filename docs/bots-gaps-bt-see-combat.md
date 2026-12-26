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

Read and found played: the swap of a ninja for an unblocked attacker (`the_ninja_comes_in`), crewing, animated lands and equipment moved before combat (`crew_the_copter_and_attack`, `animate_the_manland_and_attack`, `equip_before_combat`).

## Unproven

- **The missing windows** (`priority::window` is idle at the beginning of combat and at the own declare attackers step): the bot loses the pump of a lone attacker before blocks, which is seldom right, and tapping a blocker at the beginning of combat, which the main phase does as well. The live table does not ask there either. No position shows a loss.
- **Taxes on attacks**: `affordable_attack` keeps to what can be paid, but what else the mana would do in the second main phase is not weighed.
- **A chump block at a high life total** with a token that does nothing else: whether it is right depends on the deck.
- **Blocks at a creature whose combat damage triggers**: `forecast_score` has no term for the trigger. Hard sees it in its simulation. No position is written.
- **Damage divided among blockers** is by worth (`assign_damage`), which two older cases hold.

## For others

- `eval.rs`: `pressure` reads evasion by flying alone (gap 3), and the evaluation has no term for commander damage dealt to an opponent or near 21 on the seat (gap 10), nor for a scry or surveil that a sacrifice brings (gap 17).
- Blocks that save a planeswalker are `Rule::Walkers`.
