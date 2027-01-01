# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Rules met at the table

- [ ] (clxpro) Protection from a mana value judges a spell being cast with the X announced for it, in the targets offered and in the answer
- [ ] (clxmax) The highest X offered counts mana that only a larger X lets the spell use
- [ ] (clprie) A delayed trigger that returns a creature leaves it where it is when it never entered
- [ ] (clexag) A card in exile can be exiled again (CR 406.7), and the cards that say "from a graveyard" ask for that zone
- [ ] (clqtxt) A yes-or-no question has words, and the price asked for each creature names it
- [ ] (clhung) An ability names the creature its Aura enchanted as it triggered ("that creature's power"), also once both have left: Unnatural Hunger deals the last power
- [ ] (cllsp) The controller orders the copies a spell makes for each other target
- [ ] (clvon) A player who cannot sacrifice is not asked what to sacrifice

## Proof and tools

- [ ] (clifd) The checker refuses "if you do" that asks for one of two things done, and "other" that names a thing the words do not exclude
- [ ] (clunp) Every clause of a proven card reads back: `unproven.txt` is empty
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) Of the 58 drafts left among the 3,000 most played cards 56 wait for a player's reading, as no other card prints their words, and 2 for a writer (`needs` in `research/writers-15-left.tsv`: Shadrix Silverquill and Struggle for Project Purity); all are played and right
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone: `one_card_rows.txt` is empty
- [ ] (clmem) The unit tests of `mtg-cards` compile in under 8 GB, the compiler's reading tests in a crate or binary of their own

## Rules of single cards

- [ ] (clwis) Wish lets its player play a card they own from outside the game
- [ ] (clcpa) Radiant Performer copies an ability for each other permanent or player it could target, and a spell whose several targets are one permanent can be chosen
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
