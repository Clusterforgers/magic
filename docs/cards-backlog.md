# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Proof and tools

- [ ] (clunp) Every clause of a proven card reads back: `unproven.txt` is empty
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) Of the 58 drafts left among the 3,000 most played cards 56 wait for a player's reading, as no other card prints their words, and 2 for a writer (`needs` in `research/writers-15-left.tsv`: Shadrix Silverquill and Struggle for Project Purity); all are played and right
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone: `one_card_rows.txt` is empty
- [ ] (clmem) The unit tests of `mtg-cards` compile in under 8 GB, the compiler's reading tests in a crate or binary of their own

## Rules of single cards

- [ ] (clride) A creature put onto the battlefield blocking was never declared as a blocker: an attacker it blocks gains nothing from "creatures that were blocked by a creature declared this combat"
- [ ] (clprev) "At the beginning of the next end step" counted from damage prevented triggers at the first end step after the spell, also when the damage is prevented in that step
- [ ] (clonce) Players who each discard or sacrifice do it at the same moment after all have chosen (CR 101.4), also when each chooses which of the two it is
- [ ] (clface) A limit on the mana value of a spell cast by an effect is asked of each half, adventure and back face by itself (CR 709.3a, 715.3a, 601.3e)
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
