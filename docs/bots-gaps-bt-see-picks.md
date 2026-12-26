# Bot gaps: every question beside priority and combat

What a bot compares when it answers a question that is no priority, attack, block or mulligan, and what falls out. A: never offered. B: compared, but what it brings is in no term of the evaluation or beyond the horizon. C: cut by a rule, a margin, the clock or by chance. Files are in `crates/mtg-testkit/src/brain`; "quick" is `choices::quick_choice`, the answer inside every simulation; "searched" is `choices::searched_choice` over `choices::candidates`, one simulation each to `Horizon::Settle`.

## Who compares what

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

