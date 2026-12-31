# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Proof and tools

- [ ] (clj4c1) The judged record says which Metalwork Colossus is refused another zone's ability when one is in play and one in the graveyard
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm1) The names `idle_steps` gives over the other two thirds of the corpus are read, and each fault is mended by its rule (`research/smoke-idle.md`)
- [ ] (clsm2) The tables of the smoke gate hold commanders, cards outside the game, poison and conjured cards, and its bots take the dear modes too, so fewer right cards are named (`research/smoke-idle.md`)
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (dl2) The 87 boss deck cards that play from drafts reach the simulator, which puts Wastes in their place: its corpus loads the drafts the checker accepts
- [ ] (czh6) The 90 drafts among the 3,000 most played cards read back as printed, or a player has read them; the rest wait for a player's reading (`draft_gaps`, `research/writers-12-alone.tsv`)
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone (662 of 2,014, `research/writers-13-one-card-rows.tsv`), and the test of `czg_rows.rs` refuses one

## Rules met at the table

- [ ] (clj4d1) An ability a spell gives until end of turn is named after the permanent that has it in an order question, not after the spell (Family's Favor)
- [ ] (clj4b3) A "you may" of an ability another permanent gives reads as a sentence in an order question ("You may have it fight Grothama, All-Devouring", not "You may: ...")
- [ ] (clj4e1) The engine says which die a second roll ignores, so the log and the judged record can (Barbarian Class: `Rule::ExtraDie` rolls without `Event::R706DieIgnored`)
- [ ] (sm4) A blind sample of 100 cards with long texts, drawn as `research/sample-3.md` tells, has fewer than 5 faulty ones, and each fault becomes a check over all cards
- [ ] (bt-lp2) The engine refuses `TargetChoice::Remove` while a trigger has a legal target, as the server does
- [ ] (clsame6) The result a replacement question names counts damage an effect redirects to another recipient of the same batch

## Rules of single cards

- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (kf1) Seven drafts a reader found wrong play by their text: Titania's Song goes on until end of turn once it has left, Hama, the Bloodbender asks for the mana value of the exiled card, Storm Herald leaves out creatures an Aura cannot enchant, Cover of Winter prevents X of what each creature deals, Charmed Pendant asks which color a hybrid symbol gives and reads the milled card, the leave of Temporal Aperture covers the one revealed card, and the {R}{R} of Ogre Battlecaster is paid with the spell (CR 601.2f)
- [ ] (cls1) Four corpus cards draw or lose life for what was really put into a library or hand (`moved~moved`), a commander kept in the command zone left out: Winds of Change, Whirlpool Warrior, Teferi's Puzzle Box, Asmodeus the Archfiend (they count before the move); the drafts Warp World and Flood of Tears do too
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`

## Not placed yet

- [ ] (clj4f) A payment counts both abilities of a permanent that taps for mana and makes mana without tapping too: Calciform Pools and the four storage lands like it, whose row in `FLOATED` (`walks/accepted.rs`) goes then (`mana_repeat.rs`, web `payment.ts`)
