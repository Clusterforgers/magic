//! The oracle-text compiler: an imported card's text becomes rules data, and what the compiler
//! cannot read stays a `Manual` clause with its span (`docs/cards-dsl.md`, Compiler and Manual fallback).
//!
//! Six pure stages: `normalize` strips reminder text and the card's own name, `clauses` splits the
//! text, `classify` names each clause's shape, `keywords` reads keyword lines, `read` holds the
//! templates that read spell effects and mana abilities (with the renderer that checks them) and
//! `manual` leaves every other clause to the table.

mod bl1_keywords;
pub(crate) mod classify;
mod clauses;
mod clj2_others;
mod czd_named;
mod czg_aura;
mod czh_paid;
mod keywords;
mod linked;
mod manual;
mod normalize;
mod read;
use crate::seek::Seek as _;
pub(crate) use read::r116_is_reminder_token;
pub(crate) use read::{every_zone, spend_text, yours_in_every_zone};
pub use un34_sheets::sticker_keywords;
pub(crate) use un34_sheets::sticker_line;
mod tables;
mod un34_sheets;

use std::cell::RefCell;
use std::collections::BTreeSet;

use crate::ability::Ability;
use crate::card::{Card, Face, ImplStatus, Span};
use crate::keyword::Keyword;
use crate::modify::Modification;
use crate::support::{PrintedCard, PrintedFace, has_rules_text, oracle_fingerprint};

pub use classify::ClauseKind;
pub use classify::classify as classify_clause;
pub(crate) use clauses::word_block;
pub use keywords::hexproof_word;
pub use keywords::quality_word as protection_quality_word;
pub use keywords::read as read_keyword;
pub use keywords::read_all as read_keywords;
pub(crate) use keywords::split_items;
pub(crate) use read::clread14_alone;
pub(crate) use read::clw1_of_each_type;
pub use read::counts_targets;
/// The limits a text sets on the spell cast, set on the spell.
pub use read::mp1_spells::limited as mp1_limited;
pub use read::subtypes::{creature_types, plural_subtype, singular_subtype};
pub use read::{
    AskedPlace, BlockPlan, all_groups, asked_clause, block_plan, by_hand_event, champion_line,
    condition_text, counting_text, cza_calls_itself_that, cza_pair_says, die_row, die_row_texts,
    either_way_pair_texts, ep23_three_texts, equip_line, escalate_cost, escalate_reads,
    forecast_lines, form_text, keyword_grant, keyword_text, mode_line, r304b_triple_texts,
    r4708_reveal_group_texts, reinforce_line, render_ability, render_cost, render_cost_from,
    render_mode, render_variants, rules_words, same_text, same_written_text, static_pair_texts,
    subject_group, table_words, target_phrases, without_header, written_variants, written_within,
};
pub use read::{ClxReach, clx_says, clx_walk, czc_try_words};

/// Reads a dungeon room's text as a clause of this kind, with no face of its own.
pub fn w11d_room_clause(text: &str, kind: ClauseKind) -> Option<Ability> {
    read::clause_with(text, kind, false, &read::Own::default())
}

/// One clause of a face's oracle text, read or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    /// The face, as an index into the card's faces.
    pub face: usize,
    /// Where the clause lies in the face's imported oracle text.
    pub span: Span,
    /// The clause as the compiler saw it: reminder text removed and the card's name as `~`.
    pub text: String,
    /// Its shape.
    pub kind: ClauseKind,
    /// Whether the compiler turned it into rules; otherwise it is a `Manual` ability.
    pub read: bool,
    /// A spell line that reads on its own while another line of the same spell does not: the spell is one ability that
    /// reads whole or not at all, so the other line holds the card back, not this one.
    pub held_by_others: bool,
}

/// What the compiler made of one card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compiled {
    /// The rules, or `None` when no face has rules text once reminder text is removed, or the data
    /// cannot hold the card (over four faces, or two faces with one name).
    pub card: Option<Card>,
    /// Every clause of every face in text order, read or not, for the coverage report.
    pub clauses: Vec<Clause>,
}

/// Compiles an imported card: every clause is read or left to the table as a `Manual` ability.
///
/// The status is `Full` when every clause is read, `Partial` when some are, and `Manual` (no
/// abilities) when none is. Every face of a `Full` or `Partial` card carries the fingerprint of its text.
pub fn compile(printed: &PrintedCard) -> Compiled {
    let kept = LAST.with_borrow(|last| {
        last.as_ref()
            .filter(|(card, _)| card == printed)
            .map(|(_, compiled)| compiled.clone())
    });
    if let Some(compiled) = kept {
        return compiled;
    }
    let compiled = compile_among(printed, None);
    LAST.set(Some((printed.clone(), compiled.clone())));
    compiled
}

thread_local! {
    /// The card [`compile`] read last on this thread and what it made of it: the checker compiles a card, then reads
    /// its rules back against the same clauses (`proposal::differing`), which compiles it again.
    static LAST: RefCell<Option<(PrintedCard, Compiled)>> = const { RefCell::new(None) };
}

/// Compiles an imported card among the cards `known` (their lowercase names) when the library is at hand: a "Partner
/// with" that names no known card has no partner to find, so its line is left to the table. Without `known` every
/// name stands.
pub fn compile_among(printed: &PrintedCard, known: Option<&BTreeSet<String>>) -> Compiled {
    let mut listed = Vec::new();
    let mut faces = Vec::with_capacity(printed.faces.len());
    for (index, shown) in printed.faces.iter().enumerate() {
        faces.push(Face {
            name: shown.name.clone(),
            oracle_fingerprint: oracle_fingerprint(&shown.oracle_text),
            abilities: crate::dk1c5_rooms::dk1c5_this_door(
                read_face(index, shown, known, &mut listed),
                index,
            )
            .into_iter()
            .map(|ability| {
                read::mp1_spells::limited(&ability, &shown.oracle_text).unwrap_or(ability)
            })
            .map(|ability| clj2_others::others(&ability).unwrap_or(ability))
            .collect(),
        });
    }
    let card = build(printed, faces, &mut listed);
    Compiled {
        card,
        clauses: listed,
    }
}

/// A clause of a face, before its ability is placed.
struct Pending {
    span: Span,
    text: String,
    kind: ClauseKind,
    /// The ability it is read into; none for a clause left to the table and for a spell line
    /// that belongs to the spell ability of an earlier line.
    ability: Option<Ability>,
    read: bool,
    /// The abilities after the first that the clause reads into (a level block reads into several).
    more: Vec<Ability>,
    /// Its reminder text explains a counter, so the reading would lose what the counter does.
    reminds_counter: bool,
    /// A spell line that reads on its own while the spell does not read whole (`Clause::held_by_others`).
    held: bool,
}

/// The abilities of one face; its clauses are appended to `listed`.
///
/// The spell clauses of an instant or sorcery are one `Spell` ability (the engine resolves the
/// first one of a face): read together when every one of them reads, left to the table otherwise.
fn read_face(
    index: usize,
    shown: &PrintedFace,
    known: Option<&BTreeSet<String>>,
    listed: &mut Vec<Clause>,
) -> Vec<Ability> {
    let partners = Partners::of(shown, known);
    let cleave = is_cleave(shown);
    let text = if cleave {
        normalize::normalize_cleave(&shown.oracle_text, &own_names(shown))
    } else {
        normalize::normalize(&shown.oracle_text, &own_names(shown))
    };
    let (spell, aura) = (is_spell(shown), is_aura(shown));
    let walker = is_planeswalker(shown);
    let x_free = shown.mana_cost.contains("{X}") || shown.oracle_text.lines().any(counts_x);
    let own = own_face(shown);
    let sheet = un34_sheets::is_sheet(shown);
    let mut pending = Vec::new();
    for raw in clauses::split(&text) {
        let clause_text = un34_sheets::current_clause(sheet, text.slice(raw.range.clone()));
        let Some(span) = text.span(raw.range, raw.ends_line) else {
            continue;
        };
        let mut kind = classify::classify(&clause_text, spell);
        if is_unread_keyword_line(&clause_text, kind, x_free, &own) {
            kind = ClauseKind::Keyword;
        }
        let reminds_counter = kind != ClauseKind::Keyword
            && span
                .slice(&shown.oracle_text)
                .is_some_and(normalize::reminder_mentions_counter);
        let sticker = |(tickets, rest)| {
            un34_sheets::sticker(tickets, rest, |rest| {
                read_sticker_rest(rest, reminds_counter, x_free, (&own, partners))
            })
        };
        // A loyalty cost on a face that is no planeswalker is a line of the card's own, not an ability.
        let (ability, more) = if let Some(line) = un34_sheets::sheet_line(sheet, &clause_text) {
            kind = ClauseKind::Static;
            (sticker(line), Vec::new())
        } else if kind == ClauseKind::Loyalty && !walker {
            (None, Vec::new())
        } else {
            read_clause(
                &clause_text,
                kind,
                (aura, reminds_counter),
                x_free,
                (&own, partners),
            )
        };
        pending.push(Pending {
            span,
            text: clause_text,
            kind,
            read: ability.is_some(),
            ability,
            more,
            reminds_counter,
            held: false,
        });
    }
    let has_spell_lines = read_spell_lines(&mut pending, x_free, &own);
    if cleave {
        fill_cleave(&mut pending, shown, x_free, &own);
    }
    if spell && !has_spell_lines {
        // The modes of an instant or sorcery are its whole spell ability when no other line is.
        let mut modals = pending
            .iter_mut()
            .filter(|clause| clause.kind == ClauseKind::Modal);
        if let (Some(only), None) = (modals.next(), modals.next())
            && !only.reminds_counter
        {
            only.ability = read::clause_with(&only.text, ClauseKind::Modal, x_free, &own);
            only.read = only.ability.is_some();
        }
    }
    mo1_escalate(&mut pending);
    tables::attach(&mut pending, x_free, &own);
    give_backup(&mut pending);
    linked::exile_pair(&mut pending);
    czh_paid::named_way(&mut pending);
    let mut abilities = if sheet {
        un34_sheets::free_stickers(&shown.name)
    } else {
        Vec::new()
    };
    for clause in pending {
        match clause.ability {
            Some(ability) => {
                abilities.push(ability);
                abilities.extend(clause.more);
            }
            None if !clause.read => abilities.push(manual::manual(clause.kind, clause.span)),
            None => {}
        }
        listed.push(Clause {
            face: index,
            span: clause.span,
            text: clause.text,
            kind: clause.kind,
            read: clause.read,
            held_by_others: clause.held,
        });
    }
    abilities
}

/// A choice of modes widened when "this spell's additional cost was paid" stays unread while no optional additional cost
/// of the face is read (Pyrrhic Strike's "you may blight 2"): the condition would ask about a cost the card never offers.
fn mo1_paid_needs_cost(pending: &mut [Pending]) {
    let offered = pending.iter().any(|clause| {
        matches!(
            clause.ability,
            Some(
                Ability::AdditionalCost {
                    required: false,
                    ..
                } | Ability::Keyword(Keyword::Macro { .. })
            )
        )
    });
    if offered {
        return;
    }
    for clause in pending.iter_mut() {
        let asks = clause.ability.as_ref().is_some_and(|ability| {
            serde_json::to_string(ability)
                .is_ok_and(|json| json.contains("\"Modal\"") && json.contains("AdditionalCostPaid"))
        });
        if asks {
            clause.ability = None;
            clause.read = false;
        }
    }
}

/// Escalate (CR 702.120): the keyword line "Escalate {1}" is the cost the face's one read choice of more than one mode
/// adds for each mode beyond the first; the line reads into that spell, and stays unread without one.
fn mo1_escalate(pending: &mut [Pending]) {
    mo1_paid_needs_cost(pending);
    let Some((line, cost)) = pending.iter().enumerate().find_map(|(at, clause)| {
        let unread = clause.kind == ClauseKind::Keyword && !clause.read;
        unread
            .then(|| read::escalate_line_cost(&clause.text))
            .flatten()
            .map(|cost| (at, cost))
    }) else {
        return;
    };
    let mut spells = pending
        .iter_mut()
        .filter_map(|clause| match &mut clause.ability {
            Some(Ability::Spell { effects, .. }) if clause.read => Some(effects),
            _ => None,
        });
    let (Some(effects), None) = (spells.next(), spells.next()) else {
        return;
    };
    let [
        crate::effect::Effect::Modal {
            choose,
            extra_mode_cost: extra @ None,
            mode_costs,
            ..
        },
    ] = effects.as_mut_slice()
    else {
        return;
    };
    let several = !matches!(&choose.max, Some(crate::value::Amount::Fixed(1)));
    if !several || !mode_costs.is_empty() {
        return;
    }
    *extra = Some(cost);
    if let Some(clause) = pending.get_mut(line) {
        clause.read = true;
    }
}

/// The ability of a sticker line after its tickets, read as a line of its own; a run of keywords ("Vigilance, reach")
/// reads item by item, as a keyword line does.
fn read_sticker_rest(
    rest: &str,
    reminds_counter: bool,
    x_free: bool,
    (own, partners): (&read::Own, Partners<'_>),
) -> (Option<Ability>, Vec<Ability>) {
    let mut kind = classify::classify(rest, false);
    if is_unread_keyword_line(rest, kind, x_free, own) {
        kind = ClauseKind::Keyword;
    }
    let Some(items) =
        keywords::split_items(rest).filter(|items| kind == ClauseKind::Keyword && items.len() > 1)
    else {
        return read_clause(
            rest,
            kind,
            (false, reminds_counter),
            x_free,
            (own, partners),
        );
    };
    let chars: Vec<char> = rest.chars().collect();
    let mut read = Vec::new();
    for item in items {
        let item: String = chars.get(item).unwrap_or_default().iter().collect();
        match read_clause(&item, kind, (false, false), x_free, (own, partners)) {
            (Some(keyword), more) if more.is_empty() => read.push(keyword),
            _ => return (None, Vec::new()),
        }
    }
    let mut read = read.into_iter();
    (read.next(), read.collect())
}

/// Whether the face has cleave (CR 702.148): its spell reads with the words in square brackets and its keyword without.
fn is_cleave(shown: &PrintedFace) -> bool {
    shown
        .oracle_text
        .lines()
        .any(|line| line.starts_with("Cleave "))
}

/// The spell lines of a cleave face as they read without the words in square brackets, its names as `~`; none for a face
/// without cleave.
pub(crate) fn cleaved_lines(shown: &PrintedFace) -> Vec<String> {
    if !is_cleave(shown) {
        return Vec::new();
    }
    let cleaved = normalize::normalize(
        &normalize::without_bracketed(&shown.oracle_text),
        &own_names(shown),
    );
    clauses::split(&cleaved)
        .into_iter()
        .map(|raw| cleaved.slice(raw.range))
        .filter(|line| classify::classify(line, true) == ClauseKind::Spell)
        .collect()
}

/// Gives the cleave keyword the spell ability as it reads without the words in square brackets; a card whose cleaved text
/// does not read leaves the keyword to the table.
fn fill_cleave(pending: &mut [Pending], shown: &PrintedFace, x_free: bool, own: &read::Own) {
    let Some(clause) = pending.iter_mut().find(|clause| {
        matches!(
            &clause.ability,
            Some(Ability::Keyword(Keyword::Cleave { .. }))
        )
    }) else {
        return;
    };
    let lines = cleaved_lines(shown);
    let x_free = x_free || shown.oracle_text.contains("Cleave {X}");
    let read = (!lines.is_empty())
        .then(|| read::clause_with(&lines.join("\n"), ClauseKind::Spell, x_free, own))
        .flatten();
    if let (Some(read), Some(Ability::Keyword(Keyword::Cleave { spell, .. }))) =
        (read, &mut clause.ability)
    {
        **spell = read;
    } else {
        clause.ability = None;
        clause.read = false;
    }
}

/// The names a "Partner with" line may use: the card's own and those of the cards the library holds.
#[derive(Clone, Copy)]
struct Partners<'a> {
    own: &'a str,
    known: Option<&'a BTreeSet<String>>,
}

impl<'a> Partners<'a> {
    /// The names for a face among the cards `known`, when the library is at hand.
    fn of(face: &'a PrintedFace, known: Option<&'a BTreeSet<String>>) -> Self {
        Partners {
            own: &face.name,
            known,
        }
    }

    /// The keyword as the card names its partner: "Partner with itself" names the card (a commander deck holds two of
    /// it, CR 702.124), and a name no card bears ("Partner with Knight") is no partner, so its line is left to the table.
    fn named(self, keyword: Keyword) -> Option<Keyword> {
        let Keyword::PartnerWith(name) = keyword else {
            return Some(keyword);
        };
        let name = if name.eq_ignore_ascii_case("itself") {
            self.own.to_owned()
        } else {
            name
        };
        self.known
            .is_none_or(|known| known.contains(&name.to_lowercase()))
            .then_some(Keyword::PartnerWith(name))
    }
}

/// The ability a clause reads into, and the abilities after it that the same clause reads into (a level block reads into
/// one ability for each of its lines). `aura` says whether the face is an Aura and `reminds_counter` whether the
/// reminder text of the clause explains a counter, which the reading would lose.
fn read_clause(
    text: &str,
    kind: ClauseKind,
    (aura, reminds_counter): (bool, bool),
    x_free: bool,
    (own, partners): (&read::Own, Partners<'_>),
) -> (Option<Ability>, Vec<Ability>) {
    // A wording of the r47-05 table reads whole whatever its kind and reminder text.
    if let Some(found) = read::r4705_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6401_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6701_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6501_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6503_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6600_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6602_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6603_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::r6700_whole(text) {
        return (Some(found), Vec::new());
    }
    if let Some(found) = read::un34s_whole(text) {
        return (Some(found), Vec::new());
    }
    match kind {
        ClauseKind::Keyword => {
            // `check_printed` accepts Enchant on an Aura only.
            let mut keywords = keywords::read_all(text)
                .unwrap_or_default()
                .into_iter()
                .filter(|keyword| aura || !matches!(keyword, Keyword::Enchant(_)))
                .filter_map(|keyword| partners.named(keyword))
                .map(Ability::Keyword);
            (keywords.next(), keywords.collect())
        }
        ClauseKind::Static
            if text.starts_with("LEVEL ")
                || clauses::is_station_block(text)
                || clauses::is_class_block(text)
                || clauses::word_block(text).is_some() =>
        {
            let block = if text.starts_with("LEVEL ") {
                read::level_block(text, x_free, own)
            } else if clauses::word_block(text).is_some() {
                read::word_block(text, x_free, own)
            } else if clauses::is_class_block(text) {
                read::class_block(text, x_free, own)
            } else {
                read::station_block(text, x_free, own)
            };
            let mut block = block.unwrap_or_default().into_iter();
            (block.next(), block.collect())
        }
        ClauseKind::Triggered if !reminds_counter && read::is_visit_line(text) => {
            (read::visit_block(text, x_free, own), Vec::new())
        }
        ClauseKind::Triggered if !reminds_counter && is_chapter_line(text) => {
            let mut block = read::chapter_block(text, x_free, own)
                .unwrap_or_default()
                .into_iter();
            (block.next(), block.collect())
        }
        ClauseKind::Triggered
        | ClauseKind::Activated
        | ClauseKind::Loyalty
        | ClauseKind::Static
            if !reminds_counter =>
        {
            match read::clause_with(text, kind, x_free, own) {
                // Two statics in one sentence after one condition read into two abilities.
                None if kind == ClauseKind::Static => {
                    let mut pair = read::static_pair(text, x_free, own)
                        .unwrap_or_default()
                        .into_iter();
                    (pair.next(), pair.collect())
                }
                Some(ability) if kind == ClauseKind::Loyalty && stays_unsaid(text, &ability) => {
                    (None, Vec::new())
                }
                Some(ability) if czd_named::mistaken(text, &ability) => {
                    (czd_named::said_of_the_giver(text, &ability), Vec::new())
                }
                Some(ability) if aura => (Some(czg_aura::beside_the_host(ability)), Vec::new()),
                single => (single, Vec::new()),
            }
        }
        _ => (None, Vec::new()),
    }
}

/// Whether a planeswalker that becomes a creature keeps its card type in the reading though the text does not say that
/// it is still a planeswalker (CR 205.1a).
fn stays_unsaid(text: &str, ability: &Ability) -> bool {
    let becomes = text.contains("becomes a") && !text.contains("still a planeswalker");
    becomes
        && !text.contains("artifact creature")
        && serde_json::to_string(ability).is_ok_and(|rules| {
            rules.contains(r#""affected":"This""#) && rules.contains(r#"{"AddType":"Creature"}"#)
        })
}

/// The chapter numbers a Saga line opens with ("II, III — ..." is 2 and 3), or none for another line.
pub fn chapter_numbers(line: &str) -> Option<Vec<u32>> {
    classify::chapter(line).map(|(numbers, _)| numbers)
}

/// Whether the clause is a Saga chapter line ("I — ...", "II, III — ...").
fn is_chapter_line(text: &str) -> bool {
    text.lines()
        .next()
        .is_some_and(|head| classify::chapter(head).is_some())
}

/// Leaves the cost modifiers that count targets ("for each target beyond the first") to the table.
fn unread_target_counts(pending: &mut [Pending], spell_unread: bool) {
    for clause in pending {
        if matches!(&clause.ability, Some(Ability::CostModifier { per, .. }) if read::counts_targets(per))
        {
            clause.ability = None;
            clause.read = false;
            clause.held = spell_unread;
        }
    }
}

/// Reads the spell lines of a face as one `Spell` ability, which the first of them carries; whether the face has any
/// spell line. When the spell does not read whole, the costs that count its targets wait for it and the lines that read
/// alone are held back by the others.
fn read_spell_lines(pending: &mut [Pending], x_free: bool, own: &read::Own) -> bool {
    // An ability word before a dash ("Threshold — ") is flavor: the line reads without it.
    let lines: Vec<&str> = pending
        .iter()
        .filter(|clause| clause.kind == ClauseKind::Spell)
        .map(|clause| {
            let text = clause.text.as_str();
            text.get(classify::ability_word_len(text).unwrap_or(0)..)
                .unwrap_or(text)
        })
        .collect();
    let spell_text = lines.join("\n");
    let counter_explained = pending
        .iter()
        .any(|clause| clause.kind == ClauseKind::Spell && clause.reminds_counter);
    let spell_ability = if spell_text.is_empty() || counter_explained {
        None
    } else {
        read::clause_with(&spell_text, ClauseKind::Spell, x_free, own)
    };
    // A cost that counts targets needs the targets of the spell ability beside it: without them it is left to the table.
    let has_targets = spell_ability
        .as_ref()
        .is_some_and(|ability| !ability.targets().is_empty());
    if !has_targets {
        unread_target_counts(pending, !spell_text.is_empty() && spell_ability.is_none());
    }
    if spell_ability.is_none() && !counter_explained {
        hold_back_by_unread_lines(pending, x_free, own);
    }
    if let Some(ability) = spell_ability {
        let mut ability = Some(ability);
        for clause in pending
            .iter_mut()
            .filter(|clause| clause.kind == ClauseKind::Spell)
        {
            clause.read = true;
            clause.ability = ability.take();
        }
    }
    !spell_text.is_empty()
}

/// The spell lines of a spell that does not read whole: a line that reads on its own is held back by the others (the
/// report names the lines that do not read). When every line reads on its own, the fault lies in how they join, and
/// none is held.
fn hold_back_by_unread_lines(pending: &mut [Pending], x_free: bool, own: &read::Own) {
    let mut alone = pending
        .iter()
        .filter(|clause| clause.kind == ClauseKind::Spell)
        .map(|clause| read::clause_with(&clause.text, ClauseKind::Spell, x_free, own).is_some())
        .collect::<Vec<_>>();
    if alone.iter().all(|reads| *reads) {
        return;
    }
    alone.reverse();
    for clause in pending
        .iter_mut()
        .filter(|clause| clause.kind == ClauseKind::Spell)
    {
        clause.held = alone.pop().unwrap_or(false);
    }
}

/// Backup lists the abilities that follow it on the face (the other backups aside), which its target gains: a backup
/// followed by a clause left to the table, or by an ability that cannot be granted, is left to the table too.
fn give_backup(pending: &mut [Pending]) {
    for at in 0..pending.len() {
        if !matches!(
            pending[at].ability,
            Some(Ability::Keyword(Keyword::Backup { .. }))
        ) {
            continue;
        }
        let mut listed = Vec::new();
        let mut all_read = true;
        for clause in &pending[at + 1..] {
            match &clause.ability {
                Some(Ability::Keyword(Keyword::Backup { .. })) => {}
                Some(ability) if can_be_granted(ability) => listed.push(ability.clone()),
                _ => all_read = false,
            }
        }
        if all_read {
            if let Some(Ability::Keyword(Keyword::Backup { abilities, .. })) =
                &mut pending[at].ability
            {
                *abilities = listed;
            }
        } else {
            pending[at].ability = None;
            pending[at].read = false;
        }
    }
}

/// Whether an ability of a face can be given to another creature: a keyword, or an activated, triggered or static ability
/// that does not define characteristics or give abilities in turn.
fn can_be_granted(ability: &Ability) -> bool {
    match ability {
        Ability::Keyword(_) | Ability::Activated { .. } | Ability::Triggered { .. } => true,
        Ability::Static { mods, defining, .. } => {
            !defining
                && !mods
                    .iter()
                    .any(|modification| matches!(modification, Modification::GrantAbility(_)))
        }
        _ => false,
    }
}

/// Whether a spell or static clause is a keyword line the keyword reader does not know
/// (`Gloom {1}{B}`): one line without a closing period that no template reads. It is kept as a
/// keyword clause so that it does not stand in the way of the effect lines around it.
fn is_unread_keyword_line(text: &str, kind: ClauseKind, x_free: bool, own: &read::Own) -> bool {
    matches!(kind, ClauseKind::Spell | ClauseKind::Static)
        && !clauses::is_station_block(text)
        && !text.contains('\n')
        && !text.trim_end().ends_with(['.', '"', '\u{201d}'])
        && (read::clause_with(text, kind, x_free, own).is_none()
            || matches!(read::r4705_whole(text), Some(Ability::Keyword(_))))
}

/// The face name, and for a legendary face the part of the name before the comma.
pub fn own_names(face: &PrintedFace) -> Vec<String> {
    let mut names = vec![face.name.clone()];
    let legendary = face
        .type_line
        .split_whitespace()
        .any(|word| word == "Legendary");
    if legendary && let Some((short, _)) = face.name.split_once(',') {
        names.push(short.trim().to_owned());
    } else if legendary && let Some(first) = first_name(face) {
        names.push(first);
    }
    if legendary && !face.name.contains(',') {
        names.extend(shorter_name(face));
    }
    if legendary {
        names.extend(r116_first_and_last(face).filter(|short| !names.contains(short)));
    }
    names
}

/// The first and the last word of a legendary name of three words or more (the part before the comma) when the text
/// uses them alone: a title and a surname ("Captain Burnham" for "Captain Michael Burnham", "Ensign Kim" for "Ensign
/// Harry Kim, Operations").
fn r116_first_and_last(face: &PrintedFace) -> Option<String> {
    let base = face
        .name
        .split_once(',')
        .map_or(face.name.as_str(), |(base, _)| base);
    let words: Vec<&str> = base.split_whitespace().collect();
    let (first, last) = match words.as_slice() {
        [first, _, .., last] => (*first, *last),
        _ => return None,
    };
    let short = format!("{first} {last}");
    let text = face.oracle_text.swap_all(&face.name, "");
    text.match_indices(&short)
        .any(|(at, _)| {
            let before = text[..at].chars().next_back();
            !before.is_some_and(char::is_alphanumeric)
                && !text[at + short.len()..].starts_with(char::is_alphanumeric)
        })
        .then_some(short)
}

/// A legendary name the text shortens: "Rosie Cotton" for "Rosie Cotton of South Lane", "King Darien" for "King Darien
/// XLVIII", when the text uses the short name alone.
fn shorter_name(face: &PrintedFace) -> Option<String> {
    let name = face.name.as_str();
    let roman = |word: &str| !word.is_empty() && word.chars().all(|c| "IVXL".contains(c));
    let short = [" of ", " and the ", " the "]
        .iter()
        .find_map(|cut| name.split_once(cut).map(|(short, _)| short))
        .or_else(|| {
            name.rsplit_once(' ')
                .filter(|(_, last)| roman(last))
                .map(|(short, _)| short)
        })?;
    let text = face.oracle_text.replace(name, "");
    text.match_indices(short)
        .any(|(at, _)| {
            let before = text[..at].chars().next_back();
            !before.is_some_and(char::is_alphanumeric)
                && !text[at + short.len()..].starts_with(char::is_alphanumeric)
        })
        .then(|| short.to_owned())
}

/// The first word of a legendary name without a comma when the text uses it alone ("Legolas" for "Legolas Greenleaf").
fn first_name(face: &PrintedFace) -> Option<String> {
    let first = face.name.split_once(' ')?.0;
    // Letters, or letters joined by hyphens ("Zo-Zu" for "Zo-Zu the Punisher").
    let word = first
        .split('-')
        .all(|part| !part.is_empty() && part.chars().all(char::is_alphabetic))
        && first.chars().next().is_some_and(char::is_uppercase)
        && first.chars().count() > 2
        && !["The", "Der", "Die", "Los", "Las", "Les"].contains(&first);
    let text = face.oracle_text.swap_all(&face.name, "");
    let alone = text.match_indices(first).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = &text[at + first.len()..];
        // Not the start of another name ("Partner with Test Trynn").
        let next_word = after.strip_prefix(' ').and_then(|rest| rest.chars().next());
        !before.is_some_and(char::is_alphanumeric)
            && !after.starts_with(|c: char| c.is_alphabetic())
            && !next_word.is_some_and(char::is_uppercase)
    });
    (word && alone).then(|| first.to_owned())
}

/// Whether a line of text is a required additional cost that takes objects out of their zones.
fn requires_a_pick(line: &str) -> bool {
    let line = line.to_lowercase();
    line.strip_prefix("as an additional cost to cast this spell, ")
        .is_some_and(|cost| {
            ["sacrifice", "discard", "exile"]
                .iter()
                .any(|verb| cost.starts_with(verb))
        })
}

/// Whether a line of text is a required additional cost that counts the X the caster announces ("As an additional cost
/// to cast this spell, pay X life."), which the effects of the spell read. The X of "sacrifice an artifact or creature
/// with mana value X" is announced too (CR 601.2b): the cost then picks a permanent by it.
fn counts_x(line: &str) -> bool {
    let line = line.to_lowercase();
    line.strip_prefix("as an additional cost to cast this spell, ")
        .is_some_and(|cost| {
            !cost.starts_with("you may ")
                && cost
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|word| word == "x")
        })
}

/// What the readers take from the face besides its text: the subtypes on its type line, which count as subtypes
/// whether or not the rules' list has them, and the power and toughness when they are printed as numbers.
fn own_face(face: &PrintedFace) -> read::Own {
    let number = |printed: &Option<String>| printed.as_deref().and_then(|text| text.parse().ok());
    read::Own {
        subtypes: face
            .type_line
            .split_once('\u{2014}')
            .map_or_default(|(_, subtypes)| {
                subtypes.split_whitespace().map(str::to_owned).collect()
            }),
        power: number(&face.power),
        toughness: number(&face.toughness),
        creature_at: creature_at(face),
        pays: face.oracle_text.lines().any(requires_a_pick),
        w6c_cost_x: face.oracle_text.lines().any(w6c_cost_x),
    }
}

/// Whether the line is a cycling cost with an `{X}`: "Cycling {X}{2}{R}".
fn w6c_cost_x(line: &str) -> bool {
    let line = line.split(" (").next().unwrap_or(line);
    line.starts_with("Cycling ") && line.contains("{X}")
}

/// The charge counters at which a Spacecraft with a printed power becomes a creature: the threshold its reminder text names,
/// else its highest station threshold.
pub fn creature_at(face: &PrintedFace) -> Option<i32> {
    face.power.as_deref()?.parse::<i32>().ok()?;
    // The reminder of the station keyword names the threshold when it is not the highest block's (U.S.S. Prometheus: "It's
    // an artifact creature at 4+." above a block of 8+).
    let reminded = face
        .oracle_text
        .split("It's an artifact creature at ")
        .nth(1)
        .and_then(|rest| rest.cut_once("+.)"))
        .and_then(|(number, _)| number.parse::<i32>().ok());
    if reminded.is_some() {
        return reminded;
    }
    face.oracle_text
        .lines()
        .filter_map(|line| clauses::station_header(line).map(|(threshold, _)| threshold))
        .max()
}

/// Whether the face is an Aura.
fn is_aura(face: &PrintedFace) -> bool {
    face.type_line
        .split_once('\u{2014}')
        .is_some_and(|(_, subtypes)| subtypes.split_whitespace().any(|word| word == "Aura"))
}

/// Whether the face is a planeswalker.
fn is_planeswalker(face: &PrintedFace) -> bool {
    let types = face.type_line.split('\u{2014}').next().unwrap_or_default();
    types.split_whitespace().any(|word| word == "Planeswalker")
}

/// Whether the face is an instant or a sorcery.
fn is_spell(face: &PrintedFace) -> bool {
    let types = face.type_line.split('\u{2014}').next().unwrap_or_default();
    types
        .split_whitespace()
        .any(|word| matches!(word, "Instant" | "Sorcery"))
}

/// Whether there is something to write and the data can hold it: some face has rules text, there
/// are at most four faces, and no two faces share a name.
fn is_writable(printed: &PrintedCard) -> bool {
    let names: BTreeSet<&str> = printed
        .faces
        .iter()
        .map(|face| face.name.as_str())
        .collect();
    printed
        .faces
        .iter()
        .any(|face| has_rules_text(&face.oracle_text))
        && printed.faces.len() <= 4
        && names.len() == printed.faces.len()
}

/// The card with its status, or `None` when it is not writable.
fn build(printed: &PrintedCard, mut faces: Vec<Face>, listed: &mut [Clause]) -> Option<Card> {
    if !is_writable(printed) {
        return None;
    }
    let read = listed.iter().filter(|clause| clause.read).count();
    let unread = listed.len() - read;
    // A `Full` instant or sorcery must have a `Spell` ability (`check_printed`), which only keyword lines cannot give,
    // cascade aside.
    let spell_missing = printed.faces.iter().zip(&faces).any(|(shown, face)| {
        is_spell(shown)
            && !crate::validate::w17a_casting_does_something(&face.abilities)
            && !face
                .abilities
                .iter()
                .any(|ability| matches!(ability, Ability::Spell { .. }))
    });
    let impl_status = if read == 0 || (unread == 0 && spell_missing) {
        ImplStatus::Manual
    } else if unread == 0 {
        ImplStatus::Full
    } else {
        ImplStatus::Partial
    };
    if impl_status == ImplStatus::Manual {
        for face in &mut faces {
            face.abilities.clear();
            face.oracle_fingerprint.clear();
        }
        for clause in listed.iter_mut() {
            clause.read = false;
        }
    }
    Some(Card {
        oracle_id: printed.oracle_id.clone(),
        name: printed.name.clone(),
        impl_status,
        faces,
        notes: None,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a card compiles to the status its clauses earn, with fingerprints, names and spans that the card files require.
    use super::*;
    use crate::keyword::Keyword;
    use rstest::rstest;

    fn face(name: &str, type_line: &str, oracle_text: &str) -> PrintedFace {
        PrintedFace {
            name: name.into(),
            type_line: type_line.into(),
            oracle_text: oracle_text.into(),
            ..PrintedFace::default()
        }
    }

    fn card(faces: Vec<PrintedFace>) -> PrintedCard {
        let name = faces
            .iter()
            .map(|face| face.name.as_str())
            .collect::<Vec<_>>()
            .join(" // ");
        PrintedCard {
            layout: String::new(),
            oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
            name,
            keywords: vec![],
            faces,
        }
    }

    fn one(name: &str, type_line: &str, text: &str) -> Compiled {
        compile(&card(vec![face(name, type_line, text)]))
    }

    fn status(compiled: &Compiled) -> Option<ImplStatus> {
        compiled.card.as_ref().map(|card| card.impl_status)
    }

    #[rstest]
    #[case::only_keywords(
        "Creature \u{2014} Angel",
        "Flying\nVigilance (Attacking doesn't cause this creature to tap.)",
        Some(ImplStatus::Full)
    )]
    #[case::keyword_list(
        "Creature \u{2014} Beast",
        "Vigilance, deathtouch, haste",
        Some(ImplStatus::Full)
    )]
    #[case::keyword_and_trigger(
        "Creature \u{2014} Elf",
        "Haste\nWhen ~ enters, draw a card.",
        Some(ImplStatus::Full)
    )]
    #[case::keyword_and_unread_trigger(
        "Creature \u{2014} Elf",
        "Haste\nWhen ~ enters, wish for a card.",
        Some(ImplStatus::Partial)
    )]
    #[case::trigger_with_an_ability_word(
        "Creature \u{2014} Elf",
        "Landfall \u{2014} Whenever a land you control enters, draw a card.",
        Some(ImplStatus::Full)
    )]
    #[case::keyword_and_static(
        "Artifact \u{2014} Equipment",
        "Equipped creature gets +2/+0.\nEquip {1}",
        Some(ImplStatus::Full)
    )]
    #[case::keyword_and_an_unread_static(
        "Artifact \u{2014} Equipment",
        "Equipped creature can't be blocked by more than two creatures.\nEquip {1}",
        Some(ImplStatus::Partial)
    )]
    #[case::nothing_read("Instant", "Wish for a card.", Some(ImplStatus::Manual))]
    #[case::spell_read_whole("Instant", "~ deals 3 damage to any target.", Some(ImplStatus::Full))]
    #[case::mana_ability_read("Creature \u{2014} Elf", "{T}: Add {G}.", Some(ImplStatus::Full))]
    #[case::x_counted_by_a_required_cost(
        "Instant",
        "As an additional cost to cast this spell, pay X life.\nDraw X cards.",
        Some(ImplStatus::Full)
    )]
    #[case::x_counted_by_a_required_pick(
        "Sorcery",
        "As an additional cost to cast this spell, sacrifice X creatures.\nDraw X cards.",
        Some(ImplStatus::Full)
    )]
    #[case::x_nobody_announces("Instant", "You draw X cards.", Some(ImplStatus::Manual))]
    #[case::x_of_an_optional_cost_is_not_announced(
        "Instant",
        "As an additional cost to cast this spell, you may pay X life.\nDraw X cards.",
        Some(ImplStatus::Manual)
    )]
    #[case::spell_lines_read_as_one_ability(
        "Sorcery",
        "Draw a card.\nYou gain 2 life.",
        Some(ImplStatus::Full)
    )]
    #[case::one_unread_spell_line_leaves_every_line(
        "Sorcery",
        "Draw a card.\nWish for a card.",
        Some(ImplStatus::Manual)
    )]
    #[case::unreadable_keyword_only(
        "Creature \u{2014} Elf",
        "Compleated",
        Some(ImplStatus::Manual)
    )]
    #[case::reminder_only("Basic Land \u{2014} Forest", "({T}: Add {G}.)", None)]
    #[case::vanilla("Creature \u{2014} Bear", "", None)]
    #[case::whitespace_only("Creature \u{2014} Bear", "  \n ", None)]
    #[case::spell_with_only_a_keyword("Instant", "Flash", Some(ImplStatus::Manual))]
    #[case::w17a_spell_with_only_cascade("Sorcery", "Cascade\nRebound", Some(ImplStatus::Full))]
    #[case::w17a_spell_with_cascade_and_an_unread_line(
        "Sorcery",
        "Cascade\nWish for a card.",
        Some(ImplStatus::Partial)
    )]
    #[case::spell_with_keyword_and_effect(
        "Instant",
        "Kicker {1}\nDraw a card.",
        Some(ImplStatus::Full)
    )]
    #[case::spell_with_keyword_and_unread_effect(
        "Instant",
        "Kicker {1}\nWish for a card.",
        Some(ImplStatus::Partial)
    )]
    #[case::modes_are_the_whole_spell(
        "Instant",
        "Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
        Some(ImplStatus::Full)
    )]
    #[case::modes_after_a_keyword(
        "Sorcery",
        "Kicker {2}\nChoose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
        Some(ImplStatus::Full)
    )]
    #[case::an_unread_mode(
        "Instant",
        "Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Wish for a card.",
        Some(ImplStatus::Manual)
    )]
    #[case::modes_beside_spell_lines(
        "Instant",
        "Draw a card.\nChoose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
        Some(ImplStatus::Partial)
    )]
    #[case::two_modal_lists(
        "Instant",
        "Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.\nChoose one \u{2014}\n\u{2022} Scry 1.\n\u{2022} Draw a card.",
        Some(ImplStatus::Manual)
    )]
    #[case::modes_on_a_permanent(
        "Enchantment",
        "Choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} You gain 2 life.",
        Some(ImplStatus::Manual)
    )]
    #[case::a_cost_beside_the_spell_it_counts_the_targets_of(
        "Sorcery",
        "This spell costs {1} more to cast for each target beyond the first.\nDestroy any number of target creatures.",
        Some(ImplStatus::Full)
    )]
    #[case::a_cost_that_counts_targets_the_spell_does_not_read(
        "Sorcery",
        "This spell costs {1} more to cast for each target beyond the first.\nAny number of target creatures phase in.",
        Some(ImplStatus::Manual)
    )]
    #[case::a_cost_that_counts_nothing_stands_alone(
        "Sorcery",
        "This spell costs {1} less to cast.\nWish for a card.",
        Some(ImplStatus::Partial)
    )]
    fn the_status_follows_the_clauses(
        #[case] type_line: &str,
        #[case] text: &str,
        #[case] expected: Option<ImplStatus>,
    ) {
        assert_eq!(status(&one("Test Card", type_line, text)), expected);
    }

    #[test]
    fn a_full_card_has_a_keyword_per_clause_and_the_fingerprint_of_its_text() {
        let text = "Flying\nVigilance (Attacking doesn't cause this creature to tap.)";
        let compiled = one("Serra Angel", "Creature \u{2014} Angel", text);
        let card = compiled.card.unwrap();
        assert_eq!(card.name, "Serra Angel");
        assert_eq!(card.faces[0].oracle_fingerprint, oracle_fingerprint(text));
        assert_eq!(
            card.faces[0].abilities,
            [
                Ability::Keyword(Keyword::Flying),
                Ability::Keyword(Keyword::Vigilance)
            ]
        );
        assert!(compiled.clauses.iter().all(|clause| clause.read));
        assert_eq!(compiled.clauses[1].text, "Vigilance");
        assert_eq!(
            compiled.clauses[1].span.slice(text),
            Some("Vigilance (Attacking doesn't cause this creature to tap.)")
        );
    }

    #[test]
    fn a_partial_card_keeps_a_manual_ability_for_each_unread_clause_in_order() {
        let text = "Flying\nWhenever ~ attacks, wish for a card.\n{T}: Wish for a card.\nVigilance";
        let compiled = one("Test Card", "Creature \u{2014} Bird", text);
        let card = compiled.card.unwrap();
        let abilities = &card.faces[0].abilities;
        assert_eq!(abilities.len(), 4);
        assert_eq!(abilities[0], Ability::Keyword(Keyword::Flying));
        assert_eq!(abilities[3], Ability::Keyword(Keyword::Vigilance));
        let Ability::Manual { reason, span } = &abilities[1] else {
            panic!("{:?}", abilities[1]);
        };
        assert_eq!(reason, "you apply this triggered ability by hand");
        assert_eq!(
            span.slice(text),
            Some("Whenever ~ attacks, wish for a card.")
        );
        assert_eq!(
            abilities[2],
            Ability::Manual {
                reason: "you apply this activated ability by hand".into(),
                span: Span { start: 44, end: 65 }
            }
        );
        let kinds: Vec<_> = compiled.clauses.iter().map(|clause| clause.kind).collect();
        assert_eq!(
            kinds,
            [
                ClauseKind::Keyword,
                ClauseKind::Triggered,
                ClauseKind::Activated,
                ClauseKind::Keyword
            ]
        );
        let read: Vec<_> = compiled.clauses.iter().map(|clause| clause.read).collect();
        assert_eq!(read, [true, false, false, true]);
    }

    #[test]
    fn the_spell_lines_of_a_face_are_one_spell_ability_and_every_line_is_read() {
        let text = "Kicker {1}\nScry 1.\nDraw a card.\nYou gain 2 life.";
        let compiled = one("Test Card", "Instant", text);
        let card = compiled.card.unwrap();
        assert_eq!(card.impl_status, ImplStatus::Full);
        let abilities = &card.faces[0].abilities;
        assert_eq!(abilities.len(), 2, "{abilities:?}");
        assert!(matches!(abilities[0], Ability::Keyword(_)));
        let Ability::Spell { effects, .. } = &abilities[1] else {
            panic!("{:?}", abilities[1]);
        };
        assert_eq!(effects.len(), 3);
        assert_eq!(compiled.clauses.len(), 4);
        assert!(compiled.clauses.iter().all(|clause| clause.read));
    }

    #[rstest]
    #[case::with_a_cost("Gloom {1}{B}")]
    #[case::with_a_number("Squad 2")]
    #[case::with_a_word("Compleated")]
    #[case::with_a_dash("Impending 4\u{2014}{2}{U}")]
    #[case::alone("Surge")]
    fn an_unknown_keyword_line_does_not_block_the_effect_lines_of_its_spell(#[case] line: &str) {
        for text in [
            format!("{line}\nDestroy target creature."),
            format!("Destroy target creature.\n{line}"),
        ] {
            let compiled = one("Test Card", "Sorcery", &text);
            let card = compiled.card.unwrap();
            assert_eq!(card.impl_status, ImplStatus::Partial, "{text}");
            let abilities = &card.faces[0].abilities;
            assert_eq!(abilities.len(), 2, "{text}");
            assert_eq!(
                abilities
                    .iter()
                    .filter(|ability| ability.is_manual())
                    .count(),
                1
            );
            assert!(
                abilities
                    .iter()
                    .any(|ability| matches!(ability, Ability::Spell { .. }))
            );
            let found: Vec<_> = compiled
                .clauses
                .iter()
                .map(|clause| (clause.kind, clause.read))
                .collect();
            let wanted = if text.starts_with(line) {
                [(ClauseKind::Keyword, false), (ClauseKind::Spell, true)]
            } else {
                [(ClauseKind::Spell, true), (ClauseKind::Keyword, false)]
            };
            assert_eq!(found, wanted, "{text}");
        }
    }

    #[rstest]
    #[case::a_sentence("Sorcery", "Wish for a card.", ClauseKind::Spell)]
    #[case::a_readable_line("Sorcery", "Draw a card", ClauseKind::Spell)]
    #[case::a_closing_quote("Sorcery", "Flip a coin named \"A.\"", ClauseKind::Spell)]
    #[case::a_static_sentence(
        "Creature \u{2014} Elf",
        "Elves you control get +1/+1.",
        ClauseKind::Static
    )]
    #[case::a_static_keyword_like_line(
        "Creature \u{2014} Elf",
        "Gloom {1}{B}",
        ClauseKind::Keyword
    )]
    #[case::a_level_block(
        "Creature \u{2014} Wizard",
        "LEVEL 2-3\n2/4\nFlying",
        ClauseKind::Static
    )]
    #[case::a_station_block_of_one_line(
        "Artifact \u{2014} Spacecraft",
        "8+ | Frobnicate",
        ClauseKind::Static
    )]
    fn only_a_line_without_a_period_that_nothing_reads_becomes_a_keyword_line(
        #[case] type_line: &str,
        #[case] text: &str,
        #[case] kind: ClauseKind,
    ) {
        let compiled = one("Test Card", type_line, text);
        assert_eq!(compiled.clauses[0].kind, kind, "{text}");
    }

    #[test]
    fn a_manual_card_has_no_abilities_and_lists_its_clauses() {
        let compiled = one("Test Card", "Instant", "Wish for a card.\nFlip two coins.");
        let card = compiled.card.unwrap();
        assert_eq!(card.impl_status, ImplStatus::Manual);
        assert!(card.faces[0].abilities.is_empty(), "{card:?}");
        assert!(card.faces[0].oracle_fingerprint.is_empty(), "{card:?}");
        assert_eq!(compiled.clauses.len(), 2);
        assert!(
            compiled
                .clauses
                .iter()
                .all(|clause| { !clause.read && clause.kind == ClauseKind::Spell })
        );
    }

    #[test]
    fn a_text_with_only_reminder_text_has_no_card_and_no_clauses() {
        let compiled = one("Forest", "Basic Land \u{2014} Forest", "({T}: Add {G}.)");
        assert_eq!(compiled.card, None);
        assert!(compiled.clauses.is_empty(), "{compiled:?}");
    }

    #[test]
    fn every_face_of_a_double_faced_card_carries_its_own_fingerprint_and_name() {
        let front = "Haste\nAt the beginning of your upkeep, wish for a card.";
        let back = "Flying";
        let compiled = compile(&card(vec![
            face("Delver of Secrets", "Creature \u{2014} Human Wizard", front),
            face(
                "Insectile Aberration",
                "Creature \u{2014} Human Insect",
                back,
            ),
        ]));
        let card = compiled.card.unwrap();
        assert_eq!(card.name, "Delver of Secrets // Insectile Aberration");
        assert_eq!(card.impl_status, ImplStatus::Partial);
        assert_eq!(card.faces[0].oracle_fingerprint, oracle_fingerprint(front));
        assert_eq!(card.faces[1].oracle_fingerprint, oracle_fingerprint(back));
        assert_eq!(card.faces[1].abilities, [Ability::Keyword(Keyword::Flying)]);
        assert_eq!(
            compiled
                .clauses
                .iter()
                .map(|clause| clause.face)
                .collect::<Vec<_>>(),
            [0, 0, 1]
        );
        assert_eq!(
            compiled.clauses[1].text,
            "At the beginning of your upkeep, wish for a card."
        );
    }

    #[test]
    fn a_face_without_text_next_to_a_face_with_text_still_gets_a_fingerprint() {
        let compiled = compile(&card(vec![
            face("Front", "Creature \u{2014} Bear", ""),
            face("Back", "Creature \u{2014} Bear", "Flying"),
        ]));
        let card = compiled.card.unwrap();
        assert_eq!(card.impl_status, ImplStatus::Full);
        assert_eq!(card.faces[0].oracle_fingerprint, oracle_fingerprint(""));
        assert!(card.faces[0].abilities.is_empty(), "{card:?}");
    }

    #[rstest]
    #[case::full_name(
        "Atraxa, Praetors' Voice",
        "Legendary Creature \u{2014} Phyrexian",
        "Atraxa, Praetors' Voice has flying.",
        "~ has flying."
    )]
    #[case::short_name(
        "Atraxa, Praetors' Voice",
        "Legendary Creature \u{2014} Phyrexian",
        "Whenever Atraxa attacks, draw a card.",
        "Whenever ~ attacks, draw a card."
    )]
    #[case::not_legendary(
        "Fire, Ice",
        "Instant",
        "Fire deals 2 damage. Fire, Ice deals 1.",
        "Fire deals 2 damage. ~ deals 1."
    )]
    #[case::no_comma(
        "Questing Beast",
        "Legendary Creature \u{2014} Beast",
        "Questing Beast can't be blocked.",
        "~ can't be blocked."
    )]
    #[case::first_name_alone(
        "Legolas Greenleaf",
        "Legendary Creature \u{2014} Elf Archer",
        "Legolas can't be blocked. Whenever Legolas Greenleaf attacks, draw a card.",
        "~ can't be blocked. Whenever ~ attacks, draw a card."
    )]
    #[case::name_before_of(
        "Rosie Cotton of South Lane",
        "Legendary Creature \u{2014} Halfling",
        "When Rosie Cotton enters, create a Food token.",
        "When ~ enters, create a Food token."
    )]
    #[case::name_without_numeral(
        "King Darien XLVIII",
        "Legendary Creature \u{2014} Human",
        "{3}: Put a +1/+1 counter on King Darien.",
        "{3}: Put a +1/+1 counter on ~."
    )]
    #[case::name_before_and_the(
        "Shang-Chi and the Ten Rings",
        "Legendary Creature \u{2014} Human",
        "Whenever you draw a card, put a +1/+1 counter on Shang-Chi.",
        "Whenever you draw a card, put a +1/+1 counter on ~."
    )]
    #[case::short_name_not_in_the_text(
        "Rosie Cotton of South Lane",
        "Legendary Creature \u{2014} Halfling",
        "Rosie Cottontail can't be blocked.",
        "Rosie Cottontail can't be blocked."
    )]
    #[case::short_name_of_a_card_that_is_not_legendary(
        "Gate of Dawn",
        "Instant",
        "Gate deals 2 damage.",
        "Gate deals 2 damage."
    )]
    #[case::first_name_of_a_card_that_is_not_legendary(
        "Fire Imp",
        "Creature \u{2014} Imp",
        "Fire deals 2 damage.",
        "Fire deals 2 damage."
    )]
    #[case::a_title_and_a_surname(
        "Captain Michael Burnham",
        "Legendary Creature \u{2014} Human Officer",
        "Captain Burnham flies.",
        "~ flies."
    )]
    #[case::a_title_and_a_surname_before_the_comma(
        "Ensign Harry Kim, Operations",
        "Legendary Creature \u{2014} Human Officer",
        "Ensign Kim flies.",
        "~ flies."
    )]
    #[case::no_title_for_a_card_that_is_not_legendary(
        "Captain Michael Burnham",
        "Creature \u{2014} Human Officer",
        "Captain Burnham flies.",
        "Captain Burnham flies."
    )]
    #[case::a_hyphenated_first_name(
        "Zo-Zu the Punisher",
        "Legendary Creature \u{2014} Goblin Warrior",
        "Whenever a land enters, Zo-Zu deals 2 damage to that land's controller.",
        "Whenever a land enters, ~ deals 2 damage to that land's controller."
    )]
    #[case::no_hyphenated_name_for_a_card_that_is_not_legendary(
        "Zo-Zu the Punisher",
        "Creature \u{2014} Goblin Warrior",
        "Zo-Zu deals 2 damage.",
        "Zo-Zu deals 2 damage."
    )]
    #[case::a_hyphen_joins_two_words(
        "Ur- Drake",
        "Legendary Creature \u{2014} Drake",
        "Ur- deals 2 damage.",
        "Ur- deals 2 damage."
    )]
    #[case::an_article_is_no_name(
        "The Ur-Dragon",
        "Legendary Creature \u{2014} Dragon",
        "The Ur-Dragon flies. The best.",
        "~ flies. The best."
    )]
    fn the_card_names_become_tildes_in_the_clause_text(
        #[case] name: &str,
        #[case] type_line: &str,
        #[case] text: &str,
        #[case] expected: &str,
    ) {
        let compiled = one(name, type_line, text);
        assert_eq!(compiled.clauses[0].text, expected);
    }

    #[test]
    fn spans_stay_in_the_original_text_when_names_and_reminders_are_removed() {
        let text = "Haste (This creature can attack as soon as it comes under your control.)\nWhenever Atraxa attacks, draw a card. (It is nice.)\n\u{2212}X: Atraxa deals X damage.";
        let compiled = one(
            "Atraxa, Praetors' Voice",
            "Legendary Planeswalker \u{2014} Phyrexian",
            text,
        );
        let slices: Vec<_> = compiled
            .clauses
            .iter()
            .map(|clause| clause.span.slice(text).unwrap())
            .collect();
        assert_eq!(
            slices,
            [
                "Haste (This creature can attack as soon as it comes under your control.)",
                "Whenever Atraxa attacks, draw a card. (It is nice.)",
                "\u{2212}X: Atraxa deals X damage."
            ]
        );
        assert_eq!(compiled.clauses[2].kind, ClauseKind::Loyalty);
        assert_eq!(compiled.clauses[2].text, "\u{2212}X: ~ deals X damage.");
    }

    #[rstest]
    #[case::a_planeswalker(
        "Planeswalker \u{2014} Jace",
        "+1: Draw a card.\n\u{2212}2: Draw a card.",
        Some(ImplStatus::Full),
        2
    )]
    #[case::one_line_unread(
        "Planeswalker \u{2014} Jace",
        "+1: Draw a card.\n\u{2212}2: Wibble the wobble.",
        Some(ImplStatus::Partial),
        1
    )]
    #[case::no_line_read(
        "Planeswalker \u{2014} Jace",
        "+1: Wibble the wobble.",
        Some(ImplStatus::Manual),
        0
    )]
    #[case::a_creature_with_a_line_like_a_loyalty_cost(
        "Creature \u{2014} Elf",
        "+1: Draw a card.",
        Some(ImplStatus::Manual),
        0
    )]
    fn loyalty_lines_are_abilities_on_a_planeswalker_only(
        #[case] type_line: &str,
        #[case] text: &str,
        #[case] expected: Option<ImplStatus>,
        #[case] loyalty: usize,
    ) {
        let compiled = one("Jace", type_line, text);
        assert_eq!(status(&compiled), expected, "{text}");
        let found = compiled
            .card
            .iter()
            .flat_map(Card::abilities)
            .filter(|(_, ability)| matches!(ability, Ability::Loyalty { .. }));
        assert_eq!(found.count(), loyalty, "{text}");
    }

    #[test]
    fn no_table_wording_reads_as_a_clause_left_to_the_table() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/compile/read");
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "json") {
                continue;
            }
            let Ok(entries) = serde_json::from_str::<Vec<(serde_json::Value, String)>>(
                &std::fs::read_to_string(&path).unwrap(),
            ) else {
                continue;
            };
            for (shape, wording) in entries {
                let manual = match &shape {
                    serde_json::Value::Array(list) => {
                        list.iter().any(|one| one.get("Manual").is_some())
                    }
                    one => one.get("Manual").is_some(),
                };
                assert!(!manual, "{}: {wording}", path.display());
            }
        }
    }

    #[test]
    fn a_trigger_left_to_the_table_beside_an_activated_ability_keeps_one_span_each() {
        let text = "Whenever a source you control deals damage, if at least one permanent or player was dealt exactly 3 of that damage, exile the top card of your library. You may play it until the end of your next turn.\n{R}, {T}, Exile two cards from your graveyard: ~ deals 2 damage to any other target.";
        let compiled = one(
            "Matoc, Lavamancer",
            "Legendary Creature \u{2014} Giant Shaman",
            text,
        );
        assert_eq!(status(&compiled), Some(ImplStatus::Partial));
        let card = compiled.card.unwrap();
        let abilities = &card.faces[0].abilities;
        assert_eq!(abilities.len(), 2, "{abilities:?}");
        assert!(abilities[0].is_manual());
        assert!(
            matches!(abilities[1], Ability::Activated { .. }),
            "{:?}",
            abilities[1]
        );
    }
}

#[cfg(test)]
mod last_tests {
    //! Goal: the card `compile` keeps from its last call on a thread compiles as it does afresh, whichever cards came
    //! before it, also another card with the same oracle id.
    use super::*;

    fn instant(name: &str, text: &str) -> PrintedCard {
        PrintedCard {
            layout: String::new(),
            oracle_id: "4457ed35-7c10-48c8-9776-456485fdf070".into(),
            name: name.into(),
            keywords: Vec::new(),
            faces: vec![PrintedFace {
                name: name.into(),
                type_line: "Instant".into(),
                oracle_text: text.into(),
                ..PrintedFace::default()
            }],
        }
    }

    #[test]
    fn the_kept_card_compiles_as_afresh() {
        let bolt = instant(
            "Lightning Bolt",
            "Lightning Bolt deals 3 damage to any target.",
        );
        let shock = instant("Shock", "Shock deals 2 damage to any target.");
        for card in [&bolt, &bolt, &shock, &bolt, &shock, &shock] {
            assert_eq!(compile(card), compile_among(card, None));
        }
        assert_ne!(compile(&bolt), compile(&shock));
        assert_eq!(compile(&bolt.clone()), compile(&bolt));
    }
}
