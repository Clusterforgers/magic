# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Proof and tools

- [ ] (clj4c1) The judged record says which Metalwork Colossus is refused another zone's ability when one is in play and one in the graveyard
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) The 86 drafts among the 3,000 most played cards read back as printed, or a player has read them; the rest wait for a player's reading (`draft_gaps`, `research/writers-14-groups.tsv`)
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone (662 of 2,014, `research/writers-13-one-card-rows.tsv`), and the test of `czg_rows.rs` refuses one

## Rules met at the table

- [ ] (clend) The controller of the permanent that endures chooses and gets the Spirit, and counters that can't be put on it are no choice (`endure` in `macros.rs`, `dk1c5_either.rs`)
- [ ] (sm4a) "You and that player each gain that much life" is one life-gaining event of twice as much when both are the same player (Angel of Destiny and three more)
- [ ] (sm4b) "Cast spells from your hand" offers a land card with an Adventure for its Adventure (CR 715.3): now a card that names "nonland cards" leaves out Jidoor and Value Town

## Rules of single cards

- [ ] (clfade) Fade Away has every player choose first and all the sacrifices happen together, as its ruling says; one creature after another now (the passes of Killing Wave wait for each other: `cle2_passes.rs`)
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
- [ ] (kf1a) Two drafts play by their text: Titania's Song goes on until end of turn once it has left, and Charmed Pendant asks which color a hybrid symbol gives and reads the milled card, not the top of the graveyard
