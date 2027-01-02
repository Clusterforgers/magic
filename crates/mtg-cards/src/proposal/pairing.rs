//! Pairing: which ability of a proposal stands for which clause of the printed text, and whether the renderers write it back as that clause.

use crate::seek::Seek as _;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use super::blame;
use super::blocks;
use super::clread18_joined::{joined_parts, said_alike};
use super::lately;
use super::{ClauseReport, ClauseState, Stray};
use crate::ability::Ability;

use crate::card::{Card, Span};
use crate::compile::{
    Clause, ClauseKind, block_plan, clx_says, creature_at, cza_calls_itself_that, cza_pair_says,
    die_row, die_row_texts, either_way_pair_texts, ep23_three_texts, own_names, r304b_triple_texts,
    r4708_reveal_group_texts, read_keyword, read_keywords, same_written_text, static_pair_texts,
    written_variants,
};
use crate::effect::Effect;
use crate::keyword::Keyword;
use crate::modify::{GameRule, Modification};
use crate::refs::{Pred, Ref, ZoneKind};
use crate::support::{PrintedCard, PrintedFace};
use crate::trigger::TriggerPattern;
use crate::value::Amount;

/// The most work the older writers get for one ability; past it their wordings only multiply, and the walk along the
/// clause (`clx_says`) decides.
pub(super) const MOST_WORK: usize = 400_000;

/// Whether the side a defining ability leaves alone is the printed one: "~'s power is equal to ..." says no toughness.
fn sized_as_printed(ability: &Ability, printed: &PrintedFace) -> bool {
    let Ability::Static {
        mods,
        defining: true,
        ..
    } = ability
    else {
        return true;
    };
    mods.iter().all(|one| {
        let Modification::SetPT { power, toughness } = one else {
            return true;
        };
        [(power, &printed.power), (toughness, &printed.toughness)]
            .iter()
            .all(|(side, text)| match (side, text) {
                (Amount::Fixed(side), Some(text)) => {
                    text.parse::<i32>().is_ok_and(|text| text == *side)
                }
                _ => true,
            })
    })
}

/// The pairing of a whole card.
#[derive(Debug, Default)]
pub(crate) struct Paired {
    /// Every clause of every face in order.
    pub(crate) clauses: Vec<ClauseReport>,
    /// Abilities without a clause.
    pub(crate) strays: Vec<Stray>,
    /// For each face and each ability as proposed, where the clause it stands for starts.
    pub(crate) places: Vec<Vec<Option<u32>>>,
}

impl Paired {
    /// The clause the ability reads: its own, the one it shares with another ability by its place, else, without a place,
    /// that of the last ability before it.
    fn read_by(&mut self, face: usize, ability: usize) -> Option<&mut ClauseReport> {
        let places = self.places.get(face);
        let place = places.and_then(|places| places.get(ability).copied().flatten());
        let own = |clause: &ClauseReport| clause.state == ClauseState::Reads { ability };
        let has_own = (self.clauses.iter()).any(|clause| clause.face == face && own(clause));
        let of_face = self.clauses.iter_mut().filter(|clause| clause.face == face);
        let read = of_face.filter_map(|clause| match clause.state {
            ClauseState::Reads { ability: of } => {
                let its = match place {
                    _ if has_own => of == ability,
                    Some(start) => clause.span.start == start,
                    None => of <= ability,
                };
                its.then_some((of, clause))
            }
            _ => None,
        });
        read.max_by_key(|(of, _)| *of).map(|(_, clause)| clause)
    }

    /// Takes back that the ability reads its clause.
    fn unread(&mut self, face: usize, ability: usize, construct: String) {
        if let Some(clause) = self.read_by(face, ability) {
            clause.state = ClauseState::Unwritten { ability, construct };
        }
    }

    /// Whether the clause of the ability says "that creature" where the ability means the card itself.
    fn calls_itself_that(&mut self, face: usize, at: usize, ability: &Ability) -> bool {
        self.read_by(face, at)
            .is_some_and(|clause| cza_calls_itself_that(ability, &clause.text))
    }

    /// What the ability gets wrong of its clause, whichever writer read it.
    fn slip(
        &mut self,
        face: usize,
        at: usize,
        ability: &Ability,
        host: Option<&str>,
    ) -> Option<&'static str> {
        let clause = self.read_by(face, at)?;
        super::slips::slip(ability, &clause.text, host)
    }

    /// Whether the clause of the ability speaks of a player after its event.
    fn says_player(&mut self, face: usize, ability: usize) -> bool {
        let Some(clause) = self.read_by(face, ability) else {
            return true;
        };
        let steps = clause.text.cut_once(", ").map_or("", |(_, steps)| steps);
        steps
            .split(|c: char| !c.is_alphabetic())
            .any(|word| matches!(word, "player" | "opponent" | "they" | "them" | "their"))
    }

    /// Whether the clause of the ability is about cards put into a graveyard from anywhere, which tokens are not (CR 108.2b).
    fn says_card(&mut self, face: usize, ability: usize) -> bool {
        self.read_by(face, ability).is_some_and(|clause| {
            (clause.text.cut_once(" put into "))
                .filter(|(_, to)| to.contains("graveyard from anywhere"))
                .is_some_and(|(what, _)| what.ends_with("card is") || what.ends_with("cards are"))
        })
    }

    /// The spans of the clauses of a face that no ability stands for.
    pub(super) fn open(&self, face: usize) -> impl Iterator<Item = Span> + '_ {
        self.clauses
            .iter()
            .filter(move |clause| clause.face == face && clause.state == ClauseState::Open)
            .map(|clause| clause.span)
    }
}

/// Whether the ability triggers on a move into a graveyard from any zone that a token can make too.
fn counts_tokens(ability: &Ability) -> bool {
    fn any(event: &TriggerPattern) -> bool {
        match event {
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to: Some(ZoneKind::Graveyard),
                ..
            } => !(what.0.iter())
                .any(|pred| matches!(pred, Pred::Not(kind) if **kind == Pred::Token)),
            TriggerPattern::AnyOf(events) => events.iter().any(any),
            TriggerPattern::Batch(event) | TriggerPattern::Nth { event, .. } => any(event),
            _ => false,
        }
    }
    matches!(ability, Ability::Triggered { when, .. } if any(when))
}

/// Pairs the abilities of every face with the clauses of its text. An ability that names what its event does not bind
/// ([`crate::validate::misbound`]) reads no clause, whatever words the renderers find for it.
pub(crate) fn pair_card(card: &Card, clauses: &[Clause], printed: &PrintedCard) -> Paired {
    let faces = clauses
        .iter()
        .map(|clause| clause.face + 1)
        .max()
        .unwrap_or(0)
        .max(card.faces.len());
    let mut paired = Paired::default();
    for face in 0..faces {
        let abilities = card
            .faces
            .get(face)
            .map_or(&[][..], |rules| rules.abilities.as_slice());
        let of_face: Vec<&Clause> = clauses.iter().filter(|c| c.face == face).collect();
        let creature_at = printed.faces.get(face).and_then(creature_at);
        let names = printed.faces.get(face).map_or_default(own_names);
        let attachment = printed
            .faces
            .get(face)
            .map_or(("", String::new()), |printed| {
                (
                    attachment_word(&printed.type_line),
                    enchanted_noun(&printed.oracle_text),
                )
            });
        let cleaved = printed
            .faces
            .get(face)
            .map_or_default(crate::compile::cleaved_lines);
        let mut pairing = Pairer::new(face, abilities, &of_face, (creature_at, names, attachment));
        pairing.cleaved = cleaved;
        let found = pairing.run();
        paired
            .clauses
            .extend(found.clauses.into_iter().map(|mut clause| {
                clread14_unworded(&mut clause, abilities);
                clause
            }));
        paired.strays.extend(found.strays);
        paired.places.extend(found.places);
    }
    for (face, rules) in card.faces.iter().enumerate() {
        let host = printed.faces.get(face).and_then(host_noun);
        for (ability, read) in rules.abilities.iter().enumerate() {
            let faults = crate::validate::misbound(read);
            let construct = if !faults.is_empty() {
                faults.into_iter().collect::<Vec<_>>().join("; ")
            } else if crate::validate::names_player(read) && !paired.says_player(face, ability) {
                "Triggering: the event is about a player".to_owned()
            } else if counts_tokens(read) && paired.says_card(face, ability) {
                "ZoneChange: a token is no card".to_owned()
            } else if paired.calls_itself_that(face, ability, read) {
                "Triggering: the event is about the card itself".to_owned()
            } else if let Some(printed) = printed.faces.get(face)
                && !sized_as_printed(read, printed)
            {
                "SetPT: the other side is not the printed one".to_owned()
            } else if super::slips::gives_others(&rules.abilities, ability) {
                "Backup: it gives other abilities than those after it".to_owned()
            } else if let Some(slip) = paired.slip(face, ability, read, host.as_deref()) {
                slip.to_owned()
            } else {
                continue;
            };
            paired.unread(face, ability, construct);
        }
    }
    paired
}

/// "equipped" for an Equipment, "enchanted" for an Aura: the word its attached object is named by.
fn attachment_word(type_line: &str) -> &'static str {
    if type_line.contains("Equipment") {
        "equipped"
    } else if type_line.contains("Aura") {
        "enchanted"
    } else {
        ""
    }
}

/// The noun of what a card that is attached is attached to; nothing for any other card.
fn host_noun(face: &PrintedFace) -> Option<String> {
    match attachment_word(&face.type_line) {
        "equipped" => Some("creature".to_owned()),
        "enchanted" => Some(enchanted_noun(&face.oracle_text)),
        _ => None,
    }
}

/// What an Aura enchants by its first line ("Enchant land" and "Enchant land you control" are "land"); "creature" for
/// any other line.
fn enchanted_noun(oracle: &str) -> String {
    oracle
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("Enchant "))
        .map(|noun| {
            [
                " you control",
                " an opponent controls",
                " you don't control",
            ]
            .iter()
            .find_map(|whose| noun.strip_suffix(whose))
            .unwrap_or(noun)
        })
        .filter(|noun| !noun.contains(' '))
        .unwrap_or("creature")
        .to_owned()
}

/// The clause kinds an ability can stand for.
fn kinds_of(ability: &Ability) -> &'static [ClauseKind] {
    match ability {
        Ability::Spell { .. } => &[ClauseKind::Spell, ClauseKind::Modal],
        Ability::Triggered { .. } => &[ClauseKind::Triggered],
        // On an instant or sorcery the reveal (Providence) and a rule of the draft (Garbage Fire) are sentences of the
        // spell's text.
        Ability::OpeningReveal { .. }
        | Ability::Rule {
            rule: crate::modify::GameRule::Draft(_),
            ..
        } => &[ClauseKind::Static, ClauseKind::Spell],
        // "X can't be 0." on an instant or sorcery is a line of the spell's text (Ertai's Meddling).
        Ability::AdditionalCost { cost, .. }
            if matches!(cost.0.as_slice(), [crate::cost::CostItem::XAtLeast(_)]) =>
        {
            &[ClauseKind::Static, ClauseKind::Spell]
        }
        Ability::Replacement { .. }
        | Ability::Rule { .. }
        | Ability::Static { .. }
        | Ability::AdditionalCost { .. }
        | Ability::FreeCast { .. }
        | Ability::AltCast { .. }
        | Ability::FreeActivation { .. }
        | Ability::InstantActivation { .. }
        | Ability::CastOnly { .. }
        | Ability::CantTargetAsCast { .. }
        | Ability::R115MulliganExile
        | Ability::R120DiscardAnyTime
        | Ability::OpeningHand
        | Ability::CircleColors(_)
        | Ability::OpeningHandWith { .. }
        | Ability::Sticker(_)
        | Ability::CostModifier { .. } => &[ClauseKind::Static],
        Ability::Loyalty { .. } => &[ClauseKind::Loyalty],
        // An alternative cost of another ability's activation ("You may remove a loyalty counter from a planeswalker you
        // control rather than pay ~'s crew cost.") is an activated ability worded as a static one.
        Ability::Activated { .. } => &[ClauseKind::Activated, ClauseKind::Static],
        // Exert is a sentence of the card ("You may exert this creature as it attacks."), read by the static templates.
        // So is the flash permission whose permanent is sacrificed at the next cleanup step.
        Ability::Keyword(
            Keyword::Exert { .. } | Keyword::FlashSacrifice | Keyword::MacroX { .. },
        ) => &[ClauseKind::Keyword, ClauseKind::Static],
        // "Crew 1. Activate only once each turn." holds a sentence of an activation rule after the keyword.
        Ability::Keyword(Keyword::CrewOnce(_)) => &[
            ClauseKind::Keyword,
            ClauseKind::Static,
            ClauseKind::Activated,
        ],
        Ability::Keyword(_) => &[ClauseKind::Keyword],
        Ability::Manual { .. } => &[],
    }
}

/// The clause without its ability word ("Landfall — "), which is flavor, and without the numerals of a Saga chapter;
/// the name of a mode on a later line ("Choose one —\n• Disarm — ...") is no ability word.
fn stripped(text: &str) -> &str {
    let Some((word, rest)) = text.cut_once(" \u{2014} ") else {
        return text;
    };
    // "Max speed" is no flavor: it is the condition of the ability (CR 702.179).
    if word == "Max speed" {
        return text;
    }
    // "3 \u{2014} ..." is a row of the table of a die roll: its total is a rule.
    if is_die_row(text) {
        return text;
    }
    // A longer name is flavor as the compiler takes it ("A Thousand Souls Die Every Day — ").
    let ability_word = (!word.contains(['~', ',', '.', ':', '\n']) && word.split(' ').count() <= 5)
        || (!word.contains('~')
            && crate::compile::classify::ability_word_len(text)
                == Some(word.len() + " \u{2014} ".len()))
        || names_itself(word);
    let numerals = word
        .chars()
        .all(|c| matches!(c, 'I' | 'V' | 'X' | ',' | ' '));
    // The name of a chapter after its numerals is flavor too ("I, II — Heavenly Strike — ..."); a quoted ability is no
    // name ("II — This Saga gains "Landfall — ...").
    if numerals {
        return match rest.cut_once(" \u{2014} ") {
            Some((name, _)) if name.contains('"') => rest,
            _ => stripped(rest),
        };
    }
    if ability_word { rest } else { text }
}

/// Whether an ability word is a title with the name of the card in it ("ED-E My Love \u{2014} ").
fn names_itself(word: &str) -> bool {
    let mut others = word.split(' ').filter(|part| *part != "~").peekable();
    word.split(' ').any(|part| part == "~")
        && others.peek().is_some()
        && others.all(|part| {
            part.chars().next().is_some_and(char::is_uppercase)
                && part.chars().all(|c| c.is_alphabetic() || c == '\'')
        })
}

/// What a clause says without its ability word, unless that word is a rule of the ability: how often it may be activated,
/// and when.
fn unflavored<'a>(slot: &Slot<'a>) -> &'a str {
    let printed = &slot.clause.text;
    let rule = ["Exhaust", "Power-up", "Boast", "Forecast"]
        .iter()
        .any(|word| {
            (printed.strip_prefix(word)).is_some_and(|rest| rest.starts_with(" \u{2014} "))
        });
    if rule { printed } else { stripped(slot.text) }
}

/// The clause without the ability words that open a later sentence ("Draw three cards. Adamant — If ..."), which are
/// flavor too (CR 207.2c); `None` when it has none (r7c).
fn r7c_unworded(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    let mut found = false;
    // A sentence ends at ". ", or at ".\n" between the clauses of one ability.
    while let Some(at) = [rest.place_of(". "), rest.place_of(".\n")]
        .into_iter()
        .flatten()
        .min()
    {
        let (head, after) = rest.split_at(at + 2);
        out.push_str(head);
        rest = after;
        let Some((word, tail)) = rest.cut_once(" \u{2014} ") else {
            continue;
        };
        let capital = word.chars().next().is_some_and(char::is_uppercase);
        if capital
            && !word.contains(['~', ',', '.', ':', '\n', '"'])
            && word.split(' ').count() <= 3
        {
            rest = tail;
            found = true;
        }
    }
    out.push_str(rest);
    found.then_some(out)
}

/// Whether a clause is a block that reads into several abilities, none of which the renderers write: a level of a
/// leveler (`LEVEL 2-6`), of a Class (`{3}{U}: Level 2`) or of a Station (`8+ | Flying`).
fn is_block(text: &str) -> bool {
    let head = text.lines().next().unwrap_or("");
    let station = head.cut_once("+ | ").is_some_and(|(threshold, _)| {
        !threshold.is_empty() && threshold.chars().all(|c| c.is_ascii_digit())
    });
    head.starts_with("LEVEL ")
        || head.contains(": Level ")
        || station
        || crate::compile::word_block(text).is_some()
}

/// Whether `clause`, which `held` stands for, says `other` too in a sentence after it: the trigger of an additional cost
/// or of a permission ("Once each turn, you may play ... from the top of your library. When you do, ..."), the way to cast
/// before what it enters with ("You may cast this card ... rather than paying its mana cost. If you do, it enters with
/// ..."), the mana for the abilities a card has of another ("... You may spend mana as though it were mana of any color to
/// activate those abilities.").
fn says_both(held: &Ability, other: &Ability, clause: &str) -> bool {
    match (held, other) {
        (Ability::AdditionalCost { .. }, Ability::Triggered { from, .. }) => {
            *from == ZoneKind::Stack && clause.contains(". When you do, ")
        }
        (Ability::Rule { .. }, Ability::Triggered { when, .. }) => {
            // "When they do" where anyone may use it, each player for themself.
            let TriggerPattern::Did {
                action: crate::did::Action::R8002UsedPermission,
                who,
                ..
            } = when
            else {
                return false;
            };
            (*who == Ref::You && clause.contains(". When you do, "))
                || (Ref::is_each_player(who) && clause.contains(". When they do, "))
        }
        (Ability::Replacement { .. }, Ability::AltCast { .. }) => {
            clause.starts_with("You may cast ") && clause.contains(". If you do, it enters with ")
        }
        (Ability::Static { .. }, Ability::Rule { rule, .. }) => {
            matches!(rule, GameRule::SpendManaAs { .. })
                && clause.contains(". You may spend mana as though it were mana of any ")
        }
        _ => false,
    }
}

/// Whether a clause is a row of the table of a die roll: a range of totals, then `|` ("1—9 | ...", "15+ | ...", "20 | ...").
fn is_die_row(text: &str) -> bool {
    text.lines().next().and_then(die_row).is_some()
}

/// Whether an ability rolls a die, in any of its effect lists.
fn rolls_dice(ability: &Ability) -> bool {
    serde_json::to_string(ability).is_ok_and(|json| json.contains("\"RollDice\""))
}

/// A keyword without the abilities a Backup lists, which the following clauses give it.
fn bare(keyword: &Keyword) -> Keyword {
    match keyword {
        Keyword::Backup { count, .. } => Keyword::Backup {
            count: *count,
            abilities: Vec::new(),
        },
        // The spell of cleave is read from the spell lines without the bracketed words, not from the keyword line.
        Keyword::Cleave { cost, .. } => Keyword::Cleave {
            cost: cost.clone(),
            spell: Box::new(Ability::Spell {
                targets: Vec::new(),
                effects: Vec::new(),
            }),
        },
        other => super::r6c_bare::canonical(other),
    }
}

const GENDERED: [&str; 8] = [
    "he", "she", "him", "her", "his", "hers", "himself", "herself",
];

/// Whether a text names a person with a gendered pronoun.
fn gendered(text: &str) -> bool {
    text.split(|c: char| !c.is_alphabetic())
        .any(|word| GENDERED.contains(&word.to_lowercase().as_str()))
}

/// The variant sharing the longest prefix with the clause; a gendered wording is a last resort unless the clause is gendered.
fn closest(variants: &[String], wanted: &str) -> Option<String> {
    let person = gendered(wanted);
    variants
        .iter()
        .max_by_key(|variant| (person || !gendered(variant), common_prefix(variant, wanted)))
        .cloned()
}

/// The number of leading characters two texts share.
fn common_prefix(left: &str, right: &str) -> usize {
    left.chars()
        .zip(right.chars())
        .take_while(|(a, b)| a == b)
        .count()
}

/// The chapter a chapter ability triggers on.
fn chapter_of(ability: &Ability) -> Option<u32> {
    match ability {
        Ability::Triggered {
            when: TriggerPattern::Chapter { number },
            ..
        } => Some(*number),
        _ => None,
    }
}

/// The chapters a clause is the line of; `None` for any other clause.
fn chapters(clause: &Clause) -> Option<Vec<u32>> {
    let line = clause.text.lines().next()?;
    crate::compile::classify::chapter(line).map(|(numbers, _)| numbers)
}

struct Slot<'a> {
    clause: &'a Clause,
    text: &'a str,
    state: Option<ClauseState>,
}

/// The condition an ability works under, as data.
fn condition_of(ability: &Ability) -> Option<serde_json::Value> {
    let data = serde_json::to_value(ability).ok()?;
    let body = data.as_object()?.values().next()?;
    body.get("condition").cloned()
}

/// The ability under another condition.
fn with_condition(ability: &Ability, when: &serde_json::Value) -> Option<Ability> {
    let mut data = serde_json::to_value(ability).ok()?;
    let body = data.as_object_mut()?.values_mut().next()?;
    *body.get_mut("condition")? = when.clone();
    serde_json::from_value(data).ok()
}

/// Where a leftover ability goes.
enum Choice {
    /// Onto these clauses (the spell lines together, one clause for any other).
    Pair(Vec<usize>),
    /// Into the block of the clause before it.
    Absorb(usize),
    /// Nowhere.
    Alone,
}

struct Pairer<'a> {
    face: usize,
    abilities: &'a [Ability],
    /// Where a Spacecraft with a printed power becomes a creature, for the head of a station block.
    creature_at: Option<i32>,
    /// The names the face calls itself by, which the clauses show as `~` (also inside the name of a token).
    names: Vec<String>,
    /// "a Dragon was beheld" or "evidence was collected": the words for the paid additional cost of the face.
    beheld: Option<String>,
    /// What the face attaches by: "equipped" for an Equipment, "enchanted" for an Aura, nothing for another card; and
    /// the noun of what an Aura enchants ("land" for "Enchant land").
    attachment: (&'static str, String),
    /// The spell lines of a cleave face without the words in square brackets.
    cleaved: Vec<String>,
    slots: Vec<Slot<'a>>,
    taken: Vec<bool>,
    slot_of: Vec<Option<usize>>,
    places: Vec<Option<u32>>,
    strays: Vec<Stray>,
    /// The wordings of each ability once written: the exact match and the report of a leftover ask for the same.
    written: Vec<Option<Rc<[String]>>>,
}

impl<'a> Pairer<'a> {
    fn new(
        face: usize,
        abilities: &'a [Ability],
        clauses: &[&'a Clause],
        (creature_at, names, attachment): (Option<i32>, Vec<String>, (&'static str, String)),
    ) -> Self {
        Pairer {
            face,
            abilities,
            creature_at,
            names,
            beheld: super::e15c_beheld::paid_words(abilities),
            attachment,
            cleaved: Vec::new(),
            slots: clauses
                .iter()
                .map(|&clause| Slot {
                    clause,
                    text: stripped(&clause.text),
                    state: None,
                })
                .collect(),
            taken: vec![false; abilities.len()],
            slot_of: vec![None; abilities.len()],
            places: vec![None; abilities.len()],
            strays: Vec::new(),
            written: vec![None; abilities.len()],
        }
    }

    fn run(mut self) -> Paired {
        self.manual();
        self.un34_stickers();
        self.rmt0_cleave();
        self.keywords();
        self.r301_keyword_rules();
        self.alt_keywords();
        self.equip_options();
        self.champions();
        self.r5g_hand_keywords();
        self.static_pairs();
        self.either_way_pairs();
        self.haunt_pairs();
        self.shared_pairs();
        self.czi_eminence();
        self.exact();
        self.blocks();
        self.clx_toward();
        self.clread18_joined();
        self.czb_own_way();
        self.czb_together();
        self.leftovers();
        self.tables();
        self.r5g_escalate();
        self.tiered();
        self.chapter_numbers();
        let face = self.face;
        Paired {
            clauses: self
                .slots
                .into_iter()
                .map(|slot| ClauseReport {
                    face,
                    span: slot.clause.span,
                    text: slot.clause.text.clone(),
                    kind: slot.clause.kind,
                    state: slot.state.unwrap_or(ClauseState::Open),
                })
                .collect(),
            strays: self.strays,
            places: vec![self.places],
        }
    }

    /// Holds each line of Saga chapters to its numbers (CR 714.2b): the chapter abilities that stand for it trigger on
    /// those chapters, each of them and no other.
    fn chapter_numbers(&mut self) {
        for (at, slot) in self.slots.iter_mut().enumerate() {
            let (Some(wanted), Some(ClauseState::Reads { ability })) =
                (chapters(slot.clause), &slot.state)
            else {
                continue;
            };
            let ability = *ability;
            let mut found: Vec<u32> = (self.slot_of.iter().zip(self.abilities))
                .filter(|(of, _)| **of == Some(at))
                .filter_map(|(_, ability)| chapter_of(ability))
                .collect();
            found.sort_unstable();
            found.dedup();
            if found != wanted {
                let said: Vec<&str> = (found.iter())
                    .filter_map(|number| crate::compile::classify::numeral(*number))
                    .collect();
                slot.state = Some(ClauseState::Differs {
                    ability,
                    written: format!("{} \u{2014} {}", said.join(", "), slot.text),
                });
            }
        }
    }

    /// The wordings of the ability at `at`, written the first time they are asked for.
    fn written(&mut self, at: usize) -> Rc<[String]> {
        let abilities = self.abilities;
        Rc::clone(self.written[at].get_or_insert_with(|| lately::written(&abilities[at])))
    }

    /// Marks an ability as standing for the clause at `slot`.
    fn settle(&mut self, at: usize, slot: usize, state: ClauseState) {
        self.taken[at] = true;
        self.slot_of[at] = Some(slot);
        self.places[at] = Some(self.slots[slot].clause.span.start);
        self.slots[slot].state = Some(state);
    }

    /// The first clause of one of the kinds whose text a wording equals; for a chapter ability a line that names its chapter,
    /// which another of its chapters may read already.
    fn find_text(
        &self,
        kinds: &[ClauseKind],
        written: &[String],
        chapter: Option<u32>,
    ) -> Option<usize> {
        self.slots.iter().position(|slot| {
            let free = match chapter {
                None => slot.state.is_none(),
                Some(number) => {
                    matches!(slot.state, None | Some(ClauseState::Reads { .. }))
                        && chapters(slot.clause).is_none_or(|numbers| numbers.contains(&number))
                }
            };
            free && kinds.contains(&slot.clause.kind)
                && written.iter().any(|variant| {
                    self.same(variant, slot.text) || self.same(stripped(variant), slot.text)
                })
        })
    }

    /// The wording with the attached object named by the face's own attachment: the data keeps "what the source is
    /// attached to" and the face says whether that is equipped or enchanted, and what an Aura enchants.
    fn attached<'v>(&self, variant: &'v str) -> Cow<'v, str> {
        let (word, noun) = &self.attachment;
        let enchanted = format!("nchanted {noun}");
        let (from, to) = match *word {
            "equipped" => ("nchanted creature", "quipped creature"),
            "enchanted" => ("quipped creature", enchanted.as_str()),
            _ => return Cow::Borrowed(variant),
        };
        if !variant.contains(from) && !variant.contains("nchanted creature") {
            return Cow::Borrowed(variant);
        }
        // A quoted ability belongs to the object that gains it, which names its own attachment ("enchanted permanent
        // ... has "Equipped creature has lifelink."").
        let outside_quotes = |text: &str, from: &str, to: &str| {
            text.split('"')
                .enumerate()
                .map(|(at, part)| {
                    if at % 2 == 0 {
                        part.replace(from, to)
                    } else {
                        part.to_owned()
                    }
                })
                .collect::<Vec<_>>()
                .join("\"")
        };
        let variant = outside_quotes(variant, from, to);
        if *word == "enchanted" && noun != "creature" {
            return Cow::Owned(outside_quotes(&variant, "nchanted creature", &enchanted));
        }
        Cow::Owned(variant)
    }

    /// Whether a written wording is the clause text; the face's own names count as `~` in it, as in the clause.
    fn same(&self, variant: &str, text: &str) -> bool {
        let worded = self.attached(variant);
        let variant = worded.as_ref();
        if same_written_text(variant, text) {
            return true;
        }
        if let Some(unworded) = r7c_unworded(text) {
            return self.same(variant, &unworded);
        }
        if let Some(plain) = self
            .beheld
            .as_deref()
            .and_then(|words| super::e15c_beheld::unpaid_words(text, words))
        {
            return self.same(variant, &plain);
        }
        let mut shown = variant.to_owned();
        for name in &self.names {
            shown = shown.replace(name.as_str(), "~");
        }
        shown != variant && same_written_text(&shown, text)
    }

    /// The stickers of a sticker sheet: each printed one stands for its "{TK}... — ..." line, the free ones for none.
    fn un34_stickers(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            let Ability::Sticker(sticker) = ability else {
                continue;
            };
            if self.taken[at] {
                continue;
            }
            if super::un34_sheet_pairs::is_unprinted(sticker) {
                self.taken[at] = true;
                continue;
            }
            let found = self.slots.iter().position(|slot| {
                slot.state.is_none()
                    && super::un34_sheet_pairs::stands_for(
                        sticker,
                        &slot.clause.text,
                        |variant, rest| {
                            self.same(variant, rest) || self.same(stripped(variant), stripped(rest))
                        },
                    )
            });
            if let Some(slot) = found {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// The clauses a `Manual` ability of the proposal leaves to the table.
    fn manual(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            let Ability::Manual { reason, span } = ability else {
                continue;
            };
            self.taken[at] = true;
            self.places[at] = Some(span.start);
            for slot in &mut self.slots {
                if slot.state.is_none() && slot.clause.span.overlaps(span) {
                    slot.state = Some(ClauseState::Manual {
                        reason: reason.clone(),
                    });
                }
            }
        }
    }

    /// Keyword abilities, read back by the keyword reader.
    fn keywords(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            let Ability::Keyword(_) = ability else {
                continue;
            };
            if self.taken[at] {
                continue;
            }
            let found = self.slots.iter().position(|slot| {
                slot.state.is_none()
                    && slot.clause.kind == ClauseKind::Keyword
                    && self.run_reads(at, &read_keywords(&slot.clause.text).unwrap_or_default())
            });
            if let Some(slot) = found {
                self.settle(at, slot, ClauseState::Reads { ability: at });
                // A clause that reads into several keywords ("protection from white and from blue") stands for the run.
                let more = read_keywords(&self.slots[slot].clause.text).map_or(0, |all| all.len());
                for later in at + 1..at + more {
                    self.taken[later] = true;
                    self.slot_of[later] = Some(slot);
                    self.places[later] = Some(self.slots[slot].clause.span.start);
                }
            }
        }
    }

    /// A keyword line or an activated ability with a rule about its cost after it ("Flashback {8}{W}{W}. This spell costs
    /// {X} less to cast this way, where X is ...", "{2}, {T}: Tap target creature. This ability costs {1} less to
    /// activate if ..."): the first ability reads or writes the head and the next one writes the sentence after it, so the
    /// two stand for the clause together.
    fn r301_keyword_rules(&mut self) {
        let abilities = self.abilities;
        for at in 0..abilities.len().saturating_sub(1) {
            let keyword = matches!(abilities[at], Ability::Keyword(_));
            let activated = matches!(abilities[at], Ability::Activated { .. });
            if self.taken[at]
                || self.taken[at + 1]
                || !(keyword || activated)
                || !matches!(abilities[at + 1], Ability::CostModifier { .. })
            {
                continue;
            }
            let written = self.written(at + 1);
            let heads = self.written(at);
            let found = self.slots.iter().position(|slot| {
                let split = if keyword {
                    slot.text.cut_once(". ")
                } else {
                    slot.text
                        .place_of(". This ability costs ")
                        .map(|end| (&slot.text[..=end], &slot.text[end + 2..]))
                };
                let Some((line, rule)) = split else {
                    return false;
                };
                let head_reads = if keyword {
                    slot.clause.kind == ClauseKind::Keyword
                        && read_keywords(line).is_some_and(|keywords| {
                            keywords.len() == 1 && self.run_reads(at, &keywords)
                        })
                } else {
                    slot.clause.kind == ClauseKind::Activated
                        && heads.iter().any(|variant| self.same(variant, line))
                };
                slot.state.is_none()
                    && head_reads
                    && written.iter().any(|variant| self.same(variant, rule))
            });
            if let Some(slot) = found {
                self.settle(at, slot, ClauseState::Reads { ability: at });
                self.taken[at + 1] = true;
                self.slot_of[at + 1] = Some(slot);
                self.places[at + 1] = Some(self.slots[slot].clause.span.start);
            }
        }
    }

    /// The alternative-cost keywords (warp, surge, web-slinging, impending): an `AltCast` and its riders stand for the line.
    fn alt_keywords(&mut self) {
        let abilities = self.abilities;
        for at in 0..abilities.len() {
            if self.taken[at] {
                continue;
            }
            let Some((line, count)) = crate::alt_riders::keyword_line(&abilities[at..]) else {
                continue;
            };
            if (at..at + count).any(|each| self.taken[each]) {
                continue;
            }
            let Some(slot) = self.find_text(&[ClauseKind::Keyword], &[line], None) else {
                continue;
            };
            self.settle(at, slot, ClauseState::Reads { ability: at });
            for later in at + 1..at + count {
                self.taken[later] = true;
                self.slot_of[later] = Some(slot);
                self.places[later] = Some(self.slots[slot].clause.span.start);
            }
        }
    }

    /// Champion: the trigger that exiles a creature or sacrifices the champion stands for the keyword line.
    fn champions(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] {
                continue;
            }
            let Some(line) = crate::compile::champion_line(ability) else {
                continue;
            };
            if let Some(slot) =
                self.find_text(&[ClauseKind::Keyword, ClauseKind::Static], &[line], None)
            {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// Reinforce and Forecast: the activated ability from the hand that the keyword means stands for its line.
    fn r5g_hand_keywords(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] {
                continue;
            }
            let mut lines = crate::compile::forecast_lines(ability, written_variants);
            lines.extend(crate::compile::reinforce_line(ability));
            if lines.is_empty() {
                continue;
            }
            let kinds = [ClauseKind::Keyword, ClauseKind::Activated];
            if let Some(slot) = self.find_text(&kinds, &lines, None) {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// Escalate: the keyword line of a modal spell reads as the cost it adds for each mode beyond the first, beside the
    /// clause the spell stands for.
    fn r5g_escalate(&mut self) {
        for (at, ability) in self.abilities.iter().enumerate() {
            let (Some(cost), Some(_)) = (crate::compile::escalate_cost(ability), self.slot_of[at])
            else {
                continue;
            };
            let found = self.slots.iter().position(|slot| {
                slot.state.is_none()
                    && slot.clause.kind == ClauseKind::Keyword
                    && crate::compile::escalate_reads(slot.text, cost)
            });
            if let Some(slot) = found {
                self.slots[slot].state = Some(ClauseState::Reads { ability: at });
            } else if let Some(slot) = self.slot_of[at]
                && matches!(self.slots[slot].state, Some(ClauseState::Reads { .. }))
            {
                // The modes are written without the cost: with no Escalate line the cost reads nowhere.
                self.slots[slot].state = Some(ClauseState::Unwritten {
                    ability: at,
                    construct: "Spell (Escalate without its keyword line)".to_owned(),
                });
            }
        }
    }

    /// Tiered (CR 702.183): the spell that read its modes, each with a cost of its own and one chosen, stands for the
    /// keyword line.
    fn tiered(&mut self) {
        let Some(at) = (0..self.abilities.len())
            .find(|&at| self.slot_of[at].is_some() && tiered_spell(&self.abilities[at]))
        else {
            return;
        };
        if let Some(slot) = self
            .slots
            .iter()
            .position(|slot| slot.state.is_none() && slot.clause.text.trim() == "Tiered")
        {
            self.slots[slot].state = Some(ClauseState::Reads { ability: at });
        }
    }

    /// Equip with an option: the activated abilities that attach the Equipment stand for the one line of the text.
    fn equip_options(&mut self) {
        let abilities = self.abilities;
        for at in 0..abilities.len() {
            if self.taken[at] {
                continue;
            }
            let Some((line, count)) = crate::compile::equip_line(&abilities[at..]) else {
                continue;
            };
            if (at..at + count).any(|each| self.taken[each]) {
                continue;
            }
            let kinds = [
                ClauseKind::Keyword,
                ClauseKind::Static,
                ClauseKind::Activated,
            ];
            let Some(slot) = self.find_text(&kinds, &[line], None) else {
                continue;
            };
            self.settle(at, slot, ClauseState::Reads { ability: at });
            for later in at + 1..at + count {
                self.taken[later] = true;
                self.slot_of[later] = Some(slot);
                self.places[later] = Some(self.slots[slot].clause.span.start);
            }
        }
    }

    /// Whether the abilities from `at` on are the keywords, one after the other.
    fn run_reads(&self, at: usize, keywords: &[Keyword]) -> bool {
        !keywords.is_empty()
            && keywords.iter().enumerate().all(|(offset, keyword)| {
                matches!(
                    self.abilities.get(at + offset),
                    Some(Ability::Keyword(found)) if bare(found) == bare(keyword)
                ) && (offset == 0 || !self.taken[at + offset])
            })
    }

    /// A haunt creature's "When ~ enters or the creature it haunts dies, ..." is one sentence of two abilities: the
    /// enters trigger and the same trigger from exile when the haunted creature dies (CR 702.55).
    fn haunt_pairs(&mut self) {
        let abilities = self.abilities;
        for at in 1..abilities.len() {
            if self.taken[at - 1] || self.taken[at] {
                continue;
            }
            let written = haunt_pair_texts(&abilities[at - 1], &abilities[at]);
            if written.is_empty() {
                continue;
            }
            if let Some(slot) = self.find_text(&[ClauseKind::Triggered], &written, None) {
                self.settle(at - 1, slot, ClauseState::Reads { ability: at - 1 });
                self.taken[at] = true;
                self.slot_of[at] = Some(slot);
                self.places[at] = self.places[at - 1];
            }
        }
    }

    /// Two different abilities next to each other that write the same sentence are that one sentence of the card: an
    /// eminence trigger and the same trigger from the command zone, "You may look at the top card of your library and at
    /// face-down creatures you don't control any time."
    fn shared_pairs(&mut self) {
        let abilities = self.abilities;
        for at in 1..abilities.len() {
            if self.taken[at - 1] || self.taken[at] {
                continue;
            }
            let written = self.shared_texts(at);
            if written.is_empty() {
                continue;
            }
            if let Some(slot) = self.find_text(kinds_of(&abilities[at - 1]), &written, None) {
                self.settle(at - 1, slot, ClauseState::Reads { ability: at - 1 });
                self.taken[at] = true;
                self.slot_of[at] = Some(slot);
                self.places[at] = self.places[at - 1];
            }
        }
    }

    /// The two triggers of an eminence sentence, wherever they stand among the abilities, are written toward it as one.
    fn czi_eminence(&mut self) {
        let abilities = self.abilities;
        for (command, there) in abilities.iter().enumerate() {
            for (field, here) in abilities.iter().enumerate() {
                if self.taken[field] || self.taken[command] {
                    continue;
                }
                let Some(whole) = super::czi_eminence::from_both(here, there) else {
                    continue;
                };
                let slot = self
                    .open_slots(&[ClauseKind::Triggered])
                    .into_iter()
                    .find(|&slot| {
                        super::czi_eminence::anywhere(unflavored(&self.slots[slot]))
                            .is_some_and(|text| self.clx_reads(&whole, &text))
                    });
                if let Some(slot) = slot {
                    self.settle(field, slot, ClauseState::Reads { ability: field });
                    self.taken[command] = true;
                    self.slot_of[command] = Some(slot);
                    self.places[command] = self.places[field];
                }
            }
        }
    }

    /// Cleave: the keyword stands for its line when its cleaved spell writes the face's spell text without the words in
    /// square brackets, and differs from it otherwise.
    fn rmt0_cleave(&mut self) {
        let abilities = self.abilities;
        let Some((at, (line, cleaved))) = abilities
            .iter()
            .enumerate()
            .find_map(|(at, ability)| super::rmt0_cleave::cleave(ability).map(|found| (at, found)))
        else {
            return;
        };
        let Some(slot) = self.find_text(&[ClauseKind::Keyword], &[line], None) else {
            return;
        };
        let text = self.cleaved.join(" ");
        let written = crate::compile::written_variants(&cleaved);
        if !text.is_empty()
            && written
                .iter()
                .any(|variant| self.same(variant, stripped(&text)))
        {
            self.settle(at, slot, ClauseState::Reads { ability: at });
        } else {
            let wanted = written.first().cloned().unwrap_or_default();
            let state = ClauseState::Differs {
                ability: at,
                written: wanted,
            };
            self.settle(at, slot, state);
        }
    }

    /// Two triggers or two shields for either side of a fight are one sentence of the card ("blocks or becomes blocked
    /// by a creature", "dealt to and dealt by enchanted creature").
    fn either_way_pairs(&mut self) {
        let abilities = self.abilities;
        for at in 1..abilities.len() {
            if self.taken[at - 1] || self.taken[at] {
                continue;
            }
            let written = either_way_pair_texts(&abilities[at - 1], &abilities[at]);
            let kinds = kinds_of(&abilities[at - 1]);
            let slot = self
                .find_text(kinds, &written, None)
                .filter(|_| !written.is_empty())
                .or_else(|| self.pair_slot(at));
            if let Some(slot) = slot {
                self.settle(at - 1, slot, ClauseState::Reads { ability: at - 1 });
                self.taken[at] = true;
                self.slot_of[at] = Some(slot);
                self.places[at] = self.places[at - 1];
            }
        }
    }

    /// The open sentence that names the events of two adjacent triggers, each of which reads as it with its own.
    fn pair_slot(&self, at: usize) -> Option<usize> {
        let (first, second) = (&self.abilities[at - 1], &self.abilities[at]);
        let triggers = [first, second]
            .iter()
            .all(|ability| matches!(ability, Ability::Triggered { .. }));
        let mut open = self.open_slots(kinds_of(first)).into_iter();
        open.find(|&slot| triggers && cza_pair_says(first, second, unflavored(&self.slots[slot])))
    }

    /// Two statics under one condition are one sentence of the card.
    fn static_pairs(&mut self) {
        let abilities = self.abilities;
        self.r304b_static_triples();
        self.r4708_reveal_groups();
        for at in 1..abilities.len() {
            if self.taken[at - 1] || self.taken[at] {
                continue;
            }
            let written = static_pair_texts(&abilities[at - 1], &abilities[at]);
            if written.is_empty() {
                continue;
            }
            // Two activated abilities that differ in the counter their cost removes are one activated ability.
            let kind = match abilities[at] {
                Ability::Activated { .. } => ClauseKind::Activated,
                _ => ClauseKind::Static,
            };
            if let Some(slot) = self.find_text(&[kind], &written, None) {
                self.settle(at - 1, slot, ClauseState::Reads { ability: at - 1 });
                self.taken[at] = true;
                self.slot_of[at] = Some(slot);
                self.places[at] = self.places[at - 1];
            }
        }
        self.ep23_three_costs();
        // An additional cost and the spell's reduction for what it pays are one clause wherever the script lists them.
        for first in 0..abilities.len() {
            if self.taken[first] || !matches!(abilities[first], Ability::AdditionalCost { .. }) {
                continue;
            }
            for second in 0..abilities.len() {
                if self.taken[second]
                    || second == first
                    || !matches!(abilities[second], Ability::CostModifier { .. })
                {
                    continue;
                }
                let written = static_pair_texts(&abilities[first], &abilities[second]);
                if written.is_empty() {
                    continue;
                }
                if let Some(slot) = self.find_text(&[ClauseKind::Static], &written, None) {
                    self.settle(first, slot, ClauseState::Reads { ability: first });
                    self.taken[second] = true;
                    self.slot_of[second] = Some(slot);
                    self.places[second] = self.places[first];
                    break;
                }
            }
        }
    }

    /// A reveal of the first card drawn each turn and the one or two triggers on it that follow it are one line of the
    /// card (Primitive Etchings, Keranos).
    fn r4708_reveal_groups(&mut self) {
        let abilities = self.abilities;
        for at in 0..abilities.len() {
            for size in [3, 2] {
                let Some(group) = abilities.get(at..at + size) else {
                    continue;
                };
                if (at..at + size).any(|index| self.taken[index]) {
                    continue;
                }
                let written = r4708_reveal_group_texts(group);
                if written.is_empty() {
                    continue;
                }
                if let Some(slot) = self.find_text(&[ClauseKind::Static], &written, None) {
                    self.settle(at, slot, ClauseState::Reads { ability: at });
                    for later in at + 1..at + size {
                        self.taken[later] = true;
                        self.slot_of[later] = Some(slot);
                        self.places[later] = self.places[at];
                    }
                    break;
                }
            }
        }
    }

    /// Three adjacent rules of the attached permanent are one sentence of the card (Bound in Gold).
    fn r304b_static_triples(&mut self) {
        let abilities = self.abilities;
        for at in 2..abilities.len() {
            if self.taken[at - 2] || self.taken[at - 1] || self.taken[at] {
                continue;
            }
            let written =
                r304b_triple_texts(&abilities[at - 2], &abilities[at - 1], &abilities[at]);
            if written.is_empty() {
                continue;
            }
            if let Some(slot) = self.find_text(&[ClauseKind::Static], &written, None) {
                self.settle(at - 2, slot, ClauseState::Reads { ability: at - 2 });
                for later in [at - 1, at] {
                    self.taken[later] = true;
                    self.slot_of[later] = Some(slot);
                    self.places[later] = self.places[at - 2];
                }
            }
        }
    }

    /// An additional cost, the spell's reduction for what it pays and a second reduction of the spell are one clause
    /// wherever the script lists them (Dargo, the Shipwrecker).
    fn ep23_three_costs(&mut self) {
        let abilities = self.abilities;
        let free = |taken: &[bool], at: usize, cost: bool| {
            !taken[at]
                && if cost {
                    matches!(abilities[at], Ability::AdditionalCost { .. })
                } else {
                    matches!(abilities[at], Ability::CostModifier { .. })
                }
        };
        for first in 0..abilities.len() {
            if !free(&self.taken, first, true) {
                continue;
            }
            'pair: for second in 0..abilities.len() {
                if second == first || !free(&self.taken, second, false) {
                    continue;
                }
                for third in 0..abilities.len() {
                    if third == first || third == second || !free(&self.taken, third, false) {
                        continue;
                    }
                    let written =
                        ep23_three_texts(&abilities[first], &abilities[second], &abilities[third]);
                    if written.is_empty() {
                        continue;
                    }
                    if let Some(slot) = self.find_text(&[ClauseKind::Static], &written, None) {
                        self.settle(first, slot, ClauseState::Reads { ability: first });
                        for later in [second, third] {
                            self.taken[later] = true;
                            self.slot_of[later] = Some(slot);
                            self.places[later] = self.places[first];
                        }
                        break 'pair;
                    }
                }
            }
        }
    }

    /// The abilities a renderer writes as a clause, in the clauses of their kind. A line of Saga chapters is read by
    /// each of its chapters. A keyword a whole-wording table reads from a static sentence ("~ has ward {X}, where X is the
    /// number of experience counters you have.") stands for that sentence too.
    fn exact(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] {
                continue;
            }
            let written = self.written(at);
            if written.is_empty() {
                continue;
            }
            if matches!(ability, Ability::Spell { .. }) {
                for slot in self.c11f_spell_slots(&written, rolls_dice(ability)) {
                    self.settle(at, slot, ClauseState::Reads { ability: at });
                }
                continue;
            }
            let chapter = chapter_of(ability);
            let mut kinds = kinds_of(ability).to_vec();
            if matches!(ability, Ability::Keyword(_)) && !kinds.contains(&ClauseKind::Static) {
                kinds.push(ClauseKind::Static);
            }
            if let Some(slot) = self.find_text(&kinds, &written, chapter) {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// The blocks of a leveler, a Class or a Spacecraft: the abilities that work under a block's level stand for it.
    fn blocks(&mut self) {
        for slot in 0..self.slots.len() {
            let text = &self.slots[slot].clause.text;
            if self.slots[slot].state.is_some() || !is_block(text) {
                continue;
            }
            let Some(plan) = block_plan(text, self.creature_at) else {
                continue;
            };
            let free: Vec<usize> = (0..self.abilities.len())
                .filter(|&at| !self.taken[at])
                .collect();
            let Some(found) = blocks::read(&plan, self.abilities, &free) else {
                continue;
            };
            for &at in &found.claimed {
                self.taken[at] = true;
                self.slot_of[at] = Some(slot);
                self.places[at] = Some(self.slots[slot].clause.span.start);
            }
            for &at in &found.strays {
                self.taken[at] = true;
                self.strays.push(Stray {
                    face: self.face,
                    ability: at,
                    construct: blame::name(&self.abilities[at]),
                });
            }
            self.slots[slot].state = Some(found.state);
        }
    }

    /// The rows of the table of a die roll (`1—9 | ...`) stand for the ability of the clause before them when it rolls; a
    /// row is read back when it is the row of the table at its place, written as the line says.
    fn tables(&mut self) {
        for at in 1..self.slots.len() {
            if self.slots[at].state.is_some() || !is_die_row(&self.slots[at].clause.text) {
                continue;
            }
            let rolls = match &self.slots[at - 1].state {
                Some(
                    ClauseState::Reads { ability }
                    | ClauseState::Unwritten { ability, .. }
                    | ClauseState::Differs { ability, .. },
                ) => self.abilities.get(*ability).is_some_and(rolls_dice),
                _ => false,
            };
            if !rolls {
                continue;
            }
            let head = (0..at)
                .rev()
                .find(|&slot| !is_die_row(&self.slots[slot].clause.text))
                .unwrap_or(at - 1);
            let mut state = self.slots[at - 1].state.clone();
            if let (Some(ClauseState::Reads { ability }), Some(rows)) = (
                &self.slots[head].state,
                self.slots[head]
                    .state
                    .as_ref()
                    .and_then(|state| match state {
                        ClauseState::Reads { ability } => self.abilities.get(*ability),
                        _ => None,
                    })
                    .map(die_row_texts),
            ) {
                let text = &self.slots[at].clause.text;
                let wanted = rows.get(at - head - 1).map_or(&[][..], Vec::as_slice);
                if wanted.is_empty() {
                    state = Some(ClauseState::Unwritten {
                        ability: *ability,
                        construct: "die roll row (the effects of the row have no writer)"
                            .to_owned(),
                    });
                } else if !wanted
                    .iter()
                    .any(|written| same_written_text(written, text))
                {
                    let written = closest(wanted, text).unwrap_or_default();
                    state = Some(ClauseState::Differs {
                        ability: *ability,
                        written,
                    });
                }
            }
            if !matches!(state, Some(ClauseState::Reads { .. }))
                && let Some(ability) = self.czd_whole_roll(head)
            {
                state = Some(ClauseState::Reads { ability });
            }
            self.slots[at].state = state;
        }
    }

    /// The ability of a clause that rolls a die, when it is written toward that clause and all rows of its table together.
    fn czd_whole_roll(&self, head: usize) -> Option<usize> {
        let ClauseState::Reads { ability } = self.slots[head].state.as_ref()? else {
            return None;
        };
        let rows: Vec<usize> = (head + 1..self.slots.len())
            .take_while(|&row| is_die_row(&self.slots[row].clause.text))
            .collect();
        let text = format!("{}\n{}", unflavored(&self.slots[head]), self.joined(&rows));
        self.clx_reads(self.abilities.get(*ability)?, &text)
            .then_some(*ability)
    }

    /// An ability no wording equals is written toward each open clause of its kind, a spell toward its lines together.
    fn clx_toward(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] || matches!(ability, Ability::Manual { .. }) {
                continue;
            }
            if let Some(number) = chapter_of(ability) {
                if let Some(slot) = self.clx_chapter(ability, number) {
                    self.settle(at, slot, ClauseState::Reads { ability: at });
                }
                continue;
            }
            let mut kinds = kinds_of(ability).to_vec();
            // A line of a keyword the reader does not know may count as a statement.
            if matches!(ability, Ability::Keyword(_)) && !kinds.contains(&ClauseKind::Static) {
                kinds.push(ClauseKind::Static);
            }
            let mut open = self.open_slots(&kinds);
            open.retain(|&slot| !self.is_block_slot(slot));
            if matches!(ability, Ability::Spell { .. }) {
                if !open.is_empty() && self.clx_reads(ability, &self.joined(&open)) {
                    for slot in open {
                        self.settle(at, slot, ClauseState::Reads { ability: at });
                    }
                } else if rolls_dice(ability) {
                    self.czb_table(at, ability, &open);
                }
            } else if rolls_dice(ability) {
                self.czb_table(at, ability, &open);
            } else if let Some(slot) = (open.into_iter())
                .find(|&slot| self.clx_reads(ability, unflavored(&self.slots[slot])))
            {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// "You may cast this card from your graveyard using its blitz ability": the cost is the one the keyword of the card
    /// has, so an ability with another cost is not the one the line says.
    fn czb_own_way(&mut self) {
        let abilities = self.abilities;
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] || !matches!(ability, Ability::AltCast { .. }) {
                continue;
            }
            let Ok(cast) = serde_json::to_value(ability) else {
                continue;
            };
            let cast = &cast["AltCast"];
            let plain = cast.as_object().is_some_and(|fields| fields.len() == 3);
            let Some(way) = cast["way"].as_str().filter(|_| plain) else {
                continue;
            };
            let own = abilities.iter().any(|other| {
                matches!(other, Ability::Keyword(_))
                    && serde_json::to_value(other).is_ok_and(|keyword| {
                        !cast["cost"].is_null() && keyword["Keyword"][way] == cast["cost"]
                    })
            });
            if !own || cast["from"] != "Graveyard" {
                continue;
            }
            let line = format!(
                "You may cast this card from your graveyard using its {} ability.",
                way.to_lowercase()
            );
            let slot = (0..self.slots.len()).find(|&slot| {
                self.slots[slot].state.is_none() && self.same(&line, unflavored(&self.slots[slot]))
            });
            if let Some(slot) = slot {
                self.settle(at, slot, ClauseState::Reads { ability: at });
            }
        }
    }

    /// A line that says what several abilities do is told apart into a full sentence for each of them, and each sentence
    /// is the wording of one of the abilities left, every one of its own.
    fn czb_together(&mut self) {
        let abilities = self.abilities;
        for slot in 0..self.slots.len() {
            let kind = self.slots[slot].clause.kind;
            let free: Vec<usize> = (0..abilities.len())
                .filter(|&at| !self.taken[at] && kinds_of(&abilities[at]).contains(&kind))
                .filter(|&at| {
                    !matches!(abilities[at], Ability::Keyword(_) | Ability::Manual { .. })
                        && chapter_of(&abilities[at]).is_none()
                })
                .collect();
            if free.len() < 2 || self.slots[slot].state.is_some() || self.is_block_slot(slot) {
                continue;
            }
            let text = unflavored(&self.slots[slot]).to_owned();
            let mut known: HashMap<(usize, String), bool> = HashMap::new();
            let of_each = crate::compile::clw1_of_each_type(&text);
            let ways = super::czb_apart::apart(&text).into_iter().chain(of_each);
            let found = ways
                .filter(|way| way.len() <= free.len())
                .find_map(|way| self.czb_each_reads(&way, &free, &mut known))
                .or_else(|| self.czb_otherwise(&text, &free));
            for (count, &at) in found.iter().flatten().enumerate() {
                if count == 0 {
                    self.settle(at, slot, ClauseState::Reads { ability: at });
                } else {
                    self.taken[at] = true;
                    self.slot_of[at] = Some(slot);
                    self.places[at] = Some(self.slots[slot].clause.span.start);
                }
            }
        }
    }

    /// The abilities that read the sentences, one for each, or none when a sentence has no ability of its own.
    fn czb_each_reads(
        &mut self,
        told: &[String],
        free: &[usize],
        known: &mut HashMap<(usize, String), bool>,
    ) -> Option<Vec<usize>> {
        let Some((first, rest)) = told.split_first() else {
            return Some(Vec::new());
        };
        for (index, &at) in free.iter().enumerate() {
            let key = (at, first.clone());
            let reads = if let Some(&reads) = known.get(&key) {
                reads
            } else {
                let reads = self.czb_alone_reads(at, first);
                known.insert(key, reads);
                reads
            };
            if !reads {
                continue;
            }
            let mut left = free.to_vec();
            left.remove(index);
            if let Some(mut found) = self.czb_each_reads(rest, &left, known) {
                found.insert(0, at);
                return Some(found);
            }
        }
        None
    }

    /// Whether an ability reads a sentence as a clause of its own.
    fn czb_alone_reads(&mut self, at: usize, text: &str) -> bool {
        let written = self.written(at);
        written.iter().any(|variant| self.same(variant, text))
            || self.clx_reads(&self.abilities[at], text)
    }

    /// Two abilities for "... . Otherwise, ...": the second works while the condition of the first does not hold.
    fn czb_otherwise(&mut self, text: &str, free: &[usize]) -> Option<Vec<usize>> {
        let [first, second] = super::czb_apart::otherwise(text)?;
        for &at in free {
            let Some(when) = condition_of(&self.abilities[at]) else {
                continue;
            };
            if !self.czb_alone_reads(at, &first) {
                continue;
            }
            let denied = serde_json::json!({ "Not": when });
            let other = free.iter().copied().find(|&other| {
                other != at
                    && condition_of(&self.abilities[other]).as_ref() == Some(&denied)
                    && with_condition(&self.abilities[other], &when)
                        .is_some_and(|ability| self.clx_reads(&ability, &second))
            });
            if let Some(other) = other {
                return Some(vec![at, other]);
            }
        }
        None
    }

    /// An ability that rolls a die is written toward its line together with the rows of the table after it.
    fn czb_table(&mut self, at: usize, ability: &Ability, open: &[usize]) {
        let heads = open
            .iter()
            .filter(|&&slot| !is_die_row(&self.slots[slot].clause.text));
        let found = heads.copied().find_map(|head| {
            let rows = (head + 1..self.slots.len()).take_while(|&row| {
                self.slots[row].state.is_none() && is_die_row(&self.slots[row].clause.text)
            });
            let rows: Vec<usize> = rows.collect();
            let text = format!("{}\n{}", unflavored(&self.slots[head]), self.joined(&rows));
            self.clx_reads(ability, text.trim_end())
                .then_some((head, rows))
        });
        let Some((head, rows)) = found else {
            return;
        };
        for slot in std::iter::once(head).chain(rows) {
            self.settle(at, slot, ClauseState::Reads { ability: at });
        }
    }

    /// Whether an ability is written toward a text that names the attached object, outside quotes, as this face does.
    fn clx_reads(&self, ability: &Ability, text: &str) -> bool {
        let (word, noun) = &self.attachment;
        // "Enchanted permanent" is true of whatever an Aura enchants ("Enchant artifact or creature").
        let other = |kind: &str| {
            text.split('"').step_by(2).any(|part| {
                (*word != "equipped" && part.contains("quipped creature"))
                    || (*word == "equipped" || (*word == "enchanted" && kind != noun.as_str()))
                        && part.contains(&format!("nchanted {kind}"))
            })
        };
        let kinds = [
            "creature",
            "land",
            "artifact",
            "enchantment",
            "planeswalker",
        ];
        let named = kinds.iter().any(|kind| other(kind));
        let attached =
            || serde_json::to_string(ability).is_ok_and(|data| data.contains("\"Attached\""));
        if named && attached() {
            return false;
        }
        let itself = self
            .names
            .first()
            .and_then(|name| super::czd_own_name::as_itself(ability, name));
        clx_says(itself.as_ref().unwrap_or(ability), text)
    }

    /// A clause that joins static abilities stands for them together: each sentence it comes apart into is one of them.
    fn clread18_joined(&mut self) {
        let abilities = self.abilities;
        let free: Vec<usize> = (0..abilities.len())
            .filter(|&at| {
                !self.taken[at]
                    && matches!(
                        abilities[at],
                        Ability::Static { .. }
                            | Ability::Rule { .. }
                            | Ability::CostModifier { .. }
                            | Ability::Replacement { .. }
                    )
            })
            .collect();
        if free.len() < 2 {
            return;
        }
        for slot in self.open_slots(&[ClauseKind::Static]) {
            if self.is_block_slot(slot) {
                continue;
            }
            let text = unflavored(&self.slots[slot]).to_owned();
            for parts in joined_parts(&text) {
                let mut held: Vec<usize> = Vec::new();
                for part in &parts {
                    let ways = said_alike(part);
                    let one = free.iter().copied().find(|at| {
                        !self.taken[*at] && !held.contains(at) && {
                            let written = self.written(*at);
                            ways.iter().any(|way| {
                                written.iter().any(|variant| self.same(variant, way))
                                    || self.clx_reads(&abilities[*at], way)
                            })
                        }
                    });
                    let Some(at) = one else {
                        break;
                    };
                    held.push(at);
                }
                if held.len() < parts.len() {
                    continue;
                }
                held.sort_unstable();
                let first = held[0];
                self.settle(first, slot, ClauseState::Reads { ability: first });
                for &at in &held[1..] {
                    self.taken[at] = true;
                    self.slot_of[at] = Some(slot);
                    self.places[at] = self.places[first];
                }
                break;
            }
        }
    }

    /// The line that names the chapter of an ability and says what the ability does; another of its chapters may read it
    /// already.
    fn clx_chapter(&self, ability: &Ability, number: u32) -> Option<usize> {
        let numeral = crate::compile::classify::numeral(number)?;
        self.slots.iter().position(|slot| {
            matches!(slot.state, None | Some(ClauseState::Reads { .. }))
                && chapters(slot.clause).is_some_and(|numbers| numbers.contains(&number))
                && self.clx_reads(
                    ability,
                    &format!("{numeral} \u{2014} {}", stripped(slot.text)),
                )
        })
    }

    /// The abilities left take the next clause of their kind, as a mismatch or a construct without a writer.
    fn leftovers(&mut self) {
        let abilities = self.abilities;
        let mut alone = Vec::new();
        for (at, ability) in abilities.iter().enumerate() {
            if self.taken[at] {
                continue;
            }
            match self.choose(at, ability) {
                Choice::Pair(open) => {
                    let first = open[0];
                    let state = if self.is_block_slot(first) {
                        ClauseState::Unwritten {
                            ability: at,
                            construct: format!(
                                "level, Class or Station block ({})",
                                blame::name(ability)
                            ),
                        }
                    } else {
                        let joined = self.joined(&open);
                        let written = self.written(at);
                        let clause = &self.slots[first].clause.text;
                        unmatched_by(ability, at, &joined, clause, || written)
                    };
                    for &slot in &open {
                        self.settle(at, slot, state.clone());
                    }
                }
                Choice::Absorb(slot) => {
                    self.taken[at] = true;
                    self.slot_of[at] = Some(slot);
                    self.places[at] = Some(self.slots[slot].clause.span.start);
                }
                Choice::Alone => {
                    self.taken[at] = true;
                    alone.push(at);
                }
            }
        }
        for at in alone {
            if let Some(slot) = self.shared(at) {
                self.slot_of[at] = Some(slot);
                self.places[at] = Some(self.slots[slot].clause.span.start);
            } else {
                self.strays.push(Stray {
                    face: self.face,
                    ability: at,
                    construct: blame::name(&abilities[at]),
                });
            }
        }
    }

    /// The clause an ability next to `at` stands for that says the ability `at` too, in a sentence of its own.
    fn shared(&self, at: usize) -> Option<usize> {
        [at.checked_sub(1), at.checked_add(1)]
            .into_iter()
            .flatten()
            .filter_map(|near| Some((self.abilities.get(near)?, self.slot_of[near]?)))
            .find(|(near, slot)| {
                says_both(near, &self.abilities[at], &self.slots[*slot].clause.text)
            })
            .map(|(_, slot)| slot)
    }

    /// The clause of its kind that is no block, else a block no ability stands for yet, else the block of the ability
    /// before it, else none.
    fn choose(&self, at: usize, ability: &Ability) -> Choice {
        let own: Vec<usize> = self
            .open_slots(kinds_of(ability))
            .into_iter()
            .filter(|&slot| !self.is_block_slot(slot))
            .filter(|&slot| {
                !(matches!(ability, Ability::Spell { .. })
                    && rolls_dice(ability)
                    && is_die_row(&self.slots[slot].clause.text))
            })
            .collect();
        match (own.first(), matches!(ability, Ability::Spell { .. })) {
            (Some(_), true) => return Choice::Pair(own),
            (Some(&first), false) => return Choice::Pair(vec![first]),
            (None, _) => {}
        }
        if !matches!(ability, Ability::Keyword(_) | Ability::Spell { .. }) {
            let block = (0..self.slots.len())
                .find(|&slot| self.slots[slot].state.is_none() && self.is_block_slot(slot));
            if let Some(slot) = block {
                return Choice::Pair(vec![slot]);
            }
            let before = at
                .checked_sub(1)
                .and_then(|previous| self.slot_of[previous])
                .filter(|&slot| self.is_block_slot(slot));
            if let Some(slot) = before {
                return Choice::Absorb(slot);
            }
        }
        Choice::Alone
    }

    fn is_block_slot(&self, slot: usize) -> bool {
        is_block(&self.slots[slot].clause.text)
    }

    fn open_slots(&self, kinds: &[ClauseKind]) -> Vec<usize> {
        (0..self.slots.len())
            .filter(|&at| {
                self.slots[at].state.is_none() && kinds.contains(&self.slots[at].clause.kind)
            })
            .collect()
    }

    /// The clauses a spell ability reads as one text: its spell and modal lines, else those with the lines the compiler
    /// takes for statics ("Metalcraft — If you control three or more artifacts, exile that creature."), which a whole
    /// wording of the spell then has to name; or with a line the compiler takes for a trigger, the delayed trigger the spell
    /// sets up ("At the beginning of each of that player's upkeeps, ...", Ertai's Meddling), named the same way.
    fn c11f_spell_slots(&self, written: &[String], rolls: bool) -> Vec<usize> {
        let spell = [ClauseKind::Spell, ClauseKind::Modal];
        let wider = [ClauseKind::Spell, ClauseKind::Modal, ClauseKind::Static];
        let delayed = [ClauseKind::Spell, ClauseKind::Modal, ClauseKind::Triggered];
        for kinds in [&spell[..], &wider[..], &delayed[..]] {
            let mut open = self.open_slots(kinds);
            if rolls {
                // The rows of a die roll's table are read after the roll (`tables`).
                open.retain(|&slot| !is_die_row(&self.slots[slot].clause.text));
            }
            let joined = self.joined(&open);
            if written.iter().any(|variant| self.same(variant, &joined)) {
                return open;
            }
        }
        Vec::new()
    }

    fn joined(&self, slots: &[usize]) -> String {
        slots
            .iter()
            .map(|&at| self.slots[at].text)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Why an ability does not read back as its clause: the renderers write other text, or cannot write it.
pub(super) fn unmatched(ability: &Ability, at: usize, wanted: &str, clause: &str) -> ClauseState {
    unmatched_by(ability, at, wanted, clause, || lately::written(ability))
}

/// A clause whose ability only the stand-in writers word, and otherwise than printed, has no writer.
fn clread14_unworded(clause: &mut ClauseReport, abilities: &[Ability]) {
    if let ClauseState::Differs { ability: at, .. } = clause.state
        && let Some(ability) = abilities.get(at)
        && crate::compile::clread14_alone(ability)
    {
        clause.state = ClauseState::Unwritten {
            ability: at,
            construct: blame::construct(ability),
        };
    }
}

/// [`unmatched`] with the wordings of the ability from `written`, which is asked only for an ability no keyword.
fn unmatched_by(
    ability: &Ability,
    at: usize,
    wanted: &str,
    clause: &str,
    written: impl FnOnce() -> Rc<[String]>,
) -> ClauseState {
    if let Ability::Keyword(_) = ability {
        return match read_keyword(clause) {
            Some(other) => ClauseState::Differs {
                ability: at,
                written: format!("{other:?}"),
            },
            None => ClauseState::Unwritten {
                ability: at,
                construct: format!(
                    "{} (the keyword reader does not read this line)",
                    blame::name(ability)
                ),
            },
        };
    }
    match closest(&written(), wanted) {
        Some(written) => ClauseState::Differs {
            ability: at,
            written,
        },
        None => ClauseState::Unwritten {
            ability: at,
            construct: blame::construct(ability),
        },
    }
}

/// The sentence of a haunt creature's two abilities: `enters` is "When ~ enters, X" and `haunted` the same trigger from
/// exile on "the creature it haunts dies"; none for any other pair.
pub(crate) fn haunt_pair_texts(enters: &Ability, haunted: &Ability) -> Vec<String> {
    let (
        Ability::Triggered {
            when: first,
            intervening_if: None,
            limit: None,
            from: crate::refs::ZoneKind::Battlefield,
            targets,
            effects,
        },
        Ability::Triggered {
            when: second,
            intervening_if: None,
            limit: None,
            from: crate::refs::ZoneKind::Exile,
            targets: other_targets,
            effects: other_effects,
        },
    ) = (enters, haunted)
    else {
        return Vec::new();
    };
    let this = crate::refs::Selector::this();
    let haunts = crate::refs::Selector(vec![crate::refs::Pred::HauntedBy(crate::refs::Ref::This)]);
    let entering = matches!(first, TriggerPattern::ZoneChange { what, from: None, to: Some(crate::refs::ZoneKind::Battlefield) } if *what == this);
    let dying = matches!(second, TriggerPattern::ZoneChange { what, from: Some(crate::refs::ZoneKind::Battlefield), to: Some(crate::refs::ZoneKind::Graveyard) } if *what == haunts);
    if !entering || !dying || targets != other_targets || effects != other_effects {
        return Vec::new();
    }
    written_variants(enters)
        .into_iter()
        .filter_map(|text| {
            text.strip_prefix("When ~ enters, ")
                .map(|rest| format!("When ~ enters or the creature it haunts dies, {rest}"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: a row of the table of a die roll is told from other clauses by its range of totals and its bar, whatever the range looks like, and only an ability that rolls a die owns the rows after it; an ability is held to the words of the clause it stands for, also one it sharess clause; a keyword whose whole wording is a static sentence stands for that sentence; a spell ability reads a line the compiler takes for a static only when its wording names every line; what a source is attached to is named by the face (equipped for an Equipment, enchanted for an Aura), and the other word reads as another rule; a word that limits an ability (exhaust, power-up) is read with its limit alone; an ability whose sentence stands in the clause of the one beside it is part of that clause, and stray where the clause does not say it.
    use rstest::rstest;

    use super::*;

    fn paired(type_line: &str, oracle_text: &str, proposal: &str) -> Paired {
        let printed = PrintedCard {
            name: "Test Spell".into(),
            faces: vec![crate::support::PrintedFace {
                name: "Test Spell".into(),
                type_line: type_line.into(),
                oracle_text: oracle_text.into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let value = super::super::complete::read(proposal, "cards/test_spell.json")
            .expect("the proposal is a JSON object");
        let card = super::super::complete::parse(value, &printed, "cards/test_spell.json")
            .expect("the proposal parses");
        let clauses = crate::compile::compile(&printed).clauses;
        pair_card(&card, &clauses, &printed)
    }

    fn c11f_states(type_line: &str, oracle_text: &str, proposal: &str) -> Vec<ClauseState> {
        paired(type_line, oracle_text, proposal)
            .clauses
            .into_iter()
            .map(|clause| clause.state)
            .collect()
    }

    #[rstest]
    #[case::its_own(1, 1)]
    #[case::one_it_shares(2, 0)]
    #[case::none_so_the_last_before_it(3, 1)]
    fn an_ability_is_read_by_its_own_clause_or_the_one_it_shares(
        #[case] ability: usize,
        #[case] clause: usize,
    ) {
        let mut card = paired(
            "Creature",
            "Flying\nHaste",
            r#"{"faces":[{"abilities":[{"Keyword":"Flying"},{"Keyword":"Haste"}]}]}"#,
        );
        let starts: Vec<u32> = card
            .clauses
            .iter()
            .map(|clause| clause.span.start)
            .collect();
        card.places = vec![vec![
            Some(starts[0]),
            Some(starts[1]),
            Some(starts[0]),
            None,
        ]];
        let read = card.read_by(0, ability).map(|clause| clause.span.start);
        assert_eq!(read, Some(starts[clause]));
    }

    /// A permission no writer words, then the trigger of its use.
    const PERMISSION: &str = r#"{"faces":[{"abilities":[{"Rule":{"rule":{"MayCast":{"what":[{"Type":"Artifact"}],"from":"Library","play":true,"once":true,"any_turn":true}}}},{"Triggered":{"when":{"Did":{"action":"R8002UsedPermission","who":"You","what":["This"]}},"effects":[{"Draw":{}}]}}]}]}"#;

    /// What a card enters with when it was cast the other way, then that way.
    const OTHER_WAY: &str = r#"{"faces":[{"abilities":[{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"WithCounters":{"counter":"+1/+1","count":{"When":{"condition":{"CastWith":"Alternative"},"then":2,"otherwise":0}}}}}},{"AltCast":{"way":"Alternative","cost":"{W}{B}","from":"Graveyard"}}]}]}"#;

    /// The abilities of another object, then the mana for them.
    const ITS_ABILITIES: &str = r#"{"faces":[{"abilities":[{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Remembered":{"on":"This","slot":"chosen"}}}]}},{"Rule":{"rule":{"SpendManaAs":{"who":"You","spend_as":"AnyColor","abilities":["This"]}}}}]}]}"#;

    #[rstest]
    #[case::the_use_of_a_permission(
        PERMISSION,
        "Once each turn, you may cast an artifact spell from the top of your library. When you do, draw a card.",
        0
    )]
    #[case::the_use_of_a_permission_by_another(
        PERMISSION,
        "Once each turn, you may cast an artifact spell from the top of your library. When they do, draw a card.",
        1
    )]
    #[case::the_use_of_the_permission_of_each_player(
        &PERMISSION.replace(r#""who":"You","#, "").replace(r#"{"what":[{"Type""#, r#"{"who":"ActivePlayer","what":[{"Type""#),
        "During each player's turn, that player may cast an artifact spell from the top of their library. When they do, draw a card.",
        0
    )]
    #[case::the_use_of_the_permission_of_each_player_said_of_you(
        &PERMISSION.replace(r#""who":"You","#, ""),
        "Once each turn, you may cast an artifact spell from the top of your library. When you do, draw a card.",
        1
    )]
    #[case::a_permission_alone(
        PERMISSION,
        "Once each turn, you may cast an artifact spell from the top of your library.",
        1
    )]
    #[case::the_way_before_what_it_enters_with(
        OTHER_WAY,
        "You may cast this card from your graveyard by paying {W}{B} rather than paying its mana cost. If you do, it enters with two +1/+1 counters on it.",
        0
    )]
    #[case::no_way(
        OTHER_WAY,
        "This creature enters with two +1/+1 counters on it if you control a Swamp.",
        1
    )]
    #[case::the_mana_for_its_abilities(
        ITS_ABILITIES,
        "This creature has all activated abilities of the chosen permanent. You may spend mana as though it were mana of any color to activate those abilities.",
        0
    )]
    #[case::the_abilities_alone(
        ITS_ABILITIES,
        "This creature has all activated abilities of the chosen permanent.",
        1
    )]
    fn a_second_ability_belongs_to_the_clause_beside_it_that_says_it(
        #[case] proposal: &str,
        #[case] text: &str,
        #[case] strays: usize,
    ) {
        let found = paired("Creature", text, proposal);
        assert_eq!(found.strays.len(), strays, "{:?}", found.clauses);
        assert!(!matches!(found.clauses[0].state, ClauseState::Reads { .. }));
    }

    /// Tap, then an exile under Metalcraft (Dispatch): one spell ability of two lines, the second one a static's.
    const C11F_DISPATCH: &str = r#"{"faces":[{"abilities":[{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Tap":{"what":{"Target":0}}},{"If":{"condition":{"Compare":{"left":{"Count":[{"Type":"Artifact"},{"ControlledBy":"You"}]},"op":"Ge","right":3}},"then":[{"Exile":{"what":{"Target":0}}}]}}]}}]}]}"#;

    #[rstest]
    #[case::both_lines(
        "Tap target creature.\nMetalcraft \u{2014} If you control three or more artifacts, exile that creature.",
        true
    )]
    #[case::another_count(
        "Tap target creature.\nMetalcraft \u{2014} If you control four or more artifacts, exile that creature.",
        false
    )]
    #[case::the_first_line_alone("Tap target creature.", false)]
    fn c11f_a_spell_reads_a_static_line_only_whole(#[case] text: &str, #[case] reads: bool) {
        let states = c11f_states("Instant", text, C11F_DISPATCH);
        let all_read = states
            .iter()
            .all(|state| matches!(state, ClauseState::Reads { ability: 0 }));
        assert_eq!(all_read, reads, "{states:?}");
    }

    /// "Exhaust" and "Power-up" before a cost are rules, not flavor: how often the ability may be activated.
    #[rstest]
    #[case::power_up("Power-up", r#""limit":"PowerUp","#, true)]
    #[case::power_up_without_its_limit("Power-up", "", false)]
    #[case::power_up_as_an_exhaust("Power-up", r#""limit":"OncePerGame","#, false)]
    #[case::exhaust("Exhaust", r#""limit":"OncePerGame","#, true)]
    #[case::exhaust_without_its_limit("Exhaust", "", false)]
    #[case::exhaust_each_turn("Exhaust", r#""limit":"OncePerTurn","#, false)]
    fn the_word_of_a_limit_is_read_with_it(
        #[case] word: &str,
        #[case] limit: &str,
        #[case] reads: bool,
    ) {
        let text = format!(
            "{word} \u{2014} {{4}}{{R}}: Put a +1/+1 counter and a double strike counter on Test Spell."
        );
        let rules = format!(
            r#"{{"faces":[{{"abilities":[{{"Activated":{{"cost":"{{4}}{{R}}",{limit}"effects":[{{"PutCounters":{{"on":"This","counter":"+1/+1"}}}},{{"PutCounters":{{"on":"This","counter":{{"Other":"double strike"}}}}}}]}}}}]}}]}}"#
        );
        let states = c11f_states("Creature \u{2014} Hero", &text, &rules);
        let all_read = states
            .iter()
            .all(|state| matches!(state, ClauseState::Reads { ability: 0 }));
        assert_eq!(all_read, reads, "{states:?}");
    }

    const WARD_BY_COUNTERS: &str = r#"{"faces":[{"abilities":[{"Keyword":{"Ward":[{"GenericOf":{"Counters":{"on":"You","counter":{"Other":"experience"}}}}]}}]}]}"#;
    const ANNIHILATOR_BY_COUNTERS: &str = r#"{"faces":[{"abilities":[{"Keyword":{"Annihilator":{"Counters":{"on":"This","counter":"+1/+1"}}}}]}]}"#;

    #[rstest]
    #[case::ward(
        "Test Spell has ward {X}, where X is the number of experience counters you have.",
        WARD_BY_COUNTERS,
        true
    )]
    #[case::ward_of_another_counter(
        "Test Spell has ward {X}, where X is the number of energy counters you have.",
        WARD_BY_COUNTERS,
        false
    )]
    #[case::annihilator(
        "Test Spell has annihilator X, where X is the number of +1/+1 counters on it.",
        ANNIHILATOR_BY_COUNTERS,
        true
    )]
    #[case::annihilator_of_another_counter(
        "Test Spell has annihilator X, where X is the number of -1/-1 counters on it.",
        ANNIHILATOR_BY_COUNTERS,
        false
    )]
    fn a_keyword_stands_for_the_static_sentence_its_wording_is(
        #[case] text: &str,
        #[case] proposal: &str,
        #[case] reads: bool,
    ) {
        let states = c11f_states("Legendary Creature \u{2014} Elf", text, proposal);
        let read = matches!(states.as_slice(), [ClauseState::Reads { ability: 0 }]);
        assert_eq!(read, reads, "{states:?}");
    }

    /// An activated ability that pumps what the source is attached to (Demonspine Whip).
    const W16_PUMP: &str = r#"{"faces":[{"abilities":[{"Activated":{"cost":"{X}","effects":[{"Continuous":{"affected":"Attached","duration":"UntilEndOfTurn","mods":[{"ModifyPT":{"power":"X","toughness":0}}]}}]}}]}]}"#;

    #[rstest]
    #[case::equipment_equipped("Artifact \u{2014} Equipment", "Equipped", true)]
    #[case::equipment_enchanted("Artifact \u{2014} Equipment", "Enchanted", false)]
    #[case::aura_enchanted("Enchantment \u{2014} Aura", "Enchanted", true)]
    #[case::aura_equipped("Enchantment \u{2014} Aura", "Equipped", false)]
    #[case::other_card_equipped("Artifact", "Equipped", false)]
    #[case::other_card_enchanted("Artifact", "Enchanted", true)]
    fn w16_the_attached_object_is_named_by_the_face(
        #[case] type_line: &str,
        #[case] word: &str,
        #[case] reads: bool,
    ) {
        let text = format!("{{X}}: {word} creature gets +X/+0 until end of turn.");
        let states = c11f_states(type_line, &text, W16_PUMP);
        let read = states
            .iter()
            .all(|state| matches!(state, ClauseState::Reads { ability: 0 }));
        assert_eq!(read, reads, "{states:?}");
    }

    #[rstest]
    #[case::one_word("Enchant land\nEnchanted land is a 0/0 Elemental creature.", "land")]
    #[case::of_yours(
        "Enchant land you control\nEnchanted land is a 3/3 red Spirit creature.",
        "land"
    )]
    #[case::of_an_opponent(
        "Enchant creature an opponent controls\nEnchanted creature can't block.",
        "creature"
    )]
    #[case::two_kinds(
        "Enchant creature or planeswalker\nEnchanted permanent can't attack.",
        "creature"
    )]
    #[case::two_words(
        "Enchant nonland permanent\nEnchanted permanent doesn't untap.",
        "creature"
    )]
    fn ef1_the_enchanted_noun_leaves_out_its_controller(#[case] oracle: &str, #[case] noun: &str) {
        assert_eq!(enchanted_noun(oracle), noun);
    }

    const FIX27_GRANT: &str = r#"{"faces":[{"abilities":[{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"AddKeyword":"Lifelink"}]}}}],"condition":{"Matches":{"subject":"Attached","selector":[{"Subtype":"Equipment"}]}}}}]}]}"#;

    #[rstest]
    #[case::aura_grants_to_an_equipment("enchanted permanent", "it", "Equipped", "lifelink", true)]
    #[case::aura_grants_another_keyword(
        "enchanted permanent",
        "it",
        "Equipped",
        "deathtouch",
        false
    )]
    #[case::aura_names_its_own_object_equipped(
        "equipped creature",
        "it",
        "Equipped",
        "lifelink",
        false
    )]
    #[case::aura_gives_to_equipped_creature(
        "enchanted permanent",
        "equipped creature",
        "Equipped",
        "lifelink",
        false
    )]
    fn fix27_a_quoted_ability_keeps_its_own_attachment(
        #[case] subject: &str,
        #[case] holder: &str,
        #[case] word: &str,
        #[case] keyword: &str,
        #[case] reads: bool,
    ) {
        let type_line = "Enchantment \u{2014} Aura";
        let text = format!(
            "As long as {subject} is an Equipment, {holder} has \"{word} creature has {keyword}.\""
        );
        let states = c11f_states(type_line, &text, FIX27_GRANT);
        let read = states
            .iter()
            .all(|state| matches!(state, ClauseState::Reads { ability: 0 }));
        assert_eq!(read, reads, "{states:?}");
    }

    #[rstest]
    #[case::a_range("1—9 | Each player sacrifices a permanent of their choice.", true)]
    #[case::a_single_total("20 | Each opponent sacrifices two permanents.", true)]
    #[case::an_open_range("15+ | Scry X, then draw X cards.", true)]
    #[case::the_first_line_only("1—14 | Draw X cards.\nSecond line", true)]
    #[case::no_bar("1—9 Each player sacrifices a permanent.", false)]
    #[case::words_before_the_bar("Siege Monster — When this creature enters, roll a d20.", false)]
    #[case::no_range(" | Draw a card.", false)]
    #[case::a_name_before_the_bar("Level | 3", false)]
    fn rows_are_told_by_their_range_and_bar(#[case] text: &str, #[case] row: bool) {
        assert_eq!(is_die_row(text), row);
    }

    #[rstest]
    #[case::rolls(r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"RollDice":{"sides":4,"results":[{"from":1,"effects":[{"Draw":{}}]}]}}]}}"#, true)]
    #[case::inside_a_repeat(r#"{"Spell":{"effects":[{"RepeatEach":{"over":"EachPlayer","as":"p","effects":[{"RollDice":{"sides":6,"results":[{"from":1,"effects":[{"Draw":{}}]}]}}]}}]}}"#, true)]
    #[case::does_not_roll(r#"{"Spell":{"effects":[{"FlipCoin":{"win":[{"Draw":{}}]}}]}}"#, false)]
    fn an_ability_that_rolls_owns_the_rows(#[case] json: &str, #[case] rolls: bool) {
        let ability: Ability = serde_json::from_str(json).unwrap();
        assert_eq!(rolls_dice(&ability), rolls);
    }
}

#[cfg(test)]
mod c11g_stripped_tests {
    //! Goal: an ability word or the numerals of a chapter leave the clause, while the name of a mode on a later line stays.
    use rstest::rstest;

    use super::stripped;

    #[rstest]
    #[case::ability_word(
        "Landfall — Whenever a land you control enters, draw a card.",
        "Whenever a land you control enters, draw a card."
    )]
    #[case::chapter("I, II — Draw a card.", "Draw a card.")]
    #[case::gn1js3_chapter_name(
        "I, II — Heavenly Strike — Tap target creature.",
        "Tap target creature."
    )]
    #[case::gn1js3_chapter_quote(
        "II — This Saga gains \"Landfall — Whenever a land you control enters, create a 1/1 green Elf creature token.\"",
        "This Saga gains \"Landfall — Whenever a land you control enters, create a 1/1 green Elf creature token.\""
    )]
    #[case::gn1js3_chapter_sentence(
        "III — Draw a card. Modular — Scry 1.",
        "Draw a card. Modular — Scry 1."
    )]
    #[case::mode_name(
        "Choose one —\n• Disarm — Destroy target artifact.\n• Detonate — Draw a card.",
        "Choose one —\n• Disarm — Destroy target artifact.\n• Detonate — Draw a card."
    )]
    #[case::self_named("~ — Draw a card.", "~ — Draw a card.")]
    #[case::wf27_six_words(
        "A Thousand Souls Die Every Day — {T}, Sacrifice a creature: Add three mana of any one color.",
        "{T}, Sacrifice a creature: Add three mana of any one color."
    )]
    #[case::wf27_a_sentence(
        "When this creature enters, return target card to its owner's hand — {T}: Draw a card.",
        "When this creature enters, return target card to its owner's hand — {T}: Draw a card."
    )]
    #[case::no_dash("Draw a card.", "Draw a card.")]
    fn c11g_only_a_leading_word_is_stripped(#[case] text: &str, #[case] kept: &str) {
        assert_eq!(stripped(text), kept);
    }

    #[rstest]
    #[case::adamant(
        "Draw three cards. Adamant \u{2014} If at least three blue mana was spent to cast this spell, scry 3.",
        Some(
            "Draw three cards. If at least three blue mana was spent to cast this spell, scry 3."
        )
    )]
    #[case::two_words(
        "Draw a card. Spell mastery \u{2014} If X, scry 1.",
        Some("Draw a card. If X, scry 1.")
    )]
    #[case::next_clause(
        "Draw a card.\nDelirium \u{2014} If X, scry 1.",
        Some("Draw a card.\nIf X, scry 1.")
    )]
    #[case::leading_only("Raid \u{2014} When ~ enters, draw a card.", None)]
    // A mode's name on a later line, or a dash inside a sentence, stays.
    #[case::mode("Choose one \u{2014}\n\u{2022} Disarm \u{2014} Draw a card.", None)]
    #[case::lowercase("Draw a card. then \u{2014} scry 1.", None)]
    #[case::quoted("Draw a card. \"Hi \u{2014} there\"", None)]
    fn r7c_ability_words_of_later_sentences_are_flavor(
        #[case] text: &str,
        #[case] unworded: Option<&str>,
    ) {
        assert_eq!(
            crate::proposal::pairing::r7c_unworded(text).as_deref(),
            unworded
        );
    }
}

/// Whether the ability is a spell that chooses one of modes that each add a cost: a Tiered spell.
fn tiered_spell(ability: &Ability) -> bool {
    let Ability::Spell { effects, .. } = ability else {
        return false;
    };
    matches!(
        effects.as_slice(),
        [Effect::Modal { choose, mode_costs, modes, .. }]
            if choose.is_one() && !mode_costs.is_empty() && mode_costs.len() == modes.len()
    )
}

impl Pairer<'_> {
    /// The sentences both of the abilities at `at - 1` and `at` write, in the first one's order, when they are two
    /// different abilities of one kind; none for two equal abilities, which a card never prints as one sentence.
    fn shared_texts(&mut self, at: usize) -> Vec<String> {
        let (first, second) = (&self.abilities[at - 1], &self.abilities[at]);
        if first == second || kinds_of(first) != kinds_of(second) {
            return Vec::new();
        }
        let theirs = self.written(at);
        let theirs: HashSet<&str> = theirs.iter().map(String::as_str).collect();
        self.written(at - 1)
            .iter()
            .filter(|text| theirs.contains(text.as_str()))
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tiered_tests {
    //! Goal: only a spell that chooses exactly one of modes that each carry a cost is Tiered.
    use rstest::rstest;

    use super::tiered_spell;
    use crate::ability::Ability;

    const MODES: &str =
        r#""modes":[{"effects":[{"Draw":{}}]},{"effects":[{"GainLife":{"amount":2}}]}]"#;

    #[rstest]
    #[case::one_with_costs(r#""mode_costs":["{0}","{1}"],"#, true)]
    #[case::spree(r#""choose":{"min":1,"max":2},"mode_costs":["{1}","{1}"],"#, false)]
    #[case::no_costs("", false)]
    fn a_tiered_spell(#[case] fields: &str, #[case] tiered: bool) {
        let spell: Ability = serde_json::from_str(&format!(
            r#"{{"Spell":{{"effects":[{{"Modal":{{{fields}{MODES}}}}}]}}}}"#
        ))
        .unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(tiered_spell(&spell), tiered);
    }
}

#[cfg(test)]
mod shared_tests {
    //! Goal: two different abilities of one kind read as one sentence when both write it, and never two equal abilities or abilities without a common sentence.
    use rstest::rstest;

    use super::Pairer;
    use crate::ability::Ability;

    const VAMPIRE: &str = r#""when":{"SpellCast":{"what":[{"Subtype":"Vampire"},"Other"],"by":"You"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Vampire","colors":["Black"],"types":["Creature"],"subtypes":["Vampire"],"power":1,"toughness":1}}}}]"#;
    const TOP: &str = r#"{"Rule":{"rule":{"LookAtTopAnyTime":"You"}}}"#;
    const FACE_DOWN: &str = r#"{"Rule":{"rule":{"LookAtFaceDown":{"what":[{"Type":"Creature"},{"Not":{"ControlledBy":"You"}}]}}}}"#;
    const EMINENCE: &str = "Eminence — Whenever you cast another Vampire spell, if ~ is in the command zone or on the battlefield, create a 1/1 black Vampire creature token.";
    const HERE: &str = r#","if":{"Compare":{"left":{"Count":["This"]},"op":"Ge","right":1}}"#;
    const LENS: &str = "You may look at the top card of your library and at face-down creatures you don't control any time.";

    fn ability(json: &str) -> Ability {
        serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}"))
    }

    fn vampire(from: &str) -> String {
        format!(r#"{{"Triggered":{{{VAMPIRE}{from}}}}}"#)
    }

    #[rstest]
    #[case::eminence(vampire(HERE), vampire(r#","from":"Command""#), Some(EMINENCE))]
    #[case::eminence_that_asks_nothing(vampire(""), vampire(r#","from":"Command""#), None)]
    #[case::two_looks(TOP.to_owned(), FACE_DOWN.to_owned(), Some(LENS))]
    #[case::the_same_ability_twice(vampire(""), vampire(""), None)]
    #[case::nothing_in_common(TOP.to_owned(), vampire(""), None)]
    fn two_abilities_share_a_sentence(
        #[case] first: String,
        #[case] second: String,
        #[case] shared: Option<&str>,
    ) {
        let abilities = [ability(&first), ability(&second)];
        let mut pairer = Pairer::new(0, &abilities, &[], (None, Vec::new(), ("", String::new())));
        let found = pairer.shared_texts(1);
        match shared {
            Some(text) => assert!(found.iter().any(|found| found == text), "{found:?}"),
            None => assert!(found.is_empty(), "{found:?}"),
        }
    }
}

#[cfg(test)]
mod e14f_tests {
    //! Goal: a haunt creature's enters trigger and its trigger from exile on the haunted creature's death read as the one sentence "When ~ enters or the creature it haunts dies, ..." only when both do the same, and the trigger from exile alone reads as "When the creature ~ haunts dies".
    use rstest::rstest;

    use super::haunt_pair_texts;
    use crate::ability::Ability;
    use crate::compile::{same_text, written_variants};

    const DESTROY: &str = r#""targets":[{"what":{"Object":[{"Type":"Enchantment"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]"#;
    const ENTERS: &str = r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
    const HAUNTED: &str =
        r#"{"ZoneChange":{"what":[{"HauntedBy":"This"}],"from":"Battlefield","to":"Graveyard"}}"#;

    fn triggered(when: &str, from: &str, body: &str) -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{when},{from}{body}}}}}"#
        ))
        .unwrap_or_else(|error| panic!("{error}"))
    }

    #[rstest]
    #[case::the_same(DESTROY, r#""from":"Exile","#, true)]
    #[case::another_effect(r#""effects":[{"Draw":{}}]"#, r#""from":"Exile","#, false)]
    #[case::not_from_exile(DESTROY, "", false)]
    fn the_pair_is_one_sentence(#[case] second: &str, #[case] from: &str, #[case] same: bool) {
        let enters = triggered(ENTERS, "", DESTROY);
        let haunted = triggered(HAUNTED, from, second);
        let found = haunt_pair_texts(&enters, &haunted);
        let clause = "When ~ enters or the creature it haunts dies, destroy target enchantment.";
        assert_eq!(
            found.iter().any(|text| same_text(text, clause)),
            same,
            "{found:?}"
        );
    }

    #[test]
    fn the_trigger_from_exile_alone_names_the_haunted_creature() {
        let haunted = triggered(HAUNTED, r#""from":"Exile","#, DESTROY);
        let found = written_variants(&haunted);
        let clause = "When the creature ~ haunts dies, destroy target enchantment.";
        assert!(
            found.iter().any(|text| same_text(text, clause)),
            "{found:?}"
        );
    }
}

#[cfg(test)]
mod w19r_tests {
    //! Goal: the wording shown for a differing clause is the closest one that names the card as the clause does, so a card is "it" unless the clause says "he" or "she".
    use super::closest;

    fn owned(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    #[test]
    fn a_gendered_wording_is_shown_only_for_a_gendered_clause() {
        let variants = owned(&[
            "When ~ enters, she deals 1 damage.",
            "When ~ enters, it deals 1 damage.",
        ]);
        assert_eq!(
            closest(&variants, "When ~ enters, it deals 2 damage."),
            Some("When ~ enters, it deals 1 damage.".to_owned())
        );
        assert_eq!(
            closest(&variants, "When ~ enters, she deals 2 damage."),
            Some("When ~ enters, she deals 1 damage.".to_owned())
        );
    }

    #[test]
    fn nothing_is_shown_without_a_wording() {
        assert_eq!(closest(&[], "Draw a card."), None);
    }
}

#[cfg(test)]
mod written_tests {
    //! Goal: a pairing writes each ability once, whichever passes ask for its wordings, and they are the wordings the
    //! renderers write.
    use super::Pairer;
    use crate::ability::Ability;
    use crate::compile::written_variants;

    const DRAW: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Draw":{}}]}}"#;
    const GAIN: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"GainLife":{"amount":3}}]}}"#;

    #[test]
    fn the_shared_sentences_keep_the_wordings_for_the_other_passes() {
        let abilities: Vec<Ability> = [DRAW, GAIN]
            .iter()
            .map(|json| serde_json::from_str(json).unwrap_or_else(|error| panic!("{error}")))
            .collect();
        let mut pairer = Pairer::new(0, &abilities, &[], (None, Vec::new(), ("", String::new())));
        assert!(pairer.written.iter().all(Option::is_none));
        let shared = pairer.shared_texts(1);
        assert!(shared.is_empty(), "{shared:?}");
        for (at, ability) in abilities.iter().enumerate() {
            let kept = pairer.written[at].clone().unwrap_or_default();
            assert!(!kept.is_empty(), "{ability:?}");
            assert_eq!(*kept, *written_variants(ability));
            assert_eq!(pairer.written(at), kept);
        }
    }
}

#[cfg(test)]
mod cza_tests {
    //! Goal: what a sentence leaves to the printed card is checked against it: the size a defining ability does not
    //! say, and "that creature" for the card itself.

    use rstest::rstest;

    use super::{Ability, PrintedFace, cza_calls_itself_that, sized_as_printed, stripped};

    fn read(json: &str) -> Ability {
        serde_json::from_str(json).expect("an ability")
    }

    #[rstest]
    #[case::the_printed_side(r#"{"Count":["Tapped"]}"#, "3", true)]
    #[case::another_side(r#"{"Count":["Tapped"]}"#, "2", false)]
    #[case::power_said_only(r#"{"Count":["Tapped"]}"#, "0", false)]
    #[case::a_star_is_no_number(r#"{"Count":["Tapped"]}"#, "*", false)]
    fn the_side_left_alone_is_the_printed_one(
        #[case] power: &str,
        #[case] toughness: &str,
        #[case] fits: bool,
    ) {
        let ability = read(&format!(
            r#"{{"Static":{{"affected":"This","defining":true,"mods":[{{"SetPT":{{"power":{power},"toughness":3}}}}]}}}}"#
        ));
        let printed = PrintedFace {
            power: Some("*".to_owned()),
            toughness: Some(toughness.to_owned()),
            ..PrintedFace::default()
        };
        assert_eq!(sized_as_printed(&ability, &printed), fits);
    }

    #[test]
    fn an_ability_that_defines_nothing_is_not_measured() {
        let ability =
            read(r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":1,"toughness":1}}]}}"#);
        let printed = PrintedFace {
            toughness: Some("4".to_owned()),
            ..PrintedFace::default()
        };
        assert!(sized_as_printed(&ability, &printed));
    }

    const ITSELF: &str = r#"["This"]"#;
    const ANOTHER: &str = r#"[{"Type":"Creature"}]"#;

    #[rstest]
    #[case::itself(ITSELF, "Whenever ~ attacks, destroy that creature.", true)]
    #[case::it(ITSELF, "Whenever ~ attacks, destroy it.", false)]
    #[case::another(ANOTHER, "Whenever a creature attacks, destroy that creature.", false)]
    #[case::a_target(
        ITSELF,
        "Whenever ~ attacks, target player sacrifices that creature.",
        false
    )]
    fn that_creature_is_not_the_card_itself(
        #[case] what: &str,
        #[case] clause: &str,
        #[case] wrong: bool,
    ) {
        let ability = read(&format!(
            r#"{{"Triggered":{{"when":{{"Attacks":{{"what":{what}}}}},"effects":[{{"Destroy":{{"what":"Triggering"}}}}]}}}}"#
        ));
        assert_eq!(cza_calls_itself_that(&ability, clause), wrong);
    }

    const ASIDE: &str = r#"{"BecomesBlocked":{"what":[],"by":["This"]}}"#;

    #[rstest]
    #[case::what_the_token_blocks(ASIDE, false)]
    #[case::the_token_itself(r#"{"Attacks":{"what":["This"]}}"#, true)]
    fn that_creature_of_a_given_ability_is_what_it_is_about(
        #[case] when: &str,
        #[case] wrong: bool,
    ) {
        let ability = read(&format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],"to":"Battlefield"}}}},"effects":[{{"CreateToken":{{"token":{{"Custom":{{"name":"Illusion","types":["Creature"],"subtypes":["Illusion"],"power":0,"toughness":2,"abilities":[{{"Triggered":{{"when":{when},"effects":[{{"Continuous":{{"affected":"Triggering","mods":["DoesntUntap"],"duration":"NextUntapStep"}}}}]}}}}]}}}}}}}}]}}}}"#
        ));
        let clause = "When ~ enters, create a 0/2 blue Illusion creature token with \"Whenever this token blocks a creature, that creature doesn't untap during its controller's next untap step.\"";
        assert_eq!(cza_calls_itself_that(&ability, clause), wrong);
    }

    #[rstest]
    #[case::a_total("3 \u{2014} Destroy it.", "3 \u{2014} Destroy it.")]
    #[case::two_totals("1 or 2 \u{2014} Destroy it.", "1 or 2 \u{2014} Destroy it.")]
    #[case::a_title_with_its_name("~ My Love \u{2014} Draw a card.", "Draw a card.")]
    #[case::its_name_alone("~ \u{2014} Draw a card.", "~ \u{2014} Draw a card.")]
    #[case::words_of_a_rule(
        "Equip with ~ \u{2014} Draw a card.",
        "Equip with ~ \u{2014} Draw a card."
    )]
    #[case::an_ability_word("Landfall \u{2014} Draw a card.", "Draw a card.")]
    fn a_title_is_flavor_and_a_total_is_a_rule(#[case] text: &str, #[case] kept: &str) {
        assert_eq!(stripped(text), kept);
    }
}
