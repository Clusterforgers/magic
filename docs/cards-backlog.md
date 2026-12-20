# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Generality

- [ ] (gn1b2) Reader atoms and writers for the general amounts (`BasePower`, `Distinct` colors, `CommanderColors`, `TriggeringTargets`, `Tally`, `TurnNumber`, `StartingPlayer`) and damage prevented this way (War Room, Kutzil, Idol of Oblivion); `compile/read/amounts.rs`, `facts.rs`
- [ ] (gn1e2) Mana abilities still `Ability.ManaAbility.Other`: an amount that depends on the chosen colour (Nykthos, Shrine to Nyx: devotion to that colour), effects before the mana beyond a counter on the source, a granted mana ability (Urza's Saga), and a mana-free cost without {T}; `mana_shape` in `mtg-cards/src/assemble.rs`, `mana_ability.rs`
- [ ] (gn1i) Zone statics: `Static.affected` on the stack, hand, graveyard or exile for cast keywords, `uses` for "the next spell" and `Shield.uses` for "the next time"; frees about 11 ledger cards (Imoti, Lier, Archway of Innovation, Words of Worship); `ability.rs`, `effect.rs`, engine casting
- [ ] (gn1jc) Counted trigger conditions left: a token you created as `TokenCreated` in the translator (Bennie Bracks reads "entered"), a died subtype with no creature type (Phyrexian), sums and choices of tallies ("both a creature and a noncreature spell", "attacked with a Hero or a Hero entered"), attackers counted this combat, "all X are Y" (Quicksilver Fountain), and the same wordings in statics and activation conditions once the writers beside them read back whole; `compile/read/gn1ja_counts.rs`
- [ ] (gn1qa2) Combat rules still unwritten: scried or surveilled (Surveillance Phantasm), the Ring-bearer (Frodo), and Pilot tokens "This token crews Vehicles as though its power were 2 greater" inside a token's abilities (Shorikai, Reckoner Bankbuster, Prodigy's Prototype, Born to Drive); `compile/read/gn1q_combat.rs`
- [ ] (gn1qb2) Cast permissions still unwritten: a `rather` discard of a card sharing a color with the spell (Dream Halls: `This` in the cost's filter is the spell, engine test first), `additional` and `spend_as` permissions, a free cast "from exile" that opens no zone (Charred Foyer, Tlincalli Hunter), "noncreature or Robot spell" (Vision, Spectral Synthezoid), the emblem's "permanent spells" (Wrenn and Realmbreaker, whose other abilities are unwritten too); `compile/read/gn1q_cast.rs`
- [ ] (gn1qc) Entering copies and counts still unwritten: a name set to the card's (Chameleon, Sakashima), mana value up to the mana spent (Mockingbird), granted triggers in the exceptions (Callidus Assassin, Pirated Copy), a count under a condition (Apocalypse Hydra), the greatest power among two zones (Ambitious Dragonborn), `TriggerAgain` with a cause or a condition (Cloud, Wayta); `compile/read/gn1q_enters.rs`, `gn1q_rules.rs`
- [ ] (gn1jf2) Conditional steps left: two conditions in one sentence ("becomes saddled if it's a Mount and becomes an artifact creature if it's a Vehicle": Alacrian Armory, Aurelia, Forge of Heroes), a trailing condition after a composed head past the wording cap (Teyo), "choose target ... If it's tapped, ... Otherwise, ..." (Shackle Slinger) and an "instead" with an unpreventable rider (Lightning Surge); `compile/read/gn1jb_steps.rs`
- [ ] (gn1jg2) Composition left: an activation window with a source and a target named together ("Activate only during your turn, before attackers are declared": Coastal Wizard) and the `Static`, `Rule` and `AdditionalCost` combinations (Sylvan Library, Vanquisher's Banner, Emry); `compile/read/gn1j_compose.rs`
- [ ] (dr2) Predators' Hour (`differs`) and Rikku, Resourceful Guardian (its untrusted draft read back as other text and went) read back as printed under the pe1 and zm1 writers; Rikku gets a whole draft again
- [ ] (dr1) Three drafts the batch writers word differently from the print read back as printed: Electrostatic Bolt (`differs`; "instead" for one target under a count comparison), Lamplight Phoenix ("you may exile it and collect evidence 4", r2f) and Musician ("If it doesn't have … it gains that ability"); the last two get whole drafts again
- [ ] (gn1js3) The 40 drafts gn1js marked `differs` read back as printed again (22 of them were Read): the "Solved —" ability word of the Case cards, "If you sacrifice an Island this way" (Serendib Djinn), and the other wordings of that list (Andúril, Figure of Destiny, Pelt Collector, Unbreakable Formation, Treasure Map, Wedding Announcement)
- [ ] (gn1js2) Conditions inside effects still unwritten: counts compared or even ("the number of permanents is even": Chaos Lord), shared colors (Jaded Response), damage and mana this turn (Grisly Sigil, Berg Strider), tallies (Howl of the Horde, Dream Thief), dice results (Farideh), a controller's poison counters (Bring the Ending), the cards a step of no known verb named (Kaya, Orzhov Usurper); Shilgengar ("If you sacrificed an Angel this way, ... instead") and Iron Man Armor (its animation) need drafts again once written, Contractual Safeguard "choose a kind of counter"; `compile/read/gn1js_objects.rs`
- [ ] (zm1a) Triggers of a card outside the battlefield whose drafts work from the battlefield never trigger and stay unwritten: "When a spell or ability an opponent controls causes you to discard this card" (Ajani's Last Stand, Guerrilla Tactics, Gorilla Tactics, Metrognome, Mangara's Blessing, Quagnoth, Sand Golem), Narcomoeba, Golgari Brownscale, Purity; a cast trigger of the card itself with a quality ("When you cast this spell, if it was kicked": Sowing Mycospawn, Banish into Fable) works only from the stack, which `cast_itself` gives `[This]` alone; translator `from`, `mtg-engine/src/ability_reader.rs`
- [ ] (zm1b) Event and move wordings still unwritten: event selectors (base power, power equal to toughness, dealt damage this turn by, the greatest power, modified, "noncreature or Otter", "white or blue instant or sorcery", "mana value 4, 5, or 6", "doesn't share a creature type"), "their graveyard" of a spell's caster (Dragonlord Kolaghan), "this creature or another creature is returned to your hand" (Stormfront Riders), "enters or becomes the target of an Aura spell" (Brine Comber), Aang's "without dying" without the command zone, new drafts for Joyful Stormsculptor ("and each battle they protect") and Spinerock Tyrant ("those spells gain wither"), and about 90 Move drafts whose targets or cards no writer words; `compile/read/zm1_events.rs`, `zm1_moves.rs`
- [ ] (ef1) Statics that set colors, delayed triggers, shields for the turn, counts a condition picks and cards returned with counters write as printed; `compile/read/render/oracle_only/ef1_*.rs`
- [ ] (gn1jh) Hand picks left: "If an instant card or a card with flash is exiled this way, they lose 1 life. Otherwise, you lose 1 life." after the pick (Check for Traps), and Null Summoner's draft lacks its reveal step; `compile/read/l292_hand_reads.rs`
- [ ] (gn1jd) Nine Forge drafts the composition words differently from the print stay `differs` (a player reads them): "each creature that had a +1/+1 counter put on it this way" (Fangs of Kalonia, Rise and Shine), "that's still a land" (Nissa), "choose target ... If you do" against a reflexive trigger (Vengeful Villagers), Saga chapter names (Summon: Shiva), a die roll among the steps (Hammer Helper) and the `t20e` payments (Ichorid, Naga Fleshcrafter, Ugin's Binding); `compile/read/gn1j_compose.rs`, `t20e_payments.rs`
- [ ] (gn1lb) Activated-ability modifiers left: a `CostModifier` with `change: Instead(cost)` (Forge `static:AlternativeCost`), the reductions no writer words ("if it targets two creatures you control", Wayta; "{4}{B} less", Kami of Jealous Thirst; "for each +1/+1 counter on creatures you control", Deepwood Denizen), any-player abilities held by their effects (Land's Edge, Tidal Control, Wishmonger) and Power-up drafts held by their effects (Captain Marvel, Quicksilver, White Tiger, Viv Vision; marked `differs`); `ability.rs`, `compile/read/c11a_ability_less.rs`
- [ ] (gn1mb) Activation conditions still unwritten: "it's not your turn" (Ghost Town), scried or surveilled this turn, the city's blessing, more cards in hand than each opponent, life above the starting total, permanent types among cards in your graveyard, "blocked or was blocked by a blue creature", controlled continuously since your most recent turn, enchanted land untapped (Urban Retreat), and a draft whose body reads back as other text once its condition writes (Surge Engine, marked `differs`); `compile/read/activations.rs`, `gn1m_facts.rs`
- [ ] (gn1la) A permanent that returns to the battlefield with its card types set ("it's an enchantment", Enduring Vitality); `Destination::Battlefield`
- [ ] (gn1cta) Static conditions no writer words yet, which the blame names as the modification: an opponent with eight or more cards in their graveyard, the most common color among all permanents, five or more mana values or four card types among cards in your graveyard, more cards in hand than each opponent, "it's blocking or blocked by"; `compile/read/statics.rs`, `conditional.rs`
- [ ] (gn1ctb) Granted abilities whose own ability has no writer: `Unattach` costs (Blinding Powder, Heartseeker, Razor Boomerang, Shuriken, Trusty Boomerang), the Background trigger "attacks a player, if no opponent has more life than that player", a quoted static with "where X" (Criminal Past) or a condition on the bearer (Rune of Might, Honored Hierarch); `compile/read/gn1ct_grants.rs`
- [ ] (gn1ctc) Counted sizes of continuous effects: "power and toughness are each equal to" a chosen player's count, exiled cards or half a life total, "base power becomes equal to" a count (Arni Brokenbrow, PuPu UFO, Wall of Tombstones), "where X is" the mana spent, life lost this turn or your speed, "for every seven Foods"; `compile/read/defining.rs`, `amounts.rs`
- [ ] (gn1ctd) Effects that change several characteristics in one sentence: control (Donate, Harmless Offering, Bazaar Trader, Evangelize, Mass Manipulation, Charisma), animations with types, colors, size and keywords (Allosaurus Shepherd, Nissa, Wrath of Oko, Enter the Avatar State), a type added after a return ("It's a Phyrexian in addition to its other types": Portal to Phyrexia, Chainer, Honor the Past), the anaphor of the event ("that Sliver gets", Spined Sliver, She-Hulk); `compile/read/render.rs` (`pump`), `becomes.rs`
- [ ] (gn1cte) Wordings the Forge drafts marked Differs by gn1ct need: "your choice of a +1/+1, first strike, or trample counter" (Assaultron Dominator), "becomes a copy of another target creature you control, except it has this ability" (Aurora Shifter), "If evidence was collected" (Behind the Mask), changes in the printed order ("gains flying and has base toughness 1", Chariot of the Sun; "has base power 1 or base toughness 1", Vhati il-Dal), conditions said of the cast ("If you cast this spell during your main phase", "five or more mana was spent to cast that spell"), gain "This creature can't block." (Incite Hysteria), "Choose target creature." (Malakir Rebirth), "Otherwise, you become the monarch" (Regal Sliver), "Creatures without defender can't block this creature" (Sabertooth Alley Cat); `crates/mtg-cli/drafts/meta`
- [ ] (p170d) Contraption wordings left: 21 crank effects no reader knows, "this creature assembles", "assemble X Contraptions", "reassembles target Contraption" (Suspicious Nanny), moving the CRANK! counter (Clock of DOOOOOOOOOOOOM!); `compile/read/p170c_contraptions.rs`

## Forge coverage

Ordered by scripts freed per piece (`mtg-cli translate-forge`, `forge-check`). `gn1jb` and `gn1jc` are writer items beside this list; a new decision comes with its web prompt in the same piece.

- [ ] (ep21b) A variable number of flips with the wins counted after them (Yusri); repeats whose loop state is a stored count (`StoreSVar`: Delina, Mana Clash, Fiery Gambit), another player deciding to go on (Game of Chaos), a choice before the first pass (Dance with Calamity) and Tainted Pact
- [ ] (r5513a) An uncalled flip ("if it comes up heads") has no winner or loser: `CoinFlipped` marks it, so `CoinFlipWon` and `Did LostCoinFlip` skip it
- [ ] (ep21c) Forge `RaiseCost` of mana abilities (`ValidSpell$ Activated.ManaAbility | Cost$ PayLife<1>`: Thran Portal) onto `CostModifier.activating` Mana; `translate/statics.rs`
- [ ] (fg5eb) Token halving (Halving Season: `ReplaceBy::Half` over `TokenCreation`); `translate/replacements_token.rs`, `replace.rs`
- [ ] (fg5ec) `FirstTime$` on batches of a card kind: `DiscardedAll` with `ValidCard` (Veronica, Dissident Scribe) and `ChangesZoneAll` (Crawling Sensation); `translate/triggers_batch.rs`, `triggers_more.rs`
- [ ] (gn1p) `RemoveCountersAmong` lets the payer distribute the removed counters instead of taking them in play order (a new decision with web support); `mtg-engine/src/parts/among.rs`
- [ ] (fe1s) Actions of `Did` that need an event first (`Voted`, `Sought`, `AbilityResolved`, `Stationed`, `Trained`, `GameStarted`) with web support, and the reader and writer wordings of `Did`; `detect/did.rs`
- [ ] (ep26a) Changes of targets with a condition on the old target (Meddle, Quicksilver Dragon: "only one target and that target is a creature"); `replace.rs`, `resolve/prim/retarget.rs`
- [ ] (ep27a) Engine families of the API notes (`ep27-families.tsv`) still open: boast, exhaust and ninjutsu as mana spending restrictions (an exhaust marker distinct from "Activate only once"); a random look at one card of a hand (Urza's Bauble); conditional flash that checks the spell (its X, targets or teamwork); `replace.rs`, `parts/`, `activation_kind.rs`
- [ ] (ep28a) History and duration families: Forge `Effect | EffectOwner$` until that player's next turn (Sphinx's Decree), previous-turn object tallies, target players of other facts (the Oaths), Forge `UntilYourNextUpkeep` (now `UntilYourNextTurn`), entering with variable or several counter kinds; `effects.rs`, `turn_summary.rs`, `translate/valid.rs`
- [ ] (ep30a) Open families: a damage shield whose prevented damage is dealt elsewhere (Channel Harm, Refraction Trap), life from a source of a colour (Shadowbane), a remembered player (Army of One), two repeatable costs counted apart (Primitive Justice), counters moved between two targets (Bioshift); `replacements_damage.rs`, `effects_verbs.rs`
- [ ] (ep31a) Copy and predicate leftovers: an ability copy from a colorless or emblem source (Abstruse Archaic), a named token attached on entering (Domesticated Mammoth), `ChooseOnlyOne`/`CantCopy` (Gogo), `hasAbility Activated`, `firstTurnControlled`, `attackedLastTurn`, `SharesCMCWith`; `translate/filter.rs`, `translate/effects_*.rs`
- [ ] (ep26b) A mana ability whose amount reads the exiled creature (Food Chain: one way per creature the cost may take); `parts/`, `mana_ability.rs`
- [ ] (gn1ha) Combat and lock leftovers: Forge `CantHaveKeyword$`/`RemoveKeywords$` of `AnimateAll` onto `LockKeyword`, `MaxBlockers`/`MinBlockers` with `MustBeBlocked`, `IgnoreShroud`, statics in an `Effect` SVar, ward under `IgnoreHexproof`; `translate/statics_rules.rs`
- [ ] (fe1q) Keyword macro that waits for another node: Double team (a conjured duplicate: `fe1j`); `macros.rs`, `compile/keywords.rs`
- [ ] (fe1h) `Duration::Perpetual`: a modification that follows the card across zones (Alchemy), and clearing it; frees 158 scripts (Begin Anew, Cottontail Caretaker, Ethereal Grasp); `modify.rs`, engine card identity and `layers.rs`
- [ ] (fe1j) `Heist` and intensity (`Starting intensity`, `Intensify`, `Amount::Intensity`) beside the existing `Effect::Conjure`; frees scripts with spellbook cards (Argothian Uprooting, Bladehold Cleaver); `effect.rs`, `resolve/prim/`, web spellbook prompt
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
- [ ] (fe1v) `Effect::RemoveDamage` with an amount (`DamageRemoved` carries the amount); frees the remaining `fe1n` scripts; `resolve/prim/fe1n_damage.rs`
- [ ] (fe1mg) Craft: materials beyond one type with a count (several kinds, "four or more") and the back faces that read the cards exiled with the card (`ExiledWith`, shared keywords); `keywords/craft.rs`, `parts/exile.rs`
- [ ] (fe1mh) Assist: an assisted payment can be backed out of with the helper's mana returned; `announce/assist.rs`
- [ ] (fe1mf) `AltCast.then`: the abilities of a way carried on the node and gated by `CastWith` by the engine (a new `AbilitySource`), so a table row holds its riders; and `Effect::CastFromZone { way }` for the table ways
- [ ] (fe1kb) Flash at a price, the cost in the announcement that is left; `keyword.rs`, `announce/price.rs`
- [ ] (fe1oa) `Waterbend` in an optional additional cost and in ward of a spell: the helpers are offered for activated abilities and required additional costs only; `cost.rs`, engine `price.rs`, `announce/total.rs`
- [ ] (fe2) Split the rest of the Forge matrix into pieces (`orch/forge-matrix/matrix.tsv`): `MayLook`, `GainAbilitiesOf`, `AssignAsUnblocked` (184 scripts), planar deck (176), Vanguard (106), Archenemy (102), stickers (88), contraptions (66), the Ring (54), mana conversion (52), conspiracies (50), speed (49), and smaller families

## Costs, casting and mana

- [ ] (g2e) The mode prompt offers a mode with X in its target filter only when some payable X has its targets, so choosing a mode never backs the cast out
- [ ] (g5c) Convoke and delve picks are public to every seat in the protocol projection, with a hidden-information test
- [ ] (g6d) Cost parts other than mana for multikicker, suspend, overload and foretell; frees about 5 cards (Arrogant Poet, Owlin Shieldmage, Skullmane Baku)
- [ ] (r6003c) Names beyond one chosen as the permanent enters: a land name chosen by a trigger (Petrified Hamlet)
- [ ] (c1j) A mana ability that takes permanents and is used more than once in a payment may take its own source with its last use (Skirk Prospector)
- [ ] (c1k) The triggered mana abilities of a nonland permanent and with a condition (Kinnan, Bonder Prodigy)
- [ ] (c1l) Mana abilities still unread: Domain counts, X mana by a where clause, counted sacrifices, mana not for generic costs (Springjack Pasture)
- [ ] (r2f) Cost wordings still unread: "another creature or an artifact" as another creature or any artifact (`OneOf`; it reads as `AnyOf` with `Other` today, which differs only when the source is an artifact), `Pay.ExileSelf`, "an artifact or token" without the second article (Ice Cream Kitty), "Discard a Mountain card or a red card" (Chandra's Regulator), a creature named by another card (Bubbling Cauldron); `compile/read/r2e_costs.rs`
- [ ] (r1va) Reductions of other activated abilities: "abilities of Foods", "the first activated ability each turn"; frees about 12 cards (Sam, Loyal Attendant, Tezzeret, Betrayer of Flesh)
- [ ] (r1vb) Reductions granted for later spells: counts of opponents attacked or energy paid, the first face-down or X spell; frees about 12 cards (Kaza, Roil Chaser, Kadena)
- [ ] (c14a) The rest of the top coverage blockers: Multiclass Baldric, six spell lines and rules for the 61 other prepare cards; frees about 70 cards (Ponder)

## Faces and copies

- [ ] (n1d6) The day and night wordings left; frees about 10 corpus cards (Celestus Sanctifier, Angel of Eternal Dawn)
- [ ] (n2b) Face-down remaining: face-up and face-down predicates, turn-up conditions, morph costs beyond mana; frees about 14 cards (Write into Being, Whisperwood Elemental, Fathom Seer)
- [ ] (ep33a) Open families: a secretly chosen player, "you choose how each player votes", face-down permanents with set characteristics (a Forest land), "whenever you give a gift", spend on face-down creature spells, morphing up, equip, kicked spells and cumulative upkeep, and writers for the exile-memory drafts (Cemetery Protector, Wormfang Crab)
- [ ] (o2fa) "When you next cast" left: inside "If you do," a chapter with an ability word or a mana ability, "an additional time", a spell or ability, and effects other than a copy (counters, sunburst, rebound) (Magus Lucea Kane)
- [ ] (o2fb) Copy exceptions that set a name or depend on the copy (Sakashima, Lazav); frees about 9 cards
- [ ] (o2fc) Token copies that attack a player ("for each opponent, create a token copy that attacks that opponent") and storm riders (Skull Storm's "each opponent who can't loses half their life"); frees about 10 cards (Skull Storm, The Scarab God)
- [ ] (o2fd) Populate X times and populate for each (Full Flowering)
- [ ] (o1d) A copy-granted static reads its trigger from the copy that left in the same batch

## Keywords and cast ways

- [ ] (c2g) Keywords given to spells beyond convoke, improvise and delve, and keywords with a cost given to cards in a hand or graveyard; frees about 20 cards (Ghost Ark, Past in Flames)
- [ ] (c2d) The cards that print scavenge, transmute, awaken, gravestorm or sunburst and wait on another wording; frees about 15 cards (Brainspoil, Dodgy Jalopy)
- [ ] (r2da-c-k) A delayed trigger reads the targets of the resolution that set it up by last known information: "at the beginning of your next main phase, you may add an amount of {C} equal to that spell's mana value" after a won clash (Scattering Stroke)
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (r2da-c-e5) The initiative cards: "add {C}{C} instead" if you have the initiative (Sarevok's Tome), Seasoned Dungeoneer's attack trigger, From the Catacombs
- [ ] (r2da-c-e3) The player view of the dungeon and room
- [ ] (c3d) The monarch cards still held back: "can't attack you", "the monarch controls", stun counters after a group's damage, a delayed attack on the monarch (Regal Sliver)
- [ ] (c3b) Time counters on suspended cards and permanents, in the views of exiled cards too, and the blessing badge on the table
- [ ] (c4e) Cards that read the crew record and crew events and wait on a wording (Smogbelcher Chariot)
- [ ] (c5e) The rest of the cipher and hideaway cards; frees about 6 cards (Shelldock Isle)
- [ ] (c6d-c) Devour X, devoured kinds and conditions: Hellkite Hatchling, Kresh; none of them is in a precon
- [ ] (c6d-g) A phase-out and an exile from the battlefield in one batch trigger The War Doctor once instead of once each
- [ ] (c6d-d) Gift "instead" spells left (Wildfire Howl, Dewdrop Cure, Into the Flood Maw) and entered-under-your-control-this-turn conditions (Zimone)
- [ ] (r2de-c) Cast permissions left: spells chosen from a graveyard and cast free (Dire Fleet Daredevil)
- [ ] (r2r) Alternative costs left: energy instead of mana, a paid madness cost as a condition (Xander's Pact)
- [ ] (r1aug) Extra turns and phases: its restrictions, attacks alone, combats with chosen attackers, extra-turn costs; frees about 20 cards (Medomai, Moraug)

## Statics, attachments and mutate

- [ ] (m4) A Fortification that is also a creature (CR 301.6): the attachment check and a test
- [ ] (c7l) The attacking player who chooses the target and the mode of a trigger the Curse controls (Curse of Inertia)
- [ ] (c7m) Quoted abilities that are rules or make tokens (Nerd Rage)
- [ ] (c7n) "they gain decayed" after a choice of a card in each player's graveyard (Ghouls' Night Out)
- [ ] (c7s) "If the creature an opponent controls would die this turn, exile it instead" after a fight of two targets (Unnatural Aggression)
- [ ] (c7e) The rest of mutate: a merged permanent that returns, a token or face-down top
- [ ] (c8jb) Prevention for "you and" a group, quoted static abilities given under a condition, and the Slivers' quoted abilities left (flip, becomes a type); frees about 20 cards (Rune of Flight, The Wanderer)
- [ ] (r1ab) The rest of the `Continuous` statics: types for spells and cards, every land type, a color added, group unions, "modified", attachment conditions; frees about 25 cards (Arcane Adaptation, Death Baron, Song of the Dryads)
- [ ] (r2az-c) Domain of another player and the effects around it: "lands they control", "lands that player controls" in an intervening "if", "unless its controller pays {1} for each", "prevent the next X damage"; frees about 8 corpus cards (Allied Strategies)
- [ ] (r2u) Attachments made by effects (any number, onto tokens, onto returned cards) (Goldwardens' Gambit)
- [ ] (r2db-a) Several statics, or a player rule and statics, in one sentence, and hexproof from the Aura controller's opponents; frees about 6 cards (Tenza, Godo's Maul, Nighthowler, Heron's Grace)

## Compiler wordings

- [ ] (dl1) The four Delves boss deck cards on the content test's pending list play automatically: Leonin Relic-Warder (linked triggers), Wayta, Trainer Prodigy (a reduction counting its own targets), Ripples of Potential (proliferate binds its permanents), Plumb the Forbidden (the per-sacrifice copy)
- [ ] (dl2) The 146 boss deck cards that play from Forge or read drafts reach the test corpus, so the simulator plays them: a corpus that loads approved drafts, or drafts the checker accepts.
- [ ] (t16c) The follow-up of a destroy read and written by the compiler ("If an artifact is destroyed this way, its controller draws a card" as an `If` of `Performed`; the checker writes it, the compiler does not read it); frees Acolyte Hybrid
- [ ] (t16d) The single wording left on Warhammer 40,000 cards: "life lost this turn" as an amount, "a card exiled with it", "choose ... at random"
- [ ] (c10) Unread spell, trigger and activated wordings ranked by `mtg-cli coverage`: one piece per family left (quoted tokens, goad, counters, pump, manlands, graveyard, flicker, damage, draw and discard)
- [ ] (c10s-a) Mana spent to cast a spell as an amount ("the amount of mana spent to cast this spell", "that spell"): Wurmquake, Manaform Hellkite, Prossh, Gyrus, Kurbis, Marath
- [ ] (c10s-b) Differences and "whichever is greater" as amounts: Sandstone Oracle, Slithermuse, Hit the Mother Lode, Tales of the Ancestors, Prophet of the Scarab, Willowdusk
- [ ] (c10s-c) Counts of another player ("the number of Islands target opponent controls", "creatures target player controls")
- [ ] (c10s-e) Coven and names left: a conditional cast permission (Augur of Autumn), differently named tokens and different names (Gimbal, Neriv, Liliana's Contract)
- [ ] (c10d) Top-of-library wordings left: reveals with a follow-up, each player's top cards, a land put from a look (Risen Reef)
- [ ] (c10e) Subtype and type nouns, legendary names without a comma as `~`, and the events "enters from your graveyard", "is turned face up" and "modified creature"
- [ ] (c10r) The flicker with a delayed return, the exile that returns when the source leaves for an Aura with several hosts, and "until your next turn" durations
- [ ] (c13h) A token when N or more cards leave your graveyard
- [ ] (r2jb) Trigger events left: "first time" variants, a token copied, several events in one trigger (Valgavoth)
- [ ] (r2ad) Delayed triggers left: on every block, repeating this turn
- [ ] (r2dgc-b) Modal header left: "Each mode must target a different player" (Vindictive Lich, Shadrix Silverquill)
- [ ] (r2aa-a) Control changes left: each player taking back what they own (Homeward Path, Alicia Masters), "when you lose control" (Ray of Command), the group exchange of Reins of Power, and the look-and-put forms of Zara, Oblivion Sower
- [ ] (r2cxe-b) A part of a payment in an effect that counts X ("you may pay X life", `Effect.Pay.X.Parts`)
- [ ] (r2ab) A color, creature type or card type chosen as a spell resolves or by each player; frees about 10 cards (Sudden Demise, Wash Out, Kindred Charge)
- [ ] (r2aca) Selectors left: what was exiled this way (Declaration in Stone)
- [ ] (r2bgd) Damage left: redirected and to battles (Heroic Sacrifice)
- [ ] (r1ap) Zone moves left: "instead" branches that name targets or counts, returned permanents with counters, haste or attachments, and cards of a chosen type; frees about 15 cards (Tear Asunder)
- [ ] (r2q) Picks at random from a hand or library, with a per-seat projection for hidden zones
- [ ] (r1ac) Token wordings left: tokens for other players and counts of mana spent or damage dealt (Death by Dragons)
- [ ] (r1aufb) Targets for each opponent or player left: without "up to one", a chosen creature each, the pass's player named again; frees about 15 cards (Hideous Taskmaster, Windgrace's Judgment, Guff Rewrites History)
- [ ] (r1auec) Die results left: "if the result is" conditions
- [ ] (r1aued) Endeavors left: a search for a number of lands, power at least an amount, a return with that many counters, a free cast up to a mana value, "have ~ deal damage to itself"; frees 5 cards (Wild, Valiant, Grave and Arcane Endeavor, Vrondiss)
- [ ] (r1aui) Coins left: lose triggers, stop flipping, "Otherwise" after a flip; frees about 11 cards (Krark, the Thumbless, Fiery Gambit)
- [ ] (r1auha) Votes left: more than two choices (Council Guardian), names of two words (Travel Through Caradhras), votes for players and objects with counts (Círdan); frees about 15 cards
- [ ] (r1auhb) Villainous choices left: "Then" before the subject, "that opponent" and "each opponent who" subjects, a target's owner; frees about 10 cards (This Is How It Ends)
- [ ] (r1auj) Piles that the controller separates or of permanents and targets (Steam Augury, Boneyard Parley, Make an Example)
- [ ] (mo1e2) Mode effects no writer words, one card each by the blame's "effect Modal mode" leaves: Continuous (Stone by Sunlight, Tifa's Limit Break), Rule (Tax Collector, Suncleanser), Move (Get Out, Resistance Is Futile), Destroy (Bumi Bash, Scaled Destruction), CreateToken, If, RemoveCounters; `render/oracle_only/mo1e_modes.rs`
- [ ] (rr1b) Rules and passes the ledger still names: a chosen object's forced block (Crashing Boars), a group said again ("Those creatures attack this turn if able."), choices for each player in a pass, a player and permanents in one subject ("You and permanents you control gain hexproof until end of turn.", Surge of Salvation)
- [ ] (rr1c) Permissions to play exiled cards the writers still miss (about 160 clauses): a target the same ability exiled (Hostage Taker, Release to the Wind: the rule names the card as it was, so the exile binds it), riders on the spell cast ("If that spell would be put into a graveyard, exile it instead.", "That spell has undaunted.", "it enters tapped"), "its owner may cast it", "each player may play the card they exiled this way", a random card from a hand, a count said with "where X is" ("their total power"), "you attacked with a Rogue" over any player's attacks
- [ ] (mo1d) Mode headers left: "Choose X. You may choose the same mode more than once." (Doomsday Confluence: the engine asks X after the modes, CR 601.2b), "you may pay {G} up to three times. When you pay this cost one or more times, choose up to that many" (Tranquil Frillback, Hawkeye; `PayAnyTimes` with a most, a reflexive choice of modes)

## Checker and proposals

- [ ] (t17e) Slips the proposal repair still leaves: an ability whose printed line the abilities of its kind do not give one-to-one, a target used in an event, phrases the target reader does not read ("target player's library"), a group in a static (`ControllerOf` as `affected`), a player where an object is meant, an `X` standing for "the chosen number"
- [ ] (t19d) `mtg-cli compile` counts the cards with no rules text outside reminder text (they play as printed, nothing to store) apart from the cards it cannot read
- [ ] (t17f) Corpus cards and testkit scenarios for the attachment groups and counts of `t17b_attached.rs` (Kor Blademaster, Syr Armont, Kor Spiritdancer, Civic Saber, Thran Power Suit): fixtures from the Scryfall cache, rules files, a scenario with an attachment moved and removed
- [ ] (t17h) Writers for a quoted triggered ability granted by a spell to its target (Undying Malice, Supernatural Stamina), "for each Aura you control that's attached to a creature" (Sage's Reverie) and a target that becomes a color
- [ ] (t15b) Checker writers for two accepted-in-principle popular proposals: Boseiju, Who Endures (search for a basic-typed land) and Sink into Stupor ("target spell or nonland permanent an opponent controls")
- [ ] (t15da) Mana wordings left: riders by mana value ("When you spend this mana to cast a spell with mana value 6 or greater", Gilanra), uses joined by "and" (Woodland Weavemaster), a spell or source of the chosen type (Eclipsed Realms), a keyword granted by a rider (Domri, Chaos Bringer), a cost that taps a creature for mana (Grand Architect)
- [ ] (t15h) The event "you create a token" and the tally "created a token this turn": Mirkwood Bats, Bennie Bracks, Idol of Oblivion
- [ ] (t15j) An alternative cost of life equal to the mana value paid from the top of the library (Bolas's Citadel)
- [ ] (t15l) Cards to try with the existing nodes: The One Ring, Malakir Rebirth // Malakir Mire, Arcane Denial (a draw of up to two cards)
- [ ] (dk27a) Bids for a target or against one player (Illicit Auction, Mages' Contest: `BidLife` with targets and `OtherBidder$`); the payer's choice between a Food and three graveyard cards when a mana ability forages (the planner sacrifices a Food while there is one)
- [ ] (t20b-a) Replacements the checker cannot read because the proposals are wrong, so new proposals first: Sulfuric Vortex, Loading Zone
- [ ] (t20b-d) A writer for the replacement of the mana a permanent produces as it is tapped (`GameRule::ManaProduced`, Nyxbloom Ancient)
- [ ] (t20d) Triggered shapes whose stored rules are right but lack a primitive: Lunar Convocation, Bloodchief Ascension
- [ ] (t20e) The other `Triggered:` rows of the gap ledger (effects If, May, Move, CreateToken, RepeatEach, BecomeCopy, DealDamage, Untap; about 40 cards): most stored rules of "the combination or its shape" are the model's mistakes (Enduring Tenacity) and need a better proposal or a repair
- [ ] (t20e-a) Triggered payments left: "you may tap two other untapped creatures" and "remove a counter from it" as costs, writers for "you may have it fight/connive", "choose a color, then" (Crosis), a delayed return after "you may exile ~" (Hikari)
- [ ] (mp1a) Optional trigger steps left (`compile/read/mp1_optional.rs`): payments that write only as steps ("you may draw cards equal to its power. If you do, discard that many": Horrid Shadowspinner; "remove a counter from a creature or planeswalker you control": Sanctuary Warden; "any opponent may have it deal 4 damage to them": Vexing Devil), "Then you may pay {X}" after earlier steps (Primordial Ooze, Cyclone), and optional steps whose own steps no writer words (about 280 ledger rows)
- [ ] (mp1b) Wordings of the drafts mp1 marks `differs`: "the discarded card from your graveyard" (Pitchstone Wall), "return that card to the battlefield" (Angelic Renewal), "each player being attacked" (Amber Gristle O'Maul), "you tap that creature" for an enchanted creature (Mind Whip), "Whenever a player puts a Forest onto the battlefield" (Tourach's and Thelon's Chant)
- [ ] (t20c-a) A card named like the source as an amount ("for each card named ~ in each graveyard") and the mana sentence "Add {R}{R}, then add {R} for each ...": Rite of Flame
- [ ] (t20c-b) A writer for "Its controller can't cast spells this turn" after a counter (Render Silent)
- [ ] (t19c-b) "Choose a creature type" while a spell resolves (Kindred Dominance, Crippling Fear, Distant Melody, Harmonized Crescendo): readers and writers for the choice the resolving spell keeps (`ChooseValue` as `chosen`, `ChosenAs`)
- [ ] (t9a-c) The attack triggers that backup gives on Bright-Palm, Soul Awakener (backup itself plays)
- [ ] (t9d) The bodies of the combat-only spells (Cauldron Dance, Mandate of Peace, Spinal Embrace), and `CastOnly` read by a cast an effect makes
- [ ] (t9e) "Discard up to N cards, then draw that many cards": a discard of up to N whose count the draw reads (Daretti, Scrap Savant, Jaya Ballard, Cathartic Pyre)
- [ ] (t9f) Imprint artifacts: "you may exile an artifact card from your hand" as it enters and "{X}, {T}: Create a token that's a copy of the exiled card. X is the mana value of that card." (Prototype Portal, Soul Foundry)
- [ ] (t9g) Council's dilemma spells (Fateful Tempest, Selvala's Stampede, Travel Through Caradhras) and the Will of the Planeswalkers sentence beside other unread spells (Path of the Pyromancer, Path of the Schemer)
- [ ] (t9h) Chosen and counted statics the report names: "+N/+N for each Aura and Equipment attached to it" (Strong Back)
- [ ] (t12b1) "If you do" after a step that is no "may", sacrifice or counter removal needs the engine to report it as performed: Astral Drift (exile target, also the cycle event), Next of Kin, Flickerform (class C)
- [ ] (t12b2) The reflexive follow-up after reveal-until and look-at-top steps, once those read (t12a): Aspiring Champion (and "if that creature is a Demon"), Fireflux Squad, Cream of the Crop, Barrowgoyf (from among the milled cards)
- [ ] (t12b3) Amounts a follow-up names: Bebop (X counters of any kind on ~, the X of the second sentence), Neheb and Loamcrafter Faun ("that many" of the discard), Grishnákh (the amassed Army's power)
- [ ] (t12b4) Costs and choices before the link: Kitt Kanto (tap two untapped creatures, "that player"), Myr Battlesphere (tap X Myr), Canoptek Wraith (pay and sacrifice, choose a land), Crosis (choose a color, discard all of it)
- [ ] (t12b5) Follow-ups with a new shape: Forum Filibuster (return an Aura attached to the token), Human Torch (a delayed damage copy), Lavabrink Floodgates, Insatiable Frugivore (repeat), N'Yami-Class Mother Ship ("if you don't"), Kozilek's Return
- [ ] (t12a1) Takes from among the top cards, the cards left unread: a conjunction inside a list of kinds (Acclaimed Contender), one take per kind (Harper Recruiter), put "tapped and attacking" (Arthur), a delayed trigger on what was put (Aethermage's Touch), proliferate by the shortfall (Expand the Sphere), one card per keyword (Selective Adaptation)
- [ ] (t12a2) Choose a creature type or a card type as a spell resolves and take the cards of that type from the top (For the Ancestors, Winding Way)
- [ ] (t12a3) Reveal until a card matches, the follow-ups left unread: all matches to one place and the rest to the bottom or shuffled (Mass Polymorph), another player reveals (Proteus Staff, Collision of Realms), shares a type (Reality Scramble), Oath of Druids, Abundance
- [ ] (t13a) The one-off noun-phrase readers (the chosen type in `statics.rs` and `spend.rs`, cost subjects, `Targeting` in `cost_conditions.rs`) call the shared reader, output byte for byte the same
- [ ] (t13f) Sentence readers around the atoms that exist: free casts of a spell with mana value up to an amount, a count before a zone ("lands you control from your graveyard"), commander phrases (color identity, "a commander you own"), and adjectives in trigger subjects
- [ ] (t13g) Atoms that still lack an engine fact: a type or mode a spell chooses as it resolves, "was activated this turn"
- [ ] (t12c-a) The reanimation sentences of Grimoire of the Dead and Necromantic Selection ("it's a black Zombie in addition to its other colors and types")
- [ ] (t12c-b) A token replacement that keeps the original tokens ("those tokens plus that many 1/1 Squirrel tokens are created instead"): Donatello, Stridehangar Automaton
- [ ] (t12c-c) Athreos: "dies or is put into exile" and a "return that card" ref that finds a card in exile as well as in a graveyard
- [ ] (t12c-e) "Unless" forms that each need one more piece: a source's controller losing life unless they sacrifice (Archfiend of Spite), the tax on abilities (Tithe Taker)
- [ ] (t12c-f) In a "becomes the target" trigger `ControllerOf(Triggering)` names the controller of the targeted object as well as of the spell or ability: Bonecrusher Giant deals its 2 damage to both players; the cause names the targeting controller alone for it
- [ ] (t13b) A general amount language: `Count(Selector)` over every zone, a generic this-turn tally in place of the separate `TurnTally` variants, amounts from the triggering or chosen object, one "the number of ..." reader (about 150 tail cards)
- [ ] (t13c) A generic lasting-effect object with typed statics and triggers, bound objects and an end condition ("for as long as", "until your next turn"), the old duration nodes kept (about 200 tail cards, touches layers and lifetimes)
- [ ] (t13d) Optional parameters on the big node families instead of new nodes: a library position and several origin zones on `Move`, division among targets on `PutCounters`, an `in` zone on `Continuous`, copy exceptions, "different names" (3 to 15 cards each)
- [ ] (t13e) A cost item that wraps an effect (`CostItem::Do`) and one rule node for "X can't happen" (can't be cast, can't win or lose, triggers don't fire, untap in another player's untap step); about 65 tail cards
- [ ] (r4d-e) A count of transformed permanents (Mutagen Connoisseur)
- [ ] (r4d-f) Alternative costs past a "you control" condition: "If the {1}{B} cost was paid" (Baleful Mastery), the other Traps
- [ ] (r4d-g) A blocker of several attackers: its controller divides its damage and "Whenever ~ blocks" triggers once
- [ ] (r4d-i) Writers left for valid r4c proposals: "Enchant red or green creature" in the keyword reader (Controlled Instincts), "creatures that are still lands" (Living Lands); Elite Inquisitor and Oversoul of Dusk need new proposals
- [ ] (r4b-e) Writers left for valid r4a proposals: "the difference" (Balance of Power), "chooses three permanents, then sacrifices the rest" (Razia's Purification)
- [ ] (r4e-a) Writers left for valid r4e proposals: protection from three colors or subtypes in the keyword reader, "twice X" (Sanguine Sacrament), a counter on "it" after a return (Miraculous Recovery), a chosen creature put on top of its library (Nulltread Gargantuan)
- [ ] (r4b-c) Engine and DSL pieces the accepted-Partial r4a proposals need: +N/+N for each Aura attached (Auramancer's Guise), a card revealed at random from the hand (Goblin Secret Agent), each player gains control of what they own (Homeward Path), a life total that becomes N (Magister Sphinx), perpetual (Begin Anew)
- [ ] (r3w8b) Trigger writers left: a spell cast with mana value greater than a count (Mizzix of the Izmagnus), "if it isn't that player's turn" (Tataru Taru), a chapter whose target becomes an artifact (Phyrexian Scriptures)
- [ ] (r3w9a) Spell shapes left: "any number of target players each" (Priest of Forgotten Gods), costs per a count (Mizzix, Myth Unbound)
- [ ] (r3w2a-a) A writer for a group that becomes a creature "and gains flying" (Sarkhan the Masterless)
- [ ] (r3w2b) Writers for granted abilities in quotes whose trigger or effect is unwritten (The Reaver Cleaver, Unquenchable Fury), Clues that become Equipment (Armed with Proof) and an artifact type added without end (Phyrexian Scriptures)
- [ ] (r3w3b) Steps under "you may" left: a token copy with exceptions, "reveal that many cards", "the sacrificed permanent", "that player may ... if" and an exile of the card from the graveyard as a cost (Nightmare Shepherd, Glint Raker, Shadow, Ludevic, Kozilek's Return)
- [ ] (r3w1a) Conditional steps left: a card chosen at random (Deadbridge Chant), the top card revealed (Druidic Satchel), "remove all of them" with a named token (Replicating Ring), "choose target" before the condition (Meren of Clan Nel Toth)
- [ ] (r3w4b) Delayed triggers and repeated steps left: a loyalty ability's delayed return (Nahiri, the Harbinger), steps repeated for each object ("each Dragon you control", "each of those creatures"), a delayed trigger on its own line (Forth Eorlingas!)
- [ ] (r3w6a) The A to L mismatches left: "you may have it fight", "you and target opponent each create", "another target player", a token "that's all colors", one of two counter removals as a cost; Commodore Guff, Kazuul and Gyome need a rewrite
- [ ] (r3w5a) Writers for the rules of the r3 samples: a type and a granted ability during your turn (Gourmand's Talent)

## Layouts

- [ ] (c11) The initiative, dungeons and the remaining long-tail mechanics found by the report, one task each
- [ ] (c11c) The other 24 transforming Sagas, the two precon flip cards and the `prepare` layout's back face; frees about 37 cards (Budoka Gardener, Nezumi Graverobber)
