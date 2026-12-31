# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Rules met at the table

- [ ] (dk27b) A payment laid out by hand uses a mana ability that does not tap more than once, as a payment left to the game does (Cadaverous Bloom, Skirk Prospector; `ManaOption.repeat` is unread in `web/src/features/table/prompt/payment.ts`)
- [ ] (jg5) Every cause the fourth round names is mended, with a play that fails first and a walk or a test over all cards where one can see it
- [ ] (bt-lp1) A loop whose only choices change nothing (the order of two equal triggers, which of two equal legends stays) is mandatory and draws the game (CR 732.4): it is offered as optional now, with no draw, and nothing a player or a bot may answer ends it. Smallest position: seat 0 resolves Venser, Fervent Forger and the only permanent of an opponent is another Venser, so each trigger has to copy it; `loops/watch.rs`
- [ ] (sm4) A blind sample of 100 cards with long texts, drawn as `research/sample-3.md` tells, has fewer than 5 faulty ones, and each fault becomes a check over all cards
- [ ] (clj3j) A delayed trigger that lasts "this turn" ends in the cleanup step with the other effects of the turn (CR 514.2), not as the next turn begins (`wear_off` in `steps.rs` leaves delayed triggers out, `Delayed::lapsed` compares turn numbers)
- [ ] (bt-lp2) The engine refuses `TargetChoice::Remove` while a trigger has a legal target, as the server does

- [ ] (clj4b1) The two members of a team put the abilities that wait for them on the stack in any order they choose (`triggers/queue.rs`, `group`, CR 805.6): now all of one player's go before all of the other's
- [ ] (clj4b) A question for a card name takes no empty answer from a player who is there to answer (CR 201.3); the answer of an absent seat is a name all the same (`choose/name.rs`, `Driver`, `bot.rs`)
- [ ] (clj4c) The reason of a refusal is the one that holds: Bolt Bend looks for "a spell or ability on the battlefield", Eiganjo for any creature, a card with mutate is refused for its mutate cost alone (Sea-Dasher Octopus), Metalwork Colossus in play is told of another zone's ability, and mana another kind of spell may use is counted in "too little mana" (`mtg-protocol`)
- [ ] (clj4d) Words of a play a player reads: an ability offered from the battlefield says "from your graveyard" (Plaza of Heroes), a kicked target line asks for "any number of" without the kicker (Galadriel's Dismissal, Tear Asunder), a target line leaves out "nonbasic" (Volatile Fault), a keyword's trigger has no text in the order question (mentor, cascade, replicate), a granted ability is named after its granter (Family's Favor), "seat 2" stands for a name in the proliferate question, and "Repeat this process?" does not say what it costs (Shrouded Lore)
- [ ] (clj4e) The judged record tells a ward trigger without "dealt 0", an attack of a team by each creature's controller, the barred options of a question, the die that is ignored (Barbarian Class), every creature type of a creature that has them all, a Ring-bearer as legendary, the face whose ability triggered (Ratchet) and who reveals the card (Chaos Warp)
- [ ] (clj4f) A payment counts both abilities of a permanent that taps for mana and makes mana without tapping too: Calciform Pools and the four storage lands like it, whose row in `FLOATED` (`walks/accepted.rs`) goes then (`mana_repeat.rs`, web `payment.ts`)

## Rules of single cards

- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (dl1) Leonin Relic-Warder joins the corpus and Wayta, Trainer Prodigy counts its own targets, so the pending list of `boss_decks.rs` is empty
- [ ] (kf1) Seven drafts a reader found wrong play by their text: Titania's Song goes on until end of turn once it has left, Hama, the Bloodbender asks for the mana value of the exiled card, Storm Herald leaves out creatures an Aura cannot enchant, Cover of Winter prevents X of what each creature deals, Charmed Pendant asks which color a hybrid symbol gives and reads the milled card, the leave of Temporal Aperture covers the one revealed card, and the {R}{R} of Ogre Battlecaster is paid with the spell (CR 601.2f)
- [ ] (ce9b) An Aura no host is left for is no choice where an effect picks a card to put onto the battlefield (CR 303.4g): Armored Skyhunter
- [ ] (clj3e) "For each card put into a graveyard or library this way" counts where a commander went after its owner chose (The Great Aurora, a draft)
- [ ] (ce9a) Every player who has controlled the permanent since may look at the card its hideaway ability exiled (CR 702.75a)
- [ ] (ce9c) The copy of a paradigm spell comes though its card has left exile (CR 608.2h)
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
- [ ] (clsame6) The result a replacement question names counts damage an effect redirects to another recipient of the same batch

## Proof and tools

- [ ] (clchecks5) The smoke gate reports a step, a payment or a trigger that does nothing in all of a card's games at 2 and 4 seats, for the causes no check of text and rules sees (`research/causes.tsv`, "nothing"): a dead step, whose object it is, what happened in the turn, what moved on
- [ ] (clx8) The cards that seven whole drafts name join the corpus, so the seven are proven (Dragonstorm Forecaster, Renowned Weaponsmith, Dark Supplicant, Kyscu Drake, Alpine Houndmaster, Skophos Maze-Warden, Marauding Maulhorn)
- [ ] (clj3k) The judged record says what an amount was counted from (X, devotion, untapped lands), which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clj4b2) Warp's and persist's delayed abilities, offspring and the ability Grothama, All-Devouring gives to attackers have words in an order question (`triggers/queue.rs`, `effect_words`; `question_words` in `mtg-protocol` finds them)
- [ ] (dl2) The 87 boss deck cards that play from drafts reach the simulator, which puts Wastes in their place: its corpus loads the drafts the checker accepts
- [ ] (czh6) The 90 drafts among the 3,000 most played cards read back as printed, or a player has read them; the rest wait for a player's reading (`draft_gaps`, `research/writers-12-alone.tsv`)
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone (662 of 2,014, `research/writers-13-one-card-rows.tsv`), and the test of `czg_rows.rs` refuses one

## Rules of single cards

- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (dl1) Leonin Relic-Warder joins the corpus and Wayta, Trainer Prodigy counts its own targets, so the pending list of `boss_decks.rs` is empty
- [ ] (kf1) Seven drafts a reader found wrong play by their text: Titania's Song goes on until end of turn once it has left, Hama, the Bloodbender asks for the mana value of the exiled card, Storm Herald leaves out creatures an Aura cannot enchant, Cover of Winter prevents X of what each creature deals, Charmed Pendant asks which color a hybrid symbol gives and reads the milled card, the leave of Temporal Aperture covers the one revealed card, and the {R}{R} of Ogre Battlecaster is paid with the spell (CR 601.2f)
- [ ] (ce9b) An Aura no host is left for is no choice where an effect picks a card to put onto the battlefield (CR 303.4g): Armored Skyhunter
- [ ] (clj3e) "For each card put into a graveyard or library this way" counts where a commander went after its owner chose (The Great Aurora, a draft)
- [ ] (ce9a) Every player who has controlled the permanent since may look at the card its hideaway ability exiled (CR 702.75a)
- [ ] (ce9c) The copy of a paradigm spell comes though its card has left exile (CR 608.2h)
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
- [ ] (rf1a4) A card in a graveyard whose size is counted keeps it up to date while its abilities are taken away: beside Yixlid Jailer, Psychosis Crawler keeps the size it had before a draw (`reads_of` in `layers/still.rs` asks the permanents alone)
- [ ] (fm2b) The last delayed triggers without words have them (Ertai's Meddling, Miss Highwater, Moraug, World at War, Skeletonize)

## Not placed yet

- [ ] (clchecks6) The smoke gate casts a spell of nine or more mana in its games: random bots spend their mana before they hold ten, so none of 24 games casts one and `drafts_smoke` calls `sway_of_the_stars` never seen.
