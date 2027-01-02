//! The words of a play: a board, the answers given and what must be true, one a line.
//!
//! `=== title` opens a play. Before `do`: `players N`, `commander`, `teams MODE` (two even teams), `companion SEAT card`,
//! `seed N`, `at TURN SEAT Step`, `life SEAT N`, `poison SEAT N`, `know CARD` (a melded card), `stickers SEAT sheet; ...`,
//! `attractions SEAT card; ...` (every number but 1 lit up) and `bf|hand|lib|gy|cmd SEAT card; card*3; ...` (the
//! first card of `lib` is on top; `lib SEAT -` is empty). A permanent takes `!t` tapped, `!s` summoning sick, `!dN`
//! damage, `!pN` and `!mN` +1/+1 and -1/-1 counters, `!lN` loyalty, `!cN` charge counters, `!kKIND=N` counters of any
//! kind and `!aSEAT.PLACE` attached to that seat's permanent.
//!
//! After `do`, a name is a card's (in any case) with `@SEAT` for its controller, `~N` for the Nth of them and `zone:` for
//! another zone than the battlefield (`gy:`, `stack:`, `exile:`, `hand:`, `lib:`, `cmd:`); `pN` is the player in seat N.
//! `attack A>1; B>1 band A; B` declares a band and `attack A>1 enlist A with B` taps B, `name CARD` names a card, `ignore NAME` pays to ignore that permanent's
//! effect, `calloff NAME` to call off the delayed trigger that card set up `mv NAME N` is the mana value of an object and `companion` puts the companion into the hand. A face-down object is `?CARD` or `down:CARD`; `faceup`,
//! `foretell`, `plot` and `suspend CARD` are the special actions of those names. Targets follow ` > `, those of several specifications with
//! ` | ` between. `ask KIND [SEAT]` states who decides what, `asks WORDS` that the question says these words, `sources NAME; NAME` what the payment lets
//! the seat tap for mana, `barred NAME; mode N` what it
//! shows and does not let be chosen, `refuse LINE` that the engine does not take the line;
//! `resolve` passes until the top of the stack is gone. The lines between `round` and `end` are played again until a loop is
//! offered or the game ends, at most twelve times; `loop offered SEAT`, `loop draw` and `loop none` say what came of it,
//! `loop bounded` that the loop offered ends by itself, and `rounds N` runs an offered loop N more times.
//! `top VIEWER OWNER CARD` is what a seat sees on top of a library (`-` for nothing), `protector BATTLE SEAT` who
//! protects a battle, `remove NAME KIND=N; ...` takes the counters a cost removes from among permanents and `over SEAT|team N|draw|-` how the game ended.
//!
//! `byhand NAME for GG; NAME` lays the next payment out from those sources, each by the mana it makes, instead of leaving it to
//! the game; `byhand activate NAME` activates that mana ability from the payment first.
//!
//! A way to cast, a cost or a side that is the only one open is taken without a line; `opt` and `costs` answer the rest.
//!
//! A card is any of the corpus, of `cards.jsonl` or of the drafts of `mtg-cli` (`drafts/`, with `drafts/fixtures/`); a
//! card without a proved reading plays with its draft, as a player's read would run it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use mtg_cards::assemble::{Assembled, assemble};
use mtg_cards::card::Card;
use mtg_cards::compile::compile;
use mtg_cards::keyword::Keyword;
use mtg_cards::load::parse_json;
use mtg_cards::support::{PrintedCard, Support};
use mtg_cards::value::CounterKind;
use mtg_cards::{CardDefinition, builtin};
use mtg_core::attraction::Lights;
use mtg_core::card::{CardType, Subtype, Supertype};
use mtg_core::color::Color;
use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;
use mtg_core::teams::Teams;
use mtg_engine::characteristics::{Characteristics, characteristics, controller_of, has_supertype};
use mtg_engine::choose::{
    CardsChoice, CostsChoice, CountersChoice, DivideChoice, ModeChoice, NameChoice, NumberChoice,
    OptionChoice, OrderChoice, ReplacementChoice, ScryChoice, Target, TargetChoice, TriggersChoice,
    YesNoChoice,
};
use mtg_engine::combat::{AttackTarget, DamageTarget};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::keywords::has_keyword;
use mtg_engine::loops::LoopAnswer;
use mtg_engine::mana::{ManaSource, Payment};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameResult, GameState, PresetPermanent, replay};
use mtg_import::scryfall::cards;
use mtg_testkit::corpus::{fixture_dir, printed_card};
use mtg_testkit::{Driver, Scenario, ready};

type Outcome<T> = Result<T, String>;

/// How often the lines of a `round` are played at most.
const ROUNDS: u32 = 12;

/// The record of a card outside the corpus: one of `cards.jsonl`, or of the file `PLAY_CARDS` names for a play that is
/// not kept.
fn extra(name: &str) -> Outcome<String> {
    let kept = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/plays/cards.jsonl");
    let asked = std::env::var("PLAY_CARDS").ok().map(PathBuf::from);
    let key = format!("\"name\":{name:?}");
    for file in [Some(kept), asked].into_iter().flatten() {
        let text = std::fs::read_to_string(&file).map_err(|error| error.to_string())?;
        for line in text.lines().filter(|line| line.contains(&key)) {
            let record: serde_json::Value =
                serde_json::from_str(line).map_err(|error| error.to_string())?;
            if record["name"].as_str() == Some(name) {
                return Ok(line.to_owned());
            }
        }
    }
    Err(format!("no card {name:?}"))
}

/// The record of a card with a draft, from `mtg-cli`'s fixtures.
fn draft_fixture(name: &str) -> Option<String> {
    let file = format!("fixtures/{}.json", mtg_cards::load::slug(name));
    std::fs::read_to_string(drafts_dir().join(file)).ok()
}

fn drafts_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts")
}

/// The card's draft as a player's read would run it, if it has one; a line left to the table does not hold back its others.
fn draft(printed: &PrintedCard) -> Option<Outcome<Assembled>> {
    let file = format!("{}.json", mtg_cards::load::slug(&printed.name));
    let text = std::fs::read_to_string(drafts_dir().join(&file)).ok()?;
    Some(
        parse_json::<Card>(&file, &text)
            .map_err(|error| error.to_string())
            .map(|card| {
                let mut made = assemble(printed, Some(&card), &mtg_engine::caps());
                made.definition.read = true;
                if made.support.support == Support::Partial {
                    made.support.support = Support::Verified;
                }
                made
            }),
    )
}

/// The card with this full name, once per process: with its rules file as the server assembles it, as the compiler
/// reads it, or with its draft.
fn card(name: &str) -> Outcome<Arc<CardDefinition>> {
    static MADE: OnceLock<Mutex<BTreeMap<String, Arc<CardDefinition>>>> = OnceLock::new();
    let made = MADE.get_or_init(Mutex::default);
    if let Some(found) = made.lock().unwrap().get(name) {
        return Ok(Arc::clone(found));
    }
    let file = fixture_dir().join(format!("{}.json", mtg_cards::load::slug(name)));
    let text = std::fs::read_to_string(&file)
        .ok()
        .or_else(|| draft_fixture(name))
        .map_or_else(|| extra(name), Ok)?;
    let record = cards(format!("[{text}]").as_bytes())
        .next()
        .ok_or("no record")?
        .map_err(|error| error.to_string())?;
    let rules = builtin::library().map_err(ToString::to_string)?;
    let (printed, caps) = (printed_card(&record), mtg_engine::caps());
    let mut assembled = if rules.card(&printed.oracle_id).is_some() {
        rules.assemble(&printed, &caps)
    } else {
        assemble(&printed, compile(&printed).card.as_ref(), &caps)
    };
    if assembled.support.support != Support::Verified
        && let Some(read) = draft(&printed)
    {
        assembled = read?;
    }
    if assembled.support.support != Support::Verified {
        return Err(format!("{name:?} is {:?}", assembled.support.support));
    }
    let definition = Arc::new(assembled.definition);
    made.lock()
        .unwrap()
        .insert(name.to_owned(), Arc::clone(&definition));
    Ok(definition)
}

/// The sticker sheet with this name, from the sheets the card crate keeps.
fn sheet(name: &str) -> Outcome<Arc<CardDefinition>> {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cards/tests/fixtures/un34_sheets.jsonl");
    let text = std::fs::read_to_string(file).map_err(|error| error.to_string())?;
    let key = format!("\"name\":{name:?}");
    let line = text
        .lines()
        .find(|line| line.contains(&key))
        .ok_or_else(|| format!("no sheet {name:?}"))?;
    let record = cards(format!("[{line}]").as_bytes())
        .next()
        .ok_or("no record")?
        .map_err(|error| error.to_string())?;
    let compiled = compile(&printed_card(&record)).card.ok_or("no stickers")?;
    let abilities = compiled.faces.into_iter().flat_map(|face| face.abilities);
    Ok(Arc::new(abilities.fold(
        CardDefinition::new(name),
        CardDefinition::with_rules,
    )))
}

fn number<T: std::str::FromStr>(word: &str) -> Outcome<T> {
    word.trim()
        .parse()
        .map_err(|_| format!("{word:?} is not a number"))
}

fn step(word: &str) -> Outcome<Step> {
    Ok(match word {
        "Untap" => Step::Untap,
        "Upkeep" => Step::Upkeep,
        "Draw" => Step::Draw,
        "Main1" => Step::Main1,
        "Begin" => Step::BeginCombat,
        "Att" => Step::DeclareAttackers,
        "Blk" => Step::DeclareBlockers,
        "First" => Step::FirstStrikeDamage,
        "Dmg" => Step::CombatDamage,
        "EndC" => Step::EndCombat,
        "Main2" => Step::Main2,
        "End" => Step::End,
        "Clean" => Step::Cleanup,
        _ => return Err(format!("no step {word:?}")),
    })
}

/// A kind of counter by its name, `_` for a space in it.
fn counter(word: &str) -> CounterKind {
    serde_json::from_value(serde_json::Value::String(word.to_owned()))
        .unwrap_or_else(|_| CounterKind::Other(word.replace('_', " ")))
}

/// Adds `text` to `out`.
fn add(out: &mut String, text: &str) {
    out.push_str(text);
}

/// The cards of a list, `name*3` three times, each with its marks.
fn listed(text: &str) -> Vec<(String, Vec<String>)> {
    let mut all = Vec::new();
    for entry in text.split(';').map(str::trim) {
        if entry.is_empty() || entry == "-" {
            continue;
        }
        let mut parts = entry.split(" !").map(str::trim);
        let named = parts.next().unwrap_or_default();
        let marks: Vec<String> = parts.map(str::to_owned).collect();
        let (name, count) = match named.rsplit_once('*') {
            Some((name, count)) if count.parse::<usize>().is_ok() => {
                (name.trim(), count.parse().unwrap_or(1))
            }
            _ => (named, 1),
        };
        for _ in 0..count {
            all.push((name.to_owned(), marks.clone()));
        }
    }
    all
}

fn permanent(name: &str, marks: &[String]) -> Outcome<PresetPermanent> {
    let mut made = ready(card(name)?);
    for mark in marks {
        let (kind, rest) = mark.split_at(1);
        match kind {
            "t" if rest.is_empty() => made.tapped = true,
            "s" if rest.is_empty() => made.summoning_sick = true,
            "d" => made.damage = number(rest)?,
            "p" => made
                .counters
                .push((CounterKind::PlusOnePlusOne, number(rest)?)),
            "m" => made
                .counters
                .push((CounterKind::MinusOneMinusOne, number(rest)?)),
            "l" => made.counters.push((CounterKind::Loyalty, number(rest)?)),
            "c" => made.counters.push((CounterKind::Charge, number(rest)?)),
            "k" => {
                let (kind, count) = rest.split_once('=').ok_or("!kKIND=N")?;
                made.counters.push((counter(kind), number(count)?));
            }
            "a" => {
                let (seat, place) = rest.split_once('.').ok_or("!aSEAT.PLACE")?;
                made.attached_to = Some((number(seat)?, number(place)?));
            }
            _ => return Err(format!("no mark {mark:?}")),
        }
    }
    Ok(made)
}

fn board(lines: &[&str]) -> Outcome<Driver> {
    let seats = lines
        .iter()
        .find_map(|line| line.strip_prefix("players "))
        .map_or(Ok(2), number)?;
    let mut scenario = Scenario::new(seats);
    let mut known = Vec::new();
    for line in lines {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let (seat, text) = rest.split_once(' ').unwrap_or((rest, ""));
        let many = || {
            listed(text)
                .iter()
                .map(|(name, _)| card(name))
                .collect::<Outcome<Vec<_>>>()
        };
        scenario = match word {
            "players" => scenario,
            "know" => {
                known.push((rest.to_owned(), card(rest)?));
                scenario
            }
            "commander" => scenario.format(Arc::new(Commander)),
            "seed" => scenario.seed(number(rest)?),
            "teams" => {
                let mode = serde_json::from_value(serde_json::Value::String(rest.to_owned()))
                    .map_err(|error| error.to_string())?;
                let size = u32::try_from(seats / 2).map_err(|error| error.to_string())?;
                scenario.house_rules(HouseRules {
                    teams: Some(Teams::even(mode, 2, size)),
                    ..HouseRules::default()
                })
            }
            "companion" => scenario.companion(number(seat)?, card(text)?),
            "at" => {
                let mut words = rest.split(' ');
                let mut next = || words.next().ok_or("at TURN SEAT Step");
                scenario.at(number(next()?)?, number(next()?)?, step(next()?)?)
            }
            "life" => scenario.life(number(seat)?, number(text)?),
            "poison" => scenario.counters(number(seat)?, CounterKind::Poison, number(text)?),
            "bf" => scenario.battlefield(
                number(seat)?,
                listed(text)
                    .iter()
                    .map(|(name, marks)| permanent(name, marks))
                    .collect::<Outcome<Vec<_>>>()?,
            ),
            "hand" => scenario.hand(number(seat)?, many()?),
            "lib" => scenario.library(number(seat)?, many()?),
            "gy" => scenario.graveyard(number(seat)?, many()?),
            "stickers" => scenario.stickers(
                number(seat)?,
                listed(text)
                    .iter()
                    .map(|(name, _)| sheet(name))
                    .collect::<Outcome<Vec<_>>>()?,
            ),
            "attractions" => {
                let lights = Lights::of(2..=6);
                scenario.attractions(number(seat)?, many()?.into_iter().map(|c| (c, lights)))
            }
            "cmd" => scenario.commanders(number(seat)?, many()?),
            _ => return Err(format!("no board line {line:?}")),
        };
    }
    let setup = scenario.setup().map_err(|error| error.to_string())?;
    let engine = Engine::new(setup.with_conjurable(known)).map_err(|error| error.to_string())?;
    Driver::new(engine).map_err(|error| error.to_string())
}

/// A game with what it says.
struct Table {
    driver: Driver,
    told: bool,
    /// The events before the last line.
    before: usize,
    /// The sources the next payment is laid out with by hand (`byhand`).
    by_hand: Option<String>,
}

impl Table {
    fn state(&self) -> &GameState {
        self.driver.state()
    }

    fn name_of(&self, id: ObjectId) -> String {
        let Some(object) = self.state().object(id) else {
            return format!("#{}", id.0);
        };
        object.ability().map_or_else(
            || {
                let name = self.traits(id).map_or_else(
                    || object.card().name.clone(),
                    |c| c.name_for(&object.card().name),
                );
                if name.is_empty() && object.face_down().is_some() {
                    return format!("?{}", object.whole_card().name);
                }
                name
            },
            |_| format!("ability of {}", object.card().name),
        )
    }

    fn traits(&self, id: ObjectId) -> Option<Characteristics> {
        characteristics(self.state(), id)
    }

    /// The text with each object id as its name.
    fn named(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(at) = rest.find("ObjectId(") {
            let (head, tail) = rest.split_at(at);
            out.push_str(head);
            let tail = &tail["ObjectId(".len()..];
            let end = tail.find(')').unwrap_or(tail.len());
            match tail[..end].parse() {
                Ok(id) => add(&mut out, &format!("<{}#{id}>", self.name_of(ObjectId(id)))),
                Err(_) => out.push_str(&tail[..end]),
            }
            rest = tail.get(end + 1..).unwrap_or("");
        }
        out + rest
    }

    fn pending(&self) -> String {
        self.driver.engine().decision().map_or_else(
            || format!("nothing, result {:?}", self.state().result()),
            |d| {
                let what = if let DecisionKind::Priority(options) = &d.kind {
                    let names = |ids: &[ObjectId]| -> Vec<String> {
                        ids.iter().map(|id| self.name_of(*id)).collect()
                    };
                    format!(
                        "priority; castable {:?}; faces {:?}; abilities {:?}",
                        names(&options.castable),
                        options.faces.iter().map(|f| &f.name).collect::<Vec<_>>(),
                        options
                            .abilities
                            .iter()
                            .map(|a| format!("{}#{}", self.name_of(a.object), a.ability))
                            .collect::<Vec<_>>()
                    )
                } else {
                    self.named(&format!("{:?}", d.kind))
                        .chars()
                        .take(900)
                        .collect()
                };
                let turn = self.state().turn();
                format!(
                    "seat {} at {}.{:?}: {what}",
                    d.player.index(),
                    turn.number(),
                    turn.step()
                )
            },
        )
    }

    fn show(&self) -> String {
        let state = self.state();
        let mut out = String::new();
        for player in state.players() {
            let seat = player.id();
            add(
                &mut out,
                &format!(
                    "   p{} life {}{}",
                    seat.index(),
                    player.life(),
                    if player.is_in_game() { "" } else { " LEFT" }
                ),
            );
            for (kind, count) in player.counters() {
                add(&mut out, &format!(" {kind:?}={count}"));
            }
            out.push_str("\n     bf:");
            for &id in state.zone(Zone::Battlefield) {
                if controller_of(state, id) != Some(seat) {
                    continue;
                }
                let (Some(object), Some(c)) = (state.object(id), self.traits(id)) else {
                    continue;
                };
                add(&mut out, &format!(" {}#{}", self.name_of(id), id.0));
                if let (Some(power), Some(toughness)) = (c.power, c.toughness) {
                    add(&mut out, &format!(" {power}/{toughness}"));
                }
                if let Some(p) = object.permanent() {
                    if p.tapped() {
                        out.push_str(" T");
                    }
                    if p.damage() > 0 {
                        add(&mut out, &format!(" dmg{}", p.damage()));
                    }
                    for (kind, count) in p.counters() {
                        add(&mut out, &format!(" {kind:?}={count}"));
                    }
                    if let Some(host) = p.attached_to() {
                        add(&mut out, &format!(" on {}", self.name_of(host.id)));
                    }
                }
                out.push(';');
            }
            for (label, zone) in [
                ("hand", Zone::Hand(seat)),
                ("gy", Zone::Graveyard(seat)),
                ("cmd", Zone::Command(seat)),
            ] {
                let names: Vec<String> =
                    state.zone(zone).iter().map(|&i| self.name_of(i)).collect();
                if !names.is_empty() {
                    add(&mut out, &format!("\n     {label}: {}", names.join("; ")));
                }
            }
            out.push('\n');
        }
        for (label, zone) in [("exile", Zone::Exile), ("stack", Zone::Stack)] {
            let names: Vec<String> = state.zone(zone).iter().map(|&i| self.name_of(i)).collect();
            if !names.is_empty() {
                add(&mut out, &format!("   {label}: {}\n", names.join("; ")));
            }
        }
        out
    }

    /// The objects among `from` that the words name.
    fn matching(&self, from: &[ObjectId], words: &str) -> Vec<ObjectId> {
        let (words, nth) = match words.rsplit_once('~') {
            Some((name, nth)) if nth.parse::<usize>().is_ok() => (name, nth.parse::<usize>().ok()),
            _ => (words, None),
        };
        let (name, seat) = match words.rsplit_once('@') {
            Some((name, seat)) => (name, seat.parse::<usize>().ok()),
            None => (words, None),
        };
        let found = from.iter().copied().filter(|&id| {
            let printed = self
                .state()
                .object(id)
                .map(|o| (o.card().name.clone(), o.whole_card().name.clone()));
            let named = self.name_of(id).eq_ignore_ascii_case(name.trim())
                || printed.is_some_and(|(face, whole)| {
                    self.state()
                        .object(id)
                        .is_some_and(|o| o.ability().is_none())
                        && self
                            .state()
                            .object(id)
                            .is_some_and(|o| o.zone() != Zone::Battlefield)
                        && (face.eq_ignore_ascii_case(name.trim())
                            || whole.eq_ignore_ascii_case(name.trim()))
                });
            named
                && seat.is_none_or(|seat| {
                    let holder = controller_of(self.state(), id).or_else(|| {
                        self.state()
                            .object(id)
                            .map(mtg_engine::object::GameObject::controller)
                    });
                    holder == Some(PlayerId::from_index(seat))
                })
        });
        match nth {
            Some(nth) => found.skip(nth - 1).take(1).collect(),
            None => found.collect(),
        }
    }

    fn one(&self, from: &[ObjectId], words: &str) -> Outcome<ObjectId> {
        self.matching(from, words).first().copied().ok_or_else(|| {
            format!(
                "no {words:?} among {:?}",
                from.iter().map(|&i| self.name_of(i)).collect::<Vec<_>>()
            )
        })
    }

    /// The zone before a colon and the name after it; none for a name that has a colon of its own ("Circle of Protection:
    /// Red").
    fn zoned(&self, words: &str) -> Option<(Vec<ObjectId>, String)> {
        let seats: Vec<PlayerId> = self
            .state()
            .players()
            .iter()
            .map(mtg_engine::player::Player::id)
            .collect();
        let each = |zone: fn(PlayerId) -> Zone| {
            seats
                .iter()
                .flat_map(|&seat| self.state().zone(zone(seat)).to_vec())
                .collect::<Vec<_>>()
        };
        let (zone, name) = words.split_once(':')?;
        let ids = match zone {
            "gy" => each(Zone::Graveyard),
            "hand" => each(Zone::Hand),
            "lib" => each(Zone::Library),
            "cmd" => each(Zone::Command),
            "stack" => self.state().zone(Zone::Stack).to_vec(),
            "exile" => self.state().zone(Zone::Exile).to_vec(),
            // A face-down permanent has no name: `down:NAME` is the one of that card.
            "down" => {
                let battlefield = self.state().zone(Zone::Battlefield);
                let downs = battlefield
                    .iter()
                    .copied()
                    .filter(|&id| self.name_of(id).starts_with('?') && self.is_card(id, name));
                return Some((downs.collect(), format!("?{}", name.trim())));
            }
            _ => return None,
        };
        Some((ids, name.to_owned()))
    }

    /// Everything the words can name: the battlefield, or the zone before a colon.
    fn anywhere(&self, words: &str) -> (Vec<ObjectId>, String) {
        self.zoned(words).unwrap_or_else(|| {
            let field = self.state().zone(Zone::Battlefield).to_vec();
            (field, words.to_owned())
        })
    }

    fn find(&self, words: &str) -> Outcome<ObjectId> {
        let (from, name) = self.anywhere(words);
        self.one(&from, &name)
    }

    /// The first of `offered` the words name; `exile:` and the like before the name takes those of that zone alone.
    fn pick(&self, offered: &[ObjectId], words: &str) -> Outcome<ObjectId> {
        if let Some((from, name)) = self.zoned(words) {
            let zoned: Vec<ObjectId> = offered
                .iter()
                .copied()
                .filter(|i| from.contains(i))
                .collect();
            return self.one(&zoned, &name);
        }
        self.one(offered, words)
    }

    /// The face-down permanent among `offered` whose card has this name.
    fn turnable(&self, offered: &[ObjectId], name: &str) -> Outcome<ObjectId> {
        offered
            .iter()
            .copied()
            .find(|&id| self.is_card(id, name))
            .ok_or_else(|| format!("{name:?} is not offered to turn face up: {offered:?}"))
    }

    /// Whether the object is of the card with this name, whatever it is now.
    fn is_card(&self, id: ObjectId, name: &str) -> bool {
        self.state()
            .object(id)
            .is_some_and(|o| o.whole_card().name.eq_ignore_ascii_case(name.trim()))
    }

    fn target(&self, words: &str, legal: &[Target]) -> Outcome<Target> {
        let words = words.trim();
        if let Some(seat) = words.strip_prefix('p').and_then(|s| s.parse().ok()) {
            return Ok(Target::Player(PlayerId::from_index(seat)));
        }
        let ids: Vec<ObjectId> = legal
            .iter()
            .filter_map(|t| match t {
                Target::Object(object) => Some(object.id),
                Target::Player(_) => None,
            })
            .collect();
        let (from, name) = self.anywhere(words);
        let zoned: Vec<ObjectId> = from.iter().copied().filter(|i| ids.contains(i)).collect();
        let id = self
            .one(if zoned.is_empty() { &ids } else { &zoned }, &name)
            .map_err(|error| format!("target: {error}"))?;
        legal
            .iter()
            .copied()
            .find(|t| matches!(t, Target::Object(object) if object.id == id))
            .ok_or_else(|| "target".to_owned())
    }

    fn ids(&self, from: &[ObjectId], words: &str) -> Outcome<Vec<ObjectId>> {
        let mut left = from.to_vec();
        let mut found = Vec::new();
        for (name, _) in listed(words) {
            let id = self.pick(&left, &name)?;
            left.retain(|other| *other != id);
            found.push(id);
        }
        Ok(found)
    }

    fn kind(&self) -> Outcome<DecisionKind> {
        self.driver
            .decision()
            .map(|d| d.kind.clone())
            .map_err(|error| error.to_string())
    }

    /// Gives the answer, then takes the one way or cost that is open where the others cannot be chosen now.
    fn give(&mut self, answer: Answer) -> Outcome<()> {
        self.driver
            .answer(answer)
            .map_err(|error| error.to_string())?;
        if self.driver.decision().is_err() {
            return Ok(());
        }
        self.driver
            .take_what_is_open()
            .map_err(|error| error.to_string())
    }

    fn targets(&mut self, words: &str) -> Outcome<()> {
        for spec in words.split(" | ") {
            let DecisionKind::ChooseTargets(options) = self.kind()? else {
                return Err(format!("no targets are asked: {}", self.pending()));
            };
            let mut chosen = Vec::new();
            for word in spec.split(';').map(str::trim).filter(|w| *w != "-") {
                let left: Vec<Target> = options
                    .legal
                    .iter()
                    .copied()
                    .filter(|t| !chosen.contains(t))
                    .collect();
                chosen.push(self.target(word, &left)?);
            }
            self.give(Answer::ChooseTargets(TargetChoice::Targets(chosen)))?;
        }
        Ok(())
    }

    /// After a cast or an activation is begun: the targets given, then the payment; other questions wait for a line.
    /// Whether new targets of a copy are asked for, where choosing none keeps the ones it has.
    fn keeps_targets(&self) -> bool {
        matches!(self.kind(), Ok(DecisionKind::ChooseTargets(options)) if options.keeps)
    }

    fn announce(&mut self, targets: Option<&str>) -> Outcome<()> {
        if let Some(words) = targets {
            self.targets(words)?;
        }
        if matches!(self.kind(), Ok(DecisionKind::PayMana(_))) {
            self.pay()?;
        }
        Ok(())
    }

    /// Answers the payment: laid out by hand from the sources a `byhand` line named, else left to the game.
    fn pay(&mut self) -> Outcome<()> {
        let Some(words) = self.by_hand.take() else {
            return self.give(Answer::PayMana(PayChoice::Auto));
        };
        let options = self
            .driver
            .pay_options()
            .map_err(|e| e.to_string())?
            .clone();
        if let Some(name) = words.strip_prefix("activate ") {
            let ids: Vec<ObjectId> = options.announced.iter().map(|a| a.object).collect();
            let id = self.pick(&ids, name)?;
            let ability = options.announced.iter().find(|a| a.object == id);
            let ability = ability.ok_or("no mana ability to activate")?;
            return self.give(Answer::PayMana(PayChoice::Activate(*ability)));
        }
        let mut taps: Vec<ManaSource> = Vec::new();
        for word in words.split(';').map(str::trim) {
            let (name, made) = match word.rsplit_once(" for ") {
                Some((name, made)) => (name, Some(made)),
                None => (word, None),
            };
            let open: Vec<ManaSource> = options
                .sources
                .iter()
                .filter(|o| {
                    let ways: String = o.made().iter().map(|m| m.symbol().to_string()).collect();
                    made.is_none_or(|made| made == ways)
                })
                .filter(|o| o.repeat || !taps.iter().any(|tap| tap.object == o.source.object))
                .map(|o| o.source)
                .collect();
            let ids: Vec<ObjectId> = open.iter().map(|source| source.object).collect();
            let id = self.pick(&ids, name)?;
            taps.extend(open.into_iter().find(|source| source.object == id));
        }
        self.give(Answer::PayMana(PayChoice::Manual(Payment {
            taps,
            ..Payment::default()
        })))
    }

    fn priority(&mut self, action: PriorityAction) -> Outcome<()> {
        self.give(Answer::Priority(action))
    }

    /// Passes until the stack is empty or something else is asked than priority, an order of triggers or of replacement
    /// effects (the first is taken): `order` and `replace` choose them.
    fn settle(&mut self) -> Outcome<()> {
        for _ in 0..200 {
            match self.kind() {
                Ok(DecisionKind::Priority(_)) if !self.state().stack().is_empty() => {
                    self.priority(PriorityAction::Pass)?;
                }
                Ok(DecisionKind::ChooseReplacement(_)) => {
                    self.give(Answer::ChooseReplacement(ReplacementChoice(0)))?;
                }
                Ok(DecisionKind::OrderTriggers(options)) => {
                    let order = (0..options.triggers.len()).collect();
                    self.give(Answer::OrderTriggers(TriggersChoice(order)))?;
                }
                _ => return Ok(()),
            }
        }
        Err("the stack does not empty".to_owned())
    }

    /// Passes until the top object of the stack is gone or something else is asked than priority.
    fn resolve_top(&mut self) -> Outcome<()> {
        let top = self.state().zone(Zone::Stack).last().copied();
        for _ in 0..200 {
            let still = top.is_some_and(|id| self.state().zone(Zone::Stack).contains(&id));
            if !still || !matches!(self.kind(), Ok(DecisionKind::Priority(_))) {
                return Ok(());
            }
            self.priority(PriorityAction::Pass)?;
        }
        Err("the top of the stack does not resolve".to_owned())
    }

    /// Passes (and declares no attack and no block) until the step; another question stops it.
    fn until(&mut self, words: &str) -> Outcome<()> {
        let (turn, name) = match words.split_once('.') {
            Some((turn, name)) => (Some(number::<u32>(turn)?), name),
            None => (None, words),
        };
        let wanted = step(name)?;
        for at in 0..400 {
            let now = self.state().turn();
            let there = now.step() == wanted && turn.is_none_or(|t| t == now.number());
            if there && (at > 0 || turn.is_some()) {
                return Ok(());
            }
            let answer = match self.kind()? {
                DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
                DecisionKind::DeclareAttackers(options) => {
                    Answer::DeclareAttackers(options.legal_attack())
                }
                DecisionKind::DeclareBlockers(options) => {
                    Answer::DeclareBlockers(options.legal_blocks())
                }
                DecisionKind::Discard(options) => {
                    Answer::Discard(options.hand.iter().copied().take(options.count).collect())
                }
                // A loop may be offered on the way.
                DecisionKind::Loop(_) => return Ok(()),
                _ => return Err(format!("on the way to {words}: {}", self.pending())),
            };
            self.give(answer)?;
        }
        Err(format!("{words} never comes"))
    }

    fn attack(&mut self, words: &str) -> Outcome<()> {
        let DecisionKind::DeclareAttackers(options) = self.kind()? else {
            return Err(format!("no attack is asked: {}", self.pending()));
        };
        // "A; B>2 band A; B; C": at most one band a declaration.
        let (words, banded) = words.split_once(" band ").unwrap_or((words, "-"));
        let (words, exerted) = words.split_once(" exert ").unwrap_or((words, "-"));
        // "A>1; B>2 enlist A with C": the attacker that enlists and the creature it taps.
        let (words, enlisting) = words.split_once(" enlist ").unwrap_or((words, "-"));
        let mut left: Vec<ObjectId> = options.attackers.iter().map(|a| a.object).collect();
        let mut chosen = Vec::new();
        for pair in words.split(';').map(str::trim).filter(|w| *w != "-") {
            let (name, at) = pair.rsplit_once('>').ok_or("attack NAME>SEAT")?;
            let id = self.one(&left, name.trim())?;
            left.retain(|other| *other != id);
            let at = at.trim();
            let target = match at.parse::<usize>() {
                Ok(seat) => AttackTarget::Player(PlayerId::from_index(seat)),
                Err(_) => AttackTarget::Planeswalker(self.find(at)?),
            };
            chosen.push((id, target));
        }
        let among: Vec<ObjectId> = chosen.iter().map(|(id, _)| *id).collect();
        let exert = self.ids(&among, exerted)?;
        let band = self.ids(&among, banded)?;
        let mut enlisted = Vec::new();
        for pair in enlisting.split(';').map(str::trim).filter(|w| *w != "-") {
            let (name, taps) = pair.split_once(" with ").ok_or("enlist NAME with NAME")?;
            enlisted.push((self.one(&among, name.trim())?, self.find(taps.trim())?));
        }
        self.give(
            if exert.is_empty() && band.is_empty() && enlisted.is_empty() {
                Answer::DeclareAttackers(chosen)
            } else {
                Answer::DeclareExerting {
                    attackers: chosen,
                    exert,
                    bands: if band.is_empty() {
                        Vec::new()
                    } else {
                        vec![band]
                    },
                    r114_enlist: enlisted,
                }
            },
        )
    }

    fn block(&mut self, words: &str) -> Outcome<()> {
        let DecisionKind::DeclareBlockers(options) = self.kind()? else {
            return Err(format!("no block is asked: {}", self.pending()));
        };
        let mut chosen: Vec<(ObjectId, ObjectId)> = Vec::new();
        for pair in words.split(';').map(str::trim).filter(|w| *w != "-") {
            let (name, attacker) = pair.rsplit_once('>').ok_or("block NAME>ATTACKER")?;
            let free: Vec<ObjectId> = options
                .blockers
                .iter()
                .filter(|b| chosen.iter().filter(|(c, _)| *c == b.object).count() <= b.extra)
                .map(|b| b.object)
                .collect();
            let id = self.one(&free, name.trim())?;
            let can = options
                .blockers
                .iter()
                .find(|b| b.object == id)
                .map_or_default(|b| b.can_block.clone());
            chosen.push((id, self.one(&can, attacker.trim())?));
        }
        self.give(Answer::DeclareBlockers(chosen))
    }

    /// `name=n; name=n` as names and numbers.
    fn shares(words: &str) -> Outcome<Vec<(&str, u32)>> {
        words
            .split(';')
            .map(|pair| {
                let (name, amount) = pair.rsplit_once('=').ok_or("NAME=N")?;
                Ok((name.trim(), number(amount)?))
            })
            .collect()
    }

    #[allow(clippy::too_many_lines)]
    fn act(&mut self, line: &str) -> Outcome<()> {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let (name, targets) = match rest.split_once(" > ") {
            Some((name, targets)) => (name.trim(), Some(targets.trim())),
            None => (rest, None),
        };
        let options = match self.kind() {
            Ok(DecisionKind::Priority(options)) => Some(options),
            _ => None,
        };
        let holding = || options.clone().ok_or("no priority");
        match word {
            "show" => println!("{}", self.show()),
            "ways" => {
                for way in holding()?.mana_abilities {
                    println!("     . {}", self.named(&format!("{way:?}")));
                }
            }
            "events" => {
                let events = self.driver.engine().events();
                for event in &events[number::<usize>(rest).unwrap_or(0).min(events.len())..] {
                    println!("     . {}", self.named(&format!("{event:?}")));
                }
            }
            "pass" => self.priority(PriorityAction::Pass)?,
            "settle" => self.settle()?,
            "resolve" => self.resolve_top()?,
            "until" => self.until(rest)?,
            "attack" => self.attack(rest)?,
            "block" => self.block(rest)?,
            "concede" => {
                self.driver
                    .concede(PlayerId::from_index(number(rest)?))
                    .map_err(|error| error.to_string())?;
            }
            "land" => {
                // The land face of a double-faced card goes by its own name.
                let options = holding()?;
                let face = options
                    .faces
                    .iter()
                    .find(|face| face.land && face.name.eq_ignore_ascii_case(name));
                let action = match face {
                    Some(face) => PriorityAction::PlayLandFace(face.card, face.face),
                    None => PriorityAction::PlayLand(self.pick(&options.playable_lands, name)?),
                };
                self.priority(action)?;
            }
            "cast" => {
                // The spell of a prepared permanent goes by its own name.
                let options = holding()?;
                let prepared = options
                    .faces
                    .iter()
                    .find(|face| face.prepared && face.name.eq_ignore_ascii_case(name));
                // So does the spell on the back of a double-faced card: the card is cast, then the face chosen.
                let back = options.faces.iter().find(|face| {
                    !face.land
                        && !face.prepared
                        && face.face != 0
                        && !face.name.contains(" // ")
                        && face.name.eq_ignore_ascii_case(name)
                });
                let action = match (prepared, back) {
                    (Some(face), _) => PriorityAction::CastPrepared(face.card),
                    (None, Some(face)) => PriorityAction::CastSpell(face.card),
                    (None, None) => PriorityAction::CastSpell(self.pick(&options.castable, name)?),
                };
                let back = back.map(|face| face.name.clone());
                self.priority(action)?;
                if let (Some(back), Ok(DecisionKind::ChooseOption(asked))) = (back, self.kind()) {
                    let at = asked
                        .options
                        .iter()
                        .position(|option| format!("{option:?}").contains(&back))
                        .ok_or("the face is not offered")?;
                    self.give(Answer::ChooseOption(OptionChoice(at)))?;
                }
                self.announce(targets)?;
            }
            "act" => {
                // `##N`: the Nth ability offered of the object, for a printed one and one of a keyword with one number.
                let (name, nth) = match name.rsplit_once("##") {
                    Some((name, nth)) => (name, number::<usize>(nth)?),
                    None => (name, 0),
                };
                let (name, ability) = match name.rsplit_once('#') {
                    Some((name, at)) => (name, Some(number::<usize>(at)?)),
                    None => (name, None),
                };
                let offered: Vec<_> = holding()?
                    .abilities
                    .iter()
                    .filter(|a| ability.is_none_or(|at| at == a.ability))
                    .copied()
                    .collect();
                let ids: Vec<ObjectId> = offered.iter().map(|a| a.object).collect();
                let id = self.pick(&ids, name)?;
                let ability = offered
                    .into_iter()
                    .filter(|a| a.object == id)
                    .nth(nth)
                    .ok_or("no ability")?;
                self.priority(PriorityAction::Activate(ability))?;
                self.announce(targets)?;
            }
            // `mana NAME`, `mana NAME for G` by the first type it makes, `mana NAME#N` the Nth way of the ones it has.
            "mana" => {
                let (name, nth) = match name.rsplit_once('#') {
                    Some((name, at)) => (name, number::<usize>(at)?),
                    None => (name, 0),
                };
                let (name, color) = match name.rsplit_once(" for ") {
                    Some((name, color)) => (name, Some(color)),
                    None => (name, None),
                };
                let sources: Vec<_> = holding()?
                    .mana_abilities
                    .iter()
                    .filter(|m| color.is_none_or(|color| m.produces.symbol().to_string() == *color))
                    .map(|m| m.source)
                    .collect();
                let ids: Vec<ObjectId> = sources.iter().map(|s| s.object).collect();
                let id = self.one(&ids, name)?;
                let source = sources
                    .into_iter()
                    .filter(|s| s.object == id)
                    .nth(nth)
                    .ok_or("no source")?;
                self.priority(PriorityAction::ActivateMana(source))?;
            }
            // `calloff NAME`: the player pays to call off the delayed trigger that card set up, or to end its effect.
            "calloff" => {
                let offered = &holding()?.endable;
                let ids: Vec<ObjectId> = offered.iter().map(|offer| offer.object).collect();
                let id = self.one(&ids, name)?;
                let effect = offered.iter().find(|offer| offer.object == id);
                let effect = effect.ok_or("nothing to pay for")?.effect;
                self.priority(PriorityAction::EndEffect(effect))?;
                self.announce(None)?;
            }
            // `ignore NAME`: the player pays to ignore that permanent's effect.
            "ignore" => {
                let offered: Vec<ObjectId> = holding()?
                    .ignorable
                    .iter()
                    .map(|paid| paid.object)
                    .collect();
                let id = self.one(&offered, name)?;
                self.priority(PriorityAction::IgnoreEffect(id))?;
                self.announce(targets)?;
            }
            "companion" => self.priority(PriorityAction::BringCompanion)?,
            "faceup" => {
                let offered = holding()?.turnable;
                let id = if name.starts_with('?') {
                    self.pick(&offered, name)?
                } else {
                    self.turnable(&offered, name)?
                };
                self.priority(PriorityAction::TurnFaceUp(id))?;
                self.announce(targets)?;
            }
            "foretell" => {
                let id = self.pick(&holding()?.foretellable, name)?;
                self.priority(PriorityAction::Foretell(id))?;
                self.announce(None)?;
            }
            "plot" => {
                let id = self.pick(&holding()?.plottable, name)?;
                self.priority(PriorityAction::Plot(id))?;
                self.announce(None)?;
            }
            "suspend" => {
                let id = self.pick(&holding()?.suspendable, name)?;
                self.priority(PriorityAction::Suspend(id))?;
                self.announce(None)?;
            }
            "unlock" => {
                let door = holding()?
                    .unlockable
                    .iter()
                    .find(|door| door.name.eq_ignore_ascii_case(name))
                    .cloned()
                    .ok_or("no such door")?;
                self.priority(PriorityAction::UnlockDoor(door.card, door.face))?;
                self.announce(targets)?;
            }
            "pay" => self.pay()?,
            "byhand" => self.by_hand = Some(rest.to_owned()),
            "undo" => self.give(Answer::Undo)?,
            "target" => {
                self.targets(rest)?;
                self.announce(None)?;
            }
            // About new targets for a copy: y leaves the question to the `target` line after it, n keeps the targets.
            "y" | "n" if self.keeps_targets() => {
                if word == "n" {
                    self.give(Answer::ChooseTargets(TargetChoice::Targets(Vec::new())))?;
                    self.announce(None)?;
                }
            }
            "y" | "n" => {
                self.give(Answer::YesNo(YesNoChoice(word == "y")))?;
                self.announce(None)?;
            }
            "num" => {
                self.give(Answer::ChooseNumber(NumberChoice::Number(number(rest)?)))?;
                self.announce(None)?;
            }
            // `name NAME`: the card name a permanent asks for.
            "name" => {
                self.give(Answer::ChooseName(NameChoice(rest.to_owned())))?;
                self.announce(None)?;
            }
            "opt" => {
                let DecisionKind::ChooseOption(options) = self.kind()? else {
                    return Err(format!("no option is asked: {}", self.pending()));
                };
                let at = match rest.parse() {
                    Ok(at) => at,
                    Err(_) => options
                        .options
                        .iter()
                        .position(|o| self.named(&format!("{o:?}")).contains(rest))
                        .ok_or_else(|| format!("no option {rest:?}: {}", self.pending()))?,
                };
                self.give(Answer::ChooseOption(OptionChoice(at)))?;
                self.announce(None)?;
            }
            "mode" | "costs" => {
                let picks = rest
                    .split(',')
                    .filter(|w| !w.trim().is_empty() && w.trim() != "-")
                    .map(number)
                    .collect::<Outcome<Vec<usize>>>()?;
                self.give(if word == "mode" {
                    Answer::ChooseMode(ModeChoice::Modes(picks))
                } else {
                    Answer::ChooseCosts(CostsChoice::Costs(picks))
                })?;
                self.announce(None)?;
            }
            "cards" => {
                let answer = match self.kind()? {
                    DecisionKind::ChooseCards(options) => {
                        Answer::ChooseCards(CardsChoice(self.ids(&options.from, rest)?))
                    }
                    DecisionKind::Discard(options) => {
                        Answer::Discard(self.ids(&options.hand, rest)?)
                    }
                    DecisionKind::OrderCards(options) => {
                        Answer::OrderCards(OrderChoice(self.ids(&options.cards, rest)?))
                    }
                    _ => return Err(format!("no cards are asked: {}", self.pending())),
                };
                self.give(answer)?;
                self.announce(None)?;
            }
            "scry" => {
                let DecisionKind::Scry(options) = self.kind()? else {
                    return Err(format!("no scry is asked: {}", self.pending()));
                };
                // The cards named go to the bottom (or the graveyard); the others stay.
                let bottom = self.ids(&options.cards, rest)?;
                let top = options
                    .cards
                    .iter()
                    .copied()
                    .filter(|id| !bottom.contains(id))
                    .collect();
                self.give(Answer::Scry(ScryChoice { top, bottom }))?;
            }
            "divide" => {
                let DecisionKind::DivideAmount(options) = self.kind()? else {
                    return Err(format!("no division is asked: {}", self.pending()));
                };
                let mut division = Table::shares(rest)?
                    .into_iter()
                    .map(|(name, amount)| Ok((self.target(name, &options.among)?, amount)))
                    .collect::<Outcome<Vec<_>>>()?;
                // Tokens that enter attacking leave out whom none of them attacks.
                if options.aimed.is_some() {
                    let free =
                        |target: &&Target| !division.iter().any(|(named, _)| named == *target);
                    let none: Vec<_> = options.among.iter().filter(free).map(|t| (*t, 0)).collect();
                    division.extend(none);
                }
                self.give(Answer::DivideAmount(DivideChoice::Division(division)))?;
                self.announce(None)?;
            }
            "remove" => {
                let DecisionKind::RemoveCounters(options) = self.kind()? else {
                    return Err(format!("no counters are asked: {}", self.pending()));
                };
                let mut removed = vec![0; options.from.len()];
                for part in rest.split(';').map(str::trim) {
                    let (line, count) = part.rsplit_once('=').ok_or("a counter needs =N")?;
                    let (name, kind) = line.rsplit_once(' ').ok_or("a counter needs a kind")?;
                    let holder = self.find(name)?;
                    let at = options
                        .from
                        .iter()
                        .position(|held| held.on == holder && held.counter == counter(kind))
                        .ok_or_else(|| format!("no counter {line:?}: {}", self.pending()))?;
                    removed[at] = number(count)?;
                }
                self.give(Answer::RemoveCounters(CountersChoice::Removed(removed)))?;
                self.announce(None)?;
            }
            "damage" => {
                let DecisionKind::AssignDamage(options) = self.kind()? else {
                    return Err(format!("no assignment is asked: {}", self.pending()));
                };
                let mut shares: Vec<(ObjectId, u32)> = Vec::new();
                // Nothing after the word leaves the blockers out (a creature that assigns as though unblocked).
                let named = if rest.is_empty() {
                    Vec::new()
                } else {
                    Table::shares(rest)?
                };
                for (name, amount) in named {
                    let free: Vec<ObjectId> = options
                        .blockers
                        .iter()
                        .copied()
                        .filter(|b| !shares.iter().any(|(id, _)| id == b))
                        .collect();
                    shares.push((self.one(&free, name)?, amount));
                }
                self.give(Answer::AssignDamage(shares))?;
            }
            "order" => {
                let DecisionKind::OrderTriggers(options) = self.kind()? else {
                    return Err(format!("no order is asked: {}", self.pending()));
                };
                let order = if rest.is_empty() {
                    (0..options.triggers.len()).collect()
                } else {
                    rest.split(',')
                        .map(number)
                        .collect::<Outcome<Vec<usize>>>()?
                };
                self.give(Answer::OrderTriggers(TriggersChoice(order)))?;
            }
            "rounds" => self.give(Answer::Loop(LoopAnswer::Repeat(number(rest)?)))?,
            "replace" => {
                self.give(Answer::ChooseReplacement(ReplacementChoice(number(rest)?)))?;
            }
            "refuse" => {
                let mark = self.driver.engine().events().len();
                if self.act(rest).is_ok() {
                    return Err(format!("the engine took {rest:?}"));
                }
                if self.driver.engine().events().len() != mark {
                    return Err(format!("the refused {rest:?} left events"));
                }
            }
            _ => self.expect(word, rest)?,
        }
        Ok(())
    }

    fn holds(got: &str, wanted: &str, of: &str) -> Outcome<()> {
        if got == wanted {
            Ok(())
        } else {
            Err(format!("{of}: {got}, not {wanted}"))
        }
    }

    /// The options of the question open now, as the wire carries them.
    fn asked(&self) -> Outcome<serde_json::Value> {
        let kind = serde_json::to_value(self.kind()?).map_err(|error| error.to_string())?;
        Ok(match kind {
            serde_json::Value::Object(named) => named.into_values().next().unwrap_or_default(),
            other => other,
        })
    }

    /// The lines that state what is true.
    #[allow(clippy::too_many_lines)]
    fn expect(&mut self, word: &str, rest: &str) -> Outcome<()> {
        let state = self.state();
        let first = rest.split(' ').next().unwrap_or_default();
        let after = rest[first.len()..].trim();
        let seat = || number::<usize>(first).map(PlayerId::from_index);
        let split = || {
            rest.rsplit_once(' ')
                .ok_or_else(|| format!("{word} NAME VALUE"))
        };
        match word {
            "life" => {
                let player = state.player(seat()?).ok_or("no such seat")?;
                Table::holds(&player.life().to_string(), after, rest)
            }
            "speed" => Table::holds(&state.speed(seat()?).to_string(), after, rest),
            // `counters SEAT kind n`: a player's counters.
            "counters" => {
                let player = state.player(seat()?).ok_or("no such seat")?;
                let (kind, count) = after.rsplit_once(' ').ok_or("counters SEAT KIND N")?;
                let got = player.counters_of(&counter(kind)).to_string();
                Table::holds(&got, count, rest)
            }
            "left" | "alive" => {
                let alive = state.is_alive(seat()?);
                Table::holds(&alive.to_string(), &(word == "alive").to_string(), rest)
            }
            // `fell SEAT how by amount card`, no card for several: what brought the player down; `fell SEAT -` for no more
            // than the reason.
            "fell" => {
                let got = state.fall(seat()?).map_or_else(
                    || "-".to_owned(),
                    |fall| {
                        let card = fall.card.as_deref().unwrap_or_default();
                        let said =
                            format!("{:?} {} {} {card}", fall.how, fall.by.index(), fall.amount);
                        said.trim_end().to_owned()
                    },
                );
                Table::holds(&got, after, rest)
            }
            // `top VIEWER OWNER NAME`: the card the viewer sees on top of the owner's library, `-` for none.
            "top" => {
                let (owner, wanted) = after.split_once(' ').ok_or("top VIEWER OWNER NAME")?;
                let (viewer, owner) = (seat()?, PlayerId::from_index(number(owner)?));
                let top = state.zone(Zone::Library(owner)).last();
                let shown = top.filter(|&&id| state.is_shown_to(viewer, id));
                let got = shown.map_or_else(|| "-".to_owned(), |&id| self.name_of(id));
                Table::holds(&got, wanted, rest)
            }
            // `protector NAME SEAT`: who protects the battle, `-` for nobody.
            "protector" => {
                let (name, wanted) = split()?;
                let who = mtg_engine::battle::protector(state, self.find(name)?);
                let got = who.map_or_else(|| "-".to_owned(), |who| who.index().to_string());
                Table::holds(&got, wanted, rest)
            }
            // `over SEAT` won, `over team N` did, `over draw`, or `over -` while the game goes on.
            "over" => {
                let got = match state.result() {
                    None => "-".to_owned(),
                    Some(GameResult::Draw) => "draw".to_owned(),
                    Some(GameResult::Winner(who)) => who.index().to_string(),
                    Some(GameResult::Team(team)) => format!("team {team}"),
                };
                Table::holds(&got, rest, "over")
            }
            // `count SEAT name n`: how many the seat controls.
            "count" => {
                let (name, count) = after.rsplit_once(' ').ok_or("count SEAT NAME N")?;
                let got = self
                    .matching(state.zone(Zone::Battlefield), &format!("{name}@{first}"))
                    .len();
                Table::holds(&got.to_string(), count, rest)
            }
            // `zone gy SEAT a; b`: exactly these, in any order; `zone exile a; b`.
            "zone" => {
                let (ids, words) = match first {
                    "exile" => (state.zone(Zone::Exile).to_vec(), after),
                    "stack" => (state.zone(Zone::Stack).to_vec(), after),
                    _ => {
                        let (seat, words) = after.split_once(' ').ok_or("zone gy SEAT NAMES")?;
                        let seat = PlayerId::from_index(number(seat)?);
                        let zone = match first {
                            "gy" => Zone::Graveyard(seat),
                            "hand" => Zone::Hand(seat),
                            "lib" => Zone::Library(seat),
                            "cmd" => Zone::Command(seat),
                            _ => return Err(format!("no zone {first:?}")),
                        };
                        (state.zone(zone).to_vec(), words)
                    }
                };
                let mut got: Vec<String> = ids.iter().map(|&id| self.name_of(id)).collect();
                let mut wanted: Vec<String> = listed(words).into_iter().map(|(n, _)| n).collect();
                got.sort();
                wanted.sort();
                Table::holds(&got.join("; "), &wanted.join("; "), rest)
            }
            // `size hand SEAT n`: how many cards; `size exile n`.
            "size" if first == "exile" => {
                Table::holds(&state.zone(Zone::Exile).len().to_string(), after, rest)
            }
            "size" => {
                let (seat, count) = after.split_once(' ').ok_or("size hand SEAT N")?;
                let seat = PlayerId::from_index(number(seat)?);
                let zone = match first {
                    "gy" => Zone::Graveyard(seat),
                    "hand" => Zone::Hand(seat),
                    "lib" => Zone::Library(seat),
                    _ => return Err(format!("no zone {first:?}")),
                };
                Table::holds(&state.zone(zone).len().to_string(), count, rest)
            }
            "pt" => {
                let (name, wanted) = split()?;
                let id = self.find(name)?;
                let c = self.traits(id).ok_or("no characteristics")?;
                let show = |n: Option<i32>| n.map_or("-".to_owned(), |n| n.to_string());
                Table::holds(
                    &format!("{}/{}", show(c.power), show(c.toughness)),
                    wanted,
                    rest,
                )
            }
            // `mv NAME n`: the mana value of an object.
            "mv" => {
                let (name, wanted) = split()?;
                let id = self.find(name)?;
                let got = state.object(id).ok_or("no such object")?.mana_value();
                Table::holds(&got.to_string(), wanted, rest)
            }
            // `on NAME kind n`: counters on a permanent.
            "on" => {
                let (name, count) = split()?;
                let (name, kind) = name.rsplit_once(' ').ok_or("on NAME KIND N")?;
                let id = self.find(name)?;
                let kind = counter(kind);
                let got = state.object(id).map_or(0, |o| {
                    o.permanent()
                        .map_or_else(|| o.card_counters_of(&kind), |p| p.counters_of(&kind))
                });
                Table::holds(&got.to_string(), count, rest)
            }
            "damaged" => {
                let (name, wanted) = split()?;
                let id = self.find(name)?;
                let got = state
                    .object(id)
                    .and_then(|o| o.permanent())
                    .map_or(0, mtg_engine::object::PermanentState::damage);
                Table::holds(&got.to_string(), wanted, rest)
            }
            "tapped" | "untapped" => {
                let id = self.find(rest)?;
                let tapped = state
                    .object(id)
                    .and_then(|o| o.permanent())
                    .is_some_and(mtg_engine::object::PermanentState::tapped);
                Table::holds(&tapped.to_string(), &(word == "tapped").to_string(), rest)
            }
            // `types NAME word`, `untyped NAME word`: the types, subtypes, colors and abilities read by debug text.
            "is" | "isnt" => {
                let (name, wanted) = split()?;
                let id = self.find(name)?;
                let c = self.traits(id).ok_or("no characteristics")?;
                // A card type, a color, a supertype, a keyword without a number or cost, else a subtype.
                let named = serde_json::Value::String(wanted.to_owned());
                let has = if let Ok(ty) = serde_json::from_value::<CardType>(named.clone()) {
                    c.types.contains(ty)
                } else if let Ok(color) = serde_json::from_value::<Color>(named.clone()) {
                    c.colors.contains(color)
                } else if let Ok(supertype) = serde_json::from_value::<Supertype>(named.clone()) {
                    has_supertype(state, id, supertype)
                } else if let Ok(keyword) = serde_json::from_value::<Keyword>(named) {
                    has_keyword(state, id, &keyword)
                } else {
                    let printed = state.object(id).ok_or("no such object")?;
                    c.has_subtype(&printed.card().subtypes, &Subtype(wanted.to_owned()))
                };
                Table::holds(&has.to_string(), &(word == "is").to_string(), rest)
            }
            "attached" => {
                let (name, host) = rest.split_once(" to ").ok_or("attached NAME to HOST")?;
                let id = self.find(name)?;
                let got = state
                    .object(id)
                    .and_then(|o| o.permanent())
                    .and_then(mtg_engine::object::PermanentState::attached_to)
                    .map_or("nothing".to_owned(), |h| self.name_of(h.id));
                Table::holds(&got.to_lowercase(), &host.to_lowercase(), rest)
            }
            // `attacking NAME SEAT|NAME|no`: what it attacks.
            "attacking" => {
                let (name, wanted) = rest.split_once('>').ok_or("attacking NAME>SEAT")?;
                let id = self.find(name.trim())?;
                let got = state
                    .combat()
                    .attackers()
                    .iter()
                    .find(|a| a.object() == id)
                    .map_or("no".to_owned(), |a| match a.target() {
                        AttackTarget::Player(seat) => seat.index().to_string(),
                        AttackTarget::Planeswalker(id) => self.name_of(id),
                    });
                Table::holds(&got, wanted.trim(), rest)
            }
            "loop" => {
                let offered = self.driver.decision().ok().and_then(|d| match &d.kind {
                    DecisionKind::Loop(options) => Some((d.player.index(), options.bounded)),
                    _ => None,
                });
                let got = match (offered, state.loop_draw()) {
                    (Some((_, true)), _) if rest == "bounded" => "bounded".to_owned(),
                    (Some((seat, _)), _) => format!("offered {seat}"),
                    (None, Some(_)) => "draw".to_owned(),
                    (None, None) => "none".to_owned(),
                };
                Table::holds(&got, rest, "what came of the rounds")
            }
            "ask" => {
                let d = self.driver.decision().map_err(|error| error.to_string())?;
                let got = format!("{} {}", d.kind.name(), d.player.index());
                let wanted = if after.is_empty() {
                    format!("{first} {}", d.player.index())
                } else {
                    rest.to_owned()
                };
                Table::holds(&got, &wanted, &self.pending())
            }
            // `asks WORDS`: the question open now says these words.
            "asks" => {
                let text = self.asked()?.to_string();
                if text.contains(rest) {
                    Ok(())
                } else {
                    Err(format!("{rest:?} is not in {text}"))
                }
            }
            // `barred NAME; mode N`: what the question open now shows and does not let be chosen; `-` for nothing.
            "barred" => {
                let asked = self.asked()?;
                let mut got = Vec::new();
                for one in asked["barred"].as_array().into_iter().flatten() {
                    if let Some(id) = one["target"]["Object"]["id"].as_u64() {
                        got.push(
                            state
                                .object(ObjectId(id))
                                .map_or_default(|o| o.card().name.clone()),
                        );
                    } else if let Some(seat) = one["target"]["Player"].as_u64() {
                        got.push(format!("p{seat}"));
                    } else {
                        got.push(format!("mode {}", one["index"]));
                    }
                }
                let got = if got.is_empty() {
                    "-".to_owned()
                } else {
                    got.join("; ")
                };
                Table::holds(&got, rest, "barred")
            }
            // `sources NAME; NAME`: the names of what the payment open now lets the seat tap for mana, each once.
            "sources" => {
                let asked = self.asked()?;
                let mut got: Vec<String> = Vec::new();
                for one in asked["sources"].as_array().ok_or("no payment is open")? {
                    let id = one["source"]["object"]
                        .as_u64()
                        .ok_or("a source has no object")?;
                    let name = state
                        .object(ObjectId(id))
                        .map_or_default(|o| o.card().name.clone());
                    if !got.contains(&name) {
                        got.push(name);
                    }
                }
                Table::holds(&got.join("; "), rest, "sources")
            }
            // `pool SEAT RGC`: the mana in the pool by letter, restricted mana with it, in the order WUBRGC; `-` for none.
            "pool" => {
                let pool = state.player(seat()?).ok_or("no such seat")?.mana();
                let mut held: Vec<ManaType> = pool.restricted().iter().map(|r| r.mana).collect();
                for kind in ManaType::ALL {
                    held.extend((0..pool.get(kind)).map(|_| kind));
                }
                held.sort_by_key(|kind| kind.index());
                let got: String = held.iter().map(|kind| kind.symbol()).collect();
                Table::holds(if got.is_empty() { "-" } else { &got }, after, rest)
            }
            // `taps SEAT n`: how many lands the seat controls are tapped, which is what a cost took.
            "taps" => {
                let who = seat()?;
                let got = state
                    .zone(Zone::Battlefield)
                    .iter()
                    .filter(|&&id| {
                        controller_of(state, id) == Some(who)
                            && self
                                .traits(id)
                                .is_some_and(|c| c.types.contains(CardType::Land))
                            && state
                                .object(id)
                                .and_then(|o| o.permanent())
                                .is_some_and(mtg_engine::object::PermanentState::tapped)
                    })
                    .count();
                Table::holds(&got.to_string(), after, rest)
            }
            "stack" => Table::holds(&state.stack().len().to_string(), rest, "the stack"),
            "turn" => Table::holds(
                &format!(
                    "{} {}",
                    state.turn().number(),
                    state.active_player().map_or(99, PlayerId::index)
                ),
                rest,
                "the turn",
            ),
            // `event words` and `noevent words`: whether an event since the play began reads so, objects by name.
            "event" | "noevent" => {
                let found = self
                    .driver
                    .engine()
                    .events()
                    .iter()
                    .any(|e| self.named(&format!("{e:?}")).contains(rest));
                Table::holds(&found.to_string(), &(word == "event").to_string(), rest)
            }
            "can" | "cannot" => {
                let DecisionKind::Priority(options) = self.kind()? else {
                    return Err(format!("no priority: {}", self.pending()));
                };
                let casts = options.castable.iter().copied();
                let acts = options.abilities.iter().map(|a| a.object);
                let lands = options.playable_lands.iter().copied();
                let (ids, named): (Vec<ObjectId>, &str) = match rest.split_once(' ') {
                    Some(("cast", name)) => (casts.collect(), name),
                    Some(("act", name)) => (acts.collect(), name),
                    Some(("land", name)) => (lands.collect(), name),
                    _ => (casts.chain(acts).chain(lands).collect(), rest),
                };
                let found = self.pick(&ids, named).is_ok();
                Table::holds(&found.to_string(), &(word == "can").to_string(), rest)
            }
            // `excess NAME|pN`: where trample puts the rest at the pending assignment.
            "excess" => {
                let DecisionKind::AssignDamage(options) = self.kind()? else {
                    return Err(format!("no assignment: {}", self.pending()));
                };
                let got = match options.excess {
                    None => "none".to_owned(),
                    Some(DamageTarget::Player(seat)) => format!("p{}", seat.index()),
                    Some(other) => self.named(&format!("{other:?}")),
                };
                Table::holds(&got, rest, "excess")
            }
            _ => Err(format!("no word {word:?}")),
        }
    }

    fn line(&mut self, line: &str) -> Outcome<()> {
        self.before = self.driver.engine().events().len();
        let done = self.act(line);
        if self.told {
            println!("> {line}");
            for event in &self.driver.engine().events()[self.before..] {
                if !matches!(
                    event,
                    Event::PriorityPassed { .. } | Event::StepBegan { .. }
                ) {
                    println!("     . {}", self.named(&format!("{event:?}")));
                }
            }
            println!("     ? {}", self.pending());
        }
        done
    }
}

/// Plays one play; the reason it fails.
fn play(lines: &[&str], told: bool) -> Outcome<()> {
    let at = lines
        .iter()
        .position(|line| *line == "do")
        .ok_or("no `do`")?;
    let mut table = Table {
        driver: board(&lines[..at])?,
        told,
        before: 0,
        by_hand: None,
    };
    let mut at = at + 1;
    // Where the lines of a `round` begin and how often they are played yet.
    let mut round = (at, 1);
    while let Some(line) = lines.get(at) {
        at += 1;
        match *line {
            "round" => round = (at, 1),
            "end" if round.1 < ROUNDS => {
                round.1 += 1;
                at = round.0;
            }
            "end" => {}
            line => {
                if let Err(error) = table.line(line) {
                    return Err(format!(
                        "at {line:?}: {error}\n   pending: {}\n{}",
                        table.pending(),
                        table.show()
                    ));
                }
                let looped = matches!(table.kind(), Ok(DecisionKind::Loop(_)));
                if (looped || table.state().result().is_some())
                    && let Some(end) = lines[at..].iter().position(|line| *line == "end")
                    && !lines[at..at + end].contains(&"round")
                {
                    at += end + 1;
                }
            }
        }
    }
    let engine = table.driver.engine();
    let again = replay(engine.setup(), engine.events()).map_err(|error| error.to_string())?;
    if again.state_hash() != table.state().state_hash() {
        return Err("the log does not replay to the live state".to_owned());
    }
    Ok(())
}

/// Plays every play of the file, or those with `only` in the title aloud; the failures.
pub fn play_file(path: &Path, only: Option<&str>) -> Vec<String> {
    let text = std::fs::read_to_string(path).unwrap();
    let mut failed = Vec::new();
    for part in text.split("=== ").skip(1) {
        let mut lines = part
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//"));
        let title = lines.next().unwrap_or_default();
        if only.is_some_and(|only| !title.contains(only)) {
            continue;
        }
        let told = only.is_some() && std::env::var("PLAY_QUIET").is_err();
        if told {
            println!("=== {title}");
        }
        let lines: Vec<&str> = lines.collect();
        if let Err(error) = play(&lines, told) {
            failed.push(format!("--- {title}\n{error}"));
        }
    }
    failed
}
