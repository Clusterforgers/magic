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
| foretells with nothing else to do (Behold the Multiverse, two lands) | no | no | no | no |
| plots with nothing else to do (Highway Robbery, two lands) | no | no | no | no |
| suspends a card that cannot be cast (Ancestral Vision) | yes | no | no | no |
| plays the land on the back of its only card (Malakir Rebirth, one land) | yes | no | no | no |

## Read from the code

Whether a gap costs games is what the section after this one says; a gap without a finding there is not proven.

| Cause | Gap | Where |
| --- | --- | --- |
| A | Planeswalkers and battles are attacked only when no opponent may be: every candidate aims at a player | `brain/combat.rs`: `aimed`, `quick_attack`, `at_the_open`, `attack_candidates`, `best_attack` |
| A | An attack divided among players is no candidate; the creatures spare after a kill are the only ones sent elsewhere | `brain/combat.rs`: `attack_candidates`, `surplus` |
| A | Foretelling, plotting, suspending, discarding at will, prepared spells, paying to end or ignore an effect, `r114_payable` | `brain/priority.rs`: `plays`; `brain/deep.rs`: `candidates` uses the same list |
| A | The land on the back of a modal double-faced card is never played as a land: lands come from `playable_lands` alone, faces are read by no brain | `brain/priority.rs`: `choose_land`, `best_land` |
| A | Exerting, enlisting and banding: no brain answers with any of them | `brain/combat.rs` |
| A | Commander damage: a block that stops the last of it is no candidate, since the greedy blocks go by a forecast that counts life alone | `mtg_engine::forecast` (`PlayerForecast::lethal`); `brain/combat.rs`: `forecast_score`, `block_candidates` |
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

## Found by games

Normal at every seat unless a command says otherwise. "Ahead" won the race, "Proven" won in fresh worlds by quick games beyond luck, "Holds" won again in new worlds by Normal's games beyond luck (of those compared). The cost is in hundredths of a won game over a hundred games, by Normal's games where they were played. Each finding ends with the command that shows it: `cargo run --release -p mtg-testkit --example bot_gaps -- <command>`.

150 games, 1469 decisions looked at, 39 with a better move, 9 given up for their cost

| Kind of move | Ahead | Proven | Holds | Per 100 games | Cost per 100 games | A / B / C | Cut or left out by |
| --- | --- | --- | --- | --- | --- | --- | --- |
| attacks instead of staying home | 7 | 2 | 0 of 0 | 39 | 3398 ± 6211 | 0 / 0 / 2 | the level compares no attacks 2 |
| makes an equip ability ahead of another play before combat | 6 | 5 | 0 of 0 | 55 | 1174 ± 1173 | 0 / 5 / 0 | judged lower 5 |
| blocks instead of taking the damage | 5 | 2 | 0 of 0 | 10 | 699 ± 1356 | 2 / 0 / 0 | in no list 2 |
| makes another ability before combat instead of passing | 1 | 1 | 0 of 0 | 25 | 694 ± 1361 | 0 / 1 / 0 | judged lower 1 |
| targets its own creature, not an opposing creature | 2 | 1 | 0 of 0 | 8 | 366 ± 717 | 0 / 1 / 0 | judged lower 1 |
| targets another: an opposing creature | 7 | 2 | 0 of 0 | 11 | 327 ± 468 | 0 / 2 / 0 | judged lower 2 |
| pays with other sources | 3 | 1 | 0 of 0 | 37 | 309 ± 605 | 1 / 0 / 0 | in no list 1 |
| makes another sorcery ahead of another play before combat | 1 | 1 | 0 of 0 | 11 | 302 ± 593 | 0 / 1 / 0 | judged lower 1 |
| makes removal in reply instead of passing | 5 | 1 | 0 of 0 | 7 | 228 ± 447 | 0 / 0 / 1 | the window counts as idle 1 |
| makes a creature after combat instead of passing | 6 | 1 | 0 of 0 | 12 | 224 ± 439 | 0 / 0 / 1 | a margin or a cost over a better score 1 |
| blocks with several on one | 1 | 1 | 0 of 0 | 7 | 191 ± 375 | 1 / 0 / 0 | in no list 1 |
| makes another instant ahead of another play before combat | 2 | 1 | 0 of 0 | 15 | 157 ± 309 | 0 / 1 / 0 | judged lower 1 |
| makes a permanent with flash after combat instead of passing | 7 | 2 | 0 of 0 | 20 | 156 ± 216 | 0 / 0 / 2 | a margin or a cost over a better score 2 |
| blocks with fewer creatures | 4 | 2 | 0 of 0 | 12 | 143 ± 201 | 1 / 0 / 1 | in no list 1, the level compares blocks by forecast alone 1 |
| attacks with other creatures | 1 | 1 | 0 of 0 | 7 | 130 ± 255 | 1 / 0 / 0 | in no list 1 |
| targets another: a card | 1 | 1 | 0 of 0 | 3 | 120 ± 235 | 0 / 0 / 1 | the aim keeps it out 1 |
| chooses a lower number | 1 | 1 | 0 of 0 | 5 | 114 ± 223 | 0 / 1 / 0 | judged lower 1 |
| makes another of its plays first: a creature before combat | 4 | 1 | 0 of 0 | 10 | 106 ± 208 | 0 / 1 / 0 | judged lower 1 |
| attacks with more creatures | 6 | 1 | 0 of 0 | 6 | 106 ± 207 | 0 / 0 / 1 | the level compares no attacks 1 |
| attacks another player (several opponents) | 2 | 1 | 0 of 0 | 7 | 53 ± 104 | 0 / 0 / 1 | the level compares no attacks 1 |
| targets another: its own creature | 8 | 1 | 0 of 0 | 3 | 50 ± 97 | 0 / 1 / 0 | judged lower 1 |
| chooses fewer cards of a library | 2 | 1 | 0 of 0 | 1 | 49 ± 96 | 1 / 0 / 0 | in no list 1 |
| chooses other cards on the battlefield | 1 | 1 | 0 of 0 | 7 | 46 ± 90 | 1 / 0 / 0 | in no list 1 |
| holds another instant in combat | 1 | 1 | 0 of 0 | 4 | 39 ± 76 | 0 / 1 / 0 | judged lower 1 |
| holds a counterspell in reply | 1 | 1 | 0 of 0 | 7 | 34 ± 67 | 0 / 1 / 0 | judged lower 1 |
| blocks otherwise | 1 | 1 | 0 of 0 | 4 | 33 ± 64 | 1 / 0 / 0 | in no list 1 |
| does not attack | 11 | 1 | 0 of 0 | 6 | 33 ± 64 | 0 / 0 / 1 | the level compares no attacks 1 |
| makes a special action after combat instead of passing | 4 | 1 | 0 of 0 | 6 | 30 ± 58 | 1 / 0 / 0 | in no list 1 |
| does not block | 3 | 1 | 0 of 0 | 3 | 24 ± 48 | 0 / 0 / 1 | the level compares blocks by forecast alone 1 |
| makes removal in combat instead of passing | 2 | 1 | 0 of 0 | 4 | 15 ± 30 | 0 / 1 / 0 | judged lower 1 |

- **attacks instead of staying home** (C, the level compares no attacks), turn 104: attack [Grizzly Bears#35 at s1, Duel Raptor#20 at s1, Grizzly Bears#34 at s1, Duel Raptor#22 at s1, Grizzly Bears#33 at s1, Duel Raptor#21 at s1, Llanowar Elves#40 at s1, Duel Brute#16 at s1, Duel Ogre#13 at s1, Duel Brute#17 at s1, Llanowar Elves#42 at s1, Duel Trampler#6 at s1, Duel Spider#9 at s1, Llanowar Elves#41 at s1, Duel Trampler#5 at s1, Duel Wurm#4 at s1] instead of attack [nobody]. +100 ± 0 of 100 over 96 worlds; evaluation -26.2 now, +1000177.2 next turn. `duel normal show 466 391`
- **attacks instead of staying home** (C, the level compares no attacks), turn 22: attack [Duel Horror#62 at s0] instead of attack [nobody]. +40 ± 11 of 100 over 96 worlds; evaluation -28.1 now, +32.1 next turn. `duel normal show 103 106`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 14: (Activate({ object: Gisa's Favorite Shovel#194, ability: 0Keyword(2) })) instead of (CastSpell(Clutch of Undeath#150)). +44 ± 10 of 100 over 96 worlds; evaluation -11.4 now, +7.6 next turn. `duel normal show 437 73`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 8: (Activate({ object: Veteran's Armaments#101, ability: 0Keyword(2) })) instead of (Activate({ object: Kirk, Commanding Officer#199, ability: 1 })). +28 ± 11 of 100 over 96 worlds; evaluation -2.8 now, -166675.4 next turn. `duel normal show 431 22`
- **makes an equip ability ahead of another play before combat** (B, judged lower), turn 12: (Activate({ object: Strength-Testing Hammer#184, ability: 0Keyword(1) })) instead of (CastSpell(Captain's Tutelage#167)). +23 ± 9 of 100 over 96 worlds; evaluation -6.8 now, -3.2 next turn. `duel normal show 443 26`
- **blocks instead of taking the damage** (A, in no list), turn 28: block [Zombie#269 on Selvala, Eager Trailblazer#99] instead of block [nobody]. +90 ± 6 of 100 over 96 worlds; evaluation +0.0 now, +1166717.2 next turn. `duel normal show 416 384`
- **blocks instead of taking the damage** (A, in no list), turn 10: block [Waning Wurm#185 on Alexios, Deimos of Kosmos#98] instead of block [nobody]. +6 ± 5 of 100 over 96 worlds; evaluation +0.0 now, -26.3 next turn. `duel normal show 464 42`
- **makes another ability before combat instead of passing** (B, judged lower), turn 10: (Activate({ object: Colossal Collision#95, ability: 0Keyword(1) })) instead of (Pass). +34 ± 12 of 100 over 96 worlds; evaluation -0.3 now, +1.9 next turn. `duel normal show 107 36`
- **targets its own creature, not an opposing creature** (B, judged lower), turn 20: ChooseTargets(Targets([Object({ id: Niko, Light of Hope#99, counter: 6 })])) instead of ChooseTargets(Targets([Object({ id: Bullseye, Death Dealer#199, counter: 6 })])). +51 ± 10 of 100 over 96 worlds; evaluation -10.0 now, +49.0 next turn. `duel normal show 449 105`
- **targets another: an opposing creature** (B, judged lower), turn 15: ChooseTargets(Targets([Object({ id: Duel Assassin#25, counter: 3 })])) instead of ChooseTargets(Targets([Object({ id: Duel Wall#6, counter: 3 })])). +44 ± 10 of 100 over 96 worlds; evaluation -2.1 now, -4.3 next turn. `duel normal show 438 84`
- **targets another: an opposing creature** (B, judged lower), turn 12: ChooseTargets(Targets([Object({ id: Boar#201, counter: 0 })])) instead of ChooseTargets(Targets([Object({ id: Valeria Richards, Precocious#130, counter: 3 })])). +26 ± 12 of 100 over 96 worlds; evaluation -4.5 now, +13.5 next turn. `duel normal show 503 50`
- **pays with other sources** (A, in no list), turn 4: PayMana(Cancel) instead of PayMana(Auto). +12 ± 8 of 100 over 96 worlds; evaluation +1.6 now, +2.0 next turn. `duel normal show 425 18`
- **makes another sorcery ahead of another play before combat** (B, judged lower), turn 21: (CastSpell(Scheming Symmetry#173)) instead of (CastSpell(Georgiou, Terran Emperor#110)). +32 ± 11 of 100 over 96 worlds; evaluation -29.7 now, -2.8 next turn. `duel normal show 449 114`
- **makes removal in reply instead of passing** (C, the window counts as idle), turn 11: (CastSpell(Snuff Out#89)) instead of (Pass). +36 ± 10 of 100 over 96 worlds; evaluation +3.6 now, +16.1 next turn. `duel normal show 426 47`
- **makes a creature after combat instead of passing** (C, a margin or a cost over a better score), turn 4: (CastSpell(Duel Raptor#73)) instead of (Pass). +23 ± 9 of 100 over 96 worlds; evaluation +7.0 now, +10.5 next turn. `duel normal show 111 11`
- **blocks with several on one** (A, in no list), turn 21: block [Duel Sphinx#17 on Duel Wurm#63, Duel Drake#30 on Duel Wurm#63, Duel Brute#11 on Duel Wurm#63] instead of block [Duel Brute#11 on Duel Wurm#63, Duel Sphinx#17 on Duel Wurm#63]. +31 ± 10 of 100 over 96 worlds; evaluation +0.0 now, +1.5 next turn. `duel normal show 457 111`
- **makes another instant ahead of another play before combat** (B, judged lower), turn 17: (CastSpell(Entrapment Maneuver#30)) instead of (CastSpell(Lyev Decree#41)). +15 ± 8 of 100 over 96 worlds; evaluation -45.0 now, -39.4 next turn. `duel normal show 458 110`
- **makes a permanent with flash after combat instead of passing** (C, a margin or a cost over a better score), turn 4: (CastSpell(Duel Drake#31)) instead of (Pass). +15 ± 8 of 100 over 96 worlds; evaluation +8.7 now, +15.1 next turn. `duel normal show 412 13`
- **makes a permanent with flash after combat instead of passing** (C, a margin or a cost over a better score), turn 11: (CastSpell(Duel Drake#30)) instead of (Pass). +9 ± 6 of 100 over 96 worlds; evaluation +7.1 now, +1.0 next turn. `duel normal show 501 36`
- **blocks with fewer creatures** (C, the level compares blocks by forecast alone), turn 24: block [Duel Wall#67 on Duel Lurker#1] instead of block [Duel Wall#67 on Duel Lurker#1, Duel Vampire#76 on Duel Lurker#1]. +18 ± 8 of 100 over 96 worlds; evaluation +0.0 now, +7.6 next turn. `duel normal show 474 86`
- **blocks with fewer creatures** (A, in no list), turn 15: block [Duel Drake#29 on Duel Wizard#76] instead of block [Duel Drake#29 on Duel Wizard#77, Duel Raptor#12 on Duel Wizard#77]. +14 ± 7 of 100 over 96 worlds; evaluation +0.0 now, +0.7 next turn. `duel normal show 427 59`
- **attacks with other creatures** (A, in no list), turn 17: attack [Nath of the Gilt-Leaf#199 at s0] instead of attack [Quirion Dryad#109 at s0]. +23 ± 10 of 100 over 96 worlds; evaluation +0.0 now, -2.9 next turn. `duel normal show 416 143`
- **targets another: a card** (C, the aim keeps it out), turn 11: ChooseTargets(Targets([Object({ id: Sengir, the Dark Baron#149, counter: 1 })])) instead of ChooseTargets(Targets([Object({ id: Skirk Prospector#34, counter: 4 })])). +50 ± 10 of 100 over 96 worlds; evaluation +31.9 now, +50.6 next turn. `duel normal show 464 45`
- **chooses a lower number** (B, judged lower), turn 14: ChooseNumber(Number(1)) instead of ChooseNumber(Number(3)). +26 ± 9 of 100 over 96 worlds; evaluation -5.0 now, +37.9 next turn. `duel normal show 461 63`
- **makes another of its plays first: a creature before combat** (B, judged lower), turn 10: (CastSpell(Duel Specter#73)) instead of (CastSpell(Duel Paladin#68)). +15 ± 7 of 100 over 96 worlds; evaluation -1.1 now, +3.8 next turn. `duel normal show 102 39`
- **attacks with more creatures** (C, the level compares no attacks), turn 17: attack [Duel Bat#28 at s1, Duel Bat#29 at s1, Duel Assassin#26 at s1, Duel Horror#4 at s1] instead of attack [Duel Bat#28 at s1, Duel Bat#29 at s1, Duel Assassin#26 at s1]. +25 ± 14 of 100 over 96 worlds; evaluation -21.8 now, +18.7 next turn. `duel normal show 423 82`
- **attacks another player (several opponents)** (C, the level compares no attacks), turn 37: attack [Y'shtola, Night's Blessed#99 at s3] instead of attack [Y'shtola, Night's Blessed#99 at s2]. +10 ± 6 of 100 over 96 worlds; evaluation +0.0 now, +26.5 next turn. `pod normal show 405 248`
- **targets another: its own creature** (B, judged lower), turn 5: ChooseTargets(Targets([Object({ id: Duel Ogre#74, counter: 5 })])) instead of ChooseTargets(Targets([Object({ id: Duel Raptor#80, counter: 5 })])). +23 ± 8 of 100 over 96 worlds; evaluation -1.8 now, +16.5 next turn. `duel normal show 451 23`
- **chooses fewer cards of a library** (A, in no list), turn 7: ChooseCards(CardsChoice([])) instead of ChooseCards(CardsChoice([Duel Sphinx#3, Duel Horror#8])). +42 ± 10 of 100 over 96 worlds; evaluation +4.0 now, +3.7 next turn. `duel normal show 414 36`
- **chooses other cards on the battlefield** (A, in no list), turn 17: ChooseCards(CardsChoice([Cavalier of Flame#125])) instead of ChooseCards(CardsChoice([Bohn, Beguiling Balladeer#199])). +10 ± 7 of 100 over 96 worlds; evaluation +10.0 now, +21.5 next turn. `duel normal show 446 134`
- **holds another instant in combat** (B, judged lower), turn 11: (Pass) instead of (CastSpell(Fact or Fiction#87)). +14 ± 7 of 100 over 96 worlds; evaluation -0.6 now, +39.2 next turn. `duel normal show 498 47`
- **holds a counterspell in reply** (B, judged lower), turn 9: (Pass) instead of (CastSpell(Counterspell#40)). +7 ± 5 of 100 over 96 worlds; evaluation -6.6 now, -2.2 next turn. `duel normal show 402 41`
- **blocks otherwise** (A, in no list), turn 13: block [Duel Raptor#13 on Duel Elemental#81, Duel Wizard#25 on Duel Elemental#81] instead of block [Duel Wizard#25 on Duel Elemental#81, Duel Drake#28 on Duel Elemental#81]. +11 ± 6 of 100 over 96 worlds; evaluation +0.0 now, +0.2 next turn. `duel normal show 412 69`
- **does not attack** (C, the level compares no attacks), turn 13: attack [nobody] instead of attack [Duel Squire#8 at s1]. +9 ± 7 of 100 over 96 worlds; evaluation +1.2 now, +1.5 next turn. `duel normal show 463 62`
- **makes a special action after combat instead of passing** (A, in no list), turn 8: (ActivateMana(ManaSource { object: Mountain#48, ability: 0 })) instead of (Pass). +8 ± 6 of 100 over 96 worlds; evaluation +0.0 now, +22.3 next turn. `duel normal show 486 25`
- **does not block** (C, the level compares blocks by forecast alone), turn 7: block [nobody] instead of block [Duel Raptor#80 on Duel Wizard#15, Llanowar Elves#101 on Duel Wizard#15]. +11 ± 8 of 100 over 96 worlds; evaluation +0.0 now, -1.0 next turn. `duel normal show 463 34`
- **makes removal in combat instead of passing** (B, judged lower), turn 7: (CastSpell(Swords to Plowshares#39)) instead of (Pass). +6 ± 5 of 100 over 96 worlds; evaluation -1.8 now, +2.5 next turn. `duel normal show 408 37`
