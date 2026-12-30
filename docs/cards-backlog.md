# Cards backlog

Open card, compiler and wording items by code area, under the rules of `docs/ROADMAP.md`; the gap ledger (`mtg-cli check-rules --gaps`, `coverage --all`) ranks them by the popularity of the cards they hold back. Design: `docs/cards-dsl.md`.

## Rules met at the table

- [ ] (clj3a) The free first mulligan is for games of more than two players and for Brawl, whatever the format; the house rule and the lobby show the default of the table's size (CR 103.5c)
- [ ] (clj3d) A player orders all triggers they control that wait at once, also those of a permanent under their control for a time (the monarch beside a borrowed creature, `triggers/queue.rs`)
- [ ] (clj3c) A search for "exactly two" takes two or none (Burning-Rune Demon, Turtles Forever)
- [ ] (clj3g) Winter, Cynical Opportunist takes only a set of cards with four or more card types among them
- [ ] (clj3h) Arachne, Psionic Weaver looks at the hand before the type is asked (`ChooseAfter`)
- [ ] (clj3f) A first target that leaves no legal second one is not offered (Breaking of the Fellowship and eight more, `unmet_in_turn`)
- [ ] (g2e) The mode prompt offers a mode with X in its target filter only when some payable X has its targets, so choosing a mode never backs the cast out
- [ ] (clj3b) A cost that removes counters from among permanents asks which counter of which permanent goes when more than one will do (`parts/among.rs`: Sanctuary Warden, 19 cards)
- [ ] (fe1oa) The ward of The Unagi of Kyoshi Island asks for its Waterbend {4} (`resolve/prim/pay.rs`, `price.rs`)
- [ ] (dk27a) A mana ability that forages asks whether to sacrifice a Food or exile three graveyard cards (Thornvault Forager)
- [ ] (jg4) A fourth round of 48 judged games plays the decks friends have saved, and each fault has a cause, its cards and the check that finds it (`docs/testing.md`, Judged games)
- [ ] (jg5) Every cause the fourth round names is mended, with a play that fails first and a walk or a test over all cards where one can see it
- [ ] (bt-lp1) A loop whose only choices change nothing (the order of two equal triggers, which of two equal legends stays) is mandatory and draws the game (CR 732.4): it is offered as optional now, with no draw, and nothing a player or a bot may answer ends it. Smallest position: seat 0 resolves Venser, Fervent Forger and the only permanent of an opponent is another Venser, so each trigger has to copy it; `loops/watch.rs`
- [ ] (sm4) A blind sample of 100 cards with long texts, drawn as `research/sample-3.md` tells, has fewer than 5 faulty ones, and each fault becomes a check over all cards
- [ ] (bt-lp2) The engine refuses `TargetChoice::Remove` while a trigger has a legal target, as the server does

## Proof and tools

- [ ] (clj3i) The judged record has words for hideaway, partner with, cascade and scry triggers and for each "you may" (now "no words given"), and writes no announced mana ability as on the stack
- [ ] (clchecks7) `causes/words.txt` asks for `win` where the text says "if you win the flip"
- [ ] (clchecks5) The smoke gate reports a step, a payment or a trigger that does nothing in all of a card's games at 2 and 4 seats, for the causes no check of text and rules sees (`research/causes.tsv`, "nothing"): a dead step, whose object it is, what happened in the turn, what moved on
- [ ] (clx8) The cards that seven whole drafts name join the corpus, so the seven are proven (Dragonstorm Forecaster, Renowned Weaponsmith, Dark Supplicant, Kyscu Drake, Alpine Houndmaster, Skophos Maze-Warden, Marauding Maulhorn)
- [ ] (dl2) The 87 boss deck cards that play from drafts reach the simulator, which puts Wastes in their place: its corpus loads the drafts the checker accepts
- [ ] (czh6) The 90 drafts among the 3,000 most played cards read back as printed, or a player has read them; the rest wait for a player's reading (`draft_gaps`, `research/writers-12-alone.tsv`)
- [ ] (czg1) No row of `czc_words.txt` stands on one card's words alone (662 of 2,014, `research/writers-13-one-card-rows.tsv`), and the test of `czg_rows.rs` refuses one

## Rules of single cards

- [ ] (fm2a) Delayed triggers on the stack say "At the beginning of each upkeep" where the card says "the next" (Arcane Denial), and name a player they keep only as "that player"
- [ ] (kf2) Eight more play by their text: Full Throttle cast outside a main phase, Conundrum Sphinx and Explosion of Riches (all choose, then all act, CR 101.4), Bargaining Table (the opponent is chosen), Word of Command (any mana source of the player), Nature's Wrath (who put the permanent there), Fugitive of the Judoon (one permanent does not pay for two) and Lava Burst (the damage of this spell alone)
- [ ] (t9d) A cast that an effect makes obeys "Cast this spell only during combat" (CR 601.3)
- [ ] (r2da-c-e4) Mad Wizard's Lair: "draw three cards and reveal them. You may cast one of them without paying its mana cost" with the drawn cards bound, so Dungeon of the Mad Mage is offered
- [ ] (dl1) Leonin Relic-Warder joins the corpus and Wayta, Trainer Prodigy counts its own targets, so the pending list of `boss_decks.rs` is empty
- [ ] (kf1) Seven drafts a reader found wrong play by their text: Titania's Song goes on until end of turn once it has left, Hama, the Bloodbender asks for the mana value of the exiled card, Storm Herald leaves out creatures an Aura cannot enchant, Cover of Winter prevents X of what each creature deals, Charmed Pendant asks which color a hybrid symbol gives and reads the milled card, the leave of Temporal Aperture covers the one revealed card, and the {R}{R} of Ogre Battlecaster is paid with the spell (CR 601.2f)
- [ ] (ce9b) An Aura no host is left for is no choice where an effect picks a card to put onto the battlefield (CR 303.4g): Armored Skyhunter
- [ ] (clj3e) "For each card put into a graveyard or library this way" counts where a commander went after its owner chose (The Great Aurora, a draft)
- [ ] (ce9a) Every player who has controlled the permanent since may look at the card its hideaway ability exiled (CR 702.75a)
- [ ] (ce9c) The copy of a paradigm spell comes though its card has left exile (CR 608.2h)
- [ ] (clx9) Vengeance (the back of Hela, Mistress of Darkness, a card of April 2027) plays by its rules once they are published: now it is cast from the graveyard only and exiled, as its reminder text says
- [ ] (fe1u) The manual panel (`manual.rs`) obeying `Cant` beyond drawing and life changes (the other manual actions bypass prohibitions); `prohibit.rs`, `manual.rs`

## Not placed yet

- [ ] (clsame1) The payments of Killing Wave happen at the same time as its sacrifices, after all players chose (ruling); each is paid when it is chosen now
- [ ] (clsame2) A question for a number of creatures names no more than there are: Sigardian Zealot and Sigarda's Vanguard say "up to 13" beside six
- [ ] (clsame3) Damage, life and counters for several players at one time ask which replacement comes first in turn order, as permanents that leave do (`departures_in_turn_order`, CR 101.4, 616.1)
- [ ] (clsame4) A game taken up from its log offers the shortcut of a loop at the same point as the game played through (CR 732.2)
