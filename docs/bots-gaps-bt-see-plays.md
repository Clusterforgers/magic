# What the bots overlook at priority

The working list of plays at priority that a bot overlooks: where the code loses each one, what it costs and whether it is mended.

Kinds: **A** in no list of candidates, **B** in the list and not seen by the evaluation or beyond its horizon, **C** seen and cut by a rule, a margin or a clock. Code is under `crates/mtg-testkit/src/brain/` unless a path says otherwise. "Rule n" is `knobs::Rule`; `without=<n>` in a level's settings leaves that one out. Positions are cases of `brain/suite/plays.rs`; most have one beside them where the same play is wrong..

## What the levels compare

| Answer the engine offers (`PriorityOptions`) | Easy | Normal | Hard, Very Hard |
|---|---|---|---|
| `castable` | at random | all, each until the stack settles | all, to the next turn, then in the tree |
| `playable_lands` | first | one land before any other play (`plan_priority`, `best_land`) | the same; the tree starts after it |
| `abilities` | at random | all but payments (`Seen::payment_mana`) | the same |
| `turnable`, `unlockable`, `companion` | at random | yes | yes |
| `faces` that are prepared, `r114_payable` | at random | rule 53 | rule 53 |
| `foretellable`, `suspendable`, `plottable` | at random | rule 53, as the second main phase ends | the same |
| the land on another face (`faces`) | at random | rule 92, before any other play | the same |
| `endable`, `ignorable`, `r120_discardable` | at random | no | no |

Easy keeps its play: no rule below reaches it.

## Gaps

In order of what they cost, as far as games show it: the first two win games on their own, the others are proven by their positions alone. Counts are turns per 100 games with such a play open and none made, of Normal without the rules from 53 on (`play_gaps <duel|pod> 'normal*1:sense=52'`, 200 duels and 24 pods from seed 500000), and after the arrow with them.

| Gap | Kind | Where | Proof | State |
|---|---|---|---|---|
| Mana is held for an answer that is worth less than the play it stops | C | `priority.rs`: `hold_cost` (`Knobs::tap_out`) | permanents left in hand: 183 → 67 in duels, 167 → 158 in pods; 51.4 ± 0.9% in duels, 53.2 ± 0.8% with decks full of answers (the weight at half); `tap_out_for_a_solid_creature`; `hold_the_counter_over_a_weak_creature` | rule 94, Normal alone: Hard, which looks at the opponents' turn, shows no clear gain (51.2 ± 2.5%) and taps out for the weak creature |
| No bot is asked at an opponent's end step: flash, instants and tap abilities kept for it are never used there | C | `mtg-server/src/windows.rs`: `is_default`; `mtg-server/src/bots.rs` | 51.1 ± 0.6% in duels, 49.9 ± 0.9% with themed decks; `tests/it/bot_end_step.rs` | mended: a stop of the bot, no pause where it passes |
| The land on the back of a card is never played, the other side of a two-sided land never chosen | A | `priority.rs`: `plan_priority`, `best_land` read `playable_lands` alone; `deep.rs`: `candidates` | `the_land_not_the_spell`, `the_other_side_of_the_land`; `the_spell_not_the_land` | rule 92 |
| An Equipment is judged by the creature it leaves, not by the attack it makes, so another play takes its mana | B | `priority.rs`: `judge_plays` settles the stack | 50.2 ± 0.6% in duels; `equip_for_the_last_points`; `a_creature_before_the_equipment` | rule 93 |
| Foretelling, plotting, suspending | A, then B (the card counts as lost) | `priority.rs`: `plays`; `eval.rs` | suspend 4.5 → 3, foretell 3.5 → 3.5 in duels; `foretell_with_mana_left_over`, `plot_what_is_out_of_reach`, `suspend_on_the_first_turn`, `suspend_what_is_out_of_reach`; `cast_rather_than_foretell`, `develop_rather_than_foretell`, `cast_rather_than_suspend` | rule 53 |
| The spell of a prepared permanent; paying for what an effect offers | A | `priority.rs`: `plays` | `cast_the_prepared_spell` | rule 53 |
| Two or three spells for the mana of the best one: Normal is greedy, Hard looks at two | C | `priority.rs`: `judge_plays`, `best_sequence` | 16 → 9.5 in duels, 113 → 83 in pods; `two_spells_for_the_price_of_one`; `one_spell_that_is_worth_two` | rule 54 |
| Mana from a ritual is in no term, so a ritual gains nothing | B | `eval.rs` | `a_ritual_for_the_dragon`; `keep_the_ritual` | rule 55 |
| An ability is used at most three times a turn, whatever the mana | C | `mod.rs`: `REPEATS` | `level_up_with_all_the_mana` (Hard); `a_creature_before_a_level` | rule 56; Normal still passes, one level changing nothing |
| The land goes down before what grows with it | C | `priority.rs`: `plan_priority` | 3 → 0 in duels, 25 in pods; `the_land_waits_for_the_tracker`; `the_land_pays_for_the_tracker` | rule 57 |
| Cycling trades a card for a card and gains nothing | B | `eval.rs` | 7 → 7 in duels, 46 → 25 in pods; `cycle_the_spare_land`; `play_the_needed_land` | rule 59 |
| The dearest spell goes first though the other profits from it | C | `priority.rs`: `judge_plays` | `the_payoff_before_what_it_sees`; `the_creature_before_its_payoff` | rule 90 |
| Cards are drawn after the mana is spent, so a land among them pays for nothing | C | `priority.rs`: `spare` (second main phase) | `draw_before_the_creature`; `the_creature_before_the_cards` | rule 91 |
| A creature with flash or an instant waits for a later window and is not cast there | C | `priority.rs`: `its_moment` (`Knobs::flash_wait`, `instant_wait`) | flash permanents 62 → 49 in duels; both waits at nothing 50.6 ± 0.6% with decks full of answers | open: casting at once is no clear gain |
| An ability that opens the way for an attack | B, C | `seen.rs`: `Body::blockable_by` knows flying alone; `priority.rs`: `strikes` takes sorceries alone | `open_the_way_for_the_attacker` (Hard fails, Normal passes); `the_way_is_open_already` | open: belongs to the attacks |
| Every land goes before the tree search | C | `deep.rs`: `candidates` | unproven: `best_land` weighs what each land casts | open |
| A second play is scored as the stack settles, the first one to the next turn, and the two are compared | B | `priority.rs`: `best_sequence` | unproven: no position turns on it | open |
| Discarding a card at will, ending or ignoring an effect by paying | A | `priority.rs`: `plays` | unproven; an effect to end is offered in 5 to 14 turns of 100 duels | open |
| Nothing is done in the seat's own upkeep, at the beginning of combat, or over its own trigger | C | `priority.rs`: `window` | unproven | open |
| Payments are automatic: the colours left for the next spell are not weighed | A | `sim.rs`: `quick`; `mod.rs`: `heuristic` | unproven | open |
| Keeping creatures back against a sweeper; leaving a threat to the other opponents; a bluff | B | in no term of `eval.rs` | unproven | open |
| The commander: when, its tax, the way back to the command zone | none found | `castable` lists it with its tax | `cast_the_commander_again` | no gap |
| Casting from a graveyard, face down, by sacrifice in reply | none found | `priority.rs`: `plays` | `flashback_with_mana_left_over`, `embalm_with_mana_left_over`, `cast_it_face_down`, `sacrifice_the_doomed_for_cards`; `keep_the_healthy_creature` | no gap |

## What was read and holds

| Topic | What decides it |
|---|---|
| Planeswalkers | every loyalty ability is a candidate; one that removes no counters needs no margin (`spare`). Cases `*_uses_its_loyalty`, `cast_and_use_the_walker`. The order of two walkers is not counted |
| X | the mana there is, dearer below three (`small_x`) |
| Counterspells and removal in reply | the hold value (`threat::hold_value`) against the threat; the cases of `Counter` |
| Sweepers when behind | the simulation and `wipes_own`; the cases of `Wipe`. Creatures kept back against one are open above |
| Mana sources that cost something, spent artifacts | `pays_for_itself`, `cashed_in`, `spare`; Treasures kept for a later turn are not counted |
| Kicker and other costs, targets, modes | asked after the cast: pack bt-see-picks |

## Tried and left out

- Hard's second play scored at the horizon of the first: no position turns on it, unmeasured in games.
- With decks full of answers (2,000 deals each from seed 870000): no margin 50.0 ± 0.3%, the knob `reactive` at nothing 50.2 ± 0.3%.
- The hold value at nothing 52.7 ± 0.9%, at a quarter 52.7 ± 0.9%, at 0.35 52.8 ± 0.9%, at 0.7 51.1 ± 0.6% on the same deals: no better than half, and at a quarter `hold_the_counter_over_a_weak_creature` fails.
