# Deck check and the deck state

How a deck check finds the cards the game plays by hand, the state a deck shows and how the web highlights the cards. Code: `mtg-cards` (`support`, `deck`); endpoints in [server.md](server.md) (Cards and decks, Precons); screens in [web.md](web.md).

## Terms

- Card support (`Support`, per oracle id) follows from the card's rules file, its oracle text and the primitives the engine runs ([cards-dsl.md](cards-dsl.md) owns the definitions):
  - `Verified`: the rules cover the whole unchanged text and the engine runs every primitive. A card with no rules text once reminder text is removed (a vanilla creature, a basic land) is `Verified` too.
  - `Read`: a whole draft the checker could not prove, approved by a player's read; runs like `Verified`, counted apart.
  - `Forge`: a trusted whole translation of a Forge script whose Oracle text equals ours; runs like `Read`, shown as "From Forge"; a `wrong` read ends it.
  - `Unverified`: a whole draft no player has read; runs like `Read`, shown as "Unverified"; a `wrong` read ends it.
  - `Partial`: implemented except the listed clauses, each with a plain reason and its span of oracle text.
  - `Manual`: no implementation; the table resolves the whole text by hand. A card without an implementation and with rules text is `Manual`.
  - `Stale`: the oracle text changed since the rules were written; counts as `Manual` until reviewed. A whole rules file the engine runs plays on as `Unverified` instead.
  - `Unplayable`: the engine cannot host the card (digital-only actions, ante, joke-set mechanics).
- Deck state (`DeckState`) says how the game runs the cards:
  - `Verified`: every card of every zone, the sideboard included, is `Verified`.
  - `Whole deck runs` (`read`): every card is `Verified`, `Read`, `Forge` or `Unverified`, at least one not `Verified`; a quiet line names the copies from Forge, unverified and read.
  - `Played by hand` (`manual_play`): some cards the game does not run whole (no rules, `Partial`, `Unplayable`, a card the database lacks, a `wrong` read).
  - `Blocked` and `Unchecked` are kept for older clients; no report and no deck is in them.
- Not legal (`summary.legal` false): the deck breaks a rule of its format or table. Legality is a warning ("Not legal in Commander: 2 banned cards, color identity") and never keeps a deck from a game.
- To read: a card whose current draft no player has judged runs as `Unverified` and counts in `summary.to_read` (distinct cards).
  - A draft is `pending` until judged and again once it or the card's text changed.
  - Report cards carry `draft: pending`, `wrong` or `approved`, and none while a rules file or a `Verified` row outranks the draft or the engine cannot run it whole.

## The deck state

- The state is derived, never a flag: every read of a deck (list and deck page) runs the check of the moment, so a rule or engine change never reads as "changed". A save stores its check in `last_check`; nothing compares it with the current one. Only a builder draft that differs from the saved deck shows "Unsaved draft", its counts "as saved".
- `deck_hash` covers each zone's cards and counts. Printings, name, notes and format are not in it, so swapping art keeps the state.
- `coverage_hash` covers each distinct card's fingerprint: it names a check and the rules it ran under; no state depends on it.
- `POST /api/decks/check` runs the same check without saving, on a stored deck, an unsaved list (signed in) or a precon (no account needed).

## The report

`DeckReport` holds the hashes, the `legality` issues, the cards with their support and reasons, and a `summary` with copies by support state overall and per zone. A reason's `quote` is the words its span covers; `whole_text` is the text of a card left to the table whole, so a client reads no card to quote one.

- One pure function (`deck_report` in `mtg-cards::deck`) over the deck, its cards' facts and the rules library serves the endpoints, the CLI and tests.
- Legality is its own section (`Issue {code, message, zone, oracle_id, name}`), so "illegal" and "not implemented" never blur. The rules:
  - `freeform`: at least one card.
  - Constructed (`standard`, `pioneer`, `modern`, `legacy`, `vintage`, `pauper`, `historic`, `timeless`, `alchemy`, `penny`, `premodern`, `oldschool`): 60 or more main-deck cards, at most 15 in the sideboard, no command zone, at most one companion, at most 4 copies across main, sideboard and companion (1 where restricted), every card legal or restricted in the format.
  - `commander`:
    - A commander is a legendary creature (or a Vehicle or Spacecraft with power) or says it can be one.
    - There is one, or two that can be partnered (Partner, Partner with, a `Partner—` group such as Friends forever, Choose a Background with a Background, Doctor's companion with a Time Lord Doctor). The game's rule judges it (`CardDefinition::partners_with`) over the printed sides, the pairing keywords read from oracle text (`pairing_keywords`) whatever the support.
    - Main deck and command zone make exactly 100 cards, one copy each, every card legal in the format; at most one companion. The sideboard is checked for legality only.
    - Main deck and companion lie within the commanders' color identity, but for the cards a commander's Rulebreaker sentence allows (`ce6_rulebreaker.rs`, CR 903.5e).
  - A companion with a companion ability in the rules library (`Keyword::Companion(DeckCondition)`) is judged by its condition over the starting deck (`deck/companion.rs`, the engine's `DeckCondition::check`; minimum 100 cards in Commander, 60 elsewhere). Whether a card has an activated ability is read from its printed text. A failure is a `companion_condition` issue naming the card that breaks it. A companion without such rules is not judged and the game does not bring it into play.
  - An Attraction deck holds ten or more cards with different names (CR 717.2a), else `attraction_deck`; a Contraption deck fifteen or more Contraptions with different names, else `contraption_deck`.
  - Basic lands are exempt from copy limits; a card that allows "any number" or "up to N" follows its text.
  - A card the database lacks is `unknown_card` and counts as `unplayable`; the game leaves it out. A format without rules is `unknown_format`.

## The engine's check

The engine can check a seat's deck at setup (`FormatRules::validate_seat`, [engine.md](engine.md), Commander); the server turns that off (`GameSetup::validate_decks`) and uses it only to name warnings. The color identity (`CardDefinition::color_identity`) comes from the definition (color indicator, cost, rules text, basic land types over all faces) and equals Scryfall's `color_identity` for the corpus.

- When a seat chooses a deck the server runs the engine's check in the game's format and maps each `DeckError` and companion failure to an issue code. The deck's own report runs first and its issues are shown; the engine's reasons appear for a deck the report accepts.
- A Normal table wants 60 cards, at most four copies and no command zone; a Commander table applies `Commander.validate_seat`.
- House rules relax the format's deck rules: issues a rule replaces (`IssueCode::lifted_by`) no longer count at that table, and a deck flagged only for them is judged by `validate_seat` under the table's rules (`DeckReport::set_legality`). The lobby's check (`POST /api/decks/check` with a `game` or `table`) answers that verdict and `SeatDeck.warnings` the same count. `IssueCode::liftable` is false for an unknown card, a ban, a commander that cannot lead and a command zone in a constructed deck.
- The engine knows "can be your commander" and partner kinds only from a card's rules, so such a deck can pass the report and be flagged by the engine.

Only a deck with no main-deck or command-zone card the database knows is refused (422 `deck_blocked`, issue `empty`).

## Highlighting

- Every card that is not `Verified` has an icon, a word (Read, From Forge, Unverified, Manual, Partial, Stale, Unplayable) and a colored edge, never color alone. The builder and deck list count them, filter "issues only", sort them first and say "N cards to read" where drafts wait.
- The builder lists each card played by hand with its state, reasons and a fix mark; the save bar names what stands in the way of saving (legality never does).
- Card preview: the oracle text with the unsupported clauses underlined and the reason beside it, and "Mark important to fix" ([web.md](web.md), Fix marks).
- Not-validated list (`/decks/unvalidated`, `/decks/$deckId/unvalidated`): each card that is not `Verified` with its quoted clauses and reasons, the decks that hold it, a state filter and "Copy as text"; the precon details quote the same clauses.
- Game: a card with clauses by hand carries the "By hand" mark for every seat and its prompt quotes only the unsupported clause.
- Lobby and precons: each deck shows its state with a breakdown, "N cards played by hand", "N cards to read" and a "Not legal" warning (the owner sees the list, other seats the count). Every play and take button stays enabled.
- `mtg-cli coverage-decks [--json]` lists, without account names, every card in a saved deck that the game does not play whole, most used first; `mtg-cli fix-marks` ranks fix marks ([server.md](server.md), Fix marks).

## Decisions

1. Saving runs the check; the check button stays for unsaved decks and pasted lists.
2. A deck with cards played by hand may be played, with a note to the table as a count ("Bo's deck: 3 cards played by hand"), never names, which would reveal the deck. A card's name, mark and clause appear once it is public.
3. The sideboard counts toward the state.
4. A precon is checked as `commander` when it has a commander, else `freeform`. Its state is the report of the moment, kept in an index ([server.md](server.md), Precons). Its warnings are the report's legality, or the engine's check in its format when that is clean. `playable` is false only for a precon with no card the database knows.
5. A deck never refuses a card: a banned or off-identity card, a wrong size and a card without rules are warnings or cards played by hand. At a Normal table a deck's commanders join its library. Any card may stand in the command zone; the check says why it cannot lead.
