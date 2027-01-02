# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Proof and tools

- [ ] (clunp) Every clause of a proven card reads back: `unproven.txt` is empty
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) Of the 53 drafts left among the 3,000 most played cards 51 wait for a player's reading, as no other card prints their words, and 2 for a writer (`needs` in `research/writers-15-left.tsv`: Shadrix Silverquill and Struggle for Project Purity); all are played and right
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone: `one_card_rows.txt` is empty
- [ ] (clmem) The unit tests of `mtg-cards` compile in under 8 GB, the compiler's reading tests in a crate or binary of their own

## Rules of single cards

- [ ] (clorder) A spell that acts on its targets one after the other asks its controller for the order among one player's targets as it resolves, once the top card of the library is seen (Soulfire Eruption)
- [ ] (clshare) The question for new targets of a divided spell or ability says which target gets which share
- [ ] (clredir) "Dealt damage this way" holds for whoever was dealt the damage, also when it was redirected away from the target (Harm's Way, Pariah), in the 9 proven cards that ask the target
- [ ] (clpiles) The two piles of Hostile Negotiations are offered under two different labels
- [ ] (clhexv2) Kathril, Aspect Warper puts a counter for "hexproof from [color]" found in the graveyard too (CR 702.11e); the checker reads those colors as words the text does not name
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
