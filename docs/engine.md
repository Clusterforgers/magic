# Engine

Design of `mtg-engine` (the rules engine) and `mtg-testkit` (scenarios, bots, invariants): its invariants and where each rule lives. Per-keyword and per-effect detail is in the code (`keywords/`, `resolve/prim/`, `announce/`) and its rustdoc; the card data in [cards-dsl.md](cards-dsl.md); the wire form in [protocol.md](protocol.md).

## Shape

- `Engine` offers `new`, `resume`, `apply`, `concede`, `decision`, `decisions`, `apply_for`, `state`, `events`, `state_hash`, `add_continuous_effect(_from)`, `add_rule(_from)`, `checkpoint`, `restore`, `preview_forecast` and `preview_targets`; `replay(setup, events)` rebuilds a state.
- One `Event` enum and one `apply_event` fold: the state is the fold of the events. Characteristics derive from base values plus continuous effects (layers) and are never mutated.
- A game has two or more seats (`PlayerId(u64)`), turns and priority run in APNAP order, and no player set is a fixed-width mask (`tests/game/many_seats.rs` plays 8 to 24 seats).
- Each `Decision` kind carries its legal options and has an `Answer` of the same name, in `choose/<kind>.rs`: Mulligan, BottomCards, Priority, PayMana, DeclareAttackers, DeclareBlockers, AssignDamage, Discard, the spell and ability questions (ChooseTargets, ChooseMode, ChooseNumber, DivideAmount, ChooseCards, OrderCards, Scry, YesNo, ChooseOption, ChooseCosts, OrderTriggers, ChooseReplacement) and Loop ([Loops](#loops)).
- One question: what belongs together takes one answer, which the engine unfolds into the single answers, so state and log are the same and the single answers stay legal.
  - `TargetOptions.divide` (`announce/division.rs`) offers the amount with the targets (CR 601.2c, 601.2d); `TargetChoice::Shares` gives both, `TargetChoice::Targets` leads to `DivideAmount`. `lethal` is the least share that destroys each legal target.
  - `Engine::as_one` (`resolve/as_one.rs`) finds a run of equal `YesNo` or `ChooseOption` questions of one resolution: several mana, or the same choice about each of several cards. A run ends where another player answers, a payment asks for mana or something new is seen. `Answer::AsOne` holds one answer for each; `most_yes` is how many can be paid for.
  - `Engine::same_question` (`triggers/same.rs`) names a question that equal triggers ask one after the other: those that wait beside it for their choices on the way to the stack, or the ones under it on the stack that ask when they resolve. `SameQuestion` says how often it is asked (`times`), whether an answer may stand for another member's question (`takes`: the same kind, words and still legal) and whether the group still stands. A yes that costs more than mana makes no group. Each trigger still resolves by itself and each answer is logged on its own, so replays need nothing new.
  - `AsOne.then` is the question an answer leads to at once, answered by a second answer or left to be asked: `Number` (how much, with whether to pay), `Targets` (the targets X counts, with X: `Pending::targets_of_x`, only where every X asks for exactly X targets among the same ones), `Split` (which cards of a search go to the first of two places). The engine takes the answers in the order of the rules, so X is announced before its targets (CR 601.2b, 601.2c).
- `choose::sole_answer` is the one answer the rules leave a question whose options every player sees (forced targets, the only mode or option, a No to an unpayable cost unless a hidden card decides: `YesNoOptions::unseen`); questions that can be backed out of have none. The table gives it out of Full Control ([server.md](server.md), Windows).
- `FormatRules` has two implementations, `Normal` and `Commander`; the engine reads table-overridable values through `RuleSet` ([House rules](#house-rules)), never the trait.
- `caps()` names the primitives the engine runs; `RUNS` in `caps.rs` is the one list, and a card is never Verified for a primitive not on it.
- `MulliganOptions` states the resolved mulligan costs (`free_mulligans`, `can_mulligan`, `bottom_if_keep`, `bottom_if_mulligan`) so clients never compute them.
- The opening asks every seat at once (`Engine::decisions`, `mulligan::open_decisions`); `apply_for` takes answers in any order and a round waits for all. A final hand with an `Ability::OpeningHand` card then asks `ChooseCards` (CR 103.6, `OpeningCardsPlayed`).
- Seams: an effect is `resolve/prim/<effect>.rs` (one without an implementation is `ResolveError::Unsupported` with no `Caps` entry, so its card is never offered); a keyword is `keywords/<name>.rs`, read through `keywords_of`; replacement is `replace::process` in `Engine::commit`, and a game with no replacement effect (`Possible.replacements`) passes batches unchanged.

## House rules

- `HouseRules` (`mtg-core`, `house.rs`) is what a creator sets in place of format values: every field an `Option` (`None` keeps the format's) except the `handicaps` list. `validate` names the first field out of range (`HouseRuleError`); `validate_for(seats)` also checks handicap seats. The fields and `validate` are the rules and ranges.
- `GameSetup::validate` checks them (`SetupError::HouseRules`); they are copied into `GameState` and hashed, so a replay needs its setup.
- `RuleSet` (`GameState::ruleset`) is the format with house rules over it, the one place the engine reads these values; per-seat values read the handicap first. `FormatRules` supplies `starting_life`, `mulligan_rule`, `skips_first_draw`, `max_hand_size` and `poison_threshold`; `max_mulligans` is at most hand size plus free mulligans.
- A new rule is one `HouseRules` field with its range in `validate`, one `RuleSet` method and its readers, a protocol and web entry, and a table test.
- Beyond numbers: `turn_limit` (highest life wins after a round, a tie draws); `winning_life` (`OpponentReachedLife`); `empty_library` `reshuffle_graveyard` (`LibraryRefilled`); `deck` (`DeckRules`: `singleton`, `color_identity` (legacy key `colour_identity` still read), `deck_size`, `max_copies`) and `commanders_per_seat` relax `validate_seat`; `attack_range` (`RuleSet::defending_seats`); `open_hands`, `team_hands`, `revealed_library_top`, `open_decks`, `opening_hand_smoothing` ([protocol.md](protocol.md)); `take_backs` (on unless false); `mulligan_style` `london`, `paris` or `vancouver` (Paris plus scry 1); `mana_burn` (`ManaBurned`); `commander_tax` and `commander_damage`.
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
- Shared combat (`party_attacks`, CR 805.10b): the active team makes one combined attack, legal as a whole. Each player in turn order declares their own creatures (`AttackOptions::party` shows earlier choices, limits reduced); each choice but the last is `AttackersChosen`, the last makes the one `AttackersDeclared`, checked whole (limits, requirements, costs, exert, bands, "attacks alone"). Each pays their own creatures' taxes (`attack_tax`, `R6400Share`). A set illegal only together is refused (`AttackChoicesRefused`) and re-asked; after two refusals the engine declares the plain legal attack.
- Shared life (CR 810.9): `FormatRules::team_life` (30, Commander 60) or the table's starting life, no handicaps; the fold copies every change to teammates (`share_life`). Setting the life of each player of a team sets the shared total once, through the player the team chooses (`fe1n_life::set`, a `ChooseOption` of its players asked of its first player named, CR 810.9d); teammates exchange no life totals (`fe1n_life::exchange`, CR 810.9e). Poison counts together against 15 (CR 810.10); a rule against losing or winning holds for the team (`w17b_statics.rs`, CR 810.8a); a teammate's loss is the team's (CR 810.8a).

## Commander

`Commander` (`format/commander.rs`, CR 903) is a `FormatRules`; commanders and their counts are in `commanders.rs` and `GameState::commanders`.

- Setup: `PlayerSetup::commanders` (one or a pair) start in the command zone; a format without one refuses them (`SetupError::NoCommandZone`). `FormatRules::validate_seat` gives one `DeckError` per rule: count, eligibility (`CardDefinition::can_be_commander`), pairing (`partners_with`), size 100, copies (`singleton_limit`), colour identity ([deck-check.md](deck-check.md)).
- Partner keywords and `Rule.CanBeCommander` are deck-building rules; Partner with also adds a trigger. A pair's identity is the union.
- `CardDefinition::color_identity` is the union over faces of colour indicator, cost colours, mana symbols of run and by-hand rules text (reminder text excluded) and basic land types; a meld result adds its pieces' (`with_meld_identity`). A corpus test holds it equal to Scryfall's.
- Rules: 40 life, London mulligan with one free (CR 103.5c), first draw skipped only at two players (CR 103.8), `Zone::Command(seat)`.
- A commander is an object id fixed at setup and kept through zone changes; tokens and copies are not commanders. Commander state is hashed only once non-empty.
- Casting: `ways::of` offers it from the command zone at its type's timing; the tax (`commander_casts` × `RuleSet::commander_tax`) is an increase in `announce/modifiers.rs` before reductions.
- Return (CR 903.9): in a graveyard or exile it is a state-based `YesNo` after the legend rule (`ZoneChanged` to `Zone::Command` or `CommanderStayed`); to a hand or library, or drawn, it is a replacement candidate (`Origin::Commander`).
- Commander damage (CR 903.10a) counts combat damage per (commander, player); `Commander::loss_condition` applies `RuleSet::commander_damage` (`LossReason::CommanderDamage`).

## Companion

A companion (CR 702.139, `companions.rs`) is named before the game and kept outside it; cards carry `Keyword::Companion(DeckCondition)`.

- `PlayerSetup::companion`; `FormatRules::validate_companion` checks the deck meets the condition (`DeckError::NotACompanion`) and, in Commander, the identity. `DeckCondition` (`Each`, `Distinct`, `ExtraCards`) has one evaluator (`DeckCondition::check`) shared with the deck check.
- `GameState::companions` keeps the definition, its future object id and a `CompanionStage` (`Hidden`, `Revealed`, `Brought`); outside the game it is no object.
- The opening reveals companions after `FirstPlayerChosen` (`CompanionRevealed`). `PriorityAction::BringCompanion` (offered as `PriorityOptions::companion` at sorcery timing for {3}, no modifiers) pays via `announce/companion.rs` and logs `CompanionBrought`, putting it in hand without the stack.

## Attractions

Attractions (CR 717, `un33_attractions.rs`); cards carry `Effect::OpenAttraction`, `Effect::RollToVisit` and triggers `Visit`, `RolledToVisit`, `OpenedAttraction`.

- `PlayerSetup::attractions` is the deck, top first, each with its `Lights`; cards are face-down objects (`FaceDown::Attraction`) in the command zone, ordered by `GameState::attraction_deck`, shuffled after the libraries (CR 103.3a).
- Opening (CR 701.51) moves the top card onto the battlefield. Rolling to visit (CR 701.52) is `DieRolled` and `RolledToVisit`; visit abilities trigger and count in `TurnTally::AttractionsVisited`. The active player, each of them in turn order in a shared team turn (CR 805.4), rolls as the precombat main begins while controlling an Attraction (CR 505.5).
- The junkyard (CR 717.6): an Attraction card going to a hand, library or graveyard goes to the command zone face up instead (`Origin::Junkyard`).
- `VisitedAttraction` triggers per Attraction visited; `Effect::ClaimPrize` logs `PrizeClaimed`, triggering `Prize` and `ClaimedPrize`.

## Contraptions

Contraptions (Unstable release notes, no CR rule; `p170b_contraptions.rs`); cards carry `Effect::P170bAssemble`, trigger `P170bCranked` and replacement `ReplaceWhen::P170bAssembles`.

- `PlayerSetup::contraptions` is the deck, face-down objects (`FaceDown::Contraption`) in the command zone (`GameState::contraption_deck`), shuffled after sticker sheets are chosen.
- Assembling puts each top card on a sprocket the player chooses (`P170bAssembled`); an empty deck assembles nothing. Each Steamflogger Boss replacement multiplies the count (`replace/p170b_assemble.rs`).
- As the precombat main begins (after the roll to visit), the sprocket marker moves 1, 2, 3, 1 (`P170bSprocketMoved`) and the player chooses which Contraptions on it to crank (`P170bCranked`). At their end step they may move one to another sprocket (`P170bReassembled`). Each active player of a shared team turn does all of it, in turn order.
- The scrapheap follows the junkyard rule (`un33_attractions::junkyard`).

## Stickers

Stickers (CR 123, `un34_stickers.rs`); a sheet lists `Ability::Sticker`, cards carry `Effect::PutSticker`.

- A sheet's text compiles into stickers (`compile/un34_sheets.rs`): a free name sticker per word of its name, three free art stickers, and one per "{TK}{TK} — ..." line; lines no reader joins read whole from `read/un34s_wholes.json`.
- `PlayerSetup::stickers`: with more than three sheets, the opening picks three at random (`StickerSheetsChosen`, CR 103.2d).
- Putting one on asks the object (`ChooseCards`) and an unused, affordable sticker (`ChooseOption`), then logs `CountersChanged` (tickets) and `StickerPut`. `up_to` N asks one at a time; the last name sticker's unique vowels feed `Amount::StickerVowels`. The player says after which word of the name a name sticker goes (`StickerPut.ce6_after`, CR 123.6b).
- Stickers stay with a card in every zone. On the battlefield each applies through the layers (`un34_stickers::effects`): names in layer 3 (`Modification::AddNameWords`; `GameState::name_of`), abilities in 6, power/toughness in 7b. `Modification::R114StickerAbilitiesOf` lends sticker abilities to another object; `r114_free_at_most` N puts one costing N or less for free.
- Sticker kicker (`Rule::R114StickerKicker`, `announce/r114_sticker_kick.rs`): each paid kick picks a sticker for the spell; others see the spell as kicked, it and its permanent do not.
- `Amount::NameStickers`, `StickerLetters` and `StickerStats` count name stickers, letters and sticker stats; `StickerPut` reads as `Did { PutSticker }` and by kind.

## Campaign seats

Seat rules for Delves fights ([delves.md](delves.md)), set in `PlayerSetup`:

- `emblems`: command-zone emblems from the start (`emblem_definition`): relics, upgrades, boss cards. Cost modifiers work from them.
- `satchel` (`satchel.rs`): a hero's earned cards in the command zone, offered like cards in hand (no tax); once cast they never return. `satchel_reusable`: a boss's cards that return as they leave the stack or battlefield (`Origin::Satchel`), each cast {2} more per earlier one (`SATCHEL_TAX`), added with the commander tax.
- `boss_sheet` (`boss_sheet.rs`): the boss's public record (innate, modifier, relics, phases) read only by the view (`BossView`).
- `opening_lands` (`opening_lands.rs`): the opening hand holds `OpeningLands` (`BOSS` 2 to 4) with no mulligan; a hand out of range swaps cards with the library, then shuffles.
- `spirit` (`spirits.rs`): a seat at 0 life with a living teammate becomes a Spirit (`BecameSpirit`): its cards outside library and command zone leave, it gets the haunt emblem and one ectoplasm, paid by `CostItem::SpendCounters`. Opponents cannot attack or target it (`spirits::shielded`). `Effect::Revive` brings it back (`SpiritRevived`). A team with no living player loses.
- `phases` (`phases.rs`): the next phase emblem arrives as a state-based action at its life threshold (`PhaseBegan`).
- `schemes` (`schemes.rs`): at each boss turn start the scheme in motion leaves; on scheme turns (after the lull, every `scheme_every`th) the next becomes an emblem (`SchemeSetInMotion`). The view shows the scheme, the Omen and turns until it (`BossView.scheme`, `omen`, `omen_in`).
- `leader` (`schemes.rs`): a minion loses with its leader (`LossReason::LeaderFell`).
- Spotlight (`spotlight.rs`), with Spirit seats and a boss side: pressure from the boss side on each hero, the cap and focus (`Ref::Spotlit`, `PlayerView.eyes`), the grace, and the lull; boss seats never lose to commander damage. `spotlight_aim.rs` names whom boss attacks and targets go at (`attack_aim`, `target_aim`); another choice logs `Event::FocusShifted`.
- Rivalry (`rivalry.rs`): damage between players over the last two rounds; only bots read it ([bots.md](bots.md)).

## Determinism and recovery

- Random choices use a ChaCha8 substream keyed by (seed, counter in state); events carry results (a shuffle's order, a roll's result), so replay needs no RNG.
- A move that shuffles cards into a library shuffles it though no card goes there (CR 701.24): the library of an owner whose card has left, and of the player whose graveyard or hand the cards were to come from (`move_to::shuffling`).
- Dice: `DieRolled` carries the result and the `natural` number; `Rule::R6402ChangeRoll` changes it as `RollDice` resolves (CR 706.2, `R6402DieChanged`). A cost's die (`CostItem::R114RollDie`) asks the same rules in payment. `r706_dice.rs` asks at every roll (`DecisionKind::R706ChooseDice`) for `Rule::R706IgnoreChosen` (CR 706.6) and `Rule::R706Reroll` (CR 706.2b). Every die spends one substream.
- Blocks as piles (`r509_piles.rs`, `Rule::R509BlockPiles`, Camouflage) and sectors (`p170a_sectors.rs`, `Keyword::SpaceSculptor`) are their own decisions (`R509BlockPiles`, `P170aAssignSectors`).
- A coin flip (CR 705) asks the call (`ChoiceOption::Side`); `CoinFlipped` logs call, side and `won`. A flip that only looks for heads (`FlipCoin.heads`) asks no call and is neither won nor lost (`uncalled`, CR 705.2).
- A half-finished cast lives outside the state; backing out (`Answer::Undo` or `Cancel` where `can_cancel`) drops it with no event. `Answer::Undo` also undoes the mana abilities activated just before ([Take-backs](#take-backs)).
- Answers are validated before any mutation. A fold failure rolls back by replay; `checkpoint`/`restore` let the server undo a step it failed to persist.
- `concede` is legal any time (CR 104.3a): `PlayerLost { Conceded }` and normal elimination.
- A turn whose active player left goes on without one (CR 800.4): `active_player` is `None`, untap, draw, attacks and discard are skipped, priority starts with the next player (`active_or_next`); `TurnView.active_left` shows it.
- An ended duration stops applying at once; the later `EffectExpired` only prunes.
- `FailedDrawsChecked` closes the failed draws of a player in the check that reads them, so one lasts for one check (CR 704.5b, 704.7).
- A state-based move to the graveyard names its rule (`ZoneCause::StateBased(StateRule)`, `sba_rule_tests.rs`); a stored bare `"StateBased"` reads as `StateRule::Unnamed`.
- World rule (`rul5_world.rs`, CR 704.5k): of several permanents with the supertype World the one with the newest timestamp (of its copy effect, if any) stays, whoever controls them; none does when the newest became world permanents in one batch (`Ce8WorldsTogether`).
- Order of a graveyard (`ce8_graves.rs`, CR 404.3): the owner of two or more differently named cards put into one graveyard in one batch (`Ce8GraveTogether`), those of a merged permanent among them, orders them before the next instruction or check, batch by batch when several wait. Asked only in a game where a card reads that order (`Possible::ce8_graves`).
- Damage as one event (`deal_damage.rs`, CR 120.3): `DealDamage` steps side by side for one source are one instruction ("1 damage to each creature and each player"); the first deals them all, so lifelink gains once.

### Take-backs

- `take_back.rs` keeps the last action (`LastAction`: cast, activation or land play), its log position and generator position, starting at the mana abilities activated just before it (`ManaRun`).
- It stays on offer through passes and the player's own later questions and mana abilities; another player's action ends it (`OtherPlayerActed`), as does the player's own later action, a manual action or a concession (`MovedOn`).
- `Engine::take_back_offer(player)` names it (`TakeBackOffer`) or a `TakeBackRefusal`: `Off`, `Nothing`, `OtherPlayerActed`, then by an exhaustive match over events since: `CardDrawn`, `CardRevealed`, `LibrarySearched`, `LibraryShuffled`, `Random`, `MovedOn`.
- `Engine::take_back(player)` rebuilds from the log before the action and logs `TookBack {player, kind, name}` (no object id).
- With `set_rewind_on_cancel` (set by the server), `Answer::Undo` after a `ManaRun` rewinds the run the same way, without a note.
- A rewind keeps the cut events for `restore`; `cut_since(checkpoint)` tells the server where the log was cut.

### Undoing mana

- `mana_undo.rs` (on whatever `take_backs` says; CR 605): each activation of the `ManaRun` is a `ManaTap`. `Engine::mana_undo(player)` lists each source once (sent as `PriorityOptions.undo_mana` via `Engine::offered_decision`), with a `ManaUndoRefusal`: `Triggered`, `DidMore`, `Spent`, `Since`. A pass or other action ends the run.
- `PriorityAction::UndoMana(source)` rebuilds without that activation, keeps later ones and logs `ManaUndone {player, source}`.

### Going back

- `go_back.rs` lets a player take back their passes to an earlier step while nothing irreversible happened. The engine keeps the last 64 answers (`KEPT_PASSES`) as `PassPoint`s.
- `Engine::go_back_offer(player, chosen)` names the latest pass in another step that `chosen` accepts (`GoBackOffer`) or a `GoBackRefusal`: `Off`, `MovedOn`, `Busy`, `Nothing`, then from events since `CardDrawn`, `CardRevealed`, `LibrarySearched`, `LibraryShuffled`, `Random`, `Acted`, `Declared`, `Chose`, `Changed`, and for answers since `Chose` or `OtherPlayerActed`. Only passes, step starts, untaps, phasing, emptied pools, wear-offs and notes pass; the draw step's draw refuses.
- `Engine::go_back(player, at)` rebuilds before the pass and logs `WentBack {player, step, active}`; the cut events leave the log. Earlier passes stay on offer, step by step.
- The engine cannot tell a chosen pass from a server-given one; the server's `chosen` accepts only the seat's own, and `Engine::passed_since(player, at)` names others who passed ([server.md](server.md), Going back).

### Fail-soft resolution

- A card in state `Read`, `Forge` or `Unverified` runs unproven rules ([cards-dsl.md](cards-dsl.md)). When a resolution step of a source with `read` returns a `ResolveError`, the engine keeps the folded steps, drops the rest and logs `AbilityLeftToTable {source, controller, text}` so the table finishes by hand. Other cards keep the `EngineError` for tests, except `Unsupported`, always left to the table.
- `Engine::set_fail_soft` (the server's games) leaves every other failure to the table too: a resolution of any card that fails, whose events do not apply or that makes no progress (`MAX_INTERNAL_STEPS`, or `MAX_IDLE_STEPS` in a row without an event), a permanent spell whose entering is replaced by nothing (it goes to the graveyard), and a triggered ability that cannot be put on the stack. The log goes back to before the failed step first, and one answer leaves at most `MAX_GIVEN_UP` of them.

### By-hand lines

- A by-hand clause that is one triggered line whose event reads carries that event (`ManualClause.when`, from `compile::by_hand_event`, never serialised). When it happens to a permanent with such a line, the engine logs `ByHandDue {source, controller, text}` once per time, judged like a trigger (`triggers::due`).

## Mana costs

- `ManaCost` (`mtg-core`) is a canonical list of `ManaSymbol`: sorted, generic merged, `{0}` dropped, colour pairs in printed order; `Display` then `parse` is the identity and the list is the wire form.
- `mana_value` counts `{2/W}` as 2 and other choices as 1 (CR 202.3); a hybrid has both colours. A reduction lowers the generic half of a `{2/W}`: the caster chooses whose while several of the costs can be paid and mana is left over (`announce/ce9_half_choice.rs`), else it is the colour their sources lack (`announce/ce8_scarce_half.rs`). Unmodelled symbols are `ParseManaCostError::Unsupported`.

## Payment

- Payment goes through resolutions (CR 601.2b): `ManaCost::resolutions()` lists each way to pay hybrid and Phyrexian symbols as plain cost plus life; `can_afford`, `auto_payment`, `check_payment` and `complete_payment` try them.
- A permanent is one tap whatever ability is used. `auto_payment` prefers mana to life, then least life, fewer sacrifices, fewer sources that do more than add mana, fewer sources with another use (`ManaOption.other_use`: a creature, a permanent whose own ability needs it untapped), lands before other sources (`nonland`), fewest taps, then the player's most plentiful colours; it never pays life to 0, while a manual payment may (CR 119.4).
- `Engine::pays_one_way` (`mana_sole.rs`): the payment of an announced spell or ability has one way when every set of sources that pays taps the same number of each kind of plain land. A kind is a card name with the same characteristics and mana, no counter and nothing attached. Floating mana, life, help, a source that is no land, does more, has another use or costs something and could pay a part, and more than 512 sets to try all count as a choice.
- `mana::propose` is the payment for `PayChoice::Auto` and `PayOptions.proposal`: `plain_payment` first (only pure mana abilities, no life or help), else `auto_payment_with`, with `AskedWhy` naming what more it needs.
- A payment has nothing to spare (`spent_of`); excess mana from a multi-mana tap floats (`mana_plan.rs`).
- Sources with costs (`ManaOption.cost`, `takes`, `repeat`, `tapless`) pay too (`costly_mana.rs`); `check_payment` orders costs so each is paid from earlier mana (`schedule`). Planners search backwards (`mana_cost::auto`, at most `CHAIN` costly sources); the exhaustive check in `mana.rs` must match the four payment functions.
- A mana ability usable only as an instant (`ManaOption.priority_only`) is offered at priority, never as a payment source.
- Restricted mana (`SpendOn`, `spend.rs`) stays until the pool empties and is spent first where `Spend` allows; riders (`SpendOn::When`, `Snow`, `Uncounterable`) fire when spent (`spend_rider.rs`, `mana_snow.rs`). Mana whose riders restrict nothing pays the cost of a mana ability like any other (`clj3_locked`, CR 106.6).
- Kept mana (`AddMana.lasts`: `Step`, `Combat`, `Turn`) is spent soonest-going first; mana burn counts only what went.
- Convoke, improvise and delve (`help.rs`) help after the total is fixed and exclude objects the cast's other costs take (`help_tests.rs`). Artifacts and creatures help with a waterbend cost, printed or chosen, for the generic mana of that cost alone (`required::waterbend_part`, `Offered::improvise_most`, CR 701.67b).
- `PayChoice::Complete(partial)` validates the parts and auto-pays the rest. Payment is one answer, so nothing is paid before it.
- `Payment.life` is 2 per Phyrexian symbol, at most the life total (`PayOptions.life`, `max_life`). A cast logs `LifePaid`, `SpellCast`, the taps and `ManaSpent`, all validated first.
- The spell keeps which sources paid (`Choices.spent_from`) for `Amount::ManaSpent { from }`; the pool keeps each unrestricted mana's source kind (`ManaPool.sources`).
- A keyword granted with `CostItem::OwnManaCost` reads each card's printed cost in `layers.rs`.

## Priority options

`PriorityOptions` lists `playable_lands`, `castable`, `mana_abilities`, `abilities` and `can_pass`, and `can_act` says whether the holder can do anything useful.

- `castable` lists affordable cards in hand and, by a way naming another zone, in a graveyard, exile, library top or command zone; a spell needs enough legal targets for every specification (CR 601.2c). Split second (CR 702.61) empties `castable` and `abilities`.
- `abilities` lists activated abilities usable now that the payment planner does not take (`priority::other_abilities`). `Activated.by` names who may activate; a non-controller is never offered a cost that taps or gives up the permanent. A stack spell's `from: Stack` ability is offered while it is there. An X defined from targets (`CostItem::XIs`) is never asked. `Limit::TimesPerTurn(n)` counts in `Tallies::limit_uses`.
- `unplayable` names each card the holder could play that no list offers, with its first reason (`Unplayable`; `unplayable::judge`, `explained_cards`); `inactive` does the same for activated abilities (`priority::activation` is the one check). `suspendable` and `foretellable` list special actions.
- `can_act` is true with a land, spell, special action or ability to use; mana abilities alone never count (`priority::can_act`). The server uses it only to pass for a seat that asked; clocks and yields never read it. `PlayOptions::auto_pass` in `mtg-testkit` is the tests' reference.

## Refusals

Each reason carries a detail (`Why`, `why.rs`) read off the check that decided it, so the two never disagree.

| `Why` | From |
|---|---|
| `Target { needs, zone }` | the first target specification short of legal targets (`choose::unmet_target`), worded by `wording::target_need` |
| `Mana { cost, at_hand, missing, tax }` | the total after modifiers, the pool plus one use of each source, the kinds nothing makes, and the commander tax included |
| `LeastX { least, cost, at_hand }` | a cost unpayable at the least X it allows |
| `ChosenColor { color, cost, at_hand }` | "Spend only mana of the chosen color" |
| `SorcerySpeed`, `OwnCondition` | timing, and a `CastOnly` or "Activate only if" that fails |
| `ForbiddenBy { source, name, limit }` | the first prohibition in force (`prohibit::forbidding`, `w17b_cant_cast_by`), named while its source is public |
| `SplitSecond` | the split-second spell on the stack |
| `SummoningSick`, `Tapped`, `LimitSpent`, `OtherCost`, `NoWay` | the source, a spent limit or loyalty activation, a non-mana cost, no way to cast from the zone |
| `Host { needs, by }` | the host an Aura, bestow or mutate spell lacks (`HostBy`) |
| `XTarget { needs, zone, least, most }` | a target reading X that no payable X leaves legal (`announce::paid_for_x`) |

- A play the offer leaves out is refused with `IllegalAnswer::Refused(Refusal)` carrying that reason; anything else is `NotOffered`.
- `AnnouncementRewound.why` is read off the step that rewound a play (`announce/rewound.rs`); `activated` marks an activation.

## Manual actions

A table plays any card, with its controller doing by hand what the engine does not (`manual.rs`; [cards-dsl.md](cards-dsl.md), Compiler and Manual fallback).

- A card not run whole is cast and resolves without its left-out clauses (`CardDefinition.manual`: `ManualClause {text, reason}` per face, public). An Aura with a by-hand clause waits unattached until attached by hand.
- `PriorityAction::Manual(ManualAction)` is the seam with priority; `Engine::manual(seat, &action)` takes one from any seat at any decision.
- It is refused before the first turn (`NotStarted`), after the game, for a seat out of it, and while a replacement question holds a batch (`Settling`). A pending cast replays its answers and re-asks from the first that no longer fits (`announce/again.rs`), or is dropped if its card was taken (`announce/anchor.rs`).
- An action logs `Event::ManualAction {player, action}` plus its events; only `Shuffle` and `Roll` draw randomness. `manual::check` gives the `ManualRefusal` (in `IllegalAnswer::Manual`).
- Any seat may act on any seat's cards and on any seat in the game, as at a real table; the log names the actor. `Move` and `MoveBack` send cards to the owner's zones; `GiveControl` makes the actor controller; `Life`, `PlayerCounters` and `MoveTop {library}` take any seat (`NoSuchSeat` otherwise).
- Hidden information stays hidden: `manual::named` refuses (`Hidden`) a card in another hand, a library or face down where the seat may not look; `Transform` refuses a face-down permanent. Own-only actions (`NotYours`): `Discard`, `Reveal`, `Note`, `Sacrifice`, `RemoveSickness`, combat permissions, `Search`, `Tutor`, `LookTop`, `ArrangeTop`, `Draw`, `Shuffle`, tokens, mana, rolls.
- `CopyToken {object, count}` makes 1 to 10 token copies of a permanent; a token planeswalker enters with loyalty (`r371_token_loyalty`). `CreateToken` with `ManualToken::Card` makes a token a visible card makes (`manual_tokens::card_tokens` from `CardDefinition::made_tokens`, sent as `TableView.tokens`).
- Actions are built from ordinary events (`ZoneChanged` with `ZoneCause::Moved`, `CountersChanged`, ...), so replacement, triggers and state-based actions treat them alike; a move by hand is no draw or discard. The action keeps priority and resets passes. Looks and reveals by hand are kept in `GameState.looked_by_hand` and `revealed_by_hand`.
- Bots never act by hand. `mtg-testkit` has `ManualScript`, `PlayOptions::manual_every`, `Driver::manual`, `manual_fuzz_setup` and the `ShownByHand` invariant.

## Spells and abilities

The pipeline's rules are in [cards-dsl.md](cards-dsl.md) (Execution); this section says where the engine keeps them.

- A `GameObject` has a `kind` (`Card`, `Token`, `Ability`) and a zone-change counter (CR 400.7); `ObjectRef { id, counter }` names one incarnation. A stack ability holds an `AbilityObject` (`abilities.rs`). A card an ability moves onto the battlefield is still `This` and the name it had for the steps after the move (`prim/move_to.rs`).
- `ability_reader` is the one reader of an object's abilities (a test searches for other reads of `rules`): `abilities_of(state, id)` lists them with `AbilityRef` addresses, `ability(state, address)` reads one. A permanent has printed abilities less those removed, plus those granted in layer order and keyword `adds_abilities`. Pending, delayed and stack triggers hold the ability itself (CR 603.10a, 113.7a). An ability a static ability of another permanent gave is read from that permanent as it was: a trigger that looks back keeps its snapshot in the cause when the same events moved it and its card reads otherwise (a back face, a copy), and an activation reads what its cost took (`r60310_granter.rs`, CR 608.2h). `works_in(ability, zone)` says where an ability works: its `from`, and for a trigger on an event of its own card off the battlefield the zones that event triggers in (CR 113.6j).
- Counters and attachments live in `PermanentState`; `GameState::host_of` names the host only while it is the same object. `CountersChanged` refuses a no-op or overdraw.
- Snapshots (`snapshot.rs`) are last known information; the evaluator reads live while the counter matches, else the snapshot. An ability on the stack takes its source and the objects of its event as they are just before they leave, with what is attached to them; what leaves in one run of events is read as it was before the first (`last_seen.rs`, CR 113.7a, 608.2h). `Snapshot.shown` and `mana_value` keep the printed side it showed (a copy, a merged permanent, a face), and `Seen::printed`, `face_up`, `mana_cost` and `mana_value` are the only reads of it. "That card's mana value" of a card a step put onto the battlefield is the card's own, whatever it entered as. A delayed trigger keeps the permanents its names stand for the same way from the moment it is set up (CR 603.7c), and the log of activations keeps the source as it was before the costs were paid (`turn_log.rs`). A count over the source by a quality of it ("if ~ is a Phyrexian") reads the snapshot; one that asks where or whose it is does not. `Snapshot.host_player` is the player an Aura was on and `came_by` what the permanent kept of its cast or its craft (`AsCast`, `CountedAsCast`, the timing, the cards crafted with). `resolve/value/cls3_left.rs` holds every fact to the same answer live and right after it left, and the `walks` tests hold whole abilities to it (`docs/testing.md`, Card walks).
- A creature that leaves combat for another zone keeps its blocks in `CombatState::clread24_parted`, read only for an object named as it was ("destroy target creature it's blocking" of a sacrificed source), and a card in a graveyard keeps the damage its permanent was dealt that turn (`DamagedBy`).
- Targets: `legal_targets` (`choose/targets.rs`) serves choosing, the offer and the recheck, asking `protects`. A resolution binds the still-legal targets first (`~legal:<index>`, CR 608.2b). A filter reads `Target(n)` as earlier chosen targets (CR 601.2c, `Scope::spec_bases`); `TargetSet::TotalManaValueAtMost` bounds a set. `SharedCreatureType` gives each target its creature types as the bits of its `Together` key; a set needs one bit in common.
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
- Activated costs (`Price`, `price.rs`, `parts/`) are paid on activation (`cast::activation_events`); a permanent paid as a cost is no mana source. Random draws or discards (`parts/random.rs`) need enough cards for all payments. A cost counted from a player's commanders' colours is unpayable while they have no commander (CR 903.4f): the ability is hindered (`OtherCost`), not offered.
- `Pay` in an effect asks `YesNo`; a player who cannot pay gets `YesNoOptions::only_no`, so nothing shows it. A player who says yes pays the mana first, from the sources the other parts would leave (`Price::claimed`, CR 601.2h), then picks what those parts take.
- What a seat can make now (`mana_tally.rs`): `mana_now` counts the pool and each untapped source at its fullest use less its own cost (where a source has a cost, by the solver of the payments, `mana_tally/reach.rs`), and credits what others add (`mana_replace::fold_traced`, `mana_bonus`) to them; `mana_made` gives the ways of one permanent with who adds what.
- An ability that moves cards to or from a library, by its cost or its effect, is no mana ability (CR 605.1a, `library_moves.rs`): Millikin and Chromatic Sphere use the stack and pay for nothing.
- Mana abilities: plain `{T}: Add` is printed; `mana_shape` (`mtg-cards`) reads the rest the engine runs. A hand card that exiles itself for mana (`ManaOption::exile`) is a source spent last.
- A mana ability of a shape `mana_shape` does not read is announced (`r281_at_priority`): listed in `abilities`, resolves before priority (CR 605.3a), and while paying it is activated through `PayOptions.announced` and `PayChoice::Activate` (CR 601.2g); its mana counts for `castable` (`r281_mana`). One whose cost asks what to tap, sacrifice or exile (`mana_announced`: Holdout Settlement) is listed in `abilities` too, for the player to pick; a payment picks itself, and it never counts for `can_act`.
- Every play a priority window offers is accepted when it is answered as offered (`mtg-testkit`, `offers.rs`, `cle5_offers`). The offer and the announcement judge the cost with the same sources: a permanent the cost sacrifices, returns to a hand or exiles may be tapped for mana first (CR 601.2g, 601.2h, 602.2b; `mana_takes::r5506_leave_to_parts`), and the move follows the mana. Targets that depend on each other are offered while some choice of all of them exists (`choose/targets.rs`, `unmet_in_turn`), and never more of them than a divided amount has shares (CR 601.2d).
- An effect after the mana of a mana ability names its color as `mana` (`Modification::SetColorsChosen`): "This creature becomes that color".
- `Cost.OneOf` as an `Effect::Pay` asks each named player in turn (`r281_pay_one_of.rs`); `SpendFact::Kicked` mana pays a kicked spell (`r281_kicked_spend.rs`).
- Multi-face cards (`CardDefinition.layout`, `faces`), face-down objects (`GameObject::face_down`), merged permanents (`merged.rs`; mutate and meld; "that card" after one left finds each of its cards, `Snapshot::apart`, CR 713.8c; each is a card put into the zone, `tally_card` and `Happened::Arrived`, CR 713.8e; transforming turns its double-faced cards over, CR 731.2i; it is a token as its topmost card is one, `GameObject::is_token`, CR 731.2d), flip, prepare and Rooms (`dk1c5_rooms.rs`) are modelled in the files named; `announce/face.rs` asks which face to cast (601.2a). `Effect::LockOrUnlockDoor`, `TurnFaceDown` and `Harness` have their own events.
- An ability whose cost or target is measured by X (`XCost::Parts`) offers the X for which both a cost and a target exist.
- What a permanent remembers "as it enters" is written to the permanent it becomes, whatever zone it enters from (`replace/r304_as_enters.rs`).
- A battle whose protector left the game, or a Siege its protector controls now, gets another (`battle.rs`, `reprotect`, CR 704.5w, 704.5x): at once when one player can be it, else its controller chooses. A battle with no subtype is protected by its controller.
- A spell that moves itself off the stack as it resolves keeps its announced choices until the resolution ends (`fold/resolution.rs`), so what follows "Exile ~" still reads its targets, modes and kickers.
- An Aura whose enchant restriction names a graveyard (Animate Dead) targets a card there and resolves attached to it (`fold_attached`, `host_of`, `legal_host`); on the battlefield the rest of its restriction applies. An Aura spell announces the one target it enchants (`attach::cast_target`, CR 303.4a); one cast face down targets nothing (CR 708.2a).
- An Aura that returns from exile when a permanent leaves, or when an effect says so, is attached to what its owner chooses among the hosts it can have, players included; with one host nobody is asked and with none it stays in exile (CR 303.4f, 303.4g; `exile_return.rs`).
- A card face down in exile has no characteristics (CR 406.3a): a count or a choice by type passes over it, while the pile an effect exiled itself stays whole (`ce6_face_down_exile.rs`). A split card outside the stack shares a name by either half (CR 709.4a). A token that would copy an instant or sorcery card is not made.
- A new mechanic enters through one seam: an `Effect` variant with its `resolve/prim` file and `Caps` entry, a keyword file, or an `Event` with its fold and a `redact` rule.

## Announcement

`announce/` is the one procedure that puts a spell or ability on the stack (CR 601.2, 603.3). The begun action (`Pending`) lives outside the state, so nothing is logged until payment and backing out is free. `announce(state, pending)` runs `Phase::ORDER` and returns `Next::Ask`, `Next::Commit` or `Next::Drop`: face, modes, alternative cost, optional costs, cost parts, X, targets, division, legality, total cost, payment.

- The offer judges a spell with every choice of the fewest modes it must choose, not with the cheapest alone (`price::floors`), and each emerge cost a card has is a way of its own (`mp5_two_costs::tell_apart`).
- A card name is asked with what the card must be (`NameOptions::kinds`, `NameKinds::of` a selector, CR 201.4a). A name is that of one part: a half, a back face or an Adventure is judged by its own characteristics (`NameKinds::names`, CR 201.4b to 201.4f), and a split card off the stack bears both of its names (`Seen::bears`, CR 709.4a). The engine has no catalogue: it refuses only a name that a card of the game bears and that does not fit.
- `Needs::of` says what a card asks beyond modes and targets; `ways::of` lists ways to cast (`Way`), and a card with more than one asks a `ChooseOption` while one of them can be chosen. A prohibition, a flash permission and a permission that opens a zone judge each way as the spell it makes (`ways::as_cast`, `ways::permitted_as`: bestowed, face down, prototyped; CR 601.3); a cast is offered while some X is allowed, and the forbidden values of X are left out of the question (`Doing::Cast.x`). Optional and repeated costs are asked before X (`announce/optional.rs`) and say what each answer leaves for it (`x::left_after`); an X of mana held at 0 is asked with 0 alone, so no choice made before it empties a spell unseen.
- A card's own words about its timing ("you may cast this spell as though it had flash if ...", "this spell has flash as long as ...") are written for the hand and hold in every zone it may be cast from, for whoever casts it (`ce8_own_flash.rs`, CR 601.3b, 702.8a).
- What a card offers and cannot be chosen now is part of the question, apart from what can (`announce/barred.rs`): ways to cast and faces (`BarredOption`, with its place among all), optional costs, spliced cards and ways to turn face up (`BarredCost`, `BarredOption`), each with a `Why` and, when mana is short, the least mana more that pays (`short`). A question with one choice left and a barred one is still asked (`sole_answer` leaves it), and an answer can name only what can be chosen. A way or cost is an option where the card lies: a flashback is none in a hand; what a rule or permanent gives (flash for {2}) is one. `CostsOptions.without` says why the spell cannot be cast with none of its costs. No event tells of any of it. A card none of whose options can be chosen is no play, and `UnplayableCard.options` names each with its reason.
- `Pending::accept` keeps an answer in `Choices` for the step that asked.
- Total cost: mana or alternative cost, plus optional costs and X, then increases and reductions (CR 601.2f; generic stops at zero). `PayMana` is asked only when payable; priority offers the modified cost (`announce::cheapest`). Life a modifier adds is paid with the cost (CR 119.4).
- An alternative cost that names no zone (dash, evoke, overload, morph and the like) is open wherever the card can be cast for its mana cost, with what the permission adds (`mp1_ways_anywhere.rs`); warp, sneak and the graveyard keywords name theirs.
- The optional costs of a keyword a spell is given (casualty, conspire, replicate, squad, offspring) are numbered apart from the printed ones, so its trigger reads its own payment (`mp1_given_costs.rs`).
- Dash, blitz and warp set up their next-end-step trigger as the spell resolves, about the permanent that entered (`cle_resolution_riders.rs`): it waits also when the permanent has lost its abilities, and enters triggers have no part in it.
- `ActivationKind` logs `TallyEvent::KindActivated`. `Ability::FreeActivation` makes a cost {0} while its condition holds; `Ability::InstantActivation` lifts sorcery timing; one of loyalty abilities lifts that of its own permanent alone (`GameRule::LoyaltyAnyTime` opens every planeswalker, `Clread13LoyaltyAnyTimeOf` those of a selector).
- `Targetable::AtRandom` draws targets without asking.
- The way back (`announce/steps.rs`): `Answer::Back(n)` gives the first `n` answers again against the state of now (`announce/again.rs`) and asks the next question, writing no event. It is legal where `Answer::Undo` is, for the seat that announces, and refused (`NotOffered`) past the last answer and where the choice would be informed or would show: a random or hidden event after answer `n` was given (`take_back::informs`: a die or a draw of a mana ability activated for the payment, any manual action), a mode or target the game drew at random after it, an answer of another seat after it (an assist, an opponent's choice), or a state in which no question would come. The mana such an ability added stays.
- `Engine::announced_steps(seat)` lists the seat's own answers (`AnnouncedStep {back?, chose}`), `back` left out where there is no way back, and is empty for every other seat. `Engine::announcement()` says what began the announcement and how many answers it took.
- X: `ChooseNumber` offers 0 to the largest payable X, kept in the choices and `PermanentState.x`. Costs that pick by X ask it with their picks. A number a resolution chooses (`ChooseValue`) is asked for the later step that counts it, with its range ("Choose how many cards to draw, from 0 to 2."), else as "Choose a number from 0 to 2.".
- A step that cannot be met rewinds the whole announcement (CR 601.2).
- Casting during a resolution (`Effect::CastFromZone`, CR 608.2g) uses the same procedure. A repeat whose body casts its card (or a copy of it) has the caster cast them one at a time in the order they choose (`repeat_each.rs`): with two or more castable cards of different names the caster picks the next or none, one card is asked yes or no, and a card not castable yet waits for a later pass. A cast of one spell from several cards ("a spell from your hand") asks the same pick once. Special actions (suspend, foretell, companion, unlock, ending an effect) share it as `Special`. `UntilPaid` effects are offered in `PriorityOptions.endable` (`e15g_paid.rs`); `GameRule::R114PayToDo` in `PriorityOptions.r114_payable` (`r114_pay_to_do.rs`).
- Alternative and additional costs, `Ability::CastOnly` and `CastWay::*` are read in `ways.rs` and `announce/required.rs`.
- Assist (`announce/assist.rs`), prototype, sneak (`sneak.rs`), craft (`Kind::Craft`, `replace/r702_crafted_types.rs`) and chosen-type costs (`announce/r6012_chosen_type.rs`) are steps of this procedure.
- Answers that make a cast unpayable or unlawful are left out as they are asked (`announce/ce7_payable.rs`): targets beyond what the mana pays for (`TargetOptions.ce7_why` says so), targets that give no flash, targets taxed beyond the mana or life at hand (Icefall Regent, Terror of the Peaks), a creature that takes too little off an emerge cost.
- Damage the lands deal as they are tapped (painlands, `TappedForMana` triggers such as Barbflare Gremlin) comes before the life a cost pays (CR 601.2g, 601.2h). `ManaOption.ce8_dealt` holds it and `ce8_dealt.rs` plans again with less life until life paid and damage fit the life total; the automatic payment leaves some, a manual payment that does not fit is refused, and damage alone bars nothing.
- "Mana of any type can be spent" (`any_mana.rs`) changes what pays a symbol, never the cost: increases, reductions, delve, improvise and convoke see the colored symbols, and the permission applies to what is left.
- The automatic payment spends the colors that count for the spell (converge, "if {U} was spent", `ce7_spend_wishes.rs`).
- Splice (`announce/splice.rs`, CR 702.47): after modes, `ChooseCosts` offers the splice cards payable in some way the spell can be cast (`alternative::in_some_way`) and bars the others; they are revealed and stay in hand, and `with_spliced` appends their effects wherever the spell is read.

## Replacement

Data rules are in [cards-dsl.md](cards-dsl.md) (Triggers, replacement and layers).

- `Engine::commit` is the one place events are applied: `replace::process`, then the fold and the log. A resolution step's batch is whole.
- A replacement question (`ChooseReplacement`, yes/no, a colour or type) holds the batch (`replacing()`); each answer reruns `process`. Answers are not logged; a batch the state cannot recompute (a land played, a cost) is lost with the engine, others are asked again.
- `process` gathers effects once per batch and orders the candidates for each item by address; each `ReplacementCandidate` carries its `text`.
- `Instead`, `Plus` and `PreventAnd` run inline (`resolve/inline.rs`); the effect's player answers the steps' questions (CR 614.1, 616). Steps that cannot run inline (`Modal`, `Pays`, `Casts`, `Waits`) are not offered, except a cast in a draw (`Instead.R115CastsResolving`, `resolve/r115_continued.rs`).
- An effect that taps an entering permanent and one that has it enter untapped undo each other, so its controller orders them (`replace/ce7_tap_order.rs`, CR 616.1). Attacking tokens a replacement adds get their own question of what they attack (`replace/ce7_added_attackers.rs`, CR 508.4). A cause filter reads the controller of the resolving or announced spell (`triggers::cause_of`).
- A mill is one event (`ReplaceWhen::Mill`, `replace/e19_mill.rs`). Keyword actions (`Explores`, `Connives`, `Proliferates`) are replaced before they are performed (`resolve/prim/r406_actions.rs`).
- Shields are `RuleEffect`s (`Rule::PreventDamage`, `Regenerate`, `DiesInstead`); `ShieldShape` (mtg-cards) names those the engine plays. A class shield fixes its targets as it begins (`bound`); `ReplaceBy::NextBatch` covers one batch (`replace/r109_next_batch.rs`). "The next time a source would deal damage" covers all the damage it deals at that time (`replace/clread21_next_time.rs`).
- After the replacement effects a batch loses what no rule allows: the counters an arriving permanent can't have (`mp3_entering_counters`, CR 614.17) and the draws past a limit (`replace/mp3_draw_limit.rs`), so a replaced draw uses up no limit. A move onto the battlefield that a rule forbids is no arrival: later steps read the card where it lies.
- Life paid is life lost (CR 119.4): a `LifeLoss` replacement also covers `Event::LifePaid`, whose price stays and whose rest is a `LifeLost` beside it. Damage replaced through `Instead` takes its lifelink gain with it.
- An inner draw of an `Instead` passes through the remaining replacements first (`replace/r114_inner_draws.rs`, CR 614.6).
- A replacement condition on a draw ("while you have no cards in hand", "while your library has no cards in it") is judged after the draws of the batch before it (`lg1_before_draw`, CR 121.2).
- Every prevention logs `Event::DamagePrevented`, read by `TriggerPattern::DamagePrevented`.
- The testkit's state-based checks skip a step's pending decision.

## Triggered abilities

Data rules are in [cards-dsl.md](cards-dsl.md) (Triggers, replacement and layers).

- Detection: `Engine::commit` folds a batch, then `triggers::detect(pre, events, post)`. A permanent that leaves is seen twice: as it leaves, by the state before (CR 603.10a), and as the card that arrives, by the state after (`Happened::Arrived`; "put into a graveyard from anywhere", CR 603.6c). `Effect::Together` steps are detected as one batch (CR 603.2c; `recover_batch` after a rebuild). So are the passes of a `RepeatEach` whose body is one `DealDamage`, and two damage steps in a row of the same source and amount when one of them is dealt to a group (`resolve/tree.rs`, CR 120.4). A `RepeatEach` over players whose body holds only what players do at the same time is one batch as well: the choices are made in turn order, then all of it happens at once (`resolve/cle2_passes.rs`, CR 101.4), each time anew in a process done X times; where one player chooses again for each of them from cards of their own, or searches, the passes follow each other. A player losing in the batch triggers nothing (CR 800.4a).
- A trigger carries its controller, the event's subjects with snapshots (`Ref::Triggering`) and a source snapshot; `limits_spent` clears each turn, and an ability another permanent gives loses its entry when that permanent leaves (CR 400.7). Of a becomes-the-target event `Triggering` names the object that became the target, a player it names is the controller of the spell or ability that targets, and a counter, copy or change of targets finds that spell or ability (`Scope::r603_parties`). `mtg_cards::binds` is the table of what each event binds: an event names one side as `Triggering` and the other as `Dealer` (what did it) or `Against` (whom it met), so a block is about the blocker, combat damage to a player about that player, and an attachment about its host; `causes` asserts in debug builds that detection fills exactly that.
- A spell or ability that ends the turn drops the triggers that wait and gives nobody priority (CR 724.1). A spell cast from a graveyard is a card that leaves it for the triggers that watch one leave. The uses of an ability are counted for each copy effect apart (`GameState::rul6_instance`): a permanent that becomes a copy again has its once a turn ability afresh.
- The draw of the turn and the lore counters come before the abilities that wait at the start of the draw step and the precombat main phase go on the stack (`steps::acts_before_triggers`, CR 504.1, 505.4), so all of them are ordered together.
- A card cast from a zone other than a hand is a move from that zone for triggers (`triggers/detect.rs::moved`). A count of players something happened to this turn includes those who left the game (`Scope::happened_to`).
- Turn counts are fold tallies (`Tally::*`, `TurnTally`), cleared with the turn.
- The sweep runs in `flow::next_in_turns` after state-based actions, before each priority decision (CR 117.5); state triggers (`triggers/state.rs`) only when a card has one.
- A trigger arising while others go on the stack waits a round (CR 603.3b); one without legal targets or whose controller or source left is removed (`TriggerRemoved`). Nothing goes on the stack during untap.
- Runs (`TriggerRun`) group one player's triggers put on the stack together, for "2 of 3" prompts; `TriggerEntry` carries `effect_words` and `public_cause`.
- The intervening "if" is `Scope::holds`; `DelayedTrigger` creates delayed triggers, which may carry their own intervening "if" (CR 603.4, 603.7c). On resolution `resolve/clread27_still.rs` asks the "if" again without the parts judged only at the trigger and without the level of a Class, which is no "if": a Class of a lower level lacks the ability (CR 716.2a).
- What a replacement sends to exile instead of another zone is exiled with the permanent that replaced it (CR 607.2a): `replace/clread27_exiled_with.rs` remembers each object that ends there.
- New delayed triggers, effects and rules take the next free id as the batch folds (`batch_ids::FreshIds`), renaming later references in the batch; tokens get theirs in the replacement step (`w9c_fresh_tokens`).
- Eminence is two triggers: the one from the command zone does nothing once its card has moved (`resolve/clread12_eminence.rs`), the one from the battlefield says so with an `if` that counts the source. Two alike without that `if` (Oloro) resolve without their source (CR 113.7a).
- A name a step gives to its tokens stands for every token made after the replacement effects, for the same players when it named the tokens of some of them (`replace/mp1_named_tokens.rs`); "sacrifice it" sacrifices each of them.
- Cleanup ends damage and "until end of turn" effects in a batch of their own (`steps::wear_off`, CR 514.2), so delayed triggers see it and get priority (CR 514.3a).
- A rule that makes abilities trigger again because a creature dies leaves "whenever you sacrifice" alone (`ce6_by_the_act`).
- A count of a turn over opponents or each player includes those who left the game since (`Scope::ce6_counted`).
- Per-mechanic triggers and rules (evolve, haunt, circled colours, life-reduced-to, attack and block reassignment, colorless damage, control keeping, warp, opening-hand cards, unattach) live in their files under `triggers/`, `replace/` and `keywords/`.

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
- Damage: a first-strike step exists when a combatant has first or double strike as blockers are declared. An attacker divides damage freely (`damage::division`); the controller of a blocker of several attackers divides its damage (`blocker_division`, CR 510.1d); `DamageOptions.lethal` counts marked damage, deathtouch and what other attackers assign to the same blocker (`damage::lethal_left`, CR 702.19b), `excess` goes on under trample. Lifelink is `LifeGained` in the damage batch. A life floor weighs the damage and the life gained of one batch together (`replace/cr1_damage_as_one.rs`, CR 120.4).
- Declarations: `AttackOptions.required`, `BlockOptions.required` (CR 508.1d, 509.1c), `min_blockers`, limits and taxes (`rules.rs`, `attack_tax.rs`, `block_tax.rs`); a breaking declaration is refused, a taxed one waits for payment. Tax costs beyond mana are picked after declaring (`announce/r6400_combat_costs.rs`).
- `Rule::R6400ChoosesBlocks` gives a defender's declaration to another player (CR 509.1a); `AttackOptions.at_least_one` and `BlockOptions.must_be_blocked_by` carry "with at least one" rules (`r5502_*.rs`).
- Removal from combat (CR 506.4) and changed blocks (`resolve/prim/r115_blocks.rs`) fold into the combat state; `CombatState::r6400_blocked_by` keeps every blocking pair.
- Enlist (`r114_enlist.rs`) and banding (`keywords/banding.rs`, `CombatState::bands`) are chosen with the attack declaration. The controller of a banding blocker divides the attacker's damage (CR 702.22j), "as though it weren't blocked" included. A battle that is a creature neither attacks nor blocks (CR 508.1a, 509.1a) and leaves combat (`ce8_fights`).
- An attacker or blocker that changed controller leaves combat as the event that did it folds (`w7d_leave_on_control_change`), one that is no creature any more with the housekeeping after state-based actions (`CombatState::ce6_no_creatures`).
- A planeswalker or battle that changed controller leaves combat the same way; its attackers go on attacking nothing (CR 506.4).
- A token entering attacking or blocking (CR 508.4) is never declared and triggers nothing. Tokens alike that one effect makes attacking are aimed by one question (`resolve/prim/aims.rs`, `DivideAmount` with `aimed`): how many of them attack each player, planeswalker or battle, a place left out with none. Tokens of several kinds are first offered one place for all, or a question for each kind; a token alone is asked for its place (`ChooseOption`).

## Continuous effects

`Effect::Continuous` makes the effects of a resolved spell or ability (CR 611); data rules in [cards-dsl.md](cards-dsl.md).

- A `ContinuousEffect` (`effects.rs`) holds id, layer, selector, modification, duration, timestamp and source; creation fixes named permanents as `Selector::Objects(Vec<ObjectRef>)` (CR 611.2c). A rule or restriction over a group ("creatures can't block") reaches later arrivals: `Selector::Arriving` and `Rule::Arriving` keep the group with X, players and chosen things as the resolution made them (`later_arrivals.rs`), and each part of one effect takes its own objects.
- `layers.rs` derives every permanent at once and caches until the next event (`LayersCache`, kept across `layers::leaves_alone` events); dependencies (CR 613.8) are re-chosen after each effect. A layer with no reads between its effects skips the dependency search (`Pass::independent`).
- A static ability naming another zone affects cards there (`layers::ep22_zones_named`); characteristic-defining abilities work everywhere; copy is the first layer.
- Kept over events (`layers/still.rs`): the layers of a state stand over an event that no effect in play reads. Each effect names what it reads besides the permanents (whose turn, what is tapped, the combat, the cards elsewhere, what happened before) and each event what it writes; an effect, amount or selector that is not listed reads everything, and a debug build compares every kept result with a fresh pass.
- Worked out again for a few (`still::Left::Except`): an event names the permanents it changes. While no effect in play reads any permanent but the one it applies to, the next reading works out those permanents alone and takes the rest from the layers before the event (`still::patched`), and a run of such events is one reading. An effect that counts or picks by what others are (a Coat of Arms, a characteristic-defining count) makes the next pass whole. A permanent that reads something else for itself alone (the graveyards of a Lhurgoyf) is changed by the events that write it (`still::Standing::own`). A permanent that prints an ability for others counts as reaching them even once it lost it, since the ability applied in the layers before (CR 613.6), and a pass in which one effect may depend on another (CR 613.8) is never patched (`Layers::contested`): any permanent may decide their order. Debug builds compare each patched result with a whole pass.
- The model beyond that: the unit to keep is the effect, as a query cache keeps each query with its inputs. An effect's set and amount hang on the traits they read (`layers/reads.rs` names them for the dependencies of CR 613.8, `layers/counts.rs` for counts); an event names the objects and the traits it writes; an effect none of whose reads were written keeps both. A layer runs again from the first effect that lost its result, for the permanents whose record differs. The order in a layer (timestamps, dependencies) is part of the key: a change of it runs the layer whole.
- Lists made from the layers (`layers::Lists`: what works, watches or replaces) follow them: an event that leaves the layers and brings no object leaves the lists, one that names the permanents it changes has the lists mended for those (`lists_but_for`). An ability on the stack is in none of them.
- Rules and layers ask each other: a pass that asks for the rules in force reads them off the permanents as printed, and what it read is kept for passes alone (`rules::RulesCache`), so the rules in force always stand on finished layers, whichever is asked first.
- `controller_of` is the controller after layer 2; `GameObject::controller` the one it entered under. A rule about what a player controls reads the first (`controller_of_object`).
- A granted ability fixes each `Pred::SameCard` to its object as it begins (`Ref::R111Object`).
- Text changes (CR 612, `text_change.rs`): `Modification::ChangeText {from, to}` in layer 3; `R612ExchangeTextBoxes` swaps two permanents' text as it was when the exchange began (`GameState::cls3_text_boxes`), whatever becomes of either.
- Restrictions (`CantAttack`, `CantBlock`, `DoesntUntap`, ...) have no layer and are read via `characteristics`.
- `ContinuousEffect::is_active` judges durations; `Duration::R113While` ends at the first failed check after a batch (`ContinuousEffect::ended`).
- Designations: suspect, solved Cases, speed (`speed.rs`, CR 702.179) and turned-face-up counters.
- The monarch, the initiative and a player's speed are objects of the holder's command zone (`ce7_titles.rs`, `ObjectKind::Monarch`, `Initiative`, `Speed`) whose triggered abilities are the inherent ones (CR 725.2, 726.2, 702.179d), and so are the rad counters of a player (`w7b_rad.rs`, `ObjectKind::Radiation`, CR 728.1): they wait on the stack, are answered and are countered. An ability on the stack resolves after its title has passed on.
- Layer 7c: counters change power and toughness or grant keywords; +1/+1 and -1/-1 annihilate (CR 704.5q).
- Modifiers (`modifiers.rs`) read what changes an object off the layers' record (`Held::applied`) without running any rule again.

## Control of players and spells

- Player control (CR 722, `player_control.rs`): `PlayerControlGained` starts at the player's next turn and ends at the one after; the latest wins. `GameState::player_controller` and `sees_as` read it. Decisions stay the controlled player's (`Engine::decision_owned`), shown to the answerer (`player_control::answerer`); the controller sees what they see (CR 722.3). A control with `while_resolving` holds only while that spell or ability resolves (`Effect::ControlPlayer`, Word of Command).
- Spell control (CR 110.2): `SetController` on a stack object logs `SpellControlGained`; `ChangeTargets` asks the new controller.
- `ExileFound` (Opposition Agent) exiles cards a search finds and grants `MayCast` from exile.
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
- A copy of a Room has both doors, and that a door is unlocked is no copiable value (CR 709.5, 707.2): a token copy and a permanent that becomes a copy have their own `Doors`, a copy of a Room spell keeps the door cast. `CleRoomHalf` makes a token that is a Room of one half, `CleUnlockDoorOf` unlocks a door of the Rooms named (`prim/cle_room_half.rs`).

## Rules of the game

Rules that change how the game is played (`Effect::Rule`, `Ability::Rule`; [cards-dsl.md](cards-dsl.md), Triggers, replacement and layers).

- `rules.rs` gathers the rules in force once per state: resolved `Effect::Rule`s still lasting (`GameState.rule_effects`, `RuleCreated`, `RuleExpired`) and static ones.
- Each rule has one reader where it decides (`must_attack`/`must_block`, `attack_tax.rs`, `block_tax.rs`, `rules::cast_permissions`, `prohibit::forbidden`, `AdditionalLandPlays`, trigger doubling). A rule with no reader does nothing. `spend_as` prices a cast with `ManaCost::paid_by_any_mana` or `paid_by_any_color`; what only some of the mana may do (`rules::permission_spends_as`) goes with the payment (`Spend`).
- `rules::player_effects` lists a player's rules and keywords as `PlayerEffect`s.
- `GameRule::CostColorsDrawn` (`cost_colors.rs`, Prismatic Chaos): each round a player's cost colours are a derangement of their commanders' identity drawn from seed, seat and round (no draw from the game stream); mana value and identity are kept; `ObjectView.cost_now` shows the drawn cost.
- Legend rule exceptions: `Rule::NoLegendRule`, `NoLegendRuleFor`. `GameRule::SameNameLimit` (`same_name.rs`) sacrifices extras newest first.
- Coin-flip rules (`rule_flips.rs`), combat quirks (`combat_quirks.rs`), wider combat damage (`r109_combat_damage.rs`, CR 510.1, 702.19c to 702.19e: lethal damage counts what other attackers assign in the step, and a planeswalker that left passes the damage on to its player) and join rules (`r286_joins.rs`) each live in their file.
- The untap step asks one `ChooseCards` of permanents that may stay tapped; with none there is no question.
- `AttackOptions::required_attack` and `BlockOptions::required_blocks` declare only what is required, for bots, the clock and passive test seats.
- A face-down card a player looked at in exile stays known to them while it stays that object (`GameState.looked_face_down`).
- Life rules: `LifeTotalCantChange` (CR 119.7), `CantLoseGame.life_only` (CR 704.5a), `ExchangeLifeWithToughness` (CR 701.12c).
- Damage reduction (`ReplaceBy::Subtract`, `Cap`, `Half`) is replacement, not prevention (CR 614.1a).
- Dice and coins: `FlipTwoCoins` (CR 705.3), `ExtraDie`; each `DieRolled` counts for its roller (`TurnTally::DiceRolled`).
- Counters on entering are put by the permanent's controller as an effect (CR 614.1c); loyalty from a `+N` cost and a Saga's lore counter are not effects (CR 606.4, 714.3b), which decides what Doubling Season, Vorinclex and Pir change (`replace/cost_counters.rs`). Solemnity covers players' own counters only.
- Mana rules: `ManaProduced` (`mana_replace.rs`, CR 106.6), `KeepUnspentMana`, `SpendManaAs`, `PayLifeForMana`, `R111SpendColorAs` (`r111_spend_as.rs`, CR 609.4b; of a permanent, or lasting from a spell as `Rule::Clread24SpendColorAs`), mana that pays no generic (`r112_not_generic.rs`), and X paid one of each colour (`r112_x_colors.rs`). `SpendManaAs { given: true }` holds for the abilities a permanent has from others alone.
- A `MayCast` that names "it" after its source or subject left the battlefield covers the card it became, one zone change on (`rules.rs`, `clread13_permitted`). A move to the top or bottom of a library asks for no order when the next step shuffles that library (`move_to.rs`, `clread13_shuffled_next`).
- Cast permissions: the uses of a `MayCast` with `once` or `limit` count for the effect that gives it, so each resolution brings a permission of its own; a static one counts on its source (`GameState::p158_limit_uses`). A use counts against the permission the card is played through (`rules::counted_permission`), one that counts nothing first; another player's graveyard, hand or top card is reached only when it names the owner or cards (`Cast::covers`). Pay-more-for-flash is an `AltCast`.
- The Ring's levels are no objects: the layers give the bearer each level, and a level's ability is `Grant::Ring { player, level }`; delayed triggers keep their ability's origin (`DelayedCreated.origin`).
- Morph, megamorph and disguise costs may have non-mana parts (`announce/turn_up.rs`) and changes they print of themselves (`CostPart::Changed`: "This cost is reduced by {1} for each ..."); `ReplaceBy::PayOrGraveyard` (Mox Diamond) pays as the permanent enters.

## Phasing

A phased-out permanent (CR 702.26) is treated as though it does not exist (`phasing.rs`).

- It sits in `Zone::PhasedOut` with its `PermanentState`; `PermanentPhasedOut`/`PermanentPhasedIn` move it, attachments follow (`indirect`).
- The untap step begins with `phasing::in_events` (CR 502.1), then Phasing phases out.
- `TriggerPattern::PhasedOut` looks back, `PhasedIn` after. Phased-out permanents are public.

## Loops

Loops follow CR 104.4b and 732 (`loops/`, `engine/loop_run.rs`).

- Detection: every answer is noted with how it was given (forced, a pass with or without `can_act`, a choice), and every priority decision outside an announcement is a point with a shape (turn, step, holder, the top of the stack) and counts (`loops/shape.rs`) that leave ids out. A cycle of up to 96 points (`MAX_PERIOD`) with events and no random number, repeated three times in one turn with the same answers, is a loop when its counts change alike: equally, or by amounts that grow evenly for life and counters. The record clears at a new turn, a manual action, a concession, a restore or a take-back.
- Answers compare by what they name: an id made in the cycle counts from the cycle's first (`relative`), and an `ObjectRef` keeps its id with the counter it has when the answer is given, so a permanent that is blinked each round is the same piece. The rest of the stack may grow; a cycle that only empties it is none.
- Wear (`shape::wear`): a permanent that loses counters, or comes closer to dying of damage or -1/-1 counters, in every one of the three cycles pays a cost that runs out.
- A loop is mandatory when nobody chose and nobody passed while able to act; bounded when some count falls each cycle, or poison rises.
- Triggers that bring each other back before any resolves have no priority point between them (`loops/circle.rs`): twenty rounds of forced answers draw the game.
- A mandatory unbounded loop draws the game (CR 104.4b): `LoopDrawn {cards}`, `GameEnded { Draw }`. One that piles counters or damage on a permanent first runs `LOOP_PROOF` (200) rounds, as an ability may wait for them. A mandatory bounded one runs to its end as a shortcut.
- A loop that shows cards of a library is no shortcut (CR 732.2a), unless its driver mills them.
- Any other loop is offered as `DecisionKind::Loop` (`LoopOptions`) to the first chooser in turn order (CR 732.4); loops spending anything but life are not offered. Answers: `LoopAnswer::Repeat(n)`, `Stop` (`LoopStopped`) or, when allowed, `Draw`. The offer is logged (`LoopOffered`) and held until the next event, so a rebuilt engine asks it again.
- House simplification of CR 732.2b: others are not asked to accept the shortcut; they get priority after it.
- Running replays the cycle's answers through `apply`, stopping early at game end, a differing question or illegal answer (CR 732.5), `LOOP_CAP` (10,000 iterations, also the most a turn runs) or `LOOP_WORK` (90,000 permanent-iterations). While running, priority offers only a pass (`priority::as_shortcut`). It logs `LoopRepeated(LoopSummary)`.

What a round makes, and what comes of it (`tests/plays/scripts/cle5_*.play`):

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
- `rmt8_turns`, `rmt8_lives`, `rmt8_upkeeps` and `r5522_history` keep per-player turn counts, life at turn start, recent upkeeps and whole-game facts; each is hashed only when used.

## Combat forecast

`forecast::combat_forecast(&GameState) -> CombatForecast` says what the remaining combat damage would do if dealt now; derived on every call, never stored.

- It plays the damage steps on a copy with the real code (damage events, fold, state-based actions, game end, housekeeping, `replace::process`), answering questions with the first option; `depends_on_choice` marks when another would change the numbers.
- It gives per attacker the damage assigned; per creature taken, `dealt` and whether it leaves; per attacked planeswalker (`attacked`) and player the damage, life after and lethality.
- `pending_combat_forecast` is the guarded form: `None` before attackers, with none left, and after the last damage.

### Preview

`Engine::preview_forecast(seat, &answer)` (`preview.rs`) forecasts a pending DeclareAttackers or DeclareBlockers answer without giving it: the answer goes through `answers::handle`, the events through replacement onto a clone. `PreviewError`: `Illegal`, `NotYourDecision`, `NotPreviewable`, `NoDecision`, `NoCombat`, `Engine`. It takes `&self`: nothing logged, no randomness, hash unchanged.

### Stack forecast

`stack_forecast::stack_forecast(&GameState) -> Option<Vec<ForecastChange>>` says what the top stack item would change if it resolved now: `{ subject: Player | Object, change }` with `Damage`, `Stats`, `Counters`, `Tapped`, `Untapped`, `Control`, `Leaves { fate }` and `Life`, players first.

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
- An option chosen is told in its words by an `OptionTaken` after its `ChoiceMade`; a vote or a pick made in secret has none before it is shown.
- The web words a reason from the viewer's side ("the number of creatures Bo controls").

## Verification

- Invariants (`InvariantChecker`, `mtg-testkit`): per-event checks on every event; whole-state checks and the replay hash every 25 answers (`FULL_CHECK_EVERY`) and at game end. Every bot campaign runs under every invariant and replays a seeded game twice.
- Lists beside the objects: `GameState::stale_ids` (`stale.rs`) names an entry about an object, an effect or a player that is gone, and the invariants find none in any fuzz game. It and `restart.rs` name every field of the state, so a new field says there whether it loses its ids or why it keeps them.
- Scenarios (`Scenario`, `Driver`) set up a state, script answers and assert, over tables of cases at two to four seats. A new decision, event or view field comes with a table test, a fuzz campaign over a deck that uses it and a `hidden_info` case if it can leak.
- Fuzz: seeded bot games at 2, 3, 4 and 6 players over seeds `0..n`; `MTG_FUZZ_GAMES` sets n (`MTG_FUZZ_GAMES=500 cargo test -p mtg-testkit --test fuzz --test fuzz_mz`), `MTG_FUZZ_FROM` shifts them; `MTG_SEED_WORKERS` sets parallelism (one thread under `RUST_TEST_THREADS`).
- `Watchdog` panics on runaway games with seed, turn, last answers and decks; bots stop casting above `CROWDED_TABLE` (300) permanents; `PlayOptions::runaway_fails` reports `FailureKind::Runaway` instead.
- Smoke gate: `smoke.rs` plays one card in bot games at 2 and 4 seats (`smoke_card`, [cards-dsl.md](cards-dsl.md)).
- A pass keeps the counts it makes (`layers/counts.rs`): "for each enchantment you control" on every Aura is counted once until an effect writes a trait the count reads, and "shares a creature type with it" once per set of kinds. Selectors that read anything but the layers are counted each time.
- `GameState::keep_readings` holds what is worked out of one state (a player's mana, what a spell on the stack counts) while a caller reads it for several viewers.
- Crowded tables: layers, `block_options`, attachments and trigger detection (`Watchers`) must not scan per permanent; `crowded_turn.rs` bounds it.
- `RandomBot::new` keeps choices fixed because seeded fixtures replay its games; `with_partial_payments` and `with_symbol_choices` opt into more.
- Independent checks: payments against an exhaustive search, the forecast against bot games, colour identity against Scryfall, replay at every point against the live hash (`pipeline_log.rs`).
- `mtg-testkit` tests live in family binaries (`tests/<family>/<mechanic>.rs`: abilities, casting, combat, fuzz, fuzz_mz, game, mechanics, objects).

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
- "You may pay 2 life rather than pay that mana" (K'rrik) turns every symbol that can be that color into its Phyrexian form (`ManaCost::with_phyrexian`): `{2/B}` into `{2/B/P}` and `{C/B}` into `{C/B/P}`, which no card prints.
