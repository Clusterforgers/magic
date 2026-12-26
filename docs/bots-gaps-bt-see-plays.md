# What the bots overlook at priority

The working list of plays at priority that a bot overlooks: where the code loses each one, what it costs and whether it is mended.

Kinds: **A** in no list of candidates, **B** in the list and not seen by the evaluation or beyond its horizon, **C** seen and cut by a rule, a margin or a clock. Code is under `crates/mtg-testkit/src/brain/` unless a path says otherwise. "Rule n" is `knobs::Rule`; `without=<n>` in a level's settings leaves that one out. Positions are cases of `brain/suite/plays.rs`; each has one beside it where the same play is wrong.

## What the levels compare

| Answer the engine offers (`PriorityOptions`) | Easy | Normal | Hard, Very Hard |
|---|---|---|---|
| `castable` | at random | all, each until the stack settles | all, to the next turn, then in the tree |
| `playable_lands` | first | one land before any other play (`plan_priority`, `best_land`) | the same; the tree starts after it |
| `abilities` | at random | all but payments (`Seen::payment_mana`) | the same |
| `turnable`, `unlockable`, `companion` | at random | yes | yes |
| `faces` that are prepared, `r114_payable` | at random | rule 53 | rule 53 |
| `foretellable`, `suspendable`, `plottable` | at random | rule 53, as the second main phase ends | the same |
| `endable`, `ignorable`, `r120_discardable`, land faces | at random | no | no |

Easy keeps its play: no rule below reaches it.

## Gaps

| Gap | Kind | Where | Proof | State |
|---|---|---|---|---|
| Mana is held for an answer that is worth less than the play it stops | C | `priority.rs`: `hold_cost` (`Knobs::tap_out`) | HOLD | HOLD |
| No bot is asked at an opponent's end step: flash, instants and tap abilities kept for it are never used there | C | `mtg-server/src/windows.rs`: `is_default`; `mtg-server/src/bots.rs` | `tests/it/bot_end_step.rs` | mended: a stop of the bot, no pause where it passes |
| The land on the back of a card is never played, the other side of a two-sided land never chosen | A | `priority.rs`: `plan_priority`, `best_land` read `playable_lands` alone; `deep.rs`: `candidates` | `the_land_not_the_spell`, `the_other_side_of_the_land`; `the_spell_not_the_land` | rule 92 |
| An Equipment is judged by the creature it leaves, not by the attack it makes, so another play takes its mana | B | `priority.rs`: `judge_plays` settles the stack | `equip_for_the_last_points`; `a_creature_before_the_equipment` | rule 93 |
| Foretelling, plotting, suspending | A, then B (the card counts as lost) | `priority.rs`: `plays`; `eval.rs` | `foretell_with_mana_left_over`, `plot_what_is_out_of_reach`, `suspend_on_the_first_turn`, `suspend_what_is_out_of_reach`; `cast_rather_than_foretell`, `develop_rather_than_foretell`, `cast_rather_than_suspend` | rule 53 |
| The spell of a prepared permanent; paying for what an effect offers | A | `priority.rs`: `plays` | `cast_the_prepared_spell` | rule 53 |
| Two or three spells for the mana of the best one: Normal is greedy, Hard looks at two | C | `priority.rs`: `judge_plays`, `best_sequence` | `two_spells_for_the_price_of_one`; `one_spell_that_is_worth_two` | rule 54 |
| Mana from a ritual is in no term, so a ritual gains nothing | B | `eval.rs` | `a_ritual_for_the_dragon`; `keep_the_ritual` | rule 55 |
| An ability is used at most three times a turn, whatever the mana | C | `mod.rs`: `REPEATS` | `level_up_with_all_the_mana` (Hard); `a_creature_before_a_level` | rule 56; Normal still passes, one level changing nothing |
| The land goes down before what grows with it | C | `priority.rs`: `plan_priority` | `the_land_waits_for_the_tracker`; `the_land_pays_for_the_tracker` | rule 57 |
| Cycling trades a card for a card and gains nothing | B | `eval.rs` | `cycle_the_spare_land`; `play_the_needed_land` | rule 59 |
| The dearest spell goes first though the other profits from it | C | `priority.rs`: `judge_plays` | `the_payoff_before_what_it_sees`; `the_creature_before_its_payoff` | rule 90 |
| Cards are drawn after the mana is spent, so a land among them pays for nothing | C | `priority.rs`: `spare` (second main phase) | `draw_before_the_creature`; `the_creature_before_the_cards` | rule 91 |
| An ability that opens the way for an attack | B, C | `seen.rs`: `Body::blockable_by` knows flying alone; `priority.rs`: `strikes` takes sorceries alone | `open_the_way_for_the_attacker` (Hard fails, Normal passes); `the_way_is_open_already` | open: belongs to the attacks |
| Every land goes before the tree search | C | `deep.rs`: `candidates` | unproven: `best_land` weighs what each land casts | open |
| A second play is scored as the stack settles, the first one to the next turn, and the two are compared | B | `priority.rs`: `best_sequence` | unproven: no position turns on it | open |
| Discarding a card at will, ending or ignoring an effect by paying | A | `priority.rs`: `plays` | unproven; an effect to end is offered in 14 turns of 100 duels | open |
| Nothing is done in the seat's own upkeep, at the beginning of combat, or over its own trigger | C | `priority.rs`: `window` | unproven | open |
| Payments are automatic: the colours left for the next spell are not weighed | A | `sim.rs`: `quick`; `mod.rs`: `heuristic` | unproven | open |
| Keeping creatures back against a sweeper; leaving a threat to the other opponents; a bluff | B | in no term of `eval.rs` | unproven | open |
| The commander: when, its tax, the way back to the command zone | none found | `castable` lists it with its tax | `cast_the_commander_again` | no gap |
| Casting from a graveyard, face down, by sacrifice in reply | none found | `priority.rs`: `plays` | `flashback_with_mana_left_over`, `embalm_with_mana_left_over`, `cast_it_face_down`, `sacrifice_the_doomed_for_cards`; `keep_the_healthy_creature` | no gap |
