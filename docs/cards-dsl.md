# Card DSL and effect pipeline

Rules data for cards (`mtg-cards`), how it is written, checked and produced, and the rules of the pipeline that runs it (`mtg-engine`). What each node means stands in its rustdoc in `crates/mtg-cards/src`; this file holds what the code does not say. Where the engine keeps each rule: [engine.md](engine.md).

| Topic | Section |
|---|---|
| Add a card to the corpus; what a failing card test means | [Adding a corpus card](#adding-a-corpus-card) |
| Why the format is as it is | [Decisions](#decisions) |
| Where rules, records and drafts lie; take in a newer download | [Files](#files) |
| How a card's record and its rules become a definition | [Printed side and rules](#printed-side-and-rules) |
| Find a node; the form the corpus writes a rule in; nodes that mislead | [Vocabulary](#vocabulary) |
| Why a card is `Verified`, `Read`, `Forge`, `Unverified`, `Partial`, `Manual` or `Stale` | [Support records](#support-records) |
| A draft: when it plays, what a player's read does, its source | [Read tier](#read-tier), [Drafts](#drafts) |
| Resolve an effect; ask a decision; add a primitive | [Execution](#execution) |
| Triggers, replacement effects, statics, durations | [Triggers, replacement and layers](#triggers-replacement-and-layers) |
| Add a keyword or a keyword macro | [Keywords](#keywords) |
| What the validator refuses; a cause that was found | [Validation](#validation), [Known causes](#known-causes) |
| The compiler; add a reader or a writer; find the writer of a wording | [Compiler and Manual fallback](#compiler-and-manual-fallback) |
| Check a proposal, promote it; the gap ledger; the draft tools | [Proposals and drafts](#proposals-and-drafts) |
| Lines of a card left to the players | [Partial translations](#partial-translations) |
| A rules file read line by line | [Worked example](#worked-example-archon-of-cruelty) |

## Decisions

| # | Decision | Reason | Rejected |
|---|---|---|---|
| D1 | Format: JSON, one file per oracle card; serde's externally tagged enums, PascalCase variants, snake_case fields, unknown fields are errors, defaults omitted. Short forms: a mana cost or mana-only `Cost` is a string (`"{X}{R}"`), a fixed `Amount` a number | The database stores JSON, the compiler emits data, the web reads it, errors carry a path (`serde_path_to_error`) | RON (no jsonb or TypeScript reader), YAML and TOML (typing traps), Rust builders (not data), a text script (own parser) |
| D2 | Identity: the key is the Scryfall `oracle_id`; the file is `cards/<slug>.json` at any depth; a predefined token is `cards/tokens/<id>.json` | `cards.oracle_id` is the database key; names change and collide with face names | A slug as key (a rename breaks joins), per-printing ids (rules belong to the oracle card) |
| D3 | Multi-face: one file per oracle card, `faces` in Scryfall order; a whole-card property (Fuse) is a keyword on face 0 | Decks and imports name the card; faces share identity and status | One file per face, a `layout` field (a copy of import data) |
| D4 | Characteristics: the printed side always comes from the import record; the file holds abilities and a per-face `oracle_fingerprint`; a token carries its own characteristics | Cards without a file need the record anyway, so there is one source; errata surface as drift | Copying cost, types and P/T into each file (a second source, silent typos) |
| D5 | Shape: verbs and values are separate; sequences are lists; results are named (`as`, `Bound`) | Names are validated; a new mechanic is one verb over existing values | Implicit anaphora (`last created`), one flat enum, a class per card |
| D6 | Support is computed, never stored | `Verified` cannot go stale or ignore an engine that lacks a primitive; no engine run | A stored flag, running tests per lookup |
| D7 | Execution is a journal of pure steps | State stays the fold of the log; a restart asks the same question; each step is testable | Blocking callbacks per choice, unlogged resolution flushed at the end, replay from the start on every answer |
| D8 | Triggers: detection from events, a queue in state | Detection is a function of events and data; the log shows why an ability appeared; a resume keeps the queue | Detection inside the fold, a queue outside state |
| D9 | Replacement: a step in front of the fold | The fold stays dumb; the log holds what happened | A `replaced` flag on events, replacement inside each primitive, a fixed global order |
| D10 | Static abilities are derived | Characteristics are already derived; layer dependencies come from the data | Registering statics as `ContinuousEffect`s, a per-card layer table |
| D11 | Keywords: one enum, one engine file each | An exhaustive `match` flags a forgotten keyword; parallel work touches separate files | Keywords as strings, a shared registry file |
| D12 | Validation in three levels; all errors are collected | A file is judged where the information is | Checking when the engine uses a card, stopping at the first error |
| D13 | The compiler writes the same files; an unreadable clause becomes a `Manual` ability | One reader and one validator; a deck is never blocked | A second format, refusing decks with unimplemented cards |
| D14 | Read tier: a whole draft the checker cannot prove runs as `Unverified` until a signed-in player reads it beside the engine's English: `Read` once found correct, by hand after "reads wrong"; verdicts are stored per rules hash, the state is still computed (D6) | The checker has no writer for many valid rules; a human read is fast when the engine's reading is shown; `Verified` keeps its proof | A stored per-card flag, drafts in the corpus (the ratchet and `NOT_VERIFIED` stay about `Verified`) |

## Files

| Path | Content |
|---|---|
| `crates/mtg-cards/cards/<slug>.json` | Rules of one corpus card |
| `crates/mtg-cards/cards/tokens/<id>.json` | A predefined token (Treasure, Clue, Food, a Role, a token named after a card) |
| `crates/mtg-cards/tests/fixtures/corpus/<slug>.json` | The imported Scryfall object of one corpus card |
| `crates/mtg-cards/tests/fixtures/reproduced.txt` | The ratchet list: the corpus cards the compiler reproduces, one name per line, sorted |
| `crates/mtg-cards/tests/fixtures/unproven.txt` | The corpus cards with a clause no writer says back: a list that only shrinks |
| `crates/mtg-cards/tests/fixtures/one_card_rows.txt` | The rows of `czc_words.txt` whose words one card alone prints, as card and wording: a list that only shrinks |
| `crates/mtg-cli/drafts/<slug>.json` | A draft (Read tier); its card record is `drafts/fixtures/<slug>.json`, its meta `drafts/meta/<slug>.json` |

- The corpus is the hand-written reference set: every ability is covered by a scenario test or a compiler golden. To find the cards that exercise a mechanic, grep the rules files for its node (`grep -l '"Mutate"' crates/mtg-cards/cards/*.json`) and the tests of `mtg-cards` and `mtg-testkit`.
- `mtg_cards::builtin::library()` is the library of the corpus files, embedded at build time (`build.rs`), so a server needs no directory and a deploy carries the rules it was tested with.
- Canonical text is compact JSON in serde's field order, laid out by `mtg_cards::pretty`: a value stays on one line up to 100 columns, otherwise one entry per line.
- `cargo test -p mtg-cards hand_written::` checks each rules file alone (`Library::check_generated`) against its fixture and the newest `oracle-cards-*.jsonl.gz` (`MTG_REAL_DATA_DIR`, `MTG_CACHE_DIR` or the `mtg-cli` cache; without one, the fixture only). An erratum fails the card: fix the rules, or refresh the fingerprint when they still fit. Until then the live server plays a whole file `Unverified` (Support records).
- `cargo test -p mtg-cards fixture_real::` compares the fixture records with the same download; without one it says so and passes. Both tests pass over a card released after the download (its fixture `released_at` against the date in the file name).

To take in a newer download:

1. `MTG_UPDATE_FIXTURES=1 cargo test -p mtg-cards fixture_real::` rewrites each corpus record that differs (a renamed card stays a failure).
2. `MTG_UPDATE_FIXTURES=1 cargo test -p mtg-cli --test it drafts::every_record` rewrites the draft records and the drafts' fingerprints; the drafts' checker test then judges each draft by the new text.
3. `cargo test -p mtg-cards hand_written::` names each corpus card whose text changed. An erratum needs new rules, a new wording needs its clause spans moved; `MTG_UPDATE_CARDS=1 cargo test -p mtg-cards corpus::` then writes the fingerprints.

## Adding a corpus card

A corpus card is two files that share a slug and an `oracle_id`, and at most one name in a list. No test holds a count of cards; what a number would stand for is derived from the two directories, so branches that add different cards do not conflict.

`mtg-cli promote FILE` writes both files from a proposal the checker accepts and removes the card's draft; it needs the local database and the cached Oracle Cards file (Proposals and drafts). By hand:

1. **Rules file**: `crates/mtg-cards/cards/<slug>.json`. The slug is the card's name lowercased with every run of non-alphanumerics as `_` (`mtg_cards::load::slug`); a multi-face card goes by its whole name.
   - Start from the file of a card with a like text: grep the corpus for a node or for the words in `tests/fixtures/corpus/`. The [worked example](#worked-example-archon-of-cruelty) shows the shape, Vocabulary the plain form of a rule.
   - `oracle_id` and `name` are those of the record, `faces` stand in its order, and each face has its `name`, `"oracle_fingerprint": ""` and its `abilities`.
   - `impl_status` is `Full` when the abilities cover the whole text. A clause the DSL cannot say is an `{"Manual": {"reason", "span"}}` ability and makes the file `Partial`.
2. **Record**: `crates/mtg-cards/tests/fixtures/corpus/<slug>.json`, the card's object from the cached Oracle Cards file, unchanged and never typed by hand: one pretty-printed object with a final newline.
3. **Draft**: if `crates/mtg-cli/drafts/<slug>.json` exists, delete it with its record and its meta. A test refuses a draft its card does not need.
4. **Canonical form**: `MTG_UPDATE_CARDS=1 cargo test -p mtg-cards corpus::` lays the rules file out, fills in the fingerprints and adds the card to `reproduced.txt` when the compiler reproduces it. It never removes a name: a listed card that stops being reproduced fails.
5. **Tests**: a scenario for every ability no compiler golden covers ([testing.md](testing.md)), then `cargo test -p mtg-cards -p mtg-testkit`, and `cargo test -p mtg-cli --test it drafts::` if a draft went.

| A test reports | Do |
|---|---|
| A card without a record or a file, a misnamed fixture, no final newline, two files with one oracle id | Mend the pair (steps 1 and 2) |
| A stale or missing fingerprint, a file not in canonical form, an unlisted reproduced card | Step 4 |
| A problem with a path (`faces[0].abilities[1]...`) | The validator refuses the rules ([Validation](#validation)); a finding of `causes` names what the text says and the rules do not |
| A clause that reads back as other text | Fix the rules; when they are right, the wording needs a writer ([Compiler](#compiler-and-manual-fallback)) |
| An unexpected state or number of abilities (`crates/mtg-testkit/tests/fuzz/corpus_cards.rs`) | The engine lacks a primitive the file uses. Add it, or add a row to `NOT_VERIFIED` with the state and the ability count. A `Full` file played whole and a file with `Manual` clauses need no row |

Two branches conflict in `reproduced.txt` only on adjacent names: keep both lines, and step 4 restores the order. `tests/it/adding_a_card.rs` adds a card to a copy of both directories and shows that nothing else needs an edit.

## Printed side and rules

The printed side of every card comes from the import record (`mtg_import::CardRecord`, stored in the `cards` table). The rules file adds abilities. A deck of oracle ids becomes `CardDefinition`s in the server (`CardSource`, `DeckRef::Oracle`):

| Step | Action |
|---|---|
| 1 | `mtg-db` reads one `cards` row per distinct oracle id of the deck (`CardRepo::get_many`); every id without a row is named in the error. |
| 2 | The server adapts each row to `mtg_cards::PrintedCard` (`mtg_server::printed_card`; strings only, so `mtg-cards` does not depend on `mtg-import`); the testkit does the same from the record. |
| 3 | `assemble(&PrintedCard, Option<&Card>, &Caps) -> Assembled { definition, support }` reads the front face (cost without `{X}` plus `x_in_cost`, type line, stats, colours), gives a land its basic types' mana abilities (CR 305.6) and attaches the rules the engine runs. A card with no file is `Verified` with no rules text outside reminder text, `Manual` otherwise. |
| 4 | `PlayerSetup.library` gets one shared `Arc<CardDefinition>` per deck line. `AbilityDef::Mana` is the lowered plain `{T}: Add {X}`; every other ability the engine runs is an `Arc<Ability>` in `CardDefinition.rules`, named by its index (`lower`). |
| 5 | The deck fingerprint (`recipe/fingerprint.rs`) hashes the serde form of the definitions, so a corrected record, changed rules or changed engine coverage fails a resumed game as a changed deck does. A new `CardDefinition` field stays out of that form while unused, so `FINGERPRINT_VERSION` stays 1. |

A printed gap makes the card `Manual` and attaches no rules; `support` computes it, so the deck check and the game agree, and a `Caps` name lifts it once the engine plays the value:

| Printed value | In the definition | Lifted by |
|---|---|---|
| `*`, `1+*` or `X` as power, toughness, loyalty or defense | `None` | `Card.VariableStats` |
| `{X}` in the cost | `x_in_cost`; the engine asks X at the cast, and the spell, its permanent, its enters trigger and its delayed triggers remember it | `Card.XCost` |
| A second face | Split, Adventure, modal and transforming double-faced cards play with their faces, each assembled like a card (`CardDefinition.layout`, `faces`); a `prepare` card's spell face is a copy cast by the prepared permanent; a meld card is its front, and its melded card is a card of its own the meld effect names (`Effect::Meld`, resolved with the conjurable cards) | `Card.Faces`, `Card.Prepare` |
| A mana symbol the engine does not know, an unreadable cost, a type word that is no card type | No cost, or the word dropped | Nothing |

## Vocabulary

- A node is a variant of a type in `crates/mtg-cards/src` (`ability.rs`, `effect.rs`, `trigger.rs`, `modify.rs`, `cost.rs`, `value.rs`, `refs.rs`, `keyword.rs`). Its rustdoc says what it means and which printed wording it stands for. `mtg-cli dsl-reference` prints the type tree, `mtg-cli dsl-schema` its JSON schema.
- Verbs are `Effect`, `TriggerPattern`, `CostItem`, `Modification` and `Keyword`; values are `Ref`, `Selector`, `Amount` and `Condition`. Values are evaluated when an effect runs or a pattern is matched and produce no events.
- Defaults: `who` is `You`; `source` is `This`; an `Amount` is 1; a `Bounds` is 1..1 and `max: null` is any number ("any number of targets").
- `Target(i)` is the set chosen for the i-th `TargetSpec`; an effect on a set applies to each member.
- A `Selector` is a list of `Pred`s that must all hold; the zone is the battlefield unless `In(zone)` says otherwise. A side of an `AnyOf` that is several qualities is an `R117AllOf`.
- "This way" counts (`Destroyed`, `Exiled`, `LifeLostThisWay`) count what the resolving spell or ability has done so far, as the objects last existed.
- "That much" and "that many" name the amount of an event (`Amount::Triggering`), so only a triggered ability reads them.
- A keyword action abilities wait for ("whenever you investigate") is logged by `Effect::Performed` after its steps and read as `TriggerPattern::Did`.
- A new primitive adds its name to `Caps` (below) only when the engine runs it.

### Plain form

Rules have one plain form, which the corpus uses and the writers know; `compile/read/czb_plain.rs` rewrites others into it. A card the same words play by other rules fails `gf1_same_words`.

| Rule | Plain form |
|---|---|
| Cards a permanent exiled | `{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}`, never remembered in a slot |
| How many objects a step moved | `<name>~moved`, wherever they went, never a count over zones (a commander its owner put into the command zone in place of a hand or a library is left out); `<name>~died` for those that died, tokens included and those a replacement exiled left out. A count of discarded cards in graveyards alone is for text that says "graveyard" |
| Two neighboring steps under one condition | One `If` |
| Other damage or another number under a condition ("... instead") | One step whose amount is an `Amount::When`, or one `If` with both cases, never two steps |
| "You may discard a card. If you don't, ..." | A `Pay` with `unpaid` |
| "If you do, ... repeat this process" | A `RepeatWhile` whose last step is an `If` with a `Let` of 1 in `then` and a `Let` of 0 of the same name in `otherwise`, which the condition asks for |
| A condition the rest of the ability implies; a name nothing reads | Left out |
| Damage to a player and to what that player controls | One `Replacement` whose recipient is a `Ref::Union`; two do not read back |
| Several groups put into one place together ("Reveal those cards, put them into your hand") | One `Move` of a `Ref::Union` of the bound groups; a `Move` for each puts them there one after another and does not read back |
| What an opponent did this turn ("if an opponent ...") | A `PlayersWhere` over `Opponents` or `Tallied`, never a count of all opponents together |
| "Target permanent or suspended card" | `Either` of a filter of permanents and `[In: Exile, Suspended]` |
| "Double its power" | `ModifyPT` with `Ce6Doubling` around the amount, which keeps an amount below zero; "+X/+0, where X is its power" has the plain amount |
| "Becomes a 5/5 Treefolk creature" for good | `SetTypes`, which ends the other card types (CR 205.1a); "in addition to its other types" and "it's still a land" add |
| A card put onto the battlefield that "is" something | `R6502BattlefieldAs`: it is that as it enters (CR 611.2e), not changed afterwards; of a card put there face down it ends when the card is turned face up |
| Tokens a card keeps in mind | A `Remember` into the slot `tokens` right after the `CreateToken`. The checker refuses a card that reads a memory none of its steps writes |

One printed clause can be two abilities: an additional cost paid any number of times and the trigger that copies the spell for each; a choice of forms for entering and for turning face up; a cost of a counter of either kind; an eminence sentence, which is two triggers alike but for `"from":"Command"`.

### Nodes that mislead

- `CastFrom` holds for a spell alone; the checker refuses it in the "if" of a trigger on the card's own entry. `WasCast` asks a permanent how it was cast ("When ~ enters, if you cast it from your hand"). Both read "your hand" as the hand of the player who cast it.
- `CostModifier` for abilities names who activates in `by`; its `applies_to` holds for the source, which another player may control (CR 602.2a). `WasCast` with `by` asks whose hand or graveyard the spell came from.
- A condition of a cost's `Changed` may read the targets, which are announced before the cost is set (CR 601.2c, 601.2f).
- `divide` gives out the whole amount; `DividedUpTo` lets the player give less, with at least one for each target.
- A move to `Outside` is a permanent that leaves the game with its owner; a trigger on leaving "without dying" lists it beside the hand, library, exile and command zone.
- `Matches` judges a card as it left. An intervening "if this card is in your graveyard" of an ability that does more than return the card is a `Compare` of the `Count` of `This` with `In: Graveyard`.
- "The {1}{B} cost was paid" is a `CastWith` of `Alternative` and goes with an `AltCast`, never with a `MayCast` that is free. `Condition::Kicked` counts kickers alone; replicate, squad, casualty, conspire and offspring have `Amount::KeywordPaid`.
- A `MayCast` that is `free` or has a `rather` cost names its zone (`from`), its cards (`only`) or is `any_cast`; the checker refuses one with none of the three. `once` is one use each turn; `limit` is a number of cards for as long as the permission lasts, and each resolution counts its own uses.
- `CastFromZone` over several cards casts one of them; `P160CastWithin` casts any number. Text that limits the "spell" sets `spell`, judged on the face cast; text that limits the "card" sets the filter of the cards. `additional` is a cost paid with the spell and beside its own ("by paying {R}{R} in addition to its other costs"), so what changes the total of the spell changes it too.
- `Opponents` as the one who chooses is one opponent, named by the controller when several are alive; only a repeated step has each of them choose. Of a modal spell or ability the controller names them before the modes are chosen (CR 700.2e).
- "Each other player" is `OtherPlayers`, a teammate too; "each opponent" is `Opponents`; "your team" is `YourTeam`.
- A selector without a zone means permanents, but one that names cards by the name of a step before (`Is` of a `Bound`) also finds them in the zone they are in now ("a creature card from among them").
- The bounds of a target may read a target chosen before it, which then stands first in the list. A `Reflexive` reads the names and `Let` amounts of the steps before it, not a `ChosenAs`.
- A name inside a granted ability is the card that grants it (`Granter`); "this creature" is the one that has it.
- "Abilities of artifacts" with no "source" are those of permanents (CR 109.2, `SpendFact::OnBattlefield`); "abilities of land sources" are those of any zone.
- `Protection` with `SharesColor` or a target player takes the colors or the seat as a resolving effect begins and stays live in a static ability.
- A keyword that `Rule.NextSpell` gives is on the spell as it is cast, so cascade and storm trigger.
- A `Move` to a library asks the effect's controller for the order; `ClePutBack` asks the player it names.
- A token a doubler makes beside one of `TokenRef::EntersWith` or `R6602CreateAttached` has the same counters or is attached too.

## Support records

| State | Meaning | From |
|---|---|---|
| `Verified` | Rules cover the whole text, the text is unchanged, the engine runs every primitive used; or there is no text to cover | `impl_status: Full`, equal fingerprints, `Caps` cover the primitives; or no file and no rules text on any face once reminder text is removed, and no printed gap |
| `Read` | A whole draft the checker could not prove, read and found correct by a player; runs like `Verified` | A draft with no `Manual` ability, equal fingerprints, `Caps` covering every primitive, and at least one "correct" and no "wrong" verdict on its `read_hash` (Read tier) |
| `Forge` | A trusted whole translation of a Forge script (Read tier, Source); runs like `Read`, counted and shown apart | As `Read`, with the draft `approved` by its Forge source instead of a player |
| `Unverified` | A whole draft that waits for its first read, or a whole rules file or draft written for another text of the card; runs like `Read`, counted and shown apart, never as `Verified` or `Read` | As `Read`, with the draft `pending`; or a `Full` file or draft with a different fingerprint and the same faces whose primitives `Caps` cover (`drifted_support`), which nothing before it in the precedence replaces (`Library::support`) |
| `Partial` | Rules exist except the listed clauses | `impl_status: Partial`, or `Full` with primitives the engine lacks |
| `Manual` | No rules, or the engine runs none of them | No file and rules text, `impl_status: Manual`, or no primitive covered; or a compiled row or approved draft not marked `differs` with a clause that reads back as other text (`proposal::differing`, named `readback:Differs`; the corpus is held to it by `fix21::no_verified_corpus_card_reads_back_as_other_text`) |
| `Stale` | The oracle text or the face list changed since the rules were written; counts as `Manual` | `Partial` with a different fingerprint, or `Full` with one that the engine does not run whole or whose faces changed; any compiled row with a different fingerprint |
| `Unplayable` | The engine cannot host the card | `impl_status: Unplayable` |

| Item | Rule |
|---|---|
| Declared and computed | The file declares `impl_status` (`Full` is the database enum `full`); `support(Option<&Card>, &PrintedCard, &Caps) -> SupportRecord` computes the state. CI holds that a `Full` file has a scenario test or compiler golden. |
| Clause | An `Ability::Manual { reason, span }`. `reason` is plain language; `span` is `{start, end}` in Unicode scalar values of the face's imported oracle text, end exclusive. |
| Status and abilities | `Full` has no clause; `Partial` has at least one clause and one modelled ability; `Manual` and `Unplayable` have no abilities. Clauses do not overlap and lie inside the text. |
| `Caps` | The primitives the engine implements, by enum and variant (`Effect.DealDamage`, `Keyword.Flying`, `Cost.Tap`), plus names for shapes only some engine paths run (`Effect.Discard.Random`, `Amount.X.Elsewhere`) and printed gaps (`Card.XCost`). `mtg_engine::caps()` supplies it from `RUNS` in `caps.rs`; `lower` carries every covered ability into the definition. Value nodes are gated only where the evaluator cannot read them yet. |
| Engine gap | `used_primitives(ability)` lists what an ability needs. A face with an uncovered primitive reports the clause "the engine does not run X yet" over the whole face text. A card moves from `Manual` to `Partial` to `Verified` as primitives land, with no file edit. |
| Declared ahead of the engine | A node the engine does not run is declared with a stub (an effect file in `resolve/prim/` refusing with `ResolveError::Unsupported("Effect.<Name>")`, a cost part named in `price.rs`, a pattern that matches nothing, a keyword that changes nothing); the support walker names it, so its card stays `Partial` until `caps.rs` lists it. |
| `has_rules_text(text)` | True when the text has anything outside parentheses (an unclosed parenthesis counts as text). |
| `oracle_fingerprint(text)` | Lines trimmed, whitespace collapsed, blank lines dropped, joined by `\n`; SHA-256; first 16 bytes as 32 hex characters. |
| `implementation_hash(card)` | The same digest of the compact JSON of every face's abilities. |
| `SupportRecord.fingerprint` | SHA-256 (first 16 bytes) over `oracle_id`, state, clauses, implementation hash, stored fingerprints and current fingerprints. It changes with the data, the imported text and the engine's coverage of the card. The deck's `coverage_hash` is built from `(oracle_id, fingerprint)` (`deck-check.md`). |
| `Library::support(&PrintedCard, &Caps)` | The pure per-card lookup the deck check calls. |

### Read tier

A card the checker cannot prove runs automatically (D14). `Read`, `Forge` and `Unverified` are counted on their own wherever states are counted.

| Item | Rule |
|---|---|
| Draft | A whole rules file (no `Manual` ability) with verdict `Unchecked`: valid, nothing contradicts the text, a construct has no writer. Two exceptions may be `Mismatch`: a matched Forge draft through an ability without a clause, and any draft whose meta marks it `differs` through a `Differs` clause. Other `Invalid` and `Mismatch` proposals never become drafts; `Accepted` ones join the corpus. A partial draft carries a proof (Partial translations). |
| `differs` | The draft plays `Unverified`, `Read` after a player's read, never `Forge`. The deck check shows each such clause beside the engine's words (`ReportCard.differs`). |
| Source | `drafts/meta/<slug>.json` holds `source` (`forge` for a translated Forge script, else `sweep`) and `oracle_matches` (Forge's Oracle text equals the printed text after normalising). A `forge` draft with `oracle_matches` and no `differs` mark is `approved` without a human verdict, though a `wrong` verdict still wins; its card is `Forge`. Any other draft needs a read, and one without a meta file is a sweep draft whose text was not matched. `compile` stores source, match and mark in `card_drafts`; the library gets them as `DraftRules.forge` and `DraftRules.differs`. |
| `read_hash` | SHA-256 (first 16 bytes as 32 hex characters) over the oracle id, each face's current `oracle_fingerprint` and the draft's `implementation_hash` without its keyword-action logs (`Effect::Performed`, which change nothing a player reads). A changed draft or an erratum gives a new hash; `Caps` do not enter it. |
| Verdict | `correct`, or `wrong` with a note, by one account on one `read_hash`; the account's newest verdict on that hash counts ([server.md](server.md), Reads). The server's own `wrong` (a resolution that failed in a game) has no account. |
| Read state | Per `read_hash`: `wrong` when a counting verdict is `wrong`, else `approved` when one is `correct`, else `pending`. A verdict on another hash counts for nothing, so a changed draft or text is read again. |
| State | `Read` when the draft is `approved`, `Unverified` when a whole draft is `pending`, both only while its fingerprints are current and `Caps` cover it; otherwise the card keeps the state its file or compiled row gives. |
| Older text | A whole draft written for an older text of the same faces stays stored under its hash with its verdicts (`written_read_hash`) and is `Unverified`, never `Read` or `Forge` (`Draft::drifted`). There is nothing to read until it is written for the new text, and one found `wrong` stays by hand. A partial draft, or one whose faces changed, is not stored. |
| Precedence | A `Verified` rules file or compiled row, then a draft in state `Read`, `Forge` or `Unverified`, then a rules file or `Partial` compiled row, then nothing. A whole draft outranks a `Partial`, `Manual` or `Stale` rules file (`Support::yields_to_whole_draft`); a partial draft never outranks a rules file. A draft written for an older text goes behind every rules file that plays, one written for an older text too. A wrong draft changes no game. |
| Library | `Library::with_drafts(&[DraftRules])` keeps each card's current draft (later rows win) and returns the rows it left out (unparsable, invalid, not whole); `support` and `assemble` follow the precedence, `Library::draft(oracle_id)` serves the review and `Library::draft_state(printed, caps)` the deck check. It stays pure. |
| Definition | `assemble` sets `CardDefinition.read` for a card in state `Read`, `Forge` or `Unverified` (left out of the JSON while false, so no other fingerprint changes); the table shows it and fail-soft resolution reads it ([engine.md](engine.md), Fail-soft resolution). |
| Sheet | `mtg_cards::read::sheet(&Card, &PrintedCard) -> ReadSheet` gives one `ReadRow` per printed clause in text order, from the checker's pairing: the clause, its `state` (`Written`, `Unwritten`, `Differs`, `ByHand`), its abilities and `steps` (depth-marked lines of what the game asks, checks and does). The steps are in a player's words: a card in a zone is a “card”, one on the stack a “spell”, and a group keeps its name where it is used again. Every node has words; a Saga line of several chapters ("I, II —") shows the abilities of the chapters it names; a clause without an ability says it is played by hand. The steps hide nothing: each part of the ability is taken away once, and a part whose absence changes no step stands in a step of its own (`also: …`, `read/left_out.rs`). A group of players or things says whether all choose first and act at once or one finishes before the next begins (`at_once.rs`, CR 101.4), effects in `Together` stand under “at the same time:”, and a name a step gives its find reads as how it was found (“the second exiled card”, `read/names.rs`); a shape without words of its own is told by its name without the mark of its rule (`R112NoteChosen` is “note chosen”). A sheet shows what the rules file says, not how the engine runs it: a play shows that. `cargo run -p mtg-cli --example sheet_steps OUT.tsv` writes the steps of every card and counts the shapes without words. |
| Smoke gate | `mtg_testkit::smoke::smoke_card(&CardDefinition, seeds)` plays the card with `read` cleared, so a rules error fails: per seed a bot game at two and four seats under every invariant and the watchdog, bots favouring the card. The libraries hold what the card's rules name (`smoke/furnish.rs`: types, supertypes, keywords, counters), and a card of nine or more mana begins with all but two of its lands in play. It passes when no game fails and the card was used; what comes to nothing in all of them is reported (`SmokeReport::idle`, [testing.md](testing.md), Steps that do nothing). |

#### Bulk reads

Many `differs` drafts differ from the card only in wording. `mtg_cards::wording` decides, per `Differs` clause and with no model, whether the printed words and the engine's say the same thing under a fixed list of named equivalences (the variants of `Rule`); a card whose every such clause matches is a bulk candidate.

- Each rule rewrites both wordings to one canonical form (`self_name`: "this creature" as ~). A clause matches when the forms are equal and lists the fewest rules it needs. No rule drops a number, target, controller, duration, "may" or condition, and each has near-miss tests.
- A match is a likely equivalence, not a proof: the card stays `Differs` and still needs one human read, given in bulk (`GET` and `PUT /api/reads/bulk`, [server.md](server.md), Reads). A plainly exact equivalence belongs in the checker or renderer, so the card reads `Accepted`.
- `mtg-cli read-candidates [--out FILE] [--misses FILE]` judges the embedded `differs` drafts against the local database, read-only: counts per rule, a TSV of the matches and optionally the clauses that matched nothing.

## Execution

State is the fold of events; the engine is a pure function from state to `Progress` (events or a decision).

| Topic | Rule |
|---|---|
| Ability objects | `GameObject` has a kind: `Card`, `Token`, `Ability`. An ability lives in `Zone::Stack` and holds its source, a `Snapshot` of it, the controller, an `Arc` to its rules (so it resolves without its source, CR 113.7a), its `Choices` and a trigger's cause. A spell is the card object. |
| Identity | Every object has a zone-change counter bumped by the fold (CR 400.7). A stored reference is `(ObjectId, counter)`. |
| Announcement | One procedure in the order of CR 601.2b to 601.2h (`engine.md`, Announcement): a specification that allows no target is skipped, one that cannot be met rewinds the cast. A trigger chooses its targets as it goes on the stack (CR 603.3d), and those answers are logged. |
| Mana abilities | A mana ability of the shape `mana_shape` reads is not put on the stack: `ActivateMana`, or the tap of a payment, does the cost, adds the mana and runs the effects that follow in one batch, after a `ManaAbilityActivated` that logs the activation for `Did { ActivatedAny }` (CR 605.3b). |
| Target recheck | On resolution each target is tested again with its spec (same object and zone, selector matches, not protected). If every target is illegal the object does nothing (`ResolutionEnded { Fizzled }`, CR 608.2b); otherwise it ignores the illegal ones, except one an earlier step of the same resolution moved, which stays named as it was (CR 608.2h). |
| Journal | `GameState.resolving` holds the object, a `position` in the effect tree, bindings, snapshots and the journal. `step(&GameState)` never mutates and returns `Done(events)` (ending with `StepDone`) or `Ask(decision)`; an answer is logged as `ChoiceMade` and journaled, and the step runs again to consume it. Random numbers come from the seeded substream, whose counter moves only when events fold. |
| Steps | One effect is one step. `If`, `May`, `Pay` and `Modal` are entered by position (`resolve/tree.rs`). The condition of an `If` is read in the state the earlier steps left. |
| Events | Each primitive without an event of its own logs one, with a fold arm and a redaction arm in the protocol's `redact`: library peeks, searches, scry and surveil are private to their seat, reveals public, and `ZoneChanged`, `ChoiceMade` and `StepDone` reach a seat whole only when it sees every card they name. |
| Group effects | Destroy, exile, tap, untap, counters and similar effects act on all objects a `Ref` names together, in its order, in one step; a name of an object that changed zones since (CR 400.7) or repeats is passed over. |
| What really happened | The names a step gives what it moved, and their number, follow the events after the replacement effects (`replace/really_done.rs`, CR 614.6): a permanent that regenerates was not destroyed (CR 701.19a). `Performed` ("if you do") asks whether the player chose to do it, whatever came of it (CR 118.12); a text that says "destroyed this way" or "drew a card this way" reads `Destroyed` or the name instead. |
| Counters that can't be put | `prohibit::filter` runs again on the events after the replacement effects, so counters put in place of damage are prohibited too (Solemnity). |
| Values | `Scope` in `resolve/value.rs` reads `Ref`, `Selector`, `Amount` and `Condition` from the state, bindings, choices and snapshots, changes nothing and refuses by name what it cannot read. `X` is the announced value, 0 where none was chosen (CR 107.3). |
| Let | `Let { as, amount }` fixes the amount when its step runs; the name is readable after its `Let` in the same ability and in a reflexive or delayed trigger it sets up. The targets of a `Reflexive` (their qualities, their number, a divided amount) have the names written in as numbers when it triggers. |
| Nothing to choose | An attack or block with no legal option is not asked (`NothingToDo`), nor a choice of cards with no more candidates than must be taken. Another decision with one legal answer and no "may" is answered by the engine unless the seat has Full Control; an unpayable payment is still asked with No alone, so the pace shows nothing. |
| Whole-kind costs | A spell's required cost that takes all of a kind, "sacrifice all permanents you control" (a `Sacrifice` counted as every permanent of its filter the payer controls) and "discard your hand", asks nothing (`Cost.Sacrifice.All`, `Cost.Discard.Hand`); it can't be paid while one of those permanents can't be sacrificed. "Reveal your hand" (a `RevealFromHand` counted as every card of the hand, `Cost.RevealFromHand.Hand`) is such a part of an alternative cost too: the hand but the spell being cast is revealed at once (`r400_reveal_hand.rs`). |
| New primitive | `resolve/prim/<effect>.rs` holds one file per `Effect` variant. Replace its stub, then add its name to `RUNS` in `caps.rs` and to the lists in the tests of `resolve/prim/mod.rs` (`the_capabilities_name_exactly_the_effects_that_run`; the fast check skips it: run `cargo test -p mtg-engine --lib`). |
| Each player | A `RepeatEach` over players whose steps players can do at once runs side by side (CR 101.4): all choose in turn order up to the next action, then those actions are one batch, so cards each player puts onto the battlefield enter together. Mana is paid as each player chooses to. A flip, a roll, a cast, a villainous choice (CR 701.55c) or a copy of a spell in the body keeps the players one after another, and so does a `RepeatWhile` around it. A repeat over things whose steps only choose and then move or attach something acts as one batch too, and so does one whose single step puts counters on, deals damage with or changes each thing (CR 608.2f). |
| One search for several cards | `Search` steps of one list for the same player and zone with no `Shuffle` between are one search ("a Forest card and a Plains card"): "whenever an opponent searches" sees the first (`CardsFound.goes_on`, CR 701.23a). |
| Who puts counters | `PutCounters.by` names the player whose effect puts them when that is not who resolves the ability ("each player puts a counter on ..."), which decides what doubles or halves them (CR 122.6). |
| Differing qualities | `Search.differ` takes cards of different values of a stat, beside `distinct` for names; `AllOrNone` finds exactly the number asked for or none ("exactly two cards"). `Choose.differ` with `CardTypesAtLeast` or `TotalPowerAtLeast` takes a set that reaches it or none; when no set does, nothing is asked. `Choose` with `OneOfEachType` names one permanent for each of several card types ("an artifact, a creature and a land"), each standing for one type; how many are taken follows from the types. `PutCountersOf` with `PerKind::Cle2OnOneOfThem` puts each kind on one of the named objects, chosen for each kind. |
| Choice on resolution | "Your choice of A or B" and "A or B" are `OneOf`, chosen as the ability resolves; `Modal` is for texts that say "Choose one" with bullets, and the checker holds each to its own words (`cls3_choice_or_mode.rs`). |
| None or all modes | "Choose two. Each mode must target a different player" that may be left out whole is a `Modal` with `min` 0 and `none_or_most`: none or as many as `max`, never one. |
| Phases later in the turn | `AddPhase` with `after_second_main` puts the phases behind the second main phase as it resolves; what is done in them waits for `R110ThatCombatBegins`. |
| Artifact types | `Cle2SetArtifactTypes` replaces the artifact types of an object and no other subtype (CR 205.1a). |

### Decisions the effects need

`Decision.player` names who answers, so a decision may go to any seat. Every effect decision carries `source` (the object that asks). Decisions for a seat that is not the active player have a response clock (`server.md`). The kinds are in `mtg-engine/src/choose/`; a new decision comes with its web prompt in the same piece.

### Snapshots (last known information)

A `Snapshot` (`snapshot(state, id)`) holds `characteristics` with every continuous effect and the `keywords` after layer 6. It is kept only in:

- a stack ability: its source and a trigger's cause objects, at detection (CR 603.10a);
- a resolution: each object a step moves off the battlefield or stack, in `StepDone`;
- `Choices`: X, which outlives the spell;
- the turn's logs, judged by a `Tally` filter as it was (CR 608.2h).

`Amount::Stat`, `Amount::Counters`, `ControllerOf`, `Matches`, `HasKeyword` and `HasCounter` read the live object while its counter matches, else the snapshot. An amount over a selector (`Greatest`, `Total`, `Count`, `Distinct`, `CardTypes`) that names no zone also measures the objects its `Is` names elsewhere: one that left the battlefield as it last existed there (a commander gone to the command zone, a token that ceased to exist), any other where it is. A spell leaving the stack is kept for the turn as a `KeptSpell`, so `CopySpell` of a spell returned to hand copies it as it last was (CR 608.2h, 707.10).

In an ability whose trigger is a step of the enchanted permanent's controller (`StepBegins` with `whose` of `ControllerOf(Attached)`), `Attached` is the permanent enchanted as it triggered, as it last existed: "that creature" after the Aura or the creature left. "That player" is `Triggering` there. A card that says "enchanted creature" again in its effect would mean the one enchanted now; no card with that trigger does.

`TargetsOnlyOnePermanentOrPlayer` selects a spell or ability whose targets are all one permanent or one player, in however many places. `CopySpell` and `CopyAbility` with `each_target` (a selector) and `each_player` make a copy for each other object and player the original could target; the player orders the copies for objects. A `MayCast` from `Outside` finds no card: nothing is outside a Commander game (CR 903.11).

## Triggers, replacement and layers

| Topic | Rule |
|---|---|
| Detection | After a batch is folded, `triggers::detect(pre, events, post)` returns the triggered abilities (`AbilityTriggered`). A move off the battlefield is judged against `pre`, the abilities and objects as they were (CR 603.10a), so permanents leaving together see each other go; every other event against `post`. |
| Zone a trigger works from | The zone its `from` names, the battlefield by default. An event of its own card that can't happen on the battlefield functions where it triggers, whatever `from` names (CR 113.6j, `r1136j_zones.rs`): its cast on the stack; its discard, cycling or mill in the graveyard or exile; a move between two other zones where it goes. "From anywhere" works there and on the battlefield, which looks back at its death. Each event of an `AnyOf` triggers in its own zone. The reader and the translator write that zone (`r1136j_own_zone`). |
| State triggers | `TriggerPattern::State { condition }` (CR 603.8) is looked for where a player would receive priority, after state-based actions; it triggers when its source is in its `from` zone, the condition holds and no instance of that ability of that object is queued or on the stack. |
| `Batch` | `Batch(pattern)` triggers once for the events of one `detect` call that match: once per player they are about; counters on a single subject (`CountersPut.each`) once per permanent. Damage counts per player only when `to` names players, and once per object for damage with no `source` to `Each` of a group ("whenever a creature is dealt damage"). `Batch(AllPlayers(pattern))` is once for all the players ("to one or more players"), whom `Triggering` names together. |
| Attack triggers | "Whenever you attack" is `GroupAttacks`, once for each attack. `PlayerAttacks` is once for each attacked player, its `Triggering` amount the creatures declared against that player. `GroupAttacks` and `GroupAttacksAt` about other players' creatures are one event for each attacking player ("a player attacks", CR 508.3d); `as_one` makes the attackers of a team one event ("creatures attack", CR 805.10a). |
| "That player" of an event about an object | `TriggeringPlayer` is who did it or controlled the object then; `ControllerOf(Triggering)` is who controls the object as the ability resolves ("its controller", CR 608.2h). The words tell them apart when a card is read and when it is written. |
| "Dealt damage this way" | `DamagedThisWay` is every object the resolving spell or ability has dealt damage, also where it was redirected to; `Ce6DealtThisWayTo` asks it of a player. |
| Damage triggers | "Whenever ~ is dealt damage" and "Whenever ~ deals damage" are a `Batch`; plain `DealsDamage` to one object is "Whenever a source deals damage to ~". `DealsDamage` with no `to` ("whenever a source you control deals damage") triggers once for each source for all the damage it deals at one time, with that damage as its amount and the source as `Dealer`, and takes no `Batch`. "Whenever a source deals damage to an opponent" triggers for each source, "whenever an opponent is dealt damage" does not. |
| Kinds in common | `SharesSubtype` compares creature types, `SharesLandType` land types. `CanBeSacrificed` leaves out what a rule keeps from being sacrificed, so a choice of what to sacrifice names only the rest. |
| Moves | `ZoneChange` into a zone from no zone named ("put into a graveyard from anywhere") judges the card as it lies in that zone and is watched by the abilities there are once it does; with `This` or `Is` it follows the object from where it was. "Died" is said only of a selector with the creature type (CR 700.4). |
| `Nth` | `Nth { event, nth }` triggers on the nth matching event of the turn, counted by the fold. Over a damage `Batch` it is the first batch of the turn to the object; over a discard `Batch` the batch that holds the player's first discards of the turn of its kind (`TallyEvent::Discarded`; `nth` 1 only); over the card's own combat damage to a player, the times it dealt such damage this turn (`Tally::R6018HitPlayer`). |
| `Caused` | `Caused { inner, by, source }` wraps an event or `Batch` and matches only when a spell or ability caused the batch (`cause_of`: the resolving one, else the one being cast or activated, else the damage source), by a player `by` names and a source `source` selects; turn and state-based actions have no cause. |
| Turn log | The fold records damage dealt, attacks, blocks, activations and counters put (`turn_log.rs`) for one turn, derived from events. `Pred::DidThisTurn` selects the objects still there that did the event; `Amount::DamageDealers` counts the different sources that dealt damage, those that left included; `Amount::Tally` counts the records (damage and counters by amount). Each is judged as it was then. A record names its object only while it is public; a hidden one counts but no filter selects it. |
| Queue and order | `GameState.pending_triggers` fills at detection. Before a player would receive priority (CR 117.5, 603.3) the active player's triggers go on the stack, then each other player's in turn order (CR 101.4), and those of a team that shares its turns as one group whose order the first member with one of them says (CR 805.7, `TriggerEntry.controller`); a controller of two or more asks `OrderTriggers` once unless all share source and ability, or all come from equal cards and do the same in every order (`triggers/alike.rs`: no target, no "if", no limit, and effects that read neither their source nor each other's cause). Each chooses targets as it goes on or is removed. The sweep repeats until none is pending. |
| Intervening if | `intervening_if` is checked when the event happens, against the pattern's state, and again as the ability begins to resolve; if false then, it ends `Lapsed` (CR 603.4). A triggered ability whose effects are all `If` with nothing otherwise and whose conditions are all false as it begins logs `ConditionsFailed` with their words, then ends doing nothing. The checker words a step `If` after the event (", if C, x") only when the event asks C too, and never words the ability's own condition as "unless". |
| Trigger-time condition | `intervening_if: AtTrigger(condition)` is checked only when the event happens and never again on resolution. It is the "while" after an event ("attacks while saddled", "while you're the monarch"): the reader reads "<event> while <condition>," into it and the writer words it back so, while a plain condition stays the intervening "if". |
| Delayed | `Effect::DelayedTrigger` adds a `Delayed` to `GameState.delayed` with the resolution's bound names; it triggers on the next matching event (`once`) or lasts until end of turn, and with `targets` of its own chooses them each time. It keeps what the resolution calls `Triggering` as the bound name `?triggering` (an object that left the battlefield by that event as the card it became, CR 400.7). `Triggering` in a delayed or reflexive ability whose own event is about no object ("at the beginning of the next end step, return that card") reads that name (CR 603.7c). A stat of a target that is a permanent is read as the delayed ability resolves, that of a countered spell as the trigger is set up (CR 608.2h). Its intervening "if" reads the numbers `Let` kept. |
| Reflexive | `Effect::Reflexive` ("when you do", CR 603.12) queues its trigger, targets chosen then, when the step before it was done; a "you may" step is done when the player chose it. After counters it triggers once for each time the printed number was really put. "When you do, if ..." is its `if`, never an `If` around it: that one asks for no step. |
| Paid from the graveyard | A trigger whose payment returns or exiles the card from its graveyard works from there (CR 113.6k). |
| Called off | `unless_paid` ("unless they pay {2} before that step") lets the players it names pay once, any time they have priority until the trigger's event: a special action offered as ending an effect is (`Rule::PayToCallOff`, `PriorityAction::EndEffect`). |
| Regeneration | `Regenerate.then` is what happens when the permanent regenerates by the shield of that effect and no other (`DelayedCreated.shield`). |
| Mana with a rider | `WhenSpent` acts as its mana is spent on a spell the filter selects; with `abilities` on an activated ability as well, whose `Triggering` is the source and `Dealer` the ability on the stack. `CopyAbility` names the ability of an event as `Dealer`. |
| Replacement step | Every batch passes through `replace::process(state, proposed, journal)` in `Engine::commit` before the fold, which returns the events that happen or a question. A replacement applies at most once to an event and its replacements (CR 614.5). When several apply, the affected player picks (`ChooseReplacement`, CR 616.1); one about its own object applies first unasked (CR 614.15). A batch's answers are its journal, so `process` is pure. |
| As it enters | `AsEnters(effects)` over the permanent's own `Enters` runs the effects in the replacement step and puts their events in front of the entering, in the same batch (CR 614.1c, 614.12); a question they ask goes to its controller, and counters they put on it ("if you do, it enters with four +1/+1 counters") are counters the permanent it becomes enters with, from any zone (CR 122.6). Cards the effects exile are exiled with that permanent (`Pred::ExiledWith`, CR 607.2a). `AsEntersWith { effects, counter, count }` then has it enter with `count` counters, read after the effects in the names they bound, on the permanent it becomes (CR 400.7). |
| Rules of the game | `Effect::Rule` (with a duration) and `Ability::Rule` (while its source has it) change a rule through a `GameRule`. A `SpellCost` rule with `from: Command` also works from its owner's command zone (eminence). `DamageStaysOn` keeps damage on its permanents: it can't be prevented or dealt to another recipient instead. |
| Derived statics | `layers.rs` applies the resolved effects and the permanents' `Static` abilities layer by layer to every permanent at once, so a static's `affected`, `condition` and amounts read the others as the earlier layers left them. A static applies in the layer of each modification while its source is in the zone its `from` names and its `condition` holds. |
| Activation mana | An activated ability keeps the mana its cost spent and the sources of that mana, as a spell does, so `ColorsSpent` and `ManaSpent` in its effects read the activation ("if mana from a Treasure was spent to activate this ability", `r300c_activation_spent.rs`). |
| Locked or live | A resolving spell or ability that modifies characteristics or control fixes its object set when it begins (CR 611.2c): `Effect::Continuous` evaluates `affected` once and works out its amounts then. A `Static` evaluates its selector at every derivation. A `Rule` or a restriction ("can't block") over a group also reaches later arrivals; "those creatures" binds the group first (`Bind`) and names it `Bound`. |
| Timestamps | A static ability takes its permanent's entry time, or the time of the effect that gave it when that is later (CR 613.7a); a resolved effect takes its creation time (CR 613.7). Both are counters assigned by the fold. |
| Durations | `UntilEndOfTurn` ends in the cleanup step in the batch that removes damage (CR 514.2), so a creature a pump kept alive survives it; `UntilEndOfCombat` after the end of combat step; `Ce7UntilSourceLeaves` ("until ~ leaves the battlefield") goes on while the source is phased out (for `BecomeCopy` too: `BecameCopy::ce8_until_left`), `WhileSourceOnBattlefield` ("for as long as ~ remains on the battlefield") ends with it (CR 702.26f); the others follow their named source or counter (`Duration` in `modify.rs`). |
| Dependencies | Within a layer an effect follows those it depends on, otherwise timestamp order after the layer's characteristic-defining abilities (CR 613.3). A depends on B when B changes whether A exists, what A applies to or what A does (CR 613.8a), found by trying B on copies; a loop goes by timestamp (CR 613.8b). |
| Characteristic-defining | A `Static` with `defining: true` (CR 604.3) has `affected` `This`, no `condition` (but "isn't on the battlefield": `Count [Is This, In Battlefield] = 0`, so it applies in every zone but the battlefield: Grist), no `from`, and works in every zone; on the battlefield it applies first in its layer. |

### Copies

A form is part of the copiable values: `BecomesChoice` as a permanent enters or, in a second replacement, is `TurnedFaceUp`, and `BecomeCopy` of `This` inside `AsEnters` for one a coin gives. A copy effect gives an object the copiable values of another (`CreateToken` with `CopyOf`, `Replacement` `AsCopy`, `BecomeCopy`, `CopySpell`, `CopyAbility`). An exception may add colors and creature types to the copy's (`AddColors`, `AddSubtype`) and set its starting loyalty (`SetLoyalty`); an entering copy's `except_if` holds exceptions for some copied objects only ("if it's a creature, ... has changeling"); a token planeswalker enters with loyalty counters equal to its loyalty (CR 306.5b). A copy is a new object; a spell copy has the original's modes, X, optional costs, targets and current face. Storm and Demonstrate are keyword triggers that copy; the engine side is in [engine.md](engine.md) (copies).

## Keywords

| Item | Rule |
|---|---|
| Data | `{"Keyword": {"Ward": "{2}"}}`. `Keyword` is an enum in `keyword.rs`. |
| Engine | `keywords/mod.rs` maps each variant to a `KeywordRules` value in `keywords/<name>.rs`; an exhaustive `match` flags a forgotten keyword. A keyword returns abilities (`adds_abilities`) or answers a hook (`restricts_blocking`, `silences_players`, `answers_evasion`, ...); one with no rules yet changes nothing. |
| Payment keywords | Convoke, improvise and delve have no hook: the payment reads the keywords. |
| Keyword macros | `mtg_cards::macros` holds two tables of JSON templates with `$N` (the number) and `$ON` (the object): `KEYWORDS` expand into abilities, `ACTIONS` into effects. `Keyword::Macro { name, amount }` adds its entry's abilities through `keywords/macro_keyword.rs`, and the validator walks the expansion. A keyword or action that templates existing nodes is one `Entry`, not an engine file; the renderer writes an action back by matching the entry. `Keyword::MacroX { name, x }` puts an `Amount` in place of `$N`. |
| Dungeons | A dungeon is a file under `crates/mtg-cards/dungeons/`; the check refuses a dungeon with no room, a doubled name, an arrow up or to no room, an unreached room or a last room with an arrow, and validates each room ability. |
| Siege | A Battle with the subtype Siege has two rules by that subtype (`assemble::siege_rules`, CR 310.11), which no rules file repeats. |

## Validation

Errors name the file and the path inside it; all are collected.

| Level | Checks | Runs in |
|---|---|---|
| 1 Parse | Syntax, types, unknown fields, unknown variants | `Library::from_sources`, `load_dir` |
| 2 Structure | File name is the slug; oracle id is a UUID; ids and names unique; face names unique and joined by ` // ` to the name; `impl_status` fits the abilities; a fingerprint on every face of a `Full` or `Partial` card; clause spans non-empty and disjoint; `Target(i)` in range and used; `Bound` bound earlier on the path; `PutCounters` of a player counter (poison, energy, experience, rad, ticket) on a player and of any other kind on an object; value nodes only where their context supplies them | `validate.rs` |
| 3 Printed | Oracle id, name, face count and names; fingerprints (drift); Scryfall keywords present on some face as an ability, a grant or inside a `Manual` clause; `X` against the printed cost; ability kinds against the type line | `Library::check_generated` and the file tests |

### Known causes

`causes::check_face` holds every whole face against the causes of the faults readers have found (`research/causes.tsv`: cause, rule, cards, what sees it). It is part of level 3, so it runs in `compile`, on every draft and in the corpus tests; a finding is an error.

| Module | Finds |
|---|---|
| `causes/words.rs` | Words of the text that nothing in the rules answers. Each line of `words.txt` is `cause \| words \| names that answer them`; `a/b` is either word, `!a/b` neither of them next, `_` any word, `*` any words of the sentence, `each:` asks for an answer for each time the words are said, `Key=value` and `Parent>Key` narrow an answer. |
| `causes/vocabulary.rs` | Subtypes, keywords, colors, counters, costs and numbers that only the text or only the rules have. |
| `causes/timing.rs` | When, how often, for whom and for how long an ability works: "your upkeep", "if" right after the event, the step an event happened in, "once each turn", "until end of turn, whenever", one trigger for one event, cards that enter together. |
| `causes/reach.rs` | What the words say an effect reaches and the rules do not: who activates, whose hand, a permanent that leaves the game, this combat, "up to" an amount, the number really removed, an empty pile, the same objects asked for twice. |
| `causes/shape.rs` | Rules that are wrong whatever the card says: what is asked of an object after it moved, a limit asked after the choice, counters put on after a card entered, a target whose controller only its group names, a rest that holds one kind of the cards looked at, a target card in a graveyard looked for on the battlefield, the giver of an ability asked for its controller after it is sacrificed. |

- A new primitive that answers words of the table adds its name to their line. A new cause adds a line, or a shape with a wrong and a right case in `causes/tests.rs`.
- `causes/exceptions.rs` lists the cards a check is wrong about or no rule can mend yet, each with its reason; a test fails when an exception is no longer needed.
- The checks read words and shapes. A wrong player, a wrong count or an order of steps that uses the right words passes them.

## Compiler and Manual fallback

- The oracle-text compiler (`compile/`) writes `Card`s with `mtg_cards::load::canonical`, validated by the same functions, with the fingerprint of the text it read.
- `compile::compile(&PrintedCard) -> Compiled { card, clauses }` is pure: reminder text and the card's own name (`~`, also a legendary's short forms) are stripped with a map back to the original, and the text splits into clauses. Templates live in `compile/read/`, one module per family of wording, with goldens and near misses in `compile/read/tests/`.
- A line the compiler cannot read becomes `Ability::Manual { reason, span }` and the card `Partial`; if nothing is read the card is `Manual`. Such a card is cast and resolved without the left-out clauses, which its controller does by hand ([engine.md](engine.md), Manual actions).
- Hand-written files win over generated `card_rules` rows for the same oracle id; `Library::from_sources` loads files, `Library::with_generated` rows. `generated::generate` stores a compiled card only if `Library::check_generated` passes; `mtg-cli compile` writes the rows ([data-sources.md](data-sources.md)).
- `tests/it/compile_corpus.rs` is the ratchet: every ability the compiler reads equals one of the hand-written file (mode labels aside); `reproduced.txt` lists the cards it holds for.
- A proven card stays readable: `tests/it/proposal.rs` judges every corpus file as a proposal and refuses a clause no writer says back in a card that is not in `unproven.txt`, and a listed card whose clauses all read back.
- A wording says all its rules do (`compile/read/clifd_held.rs`): one that has two things done before "if you do" goes only with a condition that asks for both, and rules with `Other` only with a wording that says something is left out.
- `coverage::analyze(cards, caps) -> Report` judges each distinct card of a list with the game's support function (`mtg-cli coverage`, [data-sources.md](data-sources.md)); `mtg-cli audit [--count N] [--seed N] [FILE]` lists a seeded sample of compiler readings beside the oracle text.

### Readers and writers

Every reader has a writer, and the checker accepts a proposal only when a writer reproduces the printed clause. There are four places for a wording:

| Place | For |
|---|---|
| `compile/read/*.rs`, `compile/read/render/` | Wordings the compiler reads, and their writers (`written_variants` in `render.rs` collects them) |
| `compile/read/render/oracle_only/` | Wordings only the checker needs, registered in `oracle_only.rs` |
| The walk toward a clause (`compile/read/clx_*.rs` and after), with its table `czc_words.txt` | An ability no writer words, checked against its clause |
| `compile/read/*_wholes.json`, `oracle_only/*_wholes.json` | Whole sentences no shared template reads: pairs of an ability and the exact words it reads and writes |

One reader and one writer turn every object phrase into a `Selector` and back (`selectors::phrase`, `selectors::phrase_text`), so a new atom works in every effect, trigger, condition and static.

Rules for a writer:

- It writes from the data only and never drops a part of it: a destruction that can't be regenerated says "regenerated", damage that can't be prevented says "prevented" (`gn1jf_riders.rs`). A wording that leaves something out would prove rules that do more than the card.
- It writes the general case. Most write the ability with a stand-in another writer knows, then exchange the stand-in's words, so every event, condition and step around it reads as it does elsewhere. An ability that holds the stand-in already is left out.
- It words only an ability no other writer words, asked from outside the writers (`written_memo::outer`), when its wording is another way to say a known one: a clause the print does not use would mark a right draft as other text. The last-resort pass (`written_memo::or_last_resort`) serves wordings that would hide another writer's.
- A pronoun, "that creature" or "that player" stands only for the last thing named that the word can mean, and never comes before it. A step that names what an earlier one bound says it in that step's words.
- What follows an "if" or a "may" in the same sentence is under it: a step the rules hold outside has a sentence of its own.
- "If you can't" follows a step you must take, "if you don't" one you may decline.
- "Becomes a ... creature" alone sets the card types (CR 205.1a); it stands for an added type only beside "it's still a land" or "in addition to its other types".
- A permission over a target is not written after a step that moved the target, since the rule then names the card as it was. A replacement (`InsteadNext`, `Instead` with new damage) is never said as a prevention or a redirection.
- A group made of groups says each group in the words it has alone, and never in a phrase whose modifier could be read with the neighbor group ("creatures and lands you control").
- The number of wordings is bounded (`written_memo`, `clw_phrases.rs`: at most 20 others for a wording, 4,096 for an ability); past its bound an ability has no words.
- Each shape has goldens and near misses, in words and in data, in `compile/read/tests/`. A change of a reader or a writer judges every card again ([testing.md](testing.md), Kept verdicts); run `cargo test -p mtg-cli --test it drafts` too.

### Find the writer of a wording

The module docs quote the wordings, so `grep -rn '<words>' crates/mtg-cards/src/compile` finds the writer. Families, in `compile/read/` unless a path is given:

| Wording | Modules |
|---|---|
| Modes: "Spree", "Tiered", "choose both instead", escalate | `mo1_modes.rs`, `df1_modes.rs`, `czh_modes.rs` |
| Several steps as one passage; a source and its target together | `gn1j_compose.rs`, `gn1j_join.rs`, `gn1jb_steps.rs`, `gn1jg_pairs.rs`, `clw_compose.rs` |
| Conditions inside an effect, "instead", "otherwise" | `gn1js_*.rs`, `gn1js3_*.rs`, `cp2_*.rs`, `cp5_conditions.rs`, `cp7_*.rs`, `cp8_instead.rs`, `dt1_instead.rs` |
| "You may", "if you do", "when you do", "unless", payments | `mp1_optional.rs`, `cp1_optional.rs`, `cp5_reflexive.rs`, `cp6_inner.rs`, `cp9_named.rs`, `cp10_did.rs`, `l32a_paid.rs` |
| Counted intervening "if" of a trigger | `gn1ja_counts.rs`, `bl1_conditions.rs` |
| Trigger events, casts and moves | `zm1_*.rs`, `clread9_targeted.rs`, `clread11_fights.rs`, `cle6_pairs.rs` |
| Statics, lasting effects, sizes, what something becomes, control | `cp3_*.rs`, `cp10_control.rs`, `cp10_apart.rs`, `bl1_animate.rs`, `clread12_sizes.rs`, `clw_otherwise.rs`, `w18_forms.rs` |
| Targets under a condition or chosen first; one target of two kinds | `cp10_targets.rs`, `gn1js3_choose.rs`, `clw_choose.rs`, `clread18_suspended.rs` |
| Groups of groups; a quality after its group | `cp8_unions.rs`, `clw_union.rs`, `df1_relative.rs`, `clw_quality.rs` |
| Damage, tokens, replacements | `dt1_*.rs`, `replacements.rs`, `w5d_replaced.rs`, `render/clread11_steps.rs` |
| Library, hand and graveyard: reveal until, discarded, put there this turn | `clread13_until.rs`, `l292_hand_reads.rs`, `fm4_discards.rs`, `render/w22_moves.rs`, `render/all_graveyards.rs` |
| Keyword lines, "the same is true for", mana uses, a cast "with mana value N or less" | `compile/bl1_keywords.rs`, `clread13_same_is_true.rs`, `t15d_spend.rs`, `mp1_spells.rs` |
| Combat rules of a group, casting permissions, entering counters | `gn1q_*.rs`, `gn1qb_casts.rs` |
| Phrases of one meaning, exchanged by a table of rules | `clw_phrases.rs`, `df1_texts.rs`, `gn1cte_wordings.rs`, `en1_wordings.rs` |
| A translator's shape in the plain form first | `clw_normal.rs`, `czb_plain.rs`, `render/oracle_only/ef1_forms.rs` |
| Checker only: rules that last, permissions to play exiled cards, shields, "repeat this process", idioms | `render/oracle_only/`: `rr1_*.rs`, `pe1_*.rs`, `ef1_*.rs`, `clread21_repeats.rs`, `cl6_shared_steps.rs`, `rk3_idioms.rs`, `clread5_idioms.rs`, `clread8_idioms.rs`, `clread9_*.rs`, `clread19_removed.rs`, `clread22_*.rs` |

### The walk toward a clause

An ability of many parts has more wordings than can be made and compared. For an ability no writer words, `clx_says` walks the rules and the printed clause together (`compile/read/clx_toward.rs`) and follows only the phrases the clause goes on with, so a sentence is never learned whole.

- A clause is written when every part of the data was said by it, in an order that means the same, and no word is left. A field no rule here knows refuses the ability.
- A player goes on doing until another is said; a bound object belongs to the step that made it; a time said first ("until end of turn, ...") is the time of every step of its sentence. "If you do" is said only of the player who did it, and an object that left is asked about only in the past tense.
- A new sentence is outside the option or the condition before it unless it says "if you do" again or is about what the option made. A condition goes unsaid only when the steps do nothing without it or when it is what the target must be (`czf_frames.rs`).
- A `Bind` that only keeps a name for one lasting object is no words of a clause; the walk puts the object in place of the name (`clread16_named.rs`). A group, a name kept twice and a name read where the object would mean another one refuse.
- The walk ends after a fixed number of writes and keeps the readings it has finished; an ability with none has no words.

The modules are named by the round that added them and by what they say; each opens with its shapes:

| Modules | Say |
|---|---|
| `clx_*.rs` | The walk itself: names, groups, amounts, steps, changes, events, whole abilities, Roles |
| `cly_*.rs` | One shape each: conditions, "instead", choices, discards, casts, permissions, copies, shields, "unless" |
| `clz_*.rs` | Several things at once or in two sentences: events told as one, damage by its parts, piles, costs, exile instead of dying |
| `cza_*.rs` | One verb for two objects, what the game picks at random, names an event gives, "the next time ...", rules with their time ahead |
| `czb_*.rs` | Linked exile, face-down cards, dice, other costs, bans, targets another player chooses |
| `czc_done.rs`, `czd_*.rs`, `cze_*.rs`, `czh_*.rs`, `czi_*.rs`, `clread20_aimed.rs` | What a step did "this way", a later case that counts an earlier one, die tables, tokens piece by piece, modes with a price, counts with both numbers, a target another sentence chose |
| `clw1_*.rs` | One of each type, halves rounded by one sentence, votes with their voter, cards exiled again |

Small wordings are rows of `czc_words.txt`: a piece of rules with holes and below it the words for it. The head of the file explains the kinds of rows; `czc_words.rs` reads them (`takes`, `fixed_words` and `filled` list the guards and the ways to say a hole). The whole wording of a row, holes included, is printed by at least two cards, and each piece names the data it says (`<k say times>` for a factor), so a wrong value is refused; a card whose words no other card prints stays a draft.

- A guard limits what a hole takes: `$x:target`, `:bound`, `:each`, `:num`, `:player`.
- `<x how>` says it: `<a amt>`, `<c cond>`, `<p do draw>`, `<m mods x>` (the changes of what `x` holds), `<x costs>`, `<x say KIND>` (the rows of another kind, also one of your own such as `heldcard`), `<x known>` (the last thing said of its sort, not said again). The one target of a row is `known` after the sentence that chooses it.
- A row says every hole it holds or the table does not load, and a number or name of one card is refused. The key `".."` takes all fields the row does not name.
- A row is a part of a sentence, or its words stand on two cards or more. A whole sentence of one card is no row (`tests/it/czg_rows.rs`), and neither is one cut in pieces that stand nowhere else: it proves as little as the whole. The rows that stand on one card as a part of a sentence are those of `one_card_rows.txt`; a new one is refused, and one that finds a second card leaves the list.
- `cargo run -p mtg-cli --example draft_gaps` lists the draft clauses without words; `cargo run -p mtg-cards --example clause_walk -- FILE` walks them. `--words TABLE` of either tries a table without a build, `clause_walk --near` prints the near misses a clause accepts.

Some printed clauses are proven in parts (`mtg-cards/src/proposal/`), each held to an ability of its own, with none left:

- `clread18_joined.rs` takes apart a static clause that joins several abilities, `czb_apart.rs` a sentence that stands for several, `clw1_types.rs` (in `compile/read/`) "of each permanent type" into a sentence for each, `czi_eminence.rs` the two triggers of eminence, `cza_pairs.rs` (in `compile/read/`) "blocks or becomes blocked by". A clause whose condition, number or controller comes after the last part, or that says "Otherwise", is not taken apart: it could belong to one part or to all.
- A Saga chapter's name after its numerals is flavor, and a chapter is asked with its numeral (`pairing.rs`). A copy made under another name has that name for "~" in its own abilities (`czd_own_name.rs`).
- The checker also holds what no wording shows: the side of its size a defining ability leaves alone, "that creature" said of the card itself, a memory no step writes (`czd_memory.rs`).

A pair of `oracle_only/*_wholes.json` the walk proves by itself leaves the file only when the compiler still reads its card without it, since those files also gate the compiler's own reader.

## Proposals and drafts

A proposal is a rules file for a card from outside the corpus, written by a person, an agent, the translator or `propose`. A deterministic checker accepts it only when it is valid, reads back as the printed text and has a support state. The printed text is the only ground truth.

| Check | How | Result |
|---|---|---|
| Repair | `proposal::repair` fixes the mechanical slips of the JSON before it is parsed | `Report::repairs`, one entry for each fix |
| Valid | `Library::check_generated`: levels 1 to 3 (Validation) | The problems, each with its path |
| Reads back | The clauses of the printed text (`compile::compile`) are paired with the abilities by kind; a wording of `written_variants` equal to the clause accepts it | The pairing, with the clauses that differ or lack an ability |
| Support | `support` with `mtg_engine::caps()` | `Verified`, `Partial` or `Manual`, with the blockers |

An ability reads its clause only while the words can stand for what it names. It is `Unwritten` when:

- it is misbound: `validate::misbound` holds `Triggering`, `Dealer`, `Against` and their controllers to what the trigger binds (`mtg_cards::binds`), and a card, a token or a copy (in its exceptions) that changes its own characteristics in every zone to `defining` (CR 604.3a);
- it reads back and still plays something else (`proposal/slips.rs`): a color named twice, another type of the enchanted object, the Aura or Equipment itself where the clause says "it" of what it is attached to, an ability of a card in the graveyard or in exile without `from`, "Exhaust" or "Power-up" without its limit, a Backup that gives other abilities than those after it;
- it looks for a milled card in the graveyard alone (it is found in exile too, CR 701.17c), or in exile for one "put into a graveyard this way".

A permission to cast the card itself names the zone it works in with `from`. The chapter abilities of a Saga line trigger on exactly the chapters printed. A step after a sentence that opens with "If" or offers a "may" keeps its own sentence: ", then" would put it under the condition.

| Verdict | When |
|---|---|
| `Invalid` | A problem of the first check, or an ability no writer reads back that uses a primitive the engine lacks, so a draft never does nothing |
| `Mismatch` | A clause differs or an ability has no clause |
| `Unchecked` | Valid and nothing contradicts the text, but a construct has no writer |
| `Accepted` | Every clause is written back or left to the table |

- `mtg_cards::proposal::check(json, &PrintedCard, &Library, &names, &Caps) -> Report`; `mtg-cli check-rules [--card NAME] [--bundle] [--verbose] [--write DIR] [--gaps FILE [--marks]] FILE...` runs it over files against the cards of the local database.
- A proposal may leave out the oracle id, the names, the status and the fingerprints: they come from the card, and the status is derived from what is modelled.
- A `forge` draft is judged without repairs (`check_exact`). Repairs fix a slip only when the file and the printed card leave one reading; a guess is never repaired (which face of a multi-face card, which token size), the clause goes to the table instead.
- `mtg-cli promote [--dry-run] [--partial] [--out DIR] FILE...` makes corpus cards (rules file plus cached record as fixture) of accepted proposals, a `Partial` one only when each `Manual` clause is a whole sentence (`Span::is_whole_clause`).
- `promote --draft [--source sweep|forge] [--differs] FILE...` drafts an `Unchecked` proposal (or a matched Forge `Mismatch`, `--differs` marking it) behind the smoke gate and the validator, also for a card whose rules file a whole draft outranks. Draft your own proposal with `--source sweep`: `forge` means a translated script and is trusted without a read.

**Gap ledger.** `check-rules --gaps FILE` writes everything that holds the checked proposals back as TSV (kind, reason, blocked, freed, weight, examples), ranked by the popularity of the cards each gap alone holds back; `--marks` adds the players' fix marks. It ranks the items of [cards-backlog.md](cards-backlog.md). It names what has no writer by writing each part into a known-good frame (`proposal/blame.rs`): each condition, effect, rule or change with the field whose removal lets it write, or its shape. "The combination or its shape" is left only when every part writes alone.

### Drafts

A whole card the checker cannot prove goes to the players instead of waiting for a writer (Read tier).

- `cargo test -p mtg-cli drafts::` checks every draft against its record: valid, verdict `Unchecked` (or `Mismatch` for a matched Forge draft or one marked `differs`, through a `Differs` clause exactly when marked), whole, fingerprints current, and the smoke gate.
- `mtg-cli compile` makes each embedded draft its card's current one in `card_drafts`, rewrites a stored one whose meta (source, match, `differs`, proof) changed, and retires those the build no longer holds.
- A "reads wrong" verdict adds a fix mark with its note (`mtg-cli fix-marks`, `reads`); the fix is a new draft (a new `read_hash`), which is read again.

These tools are read-only and look for wrong drafts or cards without one:

| Command | Finds |
|---|---|
| `mtg-cli coverage --deck CODE` | The cards of a deck that are neither `Verified` nor `Read` |
| `mtg-cli draft-suspects` | Drafts likely to be wrong, by the engine's English against the Oracle text |
| `mtg-cli same-words` | Drafts whose clause a `Verified` card words the same with other rules (`mtg_cards::same_words`, a normal form of the rules). `gf1_same_words` holds the `Verified` cards themselves to one form, with a reason for each exception |
| `mtg-cli semantic-audit` | What a clause says and its abilities do not, by structural checks (`semantic_audit/checks.rs`: "if", "for each", "may", targets, durations, filters, numbers, "instead", `unclaused`) over the corpus and the drafts; a TSV ranked by check and EDHREC rank. `--min-precision` keeps the checks whose precision, measured on a hand-judged sample, reaches it |
| `mtg-cli refute` | The drafts in order of how likely they are wrong, with the reasons in a TSV. Three witnesses each give a p-value against 2,000 held-out `Full` corpus cards, and the score sums `-ln p`: the checks of `semantic-audit` (`--audit` takes its TSV), a word model of which nodes the phrases of a text ask for (`refute/words.rs`), and the facts phase-rs card data holds and ours lack or the reverse (`--phase`, `refute/facts.rs`; [data-sources.md](data-sources.md)) |
| `mtg-cli mutation-score` | The share of single-fault mutants of `Full` corpus cards (`mtg_testkit::mutate`) that the structural checks and the checker's read back each catch, per kind of fault |

`refute` orders reading and approves nothing: who chooses, when and among whom is seen by none of its witnesses.

### Forge translator

`mtg-cli translate-forge` (`crates/mtg-cli/src/translate`) wrote the drafts with source `forge` from Forge's card scripts, with no model. It is not run and has no checkout to read; the code stays because its tests run on invented scripts and the drafts depend on its marks. To change a DSL type it uses, keep these rules:

- A construct the translator cannot express is a gap and is never approximated: no mapper, a word outside its scopes, or a listed key a mapper does not read. An unknown word is reported, never dropped.
- Filters go through `filter.rs`, `valid.rs`, `valid_grammar.rs` and the atom table; references through the two tables `remember.rs` (what each Forge API's `Remember*` and `Imprint*` keys write) and `refs.rs` (each `Defined$` word, its reference, the scopes it is legal in and a probe card); objects of an event through `triggered.rs`. A row needs its probe card.
- `NoResolvingCheck` with a condition is a gap, because the engine checks the condition.
- `proposal::merge` joins a trusted proposal that leaves clauses by hand with the compiler: per clause the compiler's ability wins, else the proposal's; a clause neither reads stays `Manual`, so no clause is read twice or lost.

`mtg-cli forge-check` compares the rules with the scripts and needs a checkout too ([data-sources.md](data-sources.md), Forge scripts).

### Line fill

`mtg-cli propose` asks a model for the rules of cards and keeps the proposals the checker accepts; `propose --lines` asks for the one or two gapped lines of a translation and leaves its proven lines as they are (`crates/mtg-cli/src/propose`). Neither is run: the project uses no paid service. The tests answer from a fake (`propose/fake.rs`) and hold these guards, which stay:

- A paid run needs `--max-spend`: a request is not sent when the ledger (`api-ledger.tsv` in the cache directory) plus the worst cases of the outstanding requests and its own would pass the cap. A timeout counts at its worst case, an unpriced model is refused, and `--resume` bills nothing twice.
- The key comes from `ANTHROPIC_API_KEY` only and is never printed, logged or written; errors redact it.
- `--dry-run` sends nothing. A local server takes `--provider openai --base-url` and costs nothing.
- The model may name a missing engine piece, which the checker never sees; an accepted answer is a proposal, an `Unchecked` one a sweep draft.

### Partial translations

A card whose translation left gaps runs the lines that are proven and leaves the others to the players, and no printed clause is lost. It plays in state `Partial`: its automatic lines run as a `Forge` card, the others are `Manual` clauses.

- `mtg_cards::proposal::partial::prove(&Report, &[LedgerLine])` is pure and gives each printed clause one row, `Auto` or `ByHand`, or refuses the card by name (`InvalidRules`, `OracleDiffers`, `Stray`, `GapInsideLine`, `UncoveredLine` and others).
- The ledger is `lines` in the meta: one `LedgerLine {face, tag, text, abilities, gap}` for each line of the script.
- Totality: a property over every stored card says the spans of `compile(printed).clauses` and the reminder text cover the whole oracle text, so a clause cannot fall between rows.
- `ByHand`: a `Manual` ability whose span equals the clause's span. `Auto`: the clause is `Reads` (the renderer writes it back whole), or `Unwritten` or `Differs` with a witness: `oracle_matches` and every content word of the clause in the text of the translated line.
- `promote --draft` takes a proposal with gaps only with `oracle_matches`, a proof and the smoke gate, and stores the proof and ledger in `drafts/meta/<slug>.json`. A card whose every clause is by hand is never drafted.
- A by-hand line is a `ManualClause` the engine asks nothing about, so it cannot hold a game; when the compiler reads a trigger line's event, `ManualClause.when` holds its pattern (outside the recipe fingerprint). A failed automatic line is `AbilityLeftToTable` and the server's `wrong`. The card preview marks each line "Runs automatically" or "You do this by hand" ([web.md](web.md)).
- A partial draft is an ordinary draft with a `read_hash`, so the Read tier's loop holds; the fix mark follows the draft a card plays.

A whole by-hand line is safe only when the automatic lines behave the same with or without it; anything not listed as safe is refused:

| By-hand line | Safe | Why |
|---|---|---|
| Activated or loyalty ability | Yes | The player uses it when they choose; nothing automatic waits on it |
| Triggered ability, whole | Yes | Its effect is one act of the players, its own "otherwise" and "if you do" included |
| The whole text of a spell, with only keywords or other faces automatic | Yes | The spell resolves with nothing automatic in it, then the by-hand window |
| A spell line beside a spell line that runs | No | One resolution: order and "if" cross the line |
| Static ability, anthems included | No | The engine's combat, targeting and costs run without it |
| Restriction: "can't", "must", "as though", "unless", "only" | No | The engine enforces the opposite |
| Replacement or self-replacement: "instead", "would", "prevent", "skip" | No | The event has already happened when players could act |
| Cost: alternative, additional, "without paying", cost changes | No | A cast by hand does not run the spell's automatic lines |
| Keyword | No | A keyword is a rule of combat or casting that the engine would need to run |
| Entering: "as ~ enters", "enters with", "enters tapped" | No | The rest of the card reads what it sets |
| Crossing clauses: "chosen", "named", "noted", "exiled with", "the exiled", "imprint", "remembered", "secret" in a by-hand line, or in an automatic line beside one | No | Lines share a memory the players cannot see |

## Worked example: Archon of Cruelty

```json
{
  "oracle_id": "aa1a6646-c1e6-4bff-9092-43ee3e137914",
  "name": "Archon of Cruelty",
  "impl_status": "Full",
  "faces": [
    {
      "name": "Archon of Cruelty",
      "oracle_fingerprint": "b68d063ee3b4ff033c607c00f4b59695",
      "abilities": [
        { "Keyword": "Flying" },
        {
          "Triggered": {
            "when": {
              "AnyOf": [
                { "ZoneChange": { "what": ["This"], "to": "Battlefield" } },
                { "Attacks": { "what": ["This"] } }
              ]
            },
            "targets": [{ "what": "Opponent" }],
            "effects": [
              {
                "Sacrifice": {
                  "who": { "Target": 0 },
                  "filter": [{ "AnyOf": [{ "Type": "Creature" }, { "Type": "Planeswalker" }] }]
                }
              },
              { "Discard": { "who": { "Target": 0 } } },
              { "LoseLife": { "who": { "Target": 0 }, "amount": 3 } },
              { "Draw": {} },
              { "GainLife": { "amount": 3 } }
            ]
          }
        }
      ]
    }
  ]
}
```

This is `crates/mtg-cards/cards/archon_of_cruelty.json`; a test keeps the two equal. Oracle text: "Flying. Whenever this creature enters or attacks, target opponent sacrifices a creature or planeswalker of their choice, discards a card, and loses 3 life. You draw a card and gain 3 life."

| Feature | In the file |
|---|---|
| One ability, two events | `when: AnyOf [ZoneChange to Battlefield, Attacks]` |
| Target opponent | `targets: [{ what: Opponent }]` |
| Actors differ | `who: Target(0)` for the first three effects; the default `You` for the last two |
| Choice by the target player | `Sacrifice` filters the target's own creatures and planeswalkers; the target player chooses |

At run time the trigger is detected after the event, goes on the stack with its target chosen by the controller and is rechecked on resolution. `Sacrifice` and `Discard` ask `ChooseCards` of the target player; the other steps ask nothing. Triggers caused by the sacrifice, discard and life loss go on the stack at the next sweep (CR 603.3b).
