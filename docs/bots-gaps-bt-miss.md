# Moves the bots overlook, found by games

The ranked list of pack bt-miss. A: in no list a bot compares. B: compared, and what it brings is in no term of the evaluation or beyond the horizon. C: a rule, a margin, the window or the clock drops it. The tool and its commands: `docs/bots.md`, Measuring.

## Positions

`cargo run --release -p mtg-testkit --example gap_positions` prints this table again: whether a level makes the better move.

| Position | Easy | Normal | Hard | Very Hard |
| --- | --- | --- | --- | --- |
| blocks a 5/5 commander whose damage becomes lethal, at 40 life | no | no | no | no |
| (control) blocks the same attack at 5 life | no | yes | yes | yes |
| attacks with its commander for the last of the commander damage, at 60 life opposite | no | no | yes | yes |
| blocks an infect creature at nine poison | no | yes | yes | yes |
| attacks the planeswalker that kills it | no | no | no | no |
| (control) one Lightning Bolt at 3 life opposite | no | yes | yes | yes |
| two Lightning Bolts at 5 life opposite, 6 lands | no | no | no | no |
| three Lightning Bolts at 9 life opposite, 6 lands | no | no | no | no |
| removal hits the 1/2 flyer, not the 0/5 wall with defender | no | no | no | no |
| Giant Growth in combat goes on the blocked 3/3, not on the creature standing by | yes | no | yes | yes |
| three 2/2s and a Lightning Bolt at 5 life opposite, one blocker | yes | yes | yes | yes |
| casts its only creature on an empty table, though a Counterspell then stays without mana | yes | no | no | no |
| fetches a land by basic landcycling with nothing else to do (Colossal Collision, four lands) | yes | no | yes | yes |
| foretells with nothing else to do (Behold the Multiverse, two lands) | no | no | no | no |
| plots with nothing else to do (Highway Robbery, two lands) | no | no | no | no |
| suspends a card that cannot be cast (Ancestral Vision) | yes | no | no | no |
| plays the land on the back of its only card (Malakir Rebirth, one land) | yes | no | no | no |

Very Hard holds the removal spell in the wall position; the other levels exile the wall.

## Read from the code

Whether a gap costs games is what the last section says; a gap without a finding there or a position above is not proven.

| Cause | Gap | Where |
| --- | --- | --- |
| A | Planeswalkers and battles are attacked only when no opponent may be: every candidate aims at a player | `brain/combat.rs`: `aimed`, `quick_attack`, `at_the_open`, `attack_candidates`, `best_attack` |
| A | An attack divided among players is no candidate; the creatures spare after a kill are the only ones sent elsewhere | `brain/combat.rs`: `attack_candidates`, `surplus` |
| A | Foretelling, plotting, suspending, discarding at will, prepared spells, paying to end or ignore an effect, `r114_payable` | `brain/priority.rs`: `plays`; `brain/deep.rs`: `candidates` uses the same list |
| A | The land on the back of a modal double-faced card is never played as a land: lands come from `playable_lands` alone, faces are read by no brain | `brain/priority.rs`: `choose_land`, `best_land` |
| A | Exerting, enlisting and banding: no brain answers with any of them | `brain/combat.rs` |
| A | Commander damage: a block that stops the last of it is no candidate, since the greedy blocks go by a forecast that counts life alone | `mtg_engine::forecast` (`PlayerForecast::lethal`); `brain/combat.rs`: `forecast_score`, `block_candidates` |
| B | A kill by several spells: each burn spell is judged alone, so two Lightning Bolts at 5 life go at creatures; a rollout does not aim the second at the face either | `brain/priority.rs`: `judge_plays`; `brain/sim.rs`: `quick`, `rollout_play`; `brain/targets.rs`: `rank_targets` |
| B | The targets of a spell and every other choice are judged once the stack has settled, before the combat damage the spell was cast for: Giant Growth goes on a creature that does not fight, the +3/+3 being worth the same anywhere | `brain/mod.rs`: `searched_targets` (`Horizon::Settle`); `brain/choices.rs`: `searched_choice` |
| C | A creature stays in hand on an empty table to keep the mana of a Counterspell, at every level but Easy | `brain/priority.rs`: `hold_cost` |
| B | A creature is worth its toughness: removal takes a 0/5 wall with defender before the flyer that attacks | `brain/eval.rs`: `creature_value`; `brain/targets.rs` |
| C | A landcycling card for spare mana: Normal passes with idle lands, also where the land it would fetch is the colour its whole hand needs (`SENSE=0 AGAINST="(Pass)" ... duel normal show 3119 87`: passing costs 88 ± 9 of 100 by Normal's games) | `knobs::Rule::PassStands` (4), in `brain/priority.rs` |
| B | Equipment lying about is moved on after the other spells are cast, or not in time for the attack | `brain/priority.rs`: `judge_plays` |
| C | Commander damage in the attack: Normal's kill counts life alone | `brain/combat.rs`: `lethal`, `sure_kill` |
| B | Commander damage already dealt is in no term of the evaluation; it only raises the threat of the commander itself | `brain/eval.rs`; `brain/threat.rs`: `engine_value` |
| A | Replacements are always the first one, triggers go in the order they stand, and a divided amount is shared at random (three draws compared) | `bot.rs`: `RandomBot::choose`, `share_out`; `brain/choices.rs` |
| A | Payments are always automatic: which colours stay open for the next spell is not weighed | `brain/sim.rs`: `quick` (`PayChoice::Auto`) |
| C | Nothing is done over the seat's own trigger or spell, in its own upkeep, at the beginning of combat or as its own attackers are declared | `brain/priority.rs`: `window` (`Window::Idle`) |
| C | With a land to play the tree search gets no candidates: the land always goes first, also where the spell decides which land | `brain/deep.rs`: `candidates` |
| C | Normal compares its attack with nothing: `safe_attack` alone decides, whatever the simulation would say | `brain/combat.rs`: `safe_attack`, `Settings::NORMAL` (`combat_search`) |
| C | Normal tries the 3 best-ranked targets, Hard 6 | `brain/targets.rs`: `rank_targets`; `Settings::targets` |
| C | A play has to gain the margin and the cost of holding mana (`hold_cost`, `small_x`): a creature stays in hand for a counterspell | `brain/priority.rs`: `judge_plays` |
| C | A live table asks no seat at an opponent's end step, so instants kept for it are never cast there | `windows::is_default` |


## How far to trust it

**Planted gaps** (`duel normal planted 1000 3101`): Normal plays without its common-sense rules, and at 103 decisions the rules answer otherwise. The two answers are compared directly over 96 worlds by quick games; the finder is told nothing of the rules.

- The rule's answer wins more beyond luck in 11 of the 103. The finder finds a better move in 7 of those 11, 4 times the very answer of the rule. It finds all 5 that gain 17 or more and misses 4 that gain 11 to 16: small gains are lost.
- In 86 of the 103 neither answer wins clearly more: one decision rarely decides a game.
- The attack on a planeswalker that kills the seat is found from the engine's options alone and gets cause A (`tests/game/overlooked.rs`). That is a hand-made table.
- **Sampled games do not prove the planeswalker attack.** Of 93 decisions where a planeswalker or battle could be attacked (61 from games sampled for these alone), attacking it leads the short race in 7 and is proven in none; the best is +8 ± 10 of 100. The gap is real by its cause, but its cost at a table is not shown here.
- An earlier check, `SENSE=0 ... find`, plays without the rules and looks among its findings for what the rules mend: of 18 findings they mend none as found and answer 3 otherwise. It finds more (18 proven of 337 decisions against 68 of 2852 with the rules), but not by naming what the rules mend, so the direct comparison above replaces it.
- The rule's answer loses beyond luck in 6: rule 4 (-73, passes instead of landcycling), 16 (-24, a mana creature before a 3/3), 31 (-21), 15 (-16), 45 (-12), 13 (-9). Each is one decision out of 103 compared, judged by quick games; only the first is confirmed by Normal's games. They are places to look, not verdicts on the rules.

**Normal's games**: of 62 findings at Normal played again in new worlds by Normal at every seat, 28 hold beyond luck (45%), 13 gain nothing or lose, the rest gain without being beyond luck. Targets hold 7 of 7, attacks 6 of 13, blocks 5 of 10, plays in the own main phases 6 of 17. At Hard 1 of 5 holds. A finding without "Holds" is a hint.

**By hand**: the first 49 findings read on their boards: 26 confirmed, 13 undecided, 10 rejected (53% confirmed). There is one reader, who knew the finder's verdict on each and Normal's on some, so the share leans high. Reading and Normal's games disagree both ways: 2 confirmed moves gain nothing by Normal's games (both cast a creature instead of keeping a Counterspell's mana), and 6 undecided ones hold.

**What it cannot see**: a move whose use the playing policy does not know (two Bolts to the face, a foretold card), and gains under about 15 of 100 more often than not.

**The long run**, for a large machine:

```
OUT=pod.jsonl cargo run --release -p mtg-testkit --example bot_gaps -- pod normal find 400 1 24
OUT=giant.jsonl cargo run --release -p mtg-testkit --example bot_gaps -- giant normal find 200 1 24
OUT=duel.jsonl cargo run --release -p mtg-testkit --example bot_gaps -- duel normal find 3000 1 24
OUT=sure.jsonl THREADS=24 WORLDS=96 cargo run --release -p mtg-testkit --example bot_gaps -- confirm pod.jsonl giant.jsonl duel.jsonl
THREADS=24 cargo run --release -p mtg-testkit --example bot_gaps -- pod normal planted 200 1
```

## Found by games

**The order of the kinds is not settled.** Most kinds rest on one or two findings, and nearly every interval below reaches zero. What the games do show is the sum by family, in won games per 100 games, with intervals drawn over whole games. The sums count each decision alone, so they do not add up to games a better bot would win:

| Moves | Games | Decisions looked at | Proven | Cost per 100 games, 95% interval |
| --- | --- | --- | --- | --- |
| duel: Attacks | 251 | 505 | 10 | 27 (3 to 69) |
| duel: Blocks | 251 | 224 | 10 | 8 (1 to 20) |
| duel: Plays in the own main phases | 251 | 751 | 17 | 16 (2 to 34) |
| duel: Plays at other times | 251 | 441 | 7 | 2 (-0 to 4) |
| duel: Targets | 251 | 234 | 7 | 5 (1 to 11) |
| duel: Other choices | 251 | 304 | 7 | 2 (0 to 4) |
| duel: All | 251 | 2459 | 58 | 59 (25 to 109) |
| pod: Attacks | 26 | 61 | 4 | 25 (1 to 62) |
| pod: Blocks | 26 | 26 | 1 | 2 (0 to 5) |
| pod: Plays in the own main phases | 26 | 86 | 1 | 22 (0 to 65) |
| pod: Plays at other times | 26 | 52 | 2 | 28 (-202 to 286) |
| pod: Targets | 26 | 26 | 2 | 18 (0 to 50) |
| pod: Other choices | 26 | 38 | 0 | 0 (0 to 0) |
| pod: All | 26 | 289 | 10 | 94 (-171 to 419) |

In duels the attacks and the plays in the own main phases lead, with overlapping intervals; the pods are too few to order. 104 decisions of 9 Two-Headed Giant games give no finding.

Hard: 47 duels, 461 decisions, 5 proven, 1 of them held by Normal's games (`duel hard show 618 118`, targets another opposing creature). It is not in the tables.

Normal at every seat unless a command says otherwise. "Ahead" won the race, "Proven" won in fresh worlds by quick games beyond luck, "Holds" won again in new worlds by Normal's games beyond luck (of those compared). The cost is in hundredths of a won game over a hundred games, by Normal's games where they were played. Each finding ends with the command that shows it: `cargo run --release -p mtg-testkit --example bot_gaps -- <command>`.

286 games, 2852 decisions looked at, 68 with a better move, 74 given up for their cost

| Kind of move | Ahead | Proven | Holds | Per 100 games | Cost per 100 games | A / B / C | Cut or left out by |
| --- | --- | --- | --- | --- | --- | --- | --- |
| attacks instead of staying home | 8 | 2 | 2 of 2 | 20 | 1810 ± 3268 | 0 / 0 / 2 | the level compares no attacks 2 |
| makes an ability that sacrifices in reply instead of passing | 6 | 1 | 0 of 0 | 60 | 866 ± 1698 | 0 / 1 / 0 | judged lower 1 |
| makes another ability before combat instead of passing | 1 | 1 | 1 of 1 | 13 | 606 ± 1189 | 0 / 1 / 0 | judged lower 1 |
| blocks instead of taking the damage | 14 | 3 | 1 of 3 | 7 | 422 ± 822 | 3 / 0 / 0 | in no list 3 |
| attacks with more creatures | 14 | 3 | 3 of 3 | 10 | 386 ± 482 | 0 / 0 / 3 | the level compares no attacks 3 |
| makes removal ahead of another play before combat | 16 | 1 | 1 of 1 | 5 | 305 ± 599 | 0 / 1 / 0 | judged lower 1 |
| makes another sorcery ahead of another play before combat | 1 | 1 | 1 of 1 | 6 | 223 ± 437 | 0 / 1 / 0 | judged lower 1 |
| targets another: an opposing creature | 13 | 2 | 2 of 2 | 6 | 203 ± 299 | 0 / 2 / 0 | judged lower 2 |
| makes an ability that sacrifices after combat instead of passing | 2 | 1 | 0 of 0 | 19 | 197 ± 385 | 0 / 1 / 0 | judged lower 1 |
| makes an equip ability ahead of another play before combat | 10 | 6 | 2 of 6 | 37 | 190 ± 299 | 0 / 5 / 1 | a land goes first 1, judged lower 5 |
| attacks another player (several opponents) | 11 | 3 | 0 of 2 | 12 | 176 ± 297 | 1 / 0 / 2 | in no list 1, the level compares no attacks 2 |
| attacks with other creatures | 2 | 1 | 1 of 1 | 4 | 174 ± 342 | 1 / 0 / 0 | in no list 1 |
| targets another: its own creature | 11 | 3 | 3 of 3 | 9 | 166 ± 205 | 0 / 3 / 0 | judged lower 3 |
| blocks with several on one | 1 | 1 | 1 of 1 | 4 | 144 ± 283 | 1 / 0 / 0 | in no list 1 |
| targets an opposing creature, not its own creature | 2 | 1 | 0 of 0 | 6 | 118 ± 232 | 0 / 0 / 1 | the aim keeps it out 1 |
| targets its own creature, not an opposing creature | 2 | 1 | 1 of 1 | 4 | 98 ± 193 | 0 / 1 / 0 | judged lower 1 |
| makes removal in combat instead of passing | 5 | 2 | 1 of 2 | 4 | 85 ± 180 | 0 / 2 / 0 | judged lower 2 |
| blocks with fewer creatures | 5 | 3 | 1 of 3 | 10 | 76 ± 93 | 1 / 0 / 2 | in no list 1, the level compares blocks by forecast alone 2 |
| keeps or gives back another hand | 19 | 2 | 0 of 2 | 10 | 74 ± 106 | 2 / 0 / 0 | in no list 2 |
| chooses another mode | 3 | 1 | 0 of 1 | 11 | 56 ± 110 | 0 / 1 / 0 | judged lower 1 |
| chooses other cards on the battlefield | 1 | 1 | 1 of 1 | 4 | 42 ± 82 | 1 / 0 / 0 | in no list 1 |
| holds a counterspell in reply | 2 | 1 | 1 of 1 | 4 | 42 ± 82 | 0 / 1 / 0 | judged lower 1 |
| makes a creature after combat instead of passing | 7 | 1 | 0 of 1 | 6 | 40 ± 79 | 0 / 0 / 1 | a margin or a cost over a better score 1 |
| does not attack | 24 | 5 | 0 of 5 | 10 | 33 ± 36 | 0 / 0 / 5 | the level compares no attacks 5 |
| blocks otherwise | 4 | 2 | 2 of 2 | 3 | 32 ± 46 | 2 / 0 / 0 | in no list 2 |
| takes back the play it is paying for | 3 | 1 | 0 of 1 | 20 | 31 ± 60 | 1 / 0 / 0 | in no list 1 |
| takes fewer targets | 1 | 1 | 0 of 0 | 4 | 30 ± 59 | 1 / 0 / 0 | in no list 1 |
| makes another permanent before combat instead of passing | 1 | 1 | 1 of 1 | 3 | 29 ± 57 | 0 / 1 / 0 | judged lower 1 |
| targets another: a card | 1 | 1 | 1 of 1 | 1 | 28 ± 56 | 0 / 0 / 1 | the aim keeps it out 1 |
| holds another instant in combat | 2 | 1 | 1 of 1 | 2 | 26 ± 51 | 0 / 1 / 0 | judged lower 1 |
| does not block | 6 | 2 | 0 of 1 | 5 | 26 ± 37 | 0 / 0 / 2 | the level compares blocks by forecast alone 2 |
| makes another instant ahead of another play before combat | 3 | 1 | 0 of 1 | 8 | 25 ± 49 | 0 / 1 / 0 | judged lower 1 |
| makes another of its plays first: a land after combat | 1 | 1 | 0 of 1 | 5 | 8 ± 15 | 0 / 1 / 0 | judged lower 1 |
| holds a permanent with flash in reply | 1 | 1 | 0 of 1 | 2 | 4 ± 8 | 0 / 1 / 0 | judged lower 1 |
| makes a trick in combat instead of passing | 2 | 1 | 0 of 1 | 2 | 0 ± 0 | 0 / 0 / 1 | the window counts as idle 1 |
| makes another of its plays first: a creature before combat | 7 | 1 | 0 of 1 | 5 | 0 ± 0 | 0 / 1 / 0 | judged lower 1 |
| makes removal in reply instead of passing | 10 | 1 | 0 of 1 | 4 | -6 ± 12 | 0 / 0 / 1 | the window counts as idle 1 |
| chooses a lower number | 1 | 1 | 0 of 1 | 3 | -9 ± 17 | 0 / 1 / 0 | judged lower 1 |
| chooses fewer cards of a library | 2 | 1 | 0 of 1 | 1 | -23 ± 45 | 1 / 0 / 0 | in no list 1 |
| makes a permanent with flash after combat instead of passing | 10 | 3 | 0 of 3 | 15 | -64 ± 92 | 0 / 0 / 3 | a margin or a cost over a better score 3 |
| makes a tap ability in reply instead of passing | 4 | 1 | 0 of 1 | 51 | -612 ± 1199 | 0 / 0 / 1 | the window counts as idle 1 |

- **attacks instead of staying home** (C, the level compares no attacks), turn 104: attack [Grizzly Bears#35 at s1, Duel Raptor#20 at s1, Grizzly Bears#34 at s1, Duel Raptor#22 at s1, Grizzly Bears#33 at s1, Duel Raptor#21 at s1, Llanowar Elves#40 at s1, Duel Brute#16 at s1, Duel Ogre#13 at s1, Duel Brute#17 at s1, Llanowar Elves#42 at s1, Duel Trampler#6 at s1, Duel Spider#9 at s1, Llanowar Elves#41 at s1, Duel Trampler#5 at s1, Duel Wurm#4 at s1] instead of attack [nobody]. +100 ± 0 of 100 over 96 worlds, +100 ± 1 by Normal's games over 64; evaluation -26.2 now, +1000177.2 next turn. `duel normal show 466 391`
- **attacks instead of staying home** (C, the level compares no attacks), turn 22: attack [Duel Horror#62 at s0] instead of attack [nobody]. +40 ± 11 of 100 over 96 worlds, +41 ± 15 by Normal's games over 64; evaluation -28.1 now, +32.1 next turn. `duel normal show 103 106`
- **makes an ability that sacrifices in reply instead of passing** (B, judged lower), turn 50: (Activate({ object: Metalwork Colossus#325, ability: 1 })) instead of (Pass). +16 ± 4 of 100 over 96 worlds; evaluation -6.4 now, +1.4 next turn. `pod normal show 515 513`
- **makes another ability before combat instead of passing** (B, judged lower), turn 10: (Activate({ object: Colossal Collision#95, ability: 0Keyword(1) })) instead of (Pass). +34 ± 12 of 100 over 96 worlds, +47 ± 15 by Normal's games over 64; evaluation -0.3 now, +1.9 next turn. `duel normal show 107 36`
- **blocks instead of taking the damage** (A, in no list), turn 28: block [Zombie#269 on Selvala, Eager Trailblazer#99] instead of block [nobody]. +90 ± 6 of 100 over 96 worlds, +100 ± 1 by Normal's games over 64; evaluation +0.0 now, +1166717.2 next turn. `duel normal show 416 384`
- **blocks instead of taking the damage** (A, in no list), turn 14: block [Bird#204 on Prosperous Innkeeper#206] instead of block [nobody]. +21 ± 8 of 100 over 96 worlds, +2 ± 5 by Normal's games over 64; evaluation +0.0 now, +19.4 next turn. `duel normal show 803 122`
- **blocks instead of taking the damage** (A, in no list), turn 10: block [Waning Wurm#185 on Alexios, Deimos of Kosmos#98] instead of block [nobody]. +6 ± 5 of 100 over 96 worlds, -2 ± 5 by Normal's games over 64; evaluation +0.0 now, -26.3 next turn. `duel normal show 464 42`
- **attacks with more creatures** (C, the level compares no attacks), turn 15: attack [Vexing Shusher#77 at s1, Redcap Gutter-Dweller#50 at s1, Rat#201 at s1, Rat#202 at s1, Golos, Tireless Pilgrim#99 at s1, Spirit#206 at s1, Insatiable Frugivore#79 at s1] instead of attack [Spirit#206 at s1]. +89 ± 6 of 100 over 96 worlds, +91 ± 7 by Normal's games over 64; evaluation -8.8 now, +1000183.5 next turn. `duel normal show 824 57`
- **attacks with more creatures** (C, the level compares no attacks), turn 57: attack [Phyrexian Mite#505 at s2, Phyrexian Mite#506 at s2, Phyrexian Mite#507 at s2, Phyrexian Mite#508 at s2, Phyrexian Mite#509 at s2, Phyrexian Mite#510 at s2, Shaile, Dean of Radiance#99 at s2, Keskit, the Flesh Sculptor#28 at s2] instead of attack [Shaile, Dean of Radiance#99 at s2, Keskit, the Flesh Sculptor#28 at s2]. +8 ± 3 of 100 over 96 worlds, +11 ± 4 by Normal's games over 64; evaluation +0.0 now, +1000045.9 next turn. `pod normal show 425 481`
- **attacks with more creatures** (C, the level compares no attacks), turn 17: attack [Duel Bat#28 at s1, Duel Bat#29 at s1, Duel Assassin#26 at s1, Duel Horror#4 at s1] instead of attack [Duel Bat#28 at s1, Duel Bat#29 at s1, Duel Assassin#26 at s1]. +25 ± 14 of 100 over 96 worlds, +47 ± 14 by Normal's games over 64; evaluation -21.8 now, +18.7 next turn. `duel normal show 423 82`
- **makes removal ahead of another play before combat** (B, judged lower), turn 14: (CastSpell(Lightning Bolt#31)) instead of (CastSpell(Duel Trampler#8)). +67 ± 9 of 100 over 96 worlds, +61 ± 12 by Normal's games over 64; evaluation -1.1 now, +1166700.9 next turn. `duel normal show 631 65`
- **makes another sorcery ahead of another play before combat** (B, judged lower), turn 21: (CastSpell(Scheming Symmetry#173)) instead of (CastSpell(Georgiou, Terran Emperor#110)). +32 ± 11 of 100 over 96 worlds, +38 ± 13 by Normal's games over 64; evaluation -29.7 now, -2.8 next turn. `duel normal show 449 114`
- **targets another: an opposing creature** (B, judged lower), turn 15: ChooseTargets(Targets([Object({ id: Duel Assassin#25, counter: 3 })])) instead of ChooseTargets(Targets([Object({ id: Duel Wall#6, counter: 3 })])). +44 ± 10 of 100 over 96 worlds, +23 ± 11 by Normal's games over 64; evaluation -2.1 now, -4.3 next turn. `duel normal show 438 84`
- **targets another: an opposing creature** (B, judged lower), turn 12: ChooseTargets(Targets([Object({ id: Boar#201, counter: 0 })])) instead of ChooseTargets(Targets([Object({ id: Valeria Richards, Precocious#130, counter: 3 })])). +26 ± 12 of 100 over 96 worlds, +44 ± 15 by Normal's games over 64; evaluation -4.5 now, +13.5 next turn. `duel normal show 503 50`
- **makes an ability that sacrifices after combat instead of passing** (B, judged lower), turn 35: (Activate({ object: Metalwork Colossus#325, ability: 1 })) instead of (Pass). +13 ± 5 of 100 over 96 worlds; evaluation -6.4 now, -6.4 next turn. `pod normal show 515 329`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 14: (Activate({ object: Gisa's Favorite Shovel#194, ability: 0Keyword(2) })) instead of (CastSpell(Clutch of Undeath#150)). +44 ± 10 of 100 over 96 worlds, +3 ± 10 by Normal's games over 64; evaluation -11.4 now, +7.6 next turn. `duel normal show 437 73`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 8: (Activate({ object: Veteran's Armaments#101, ability: 0Keyword(2) })) instead of (Activate({ object: Kirk, Commanding Officer#199, ability: 1 })). +28 ± 11 of 100 over 96 worlds, +6 ± 13 by Normal's games over 64; evaluation -2.8 now, -166675.4 next turn. `duel normal show 431 22`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 12: (Activate({ object: Strength-Testing Hammer#184, ability: 0Keyword(1) })) instead of (CastSpell(Captain's Tutelage#167)). +23 ± 9 of 100 over 96 worlds, +11 ± 10 by Normal's games over 64; evaluation -6.8 now, -3.2 next turn. `duel normal show 443 26`
- **attacks another player (several opponents)** (C, the level compares no attacks), turn 38: attack [Yenna, Redtooth Regent#299 at s1, Kor Ally#418 at s1, Kor Ally#419 at s1, Rambling Possum#225 at s1, Hornet#443 at s1] instead of attack [Yenna, Redtooth Regent#299 at s3, Kor Ally#418 at s3, Kor Ally#419 at s3, Rambling Possum#225 at s3, Hornet#443 at s3]. +36 ± 4 of 100 over 96 worlds; evaluation +0.0 now, +166689.9 next turn. `pod normal show 515 356`
- **attacks another player (several opponents)** (A, in no list), turn 22: attack [Skysovereign, Consul Flagship#156 at s2] instead of attack [Skysovereign, Consul Flagship#156 at s3, Jugan, the Rising Star#198 at s3]. +36 ± 13 of 100 over 48 worlds, +2 ± 4 by Normal's games over 64; evaluation +4.7 now, -0.3 next turn. `pod normal show 502 123`
- **attacks another player (several opponents)** (C, the level compares no attacks), turn 37: attack [Y'shtola, Night's Blessed#99 at s3] instead of attack [Y'shtola, Night's Blessed#99 at s2]. +10 ± 6 of 100 over 96 worlds, +5 ± 7 by Normal's games over 64; evaluation +0.0 now, +26.5 next turn. `pod normal show 405 248`
- **attacks with other creatures** (A, in no list), turn 17: attack [Nath of the Gilt-Leaf#199 at s0] instead of attack [Quirion Dryad#109 at s0]. +23 ± 10 of 100 over 96 worlds, +45 ± 13 by Normal's games over 64; evaluation +0.0 now, -2.9 next turn. `duel normal show 416 143`
- **targets another: its own creature** (B, judged lower), turn 14: ChooseTargets(Targets([Object({ id: Duel Ogre#73, counter: 3 })])) instead of ChooseTargets(Targets([Object({ id: Duel Trampler#66, counter: 3 })])). +34 ± 10 of 100 over 96 worlds, +31 ± 11 by Normal's games over 64; evaluation -0.8 now, +11.1 next turn. `duel normal show 612 112`
- **targets another: its own creature** (B, judged lower), turn 5: ChooseTargets(Targets([Object({ id: Duel Ogre#74, counter: 5 })])) instead of ChooseTargets(Targets([Object({ id: Duel Raptor#80, counter: 5 })])). +23 ± 8 of 100 over 96 worlds, +22 ± 12 by Normal's games over 64; evaluation -1.8 now, +16.5 next turn. `duel normal show 451 23`
- **targets another: its own creature** (B, judged lower), turn 35: ChooseTargets(Targets([Object({ id: Black Oak of Odunos#113, counter: 5 })])) instead of ChooseTargets(Targets([Object({ id: Strefan, Maurer Progenitor#199, counter: 2 })])). +7 ± 4 of 100 over 96 worlds, +10 ± 5 by Normal's games over 64; evaluation -2.3 now, +18.7 next turn. `pod normal show 425 280`
- **blocks with several on one** (A, in no list), turn 21: block [Duel Sphinx#17 on Duel Wurm#63, Duel Drake#30 on Duel Wurm#63, Duel Brute#11 on Duel Wurm#63] instead of block [Duel Brute#11 on Duel Wurm#63, Duel Sphinx#17 on Duel Wurm#63]. +31 ± 10 of 100 over 96 worlds, +38 ± 13 by Normal's games over 64; evaluation +0.0 now, +1.5 next turn. `duel normal show 457 111`
- **targets an opposing creature, not its own creature** (C, the aim keeps it out), turn 27: ChooseTargets(Targets([Object({ id: Ilysian Caryatid#249, counter: 3 })])) instead of ChooseTargets(Targets([Object({ id: Bishop of Wings#191, counter: 3 })])). +23 ± 4 of 100 over 96 worlds; evaluation -47.6 now, +833084.4 next turn. `pod normal show 513 167`
- **targets its own creature, not an opposing creature** (B, judged lower), turn 20: ChooseTargets(Targets([Object({ id: Niko, Light of Hope#99, counter: 6 })])) instead of ChooseTargets(Targets([Object({ id: Bullseye, Death Dealer#199, counter: 6 })])). +51 ± 10 of 100 over 96 worlds, +23 ± 10 by Normal's games over 64; evaluation -10.0 now, +49.0 next turn. `duel normal show 449 105`
- **makes removal in combat instead of passing** (B, judged lower), turn 22: (CastSpell(Snuff Out#89)) instead of (Pass). +19 ± 8 of 100 over 96 worlds, +44 ± 12 by Normal's games over 64; evaluation -999917.9 now, +0.0 next turn. `duel normal show 505 112`
- **makes removal in combat instead of passing** (B, judged lower), turn 7: (CastSpell(Swords to Plowshares#39)) instead of (Pass). +6 ± 5 of 100 over 96 worlds, -3 ± 6 by Normal's games over 64; evaluation -1.8 now, +2.5 next turn. `duel normal show 408 37`
- **blocks with fewer creatures** (C, the level compares blocks by forecast alone), turn 15: block [Sagrada Familiar#117 on Muddle, the Ever-Changing#99] instead of block [Sagrada Familiar#117 on Muddle, the Ever-Changing#99, Elrond, Moon-Reader#106 on Muddle, the Ever-Changing#99]. +21 ± 9 of 100 over 96 worlds, +5 ± 7 by Normal's games over 64; evaluation +0.0 now, +5.5 next turn. `duel normal show 815 86`
- **blocks with fewer creatures** (C, the level compares blocks by forecast alone), turn 24: block [Duel Wall#67 on Duel Lurker#1] instead of block [Duel Wall#67 on Duel Lurker#1, Duel Vampire#76 on Duel Lurker#1]. +18 ± 8 of 100 over 96 worlds, +6 ± 7 by Normal's games over 64; evaluation +0.0 now, +7.6 next turn. `duel normal show 474 86`
- **blocks with fewer creatures** (A, in no list), turn 15: block [Duel Drake#29 on Duel Wizard#76] instead of block [Duel Drake#29 on Duel Wizard#77, Duel Raptor#12 on Duel Wizard#77]. +14 ± 7 of 100 over 96 worlds, +12 ± 10 by Normal's games over 64; evaluation +0.0 now, +0.7 next turn. `duel normal show 427 59`
- **keeps or gives back another hand** (A, in no list), turn 0: Mulligan(Keep) instead of Mulligan(Mulligan). +17 ± 9 of 100 over 96 worlds, +5 ± 12 by Normal's games over 64; evaluation +3.6 now, +3.6 next turn. `duel normal show 840 1`
- **keeps or gives back another hand** (A, in no list), turn 0: Mulligan(Keep) instead of Mulligan(Mulligan). +19 ± 11 of 100 over 96 worlds, +11 ± 15 by Normal's games over 64; evaluation -0.6 now, +3.4 next turn. `duel normal show 826 0`
- **chooses another mode** (B, judged lower), turn 23: ChooseMode(Modes([0])) instead of ChooseMode(Modes([2])). +10 ± 7 of 100 over 96 worlds, +5 ± 8 by Normal's games over 64; evaluation -0.9 now, +2.6 next turn. `duel normal show 827 87`
- **chooses other cards on the battlefield** (A, in no list), turn 17: ChooseCards(CardsChoice([Cavalier of Flame#125])) instead of ChooseCards(CardsChoice([Bohn, Beguiling Balladeer#199])). +10 ± 7 of 100 over 96 worlds, +11 ± 8 by Normal's games over 64; evaluation +10.0 now, +21.5 next turn. `duel normal show 446 134`
- **holds a counterspell in reply** (B, judged lower), turn 9: (Pass) instead of (CastSpell(Counterspell#40)). +7 ± 5 of 100 over 96 worlds, +11 ± 10 by Normal's games over 64; evaluation -6.6 now, -2.2 next turn. `duel normal show 402 41`
- **makes a creature after combat instead of passing** (C, a margin or a cost over a better score), turn 4: (CastSpell(Duel Raptor#73)) instead of (Pass). +23 ± 9 of 100 over 96 worlds, +6 ± 12 by Normal's games over 64; evaluation +7.0 now, +10.5 next turn. `duel normal show 111 11`
- **does not attack** (C, the level compares no attacks), turn 10: attack [nobody] instead of attack [Duel Assassin#87 at s0]. +22 ± 9 of 100 over 96 worlds, +3 ± 7 by Normal's games over 64; evaluation +0.0 now, +12.3 next turn. `duel normal show 621 44`
- **does not attack** (C, the level compares no attacks), turn 13: attack [nobody] instead of attack [Lisette, Dean of the Root#199 at s0]. +19 ± 9 of 100 over 96 worlds, +0 ± 11 by Normal's games over 64; evaluation +0.0 now, -0.6 next turn. `duel normal show 611 46`
- **does not attack** (C, the level compares no attacks), turn 7: attack [nobody] instead of attack [Duel Assassin#25 at s1]. +8 ± 6 of 100 over 96 worlds, +3 ± 4 by Normal's games over 64; evaluation +1.8 now, +10.2 next turn. `duel normal show 829 26`
- **blocks otherwise** (A, in no list), turn 13: block [Duel Raptor#13 on Duel Elemental#81, Duel Wizard#25 on Duel Elemental#81] instead of block [Duel Wizard#25 on Duel Elemental#81, Duel Drake#28 on Duel Elemental#81]. +11 ± 6 of 100 over 96 worlds, +9 ± 8 by Normal's games over 64; evaluation +0.0 now, +0.2 next turn. `duel normal show 412 69`
- **blocks otherwise** (A, in no list), turn 9: block [Duel Drake#77 on Duel Brute#18] instead of block [Duel Drake#77 on Duel Brute#15]. +8 ± 6 of 100 over 96 worlds, +12 ± 8 by Normal's games over 64; evaluation +0.0 now, -0.2 next turn. `duel normal show 811 53`
- **takes back the play it is paying for** (A, in no list), turn 4: PayMana(Cancel) instead of PayMana(Auto). +12 ± 8 of 100 over 96 worlds, +2 ± 3 by Normal's games over 64; evaluation +1.6 now, +2.0 next turn. `duel normal show 425 18`
- **takes fewer targets** (A, in no list), turn 8: ChooseTargets(Targets([])) instead of ChooseTargets(Targets([Object({ id: Summon: Ixion#90, counter: 3 })])). +12 ± 8 of 100 over 96 worlds; evaluation -3.0 now, -0.8 next turn. `duel normal show 836 31`
- **makes another permanent before combat instead of passing** (B, judged lower), turn 13: (CastSpell(Champion's Helm#186)) instead of (Pass). +21 ± 8 of 100 over 96 worlds, +11 ± 8 by Normal's games over 64; evaluation +2.0 now, +0.0 next turn. `duel normal show 611 45`
- **targets another: a card** (C, the aim keeps it out), turn 11: ChooseTargets(Targets([Object({ id: Sengir, the Dark Baron#149, counter: 1 })])) instead of ChooseTargets(Targets([Object({ id: Skirk Prospector#34, counter: 4 })])). +50 ± 10 of 100 over 96 worlds, +20 ± 10 by Normal's games over 64; evaluation +31.9 now, +50.6 next turn. `duel normal show 464 45`
- **holds another instant in combat** (B, judged lower), turn 11: (Pass) instead of (CastSpell(Fact or Fiction#87)). +14 ± 7 of 100 over 96 worlds, +12 ± 8 by Normal's games over 64; evaluation -0.6 now, +39.2 next turn. `duel normal show 498 47`
- **does not block** (C, the level compares blocks by forecast alone), turn 40: block [nobody] instead of block [Ghoulcaller Gisa#399 on Y'shtola, Night's Blessed#99]. +7 ± 4 of 100 over 96 worlds; evaluation +0.0 now, -3.9 next turn. `pod normal show 504 248`
- **does not block** (C, the level compares blocks by forecast alone), turn 7: block [nobody] instead of block [Duel Raptor#80 on Duel Wizard#15, Llanowar Elves#101 on Duel Wizard#15]. +11 ± 8 of 100 over 96 worlds, +6 ± 9 by Normal's games over 64; evaluation +0.0 now, -1.0 next turn. `duel normal show 463 34`
- **makes another instant ahead of another play before combat** (B, judged lower), turn 17: (CastSpell(Entrapment Maneuver#30)) instead of (CastSpell(Lyev Decree#41)). +15 ± 8 of 100 over 96 worlds, +3 ± 15 by Normal's games over 64; evaluation -45.0 now, -39.4 next turn. `duel normal show 458 110`
- **makes another of its plays first: a land after combat** (B, judged lower), turn 14: (PlayLand(Island#117)) instead of (PlayLand(Swamp#110)). +9 ± 7 of 100 over 96 worlds, +2 ± 7 by Normal's games over 64; evaluation +0.0 now, +10.9 next turn. `duel normal show 651 65`
- **holds a permanent with flash in reply** (B, judged lower), turn 11: (Pass) instead of (CastSpell(Duel Wizard#75)). +7 ± 5 of 100 over 96 worlds, +2 ± 3 by Normal's games over 64; evaluation -4.6 now, +1.4 next turn. `duel normal show 814 53`
- **makes a trick in combat instead of passing** (C, the window counts as idle), turn 25: (CastSpell(Giant Growth#88)) instead of (Pass). +10 ± 6 of 100 over 96 worlds, +0 ± 1 by Normal's games over 64; evaluation +3.9 now, +4.5 next turn. `duel normal show 838 110`
- **makes another of its plays first: a creature before combat** (B, judged lower), turn 10: (CastSpell(Duel Specter#73)) instead of (CastSpell(Duel Paladin#68)). +15 ± 7 of 100 over 96 worlds, +0 ± 6 by Normal's games over 64; evaluation -1.1 now, +3.8 next turn. `duel normal show 102 39`
- **makes removal in reply instead of passing** (C, the window counts as idle), turn 11: (CastSpell(Snuff Out#89)) instead of (Pass). +36 ± 10 of 100 over 96 worlds, -2 ± 3 by Normal's games over 64; evaluation +3.6 now, +16.1 next turn. `duel normal show 426 47`
- **chooses a lower number** (B, judged lower), turn 14: ChooseNumber(Number(1)) instead of ChooseNumber(Number(3)). +26 ± 9 of 100 over 96 worlds, -3 ± 7 by Normal's games over 64; evaluation -5.0 now, +37.9 next turn. `duel normal show 461 63`
- **chooses fewer cards of a library** (A, in no list), turn 7: ChooseCards(CardsChoice([])) instead of ChooseCards(CardsChoice([Duel Sphinx#3, Duel Horror#8])). +42 ± 10 of 100 over 96 worlds, -33 ± 12 by Normal's games over 64; evaluation +4.0 now, +3.7 next turn. `duel normal show 414 36`
- **makes a permanent with flash after combat instead of passing** (C, a margin or a cost over a better score), turn 4: (CastSpell(Duel Drake#31)) instead of (Pass). +15 ± 8 of 100 over 96 worlds, +0 ± 4 by Normal's games over 64; evaluation +8.7 now, +15.1 next turn. `duel normal show 412 13`
- **makes a permanent with flash after combat instead of passing** (C, a margin or a cost over a better score), turn 11: (CastSpell(Duel Drake#30)) instead of (Pass). +9 ± 6 of 100 over 96 worlds, -6 ± 6 by Normal's games over 64; evaluation +7.1 now, +1.0 next turn. `duel normal show 501 36`
- **makes a permanent with flash after combat instead of passing** (C, a margin or a cost over a better score), turn 6: (CastSpell(Duel Wizard#16)) instead of (Pass). +11 ± 8 of 100 over 96 worlds, -5 ± 7 by Normal's games over 64; evaluation +4.7 now, +4.8 next turn. `duel normal show 654 14`
- **makes a tap ability in reply instead of passing** (C, the window counts as idle), turn 26: (Activate({ object: Tel-Jilad Stylus#397, ability: 0 })) instead of (Pass). +12 ± 6 of 100 over 96 worlds, -12 ± 10 by Normal's games over 64; evaluation -7.6 now, +0.7 next turn. `pod normal show 406 212`
