# Delves

Design of Delves, the co-op campaign: a party of 1 to 6 heroes fights a ladder of bosses with their own Commander decks. Server routes: [server.md](server.md), Delves; web: [web.md](web.md), Delves.

## Shape

- A run is a boss rush. A floor's ladder (`map.rs`) holds three of the theme's lieutenants drawn from the seed (fewer when the theme has fewer), then one of its two final bosses (the Warrens: Grimgut or the Unmaker; the Drowned Spire: the Leviathan or the Drowned Admiral; the Ember Foundry: Kaldrek or Ignivar; the Gloamwood: Mother Nettlewick or the Antlered King). Between two bosses the party votes for one of two camps: Treasure, Shop, Event or Campfire.
- Themes: the Warrens, the Drowned Spire (`content/spire.json`), the Ember Foundry (`content/foundry.json`, Heat 3 only, `Theme.min_heat`) and the Gloamwood (`content/gloamwood.json`). A new run draws its theme by seed among those its generation and Heat open (`Content::theme_at`).
- Every boss fight is a fresh, normally recorded Commander game. The party is one team of seats from seat 0, the boss one seat after them (`FightPlan`).
- Each side takes one shared team turn (`TeamMode::SharedTurns`, CR 805), led by its first seat (`turn_lead`: the first living hero, the boss); priority goes round from it. In declare attackers each player chooses their own creatures' attacks in turn order, seeing the teammates' choices; the side declares at once, so limits and requirements read the whole declaration (`party_attacks`), and each hero pays their own attack costs. A choice illegal only together is refused with its reason; after two refusals the engine declares the plain legal attack. Life stays per hero.
- Life carries over. After a won fight each hero heals 15 (a Spirit first returns at 10). A Campfire rest heals 20, the shop's draught 15; nothing heals above 40 plus relic bonuses.
- The party has 3 hearts. A lost fight costs one and is retried: against the first boss at full life, later at half life; with no hearts left the run is lost.
- A fight is lost at the same price when its table closes or expires without a result (the host closed its lobby, the janitor dropped it; a bot ally counts as nobody) or when the host retreats. A game an admin ended or that failed to load was never played: the fight is made again at no cost.
- Timers: the host picks Relaxed (default), Quick or Off at creation (`CreateDelve.timers`, `RunEvent::Timers`, `Run.timers`); every fight plays under it ([server.md](server.md), Response clocks). The boss is a bot and has no clock.
- A hero at 0 life is a Restless Spirit while a teammate lives ([engine.md](engine.md), Campaign seats); the party loses when every hero has fallen.

## Spirits

A fallen hero keeps playing: it haunts the fight with small, clear choices and can come back.

- A Spirit's cards leave the game; it keeps its turns and library. Opponents cannot attack or target it.
- Ectoplasm: 1 on falling and 1 more at each of its upkeeps. The Restless Spirit emblem (`content/cards.json`) offers haunt actions at instant speed, each paying its ectoplasm as a cost (`SpendCounters`):

| Action | Ectoplasm | Effect |
|---|---|---|
| Wail | 1 | Target opponent loses 2 life; its creatures get -1/-0 until end of turn |
| Ward | 1 | Prevent the next 3 damage to each teammate this turn |
| Whisper | 1 | Each teammate scries 2 |
| Hinder | 1 | Tap a creature an opponent controls; it does not untap during its next untap step |
| Howl | 3 | Tap up to two creatures opponents control; each opponent loses 2 life |
| Rise Again | 5 | As a sorcery: return to life with 10 life and draw five cards |

- Ways back: Rise Again; the Phoenix Feather relic (pay 6 life once each fight: every fallen teammate returns with 8 life and four cards); a won fight brings every Spirit back at 10.
- A Spirit is asked only where its haunts matter ([server.md](server.md), Windows): its team's upkeep and main phases with an empty stack, the boss side's beginning of combat, the boss's declare attackers step when it attacks the party, and whenever a boss-side object is on the stack. Its own stops and Full Control ask as for any seat.
- Bot Spirits (`brain/haunt.rs`) rise as soon as they can, Ward when 4 or more power attacks the party, and before an opponent's combat Hinder its biggest creature (power 4 or more, 2 ectoplasm held) or Howl (4 held). A bot uses the Phoenix Feather at 14 life or more.
- Haunting helps at the margin: a fallen hero takes 2 to 3 haunt actions a fight, rarely reaches Rise Again, and turns about one fight in 12 to 32 into a win (`DELVE_SIM_IDLE_SPIRITS` measures it).

## Bosses

Every boss (`boss_plan.rs`) has one innate, one encounter modifier, two phases by round, a satchel, a precon deck and relics by depth, and nothing else; its brain is Hard at every Heat and depth.

- Record (`content/<theme>.json`): `deck_file` names its Commander precon in `content/decks` (`<code>-<name>.json`, `-foundry` where the Foundry swaps a precon the Spire also plays; the face commander shuffled in as an ordinary card); `innate`, `round_phases` (Phase 1 and 2 cards), `satchel` (four spells, `reusable` or once; `cue` for its bot, [bots.md](bots.md)), `art` (the real card whose art crop pictures it). The deck file swaps the precon's by-hand cards for basics or automatic cards (`swaps`) and holds its `makeup`, counted by the `boss_decks` test (`MTG_UPDATE_MAKEUPS=1` rewrites it); every name is a card's full name. The server loads it like a live deck, Read and Unverified cards pinned (`cards_read`); the satchel cards come last (`FightPlan::boss_deck`) and move to the satchel.
- Depth: the bosses defeated in the run over all floors (`Run::defeated`); a retried fight adds none.
- Innate: one card with a number N over five levels (`"levels": [n1, …, n5]`, `{N}` in text, `"$N"` in abilities, `"$L"` for the level); loading makes one card per level (`<id>_i` to `<id>_v`, `innate.rs`) and refuses falling levels. `"params": {"NAME": [v1, …, v5]}` puts any value at `"$NAME"` (`null` drops an ability at that level); `"texts"` gives each level its own words. A phase may have levels too and plays at the innate's level. Level = `1 + (depth points + Heat) / 2`, at most V (`Scale::innate_level`); depth points are the depth for the first four bosses, then one more per two bosses.

| Depth | 0 | 1 | 2 | 3 | 4–5 | 6–7 | 8–9 | 10–11 | 12+ |
|---|---|---|---|---|---|---|---|---|---|
| Heat 0 Casual | I | I | II | II | III | III | IV | IV | V |
| Heat 1 Seasoned | I | II | II | III | III | IV | IV | V | V |
| Heat 2 Heroic | II | II | III | III | IV | IV | V | V | V |
| Heat 3 Legendary | II | III | III | IV | IV | V | V | V | V |

- Encounter modifier: one rule for the whole fight from the shared pool (`content/modifiers.json`, cards in `content/encounters.json`), drawn by seed keyed by floor and room so a retry keeps it; never one whose `not_with` names the boss (`modifiers.rs`).
- Phases: Phase 1 begins at the end step of the last turn of round 8, Phase 2 of round 14 (`PHASE_ROUNDS`, `PhaseStart::AtRound`). A round is one turn of each seat or team (`Turn::round`); an extra turn does not advance it. A phase is an emblem for the rest of the fight; its "when this phase begins" ability (`TriggerPattern::PhaseBegins`) uses the stack once.
- Satchel: four public spells in the boss's command zone, cast like cards in hand; a reusable one returns as it leaves the stack and costs {2} more per earlier cast this fight.
- Relics: `(depth + Heat + 1) / 2`, never fewer than `depth − offset` (offset 4, 3, 2, 1 at Heat 0 to 3), at most 6 (`boss_relics.rs`); a theme may cap them (`boss_relics_most`: the Warrens at three), while the Reinforcements fade follows the uncapped count.

| Depth | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10+ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Heat 0 | 0 | 1 | 1 | 2 | 2 | 3 | 3 | 4 | 4 | 5 | 6 |
| Heat 1 | 1 | 1 | 2 | 2 | 3 | 3 | 4 | 4 | 5 | 6 | 6 |
| Heat 2 | 1 | 2 | 2 | 3 | 3 | 4 | 4 | 5 | 6 | 6 | 6 |
| Heat 3 | 2 | 2 | 3 | 3 | 4 | 4 | 5 | 6 | 6 | 6 | 6 |

- Boss relics come from the heroes' pool of the run's generation, risky ones included, never one naming teammates (`team`), only those the deck's makeup can use. Each is Rare by chance (10, 15, 20 or 25 % at Heat 0 to 3 with one relic, 10 points more per further relic, at most 60 %) or, from four relics at Heat 1 and above (`MYTHIC_FROM`), Mythic (5 % at four, 10 at five, 15 at six); copies can repeat. The draw is keyed by floor and room.
- Life: 40 plus 15 per hero after the first (`Scale::boss_life`); a theme eased for two (`boss_eased_for_two`: the Warrens) has 75 against two heroes (`DUO_BOSS_LIFE`, `Scale::eased`). Heat and depth do not change it.
- Reinforcements (`Scale::reinforcements`, `Scale::warbands`, emblems in `content/cards.json`): the second and third hero each bring one Reinforcements (an additional draw and an additional land each turn). A theme may cap them (`boss_reinforcements_most`: the Warrens at one), each further one coming as Supplies (the draw without the land); a theme may add Warbands against three or more heroes (`boss_supplies`: the Foundry one). The fourth, fifth and sixth hero bring Warbands (+1/+1 for the boss's creatures): 2, 3 and 6 in all (`PARTY_BASE`, `WARBANDS_GROWN`). A boss with six relics (`FADE_RELICS`) brings no Reinforcements; Supplies and Warbands stay. An eased boss brings Supplies in place of Reinforcements against two heroes.
- Its advantages are open: the innate, modifier, relics and reinforcements are emblems in its command zone from the start, named on the seat's sheet (`boss_sheet.rs`, `BossSeat::sheet`). The fight intro (`DelveFightView`) lists them with the phases' rounds and the satchel; at the table the boss bar shows the innate with its level, modifier and relics as chips and the top bar counts down to the next phase ("Phase 1 in 3 rounds"); each opens its card. A reusable satchel card reads "returns · +{N}", a once card "once" (`BossView`).
- Opening hand: 7 cards with 2 to 4 lands, no mulligan (`OpeningLands::BOSS`).
- Loops: the boss answers a loop offer with at most 5 iterations or Stop, never a draw (`loop_answer_in`, `BOSS_LOOP_CAP`).
- Drain rule: a boss's innate, modifier, phase or satchel card takes life from a hero only as damage or unless the hero pays.

### The Drowned Spire

Sixteen lieutenants, one for each colour and colour pair (two blue-black), and two final bosses. Cards: `content/rework_spire.json`.

| Boss | Colours | Precon | Innate | Phase 1; Phase 2 |
|---|---|---|---|---|
| The Lamplighter | W | C14 Forged in Stone | beginning of combat: taps up to N hero creatures | taps every hero creature, +1/+1 and vigilance; hero creatures -2/-0, first strike |
| The Tidecaller | U | C14 Peer Through Time | end step: returns a hero permanent of mana value N or less | returns hero permanents of mana value 3 or less; hero spells cost {1} more, it draws an extra card |
| The Drowned Abbess | B | C14 Sworn to Darkness | upkeep: the eyed hero sacrifices a creature unless they pay {N} | hero creatures -2/-2; a hero creature dying deals 1 damage to its controller |
| The Wreck-Forger | R | C14 Built From Scratch | upkeep: a Treasure; its artifacts dying deal N damage to a hero creature | destroys hero artifacts; +2/+0 and haste |
| The Coral Mother | G | C14 Guided by Nature | end step: a +1/+1 counter on each of up to N creatures | a 4/4 reach Coral per hero; creatures with counters +1/+1, trample and hexproof |
| The Siren Queen | UB | ZNC Sneak Attack | takes an attacker of mana value N or less | takes each hero's strongest creature; heroes must attack into her |
| The Drowned Archivist | UB | MKC Revenant Recon | casts a hero's instant or sorcery of mana value N or less | heroes mill ten, it casts their creatures; copies what it casts from them |
| The Fog Bell | WU | KHC Phantom Premonition | attacking hero creatures get -N/-0 | two flying Spirits per hero; blockable only by flying or reach |
| The Salt Magistrate | WB | C21 Silverquill Statement | a hero's noncreature spell makes an Inkling unless they pay {N} | each hero sacrifices two creatures; flyers +1/+1 and lifelink |
| The Storm Herald | WR | MKC Blame Game | beginning of combat: N damage to a hero creature | 2 damage to each hero and their creatures; +1/+0, flying and haste |
| The Kelp Shepherd | WG | MIC Coven Counters | end step: N 1/3 Crabs | two +1/+1 counters on each of its creatures; +1/+1 and trample |
| The Maelstrom | UR | C21 Prismari Performance | its instants and sorceries return a hero creature of mana value N or less | 3 damage to each hero creature; its instants and sorceries deal 1 to each hero |
| The Spawning Shoal | UG | C21 Quantum Quandrix | upkeep: N 1/1 Fish | a Fish per creature token it has; Fish +2/+1 and trample |
| The Brine Hag | BR | AFC Planar Portal | upkeep: N damage to the eyed hero | 2 damage to each creature; a hero creature dying makes a Treasure, menace |
| The Silt Crawler | BG | DSC Death Toll | upkeep: each hero mills N | a creature from each hero's graveyard joins it; +1/+1 and deathtouch |
| The Magma Vent | RG | NEC Upgrades Unleashed | landfall: N damage to a hero creature | 3 damage to each hero creature and 1 to each hero; landfall makes a 3/3 haste Elemental |
| The Leviathan (final) | UG | CMR Reap the Tides | upkeep: Tentacles up to N, each can stop an attacker | returns all but sea creatures, lands are Islands; +2/+2 and islandwalk |
| The Drowned Admiral (final) | UBR | LCC Ahoy Mateys | upkeep: N 2/2 menace Zombie Pirates; a Pirate's combat damage makes a Treasure | its Pirates return from its graveyard, +1/+0; Pirates +1/+1 and haste, end step 2 damage to each hero |

### The Ember Foundry

A burning foundry under a mountain, Heat 3 only: fifteen lieutenants, one of every colour and colour pair, then Kaldrek or Ignivar. Events trade at forges, troughs and anvils; the reward pool leans on mana rocks, artifacts and equipment. Cards: `content/rework_foundry.json`.

| Boss | Colours | Precon | Innate | Phases |
|---|---|---|---|---|
| Brannoc, the Anvil Warden | W | Forged in Stone | equipped creatures +N/+N and first strike | Soldiers, vigilance; +1/+1, equipped double strike |
| Ottoline the Clockmaker | U | Peer Through Time | heroes' spells cost {N} more | heroes' creatures tapped through an untap; a card each upkeep, spells {2} less |
| Morvane, the Slag Lich | B | Necron Dynasties | an artifact creature of value N or less returns each end step | every artifact creature returns; +1/+1 deathtouch |
| Grizzek the Scrapmaster | R | Built From Scratch | a Servo each upkeep; an artifact dying deals N to each hero | 3 to the heroes' creatures; +2/+0 menace |
| Veyla of the Rusted Grove | G | Guided by Nature | destroys a hero artifact of value N or less each upkeep | a counter each, trample; +2/+2 |
| Ilsabet, the Ghost in the Gears | WU | Phantom Premonition | flyers +N/+N | small hero creatures bounce; flying, a Spirit per hero each upkeep |
| Haldric, the Ashen Stoker | UB | Undead Unleashed | a hero creature card of value N or less rises for him each upkeep | heroes mill ten; heroes' creatures −1/−1 |
| Vashka, the Ember Warlock | BR | Planar Portal | N damage to each hero each end step | 2 to heroes and their creatures; 1 to each hero per spell |
| Kassa Bladebreaker | RG | Upgrades Unleashed | N counters on her biggest creature each upkeep | a counter each, modified trample; modified +2/+0 haste |
| Mother Ironbark | GW | Coven Counters | a counter on her smallest creature each upkeep; countered creatures +N/+0 vigilance | two counters each; countered trample and hexproof |
| Overseer Calvaine | WB | Silverquill Statement | each hero pays {N} or he gets a flying Inkling | each hero sacrifices a creature; +1/+1 lifelink |
| Ivra, the Brass Inventor | UR | Exquisite Invention | N Thopters per artifact spell | two Thopters per hero, artifacts {1} less; artifact creatures +1/+1 haste |
| Winnow, the Ash Gardener | BG | Death Toll | mills N, a creature card back to hand each upkeep | everyone mills five, a creature returns; +2/+1 trample |
| Dame Teodora, the Reforger | RW | Lorehold Legacies | N Servos when an artifact creature dies | a 4/4 Golem per hero; +1/+1 first strike |
| Quillon the Mold-Maker | GU | Jump Scare! | an Ooze with N counters each upkeep | counters doubled, trample; +1/+1 hexproof |
| Kaldrek the Ironmaster (final) | UBR | Mishra's Burnished Banner | N damage to a hero creature per artifact entering | takes each hero's greatest artifact, artifacts {1} less; 4 to the heroes' creatures, artifact creatures +2/+2 |
| Ignivar, the Forge-Wyrm (final) | RG | Draconic Rage | N to each hero when his creature is dealt damage | 3 to every creature and each hero; a 4/4 Dragon each upkeep |

### The Gloamwood

A dusk-bound forest of witches, beasts and the restless dead, at every Heat: fifteen lieutenants, one of every colour and colour pair, then Mother Nettlewick or the Antlered King. Each plays a precon another theme also plays, unchanged. Events trade at a witch's cottage, a fairy ring, a wishing well, a hanging tree and a wayside peddler; the reward pool leans on removal, green creatures and two-colour charms. Cards: `content/rework_gloamwood.json`.

| Boss | Colours | Precon | Innate | Phases |
|---|---|---|---|---|
| Sister Lumen, the Lantern Saint | W | Calling All Angels | flyers +N/+N | a 4/4 Angel per hero, vigilance; heroes' creatures −2/−0, first strike |
| Old Fennick, the Mist-Weaver | U | Peer Through Time | taps the spotlit hero's N strongest creatures through an untap | heroes' permanents of value 3 or less bounce; heroes' spells {1} more, a card each upkeep |
| Hollis Graves, the Barrow Warden | B | Wretched Ranks | a creature card of value N or less returns each end step | a creature card from each hero's graveyard for him; heroes' creatures −1/−1 |
| Jack Cinderwick, the Will-o'-Wisp | R | Goblin Storm | N damage to a hero creature per instant or sorcery | 3 to the heroes' creatures, haste; 1 to each hero per instant or sorcery |
| Bramblehorn, the Elder Stag | G | Tramplesaurus Rex | a Wolf with N counters each upkeep | a counter each, trample; +2/+2 |
| The Pale Choir | WU | Spirit Squadron | N flying Spirits each upkeep | heroes' creatures of value 3 or less bounce; blockable only by flying or reach |
| Mistress Nightshade, Thief of Names | UB | Sneak Attack | each hero pays {N} or she gets a flying Faerie Rogue | heroes keep three cards, deathtouch; +1/+1, unblockable |
| Grizel, the Bonfire Witch | BR | Planar Portal | N damage to a hero whose creature dies | 2 to every creature; a Treasure per dying hero creature, menace |
| Old Gnarl, the Moon-Howler | RG | Upgrades Unleashed | +N/+0 and haste | a 2/2 Wolf per hero creature, Wolves trample; unblockable by power 2 or less |
| Mother Hawthorn, the Hedge Witch | GW | Coven Counters | a counter on up to N creatures each end step | two counters each; countered +1/+1, trample and hexproof |
| Abbess Morrow of the Bleeding Chapel | WB | Blood Rites | lifelink; N counters on her biggest creature after gaining life | each hero sacrifices two creatures; Vampires +1/+0, flying and lifelink |
| Magister Orrin of the Owl Tower | UR | Seize Control | N flying Birds per instant or sorcery | 4 to the heroes' creatures, instants and sorceries {1} less; +1/+0, flying and haste |
| Granny Burdock of the Mushroom Hollow | BG | Squirreled Away | mills N, a creature card back to hand each upkeep | everyone mills five, a creature returns; +1/+1, deathtouch and menace |
| Mossbeard, the Toad-Sage | GU | Swell the Host | N counters on his biggest creature each upkeep | heroes' creatures tapped through an untap, countered trample; +1/+1 hexproof |
| Witchfinder Corvane | WR | Blame Game | N damage to a hero creature each combat | 2 to the heroes' creatures and each hero; +1/+1 first strike |
| Mother Nettlewick, the Hollow Hag (final) | BG | Death Toll | the spotlit hero sacrifices a creature unless they pay {N} | heroes' creatures −2/−2 for the turn, deathtouch; +1/+1, a creature from any graveyard each upkeep |
| The Antlered King (final) | RGW | Veloci-Ramp-Tor | N to each hero when a creature of power 4 or more enters for him | a 4/4 trampling Elk per hero, vigilance; +2/+0, trample and haste, a 3/3 Elk each upkeep |

### Encounter modifiers

Each modifier is an emblem on the boss's seat whose rule binds every player unless it names the heroes; most copy a Verified card's rule. `not_with` names bosses by id (`siren_queen`, `fog_bell`, …). A retired modifier (`modifiers::RETIRED`: Waking Earth) is never rolled but keeps its card, so stored games replay.

| Modifier | Rule | Never with |
|---|---|---|
| Mirror Hall | No one controls more than five creatures of one name; the newest beyond five are sacrificed. | Skrix, Grimgut, Vex, Hollowmere, Sahrra, the Leviathan, the Fog Bell, the Kelp Shepherd, the Spawning Shoal, the Drowned Admiral |
| Living Stone | Artifacts have "{T}: Add {C}." | |
| Bloodlust | Creatures have double strike and attack each combat (Avatar of Slaughter). | the Siren Queen, Aurenne |
| Twin Flames | Damage is doubled (Furnace of Rath). | |
| Overflowing Mana | A land tapped for mana adds one more of a type it made. | |
| Deep Pockets | An extra card in each draw step and no maximum hand size (Howling Mine, Anvil of Bogardan). | |
| Quickening | Spells may be cast as though they had flash (Vedalken Orrery). | |
| One Voice | One spell per player each turn (Rule of Law). | Ozrith, Morwenna, the Drowned Archivist, the Maelstrom |
| Narrow Pass | At most two attackers and two blockers each combat (Caverns of Despair). | Skrix, Grimgut, Aurenne, Hollowmere, Sahrra, the Kelp Shepherd, the Spawning Shoal, the Drowned Admiral |
| Second Spring | Tokens and +1/+1 counters on creatures are doubled (Primal Vigor). | Sivanne, Sahrra, Skrix, the Coral Mother, the Kelp Shepherd, the Spawning Shoal |
| No Rest | Each card or token going to a graveyard flips a coin; on a loss it is exiled. | Vex, Vorthana, Hollowmere, the Siren Queen, the Drowned Archivist, the Leviathan, the Drowned Abbess, the Silt Crawler, the Drowned Admiral |
| Stone Sleep | One flip for the active player each untap step; on a loss their creatures with power 3 or more stay tapped. | Mossjaw, Korrath, the Unmaker, the Leviathan |
| Prismatic Chaos | Each round the colored symbols of the heroes' costs stand for other colors of their commander's identity. | |
| Endless Summer | One additional land each turn (Ghirapur Orrery). | |
| Open Book | Libraries are played with the top card revealed, and lands and spells may be played from the top (Future Sight). | |
| Thin Veil | Creatures entering cause no triggers (Torpor Orb). | |
| Shared Blood | Creatures are every creature type. | Vex |
| Giant's Table | Creature spells cost {2} less. | |
| Free Command | Heroes pay no commander tax (`GameRule::NoCommanderTax`). | |
| Echoing Spells | Each player's first instant or sorcery each turn is copied (Double Vision). | Ozrith, the Maelstrom |
| No Mercy | Each life gain flips a coin; on a loss no life is gained. | Seraphine, Valdric, Mossjaw |
| Haunted Ground | A nontoken creature dying gives its controller a 1/1 white flying Spirit. | Hollowmere |

## Spotlight

The boss's side spreads its pressure over the party (`mtg-engine` `spotlight.rs`; bots in `mtg-testkit` `brain/spotlight.rs`).

- Attention: damage a boss-side source deals a hero, life a hero loses to a boss-side spell or ability, and each hero permanent one removes (3, a token 1) count as pressure on that hero, over the last three rounds (one round per hero for a bigger party).
- Cap: a hero who took more than 40 % of the window's pressure (60 % with two heroes standing; 50 % against a two-hero party, `Scale::duo_cap`, `spotlight::duo_cap`), from 6 pressure on, is capped. The boss's side neither attacks a capped hero nor aims removal or player effects at them while another hero is a fair target, unless the capped hero is an overwhelming threat: a presence at least twice every other hero's (and 15 or more), or creatures whose power reaches the boss's life.
- Focus: the boss eyes the uncapped hero with the most threat less attention, ties going round the table with its turns. The table shows the eyed hero on each boss-side seat ("Eyes Ann").
- Personality (`mtg_core::personality`) sets how a boss weighs threat: Watchful the plain presence (creature power, 2 per other nonland permanent, cards in hand); Spiteful adds 2 per life the hero gained in the window; Brutish counts power twice, other permanents 1, hands not at all; Cunning counts power once, other permanents 4, cards in hand 2. Colours pick it: white, black and their pairs with green Spiteful; red, green and their pairs Brutish; blue, its pairs and colourless Cunning. It only orders the heroes; cap and overwhelming threat read the plain presence. The intro shows it ("Whom it hunts").
- Binding (`spotlight_aim.rs`): each boss-side seat's attacks and targeted spells and abilities go at the hero it eyes. It leaves that hero only when (a) the eyed hero can't be attacked or targeted, (b) another hero is an overwhelming threat or can kill the boss while the eyed hero cannot, (c) every attacker at the eyed hero would be blocked and killed with no damage through while an attack elsewhere is not futile, or (d) the attack kills another hero (not in the grace). The aim then follows the eyed order. Blocks are free. Within the aimed board bots weigh a target by worth less attention plus 6 for the eyed hero, never by low life alone.
- The log names the reason (`Event::FocusShifted`: Unreachable, Overwhelming, Deadly, Futile, Lethal): "Skrix attacks Chrisser instead of Mattias: Mattias can't be attacked"; a targeted spell or ability logs the same with its source before the cast.
- Grace: until every standing hero has finished three turns, boss-side damage and life loss leave a hero at 1 life at least.
- Lull (`spotlight::lull`, `LULL_TURNS`): before the boss's third turn its side's creatures can't attack and its schemes wait.
- Ramp-up: boss bots hold back sweepers (wipes, and damage or sacrifice to each player or creature without a target) through the boss's first three turns.
- Politics-free: the boss's side reads only the board, the spotlight and life totals.

## Commander rules in a fight

- Heroes play their Commander decks under the Commander rules: 40 life at the start of a run (carried after), the commander tax, 21 combat damage from one commander eliminates a hero.
- The boss has no commander. It takes commander damage as normal damage and never loses to 21 of it.

## Difficulty

The host picks the Heat when creating a run; the form and the run header word it as a tier:

| Heat | Tier | In plain words |
|---|---|---|
| 0 | Casual | any deck can win with some luck |
| 1 | Seasoned | needs a deck that suits the format |
| 2 | Heroic | needs a team of decks that work together and suit the format |
| 3 | Legendary | needs a tuned team, and opens the Ember Foundry |

Depth and Heat act on the boss through its innate level and relics; the party size sets its life and reinforcements (Bosses).

## Endless

A run continues below its first floor (`Run.floor`, from 1).

- Floor cleared: when a floor's final boss falls the run waits (`Status::FloorCleared`, `Run.floors_cleared`) for each hero's vote to bank the win or descend (`RunEvent::FloorVoted`, `DelveAction::FloorVote`); most votes win, a tie goes to the torch bearer. Bank ends the run in victory.
- Descent loot: a vote to descend first gives every hero the final boss's loot as after a lieutenant (`Run.descending`); the descent follows once every hero answered. Bank takes no loot.
- Descent: the next floor's ladder is drawn from the seed keyed by floor (`map::generate_floor`), avoiding the floor above's bosses while enough others are left. Heroes keep life, relics, Satchel, upgrades, banes and gold; the party regains one heart, up to 3 (`DESCENT_HEARTS`).
- Themed floors: the floor below draws another theme open to the run's generation and Heat (`Content::next_theme`), so no theme plays two floors in a row (with one open theme it stays). The floor carries its theme (`Run.floor_theme`, `Run.theme_from`): ladder, events, card pool and relic filter are that theme's; a Satchel counts each card by the first pool naming it.
- Bot allies vote once every player voted: descend while the party holds 2 hearts or more and 60 % of its life cap (`Run::bots_descend`), else bank.

## Loot

- After each lieutenant, and after a final boss the party descends from, every hero gets 50 gold (`LOOT_GOLD`), a pick of one of three relics and a pick of one of three cards in their colours (skipping the card gives 10 gold).
- The Satchel: every card a hero earns (loot, shop, an event, the Mirror Pool) goes to their Satchel (`Hero.satchel`), never into the deck. Each fight starts with the whole Satchel in the hero's command zone (`PlayerSetup::satchel`, [engine.md](engine.md), Campaign seats), cast like cards in hand; a card cast stays out for the rest of the fight. The server lays it over the chosen deck (`ChosenDeck::with_satchel`) and the recipe keeps it.
- Camps: Treasure offers a relic pick (Rare odds +20); the Shop sells three cards (35 gold), a Common relic (55) and a Rare one (90), never risky, a draught and a commander upgrade (50); an Event offers each hero a trade (Events); a Campfire offers rest, a card pick or Temper (a pick of one of three commander upgrades).
- Commander upgrades (`upgrade.rs`): a cost {1} or {2} lower (generic only), a keyword (flying, trample, vigilance, lifelink, haste, menace, first strike, deathtouch, hexproof), +1/+1 or +2/+2, an additional +1/+1 or loyalty counter on entering. `fitting` offers only what does something for that commander (read from `HeroDeck.commanders` when the deck is chosen), each once, each commander of a pair on its own. Each upgrade is an emblem in the hero's command zone at every fight ("your commander named X"), so the card never changes.

### Relics

- Relics (`content/cards.json`) are emblems a hero keeps for the run, 70 at any generation, by role: Healer 11, Removal 9, Damage 15, Support 29, and Risky 6 whose effect is symmetrical and helps the boss too (red spells {2} less, an extra draw for all, creatures +2/+0). Each runs on engine abilities and none takes life from the party. A relic joins at a generation (`CustomCard::since`) and a replaced one names its last (`CustomCard::until`: the Maelstrom Crown up to generation 15 left the cards it passed in exile; `maelstrom_crown_cascade` from 16 is a real cascade).
- Rarity (`CustomCard::rarity`): Common 35, Rare 24, Mythic 11; stronger tiers of one effect sit higher (Ruby Focus, Common: red spells {1} less; Ruby Prism, Rare: {R} less). Risky relics are Rare. Mythics define a run (the Maelstrom Crown: instants have cascade; cascade for sorceries or big creatures, doubled tokens or counters, drains, an extra draw, a creature from the graveyard each turn, anthems).
- Offers: each slot of a loot pick is Rare by chance (`RARE_ODDS`: 15, 25, 35, 45 % after the first to fourth boss), else Common; a Mythic comes only from an event's trade and the first slot of the loot after the last lieutenant. A slot whose rarity has nothing usable takes the tier below (`relics::draw`). A relic can drop again; copies stack.
- Usefulness: an offer holds only relics the hero's deck can use. A relic lists what it cares about (`CustomCard::wants`: a colour's spells, a type or subtype, token makers, +1/+1 counters, the graveyard, a creature commander); one that wants nothing fits every deck. The deck's makeup (`HeroDeck.makeup`, `relics.rs`) counts commanders and library by those marks when the deck is chosen, plus the Satchel's pool cards (`Theme.pool`, `Theme.pool_types`). A relic is usable with at least 8 cards of what it wants (the Maelstrom Crown: 8 instants), or a creature commander. A pick never pads with unusable relics; with none usable it falls back to every relic left. Bots take the same offers.
- Risky relics come only from loot and treasure; taking one is a party vote (Party votes).

## Events

- An event (`content/<theme>.json`) is a story and options; each hero answers for themselves and only their own gold, life, relics, cards and commander change. A party event (`EventSpec::party`: the Collapsed Tunnel, the Whispering Current, the Runaway Ore Cart, the Fairy Ring) is a party vote and every hero takes the chosen option.
- An option is a list of outcomes, all known in advance. Rewards: `Gold`, `Life`, `RelicOf` (a pick of three of that rarity), `CardPick`, `Duplicate` (the Mirror Pool: a copy of a nonland deck or Satchel card joins the Satchel; `DelveView.mirror` lists the cards). Costs: negative `Gold` and `Life`, `MaxLife` (moves the life cap for the run, `Hero.life_cap`), `LoseCard` (`Offer::Discard`: a Satchel card, or one deck copy for the run, `Hero.lost`, removed from every fight by `ChosenDeck::without`), `LoseRelic` (`Offer::Surrender`) and `Bane` (the first commander costs {N} more or gets −N/−N for the run, as an emblem). Follow-ups cannot be skipped. Older runs keep their gambles (`Gamble`) and one-relic picks (`Relic`).
- A reward grows with its cost: a Common relic costs a little life or a card, a Rare one 12 to 15 life, a 5 cap cut or a relic, a Mythic a 10 cap cut, or a 5 cut with a bane or a relic. Every event keeps a free option with a small reward.
- Words come from the data: `Outcome::words`, `EventOption::summary` ("−8 life, +40 gold") and its `cost` and `reward`; a content test checks every option has a summary and no label states an amount.
- A sure cost is a need (`EventOption::needs`): that much gold, more than that life, a cap of at least `MIN_LIFE_CAP` (20) after a cut, a relic to give up, a (creature) commander to weaken. The server refuses an unmet need (`Run::accepts`, `Hero::lacks`).
- Bots weigh each option they can take (a Common relic 8, a Rare 15, a Mythic 28, a card 6, gold by fifths; life and cap cuts double when hurt, a relic given up 12, a bane 8 to 10), never naming a deck card they cannot see; they give up their least rare relic and newest Satchel card.
- Each answer is a `Resolved` in `Run.results` and a chronicle line; a camp's results stay until its next fight is won or the next camp opens.

## Party votes

- Two choices belong to the party (`run/ballot.rs`, `Run.ballot`): a hero taking a risky relic (Take it or Refuse it, the asker's vote cast to take) and a party event's option. One vote is open at a time; the asker answers nothing else meanwhile.
- Every hero votes or abstains (`RunEvent::Balloted`, `DelveAction::Ballot`); a later vote replaces an earlier one. An event option is shut while any hero lacks its need (`Ballot.shut`).
- The vote closes when all voted or its clock runs out (`RunEvent::BallotClosed`): 120 s under Relaxed, 45 under Quick, none under Off (`Ballot::seconds`); the server keeps the clock in memory and sets a fresh one after a restart (`DelveView.ballot_seconds`).
- Most votes win. A tie goes to the safe choice when tied (refusing; the event's first option with no need), else the torch bearer's vote, else the first tied choice (`Ballot::tally`).
- A taken relic goes to the asker; a refused one leaves their offer. A party event's option is every hero's answer; follow-ups are each hero's own.
- The chronicle names each vote, the abstentions and the result with its count ("The party refuses the risky relic Ember Crown for Ana (1 for, 2 against, on a tie).").
- Bot allies vote at once: take a risky relic only when their own deck can use it (`relics::usable`); at a party event the open option worth most to them (`worth`).
- The web shows the vote above the room's offers on every hero's page (`BallotPanel`).

## Run state

- A run is the fold of its events (`run.rs`): `Content`, `Joined`, `Left`, `DeckChosen`, `Timers`, `Started`, `Voted`, `FightCreated`, `FightEnded`, `Picked`, `FloorVoted`, `Balloted`, `BallotClosed`, `Abandoned`. The ladder is regenerated from the seed, never stored.
- Decks are chosen once, in the lobby; afterwards only rewards change them. A fight's game lobby refuses a deck change (409 `deck_fixed`). A hero whose deck no longer plays holds the fight (`deck_problems`) and alone may choose another.
- A run unchanged for `STALE_DAYS` (7) with no live fight is abandoned when the list is read; the party's list leaves abandoned runs out. A run that ends ends its fight's table like a retreat; at boot the server ends every fight whose run no longer waits for it.
- Every random draw comes from the seed keyed by room, hero and purpose (`rng.rs`), so a reload never rerolls.
- Camp votes: the room with the most votes wins, a tie goes to the torch bearer (a role that moves on with every cleared room). Bot allies vote with the majority once the players did and answer offers by `Run::bot_moves`: the first relic and card; at a campfire rest when hurt, else Temper with the upgrade worth a card pick or more (`Upgrade::worth`); at the shop the relic or upgrade worth most that their gold buys; the newest Satchel card at the Mirror Pool. Ties go to the first offered.

### Content generations

A new run stores the content generation it is made with (`RunEvent::Content`, `CONTENT`, currently 24); a rule joins at a generation (`*_FROM` constants) and a stored run replays under its own. Content (relics, events, bosses) joins with `since` and leaves with `until`.

| From | Constant | Change |
|---|---|---|
| 2 | `FILTER_FROM` | larger relic pool; offers hold only usable relics |
| 3 | `RARITY_FROM` | rarity-driven offers and prices; trade events in place of gambles |
| 4 | `LADDER_FROM` | three lieutenants then a final boss (older runs: every lieutenant) |
| 5 | `ENDLESS_FROM` | Endless floors |
| 7 | `DESCENT_LOOT_FROM` | loot before a descent |
| 8 | `RELICS_AGAIN_FROM` | a relic can drop again; the Drowned Spire |
| 9 | `THEMES_FROM` | each descent changes theme |
| 10 | `SPIRE_GROWN_FROM` | the Spire's full roster |
| 11 | `FOUNDRY_FROM` | the Ember Foundry (Heat 3) |
| 12 | `BOSS_SCALE_FROM` | boss relics by `(depth + Heat + 1) / 2`; Reinforcements |
| 13 | `THEME_SUPPLIES_FROM` | theme Supplies (the Foundry) |
| 14 | `REINFORCEMENTS_FADE_FROM` | no Reinforcements at six relics |
| 15 | `THEME_RELICS_FROM` | theme relic cap (the Warrens: 3) |
| 16 | `CROWN_CASCADE_FROM` | the Maelstrom Crown is a real cascade |
| 17 | `THEME_REINFORCEMENTS_FROM` | theme Reinforcements cap (the Warrens: 1) |
| 18 | `GLOAMWOOD_FROM` | the Gloamwood |
| 19 | `PARTY_SCALE_FROM` | heroes after the third bring Warbands |
| 20 | `PERSONALITY_FROM` | boss personalities (older plans: Watchful) |
| 21 | `PARTY_VOTES_FROM` | party votes on risky relics and party events |
| 22 | `WARBANDS_GROWN_FROM` | more Warbands for four to six heroes |
| 23 | `DUO_SPREAD_FROM` | the two-hero spotlight cap; the Warrens eased against two |
| 24 | `DUO_SUPPLIES_FROM` | theme Supplies from three heroes, as Warbands (the Foundry against two: none) |

## Interface

- The run page reads as a descent: a header with the party's life, hearts, Heat, floor and seed, each hero's Satchel, upgrades, banes and cut life cap; the floor's ladder from first boss to final, each room cleared, current, next or locked; the camp votes.
- A cleared floor shows bank or descend with each ballot and what a descent changes (`DescendPanel`); a descent into another theme shows a notice until its first room is cleared (`DescentNotice`).
- Each camp is a scene (loot, shop, campfire, event, the Mirror Pool, a card or relic to give up); a risky relic is marked Dangerous; every relic and card shows its rarity by colour and word. An event shows each option's cost and reward first and a "What happened" panel after.
- The page takes the floor's theme (`DelveView.theme`, `story`; `data-delve-theme` with the `--delve-<theme>` and `--delve-<theme>-stone` colours over the Warrens' ones).
- A fight opens with the boss intro in place of the game's lobby: the boss's abilities in full, the party's decks and carried life, Ready to fight, and for the host Retreat (confirmed first). At the game's end the final table stays under the result (`FightEnd`) until "Continue to the run" or a 60 s countdown that "Stay" stops.
- The Fight log lists each fight whose game ended or lost its table (`Run.fights`), newest first, each linking to its replay (`/replay/$gameId`).
- At the table the boss sits on top and the party at the bottom (boss mode). Implementation: [web.md](web.md), Delves.

## Leaderboard

- `GET /api/delves/leaderboard` folds every run past its lobby, abandoned ones included, into one board per starting Heat, the greatest first.
- Depth (`Run::depth`): floors whose final boss fell, then bosses beaten on the floor below. Deeper runs rank first; a tie goes to the run that last changed earlier, then by name.
- Each signed-in player stands once per board with their deepest run: name, depth, commanders, party size with bot allies and the day it last changed, and the deck's origin (`DeckOrigin`: a precon with its name, a built-in deck, or their own). A run with no boss beaten, and a bot ally, never stand; a board lists at most `BOARD_LIMIT` (20).

## Content

- Custom cards are not on Scryfall: id, name, type line, rules text, art key, role and price, and abilities in the card DSL; the engine plays each as an emblem and the web draws them from `GET /api/delves/content`. Kinds: relics, the haunt, innates, phases, encounter modifiers, reinforcements.
- Files: `cards.json` (relics, the haunt, reinforcements), `encounters.json` and `modifiers.json` (modifiers), `rework_*.json` (innates and phases), `<theme>.json` (bosses, events, reward pool), `decks/` (the bosses' precons).
- Content tests check that every satchel and reward card plays automatically in the corpus, every boss names a 100-card deck file, a five-level innate, two phases and four satchel cards, every custom card keeps all its abilities, and each boss plays a real fight at level V under the loop detector.

## Tuning

- `cargo run --release -p mtg-campaign --example delve_sim -- fights <games> <heroes> <level> [first seed] [threads] [heat] [depth] [modifier]` plays each boss in turn against a fresh party of bot heroes on the four fixture Commander decks (with commander upgrades unless `DELVE_SIM_NO_UPGRADES`); `runs` plays whole runs. Games are seeded and played by paced bots ([bots.md](bots.md), Approach), so a result replays and a fight costs what a live table would (about a minute for six rounds). The modifier is `rolled` (default), `none` or an id.
- Knobs: `DELVE_SIM_UNPACED` (untimed counts), `DELVE_SIM_TIMED` (the clock), `DELVE_SIM_PROFILE` (seconds per seat and decision kind), `DELVE_SIM_DROP` and `DELVE_SIM_ADD` (modifier, relics, reinforcements or phases by id), `DELVE_SIM_RELICS` (at most that many), `DELVE_SIM_LIFE` (percent), `DELVE_SIM_DUO_CAP`, `DELVE_SIM_HAND`, `DELVE_SIM_LEVEL`, `DELVE_SIM_EVENTS` (per-fight plan, phases, combats and plays), `DELVE_SIM_IDLE_SPIRITS`, `DELVE_SIM_CONTENT` (generation), `DELVE_SIM_THEME` (default the Warrens), `DELVE_SIM_BOSSES` (ids), `DELVE_SIM_SEEDS` (a line per fight with each hero's pressure and first falls).
- Output: one `key=value` line per boss, then `boss=all` and a spotlight line, and a `missing` line for deck cards the corpus lacks (played as Wastes): wins, median end round, the share reaching Phase 1 (`p1`) and Phase 2 (`p2`), `ended=<round>:<share>`, turns and minutes (0.6 per hero turn, 0.5 per boss turn). The spotlight line gives the most pressed hero's mean share.
- Targets: the median fight ends in rounds 9 to 13, so most fights see Phase 1 and about a third Phase 2; Hard heroes at Heat 1 win each fight from the second boss in 50 to 60 % and a whole run in 20 to 35 %; no hero takes more than 40 % of the pressure with three or more heroes (60 % with two).
- Measured at the current generation, Hard heroes, Heat 1, depth 1, 30 fights a cell (`fights 30 <heroes> hard 1 4 1 1`; win rate, median end round, Phase 1, Phase 2, most pressed hero's share):

| Theme | 1 hero | 2 heroes | 3 heroes | 4 heroes | 5 heroes | 6 heroes |
|---|---|---|---|---|---|---|
| Warrens | 47 %, 7, 30 %, 0 % | 60 %, 8, 40 %, 13 %, 66 % | 57 %, 9, 53 %, 10 %, 48 % | 60 %, 9, 53 %, 10 %, 46 % | 53 %, 8, 43 %, 13 %, 43 % | 57 %, 8, 50 %, 7 %, 46 % |
| Drowned Spire | 60 %, 9, 57 %, 3 % | 53 %, 9, 63 %, 13 %, 61 % | | 67 %, 11, 73 %, 13 %, 43 % | | |
| Ember Foundry | 67 %, 8, 43 %, 7 % | 57 %, 9, 57 %, 17 %, 62 % | 53 %, 9, 67 %, 7 %, 45 % | | | |
| Gloamwood | 67 %, 9, 53 %, 0 % | 60 %, 9, 57 %, 20 %, 63 % | 57 %, 9, 63 %, 7 %, 47 % | 63 %, 10, 67 %, 7 %, 44 % | | |

- Levers found: the boss's additional land is the strongest lever for small parties (Supplies in place of Reinforcements move two heroes by about 20 points; dropping the Foundry's Supplies against two moves it from 37 to 57 %, while against three they are worth 30 points and come as a Warband, 45 to 58 % over 60 fights); beyond three heroes more draws stop paying (the boss empties its library), so the party grows the boss's offence instead (Warbands); deep runs are set by the boss's relics. The most pressed of two heroes takes 60 to 66 % at every cap tried, since pressure comes in a few large blows. A cell of four to six heroes takes two to seven hours on four threads.
