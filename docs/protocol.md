# Protocol

Wire protocol of `mtg-protocol`: messages, per-seat views, hidden information and the sync contract. Engine types: [engine.md](engine.md); server behaviour: [server.md](server.md); field shapes: rustdoc of `crates/mtg-protocol/src/` and the generated types.

| Looking for | Section |
|---|---|
| Add or change a message, regenerate the bindings | [Messages](#messages) |
| What a view or a batch holds, and why | [State projection](#state-projection) |
| Who may see a card or an event; a new `Event` variant | [Visibility](#visibility) |
| Joining, sequence numbers, `Resync` | [Sync contract](#sync-contract) |
| Ready, the roster, chat | [Lobby](#lobby), [Talk](#talk) |
| Add a kind of decision: every place it needs | [A new decision](#a-new-decision) |
| The words of a question, clauses, groups of triggers | [Questions](#questions) |
| Costs, X, targets, stepping back, mana | [Costs and choices](#costs-and-choices), [Payments](#payments) |
| `Working`, `Error{Unfinished}` | [Long moves](#long-moves) |
| Undo a move or a pass | [Take-backs](#take-backs), [Going back](#going-back) |
| Auto-pass, yields, auto-skips, stops | [Pace of play](#pace-of-play) |
| Forecast of an answer | [Preview](#preview) |
| REST types and error codes | [REST bodies](#rest-bodies) |

## Messages

- `ClientMessage` and `ServerMessage` (`message.rs`) are flat JSON objects tagged with `type`. `PROTOCOL_VERSION` rides in `Join` and `Welcome`, and rises when a page of the version before could not read a message, which then asks its player to reload; `Join.phone` says whether the client is a phone ([server.md](server.md), Choice times).
- `Manual {action}` takes a `ManualAction` at any time, outside any decision ([server.md](server.md), Manual actions); `Answer` with `PriorityAction::Manual` takes one while holding priority. An action the state does not allow is `Error{IllegalAnswer}`.
- `Consult {to, advice}` advises a teammate on their opening decision under shared team turns (CR 805.3a); the team's seats only are told `Consulted {from, to, advice}`. Advice answers nothing.
- ts-rs writes the TypeScript bindings to `web/src/protocol/generated/`; `MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol bindings::` regenerates them and the drift test fails while they are stale. `mtg-core` and `mtg-engine` derive `TS` behind a `ts` feature only this crate enables.
- Optional fields are left out while empty or false (`field?:` in TypeScript), so a game that never uses a feature has an unchanged wire form; a client reads absence as the empty value.

## State projection

- `StateView` is what one seat may know: a `TableView` (turn, priority, players, zones, combat, forecast, result) plus `objects`. `StateView::for_player` is the only way a whole state leaves the server and builds the table with the same `TableView::of` as batches. `GameState` and raw `Event` are never sent.
- A spectator is a viewer past the last seat (`spectator_viewer(state)` = number of seats); its tables carry `spectator: true`. On the table's side it sees every public zone and event and no hidden card.
- A spectator on a player's side is a `Viewer` (`viewer.rs`): it sees with that seat's eyes, less every card owned or controlled by a player of `keeping` that the table's side does not show, and never a question, a forecast or a token of the hand panel ([watching.md](watching.md), Who may see hands).
  - `Join.side` and `WatchFrom{side}` choose the side, `Watching{side, table_only}` precedes the snapshot from it. `TableView.viewer` is the side, `TableView.hiding` lists who hides, for spectators only.
  - `HideHand{on}` and `HandHidden{on}` are a player's own switch. `Spectators{count, watchers}` tells everybody who watches from where, each by the account's `number` in the chat and with `sees_hands`.
  - `tests/it/watching_sides.rs` and the judge in `tests/it/common/sides.rs`, through which every hidden-information test projects, hold it.
- `project_events(before, events, viewers, from_seq)` returns one `EventBatch` per viewer:
  - `events`: one `EventView::Public | Hidden` per log event, for the log and animations; a client never folds them. A `TokenCreated` carries the token's name and no definition, since what it is stands in its object. The cause of an `AbilityTriggered` or an `AbilityPutOnStack` names its objects without their snapshots (`events::told`). A state-based move to the graveyard carries its `StateRule` for the log line.
  - `table`: the whole `TableView` after the batch, replacing the client's copy.
  - `objects`: visible objects that are new to the viewer or changed; `gone`: ids visible before and not after.
  - An object that equals an earlier one of the list in all but its id crosses the wire as `{id, like}` (`alike.rs`; `StateView.objects` too). The web writes it out as it reads a frame or a replay (`web/src/net/alike.ts`), so both ends hold whole lists; the benches read frames through `web/bench/lib/frame.mjs`.
  - `shown`: cards an event showed the viewer that it cannot see after the batch, as they were right after that event, and the permanents that came and left within the batch, so the log names them. `apply` ignores it.
- The object diff compares the viewer's objects before and after, never the events, since changes can name no object (a lord leaving, a new turn). The batch at `from_seq` 0 lists every visible object.
- `StateView::apply` is the reference fold: replace the table, upsert `objects`, remove `gone`, keep `objects` sorted by id; `from_first_batch` starts a view. The web port is `web/src/play/view.ts`.
- The server computes and sends what a client needs, never the client from events or rules: commander tax and lethal damage, `can_act`, `manual_owed`, `targets_legal`, worded abilities, forecasts, mulligan bottom counts.
- `CombatView.attackers` lists the declaring team's attackers to every seat once `attackers_declared` holds. Under shared team turns `AttackOptions.party.declared` hands the choices so far to the next player.
- `TableView.house_rules` is the creator's `HouseRules` ([engine.md](engine.md), House rules).
- `TurnView.round` starts at 1 and rises once every seat (team under shared turns) has had a turn; extra turns leave it. The client never counts turns itself.
- `ObjectView.manual` lists the clauses the engine does not run; `manual_owed` is the server's flag that holds the seat at its by-hand window ([server.md](server.md), Stops). `partial` tells `Partial` from `Manual`; `read` marks a card that runs on a player's read. `AbilityLeftToTable` and `ByHandDue` are public.
- `ObjectView.identity` (`CardIdentity {oracle_id, printing_id?}`) finds a card's picture and text; the view carries no URL. It reaches only viewers who identify the object. The server sets it from the database (`CardDefinition.identity`, never serialized, so deck fingerprints ignore it).
- `ObjectView.modifiers` (`modifiers.rs`) lists what changes the object now: each line an effect in words, its source and duration; alike lines from sources of one name add up with a `count`.
  - `sources` holds the source ids the viewer sees; an unidentifiable source reads "A face-down card" (id kept) or "A hidden card" (no id).
  - A card in hand or command zone and a spell on the stack add their cost changes by source (`cost_views`).
- What a resolved ability leaves behind (`mtg_engine::standing`) is public and left out while there is none:
  - on an object: `chosen` (`chosen_secretly` alone reaches the others while the choice is secret), `chosen_object`, `exiled_with` (the cards in exile linked to a permanent), `exiled_until` (on such a card, the permanent whose leaving returns it; public, so a face-down card has it too) and `playable` (who may play a card in exile, by what, until when, free or not; a permission that judges a face-down card is told only to who may look at it);
  - on a modifier: `ModifierView.players` (whom "can't attack" or "goaded by" is about). A `duration` is worded for the effect's controller; `by` names them where it says "your";
  - on the table: `PlayerView.dungeon` and `TableView.lasting` (delayed triggers with their words and the objects they name, then the rules that last with what they do: the sentences of the ability that set them). `PlayerEffect::CantCastSpells` covers every ban without an exception.
- An ability on the stack is its own `ObjectView` (`kind: Ability`, named after its source, with `targets`); a spell copy is `kind: Token` with `copy.of`. `targets_legal` mirrors `targets` and the resolution check.
- `CopyView.printed` is the name on the card of a permanent that copies another, with `printed_identity` for its picture; a token and a face-down permanent have none. `token_rules` are the triggered and static abilities of a token or an emblem without a printed card, in words.
- A trigger carries `TriggerView` (the players and identifiable objects its event was about, and an amount), so copies are told apart and group only when equal.
- An ability no object gives (the Ring, CR 701.54c) has origin `Granted(Ring)` on its events and `granter: Ring` on its `ObjectView`, with the Ring-bearer as source.
- `TableView.combat_forecast` is public, derived by `TableView::of` from `pending_combat_forecast`.
- `ObjectView.forecast` is the top stack item's `stack_forecast` ([engine.md](engine.md), Stack forecast): `{ subject: { Player } | { Object }, change }` lines, public, computed once per state (`forecast_cache.rs`, by fingerprint), absent elsewhere and when the result hangs on a choice, a hidden card or chance (`stack_forecast_view.rs`).
- The words of an ability depend on the ability alone and are worded once per server (`wording_memo.rs`, at most 16,384 kept for each writer), so a batch words only the abilities no earlier view showed. `view_wordings.rs` holds that the views equal those of wording every ability afresh.
- The options of attacks, blocks and damage carry what rules require or limit; the engine refuses a declaration that breaks them.
- A battle is attacked as `AttackTarget::Planeswalker(id)`; the client knows it by `types` and its `defense` counters.
- A loop shortcut arrives as its summary: the events a `LoopRepeated` sums are folded into table and objects but not listed, and `EventBatch.folded` counts them, so the next `from_seq` is `from_seq + events + folded`. `TableView.loop_draw` names a drawn loop's cards; `LoopOffered` reaches every seat as `HiddenEvent::LoopOffered` ([engine.md](engine.md), Loops).

## Visibility

- Libraries are counts; hands list cards to the owner and, with teams, to teammates (`team_hands`); battlefield, stack, exile, graveyards and command zones are public, except face-down cards. The view never carries the seed, RNG position or library order.
- `zone_is_visible` is the one zone rule for snapshots and batches; identification is judged per object (`Sight::look` in `project.rs`, via `GameState::may_look_at`), so face-down rules live in one place.
- A seat also identifies cards its resolution showed it and cards it is asked about (`GameState::is_shown_to`, `sight::offered_cards`): looked at, found, scried, revealed, and those of a pending `ChooseCards`, `OrderCards` or `Scry`. Such a library card stays in zone `Library`, in no zone list, and goes `gone` when the resolution or question ends or it moves. Snapshots and batches share this, so a reconnect mid-question sees the same. An owner learns nothing from another seat's look at its library.
- `PlayerView.mana_now` (`mana_tally.rs`) is the most mana the seat could spend now, the most of each kind and the parts it comes from; public and equal for every viewer, so what a hand could add is left out. `ManaWayView.by` names what others add to a use of a permanent.
- A library's revealed top is public (`PlayerView.revealed_top`); drawing it is still `HiddenEvent::CardDrawn` to others.
- `PlayerView.graveyard_goals` counts a graveyard for the cards that ask for it (`mtg_engine::pile_goals`: threshold, delirium and the like, by cards or card types). A card asks about its own player's graveyard, an opponent's or anyone's. Everyone sees those that face-up permanents and cards in the graveyard ask for; what a card in hand or in the command zone asks reaches its owner alone.
- House rules change only what is revealed (`zone_is_visible_in`, the engine's `revealed_top`): `open_hands` shows every hand and makes hand events whole (library order stays hidden); `team_hands` (on with teams unless false) shows a hand to its team alone (`GameState::sees_team_hand`); `revealed_library_top`; `open_decks` (on unless false) makes every list public in `DeckPictures`; `opening_hand_smoothing` shows the deal as `LibraryShuffled` then `HandDealt`; `mulligan_style` `vancouver` shows the scried card to that seat only.
- `redact` names every `Event` variant, so a new one forces a visibility decision. Classes:
  - Hidden even from the owner (library order): `MulliganTaken`, `LibraryShuffled`, `LibraryRefilled`.
  - Private to one seat: `LibraryLooked`, `HandLooked` (also to the hand's owner; logged before the choice a permanent asks for as it enters, `replace::r5504_look`), `CardsFound`, `Scried`, `Surveilled`; others get a `HiddenEvent` with counts. `R110ChoseSecretly` goes to its controller, others get `HiddenEvent::ChoiceMade`; `R110ChoiceRevealed` is public.
  - Whole only when all it names is visible: `ZoneChanged` (else `HiddenEvent::ZoneChanged` with zones and cause), `ChoiceMade` (always whole to the answerer), `StepDone`.
  - Whole only when its card is visible: `AbilityTriggered`, `AbilityPutOnStack` of a trigger, `TriggerRemoved`, `DelayedTriggerCreated`, `AbilityLeftToTable`.
  - An ability whose source is in a hand or library names that card when it goes on the stack, as at a table; `hidden_info.rs` allows exactly those.
  - `ManualAction` is public except a `Move` the viewer cannot see into (`HiddenEvent::ManualMove`) and `ArrangeTop`/`Tutor` (`ManualArrange`, `ManualTutor`).
  - Public: `TookBack` (a name, no id) and every other event, such as life, counters, tokens, mana, `Entered`, `Attached`, `Revealed` and other ability and resolution events.
- A seat controlling another (CR 722) sees what that seat sees while it lasts (`zone_is_visible_in`, `GameState::sees_for`); `TurnView.controlled_by` is public.
- A card a reveal named is known to all, so a choice among revealed cards is whole. A keyword granted to a card in hand shows in its `keywords` to the owner alone.
- Face-down objects (foretold, hidden, sealed, face-down spells and creatures, manifest, cloak) are listed for every seat. A sealed card (`ZoneCause::Sealed`, CR 406.3) is seen by no one unless a `LookAtExiled` rule names the seat. The seat that may look gets the whole view with `face_down`; others get owner, controller and zone only, plus a face-down creature's 2/2 (or listed) power and toughness. A card put face down is judged by its controller after the move (`ZoneCause::enters_under`).
- Phasing, prepared, Room doors, merged permanents, counters, attachments, day/night, extra turns, monarch, initiative and speed are public. The last three are each an object of their holder's command zone, whose abilities show on the stack under its name.
- Attraction and Contraption decks are counts, their shuffles hidden events; lights, the sprocket marker and a Contraption's `sprocket` are public; the junkyard is the face-up part of the command zone.
- A Delves Satchel (its owner's `castable` offers its cards like a hand) and sticker sheets are public.
- A companion exists publicly; its `name` goes to the owner, and to all once revealed.
- `DeckPictures { cards, decks }` (`pictures.rs`) lists cards a client may preload: its own commanders, companion and starting cards, others' commanders and companions, and whole public lists (`open_decks`, or an unchanged precon: `ChosenDeck::public_list`, `DeckNote.public`). A spectator gets the public ones. A deck without pictures is listed by its names; the message is left out only where there is neither a card nor a list.
- `CardsSeen { cards }` (`seen.rs`) marks the cards of those lists that everybody has seen this game: `SeenCard { seat, name, identity, count }`, the whole count each time, 0 takes a mark back. It follows a `DeckPictures`, which starts the marks anew, and then each batch that changes one. The marks are read from what a spectator from the table's side is shown, so every seat is told the same; a second copy that may be the first one again is not counted, and neither a hand nor the order of a library can be read from them.
  - `decks` holds one `SeatList` per seat (`whole` by `ListGroup`, else commanders and companion) with the tokens listed cards make (`TokenPicture`).
  - It is sent after the opening batch and after every sync snapshot, and omitted when no card has a picture.
- A drawn card arrives in full, a card shuffled away goes `gone`, and a card that stays hidden appears nowhere: another seat's draw changes only a count.
- Tests: `tests/it/hidden_info.rs` plays seeded 2–4 seat bot games with unique names and scans every batch and snapshot for hidden names and ids, with planted controls; numeric keys are skipped only when listed in `SCALAR_KEYS`. Each view family has a `*_view.rs` or `*_hidden.rs` test at 2–4 seats and for a spectator; team tables play with team hands on and off (`common::is_hidden_in`, `team_hands_view.rs`).

## Sync contract

- A socket opens with `/ws/{game}/{token}` (a seat's link) or `/ws/{game}` with the `mtg_session` cookie, checked before the upgrade under the `Origin` check. `Join` must name the address's game; `Welcome.player` says which seat opened. A client never names its seat.
- It sends the batch, then the `Decision` it leads to, only to the seat it names; answers with a stale `DecisionId` are rejected.
- Client rule: start from the `Snapshot`, `apply` each `Events` in order. The next `from_seq` is the snapshot's `seq`, then `from_seq + events.len()` (plus `folded`). Any other value: send `Resync` and apply nothing until the new `Snapshot`.
- `Snapshot.log` holds the latest events (at most `SNAPSHOT_LOG`) as the seat saw them; event `i` is at `seq - log.len() + i`. `project_window` replays to build it, with `names` (objects the seat saw that the state no longer names, `SNAPSHOT_NAMES`) and `hosts` (the replaced host of each attach event). The web merges it with `mergeHistory` and never animates a snapshot.
- A seat joining the lobby gets `Welcome` and the roster and starts from `from_seq` 0; one joining a running game gets `Welcome`, `Snapshot` and its pending `Decision`.
- Decision ids restart at 1 after a resume; a fresh `Decision` always follows the snapshot.
- Tests: `tests/it/sync.rs` checks every folded view equals `StateView::for_player` after every answer. `transcript.rs` and `preview_fixture.rs` write the fixtures in `web/src/protocol/fixtures/` (`MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol transcript::`); `play()` mirrors the actor's message order, so change them together.

## Lobby

- `Ready`/`NotReady` toggle the seat's readiness, ignored once the game runs. Decks are chosen over REST, never the socket, and a seat without one cannot be ready.
- `Lobby { seats, needed, teams? }` goes after `Welcome` and to everyone on every change; the starting `Ready` is answered by the opening `Events`.
- A seat's `deck` is `SeatDeck {name, format, manual_cards}`: never a card name ([deck-check.md](deck-check.md), Decisions).

## Talk

What people may say, and the limits: [chat.md](chat.md). Nothing of it is an event of the game or changes `seq`.

- A spectator may send `Chat{text, calls}`, `ChatGif{gif}`, `ChatReact{line, emoji, on}` and `TableReact{emoji, about}`, and beside `WatchFrom` and `Resync` nothing else. `calls` names whom the writer picked from the list; the server finds the names in the text and sends them as `calls`.
- The answer to a line is `Chat(ChatLine)`: a rising `line` number, `by` (`ChatPerson`: a seat, a watcher's number or `Gone`, the name at that time, `sees_hands`) and the text; `from` repeats the seat for an older page.
- `ChatReacted{line, reactions}` is all of a line's reactions after a change; `TableReacted{emoji, by, about}` is a moment and is not repeated to who joins later.
- `ChatRoom` (the last lines, `you` for a spectator's own number, `gif_key` where the server has one) follows a join. `ChatRefused{reason}` goes to the sender alone.

## Decisions

- Every decision of a spell or ability carries `source` and has an `Answer` of the same name. Prompt text (`text`, `wording`) is written by the server in card words.
- `Decision.player` is the seat that answers: a controller (CR 722) answers its controlled player's decisions; the engine keeps whom it is about (`Engine::decision_owned`).
- `Cancel` backs out of a cast with no event (needs `can_cancel`); `Undo` also undoes the mana abilities activated just before, and the seat gets a `rewound` `Snapshot`. A trigger cannot be backed out of; its `ChooseTargets` answers `Remove` (CR 603.3d). A cancelled payment sends only a fresh `Priority` decision; an unpaid cast is never logged.
- Playing something the offer leaves out gets `Error{IllegalAnswer}` with a `refusal` to that seat alone. `AnnouncementRewound.why` reaches only the player; others get the hidden form.
- In the opening every seat gets its own `Decision` at once, without a clock; `PlayerView.mulligan` is public.
- `ChooseReplacement` goes to the affected player when two or more replacements apply; a replaced event is never logged. `ReplacementCandidate.result` says what each choice leads to: the event replayed with that choice first and every order of the others after it ("Put 5 or 6 +1/+1 counters."), empty where the outcomes are not to be told in a few words.

**Clocks** ([server.md](server.md), Response clocks).

- `Decision.deadline_ms` is the time left at sending (a duration); omitted with no clock. At zero the server answers through the normal path, so the client drops the prompt and expects a batch.
- `Decision.show_after_ms` is when the countdown appears. Clock and countdown depend on kind and seat, never on whether the seat can act.
- An extension is spent at the deadline: the same `Decision` (same id) comes again with a new `deadline_ms`, and everyone gets `Bank { seat, bank }`.
- `PlayerView.connected`, `bank`, `turn_time_ms` and `turn_time_running` are public, written by the server and never logged. `Presence { seat, connected, deadline_ms? }` goes to the others when a seat gains its first or loses its last connection, and for an away seat when it gets a decision or an extension.

**The offer at priority.** Only the holder gets options; details name only public objects.

- `PriorityOptions.unplayable` lists each card the holder could play that the offer leaves out, with a reason and detail (`why`); `inactive` does the same for activated abilities. `Why::Counters` gives the kind, the number an ability needs and the number its permanent has.
- `PriorityOptions.undo_mana` lists sources tapped for mana since the holder last did anything else, each with a `refusal` if it cannot be undone; `PriorityAction::UndoMana(source)` undoes one, rewinds every viewer and logs `ManaUndone` ([engine.md](engine.md), Undoing mana).
- `ActivatedView.mana` marks a mana ability; `announced` marks one activated at priority (`r281_at_priority`), offered in `PriorityOptions.abilities` and while paying (`PayChoice::Activate`). `keyword` is the printed keyword line (`Keyword::shown_name`).

### A new decision

A kind of decision is one piece of work with its web support:

1. Engine: a `DecisionKind` with its legal options and an `Answer` of the same name (`decision.rs`, `choose/<kind>.rs`), and what a halted or passing seat answers.
2. Wire: `source` and words written by the server ([Questions](#questions)); then the bindings (`MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol bindings::`). `PROTOCOL_VERSION` rises when a page of the version before cannot read it ([Messages](#messages)).
3. Server: its clock and what is answered at zero ([server.md](server.md), Response clocks). The match over kinds in `pace.rs` does not compile without it.
4. Web: `prompt/kinds/<Kind>.tsx` and its entry in `prompt/registry.ts`, which does not compile without one; `kinds.test.tsx` refuses a stand-in ([web.md](web.md), Prompts).
5. Bots: `mtg-testkit/src/bot.rs` and `brain/choices.rs`.
6. Tests: a table test, a fuzz campaign over a deck that asks it, and a hidden-information case if it can leak ([engine.md](engine.md), Verification).

### Questions

`Decision.asking` (`AskingView::in_game`) names what asks and holds the question in the card's words. It is absent for priority, combat, the opening hand and trigger order.

- **What asks**: `stack` (with `resolving`), `source` (while seen), `name`, `identity`, `ability`, `cause` (while face up on battlefield or stack, `entered`) and `run` (the triggers put on the stack together, with `index` and `done`). `TriggerEntry` carries `text` and `cause` the same way.
- **The clause**: `text` (`rules_words`) with `clause`, UTF-16 offsets of the asked clause. For a target these are its own words, found in its mode's line (`TargetOptions.mode`) after the words of the targets before it; else `resolve::asked_at`, `asked_clause`.
  - `foreign` marks a question not in the source's words (`YesNoOptions.foreign`): a rule such as a commander's return, a cast a resolution offers, new targets for a spell. Nothing is marked then.
  - A spell or ability being announced has its `text` and `clause` before it is on the stack (`Engine::announced_now`): a trigger that asks its targets, an activation, a spell as the face it is cast as, an Aura ("Enchant target creature.").
- **One answer for several questions**: `as_one` (`times`, `cards`, `most_yes`, `then`) says that this question and the next ones belong together and take one `Answer::AsOne` ([engine.md](engine.md), One question); `places` names the two places of a search parted with it (`Then::Split`).
- **Targets of several kinds**: `later` holds the targets the same spell or ability asks for after the question, each with its `options`, its own `question`, its `clause` of the rules text and `apart`, the questions whose targets it may not name again. One `Answer::AsOne` holds a `ChooseTargets` for the question and for each of `later`, in that order. A page that does not read `later` answers one question after the other.
- **What a payment puts at stake**: `at_stake` lists the cards and abilities of the seat that one way to pay leaves it mana for and another does not (`object`, `costs`, `ability`); the page judges the payment as it stands. Left out where there is nothing such.
- **A may with its cards**: a `YesNo` whose `as_one.then` is `Cards` takes `Answer::AsOne` of a yes and a `ChooseCards`, or a plain no. A page that does not read it says yes and is asked for the cards.
- **A choice with its target**: a `ChooseMode` or `ChooseOption` whose `as_one.then` is `Choices` lists the choices that lead to a target (`ChoiceTargets`: the answer and its `options`) and takes `Answer::AsOne` of the choice and a `ChooseTargets`, or the choice alone.
- **A cost and its target**: a `ChooseCards` whose `as_one.then` is `Target` takes `Answer::AsOne` of the card that pays and a `ChooseTargets`, or the card alone.
- **Equal triggers**: `same` counts the equal triggers that ask this question, this one included; left out for a question that stands alone. `ClientMessage::AnswerSame {decision, answer}` answers it for all of them; `Answer` answers this one. The number is sent to the seat that answers and counts only triggers every seat sees.
- **The question** (`question.rs`): `question` is the sentence of the marked clause as something to do ("Destroy target artifact"), with "Deal damage ..." for "this deals damage ...". It is absent where the decision's own `text` says as much.
- **Yes and No**: `yes` is the verb for the Yes of a `YesNo` ("Draw a card"), shorter where a button has no room. `no` stands beside it where No does something of its own (the other pile, under instead of on top, into the hand instead of cast, what an unpaid cost lets happen: "Let them draw", `consequence.rs`), and each then says what it does. A pile is the names the seat sees, a hidden card a count; `piles` has the cards of both, that of Yes first.
- **Options**: `gives` holds what each option gives where the options are words of the card ("Khans", "Dragons"), in their order.
- All of this comes from words the seat already reads, so it names nothing hidden; a target is named only as `ObjectView` shows it to the seat.

How the words are made:

- A question names what its words go back to (`naming.rs`): the engine says which object, player and number the asked effect means (`mtg_engine::resolve::meant`), and "that card", "it", "that player", "that many" and a settled X are written as "Serra Angel", "seat 2", "3". Only what the question has not said before is named, never a card its seat may not see; a number that can still change stands as "(3 now)".
- A choice says what it pays for or is kept for (`question.rs`).
  - The cards of a cost: "Sacrifice a creature to cast Fling.", or the first sentence of the ability it pays for ("Tap another untapped creature you control to put charge counters equal to its power on Adagia."); "to use the ability of X" where that says too little.
  - What the card keeps as it enters or resolves, a type, a color, a name, a player, an X: the sentence of the card that reads it ("Choose a creature type: other creatures you control of the chosen type get +1/+1.").
  - A price of entering untapped: "Pay 2 life so that Steam Vents enters untapped?", whose No is "Enter tapped". A list of deeds: "Choose what Elspeth Conquers Death does.". A process that opens with a payment: "Pay {B} to repeat this process?".
- The abilities a keyword or the frame gives, on no line of the card, have the words of `frame_words.rs` (champion, warp, a defeated Siege, station, partner with) or, for the triggers a keyword adds, of its reminder text (`keyword_words.rs`: cascade, mentor, replicate, persist). An ability a line makes as it resolves ("When you do, ...") has the words of its sentence (`PrintedLines::of`).
- A "you may" is asked in the writer's words, else in the printed line, else in words made from its effects; asked of another player it speaks to that player ("Have seat 1 draw a card?"), and "unless" asks for the deed that prevents the rest ("Sacrifice that artifact?").
- A delayed trigger has the sentence of the line that sets it up (`PrintedLines::later`), also when an activated ability, a mode or a die result does.
- A line of a card without the writer's words shows the printed line it was compiled from (`CardDefinition.printed_line`, `printed_mode`), which two rules may share ("enters or dies", the chapters "I, II"); a line with neither has `unworded` and says "Use its ability.", never its place.

### Costs and choices

What a player reads before choosing: what X can still be, what each choice costs, and why something cannot be chosen.

- **X**: `NumberOptions.x_left` (how many times a cost is paid) and `CostsOptions.x_left` (`CostsX`, a set of optional costs) say the most X can still be after each answer, while an X of the mana cost follows and is paid with the mana left; no entry where no X follows. An X that only 0 is left for is asked all the same (`min` and `max` 0, "X is 0: no mana is left for it.") while the cast can be taken back.
- **Totals**: `CostsOptions.totals` is the whole mana cost, taxes and reductions included, with each set of optional costs (each alone and each two of the first ten when there are more than four) and with each barred cost alone. While an X is open it holds only the sets that cannot be paid with an X of 0.
- **Barred**: `OptionOptions.barred` and `CostsOptions.barred` list what the card has and cannot be chosen now: the option or cost, its place (`at`, the place among all options; `index`, the cost's), a `Why` and the least mana more that pays (`short`). An answer names only what `options` and `optional` hold, by its place there. `CostsOptions.without` says why no cost at all is no choice. `UnplayableCard.options` does the same for each way or face of a card that cannot be played, `ModeOptions.barred` for modes (`ModeBar`: `Used`, `NoTarget`, `XTarget` with the most X that can be paid for, none of which gives the mode its targets, `Cost`).
- **Targets**: `TargetOptions.ce7_why` (`Ce7Fewer`) says why fewer targets are offered than the card allows: what the player can pay for (`PaidFor`), the only ones with which the spell can be cast now (`OnlyNow`), or that the others add more to the cost than the player can pay (`Ce8Taxed`). `TargetOptions.keeps`: choosing no target keeps the one the spell or ability has (a copy, a spell whose targets may change), so whether and which is one question. `TargetOptions.barred` lists the targets that would leave a later one nothing legal to take (CR 601.2c), each with the words of what is missing (`wants`); no answer may name them.

### Long moves

- A move that computes for about a second is announced to every connected client, spectators included, with `Working{stage: Started}`; `Done` follows when it is finished and `GaveUp` when it was taken back. A client that joins meanwhile waits for the end.
- A move given up changes nothing: no event is sent, its seat hears `Error{Unfinished}`, and every pending decision is sent again under its own id with the lost time added to its clock. A preview that is given up answers with no forecast. If the move was already saved it stands: `Done` comes with a `Snapshot`.
- `Error{Unfinished}` without a `Working` before it: the table is still busy with an earlier move and did not try this one.

### Take-backs

- `TakeBack` asks to undo the seat's last cast, activation or land play; `TakeBackOffer {offer}` says what that is (`None` when nothing). A refusal goes to the asker as `TakeBackRefused {reason}` ([engine.md](engine.md), Take-backs).
- `TakeBackAsked` goes to all, waiting seats answer `TakeBackVote {approve}`, and `TakeBackEnded {offer, outcome}` closes it (`Approved`, `Declined {by}`, `TimedOut {by}`, `Withdrawn`).
- Approval cuts the log: every viewer gets a `rewound` `Snapshot` whose log replaces its own from the first position on, then the public `TookBack {player, kind, name}` (a name, never an id).

### Going back

- `GoBack` takes back the seat's passes to the step `GoBackOffer {offer}` names; `GoBackRefused {reason}` (a `GoBackRefusal`, [engine.md](engine.md), Going back) goes to the asker.
- Others who passed since vote as for a take-back (`GoBackAsked`, `GoBackVote`, `CancelGoBack`, `GoBackEnded` with a `TakeBackOutcome`). It cuts the log the same way and logs `WentBack {player, step, active}`.

### Payments

- A cost's picks are asked before targets (an X counted from targets after), so `TargetOptions.paid` and `CardsOptions.targeted` can mark what the other took. Both only inform.
- `Answer::Undo` backs out at any question with `can_cancel` (`DecisionKind::can_undo`); `ChooseOption` and `ChooseCards` of a cost have only it. Elsewhere it is refused (`NotOffered`).
- `Answer::Back(n)` goes back to a step of the announcement: its first `n` answers stand and the next question comes as a new `Decision`, with nothing else sent to anyone ([engine.md](engine.md), Announcement).
- The same answer goes back to an earlier pile of a player who separates cards into piles; `AskingView.steps` has the piles made.
- `Decision.asking.steps` lists what the seat answered so far, in order, as `AnnouncedStep {back?, chose}` (`StepChoice`). A press on a step sends its `back`; a step without one has no way back. An answer another seat gave is no step.
- `PayOptions.can_cancel` allows `PayChoice::Cancel`; `PayChoice::Complete(Payment)` sends a partial payment for the engine to finish; a rejected answer leaves the decision pending.
- `PayOptions.proposal` is the payment the game would make (`mana::propose`, present while `auto_available`), laid out from the start to confirm or change. `PayOptions.ability` names the ability paid for.
- Restricted and lasting mana are public facts; convoke, improvise and delve are offered beside the sources ([engine.md](engine.md), Payment).
- The cast that pays life for Phyrexian mana starts with a public `LifePaid`.
- A value chosen as an additional cost travels in `Choices.cost_taken.r110_chosen`; `SpellCast`'s line names it and the permanent keeps it.

## Pace of play

### Auto-pass

- `AutoPass { enabled }` maps to Full Control `Held` (false) or `Off` (true), reported as `FullControl`; `Welcome.auto_pass` is true unless `Held`.
- A client never relies on seeing every priority window: outside Full Control the server asks only at the seat's windows ([server.md](server.md), Windows). Passes for a seat that cannot act in combat or over a stack come in their own batch after a wait ([server.md](server.md), Dwell), so pace tells nothing.

### Yields

- `Yield { until }` (`Resolve`, `EndOfTurn`, `MyTurn`, `MyTurnThrough`) passes for the seat until something happens; `CancelYield` ends it, a new `Yield` replaces it. Yielded `Priority` decisions are answered with a pass and never sent.
- It ends when an opponent puts a new object on the stack (for `Resolve`, any object), the target is reached (empty stack, a new turn, a new own turn), the seat holds a stop at a window, or the seat leaves or the game ends. Other decisions are always sent and keep the yield.
- `MyTurnThrough` passes through objects and stops; it ends at the start of the seat's (team's) own turn, on `Manual` or `TakeBack`, or by the general ends. Single-answer decisions are answered (`sole_answer`).
- End rules read the table only, never what the seat could do. `Resolve` over an empty stack ends at once.
- Yields live in memory per seat; a resumed game has none. Out of the game, in Full Control, or with the game not running gets `Error{BadMessage}`.
- `Yielding { until }` reports every change (`Welcome.yielding` at join), after the step's events and before the next `Decision`; a client seeing a yield drops its shown `Priority`.

### Auto-skips

The settings of `AutoChoices`; when the server applies each is in [server.md](server.md), Windows and Stops, Full Control and yields.

- `skip_triggers` passes at once with any triggered ability on top of the stack.
- `show_payment` asks also a payment that can be made in one way only, which is made at once otherwise.
- `pay_settled` ("Pay for me when nothing I hold needs the mana") makes the payment after the dwell where no other payment leaves the seat more of what it holds ([server.md](server.md), Stops, Full Control and yields).
- `skip_idle` ("Skip stops with nothing new to do") asks at a lasting stop only a seat that can act, and passes for the seat's own second main phase while nothing happened since its first and nobody had an attack to choose; a one-turn stop asks as ever ([server.md](server.md), Windows).
- `auto_pay` answers `PayMana` with `Auto` whenever plain mana pays; otherwise `PayOptions.asked` (`AskedWhy`) says what more it needs (`NoPayment` when none). `auto_pay_all` pays those too unless it would take the last life.
- `stack_stops` (`StackStops`, default `All`) picks the top objects the seat is asked at: `All`; `Answerable` (its own only while something it could do may be a response to a spell or ability on the stack, and every other); `Opponents`; or `Aimed` (an opponent's that targets the seat, a teammate or what they control or own). `Opponents` and `Aimed` read controller and targets only and pass at once; `Answerable` reads what the seat could do and passes after the dwell.

Rules for single abilities:

- `AutoYield { object }` passes for the rest of the game while an ability with that key (source name and words) is on top.
- `AutoSkip { rule }` answers the seat's own trigger questions: `Answer { ability, yes }` for a yes/no about its source (No when Yes cannot be paid), `Order { triggers }` for that exact set of `TriggerKey`s. A rule replaces the one with the same `AutoSkip::key`; `CancelAutoSkip` removes it. Orders outside 2..=`MAX_ORDER_TRIGGERS` or past `MAX_AUTO_SKIPS` rules get `Error{BadMessage}`.
- Rules key only public facts and never answer a question a hidden card could decide (`YesNoOptions::unseen`) or a commander's return. `AutoSkips { rules }` reports the list (`Welcome.auto_skips`); rules live per seat for one game; Full Control asks anyway and keeps them.

### Stops and Full Control

- `Stop { side, step, keep }` (`Own`/`Opponent`; `keep` lasting vs one turn) is set by `SetStop { side, step, on, keep }`, one per side and step; `Untap` and `Cleanup` are refused.
- `FullControl { mode }` (`Off`, `NextWindow` until one pass, `Held`) sets how much the seat plays by hand. `EndTurnByHand { on }` and `AutoChoices { choices }` (`order_triggers`, `assign_damage`, `smart_stops`) are set the same way.
- `Stops`, `FullControl` and the other settings are reported on every change, after the step's events and before the `Decision`; a no-op gets silence. `Welcome` carries them at join. They live per seat from the lobby on, survive reconnects, and are lost on resume, on leaving or at game end (later requests get `Error{BadMessage}`).
- `PriorityView.team` lists teammates holding their team's priority who have not passed; each asked one gets its own priority decision ([engine.md](engine.md), Teams).
- A seat is asked for priority before it holds it, while the seats before it still wait or think (`docs/server.md`, Waiting side by side): the `Decision` reads like any other. `Withdrawn { decision, played }` goes to that seat alone when the question counts no more, since another seat did something first; `played` says that it had answered with a play, which was not made. A pass that was taken back this way is asked for again.
- `PassHeld { held }` tells a seat that the table holds the pass it gave before it had priority, and when it does no more; `TakeBackPass` takes it back and the seat is asked again. A `TakeBackPass` that comes too late does nothing. Nobody else is told of either.
- `Deciding { seats }` tells everyone whom the game waits for and the decision kind (`DecidingView`), never options; it names the seat or the team that holds priority, not those asked ahead of it; a passed-for window reads as `Priority`, and so does every question of a spell or ability its seat is still announcing (`DeclareAttackers` and `DeclareBlockers` for the payment of an attack or block), so no step or step back shows. Never stored.
- `PlayerView.effects` lists rules in force on a player and its keywords, `sources` the objects behind them; both public.
- The web saves these settings per account (`UserPrefs`; [server.md](server.md), Account preferences) or in `localStorage` for a guest (`play/flowPrefs.ts`, `play/usePrefsSync.ts`). At `Welcome` it sends the settings the server lacks, `FullControl Held` while held (never `Off`), and `LoadAutoYields { yields }` (at most `MAX_AUTO_YIELDS`); every `AutoYields` report is saved back.
- Quick cast: clicking an instant or flash card with no decision showing sends `FullControl { NextWindow }` and casts at the next `Priority` if it is `castable`; the table learns nothing (`pace_leak.rs`).

## Preview

- `Preview { decision, answer }` asks what an answer to the pending DeclareAttackers or DeclareBlockers would do in combat damage; `Forecast { decision, forecast, changes }` replies (`Engine::preview_forecast`), equal to the `combat_forecast` after the real answer.
- A spell's `ChooseTargets` answer is previewed too (`Engine::preview_targets`): `forecast` null and `changes` the stack forecast with those targets.
- Exactly one `Forecast` answers each `Preview`, in order, to the asker; null when none can be given (not pending, refused, too fast). A preview never produces an `Error` and reveals nothing the seat could not learn by answering.
- A client keeps the reply to its latest request and drops stale ones; a `BadMessage` reply means the server has no previews and the client stops asking.

## REST bodies

The REST endpoints use the types of `mtg_protocol::rest` (`rest/*.rs`), so the web gets them from the bindings.

- Bodies refuse unknown fields; passwords print as `<redacted>` in `Debug`; a `Joined` never prints its token.
- Each family has an error-code type (`AuthErrorCode`, `DeckErrorCode` and the like) with snake_case `error`, `as_str` and `ALL`; a test keeps serde, `as_str` and the generated union equal.
- Limits (name and password lengths, deck, import, page and note sizes) are constants of `mtg_protocol::rest`; the web repeats them for forms and the server judges.
- Timestamps are `YYYY-MM-DDTHH:MM:SSZ`; lists that show an age send `age_secs`.
- A deck is named by stored id, a built-in id, or `PRECON_DECK_PREFIX` (`precon:`) plus code. A deck check names a `game` or a `table` (`TableRules`), never both.
- `RANDOM_PRECON_DECK` and `RANDOM_OWN_DECK` name a drawn deck ([server.md](server.md), Choosing a deck); `DecksRevealed { decks }` tells the real names at the start.
- A deck with no known card answers `DeckBlockedBody` (`empty`); legality never refuses a deck ([deck-check.md](deck-check.md), Decisions). `SeatDeck.warnings` counts broken table rules, never which.
- `rest/stats.rs` holds the player statistics ([player-stats.md](player-stats.md), Facts), each answer with the `version` of its definitions.
- Lobby rows and `GameInfo` carry no token, code or link; seat tokens travel as `Authorization: Bearer <token>`. `POST /api/games` has a hand-written body (`web/src/net/api.ts`); an out-of-range `house_rules` value is 400 `invalid_request` naming the `field`.
- Picture endpoints answer bytes ([server.md](server.md), Pictures): `404 no_image` (draw the text face), `502 image_unavailable`. Clients never load Scryfall links from `ImageLinks` directly.
