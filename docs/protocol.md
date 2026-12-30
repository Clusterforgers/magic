# Protocol

Wire protocol of `mtg-protocol`: messages, per-seat views, hidden information and the sync contract. Engine types: [engine.md](engine.md); server behaviour: [server.md](server.md); field shapes: rustdoc of `crates/mtg-protocol/src/` and the generated types.

## Messages

- `ClientMessage` and `ServerMessage` (`message.rs`) are flat JSON objects tagged with `type`. `PROTOCOL_VERSION` rides in `Join` and `Welcome`, and rises when a page of the version before could not read a message, which then asks its player to reload; `Join.phone` says whether the client is a phone ([server.md](server.md), Choice times).
- `Manual {action}` takes a `ManualAction` at any time, outside any decision ([server.md](server.md), Manual actions); `Answer` with `PriorityAction::Manual` takes one while holding priority. An action the state does not allow is `Error{IllegalAnswer}`.
- `Consult {to, advice}` advises a teammate on their opening decision under shared team turns (CR 805.3a); the team's seats only are told `Consulted {from, to, advice}`. Advice answers nothing.
- ts-rs writes the TypeScript bindings to `web/src/protocol/generated/`; `MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol bindings::` regenerates them and the drift test fails while they are stale. `mtg-core` and `mtg-engine` derive `TS` behind a `ts` feature only this crate enables.
- Optional fields are left out while empty or false (`field?:` in TypeScript), so a game that never uses a feature has an unchanged wire form; a client reads absence as the empty value.

## State projection

- `StateView` is what one seat may know: a `TableView` (turn, priority, players, zones, combat, forecast, result) plus `objects`. `StateView::for_player` is the only way a whole state leaves the server and builds the table with the same `TableView::of` as batches. `GameState` and raw `Event` are never sent.
- A spectator is a viewer past the last seat (`spectator_viewer(state)` = number of seats); its tables carry `spectator: true`. On the table's side it sees every public zone and event and no hidden card (no hand unless hands are open, no teammate's hand, library counts only).
- A spectator on a player's side is a `Viewer` (`viewer.rs`): it sees with that seat's eyes, less every card owned or controlled by a player of `keeping` that the table's side does not show, and never a question, a forecast or a token of the hand panel. `TableView.viewer` is the side, `TableView.hiding` lists who hides, for spectators only. `Join.side` and `WatchFrom{side}` choose the side, `Watching{side, table_only}` precedes the snapshot from it, `HideHand{on}` and `HandHidden{on}` are a player's own switch, and `Spectators{count, watchers}` tells everybody who watches from where, each by the account's `number` in the chat and with `sees_hands` ([watching.md](watching.md)). `tests/it/watching_sides.rs` and the judge in `tests/it/common/sides.rs`, through which every hidden-information test projects, hold it.
- `project_events(before, events, viewers, from_seq)` returns one `EventBatch` per viewer:
  - `events`: one `EventView::Public | Hidden` per log event, for the log and animations; a client never folds them. A `TokenCreated` carries the token's name and no definition, since what it is stands in its object, and the cause of an `AbilityTriggered` or an `AbilityPutOnStack` names its objects without their snapshots (`events::told`). A state-based move to the graveyard carries its `StateRule` for the log line.
  - `table`: the whole `TableView` after the batch, replacing the client's copy.
  - `objects`: visible objects that are new to the viewer or changed; `gone`: ids visible before and not after. An object that equals an earlier one of the list in all but its id crosses the wire as `{id, like}` (`alike.rs`; `StateView.objects` too); the web writes it out as it reads a frame or a replay (`web/src/net/alike.ts`), so both ends hold whole lists; the benches read frames through `web/bench/lib/frame.mjs`.
  - `shown`: cards an event showed the viewer that it cannot see after the batch, as they were right after that event, and the permanents that came and left within the batch, so the log names them. `apply` ignores it.
- The object diff compares the viewer's objects before and after, never the events, since changes can name no object (a lord leaving, a new turn). The batch at `from_seq` 0 lists every visible object.
- `StateView::apply` is the reference fold: replace the table, upsert `objects`, remove `gone`, keep `objects` sorted by id; `from_first_batch` starts a view. The web port is `web/src/play/view.ts`.
- The server computes and sends what a client needs, never the client from events or rules: commander tax, damage and `PlayerView.commander_lethal`, `can_act`, `manual_owed`, `summoning_sick`, `targets_legal`, worded `activated` abilities with `ways`, `gives`, `combat_forecast`, `forecast`, mulligan bottom counts.
- `CombatView.attackers` lists the declaring team's attackers to every seat once `attackers_declared` holds. Under shared team turns `AttackOptions.party.declared` hands the choices so far to the next player, and the one `AttackersDeclared` fills the view.
- `TableView.house_rules` is the creator's `HouseRules` ([engine.md](engine.md), House rules). `timers` (`relaxed` default, `quick`, `off`) names the clock lengths; `CreateDelve.timers` sets it for every fight of a run.
- `TurnView.round` is the engine's `TurnState::round`: from 1, up once every seat (team under shared turns) has had a turn; extra turns leave it. The client never counts turns itself.
- `ObjectView.manual` lists the clauses the engine does not run; `manual_owed` is the server's flag that holds the seat at its by-hand window ([server.md](server.md), Stops). `partial` tells `Partial` from `Manual`; `read` marks a card that runs on a player's read. `AbilityLeftToTable` and `ByHandDue` are public.
- `ObjectView.identity` (`CardIdentity {oracle_id, printing_id?}`) finds a card's picture and text; the view carries no URL. It reaches only viewers who identify the object. The server sets it from the database (`CardDefinition.identity`, never serialized, so deck fingerprints ignore it).
- `ObjectView.modifiers` (`modifiers.rs`) lists what changes the object now: each line an effect in words, its source and duration; alike lines from sources of one name add up with a `count`. `sources` holds the source ids the viewer sees; an unidentifiable source reads "A face-down card" (id kept) or "A hidden card" (no id). A card in hand or command zone and a spell on the stack add their cost changes by source (`cost_views`, the engine's `cost_changes_by_source`).
- What a resolved ability leaves behind (`mtg_engine::standing`) is public and left out while there is none: `ObjectView.chosen` (`chosen_secretly` alone reaches the others while the choice is secret) and `chosen_object`, `exiled_with` (the cards in exile linked to a permanent), `exiled_until` (on such a card, the permanent whose leaving returns it; public, so a face-down card has it too), `playable` (who may play a card in exile, by what, until when, free or not; a permission that judges a face-down card is told only to who may look at it), `ModifierView.players` (whom "can't attack" or "goaded by" is about), `PlayerView.dungeon` and `TableView.lasting` (delayed triggers with their words and the objects they name, then the rules that last with what they do: the sentences of the ability that set them). A `duration` is worded for the effect's controller; `by` names them where it says "your". `PlayerEffect::CantCastSpells` covers every ban without an exception.
- An ability on the stack is its own `ObjectView` (`kind: Ability`, named after its source, with `targets`); a spell copy is `kind: Token` with `copy.of`. `CopyView.printed` is the name on the card of a permanent that copies another; with `printed_identity` for its picture; a token and a face-down permanent have none. `token_rules` are the triggered and static abilities of a token or an emblem without a printed card, in words. `targets_legal` mirrors `targets` and the resolution check. A trigger carries `TriggerView` (the players and identifiable objects its event was about, and an amount), so copies are told apart and group only when equal.
- An ability no object gives (the Ring, CR 701.54c) has origin `Granted(Ring { player, level })` on its events and `TriggerEntry`, and its `ObjectView` has `granter: Ring { level }`, name "The Ring", source the Ring-bearer and the Ring's wording.
- `TableView.combat_forecast` is public, derived by `TableView::of` from `pending_combat_forecast`. `CreatureForecast.dealt` (0) and `CombatForecast.attacked` (empty) are optional.
- `ObjectView.forecast` is the top stack item's `stack_forecast` ([engine.md](engine.md), Stack forecast): `{ subject: { Player } | { Object }, change }` lines, public, computed once per state (`forecast_cache.rs`, by fingerprint), absent elsewhere and when the result hangs on a choice, a hidden card or chance (`stack_forecast_view.rs`).
- The words of an ability (`ObjectView.activated`, a granted ability's modifier, an ability on the stack, a token offer's `rules`) depend on the ability alone and are worded once per server (`wording_memo.rs`, by value, at most 16,384 kept for each writer): a batch words only the abilities no earlier view showed, and the views are those of wording every ability afresh (`view_wordings.rs`).
- `DamageOptions`, `BlockOptions` and `AttackOptions` carry what rules require or limit (lethal damage, minimum blockers, required and most attackers); the engine refuses a declaration that breaks them.
- A battle is attacked as `AttackTarget::Planeswalker(id)`; the client knows it by `types`, its defense is its `defense` counters, and `ObjectView.protector` is public. A Siege's library search identifies cards to the searcher alone (`invasion_search_hidden.rs`).
- A loop shortcut arrives as its summary: the events a `LoopRepeated` sums are folded into table and objects but not listed, and `EventBatch.folded` counts them, so the next `from_seq` is `from_seq + events + folded`. `TableView.loop_draw` names a drawn loop's cards; `LoopOffered` reaches every seat as `HiddenEvent::LoopOffered` ([engine.md](engine.md), Loops).

## Visibility

- Libraries are counts; hands list cards to the owner and, with teams, to teammates (`team_hands`); battlefield, stack, exile, graveyards and command zones are public, except face-down cards. The view never carries the seed, RNG position or library order.
- `zone_is_visible` is the one zone rule for snapshots and batches; identification is judged per object (`Sight::look` in `project.rs`, via `GameState::may_look_at`), so face-down rules live in one place.
- A seat also identifies cards its resolution showed it and cards it is asked about (`GameState::is_shown_to`, `sight::offered_cards`): looked at, found, scried, revealed, and those of a pending `ChooseCards`, `OrderCards` or `Scry`. Such a library card stays in zone `Library`, in no zone list, and goes `gone` when the resolution or question ends or it moves. Snapshots and batches share this, so a reconnect mid-question sees the same. An owner learns nothing from another seat's look at its library.
- `PlayerView.mana_now` (`mana_tally.rs`) is the most mana the seat could spend now, the most of each kind and the parts it comes from; public and equal for every viewer, so what a hand could add is left out. `ManaWayView.by` names what others add to a use of a permanent.
- A library's revealed top is public (`PlayerView.revealed_top`); drawing it is still `HiddenEvent::CardDrawn` to others.
- `PlayerView.graveyard_goals` counts a graveyard for the cards that ask for it (`mtg_engine::pile_goals`: threshold, delirium and the like, by cards or card types). A card asks about its own player's graveyard, an opponent's or anyone's. Everyone sees those that face-up permanents and cards in the graveyard ask for; what a card in hand or in the command zone asks reaches its owner alone.
- House rules change only what is revealed (`zone_is_visible_in`, the engine's `revealed_top`): `open_hands` shows every hand and makes hand events whole (library order stays hidden); `team_hands` (on with teams unless false) shows a hand to its team alone (`GameState::sees_team_hand`); `revealed_library_top`; `open_decks` makes every list public in `DeckPictures`; `opening_hand_smoothing` shows the deal as `LibraryShuffled` then `HandDealt`; `mulligan_style` `vancouver` shows the scried card to that seat only.
- `redact` names every `Event` variant, so a new one forces a visibility decision. Classes:
  - Hidden even from the owner (library order): `MulliganTaken`, `LibraryShuffled`, `LibraryRefilled`.
  - Private to one seat: `LibraryLooked`, `HandLooked` (also to the hand's owner), `CardsFound`, `Scried`, `Surveilled`; others get a `HiddenEvent` with counts. `R110ChoseSecretly` goes to its controller, others get `HiddenEvent::ChoiceMade`; `R110ChoiceRevealed` is public.
  - Whole only when all it names is visible: `ZoneChanged` (else `HiddenEvent::ZoneChanged` with zones and cause), `ChoiceMade` (always whole to the answerer), `StepDone`.
  - Whole only when its card is visible: `AbilityTriggered`, `AbilityPutOnStack` of a trigger, `TriggerRemoved`, `DelayedTriggerCreated`, `AbilityLeftToTable`.
  - An ability whose source is in a hand or library names that card when it goes on the stack, as at a table; `hidden_info.rs` allows exactly those.
  - `ManualAction` is public except a `Move` the viewer cannot see into (`HiddenEvent::ManualMove`) and `ArrangeTop`/`Tutor` (`ManualArrange`, `ManualTutor`).
  - Public: `TookBack` (a name, no id), other ability and resolution events, life, counters, tokens, `Entered`, `Attached`, `Paired`, mana, `Revealed`, `Crewed` and the like.
- A seat controlling another (CR 722) sees what that seat sees while it lasts (`zone_is_visible_in`, `GameState::sees_for`); `TurnView.controlled_by` is public.
- A card a reveal named is known to all, so a choice among revealed cards is whole. A keyword granted to a card in hand shows in its `keywords` to the owner alone.
- Face-down objects (foretold, hidden, sealed, face-down spells and creatures, manifest, cloak) are listed for every seat. A sealed card (`ZoneCause::Sealed`, CR 406.3) is seen by no one unless a `LookAtExiled` rule names the seat. The seat that may look gets the whole view with `face_down`; others get owner, controller and zone only, plus a face-down creature's 2/2 (or listed) power and toughness. A card put face down is judged by its controller after the move (`ZoneCause::enters_under`).
- Phasing, prepared, Room doors, merged permanents, counters, attachments, monarch, initiative, speed (each an object of its holder's command zone, whose abilities show on the stack under its name), day/night, extra turns, commander and player counters are public.
- Attraction and Contraption decks are counts (`PlayerView.attraction_deck`, `contraption_deck`), their shuffles `HiddenEvent::AttractionDeckShuffled` and `P170bContraptionDeckShuffled`; lights, the sprocket marker and a Contraption's `sprocket` are public; the junkyard is the face-up part of the command zone.
- A Delves Satchel is public (`PlayerView.satchel`), its owner's `castable` offers its cards like a hand. Sticker sheets (`PlayerView.sticker_sheets`, `ObjectView.stickers`) and their events are public.
- A companion exists publicly; its `name` goes to the owner and to all once revealed. `CompanionBrought` is public.
- `DeckPictures { cards, decks }` (`pictures.rs`) lists cards a client may preload: its own commanders, companion and starting cards, others' commanders and companions, and whole public lists (`open_decks`, or an unchanged precon: `ChosenDeck::public_list`, `DeckNote.public`); a spectator gets public ones. `decks` holds one `SeatList` per seat (`whole` by `ListGroup`, else commanders and companion) with the tokens listed cards make (`TokenPicture` via `manual_tokens::made_by`). Sent after the opening batch and after every sync snapshot; omitted when no card has a picture.
- A drawn card arrives in full, a card shuffled away goes `gone`, and a card that stays hidden appears nowhere: another seat's draw changes only a count.
- Tests: `tests/it/hidden_info.rs` plays seeded 2–4 seat bot games with unique names and scans every batch and snapshot for hidden names and ids, with planted controls; numeric keys are skipped only when listed in `SCALAR_KEYS`. Each view family has a `*_view.rs` or `*_hidden.rs` test at 2–4 seats and for a spectator; team tables play with team hands on and off (`common::is_hidden_in`, `team_hands_view.rs`).

## Sync contract

- A socket opens with `/ws/{game}/{token}` (a seat's link) or `/ws/{game}` with the `mtg_session` cookie, checked before the upgrade under the `Origin` check. `Join` must name the address's game; `Welcome.player` says which seat opened. A client never names its seat.
- The server projects from the state before the batch and folds the events over a clone for the state after.
- It sends the batch, then the `Decision` it leads to, only to the seat it names; answers with a stale `DecisionId` are rejected.
- Client rule: start from the `Snapshot`, `apply` each `Events` in order. The next `from_seq` is the snapshot's `seq`, then `from_seq + events.len()` (plus `folded`). Any other value: send `Resync` and apply nothing until the new `Snapshot`.
- `Snapshot.log` holds the latest events (at most `SNAPSHOT_LOG`) as the seat saw them; event `i` is at `seq - log.len() + i`. `project_window` replays to build it, with `names` (objects the seat saw that the state no longer names, `SNAPSHOT_NAMES`) and `hosts` (the replaced host of each attach event). The web merges it with `mergeHistory` and never animates a snapshot.
- A seat joining the lobby gets `Welcome` and the roster and starts from `from_seq` 0; one joining a running game gets `Welcome`, `Snapshot` and its pending `Decision`.
- Decision ids restart at 1 after a resume; a fresh `Decision` always follows the snapshot.
- Tests: `tests/it/sync.rs` checks every folded view equals `StateView::for_player` after every answer. `transcript.rs` and `preview_fixture.rs` write the fixtures in `web/src/protocol/fixtures/` (`MTG_UPDATE_BINDINGS=1 cargo test -p mtg-protocol transcript::`); `play()` mirrors the actor's message order, so change them together.

## Lobby

- `Ready`/`NotReady` toggle the seat's readiness, ignored once the game runs. A seat without a deck cannot be ready (`Error{BadMessage}`); decks are chosen over REST, never the socket.
- `Lobby { seats, needed, teams? }` goes after `Welcome` and to everyone on every change; a no-op sends nothing, and the starting `Ready` is answered by the opening `Events`.
- A seat's `deck` is `SeatDeck {name, format, manual_cards}`: never a card name ([deck-check.md](deck-check.md), Decisions).

## Talk

- A spectator may send `Chat{text, calls}`, `ChatGif{gif}`, `ChatReact{line, emoji, on}` and `TableReact{emoji, about}` and nothing else. `calls` names whom the writer picked from the list; the server finds the names in the text and sends them as `calls`. `ChatReacted{line, reactions}` is all of a line's reactions after a change; `TableReacted{emoji, by, about}` is a moment and kept nowhere. The answer to a line is `Chat(ChatLine)`: a rising `line` number, `by` (`ChatPerson`: a seat, a watcher's number or `Gone`, the name at that time, `sees_hands`) and the text; `from` repeats the seat for an older page. `ChatRoom` (the last lines, `you` for a spectator's own number) with `gif_key` where the server has one, follows a join, `Spectators` says who watches and can be called, `ChatRefused{reason}` goes to the sender alone. Nothing of it is an event of the game or changes `seq`.

## Decisions

- Every decision of a spell or ability carries `source` and has an `Answer` of the same name. Prompt text (`text`, `wording`) is written by the server in card words.
- `Cancel` backs out of a cast with no event (needs `can_cancel`); `Undo` also undoes the mana abilities activated just before, and the seat gets a `rewound` `Snapshot`. A trigger cannot be backed out of; its `ChooseTargets` answers `Remove` (CR 603.3d). A cancelled payment sends only a fresh `Priority` decision; an unpaid cast is never logged.
- `Decision.player` is the seat that answers: a controller (CR 722) answers its controlled player's decisions; the engine keeps whom it is about (`Engine::decision_owned`).
- `ChooseReplacement` goes to the affected player when two or more replacements apply; a replaced event is never logged.
- `PriorityOptions.unplayable` lists each card the holder could play that the offer leaves out, with a reason and detail (`why`); `inactive` does the same for activated abilities. Only the holder gets options; details name only public objects. `Why::Counters` gives the kind, the number an ability needs and the number its permanent has.
- `PriorityOptions.undo_mana` lists sources tapped for mana since the holder last did anything else, each with a `refusal` if it cannot be undone; `PriorityAction::UndoMana(source)` undoes one, rewinds every viewer and logs `ManaUndone` ([engine.md](engine.md), Undoing mana).
- `ActivatedView.mana` marks a mana ability; `announced` marks one activated at priority (`r281_at_priority`), offered in `PriorityOptions.abilities` and while paying (`PayChoice::Activate`). `keyword` is the printed keyword line (`Keyword::shown_name`).
- Playing something the offer leaves out gets `Error{IllegalAnswer}` with a `refusal` to that seat alone. `AnnouncementRewound.why` reaches only the player; others get the hidden form.
- In the opening every seat gets its own `Decision` and clock at once; `PlayerView.mulligan` is public.
- `Decision.deadline_ms` is the time left at sending (a duration); omitted with no clock (`HouseRules.timers` `off`). Kinds and lengths: [server.md](server.md), Response clocks. The priority clock ignores `can_act`. At zero the server answers through the normal path (pass, no blocks, keep), so the client drops the prompt and expects a batch.
- `Decision.show_after_ms` (`MTG_CLOCK_GRACE_SECS`) is when the countdown appears; it depends on kind and seat, never on whether the seat can act.
- `Decision.asking` (`AskingView::in_game`) names what asks: `stack` (with `resolving`), `source` (while seen), `name`, `identity`, `ability`, `text` (`rules_words`) with `clause` (UTF-16 offsets of the asked clause: a target's own words, found in its mode's line (`TargetOptions.mode`) after the words of the targets before it; else `resolve::asked_at`, `asked_clause`), `foreign` (a question not in the source's words, `YesNoOptions.foreign`: a rule such as a commander's return, a cast a resolution offers, new targets for a spell; nothing is marked), `cause` (while face up on battlefield or stack, `entered`) and `run` (the triggers put on the stack together, with `index` and `done`). `as_one` (`times`, `cards`, `most_yes`, `then`) says that this question and the next ones belong together and take one `Answer::AsOne` ([engine.md](engine.md), One question); `places` names the two places of a search parted with it (`Then::Split`). Absent for priority, combat, the opening hand and trigger order.
- `AskingView.same` counts the equal triggers that ask this question, this one included; left out for a question that stands alone. `ClientMessage::AnswerSame {decision, answer}` answers it for all of them; `Answer` answers this one. The number is sent to the seat that answers and counts only triggers every seat sees.
- `CostsOptions.totals` is the whole mana cost with each set of optional costs (each alone and each two of the first ten when there are more than four) and with each barred cost alone, taxes and reductions included; while an X is open it holds only the sets that cannot be paid with an X of 0. `OptionOptions.barred` and `CostsOptions.barred` list what the card has and cannot be chosen now: the option or cost, its place (`at`, the place among all options; `index`, the cost's), a `Why` and the least mana more that pays (`short`); an answer names only what `options` and `optional` hold, by its place there. `CostsOptions.without` says why no cost at all is no choice. `UnplayableCard.options` does the same for each way or face of a card that cannot be played. `ModeOptions.barred` lists the modes that cannot be chosen with a `ModeBar` (`Used`, `NoTarget`, `Cost`).
- A spell or ability being announced has its `text` and `clause` before it is on the stack (`Engine::announced_now`): a trigger that asks its targets, an activation, a spell as the face it is cast as, an Aura ("Enchant target creature.").
- `TargetOptions.ce7_why` (`Ce7Fewer`) says why fewer targets are offered than the card allows: what the player can pay for (`PaidFor`), the only ones with which the spell can be cast now (`OnlyNow`), or that the others add more to the cost than the player can pay (`Ce8Taxed`).
- `TargetOptions.keeps`: choosing no target keeps the one the spell or ability has (a copy, a spell whose targets may change), so whether and which is one question.
- `asking.question` is the question in the card's words (`question.rs`): the sentence of the marked clause as something to do ("Destroy target artifact"), with "Deal damage ..." for "this deals damage ...". It is absent where the decision's own `text` says as much. `asking.yes` is the verb for the Yes of a `YesNo` ("Draw a card"), shorter where a button has no room; `asking.no` stands beside it where No does something of its own (the other pile, under instead of on top, into the hand instead of cast, what an unpaid cost lets happen: "Let them draw", `consequence.rs`), and each then says what it does. A pile is the names the seat sees, a hidden card a count; `asking.piles` has the cards of both, that of Yes first. All come from words the seat already reads, so they name nothing hidden; a target is named only as `ObjectView` shows it to the seat.
- A question names what its words go back to (`naming.rs`): the engine says which object, player and number the asked effect means (`mtg_engine::resolve::meant`), and "that card", "it", "that player", "that many" and a settled X are written as "Serra Angel", "seat 2", "3". Only what the question has not said before is named, never a card its seat may not see; a number that can still change stands as "(3 now)".
- A line of a card without the writer's words shows the printed line it was compiled from (`CardDefinition.printed_line`, `printed_mode`), which two rules may share ("enters or dies", the chapters "I, II"); a line with neither has `unworded` and says "Use its ability.", never its place.
- `ReplacementCandidate.result` says what each choice leads to: the event replayed with that choice first and every order of the others after it ("Put 5 or 6 +1/+1 counters."), empty where the outcomes are not to be told in a few words. `TriggerEntry` carries `text` and `cause` the same way.
- An extension is spent at the deadline: the same `Decision` (same id) comes again with a new `deadline_ms`, and everyone gets `Bank { seat, bank }`. `PlayerView.bank`, `turn_time_ms` and `turn_time_running` are public and written by the server.
- `PlayerView.connected` is public and never stored or logged. `Presence { seat, connected, deadline_ms? }` goes to the others when a seat gains its first or loses its last connection, and for an away seat when it gets a decision or an extension.

### Long moves

- A move that computes for about a second is announced to every connected client, spectators included, with `Working{stage: Started}`; `Done` follows when it is finished and `GaveUp` when it was taken back. A client that joins meanwhile waits for the end.
- A move given up changes nothing: no event is sent, its seat hears `Error{Unfinished}`, and every pending decision is sent again under its own id with the lost time added to its clock. A preview that is given up answers with no forecast. If the move was already saved it stands: `Done` comes with a `Snapshot`.
- `Error{Unfinished}` without a `Working` before it: the table is still busy with an earlier move and did not try this one.

### Take-backs

- `TakeBack` asks to undo the seat's last cast, activation or land play; `TakeBackOffer {offer}` says what that is (`None` when nothing). `TakeBackAsked {offer, waiting, deadline_ms}` goes to all, waiting seats answer `TakeBackVote {approve}`, and `TakeBackEnded {offer, outcome}` closes it (`Approved`, `Declined {by}`, `TimedOut {by}`, `Withdrawn`). `TakeBackRefused {reason}` carries a `TakeBackRefusal` ([engine.md](engine.md), Take-backs).
- Approval cuts the log: every viewer gets a `rewound` `Snapshot` whose log replaces its own from the first position on, then the public `TookBack {player, kind, name}` (a name, never an id).

### Going back

- `GoBack` takes back the seat's passes to the step `GoBackOffer {offer}` names; `GoBackRefused {reason}` (a `GoBackRefusal`, [engine.md](engine.md), Going back) goes to the asker.
- Others who passed since vote as for a take-back (`GoBackAsked`, `GoBackVote`, `CancelGoBack`, `GoBackEnded` with a `TakeBackOutcome`). It cuts the log the same way and logs `WentBack {player, step, active}`.

### Payments

- A cost's picks are asked before targets (an X counted from targets after), so `TargetOptions.paid` and `CardsOptions.targeted` can mark what the other took. Both only inform.
- `Answer::Undo` backs out at any question with `can_cancel` (`DecisionKind::can_undo`); `ChooseOption` and `ChooseCards` of a cost have only it. Elsewhere it is refused (`NotOffered`).
- `Answer::Back(n)` goes back to a step of the announcement: its first `n` answers stand and the next question comes as a new `Decision`, with nothing else sent to anyone. `Decision.asking.steps` lists what the seat answered so far as `AnnouncedStep {back?, chose}`, in order: a press on a step sends its `back`; a step without one has no way back ([engine.md](engine.md), Announcement). `chose` is a `StepChoice`: `Option`, `Costs` (labels, empty for none), `Times {cost, times}`, `Modes` (their words), `X`, `Number`, `Targets`, `Shares`, `Cards {cards, text}`. An answer another seat gave is no step.
- `PayOptions.can_cancel` allows `PayChoice::Cancel`; `PayChoice::Complete(Payment)` sends a partial payment for the engine to finish; a rejected answer leaves the decision pending.
- `PayOptions.proposal` is the payment the game would make (`mana::propose`, present while `auto_available`), laid out from the start to confirm or change. `PayOptions.ability` names the ability paid for.
- Restricted and lasting mana are public facts; convoke, improvise and delve are offered beside the sources ([engine.md](engine.md), Payment).
- Phyrexian life: `PayOptions.life` and `max_life`; the cast starts with a public `LifePaid`.
- A value chosen as an additional cost travels in `Choices.cost_taken.r110_chosen`; `SpellCast`'s line names it and the permanent keeps it.

## Pace of play

### Auto-pass

- `AutoPass { enabled }` maps to Full Control `Held` (false) or `Off` (true), reported as `FullControl`; `Welcome.auto_pass` is true unless `Held`.
- A client never relies on seeing every priority window: outside Full Control the server asks only at the seat's windows (`windows.rs`, [server.md](server.md), Stops). Passes for a seat that cannot act in combat or over a stack come in their own batch after a wait ([server.md](server.md), Dwell), so pace tells nothing.

### Yields

- `Yield { until }` (`Resolve`, `EndOfTurn`, `MyTurn`, `MyTurnThrough`) passes for the seat until something happens; `CancelYield` ends it, a new `Yield` replaces it. Yielded `Priority` decisions are answered with a pass and never sent.
- It ends when an opponent puts a new object on the stack (for `Resolve`, any object), the target is reached (empty stack, a new turn, a new own turn), the seat holds a stop at a window, or the seat leaves or the game ends. Other decisions are always sent and keep the yield.
- `MyTurnThrough` passes through objects and stops; it ends at the start of the seat's (team's) own turn, on `Manual` or `TakeBack`, or by the general ends. Single-answer decisions are answered (`sole_answer`).
- End rules read the table only, never what the seat could do (`yields.rs`). `Resolve` over an empty stack ends at once.
- Yields live in memory per seat; a resumed game has none. Out of the game, in Full Control, or with the game not running gets `Error{BadMessage}`.
- `Yielding { until }` reports every change (`Welcome.yielding` at join), after the step's events and before the next `Decision`; a client seeing a yield drops its shown `Priority`. A run of 500 passes in one step ends the yield.

### Auto-skips

- `AutoChoices.skip_triggers` passes at once with any triggered ability on top of the stack, out of Full Control; it reads the stack alone.
- `AutoChoices.show_payment` asks also a payment that can be made in one way only, which is made at once otherwise ([server.md](server.md), Windows).
- `AutoChoices.auto_pay` answers `PayMana` with `Auto` whenever plain mana pays ([server.md](server.md), Windows); otherwise `PayOptions.asked` (`AskedWhy`) says what more it needs (`NoPayment` when none). `auto_pay_all` pays those too unless it would take the last life (`pace::paid_anyway`).
- `AutoChoices.stack_stops` (`StackStops`, default `All`) picks the top objects the seat is asked at: `All`, `Opponents`, or `Aimed` (an opponent's that targets the seat, a teammate or what they control or own). It reads controller and targets only (`stack_stops.rs`).
- `AutoYield { object }` passes for the rest of the game while an ability with that key (source name and words) is on top ([server.md](server.md), Stops, Full Control and yields).
- `AutoSkip { rule }` answers the seat's own trigger questions: `Answer { ability, yes }` for a yes/no about its source (No when Yes cannot be paid), `Order { triggers }` for that exact set of `TriggerKey`s. A rule replaces the one with the same `AutoSkip::key`; `CancelAutoSkip` removes it. Orders outside 2..=`MAX_ORDER_TRIGGERS` or past `MAX_AUTO_SKIPS` rules get `Error{BadMessage}`.
- Rules key only public facts and never answer a question a hidden card could decide (`YesNoOptions::unseen`) or a commander's return. `AutoSkips { rules }` reports the list (`Welcome.auto_skips`); rules live per seat for one game; Full Control asks anyway and keeps them.

### Stops and Full Control

- `Stop { side, step, keep }` (`Own`/`Opponent`; `keep` lasting vs one turn) is set by `SetStop { side, step, on, keep }`, one per side and step; `Untap` and `Cleanup` are refused.
- `FullControl { mode }` (`Off`, `NextWindow` until one pass, `Held`) sets how much the seat plays by hand. `EndTurnByHand { on }` and `AutoChoices { choices }` (`order_triggers`, `assign_damage`, `smart_stops`) are set the same way.
- `Stops`, `FullControl` and the other settings are reported on every change, after the step's events and before the `Decision`; a no-op gets silence. `Welcome` carries them at join. They live per seat from the lobby on, survive reconnects, and are lost on resume, on leaving or at game end (later requests get `Error{BadMessage}`).
- The server asks a seat at every window in `NextWindow` and `Held`; at a stop whether it can act or not; at its own end step with end turn by hand; at default windows (own main phases, declare attackers and blockers, another seat's object on the stack) only if it can act; a Spirit at its haunt windows ([server.md](server.md), Windows). With `smart_stops` and no yield, a step where a permanent's ability can be used is a window. Elsewhere it passes, after the wait above except in its own main phase over an empty stack.
- `PriorityView.team` lists teammates holding their team's priority who have not passed; each asked one gets its own priority decision ([engine.md](engine.md), Teams).
- `Deciding { seats }` tells everyone whom the game waits for and the decision kind (`DecidingView`), never options; a passed-for window reads as `Priority`, and so does every question of a spell or ability its seat is still announcing (`DeclareAttackers` and `DeclareBlockers` for the payment of an attack or block), so no step or step back shows. Never stored.
- `PlayerView.effects` lists rules in force on a player and its keywords (`PlayerEffect`), `sources` the objects behind them (`PlayerEffectSourceView`, `player_effect_sources`); both public and omitted while empty.
- The web saves stops, end-turn choice, auto choices, `full_control_held` and `hand_sort` per account (`GET/PUT /api/me/prefs`, `UserPrefs`) or in `localStorage` for a guest (`play/flowPrefs.ts`, `play/usePrefsSync.ts`; `DEFAULT_STOPS` is own declare attackers and postcombat main). At `Welcome` it sends the settings the server lacks, `FullControl Held` while held (never `Off`), and `LoadAutoYields { yields }` (at most `MAX_AUTO_YIELDS`); every `AutoYields` report is saved back.
- Quick cast: clicking an instant or flash card with no decision showing sends `FullControl { NextWindow }` and casts at the next `Priority` if it is `castable`; the table learns nothing (`pace_leak.rs`).

## Preview

- `Preview { decision, answer }` asks what an answer to the pending DeclareAttackers or DeclareBlockers would do in combat damage; `Forecast { decision, forecast, changes }` replies (`Engine::preview_forecast`), equal to the `combat_forecast` after the real answer.
- A spell's `ChooseTargets` answer is previewed too (`Engine::preview_targets`): `forecast` null and `changes` the stack forecast with those targets.
- Exactly one `Forecast` answers each `Preview`, in order, to the asker; null when none can be given (not pending, refused, too fast). A preview never produces an `Error` and reveals nothing the seat could not learn by answering.
- A client keeps the reply to its latest request and drops stale ones; a `BadMessage` reply means the server has no previews and the client stops asking.

## REST bodies

The account, card, deck, precon, game-browser, preference and tournament endpoints use the types of `mtg_protocol::rest` (`rest/*.rs`), so the web gets them from the bindings.

- Bodies refuse unknown fields; passwords print as `<redacted>` in `Debug`; a `Joined` never prints its token.
- Each family has an error-code type (`AuthErrorCode`, `DeckErrorCode`, `LobbyErrorCode`, `DeckChoiceErrorCode`, `PreconErrorCode`) with snake_case `error`, `as_str` and `ALL`; a test keeps serde, `as_str` and the generated union equal.
- Limits (name and password lengths, deck, import, page and note sizes) are constants of `mtg_protocol::rest`; the web repeats them for forms and the server judges.
- Timestamps are `YYYY-MM-DDTHH:MM:SSZ`; lists that show an age send `age_secs`.
- A deck is named by stored id, a built-in id, or `PRECON_DECK_PREFIX` (`precon:`) plus code. A deck check names a `game` or a `table` (`TableRules`), never both.
- `RANDOM_PRECON_DECK` (`random:precon`) and `RANDOM_OWN_DECK` (`random:mine[:<group id>]`) name a drawn deck ([server.md](server.md), Choosing a deck); `DecksRevealed { decks }` tells the real names at the start.
- A deck with no known card answers `DeckBlockedBody` (`empty`); legality never refuses a deck. `SeatDeck.warnings` counts broken table rules, never which.
- A deck line's `by_hand` makes the game host the card as manual and the check report it `manual` (`ReportCard.by_hand`).
- `rest/stats.rs` holds the player statistics ([player-stats.md](player-stats.md), Facts), each answer with the `version` of its definitions. A game that is over and not counted yet is `404 not_counted` with `Retry-After`; `tests/fixtures/stats.json` is one answer of every kind.
- Lobby rows and `GameInfo` carry no token, code or link; seat tokens travel as `Authorization: Bearer <token>`. `POST /api/games` has a hand-written body (`web/src/net/api.ts`); an out-of-range `house_rules` value is 400 `invalid_request` naming the `field`.
- Picture endpoints answer bytes ([server.md](server.md), Pictures): `404 no_image` (draw the text face), `502 image_unavailable`. Clients never load Scryfall links from `ImageLinks` directly.
- `rest_*.rs` and `seat_deck.rs` in `tests/it/` check round trips, keys, error codes and bindings.
