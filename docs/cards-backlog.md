# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Rules met at the table

- [ ] (cllsq) Who copies a spell or ability for several players orders those copies too; now they resolve last, in turn order
- [ ] (clputb) A player who is told to put a counter puts it, not the controller of the instruction, so Vorinclex halves and doubles by that player
- [ ] (clgrgy) Cards in a graveyard gain a rule of their own ("You may play this card"), which a Yixlid Jailer that enters later takes away
- [ ] (clteam) A player whose loss is replaced keeps the whole team in the game, and replacements that lose and replace again without end are a draw
- [ ] (clbuyb) A spell that flashback or a free cast exiles and buyback returns goes where its controller chooses
- [ ] (clfrst) "For the first time each turn" counts what happened before the permanent came (Vanguard Seraph's ruling) for groups of events too: Crawling Sensation, Desert Were-Worm
- [ ] (clwhen) A trigger to be ordered says what set it off in full: "from anywhere other than your hand" (Kellan, the Kid) and the "whenever" of a prevention (Judgment of Alexander)

## Proof and tools

- [ ] (clunp) Every clause of a proven card reads back: `unproven.txt` is empty
- [ ] (clsac) Mana taken from a permanent that is then sacrificed for more mana pays too: {2}{C/W}{R/W/P} with {R}, a source of {C}{C} with two abilities and a source that sacrifices two permanents, that one among them
- [ ] (clj3k) The judged record says which effect doubled damage or added a trigger, and which rule of a target nothing met
- [ ] (clsm3) Four-seat smoke games of Exotic Orchard and Flash Photography end in their time: a turn costs seconds of offers and payments
- [ ] (czh6) Of the 58 drafts left among the 3,000 most played cards 56 wait for a player's reading, as no other card prints their words, and 2 for a writer (`needs` in `research/writers-15-left.tsv`: Shadrix Silverquill and Struggle for Project Purity); all are played and right
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone: `one_card_rows.txt` is empty
- [ ] (clmem) The unit tests of `mtg-cards` compile in under 8 GB, the compiler's reading tests in a crate or binary of their own

## Rules of single cards

- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`
