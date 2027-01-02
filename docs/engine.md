# Engine

Design of `mtg-engine` (the rules engine): its invariants, the readings of the rules it takes and where each rule lives. Per-keyword and per-effect detail is in the code (`keywords/`, `resolve/prim/`, `announce/`) and its rustdoc; the card data in [cards-dsl.md](cards-dsl.md); the wire form in [protocol.md](protocol.md).

| Topic | Section |
|---|---|
| Where a new mechanic, decision or rule goes | [Shape](#shape), [House rules](#house-rules) |
| Teams, commanders, extra decks, Delves seats | [Teams](#teams), [Commander](#commander), [Companion](#companion), [Attractions](#attractions), [Contraptions](#contraptions), [Stickers](#stickers), [Campaign seats](#campaign-seats) |
| Replay, randomness, a restart | [Determinism and recovery](#determinism-and-recovery) |
| Undo, take back, go back a step | [Take-backs](#take-backs), [Undoing mana](#undoing-mana), [Going back](#going-back) |
| A card the engine cannot run; playing by hand | [Fail-soft resolution](#fail-soft-resolution), [By-hand lines](#by-hand-lines), [Manual actions](#manual-actions) |
| Paying a cost; what the automatic payment picks | [Mana costs](#mana-costs), [Payment](#payment), [Costs and mana abilities](#costs-and-mana-abilities) |
| What a player may do now, and why not | [Priority options](#priority-options), [Refusals](#refusals) |
| Announcing a spell or ability; the offer; stepping back | [Announcement](#announcement), [The way back](#the-way-back) |
| Resolving; last known information; faces, Auras, exile | [Spells and abilities](#spells-and-abilities) |
| Replacement effects, shields, triggers | [Replacement](#replacement), [Triggered abilities](#triggered-abilities) |
| Attacks, blocks, damage, keyword hooks | [Combat and keywords](#combat-and-keywords) |
| Layers, durations; when an event may skip working them out | [Continuous effects](#continuous-effects) |
| Copies, control, phasing, extra turns, restart | [Copies](#copies), [Control of players and spells](#control-of-players-and-spells), [Phasing](#phasing), [Extra turns and phases](#extra-turns-and-phases) |
| Rules cards change | [Rules of the game](#rules-of-the-game) |
| Infinite loops | [Loops](#loops) |
| Forecasts, why a player lost, amounts in the log | [Combat forecast](#combat-forecast), [Stack forecast](#stack-forecast), [Losing](#losing), [Counted amounts](#counted-amounts) |
| How it is tested; deviations from the rules | [Verification](#verification), [Rules coverage](#rules-coverage) |

## Shape

- `Engine::new` starts a game from a `GameSetup`, `resume` one from its setup and events, `apply` takes an answer and returns the events; `replay(setup, events)` rebuilds a state.
- One `Event` enum and one `apply_event` fold: the state is the fold of the events. Characteristics derive from base values plus continuous effects (layers) and are never mutated.
- A game has two or more seats (`PlayerId(u64)`), turns and priority run in APNAP order, and no player set is a fixed-width mask (`tests/game/many_seats.rs` plays 8 to 24 seats).
- Each `DecisionKind` carries its legal options and has an `Answer` of the same name; the code of a kind is `choose/<kind>.rs`.
- One question: what belongs together takes one answer, which the engine unfolds into the single answers, so state and log are the same and the single answers stay legal.
  - `TargetOptions.divide` (`announce/division.rs`) offers the amount with the targets (CR 601.2c, 601.2d); `TargetChoice::Shares` gives both, `TargetChoice::Targets` leads to `DivideAmount`. `lethal` is the least share that destroys each legal target.
  - `Engine::as_one` (`resolve/as_one.rs`) finds a run of equal `YesNo` or `ChooseOption` questions of one resolution: several mana, or the same choice about each of several cards. A run ends where another player answers, a payment asks for mana or something new is seen. `Answer::AsOne` holds one answer for each; `most_yes` is how many can be paid for.
  - `Engine::same_question` (`triggers/same.rs`) names a question that equal triggers ask one after the other: those that wait beside it for their choices on the way to the stack, or the ones under it on the stack that ask when they resolve. `SameQuestion` says how often it is asked (`times`), whether an answer may stand for another member's question (`takes`: the same kind, words and still legal) and whether the group still stands. A yes that costs more than mana makes no group. Each trigger still resolves by itself and each answer is logged on its own.
  - `AsOne.then` is the question an answer leads to at once, answered by a second answer or left to be asked: `Number` (how much, with whether to pay), `Targets` (the targets X counts, with X: `Pending::targets_of_x`, only where every X asks for exactly X targets among the same ones), `Cards` (the cards that pay an additional cost any number of times, with the number: `Pending::cards_of_times`, only where the cost is one card each time; the least and the numbers that cannot be paid go with them, and the cards an X of the cost counts are asked the same way; also the cards a yes leads to ("you may sacrifice a creature": `Engine::cards_of_yes`, which carries a yes out on a copy and takes the question after it only where nothing but the answer is logged between and every card is one the player sees outside a library, since a yes must open that one first), `Others` (the targets of the specifications after the one asked: `Pending::targets_after`, as far as none hangs on an earlier choice but for being another target, which `LaterTargets.apart` names; a target at random, one another player chooses and a shared amount end the run), `Split` (which cards of a search go to the first of two places), `Choices` (each mode or way to cast with the one target it leads to: `Pending::targets_of_choices` tries every choice on a copy, and one that leads to anything but a target or the payment leaves the question alone, as an optional cost does, since the same targets are there with it and without it), `Target` (the target after the one card a cost takes: `Pending::target_after_card`, only where no card the cost may take is a legal target and every card leads to the same targets). The engine takes the answers in the order of the rules, so X is announced before its targets (CR 601.2b, 601.2c). An answer of which one part is refused changes nothing.
- A search of several zones (`resolve/prim/search_zones.rs`) opens all of them. Which ones is asked only where a search of the library could cost its player something: a card they know lies in it, something triggers on the search or the shuffle, or another player's rule takes part.
- `choose::sole_answer` is the one answer the rules leave a question whose options every player sees (forced targets, the only mode or option, a No to an unpayable cost unless a hidden card decides: `YesNoOptions::unseen`); questions that can be backed out of have none. The table gives it out of Full Control ([server.md](server.md), Windows).
- `caps()` names the primitives the engine runs; `RUNS` in `caps.rs` is the one list, and a card is never Verified for a primitive not on it.
- `MulliganOptions` states the resolved mulligan costs so clients never compute them.
- The opening asks every seat at once (`Engine::decisions`, `mulligan::open_decisions`); `apply_for` takes answers in any order and a round waits for all. A final hand with an `Ability::OpeningHand` card then asks `ChooseCards` (CR 103.6, `OpeningCardsPlayed`).
- Seams for a new mechanic:
  - an `Effect` variant is `resolve/prim/<effect>.rs` with its `Caps` entry (one without an implementation is `ResolveError::Unsupported` with no entry, so its card is never offered);
  - a keyword is `keywords/<name>.rs`, read through `keywords_of`;
  - an `Event` comes with its fold and a `redact` rule;
  - replacement is `replace::process` in `Engine::commit`; a game with no replacement effect (`Possible.replacements`) passes batches unchanged.

## House rules

- `HouseRules` (`mtg-core`, `house.rs`) is what a creator sets in place of format values: an `Option` per rule (`None` keeps the format's), the deck relaxations (`deck`) and the `handicaps` list. Its rustdoc and `validate` are the rules and ranges; `validate` names the first field out of range (`HouseRuleError`), `validate_for(seats)` also checks handicap seats and teams.
- `GameSetup::validate` checks them (`SetupError::HouseRules`); they are copied into `GameState` and hashed, so a replay needs its setup.
- `RuleSet` (`GameState::ruleset`) is the format (`FormatRules`: `Normal`, `Commander`, or `Delve` for a boss fight) with house rules over it, and the one place the engine reads these values, never the trait; per-seat values read the handicap first. The free first mulligan follows the number of players (`format::free_first_mulligan`, CR 103.5c) but in `Delve`, whose heroes always have it; no format of its own is Brawl, so a Brawl table of two sets the rule. `max_mulligans` is at most hand size plus free mulligans.
- A new rule is one `HouseRules` field with its range in `validate`, one `RuleSet` method and its readers, a protocol and web entry, and a table test.
- What the names do not say: `turn_limit` lets the highest life win after a round, a tie draws; `deck` and `commanders_per_seat` relax `validate_seat`, and the legacy key `colour_identity` of `deck.color_identity` is still read; `attack_range` is `RuleSet::defending_seats`; `take_backs` is on unless false; `mulligan_style` `vancouver` is Paris plus scry 1; the open-information rules are in [protocol.md](protocol.md).
- `blocker_timer` (off unless true) and `timers` (`relaxed` default, `quick`, `off`; `RuleSet::timers`) are read by the server alone ([server.md](server.md), Response clocks).
- `TurnState::round` counts from 1 and rises when a turn opens a round (`GameState::opens_round`): every seat (or team, under shared turns) has had a turn. Extra turns do not advance it.
- Card rules on the same limits: `Rule::NoMaxHandSize`, `MaxHandSize`, `NoLegendRule`, `UntapDuring`, `UntapLimit` (`rmt4_untap_limit.rs`, CR 502.3) and `SkipDrawStep` (CR 614.10).

## Teams

Teams (CR 808, 810) are `HouseRules::teams` (`mtg-core`, `teams.rs`): a `TeamMode` and every seat's team, checked by `validate_for` (all seats assigned, two teams or more, no gaps, Two-Headed Giant two of two). The engine reads them in `teams.rs` on `GameState`.

- `sees_team_hand(viewer, owner)` holds for the owner's team while `RuleSet::team_hands` does; only the projection reads it.
- `is_opponent(a, b)` means "another team", and every opponent read goes through it (`Ref::Opponents`, targeting, hexproof, attack range, crimes, gifts, wins). Without teams each seat is a team.
- `RuleSet::game_result` ends the game when every remaining player is on one team: `GameResult::Team(n)`, earlier losers included (CR 808.6).
- Team consults on the opening (`tm1d_consult`, CR 805.3a): under shared team turns `GameState::tm1d_consulted` lists the living teammates a player may advise while they decide to keep or bottom cards, and `tm1d_check_advice` checks an `OpeningAdvice` (keep, mulligan, or exactly the owed cards of their hand). Advice answers nothing. The starting team declares keep or mulligan first, then each other team in turn order (`mulligan::declares_now`, CR 103.5d); the mulligans are taken together.
- `TeamMode::Teams` (N v N): own turns, priority and combat. Summoning sickness ends only at the controller's own turn (CR 302.6, `settle_permanents`), checked by the invariant checker after every `TurnBegan`.
- `TeamMode::TwoHeadedGiant` shares turns (CR 805): `is_active` holds for the active player's teammates (timing, "your turn", upkeep, draw); each untaps, draws, discards and plays its own lands. The turn passes to the next seat of another team; both attacked players defend and block for the team. Durations, delayed triggers, skipped steps and day and night read the turn the same way, and the blocks of a team trigger once, after both have declared.
- Priority by team (`Teams::shares_turns`): `GameState::priority_holders` is the holder plus teammates who have not passed; `Engine::decisions` asks each. A teammate's action is theirs and resets the team's passes; a team passes only once all its members have.
- `TeamMode::SharedTurns` (Delves) shares turns like Two-Headed Giant for teams of any size, but each player keeps own life and poison, defends only themself, and only a game of two skips the first draw. Each player counts the turn as theirs (`rmt8_count_turn`).
- Shared combat (`party_attacks`, CR 805.10b): the active team makes one combined attack, legal as a whole.
  - Each player in turn order declares their own creatures (`AttackOptions::party` shows earlier choices, limits reduced); each choice but the last is `AttackersChosen`, the last makes the one `AttackersDeclared`, checked whole (limits, requirements, costs, exert, bands, "attacks alone"). Each pays their own creatures' taxes (`attack_tax`, `R6400Share`).
  - A set illegal only together is refused (`AttackChoicesRefused`) and re-asked; after two refusals the engine declares the plain legal attack.
- Shared life (CR 810.9):
  - The total is `FormatRules::team_life` (30, Commander 60) or the table's starting life, no handicaps; the fold copies every change to teammates (`share_life`).
  - Setting the life of each player of a team sets the shared total once, through the player the team chooses (`fe1n_life::set`, a `ChooseOption` of its players asked of its first player named, CR 810.9d); teammates exchange no life totals (`fe1n_life::exchange`, CR 810.9e).
  - Poison counts together against 15 (CR 810.10); a rule against losing or winning holds for the team (`w17b_statics.rs`, CR 810.8a); a teammate's loss is the team's (CR 810.8a).

## Commander

`Commander` (`format/commander.rs`, CR 903) is a `FormatRules`; commanders and their counts are in `commanders.rs` and `GameState::commanders`.

- Setup: `PlayerSetup::commanders` (one or a pair) start in the command zone; a format without one refuses them. `FormatRules::validate_seat` gives one `DeckError` per rule broken ([deck-check.md](deck-check.md)).
- Partner keywords and `Rule.CanBeCommander` are deck-building rules; Partner with also adds a trigger. A pair's identity is the union.
- `CardDefinition::color_identity` is the union over faces of colour indicator, cost colours, mana symbols of run and by-hand rules text (reminder text excluded) and basic land types; a meld result adds its pieces' (`with_meld_identity`). A corpus test holds it equal to Scryfall's.
- Rules: 40 life, first draw skipped only at two players (CR 103.8), `Zone::Command(seat)`.
- A commander is an object id fixed at setup and kept through zone changes; tokens and copies are not commanders.
- Casting: `ways::of` offers it from the command zone at its type's timing; the tax (`commander_casts` × `RuleSet::commander_tax`) is an increase in `announce/modifiers.rs` before reductions.
- Return (CR 903.9): in a graveyard or exile it is a state-based `YesNo` after the legend rule (`ZoneChanged` to `Zone::Command` or `CommanderStayed`); to a hand or library, or drawn, it is a replacement candidate (`Origin::Commander`).
- Commander damage (CR 903.10a) counts combat damage per (commander, player) against `RuleSet::commander_damage`.

## Companion

A companion (CR 702.139, `companions.rs`) is named before the game and kept outside it; cards carry `Keyword::Companion(DeckCondition)`.

- `DeckCondition` has one evaluator (`DeckCondition::check`) for `FormatRules::validate_companion` and the deck check.
- The opening reveals companions after the first player is chosen. `PriorityAction::BringCompanion` ({3} at sorcery timing, no cost modifiers) logs `CompanionBrought`, without the stack.

## Attractions

Attractions (CR 717) live in `un33_attractions.rs`.

- The deck is face-down objects in the command zone, ordered by `GameState::attraction_deck` and shuffled after the libraries (CR 103.3a).
- Each active player of a shared team turn rolls to visit, in turn order, as the precombat main begins while controlling an Attraction (CR 505.5, 805.4).
- The junkyard (CR 717.6): an Attraction card going to a hand, library or graveyard goes to the command zone face up instead (`Origin::Junkyard`).

## Contraptions

Contraptions (Unstable release notes, no CR rule) live in `p170b_contraptions.rs`, whose docs hold the procedure.

- The deck is face-down objects in the command zone (`GameState::contraption_deck`), shuffled after sticker sheets are chosen.
- An empty deck assembles nothing. Each Steamflogger Boss replacement multiplies the count (`replace/p170b_assemble.rs`).
- The sprocket marker moves and the player cranks as the precombat main begins, after the roll to visit. At their end step they may move one Contraption to another sprocket. Each active player of a shared team turn does all of it, in turn order.
- The scrapheap follows the junkyard rule (`un33_attractions::junkyard`).

## Stickers

Stickers (CR 123) live in `un34_stickers.rs`.

- A sheet's text compiles into stickers (`compile/un34_sheets.rs`): a free name sticker per word of its name, three free art stickers, and one per "{TK}{TK} — ..." line; lines no reader joins read whole from `read/un34s_wholes.json`.
- With more than three sheets, the opening picks three at random (CR 103.2d).
- `up_to` N asks for one sticker at a time; the last name sticker's unique vowels feed `Amount::StickerVowels`. The player says after which word of the name a name sticker goes (CR 123.6b).
- Stickers stay with a card in every zone and apply through the layers on the battlefield: names in layer 3 (`GameState::name_of`), abilities in 6, power/toughness in 7b. `Modification::R114StickerAbilitiesOf` lends sticker abilities to another object.
- Sticker kicker (`Rule::R114StickerKicker`, `announce/r114_sticker_kick.rs`): each paid kick picks a sticker for the spell; others see the spell as kicked, it and its permanent do not.

## Campaign seats

Seat rules for Delves fights ([delves.md](delves.md)), set in `PlayerSetup`:

- `emblems`: command-zone emblems from the start (`emblem_definition`): relics, upgrades, boss cards. Cost modifiers work from them.
- `satchel` (`satchel.rs`): earned cards in the command zone, offered like cards in hand; once cast they never return. A boss's `satchel_reusable` cards return as they leave the stack or battlefield and cost {2} more per earlier cast (`SATCHEL_TAX`), added with the commander tax.
- `boss_sheet`: the boss's public record, read only by the view.
- `opening_lands`: the opening hand holds `OpeningLands` (`BOSS` 2 to 4) with no mulligan; a hand out of range swaps cards with the library, then shuffles.
- `spirit` (`spirits.rs`): a seat at 0 life with a living teammate becomes a Spirit: its cards outside library and command zone leave, it gets the haunt emblem and one ectoplasm. Opponents cannot attack or target it. `Effect::Revive` brings it back. A team with no living player loses.
- `phases` (`phases.rs`): the next phase emblem arrives as a state-based action at its life threshold (`PhaseBegan`).
- `schemes` (`schemes.rs`): after the lull, every `scheme_every`th boss turn sets the next scheme in motion as an emblem until the boss's next turn; the view shows it and the one after (the Omen).
- `leader` (`schemes.rs`): a minion loses with its leader.
- Spotlight (`spotlight.rs`, `spotlight_aim.rs`; [delves.md](delves.md), Spotlight), with Spirit seats and a boss side: spreads the boss side's pressure over the heroes. Boss seats never lose to commander damage.
- Rivalry (`rivalry.rs`): damage between players over the last two rounds; only bots read it ([bots.md](bots.md)).

## Determinism and recovery

- Random choices use a ChaCha8 substream keyed by (seed, counter in state); events carry results (a shuffle's order, a roll's result), so replay needs no RNG.
- A move that shuffles cards into a library shuffles it though no card goes there (CR 701.24): the library of an owner whose card has left, and of the player whose graveyard or hand the cards were to come from (`move_to::shuffling`).
- Every die spends one substream. `DieRolled` carries the result and the `natural` number. A rule that changes a roll applies as `RollDice` resolves (CR 706.2) and in payment for a cost's die (`CostItem::R114RollDie`); rules that ignore or reroll dice ask at every roll (`r706_dice.rs`).
- A coin flip (CR 705) asks the call (`ChoiceOption::Side`); `CoinFlipped` logs call, side and `won`. A flip that only looks for heads (`FlipCoin.heads`) asks no call and is neither won nor lost (`uncalled`, CR 705.2).
- A half-finished cast lives outside the state; backing out (`Answer::Undo`, or `Cancel` where `can_cancel`) drops it with no event ([The way back](#the-way-back), [Take-backs](#take-backs)).
- The log is shared by the copies of an engine (`engine/log.rs`): a copy holds only the events it adds, so looking ahead late in a long game costs what is played and not what was.
- Answers are validated before any mutation. A fold failure rolls back by replay; `checkpoint`/`restore` let the server undo a step it failed to persist.
- `concede` is legal any time (CR 104.3a): `PlayerLost { Conceded }`, for a teammate who shares the life total too (CR 810.8a), and normal elimination. The last player or team left wins at once, in the middle of a resolution too (CR 104.2a).
- A turn whose active player left goes on without one (CR 800.4): `active_player` is `None`, untap, draw, attacks and discard are skipped, priority starts with the next player (`active_or_next`); `TurnView.active_left` shows it.
- An ended duration stops applying at once; the later `EffectExpired` only prunes.

### Batches and state-based actions

- Failed draws are closed by the check that reads them (`FailedDrawsChecked`), so one lasts for one check (CR 704.5b, 704.7).
- A state-based move to the graveyard names its rule (`ZoneCause::StateBased(StateRule)`, `sba_rule_tests.rs`); a stored bare `"StateBased"` reads as `StateRule::Unnamed`.
- The world rule (`rul5_world.rs`, CR 704.5k) goes by the newest timestamp, of a copy effect if there is one; none stays when the newest became world permanents in one batch (`Ce8WorldsTogether`).
- Order of a graveyard (`ce8_graves.rs`, CR 404.3): the owner of two or more differently named cards put into one graveyard in one batch (`Ce8GraveTogether`), those of a merged permanent among them, orders them before the next instruction or check, batch by batch when several wait. Asked only in a game where a card reads that order (`Possible::ce8_graves`).
- Damage as one event (`deal_damage.rs`, CR 120.3): `DealDamage` steps side by side for one source are one instruction ("1 damage to each creature and each player"); the first deals them all, so lifelink gains once.

### Take-backs

- `take_back.rs` keeps the last action (`LastAction`: cast, activation or land play), its log position and generator position, starting at the mana abilities activated just before it (`ManaRun`).
- It stays on offer through passes and the player's own later questions and mana abilities; another player's action ends it (`OtherPlayerActed`), as does the player's own later action, a manual action or a concession (`MovedOn`).
- `Engine::take_back_offer(player)` names it (`TakeBackOffer`) or a `TakeBackRefusal`. What happened since refuses it by an exhaustive match over the events: a card drawn or revealed, a library searched or shuffled, anything random.
- `Engine::take_back(player)` rebuilds from the log before the action and logs `TookBack {player, kind, name}` (no object id).
- With `set_rewind_on_cancel` (set by the server), `Answer::Undo` after a `ManaRun` rewinds the run the same way, without a note.
- A rewind keeps the cut events for `restore`; `cut_since(checkpoint)` tells the server where the log was cut.

### Undoing mana

- `mana_undo.rs` (on whatever `take_backs` says; CR 605): each activation of the `ManaRun` is a `ManaTap`. `Engine::mana_undo(player)` lists each source once (sent as `PriorityOptions.undo_mana` via `Engine::offered_decision`), with a `ManaUndoRefusal`: `Triggered`, `DidMore`, `Spent`, `Since`. A pass or other action ends the run.
- `PriorityAction::UndoMana(source)` rebuilds without that activation, keeps later ones and logs `ManaUndone {player, source}`.

### Going back

- `go_back.rs` lets a player take back their passes to an earlier step while nothing irreversible happened. The engine keeps the last 64 answers (`KEPT_PASSES`) as `PassPoint`s.
- `Engine::go_back_offer(player, chosen)` names the latest pass in another step that `chosen` accepts (`GoBackOffer`) or a `GoBackRefusal`. Only passes, step starts, untaps, phasing, emptied pools, wear-offs and notes pass; any other event since refuses, the draw of the draw step included, and so does another player's answer.
- `Engine::go_back(player, at)` rebuilds before the pass and logs `WentBack {player, step, active}`; the cut events leave the log. Earlier passes stay on offer, step by step.
- The engine cannot tell a chosen pass from a server-given one; the server's `chosen` accepts only the seat's own, and `Engine::passed_since(player, at)` names others who passed ([server.md](server.md), Going back).

### Fail-soft resolution

- A card in state `Read`, `Forge` or `Unverified` runs unproven rules ([cards-dsl.md](cards-dsl.md), Read tier). When a resolution step of a source with `read` returns a `ResolveError`, the engine keeps the folded steps, drops the rest and logs `AbilityLeftToTable {source, controller, text}` so the table finishes by hand. Other cards keep the `EngineError` for tests, except `Unsupported`, always left to the table.
- `Engine::set_fail_soft` (the server's games) leaves every other failure to the table too:
  - a resolution of any card that fails, whose events do not apply or that makes no progress (`MAX_INTERNAL_STEPS`, or `MAX_IDLE_STEPS` in a row without an event);
  - a permanent spell whose entering is replaced by nothing (it goes to the graveyard);
  - a triggered ability that cannot be put on the stack.

  The log goes back to before the failed step first, and one answer leaves at most `MAX_GIVEN_UP` of them.

### Bounds

Tokens that double tokens pass every number within a few turns, so what one effect and one answer may do has a bound (`bound.rs`), far past what a table uses:

- An effect makes no tokens that take the battlefield past 20,000 permanents (`MAX_PERMANENTS`) and does its thing at most 20,000 times at once (`MAX_AT_ONCE`: cards drawn, dice, mana, copies, counted after the replacement effects that multiply it). One that would is left to the table whole, in every engine, before anything is allocated. A single token always arrives.
- An answer sets off at most 100,000 events (`MAX_EVENTS_AT_ONCE`). One that would is refused with `EngineError::TooLong` and changes nothing. Within it any number of triggers goes on the stack; only a single resolution has a bound on its steps (`MAX_INTERNAL_STEPS`).

### By-hand lines

- A by-hand clause that is one triggered line whose event reads carries that event (`ManualClause.when`, from `compile::by_hand_event`, never serialised). When it happens to a permanent with such a line, the engine logs `ByHandDue {source, controller, text}` once per time, judged like a trigger (`triggers::due`).

## Mana costs

- `ManaCost` (`mtg-core`) is a canonical list of `ManaSymbol`: sorted, generic merged, `{0}` dropped, colour pairs in printed order; `Display` then `parse` is the identity and the list is the wire form.
- `mana_value` counts `{2/W}` as 2 and other choices as 1 (CR 202.3); a hybrid has both colours. A reduction lowers the generic half of a `{2/W}`: the caster chooses whose while several of the costs can be paid and mana is left over (`announce/ce9_half_choice.rs`), else it is the colour their sources lack (`announce/ce8_scarce_half.rs`). Unmodelled symbols are `ParseManaCostError::Unsupported`.

## Payment

- Payment goes through resolutions (CR 601.2b): `ManaCost::resolutions()` lists each way to pay hybrid and Phyrexian symbols as plain cost plus life; `can_afford`, `auto_payment`, `check_payment` and `complete_payment` try them.
- A permanent is one tap whatever ability is used. `auto_payment` prefers, in this order: mana to life, least life, fewer sacrifices, fewer sources that do more than add mana, fewer sources with another use (`ManaOption.other_use`: a creature, a permanent whose own ability needs it untapped), lands before other sources (`nonland`), fewest taps, the player's most plentiful colours. It never pays life to 0, while a manual payment may (CR 119.4).
- `Engine::seats_ahead`, `seats_beside` and `decision_ahead` (`ahead.rs`) say which seats a round of passes reaches next and what each would be asked if everybody before it passed; the server asks them side by side (`docs/server.md`, Waiting side by side).
- `Engine::pays_one_way` (`mana_sole.rs`): a payment has one way when every set of sources that pays, none of them tapped for nothing, taps the same number of each kind of plain source: a land that is no creature, or an artifact with no other card type or subtype, whose every tap adds the same number of mana beyond its cost under the same restriction, so a Signet too (same name, characteristics and mana, no counter, nothing attached, and with another use both or neither came this turn). A land that also adds mana with damage (a painland) counts by its tap that does not hurt, where that tap alone pays its share. What the set leaves over is the same mana however the cost is paid. Anything else that could pay a part (floating mana, life, help, a creature, any other source) and more than 512 sets to try count as a choice.
- `Engine::best_payment` (`mana_best.rs`): the payment after which nothing is lost that another would have left. Every set of sources that pays is compared by what it leaves untapped: a set is as good as another when each source the other leaves is matched by one of its own that does at least as much (every colour and amount, every other use, no cost, no restriction, no harm). A color counts for as much as colorless mana unless the player shows a cost of `{C}` or a Wastes. A source with a second use (a land that is also a creature, a counter to spend, a rider) counts by it. `None` where two payments each leave something the other does not, where anything but a tap could pay (floating mana, life, help) and past the number of sets it tries.
- `mana::propose` is the payment for `PayChoice::Auto` and `PayOptions.proposal`: `plain_payment` first (only pure mana abilities, no life or help), else `auto_payment_with`, with `AskedWhy` naming what more it needs.
- The proposal of a spell or ability keeps the payer's next spell in reach (`mana_keep.rs`): among payments that take no more than the first one (as many sources, no artifact or land with a use more), the one that leaves the most cards of the hand and the command zone castable, and the land an Aura spell targets last. Only the payer is shown it, and `mana_best`, which decides whether a payment is asked, reads no hand.
- `Engine::payment_stakes` (`mana_stakes.rs`) says what the ways to pay differ in for the payer: the cards they may cast and the abilities they may activate that one way leaves mana for and another does not, each with whether the proposal keeps it (`Stakes.wants`), and whether the proposal is `settled`: plain mana alone, and no other way leaves more, two cards at a time counted too. It compares one payment for each different set of sources and gives `None` past 256 sets. It reads the hand, so only the payer is told of it.
- A payment has nothing to spare (`spent_of`); excess mana from a multi-mana tap floats (`mana_plan.rs`).
- Sources with costs (`ManaOption.cost`, `takes`, `repeat`, `tapless`) pay too (`costly_mana.rs`); `check_payment` orders costs so each is paid from earlier mana (`schedule`). Planners search backwards (`mana_cost::auto`, at most `CHAIN` costly sources); the exhaustive check in `mana.rs` must match the four payment functions.
- A mana ability usable only as an instant (`ManaOption.priority_only`) is offered at priority, never as a payment source.
- Restricted mana (`SpendOn`, `spend.rs`) stays until the pool empties and is spent first where `Spend` allows; riders (`SpendOn::When`, `Snow`, `Uncounterable`) fire when spent (`spend_rider.rs`, `mana_snow.rs`). Mana whose riders restrict nothing pays the cost of a mana ability like any other (`clj3_locked`, CR 106.6).
- Kept mana (`AddMana.lasts`: `Step`, `Combat`, `Turn`) is spent soonest-going first; mana burn counts only what went.
- Convoke, improvise and delve (`help.rs`) help after the total is fixed and exclude objects the cast's other costs take. Artifacts and creatures help with a waterbend cost for the generic mana of that cost alone (`required::waterbend_part`, CR 701.67b).
- `PayChoice::Complete(partial)` validates the parts and auto-pays the rest. Payment is one answer, so nothing is paid before it.
- `Payment.life` is 2 per Phyrexian symbol, at most the life total (`PayOptions.life`, `max_life`). A cast logs `LifePaid`, `SpellCast`, the taps and `ManaSpent`, all validated first.
- The spell keeps which sources paid (`Choices.spent_from`) and the pool each unrestricted mana's source kind (`ManaPool.sources`), for `Amount::ManaSpent { from }`; a token sacrificed for its mana is read as it was printed (CR 608.2h).

## Priority options

`PriorityOptions` lists `playable_lands`, `castable`, `mana_abilities`, `abilities` and `can_pass`, and `can_act` says whether the holder can do anything useful.

- `castable` lists affordable cards in hand and, by a way naming another zone, in a graveyard, exile, library top or command zone; a spell needs enough legal targets for every specification (CR 601.2c). Split second (CR 702.61) empties `castable` and `abilities`.
- `abilities` lists activated abilities usable now that the payment planner does not take (`priority::other_abilities`). `Activated.by` names who may activate; a non-controller is never offered a cost that taps or gives up the permanent. A stack spell's `from: Stack` ability is offered while it is there. An X defined from targets (`CostItem::XIs`) is never asked. `Limit::TimesPerTurn(n)` counts in `Tallies::limit_uses`.
- `unplayable` names each card the holder could play that no list offers, with its first reason (`Unplayable`; `unplayable::judge`, `explained_cards`); `inactive` does the same for activated abilities (`priority::activation` is the one check). `suspendable` and `foretellable` list special actions.
- `can_act` is true with a land, spell, special action or ability to use; mana abilities alone never count (`priority::can_act`). The server uses it only to pass for a seat that asked; clocks and yields never read it.

## Refusals

Each reason carries a detail (`Why`, `why.rs`) read off the check that decided it, so the two never disagree.

- `Target` is the first target specification short of legal targets; `Mana` compares the total after modifiers, commander tax included, with the pool plus one use of each source, counting only mana this payment may use; `ForbiddenBy` is the first prohibition in force, named while its source is public. The words of a missing target say every quality and the zone it is looked for in (`wording.rs`). The rustdoc of `Why` has the rest.
- A play the offer leaves out is refused with `IllegalAnswer::Refused(Refusal)` carrying that reason; anything else is `NotOffered`.
- `AnnouncementRewound.why` is read off the step that rewound a play (`announce/rewound.rs`); `activated` marks an activation.

## Manual actions

A table plays any card, with its controller doing by hand what the engine does not (`manual.rs`; [cards-dsl.md](cards-dsl.md), Compiler and Manual fallback).

- A card not run whole is cast and resolves without its left-out clauses (`CardDefinition.manual`: `ManualClause {text, reason}` per face, public). An Aura with a by-hand clause waits unattached until attached by hand.
- `PriorityAction::Manual(ManualAction)` is the seam with priority; `Engine::manual(seat, &action)` takes one from any seat at any decision.
- It is refused before the first turn (`NotStarted`), after the game, for a seat out of it, and while a replacement question holds a batch (`Settling`). A pending cast replays its answers and re-asks from the first that no longer fits (`announce/again.rs`), or is dropped if its card was taken (`announce/anchor.rs`).
- An action logs `Event::ManualAction {player, action}` plus its events; only `Shuffle` and `Roll` draw randomness. `manual::check` gives the `ManualRefusal` (in `IllegalAnswer::Manual`).
- Any seat may act on any seat's cards and on any seat in the game, as at a real table; the log names the actor. `Move` and `MoveBack` send cards to the owner's zones; `GiveControl` makes the actor controller.
- Hidden information stays hidden: `manual::named` refuses (`Hidden`) a card in another hand, a library or face down where the seat may not look; `Transform` refuses a face-down permanent. Actions on one's own hand, library, tokens, mana and dice are for the actor alone (`NotYours`).
- `CopyToken` makes 1 to 10 token copies; a token planeswalker enters with loyalty (`r371_token_loyalty`). `CreateToken` with `ManualToken::Card` makes a token a visible card makes (`manual_tokens::card_tokens`).
- Actions are built from ordinary events (`ZoneChanged` with `ZoneCause::Moved`, `CountersChanged`, ...), so replacement, triggers and state-based actions treat them alike; a move by hand is no draw or discard. The action keeps priority and resets passes. Looks and reveals by hand are kept in `GameState.looked_by_hand` and `revealed_by_hand`.
- Bots never act by hand; `mtg-testkit` tests manual actions with `ManualScript`, `PlayOptions::manual_every` and the `ShownByHand` invariant.

## Spells and abilities

The pipeline's rules are in [cards-dsl.md](cards-dsl.md) (Execution); this section says where the engine keeps them.

### Objects and last known information

- `ObjectRef { id, counter }` names one incarnation of a `GameObject` (CR 400.7). A stack ability holds an `AbilityObject` (`abilities.rs`). A card an ability moves onto the battlefield is still `This` and the name it had for the steps after the move (`prim/move_to.rs`).
- `ability_reader` is the one reader of an object's abilities (a test searches for other reads of `rules`): `abilities_of(state, id)` lists them with `AbilityRef` addresses, `ability(state, address)` reads one.
  - A permanent has printed abilities less those removed, plus those granted in layer order and keyword `adds_abilities`. Pending, delayed and stack triggers hold the ability itself (CR 603.10a, 113.7a), with the words a text change gave its source by then (`text_change::clj4b_as_changed`, CR 612.1).
  - An ability a static ability of another permanent gave is read from that permanent as it was: a trigger that looks back keeps its snapshot in the cause when the same events moved it and its card reads otherwise (a back face, a copy), and an activation reads what its cost took (`r60310_granter.rs`, CR 608.2h).
  - `works_in(ability, zone)` says where an ability works: its `from`, and for a trigger on an event of its own card off the battlefield the zones that event triggers in (CR 113.6j).
- Counters and attachments live in `PermanentState`; `GameState::host_of` names the host only while it is the same object. `CountersChanged` refuses a no-op or overdraw.
- Snapshots (`snapshot.rs`) are last known information; the evaluator reads live while the counter matches, else the snapshot.
  - An ability on the stack takes its source and the objects of its event as they are just before they leave, with what is attached to them; what leaves in one run of events is read as it was before the first (`last_seen.rs`, CR 113.7a, 608.2h).
  - "That card" of a trigger is followed to where its event put it. After an event that moved nothing (damage, a block, a tapping; `R111CauseEvent::ClpStayed`) an object that left since is a new one and is not found (CR 400.7).
  - `Snapshot.shown` and `mana_value` keep the printed side it showed (a copy, a merged permanent, a face), and `Seen::printed`, `face_up`, `mana_cost` and `mana_value` are the only reads of it. "That card's mana value" of a card a step put onto the battlefield is the card's own, whatever it entered as.
  - A delayed trigger keeps the permanents its names stand for the same way from the moment it is set up (CR 603.7c), and the log of activations keeps the source as it was before the costs were paid (`turn_log.rs`).
  - `CopyAbility` copies an ability that has left the stack from `tallies.left_abilities`, with its targets and choices (CR 608.2h, 707.10).
  - `Ref::DealerPlayer` is who controlled the doer as the event happened ("that player"); `ControllerOf(Dealer)` is who controls it as the ability resolves ("that source's controller").
  - A count over the source by a quality of it ("if ~ is a Phyrexian") reads the snapshot; one that asks where or whose it is does not.
  - `Snapshot.host_player` is the player an Aura was on and `came_by` what the permanent kept of its cast or its craft (`AsCast`, `CountedAsCast`, the timing, the cards crafted with).
  - `resolve/value/cls3_left.rs` holds every fact to the same answer live and right after it left, and the `walks` tests hold whole abilities to it ([testing.md](testing.md), Card walks).
- A creature that leaves combat for another zone keeps its blocks in `CombatState::clread24_parted`, read only for an object named as it was ("destroy target creature it's blocking" of a sacrificed source), and a card in a graveyard keeps the damage its permanent was dealt that turn (`DamagedBy`).
- Targets: `legal_targets` (`choose/targets.rs`) serves choosing, the offer and the recheck, asking `protects`. A resolution binds the still-legal targets first (`~legal:<index>`, CR 608.2b). A filter reads `Target(n)` as earlier chosen targets (CR 601.2c, `Scope::spec_bases`); `TargetSet::TotalManaValueAtMost` bounds a set. `SharedCreatureType` gives each target its creature types as the bits of its `Together` key; a set needs one bit in common.

### Resolution

- Resolution: `stack::resolve_top` begins it; while `GameState.resolving` is set, `flow::next_in_turns` takes `resolve::step` before state-based actions and priority (CR 704.3).
- The journal is state, so a resumed engine asks the same question. Answers are checked (`NotOffered`, `Duplicate`, `WrongCount`) and logged as `ChoiceMade`; a choice with one possible answer that takes everything is not asked.
- Random picks draw a substream and log the result; a pick among hidden cards is `HiddenEvent::PickedAtRandom` to others.
- Libraries are listed bottom to top; card lists in events and answers read top down. Multi-player questions walk `pick_selections` or `Questions` (`choose/ask.rs`); all decide before any library changes.
- `resolve::asked_at` names where a decision is asked (modes, else the current effect, via `effect::branches`); `compile::asked_clause` finds its words in the rules text.
- `Resolving.shown` keeps cards looked at, found, scried, surveilled (for their seat) or revealed (for all) while the resolution lasts; `sight::offered_cards` names the pending question's cards.
- Destroy, exile and counter name objects with `Scope::live_objects` and move them in one step; `Scope.departed` keeps earlier-moved targets named. A token ceases to exist in `move_object`.
- An ability that names its own card finds the new object the card became in a public zone (`resolve/cls2_new_object.rs`) only when the event that triggered it moved the card (CR 400.7e), the card is an Aura and that event took what it enchanted (400.7f), an earlier step of the same effect moved it (400.7j), or a delayed trigger was made by one that found it. Any other zone change ends the link.
- A choice offers only the options its player can carry out, all of them when none can (`resolve/prim/one_of.rs`, CR 608.2d), and names them from that player's side ("~'s controller draws a card", `chooser_words.rs`); a `May` whose first step pays for an "if you do" is not offered while that step can't be done in full (`resolve/prim/may.rs`, CR 118.12, 118.3), and none is offered when nothing comes of a yes: its effects run on a copy of the state up to the first event or question (`resolve/prim/ce9_yes_does.rs`). Where the cards of the player's own hand or library are what is missing, the question comes and takes no yes (`YesNoOptions::only_no`).
- One question over several card types ("an artifact, a creature and a land") is a `Choose` with `differ: OneOfEachType`: each permanent stands for a type of its own and as many are named as can be (`choose/kinds.rs`, `resolve/prim/ce9_of_each.rs`, `CardsOptions::kinds`; CR 101.3).
- A choice among tokens a step has just made, all alike, takes the first unasked (`resolve/prim/ce9_alike.rs`).
- Source memory (`memory.rs`): `GameState::memory` maps (source, slot) to `Held` objects, players or numbers (`Remember`, `RememberValue`, `Forget`); a zone change drops an object from others' memory, and a departed source remembers only while its delayed triggers wait. A slot still empty reads the player an ability of the same source on the stack was aimed at and will remember there ("that player" of Laquatus's Champion). `Remember.ce7_on` has each named object remember for itself, so an ability a token was given reads its own.

### Costs and mana abilities

- Activated costs (`Price`, `price.rs`, `parts/`) are paid on activation (`cast::activation_events`); a permanent paid as a cost is no mana source. Random draws or discards (`parts/random.rs`) need enough cards for all payments. A cost counted from a player's commanders' colours is unpayable while they have no commander (CR 903.4f): the ability is hindered (`OtherCost`), not offered.
- `Pay` in an effect asks `YesNo`; a player who cannot pay gets `YesNoOptions::only_no`, so nothing shows it. A player who says yes pays the mana first, from the sources the other parts would leave (`Price::claimed`, CR 601.2h), then picks what those parts take.
- What a seat can make now (`mana_tally.rs`): `mana_now` counts the pool and each untapped source at its fullest use less its own cost (where a source has a cost, by the solver of the payments, `mana_tally/reach.rs`), and credits what others add (`mana_replace::fold_traced`, `mana_bonus`) to them; `mana_made` gives the ways of one permanent with who adds what.
- An ability that moves cards to or from a library, by its cost or its effect, is no mana ability (CR 605.1a, `library_moves.rs`): Chromatic Sphere uses the stack and pays for nothing.
- Mana abilities: plain `{T}: Add` is printed; `mana_shape` (`mtg-cards`) reads the rest the engine runs. A hand card that exiles itself for mana (`ManaOption::exile`) is a source spent last.
- A mana ability that adds as much as what its cost took counts for (Priest of Yawgmoth, Food Chain) has no shape: its mana is known once the cost is paid.
- A mana ability of a shape `mana_shape` does not read is announced (`r281_at_priority`): listed in `abilities`, it resolves before priority (CR 605.3a), and while paying it is activated through `PayOptions.announced` and `PayChoice::Activate` (CR 601.2g); its mana counts for `castable` (`r281_mana`).
- A mana ability whose cost asks what to tap, sacrifice or exile (`mana_announced`: Holdout Settlement) is listed in `abilities` too, for the player to pick; it never counts for `can_act`.
- A payment laid out by hand asks the payer what each of its mana abilities takes where more would do (`mana_picks.rs`, CR 605.3a, 601.2h): one `ChooseCards` for each part, a forage with its Foods and its graveyard together (CR 701.61a). The question stands between the payment and its events, outside the state like an announcement: Undo and Back answer the payment itself, and nothing is logged before the last pick. A payment left to the game (`Auto`, `Complete`) lets `mana_takes::assignment` pick.
- A cost that removes counters from among permanents (`parts/among.rs`) asks `RemoveCounters` (`choose/held.rs`, CR 601.2b, 118.3): one row for each kind on each permanent and one number for each row. Nothing is asked where one payment exists (`CountersOptions::only`). A mana ability that needs a counter the cost takes is no source of its payment (`mana_ability::keep_counters`).
- Every play a priority window offers is accepted when it is answered as offered (`mtg-testkit`, `offers.rs`, `cle5_offers`). The offer and the announcement judge the cost with the same sources: a permanent the cost sacrifices, returns to a hand or exiles may be tapped for mana first (CR 601.2g, 601.2h, 602.2b; `mana_takes::r5506_leave_to_parts`), and the move follows the mana. Targets that depend on each other are offered while some choice of all of them exists (`choose/targets.rs`, `unmet_in_turn`), and never more of them than a divided amount has shares (CR 601.2d).

### Faces, Auras and other objects

- Multi-face cards are `CardDefinition.layout` and `faces`; `announce/face.rs` asks which face to cast (CR 601.2a). Rooms are in `dk1c5_rooms.rs`, face-down objects are `GameObject::face_down`.
- Merged permanents (`merged.rs`; mutate and meld): "that card" after one left finds each of its cards (`Snapshot::apart`, CR 713.8c), and each is a card put into the zone (`tally_card`, `Happened::Arrived`, CR 713.8e). Transforming turns its double-faced cards over (CR 731.2i); it is a token as its topmost card is one (`GameObject::is_token`, CR 731.2d).
- An ability whose cost or target is measured by X (`XCost::Parts`) offers the X for which both a cost and a target exist.
- What a permanent remembers "as it enters" is written to the permanent it becomes, whatever zone it enters from (`replace/r304_as_enters.rs`).
- "Look at an opponent's hand, then choose any card name" (and a hand revealed before the choice) shows the hand before it asks (`replace/r5504_look.rs`): the look is logged ahead of the batch that waits for the answer, stays known until an object next moves (`GameState::is_shown_to`), and is not logged again with the batch.
- A choice of cards taken whole or not at all is one `CardsTotal` with `or_none`: exactly so many cards (`TargetSet::AllOrNone`, "exactly two cards"), or a set that reaches a total power or a number of card types among it (`TotalPowerAtLeast`, `CardTypesAtLeast`). Where no set does, none is taken unasked.
- A battle whose protector left the game, or a Siege its protector controls now, gets another (`battle.rs`, CR 704.5w, 704.5x): at once when one player can be it, else its controller chooses. A battle with no subtype is protected by its controller.
- A spell that moves itself off the stack as it resolves keeps its announced choices until the resolution ends (`fold/resolution.rs`), so what follows "Exile ~" still reads its targets, modes and kickers.
- An Aura whose enchant restriction names a graveyard (Animate Dead) targets a card there and resolves attached to it (`fold_attached`, `host_of`, `legal_host`); on the battlefield the rest of its restriction applies. An Aura spell announces the one target it enchants (`attach::cast_target`, CR 303.4a); one cast face down targets nothing (CR 708.2a).
- An Aura that returns from exile when a permanent leaves, or when an effect says so, is attached to what its owner chooses among the hosts it can have, players included; with one host nobody is asked and with none it stays in exile (CR 303.4f, 303.4g; `exile_return.rs`).
- A card face down in exile has no characteristics (CR 406.3a): a count or a choice by type passes over it, while the pile an effect exiled itself stays whole (`ce6_face_down_exile.rs`). A split card outside the stack shares a name by either half (CR 709.4a). A token that would copy an instant or sorcery card is not made.

## Announcement

`announce/` is the one procedure that puts a spell or ability on the stack (CR 601.2, 603.3). The begun action (`Pending`) lives outside the state, so nothing is logged until payment and backing out is free. `announce(state, pending)` runs `Phase::ORDER` and returns `Next::Ask`, `Next::Commit` or `Next::Drop`: face, modes, splice, alternative cost, optional costs, cost parts, X, targets, division, legality, total cost, assist, payment. `Pending::accept` keeps an answer in `Choices` for the step that asked. A step that cannot be met rewinds the whole announcement (CR 601.2).

### What is offered

- The offer judges a spell with every choice of the fewest modes it must choose, not with the cheapest alone (`price::floors`), and each emerge cost a card has is a way of its own (`mp5_two_costs::tell_apart`).
- A card name is asked with what the card must be (`NameOptions::kinds`, `NameKinds::of` a selector, CR 201.4a). A name is that of one part: a half, a back face or an Adventure is judged by its own characteristics (`NameKinds::names`, CR 201.4b to 201.4f), and a split card off the stack bears both of its names (`Seen::bears`, CR 709.4a). The engine has no catalogue: it refuses only a name that a card of the game bears and that does not fit.
- `Needs::of` says what a card asks beyond modes and targets; `ways::of` lists ways to cast (`Way`), and a card with more than one asks a `ChooseOption` while one of them can be chosen.
  - A prohibition, a flash permission and a permission that opens a zone judge each way as the spell it makes (`ways::as_cast`, `ways::permitted_as`: bestowed, face down, prototyped; CR 601.3).
  - A cast is offered while some X is allowed, and the forbidden values of X are left out of the question (`Doing::Cast.x`).
- Optional and repeated costs are asked before X (`announce/optional.rs`) and say what each answer leaves for it (`x::left_after`); an X of mana held at 0 is asked with 0 alone, so no choice made before it empties a spell unseen.
- A card's own words about its timing ("you may cast this spell as though it had flash if ...", "this spell has flash as long as ...") are written for the hand and hold in every zone it may be cast from, for whoever casts it (`ce8_own_flash.rs`, CR 601.3b, 702.8a).
- What a card offers and cannot be chosen now is part of the question, apart from what can (`announce/barred.rs`): ways to cast and faces (`BarredOption`, with its place among all), optional costs, spliced cards and ways to turn face up (`BarredCost`, `BarredOption`), each with a `Why` and, when mana is short, the least mana more that pays (`short`).
  - A question with one choice left and a barred one is still asked (`sole_answer` leaves it), and an answer can name only what can be chosen. `CostsOptions.without` says why the spell cannot be cast with none of its costs.
  - A target after which a later one has no legal choice is barred with what is missing (`BarredTarget`, `announce/targets.rs`, `dead_end`; CR 601.2c). The look ahead (`announce/look_ahead.rs`, `choose/in_turn.rs`) branches only over targets a later specification reads and keeps one list for all earlier targets that read alike, so every offered target is judged on a board of hundreds; the offer of the spell searches the same way (`unmet_in_turn`). Where a question takes several targets the whole answer is judged instead (`Pending::check_targets`).
  - Modes are offered while a set of the fewest modes with them has targets, with some X the player can pay (`modes::with_targets`; CR 601.2b, 700.2a), and the most modes offered is what can have targets together.
  - Optional costs are asked before the modes when the number of modes hangs on them ("if this spell's additional cost was paid, choose both instead"; `modes::counts_by_cost`). Such a cost that asks for more modes than have their targets is barred with the target a mode lacks (`optional::takes_a_mode`, CR 700.2a); a trigger takes the modes that are legal (CR 700.2b).
  - A target that no set of as many as must be chosen can hold ("two target creatures controlled by the same player") is barred the same way (`TargetOptions::joins_a_set`), and one whose own price is out of reach is left out with `Ce7Fewer::Ce8Taxed` (a cost or an X that reads the target, `payable_targets`).
  - An optional cost that asks for a target there is none of is barred, and a cost paid any number of times is offered as often as there are targets for it (`optional::takes_a_target`, `targets::short`).
  - X leaves out what cannot be paid where more X is cheaper, and what a permission to cast now does not cover ("as though it had flash if X is 3 or less"; `x::unpaid_or_untimely`, CR 601.3e). A caster who cannot pay alone is not offered to assist without a helper.
  - A way or cost is an option where the card lies: a flashback is none in a hand; what a rule or permanent gives (flash for {2}) is one.
  - No event tells of any of it. A card none of whose options can be chosen is no play, and `UnplayableCard.options` names each with its reason.
- A question for a number of cards or permanents names no more than its rules let be chosen together (`choose::bounds_together`: one of each name, one of each group, a total).
- Answers that make a cast unpayable or unlawful are left out as they are asked, and the question says why (`announce/ce7_payable.rs`).

### Costs, X and casts in a resolution

- Total cost: mana or alternative cost, plus optional costs and X, then increases and reductions (CR 601.2f; generic stops at zero). `PayMana` is asked only when payable; priority offers the modified cost (`announce::cheapest`). Life a modifier adds is paid with the cost (CR 119.4).
- An alternative cost that names no zone (dash, evoke, overload, morph) is open wherever the card can be cast for its mana cost (`mp1_ways_anywhere.rs`); warp, sneak and the graveyard keywords name theirs.
- The optional costs of a keyword a spell is given are numbered apart from the printed ones, so its trigger reads its own payment (`mp1_given_costs.rs`).
- Dash, blitz and warp set up their next-end-step trigger as the spell resolves (`cle_resolution_riders.rs`), so it waits also when the permanent has lost its abilities.
- `Ability::FreeActivation` makes a cost {0} while its condition holds. `Ability::InstantActivation` lifts sorcery timing, that of loyalty abilities for its own permanent alone; `GameRule::LoyaltyAnyTime` opens every planeswalker, `Clread13LoyaltyAnyTimeOf` those of a selector.
- X: `ChooseNumber` offers 0 to the largest payable X, kept in the choices and `PermanentState.x`. Costs that pick by X ask it with their picks. A number a resolution chooses (`ChooseValue`) is asked for the later step that counts it, with its range ("Choose how many cards to draw, from 0 to 2."), else as "Choose a number from 0 to 2.".
- Casting during a resolution (`Effect::CastFromZone`, CR 608.2g) uses the same procedure.
  - A repeat whose body casts its card (or a copy of it) has the caster cast them one at a time in the order they choose (`repeat_each.rs`): with two or more castable cards of different names the caster picks the next or none, one card is asked yes or no, and a card not castable yet waits for a later pass.
  - A cast of one spell from several cards ("a spell from your hand") asks the same pick once.
- Special actions (suspend, foretell, companion, unlock, ending an effect) share the procedure as `Special`. `UntilPaid` effects are offered in `PriorityOptions.endable` (`e15g_paid.rs`); `GameRule::R114PayToDo` in `PriorityOptions.r114_payable` (`r114_pay_to_do.rs`).
- Damage the lands deal as they are tapped comes before the life a cost pays (CR 601.2g, 601.2h; `ce8_dealt.rs`). The automatic payment leaves some life, a manual payment that does not fit is refused, and damage alone bars nothing.
- "Mana of any type can be spent" (`any_mana.rs`) changes what pays a symbol, never the cost: increases, reductions and helpers see the colored symbols.
- Splice (`announce/splice.rs`, CR 702.47): the revealed cards stay in hand, and `with_spliced` appends their effects wherever the spell is read.

### The way back

- `Answer::Back(n)` (`announce/steps.rs`) gives the first `n` answers again against the state of now (`announce/again.rs`) and asks the next question, writing no event. It is legal where `Answer::Undo` is, for the seat that announces.
- It is refused (`NotOffered`) past the last answer, in a state in which no question would come, and where the choice would be informed or would show, after answer `n` was given:
  - a random or hidden event (`take_back::informs`: a die or a draw of a mana ability activated for the payment, any manual action);
  - a mode or target the game drew at random;
  - an answer of another seat (an assist, an opponent's choice).
- The mana an ability activated for the payment added stays.
- `Engine::announced_steps(seat)` lists the seat's own answers, `back` left out where there is no way back, and is empty for every other seat.
- The piles a player makes while a spell or ability resolves are steps too (`StepChoice::Pile`, `r112_piles::made`): a separator of three or more piles goes back with `Back(n)` to the first `n` piles, since nothing hidden is shown between them. `Event::PilesReopened` takes the later answers out of the journal of the resolution, and the step runs again from there.

## Replacement

Data rules are in [cards-dsl.md](cards-dsl.md) (Triggers, replacement and layers).

- `Engine::commit` is the one place events are applied: `replace::process`, then the fold and the log. A resolution step's batch is whole.
- A replacement question (`ChooseReplacement`, yes/no, a colour or type) holds the batch (`replacing()`); each answer reruns `process`. Answers are not logged; a batch the state cannot recompute (a land played, a cost) is lost with the engine, others are asked again.
- `process` gathers effects once per batch and orders the candidates for each item by address; each `ReplacementCandidate` carries its `text`.
- `Instead`, `Plus` and `PreventAnd` run inline (`resolve/inline.rs`); the effect's player answers the steps' questions (CR 614.1, 616). Steps that cannot run inline (`Modal`, `Pays`, `Casts`, `Waits`) are not offered, except a cast in a draw (`Instead.R115CastsResolving`, `resolve/r115_continued.rs`).
- `Plus` on a permanent's own leaving of the battlefield starts one continuous effect with the move and uses no stack (`clw_and`, Titania's Song).
- A player asked about a later draw of one instruction has been shown the cards of the earlier ones (`replace/clw_seen_draws.rs`, CR 121.2).
- The steps of `PreventAnd` happen for damage that can't be prevented too; those of `PreventedAnd` ("prevented this way") read the damage prevented and stay idle then (CR 615.12).
- Damage, life, counters and tokens for several players at one time ask each player in turn order which effect comes first, as permanents that leave together do (`Pass::sooner_in_turn_order`, CR 101.4, 616.1).
- An effect that taps an entering permanent and one that has it enter untapped undo each other, so its controller orders them (`replace/ce7_tap_order.rs`, CR 616.1). Attacking tokens a replacement adds get their own question of what they attack (`replace/ce7_added_attackers.rs`, CR 508.4). A cause filter reads the controller of the resolving or announced spell (`triggers::cause_of`).
- A mill is one event (`ReplaceWhen::Mill`, `replace/e19_mill.rs`). Keyword actions (`Explores`, `Connives`, `Proliferates`) are replaced before they are performed (`resolve/prim/r406_actions.rs`).
- Shields are `RuleEffect`s; `ShieldShape` (mtg-cards) names those the engine plays. A class shield fixes its targets as it begins (`bound`). "The next time ..." covers all the damage of that time (`replace/clread21_next_time.rs`), `ReplaceBy::NextBatch` the first batch it changes.
- After the replacement effects a batch loses what no rule allows: the counters an arriving permanent can't have (`mp3_entering_counters`, CR 614.17) and the draws past a limit (`replace/mp3_draw_limit.rs`), so a replaced draw uses up no limit. A move onto the battlefield that a rule forbids is no arrival: later steps read the card where it lies. What a replacement keeps from entering is judged as the permanent it would be (`replace/clread7_barred.rs`, CR 614.12).
- Life paid is life lost (CR 119.4): a `LifeLoss` replacement also covers `Event::LifePaid`, whose price stays and whose rest is a `LifeLost` beside it. Damage replaced through `Instead` takes its lifelink gain with it.
- An inner draw of an `Instead` passes through the remaining replacements first, and the steps after it read only a card that was drawn (`replace/r114_inner_draws.rs`, CR 614.6).
- A replacement condition on a draw ("while you have no cards in hand", "while your library has no cards in it") is judged after the draws of the batch before it (`lg1_before_draw`, CR 121.2).

## Triggered abilities

Data rules are in [cards-dsl.md](cards-dsl.md) (Triggers, replacement and layers).

### Detection and what a trigger binds

- A permanent that leaves is seen twice: as it leaves, by the state before (CR 603.10a), and as the card that arrives, by the state after (`Happened::Arrived`; "put into a graveyard from anywhere", CR 603.6c). A player losing in the batch triggers nothing (CR 800.4a).
- Detected as one batch, because the card does them at one time:
  - `Effect::Together` steps (CR 603.2c; `recover_batch` after a rebuild);
  - the passes of a `RepeatEach` whose body is one `DealDamage`, and two damage steps in a row of the same source and amount when one of them is dealt to a group (`resolve/tree.rs`, CR 120.4);
  - a `RepeatEach` over players whose body holds only what players do at the same time: the choices are made in turn order, then all of it happens at once (`resolve/cle2_passes.rs`, CR 101.4), each time anew in a process done X times. A repeat over permanents whose controllers pay life for each or have something done is one too: the life is paid once everyone has chosen, and a player promises no more than they have (CR 119.4). Where one player chooses again for each of them from cards of their own, or searches, the passes follow each other.
- An event asks only the permanents that may hear it: `triggers/heard.rs` sorts the watchers by the kind of event their abilities name and keeps apart those that only watch themselves, so a token that enters beside a thousand with "when this dies" asks none of them. Debug builds ask every watcher and hold that the others stay silent.
- Triggers of equal sources run the same rules, so their order is not asked and not compared two by two (`triggers/alike.rs`).
- A trigger carries its controller, the event's subjects with snapshots (`Ref::Triggering`) and a source snapshot; `limits_spent` clears each turn, and an ability another permanent gives loses its entry when that permanent leaves (CR 400.7).
- `mtg_cards::binds` is the table of what each event binds: an event names one side as `Triggering` and the other as `Dealer` (what did it) or `Against` (whom it met), so a block is about the blocker, combat damage to a player about that player, and an attachment about its host. `causes` asserts in debug builds that detection fills exactly that.
- Of a becomes-the-target event `Triggering` names the object that became the target, a player it names is the controller of the spell or ability that targets, and a counter, copy or change of targets finds that spell or ability (`Scope::r603_parties`).
- A spell or ability that ends the turn drops the triggers that wait and gives nobody priority (CR 724.1). A spell cast from a graveyard is a card that leaves it for the triggers that watch one leave.
- The uses of an ability are counted for each copy effect apart (`GameState::rul6_instance`): a permanent that becomes a copy again has its once a turn ability afresh.
- A spell that several permissions of one use each cover asks which one it is cast through, and only that one is used up (`announce/clw_through.rs`, `Choices::through`). A land asks the same before it is played (`announce/clplot_land.rs`, `Event::LandPlayed.through`).
- A cost modifier judges the spell as it is cast: face down it has no color, type line or power of its card (`announce/modifiers.rs`, CR 601.2f, 708.4).
- The player who controlled a spell as it began to resolve controls its effects to the end, also once it has moved itself to its owner's zone (`Resolving::controlled_by`).
- A card that a step moved from the battlefield is matched by who controlled it then (`clw_controlled_it`, CR 608.2h): "if you sacrificed a creature this way".
- A delayed trigger on an event of an object its spell or ability named follows that object whatever its types are by then (`prim/clw_named_object.rs`, CR 603.7c).
- "Put one of them onto the battlefield" offers what the move still finds (`clw_still_there.rs`, CR 608.2d); counters that cannot be put are not moved (CR 122.5) and are no choice of fabricate.
- A game read back from its log gives a copied card its printed lines and its picture's identity from the cards of the setup (`clw_recalled.rs`).
- The draw of the turn and the lore counters come before the abilities that wait at the start of the draw step and the precombat main phase go on the stack (`steps::acts_before_triggers`, CR 504.1, 505.4), so all of them are ordered together.
- A card cast from a zone other than a hand is a move from that zone for triggers (`triggers/detect.rs::moved`).
- Turn counts are fold tallies (`Tally::*`, `TurnTally`), cleared with the turn. A count over players something happened to this turn, or over opponents or each player, includes those who left the game since (`Scope::happened_to`, `Scope::ce6_counted`).

### On the way to the stack

- The sweep runs in `flow::next_in_turns` after state-based actions, before each priority decision (CR 117.5); state triggers (`triggers/state.rs`) only when a card has one.
- A trigger arising while others go on the stack waits a round (CR 603.3b); one without legal targets or whose controller or source left is removed (`TriggerRemoved`). Nothing goes on the stack during untap.
- Runs (`TriggerRun`) group one player's triggers put on the stack together, for "2 of 3" prompts; `TriggerEntry` carries `effect_words` and `public_cause`.
- The intervening "if" is `Scope::holds`; `DelayedTrigger` creates delayed triggers, which may carry their own intervening "if" (CR 603.4, 603.7c). On resolution `resolve/clread27_still.rs` asks the "if" again without the parts judged only at the trigger and without the level of a Class, which is no "if": a Class of a lower level lacks the ability (CR 716.2a).
- An effect that changes the counters put on something speaks of permanents and players: counters on a card in exile, also one the same batch puts there ("exile it with a void counter on it"), stay as they are, and no prohibition of counters on permanents stops them (`Pass::on_permanent`, CR 110.1, 122.1). The counters a token enters with are changed as those of a card are (`r109_tokens_enter`).
- Where the rules say which of several replacements comes first nobody is asked (`replace::Turn`): "would draw two or more cards" before each draw (CR 121.2), what changes damage before what changes the life it costs (CR 120.4b, 120.4c).
- An ability that resolves after its source has left remembers what it exiles as the source's (`memory::exiled_by`, CR 113.7a), for the rest of the ability and for what it leaves behind.
- What a permanent could produce goes by how much each ability adds (`mana_kinds::Made`): a land of two mana beside Damping Sphere could produce colorless alone, and a sacrificed one is read with the replacements in force (CR 106.7).
- What a replacement sends to exile instead of another zone is exiled with the permanent that replaced it (CR 607.2a): `replace/clread27_exiled_with.rs` remembers each object that ends there.
- New delayed triggers, effects and rules take the next free id as the batch folds (`batch_ids::FreshIds`), renaming later references in the batch; tokens get theirs in the replacement step (`w9c_fresh_tokens`).
- A player is asked for an order of the triggers they control only where it can matter (`triggers/queue.rs`, `order_matters`, CR 603.3b), whoever owns the sources. Two triggers of the monarch that hand on the title count as the same where one player controls both creatures, unless one of the two is held only while another player is the monarch and goes back as the first resolves.
- Eminence is two triggers: the one from the command zone does nothing once its card has moved (`resolve/clread12_eminence.rs`), the one from the battlefield says so with an `if` that counts the source. Two alike without that `if` (Oloro) resolve without their source (CR 113.7a).
- A name a step gives to its tokens stands for every token made after the replacement effects, for the same players when it named the tokens of some of them (`replace/mp1_named_tokens.rs`); "sacrifice it" sacrifices each of them.
- Cleanup ends damage and "until end of turn" effects in a batch of their own (`steps::wear_off`, CR 514.2), the delayed triggers that last this turn with them, so other delayed triggers see it and get priority (CR 514.3a).
- A rule that makes abilities trigger again because a creature dies leaves "whenever you sacrifice" alone (`ce6_by_the_act`).

## Combat and keywords

`keywords::keywords_of(state, id)` is the one reader of keywords: printed in rule order, then granted. Each keyword is a hook asked where the engine decides (`keywords/<name>.rs`):

| Hook | Keyword | Read by |
|---|---|---|
| `restricts_blocking`, `restricts_blocked`, `answers_evasion` | flying, reach, fear, intimidate, skulk, shadow, horsemanship, landwalk | `stops_block_between` in `block_options` |
| `min_blockers` | menace | `block_options`, `check_blockers` |
| `forbids_attacking` | defender | `can_attack` |
| `ignores_summoning_sickness` | haste | `can_attack`, `{T}` abilities, the views |
| `attacks_untapped` | vigilance | `attack_events` |
| `modifies_damage` (`DamageRules`) | first strike, double strike, deathtouch, trample, lifelink, wither, infect, toxic | `damage.rs`, the fold of `DamageDealt` |
| `adds_abilities` (a `defining` static) | changeling, devoid | `layers::outside` and the layers pass |
| `is_indestructible` | indestructible | state-based actions; `Destroy` |
| `restricts_targeting`, `restricts_player_targeting` | hexproof, shroud | `legal_targets` via `protects`, `protects_player`, `hexproof::ep23_player_hexproof_from` |
| `protects_from` (`Holder`, `Source`) | protection | `keywords::protected_from`: damage, `legal_host`, blocks, targets |
| `grants_timing` | flash | `priority_options` via `grants_instant_timing` |

- Keywords that are abilities (prowess, ward, equip, crew, cycling, ...) return DSL abilities from `adds_abilities`, read as printed.
- Damage:
  - A first-strike step exists when a combatant has first or double strike as blockers are declared.
  - An attacker divides damage freely (`damage::division`); the controller of a blocker of several attackers divides its damage (`blocker_division`, CR 510.1d). `DamageOptions.lethal` counts marked damage, deathtouch and what other attackers assign to the same blocker (`damage::lethal_left`, CR 702.19b); `excess` goes on under trample.
  - Lifelink is `LifeGained` in the damage batch. A life floor weighs the damage and the life gained of one batch together (`replace/cr1_damage_as_one.rs`, CR 120.4).
- Declarations: `AttackOptions.required`, `BlockOptions.required` (CR 508.1d, 509.1c), `min_blockers`, limits and taxes (`rules.rs`, `attack_tax.rs`, `block_tax.rs`); a breaking declaration is refused, a taxed one waits for payment. Tax costs beyond mana are picked after declaring (`announce/r6400_combat_costs.rs`).
- `Rule::R6400ChoosesBlocks` gives a defender's declaration to another player (CR 509.1a).
- Enlist (`r114_enlist.rs`) and banding (`keywords/banding.rs`, `CombatState::bands`) are chosen with the attack declaration. The controller of a banding blocker divides the attacker's damage (CR 702.22j), "as though it weren't blocked" included. A battle that is a creature neither attacks nor blocks (CR 508.1a, 509.1a) and leaves combat (`ce8_fights`).
- An attacker, blocker, planeswalker or battle that changed controller leaves combat as the event that did it folds (`w7d_leave_on_control_change`), and what is no creature any more with the housekeeping after state-based actions. The attackers of a planeswalker or battle go on attacking nothing (CR 506.4).
- A token entering attacking or blocking (CR 508.4) is never declared and triggers nothing. Tokens alike that one effect makes attacking are aimed by one question, how many attack each player, planeswalker or battle; tokens of several kinds are first offered one place for all (`resolve/prim/aims.rs`).

## Continuous effects

`Effect::Continuous` makes the effects of a resolved spell or ability (CR 611); data rules in [cards-dsl.md](cards-dsl.md).

- A `ContinuousEffect` (`effects.rs`) holds id, layer, selector, modification, duration, timestamp and source; creation fixes named permanents as `Selector::Objects(Vec<ObjectRef>)` (CR 611.2c). A rule or restriction over a group ("creatures can't block") reaches later arrivals: `Selector::Arriving` and `Rule::Arriving` keep the group with X, players and chosen things as the resolution made them (`later_arrivals.rs`), and each part of one effect takes its own objects.
- `layers.rs` derives every permanent at once and caches until the next event (`LayersCache`, kept across `layers::leaves_alone` events); dependencies (CR 613.8) are re-chosen after each effect. A layer with no reads between its effects skips the dependency search (`Pass::independent`); in any other an effect is tried against those alone that change what it reads of others or its own source (`Cand::beyond`), and one that picks by what each permanent is for itself is asked about the changed permanents alone (`Pass::changes_who`).
- The changes one static ability makes in a layer are one effect (CR 613.6): once the first has applied its others go next, so an older effect that waited for it waits for all of them ("is a Forest land" beside Blood Moon).
- A static ability naming another zone affects cards there (`layers::ep22_zones_named`); characteristic-defining abilities work everywhere; copy is the first layer.

### What is kept between events

- The layers of a state stand over an event that no effect in play reads (`layers/still.rs`). Each effect names what it reads besides the permanents (whose turn, what is tapped, the combat, the cards elsewhere, what happened before) and each event what it writes; an effect, amount or selector that is not listed reads everything. Who looks at a card outside the battlefield, or has the pass hold it there, reads what the characteristic-defining abilities of such cards measure too (`shown_elsewhere`, CR 604.3); the cards are looked through only while something does. A card whose ability reaches others from a graveyard or a hand (Wonder) has the pass read everything while it lies there, and a move of it is a change for all (`still::moves_a_reach`). A forgotten read shows in any debug build: it compares every kept result with a fresh pass, so the bot games and the `fuzz` families find it; `layers/still.rs` tests a table of effects over ten events.
- Some events work out only the permanents they name again (`still::Left::Except`, `still::patched`) and take the rest from the layers before the event; a run of such events is one reading. This holds while no effect in play reads any permanent but the one it applies to:
  - An effect that counts or picks by what others are (a Coat of Arms, a characteristic-defining count) makes the next pass whole.
  - A permanent that reads something else for itself alone (the graveyards of a Lhurgoyf) is changed by the events that write it (`still::Standing::own`).
  - A permanent that prints an ability for others counts as reaching them even once it lost it, since the ability applied in the layers before (CR 613.6).
  - A pass in which one effect may depend on another (CR 613.8) is never patched (`Layers::contested`): any permanent may decide their order.
  - Debug builds compare each patched result with a whole pass.
- Design for an effect that counts or picks by other permanents, not built: the unit to keep is the effect.
  - Its set and amount hang on the traits they read (`layers/reads.rs`, `layers/counts.rs`); an event names the objects and the traits it writes; an effect none of whose reads were written keeps both.
  - A layer runs again from the first effect that lost its result, for the permanents whose record differs. The order in a layer (timestamps, dependencies) is part of the key: a change of it runs the layer whole.
- Lists made from the layers (`layers::Lists`: what works, watches or replaces) follow them: an event that leaves the layers and brings no object leaves the lists, one that names the permanents it changes has the lists mended for those (`lists_but_for`). An ability on the stack is in none of them.
- Rules and layers ask each other: a pass that asks for the rules in force reads them off the permanents as printed, and what it read is kept for passes alone (`rules::RulesCache`), so the rules in force always stand on finished layers, whichever is asked first.
- A pass keeps the counts it makes (`layers/counts.rs`): "for each enchantment you control" on every Aura is counted once until an effect writes a trait the count reads, and "shares a creature type with it" once per set of kinds. Selectors that read anything but the layers are counted each time. The set an effect with "other" applies to is kept with its source in it.
- `GameState::keep_readings` holds what is worked out of one state (a player's mana, what a spell on the stack counts) while a caller reads it for several viewers.
- Layers, `block_options`, attachments and trigger detection (`Watchers`) must not scan per permanent; `crowded_turn.rs` bounds it on a crowded table.

### What the layers read

- `controller_of` is the controller after layer 2; `GameObject::controller` the one it entered under. A rule about what a player controls reads the first (`controller_of_object`).
- A granted ability fixes each `Pred::SameCard` to its object as it begins (`Ref::R111Object`).
- Text changes (CR 612, `text_change.rs`): `Modification::ChangeText {from, to}` in layer 3; `R612ExchangeTextBoxes` swaps two permanents' text as it was when the exchange began (`GameState::cls3_text_boxes`), whatever becomes of either.
- Restrictions (`CantAttack`, `CantBlock`, `DoesntUntap`, ...) have no layer and are read via `characteristics`.
- `ContinuousEffect::is_active` judges durations; `Duration::R113While` ends at the first failed check after a batch (`ContinuousEffect::ended`).
- The monarch, the initiative, a player's speed and rad counters are objects of the holder's command zone whose triggered abilities are the inherent ones (`ce7_titles.rs`, `w7b_rad.rs`; CR 725.2, 726.2, 702.179d, 728.1), so these wait on the stack and can be answered and countered. One on the stack resolves after its title has passed on.
- Layer 7c: counters change power and toughness or grant keywords; +1/+1 and -1/-1 annihilate (CR 704.5q).
- Modifiers (`modifiers.rs`) read what changes an object off the layers' record (`Held::applied`) without running any rule again.

## Control of players and spells

- Player control (CR 722, `player_control.rs`): `PlayerControlGained` starts at the player's next turn and ends at the one after; the latest wins. `GameState::player_controller` and `sees_as` read it. Decisions stay the controlled player's (`Engine::decision_owned`), shown to the answerer (`player_control::answerer`); the controller sees what they see (CR 722.3). A control with `while_resolving` holds only while that spell or ability resolves (`Effect::ControlPlayer`, Word of Command); with `land_mana` the player activates only mana abilities of lands they control.
- Spell control (CR 110.2): `SetController` on a stack object logs `SpellControlGained`; `ChangeTargets` asks the new controller.
- An `{X}` only a cleave, madness, foretell or freerunning cost holds is 0 otherwise (CR 107.3b, `ways::r283_keyword_x`).
- Restart (CR 727, `restart.rs`): `GameRestarted {by, kept}` returns cards to libraries as new objects, empties every list the state keeps beside them and reruns the opening with `by` first.

## Copies

A copy effect (CR 707) gives a permanent another object's copiable values (`copies.rs`); data rules in [cards-dsl.md](cards-dsl.md) (Copies). A copy of a flip card holds both halves: it shows the upper one until it is flipped itself, and a flipped permanent shows the lower half of what it becomes (CR 710.1c).

- Copiable values are a one-face `CardDefinition`; a Room, a flip card and a preparation card keep their second part, and no exception touches a prepare spell (`copies_whole`, `faces_excepted`, CR 723.3c). `PermanentState::copy` holds a `CopyEffect` begun by `Event::BecameCopy`; exceptions (CR 707.9b) apply when made (`CardDefinition::except`); a departed original is read from `Snapshot::copy`.
- Token copies are `TokenRef::CopyOf`. A token copy of a two-faced permanent has both faces and enters with the same one up (`copies::token_values`, `TokenCreated::back_up`, CR 707.8a), and so has the copy of a two-faced spell (`copies::spell_values`, CR 707.10g); a token of a permanent that only copies such a card has the one face shown. A card copied to be cast keeps its halves and faces (CR 707.12). Copies for a duration end with `CopyEnded`, checked in housekeeping for attachment- and tapped-bound durations.
- `ReplaceBy::AsCopy` (`must`, `except_if`, `r707_when_you_do`) copies as a permanent enters; an exception for a kind of permanent is judged on the permanent as it will be (CR 707.9f), "if you control that creature" on the one copied, and its counters go when another copy effect follows (CR 707.9e); a static copy (`Modification::R707CopyOf`, CR 613.2a) is kept in step by `copies::r707_static_copies`.
- `CopySpell`/`CopyAbility` with `each_target` copy once per other legal target; `R114CopySpellOnto` aims one copy (`r114_sole_target.rs`). A departed spell is read as the turn kept it (`tallies.left_spells`, CR 608.2h).
- A permanent turned over since an ability of its own went on the stack, or since its delayed trigger was set up, is not turned again by it (`clj3_face`, CR 701.27f).
- A target that has gone makes no other target of the set illegal: the rules a set has are checked again among those that are left (`clj3_without_departed`, CR 608.2b).
- Spell copies (CR 707.10) are `SpellCopied` tokens; the controller may choose new targets once per copy. New targets are chosen one specification after the other, each judged with those chosen before it and with the rules its targets have as a set; only targets that let the later ones be legal are offered (`resolve/prim/retarget.rs`, CR 115.7). Ability copies clone the `AbilityObject` (`AbilityCopied`). A copy pays nothing and still names what the original's cost took or tapped (`Choices::forget_cost_picks`).
- While it is night a permanent with daybound enters with its night face up, a token and a copy too (`replace/night.rs`, CR 702.145b); a double-faced card whose back is an instant or a sorcery does not enter that way (CR 701.27j) and never turns over (`day_night::can_turn_over`, CR 701.27e). Double-faced, meld, melded and so merged permanents are never turned face down (`mp6_turn_up::stays_face_up`, CR 712.13, 713.7, 731.2j).
- A replacement of a card's own is read from its printed abilities as it enters, though a rule of its old zone took them away (`ability_reader::arriving`, CR 614.12); the instruction of a spell about where its own effect puts a card comes before any other replacement (CR 614.15).
- A damage source that left is judged by replacements and shields as last known (`Pass::dealer`, CR 609.7).
- An effect about entering permanents judges each as it will be on the battlefield: under the player it enters under and as the copy it enters as (CR 614.12, `replace/mp6_entering.rs`). A land that is the type chosen as it enters keeps its choice until it is made, and loses it to what other cards make of the land. An effect about its own entering that a static ability gives it there works as it enters ("Commander creatures you own have ...").
- Two instances of a keyword with a cost are two ways to cast (`mp5_two_costs.rs`), and a keyword cost equal to a mana cost with `{X}` asks for its X.
- That a door of a Room is unlocked is no copiable value (CR 709.5, 707.2): a token copy and a permanent that becomes a copy have both doors and their own `Doors`, a copy of a Room spell keeps the door cast.

## Rules of the game

Rules that change how the game is played (`Effect::Rule`, `Ability::Rule`; [cards-dsl.md](cards-dsl.md), Triggers, replacement and layers).

- `rules.rs` gathers the rules in force once per state: resolved `Effect::Rule`s still lasting (`GameState.rule_effects`, `RuleCreated`, `RuleExpired`) and static ones.
- Each rule has one reader where it decides (`attack_tax.rs`, `rules::cast_permissions`, `prohibit::forbidden`, ...); a rule with no reader does nothing. `spend_as` prices a cast; what only some of the mana may do (`rules::permission_spends_as`) goes with the payment (`Spend`).
- `GameRule::CostColorsDrawn` (`cost_colors.rs`): the colours drawn come from seed, seat and round, not from the game stream; `ObjectView.cost_now` shows the drawn cost.
- Wider combat damage (`r109_combat_damage.rs`, CR 510.1, 702.19c to 702.19e): lethal damage counts what other attackers assign in the step, and a planeswalker that left passes the damage on to its player.
- The untap step asks one `ChooseCards` of permanents that may stay tapped; with none there is no question.
- `AttackOptions::required_attack` and `BlockOptions::required_blocks` declare only what is required, for bots, the clock and passive test seats.
- A face-down card a player looked at in exile stays known to them while it stays that object (`GameState.looked_face_down`).
- Damage reduction (`ReplaceBy::Subtract`, `Cap`, `Half`) is replacement, not prevention (CR 614.1a).
- Counters on entering are put by the permanent's controller as an effect (CR 614.1c); loyalty from a `+N` cost and a Saga's lore counter are not effects (CR 606.4, 714.3b), which decides what Doubling Season, Vorinclex and Pir change (`replace/cost_counters.rs`). Solemnity covers players' own counters only.
- Rules on mana are in `mana_replace.rs` (what a tap produces, CR 106.6), `r111_spend_as.rs` (spending as another color, CR 609.4b), `r112_not_generic.rs` and `r112_x_colors.rs`. `SpendManaAs { given: true }` holds for the abilities a permanent has from others alone.
- A `MayCast` that names "it" after its source or subject left the battlefield covers the card it became, one zone change on (`rules.rs`, `clread13_permitted`). A move to the top or bottom of a library asks for no order when the next step shuffles that library (`move_to.rs`, `clread13_shuffled_next`).
- Cast permissions: the uses of a `MayCast` with `once` or `limit` count for the effect that gives it, so each resolution brings a permission of its own; a static one counts on its source (`GameState::p158_limit_uses`). A use counts against the permission the card is played through (`rules::counted_permission`), one that counts nothing first; another player's graveyard, hand or top card is reached only when it names the owner or cards (`Cast::covers`). Pay-more-for-flash is an `AltCast`.
- The Ring's levels are no objects: the layers give the bearer each level, and a level's ability is `Grant::Ring { player, level }`; delayed triggers keep their ability's origin (`DelayedCreated.origin`).
- Morph, megamorph and disguise costs may have non-mana parts and changes they print of themselves (`announce/turn_up.rs`, `CostItem::Changed`); `ReplaceBy::PayOrGraveyard` (Mox Diamond) pays as the permanent enters.

## Phasing

A phased-out permanent (CR 702.26) is treated as though it does not exist (`phasing.rs`).

- It sits in `Zone::PhasedOut` with its `PermanentState`, public to all; attachments follow (`indirect`).
- The untap step begins with `phasing::in_events` (CR 502.1), then Phasing phases out.
- `TriggerPattern::PhasedOut` looks back, `PhasedIn` after.

## Loops

Loops follow CR 104.4b and 732 (`loops/`, `engine/loop_run.rs`).

- Detection: every answer is noted with how it was given (forced, a pass with or without `can_act`, a choice), and every priority decision outside an announcement is a point with a shape (turn, step, holder, the top of the stack) and counts (`loops/shape.rs`) that leave ids out. A cycle of up to 96 points (`MAX_PERIOD`) with events and no random number, repeated three times in one turn with the same answers, is a loop when its counts change alike: equally, or by amounts that grow evenly for life and counters. The record clears at a new turn, a manual action, a concession, a restore or a take-back. An engine rebuilt from the log starts it anew, so an unanswered loop is found up to three rounds later than in the game played through; CR 732.2a names no point for a shortcut.
- Answers compare by what they name: an id made in the cycle counts from the cycle's first (`relative`), and an `ObjectRef` keeps its id with the counter it has when the answer is given, so a permanent that is blinked each round is the same piece. The rest of the stack may grow; a cycle that only empties it is none.
- Wear (`shape::wear`): a permanent that loses counters, or comes closer to dying of damage or -1/-1 counters, in every one of the three cycles pays a cost that runs out.
- A loop is mandatory when nobody chose and nobody passed while able to act; bounded when some count falls each cycle, or poison rises. Life that falls and poison that rises bound it only until they have done all they can (`Found::ends_in`): a player still there without life (Herald of Eternal Dawn, Phyrexian Unlife) loses it forever, and the loop is a draw.
- Triggers that bring each other back before any resolves have no priority point between them (`loops/circle.rs`): twenty rounds of forced answers draw the game.
- A loop whose rounds differ by the targets chosen (rings of permanents that exile each other) repeats no cycle (`loops/maze.rs`, `engine/maze_run.rs`): after 120 answers in a row that were forced, passes without `can_act` or targets, a position that comes back (a cheap key of the board is compared first, the whole position only where that repeats) starts a walk over every legal target in copies of the game, at most 4,000 answers. When every way leads back to positions met, the game is a draw; a way out doubles the run the next walk waits for. A position tells objects apart, unlike a shape, and leaves out timestamps and what happened earlier in the turn.
- A choice between equals ends nothing (`loops/equal.rs`): the order of triggers that run the same rules, and which permanent of one name the legend rule leaves. A loop with no other choice, in which nobody passed who could act, is walked in copies of the game with every way of making them (`engine/equal_run.rs`); it is mandatory when each brings it back, else it is offered.
- An attack that names every creature of a name is known by that rule and not by the creatures (`loops/attack.rs`), so a loop of combats that brings one attacker more each round (Godo, Bandit Warlord with Helm of the Host) is offered, and each round of the shortcut attacks with those there are by then. An attack that leaves some of a name at home is compared by its creatures.
- A mandatory unbounded loop draws the game (CR 104.4b): `LoopDrawn {cards}`, `GameEnded { Draw }`. One that piles counters or damage on a permanent first runs `LOOP_PROOF` (200) rounds, as an ability may wait for them. A mandatory bounded one runs to its end as a shortcut.
- An unbounded loop whose only choices are targets and orders of triggers offers its driver the draw once it has been offered `LOOP_LEAVES` (5) times in a turn: nobody can refuse to go on, and no target was a way out.
- A loop that shows cards of a library is no shortcut (CR 732.2a), unless its driver mills them.
- Any other loop is offered as `DecisionKind::Loop` (`LoopOptions`) to the first chooser in turn order (CR 732.4); loops spending anything but life are not offered. Answers: `LoopAnswer::Repeat(n)`, `Stop` (`LoopStopped`) or, when allowed, `Draw`. The offer is logged (`LoopOffered`) and held until the next event, so a rebuilt engine asks it again.
- House simplification of CR 732.2b: others are not asked to accept the shortcut; they get priority after it.
- Running replays the cycle's answers through `apply`, stopping early at game end, a differing question or illegal answer (CR 732.5), `LOOP_CAP` (10,000 iterations, also the most a turn runs) or `LOOP_WORK` (90,000, the permanents and stack objects summed over its iterations). While running, priority offers only a pass (`priority::as_shortcut`). It logs `LoopRepeated(LoopSummary)`.

What comes of a round, by what it makes (`tests/plays/scripts/cle5_*.play`):

| Round | Example | Outcome |
|---|---|---|
| Mana | Basalt Monolith with Power Artifact; Devoted Druid with Vizier of Remedies; Pili-Pala with Grand Architect; Peregrine Drake with Deadeye Navigator; Isochron Scepter with Dramatic Reversal | offered |
| Tokens | Midnight Guard with Presence of Gond; Dualcaster Mage with Twinflame; Kiki-Jiki with Pestermite | offered |
| Permanents entering (blink) | two Felidar Guardians with Impact Tremors | offered |
| Permanents dying | Gravecrawler with Phyrexian Altar; Kitchen Finks with Melira and a sacrifice outlet | offered |
| Counters | two Enduring Scalelords; Spike Feeder with Archangel of Thune; Scurry Oak with Rosie Cotton | offered |
| Damage or life | Walking Ballista with Heliod; Sanguine Bond with Exquisite Blood | offered, ends with a player |
| Mill | Felidar Guardians with Altar of the Brood; Basalt Monolith with Mesmeric Orb | offered |
| Combats | Savage Ventmaw with Aggravated Assault | offered |
| Nothing, with no choice | three Oblivion Rings; Worldgorger Dragon with Animate Dead; Polyraptor with an enrage source | draw |
| Damage, with no choice | Stuffy Doll with Guilty Conscience | runs until the player loses |
| Turns | Time Sieve with Thopter Assembly | not offered: a card is drawn each turn |
| Cards drawn | Niv-Mizzet with Curiosity | not offered: the cards are not known |
| A cost that runs out | Walking Ballista without lifelink, Devoted Druid alone, Goblin Bombardment | not offered |

## Extra turns and phases

The turn is a fixed run of steps (`turn.rs`, `steps.rs`) with two queues (CR 500.7, 500.8).

- `GameState::extra_turns` holds extra turns (`ExtraTurn { player, skip_untap }`), latest first; `TurnState::ahead` lists phases still to begin. An added combat gets a mark (`TurnState::r109_marks`) for `Duration::R109ThatCombat`. `GameRule::SkipExtraTurns` logs `ExtraTurnSkipped`.

## Combat forecast

`forecast::combat_forecast(&GameState) -> CombatForecast` says what the remaining combat damage would do if dealt now; derived on every call, never stored.

- It plays the damage steps on a copy with the real code (damage events, fold, state-based actions, game end, housekeeping, `replace::process`), answering questions with the first option; `depends_on_choice` marks when another would change the numbers.
- It covers attackers, the creatures they take and the attacked planeswalkers and players, with the life after and whether a player dies.
- `pending_combat_forecast` is the guarded form: `None` before attackers, with none left, and after the last damage.

### Preview

`Engine::preview_forecast(seat, &answer)` (`preview.rs`) forecasts a pending DeclareAttackers or DeclareBlockers answer without giving it: the answer takes the real path on a clone, so the preview cannot disagree with the forecast after it. Nothing is logged, no randomness is drawn and the hash is unchanged.

### Stack forecast

`stack_forecast::stack_forecast(&GameState)` says what the top stack item would change if it resolved now (`ForecastChange`), players first.

- It resolves on a copy with the real code and settles state-based actions, then compares.
- None while something resolves, when nothing public changes, or when the result depends on more than public state: a question, randomness, a draw, a look, reveal or search, a card leaving a hand or library, a reorder, a turn-up.
- None past `MAX_WORK` (events folded times permanents on the battlefield), so a sweep of a crowded table holds nobody up.
- `Engine::preview_targets(seat, &answer)` (`engine/preview_targets.rs`) gives the same list for a spell's `ChooseTargets` answer.

### Losing

Who and what a player fell to is kept with the loss (`fall.rs`, `GameState::fall`, `PlayerView.fall`), so the end of a game, the log and a pod name it.

- A `Fall` has how (`Attack`, `Effect`, `Commander`, `Poison`, `Payment`), by which player, how much, and the card where one card did it. The combat damage of one player is one attack ("Cy's attack for 24"), with a card only when one creature dealt it all; commander damage and poison count what gathered over the game.
- `Hurts` gathers what took life or gave poison since the last check of state-based actions and starts anew with the next hurt after priority was given; a loss reads it. An empty library, a concession and a leader's fall have no `Fall`: the reason says all.
- The card is named to a viewer only while its object is not hidden from them (`project.rs`, `fall_view`).
- `PlayerView.lost_turn` is the turn of the loss: the end of a long game tells the last falls and the viewer's own.

### Counted amounts

A step that works out a variable amount says so: `StepDone.amounts` lists `Counted { value, reason }`, the reason in the card writer's words (`mtg_cards::read::amount_words`). The object a trigger saw, a target and what was paid are named (`counted.rs`, `table_words`: "Regisaur Alpha's toughness"), only by a public name; words of the rules' own workings are left out.

- `Scope.noted` (`resolve/counted.rs`) records each amount that is not a printed number or announced share, at most four per step; amounts inside conditions or other amounts are not noted, nor any that reads a hand or library.
- `resolve::amounts_ahead(state, id)` previews them for `ObjectView.amounts`: each effect of the rules, and for a `Modal` the effects of the modes chosen, in the order chosen.
- Amounts stay on a hidden `StepDone` (`HiddenEvent::StepDone.amounts`).
- A `SpellPaid` note after `SpellCast` words the alternative and optional costs paid and each mode chosen that has a cost of its own (Spree, Tiered: `paying {1} for "Destroy target artifact"`, the text cut at 80 letters; `announce/paid_words.rs`); an `If` on how the source was cast says so on `StepDone.branch`.
- A chosen option is told by an `OptionTaken` after its `ChoiceMade`; a vote or a pick made in secret has none before it is shown.

## Verification

- Invariants (`InvariantChecker`, `mtg-testkit`): per-event checks on every event; whole-state checks and the replay hash every 25 answers (`FULL_CHECK_EVERY`) and at game end. Every bot campaign runs under every invariant and replays a seeded game twice.
- Lists beside the objects: `GameState::stale_ids` (`stale.rs`) names an entry about an object, an effect or a player that is gone, and the invariants find none in any fuzz game. It and `restart.rs` name every field of the state, so a new field says there whether it loses its ids or why it keeps them.
- Scenarios (`Scenario`, `Driver`) set up a state, script answers and assert, over tables of cases at two to four seats. A new decision, event or view field comes with a table test, a fuzz campaign over a deck that uses it and a `hidden_info` case if it can leak.
- Fuzz: seeded bot games at 2, 3, 4 and 6 players over seeds `0..n`; `MTG_FUZZ_GAMES` sets n (`MTG_FUZZ_GAMES=500 cargo test -p mtg-testkit --test fuzz --test fuzz_mz`), `MTG_FUZZ_FROM` shifts them; `MTG_SEED_WORKERS` sets parallelism (one thread under `RUST_TEST_THREADS`).
- `Watchdog` panics on runaway games with seed, turn, last answers and decks; bots stop casting above `CROWDED_TABLE` (300) permanents; `PlayOptions::runaway_fails` reports `FailureKind::Runaway` instead.
- Smoke gate: `smoke.rs` plays one card in bot games at two and four seats ([cards-dsl.md](cards-dsl.md), Read tier).
- `RandomBot::new` keeps choices fixed because seeded fixtures replay its games; new behaviour is an opt-in (`with_partial_payments`).
- Independent checks: payments against an exhaustive search, the forecast against bot games, colour identity against Scryfall, replay at every point against the live hash (`pipeline_log.rs`).
- The test binaries of `mtg-testkit`, the walks over every card and the scripted plays are in [testing.md](testing.md).

## Rules coverage

Deviations from the Comprehensive Rules:

- The deathtouch mark lasts until cleanup; CR 704.5h looks only at damage since the last check.
- A creature deals regular-step damage when it has double strike at that step or had neither first nor double strike as the first-strike step began (`CombatState::first_strikers`, CR 510.4, 702.7c).
- The counters of damage (infect, wither, toxic) are events of their own after the damage in its batch, put by the controller of its source (`replace/damage_counters.rs`, CR 120.3): replacement effects, prohibitions and triggers on counters apply to them.
- An effect that lasts until a player's next turn outlives the player who leaves the game: it ends as that turn would have begun (`TurnState::passed`, CR 800.4m).

Readings of the rules:

- The legend rule asks one question per name and player, before the deaths of its pass, which leave with the permanents not kept; two names are two batches (CR 704.3 makes them simultaneous).
- An Aura spell is rechecked with the targeting rule; an Aura entering uncast may enchant a hexproof creature. An Aura that enters as a copy is attached as the last step of its batch, and of two moves of one permanent in a batch its controller chooses one (`replace/cr1_after_all.rs`, CR 303.4f, 400.6).
- A state trigger (CR 603.8) is looked for where a player would receive priority and after each batch of events within a resolution (`Engine::fold_and_log`), not while a spell is cast or a cost paid.
- A card off the battlefield has only its printed abilities. A static ability working from another zone has timestamp 0; an ability from a hand or library names its source as it goes on the stack ([protocol.md](protocol.md), Visibility).
- A once-each-turn ability is not repeated by an additional triggering.
- A player who can't lose life takes damage without a loss and can pay no life, for a cost or a Phyrexian symbol (CR 119.8); an exchange or a set life total below theirs does not happen.
- What a replacement of damage takes off the battlefield (Dralnu, Lich Lord) is dealt the damage of the same batch first; two such replacements sacrifice different permanents.
- The ways to pay a cost under a rule like "spend white mana as though it were red" are counted by how much of each type is spent (`r111_spend_as.rs`), and the most X is searched upward from 1: an X of one color has X + 1 ways, not 2^X.
- A batch of `BecomesTarget` and `PlayerBecomesTarget` is the targets of one spell or ability: one trigger for each that targets, whoever controls it.
- A target named without a zone is a permanent (CR 109.2, `targeted_as`): "a creature you control becomes the target" and "a spell that targets a creature" pass over creature spells and creature cards in a graveyard.
- A creature that must block and can be added must be in the declaration; the maximum (CR 509.1c) is judged by adding, never moving, blockers. A requirement on an attacker (blocked, by two or more, by a creature of a kind) is unmet only while a creature could meet it by joining, by moving without giving up another, or in place of a free blocker of a full block; it never asks for more blockers than the attacker may have. A creature that must block several attackers and may block that many is listed once for each in `BlockOptions.required`; it blocks each of them that has room for it. A blocker that may block several names the attackers a rule asks it for in `BlockerOption::named` and owes a block of each; every other attacker it can block stays offered.
- A granted static ability applies only in layers after 6.
- There is no damage assignment order (CR 509.2, 510.1c): lethal damage matters only for trample.
- A mana ability resets the passes in a priority round (CR 117.4, literally).
- Triggers that cannot differ go on the stack in trigger order without a choice.
- "A player wins the game" makes every other player lose (CR 104.2a); two winners make a draw.
- The way to pay a hybrid or Phyrexian symbol is chosen with the payment, after the total is known. A reduction by colored mana counts as if the half it names were announced (CR 601.2b, 601.2f): it takes plain symbols first, then hybrid ones, a Phyrexian one last.
- Life for a Phyrexian symbol is announced before the total is worked out, so a limit on the total ("can't reduce the mana in that cost to less than one mana", Trinisphere) counts only the mana left (CR 601.2b, 601.2f): the payment carries the generic mana each number of symbols paid with life adds (`clphyr_life`, `Spend::clphyr_more`). A symbol K'rrik lets life pay is paid after the total and adds nothing.
- "You may pay 2 life rather than pay that mana" (K'rrik) turns every symbol that can be that color into its Phyrexian form (`ManaCost::with_phyrexian`): `{2/B}` into `{2/B/P}` and `{C/B}` into `{C/B/P}`, which no card prints.
