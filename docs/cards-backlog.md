# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Proof and tools

- [ ] (clj4c1) The judged record says which Metalwork Colossus is refused another zone's ability when one is in play and one in the graveyard
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) Of the 71 drafts left among the 3,000 most played cards 55 wait for a player's reading, as no other card prints their words, and 16 for a writer (`needs` in `research/writers-14-left.tsv`); all but Abundance (clabu) and Muldrotha (clmul) are played and right
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone (662 of 2,014, `research/writers-13-one-card-rows.tsv`), and the test of `czg_rows.rs` refuses one
- [ ] (clteyo) The Normal bot uses the +1 of Teyo, Geometric Tactician again, or the ratchet of unplayed cards says why it holds it (`docs/bots.md`, Unplayed)
- [ ] (clfor) "For each ..., add {G} and you gain 1 life" is refused for rules that count only one of the two steps (Selvala, Explorer Returned)
- [ ] (clback) Krumar Initiate, Warden of the Grove, Mindleech Mass, Silent-Blade Oni and Transcendent Dragon read back as their printed words again (endure asks the controller of the creature, and a cast out of a zone without a choice before it has no writer), and a test refuses a proven card whose changed rules no longer read back
- [ ] (clmem) The unit tests of `mtg-cards` compile in under 8 GB, the compiler's reading tests in a crate or binary of their own

## Rules of single cards

- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
- [ ] (kf1b) Titania's Song goes on until end of turn once it has left the battlefield, without an ability on the stack
- [ ] (kf1c) Charmed Pendant is a mana ability as its ruling says: the card is milled while a cost is paid and nothing goes on the stack
- [ ] (clarid) Arid Archway asks whether the land that was really returned is another Desert, not the one chosen

## Rules met at the table

- [ ] (clmul) A player whose card is covered by several permissions that each work once a turn says which one is used up (Muldrotha, the Gravetide: an artifact creature cast as the artifact or as the creature)
- [ ] (clabu) The draws of one instruction happen one after another where a player may replace them: the second is asked about once the first card is in hand (CR 121.2, Abundance, dredge), also where the draw is part of a cost or of another replacement
