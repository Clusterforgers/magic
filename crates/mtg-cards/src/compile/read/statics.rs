//! Statics: the abilities of a permanent that need no event. A permanent enters tapped (also
//! unless something holds), with counters, after a choice or after a payment of life; a spell
//! can't be countered; a creature can't block, or attacks each combat; the top card of a library
//! is played revealed; a creature, the creature an Aura or Equipment is attached to, or a group of
//! creatures gets a bonus or a keyword; spells cost more or less. Read from the wording and written back the same way.

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use std::sync::Arc;

use mtg_core::card::{CardType, Subtype};

use super::abilities;
use super::amounts::{count_word, counted_stats, for_each, for_each_text, number_word};
use super::as_long_as;
use super::aura_forms;
use super::copies;
use super::cost_conditions;
use super::counters;
use super::defining;
use super::effects::{granted, power_toughness};
use super::evasion;
use super::lands;
use super::life_gain;
use super::prevention;
use super::render::{self, capitalize, counts_stats, is_a_type, stats_text};
use super::replacements;
use super::selectors::{
    self, Form, all, color, color_name, each, granted_text, keyword, phrase, phrase_text, subtype,
};
use super::static_parts;
use super::tokens::Reader;
use super::triggers::article;
use super::w6a_attacks_you;
use super::where_x;
use crate::ability::{Ability, CostChange};
use crate::keyword::Keyword;
use crate::mana::ManaCostX;
use crate::modify::{GameRule, Modification};
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::{EntersChoice, ReplaceBy, ReplaceWhen};
use crate::value::{Amount, CastWay, Cmp, Condition, CounterKind};

type Template = fn(&mut Reader<'_>) -> Option<Ability>;

/// The static shapes, tried in this order.
const TEMPLATES: [Template; 57] = [
    super::r4701_flash::r4701_flash,
    super::r376_nearest::r376_rooms_again,
    super::r376_nearest::r376_nearest,
    super::r376_nearest::r376_side_entering,
    super::ep32_discard::ep32_discarded_by_opponent,
    super::r401_flash::r401_flash,
    super::ep29_flash::ep29_flash,
    super::ep27_flash::ep27_flash,
    super::w19a_flash::w19a_flash,
    super::w13b_mill_rad::w13b_tapped_for_counters,
    super::w9d_exert::w9d_exert,
    super::r6f_flash_sacrifice::r6f_flash_sacrifice,
    super::c11b_once::c11b_once,
    super::c8_eg_cast_itself::c8_eg_cast_itself,
    super::c6_blk_draws::c6_blk_draw_replacement,
    entering,
    entering_tapped_if,
    group_enters_tapped,
    group_enters_with,
    super::r109_entering::r109_group_becomes,
    super::w5d_replaced::w5d_replaced,
    super::w9c_replaced::w9c_replaced,
    life_gain::replacement,
    no_life_loss,
    copies::enters_as_copy,
    as_entering,
    super::r5501_attached::r5501_as_attached,
    super::day_night::starts_the_day,
    super::prepare::enters_prepared,
    super::ep28_under::enters_under_opponent,
    super::w14a_limits::w14a_limit_while,
    rule,
    super::player_keywords::ability,
    lands::from_a_zone,
    lands::the_top_card,
    lands::cast_from_the_top,
    cannot,
    cost_modifier,
    super::c11a_turn_costs::c11a_first_spell,
    super::spell_keywords::ability,
    super::card_grants::ability,
    modifies,
    defining::ability,
    prevention::static_rule,
    prevention::static_prevent,
    super::costs::additional,
    super::attack_tax::static_rule,
    evasion::cannot_block,
    super::untap_rules::doesnt_untap,
    evasion::block_only,
    evasion::r377_blocked_by_all,
    free_cast,
    super::w14c_alt_costs::w14c_alt_cost,
    super::t15a_alt_costs::t15a_alt_cost,
    super::w14c_block_capacity::w14c_blocks_additional,
    super::w17c_cast_only::w17c_cast_only,
    super::r405_cast_target::r405_cant_target,
];

/// A static ability that is a whole sentence: the shape and its period.
pub fn ability(r: &mut Reader<'_>) -> Option<Ability> {
    let ridden = r.attempt(|r| {
        super::r401_riders::r401_says_this_way(r)?;
        let found = super::r401_riders::r401_riders(r, bare)?;
        r.sentence_end().then_some(found)
    });
    ridden.or_else(|| {
        TEMPLATES.iter().find_map(|template| {
            r.attempt(|r| {
                let found = template(r)?;
                r.sentence_end().then_some(found)
            })
        })
    })
}

/// A static shape of [`TEMPLATES`] without its period.
fn bare(r: &mut Reader<'_>) -> Option<Ability> {
    TEMPLATES.iter().find_map(|template| r.attempt(template))
}

/// "Damage doesn't cause you to lose life.", also "As long as you're the monarch, damage doesn't cause you to lose life.": a
/// rule of the game for its controller, under the condition when there is one.
fn no_life_loss(r: &mut Reader<'_>) -> Option<Ability> {
    let condition = r.attempt(|r| {
        let held = as_long_as::read(r, None)?;
        r.punct(',').then_some(held)
    });
    r.words("damage doesn't cause you to lose life")
        .then_some(())?;
    let condition = condition.or_else(|| r.attempt(|r| as_long_as::read(r, None)));
    Some(Ability::Rule {
        rule: GameRule::NoLifeLossFromDamage(Ref::You),
        condition,
        from: ZoneKind::Battlefield,
    })
}

/// What `no_life_loss` reads, written back.
fn no_life_loss_texts(condition: Option<&Condition>) -> Vec<String> {
    let rule = "damage doesn't cause you to lose life";
    match condition {
        None => vec![rule.to_owned()],
        Some(held) => as_long_as::texts(held)
            .into_iter()
            .flat_map(|held| {
                [
                    format!("as long as {held}, {rule}"),
                    format!("{rule} as long as {held}"),
                ]
            })
            .collect(),
    }
}

/// The replacement of the card's own entering.
pub(super) fn replacement(by: ReplaceBy, condition: Option<Condition>) -> Ability {
    Ability::Replacement {
        when: ReplaceWhen::Enters {
            what: Selector::this(),
        },
        by,
        condition,
        from: ZoneKind::Battlefield,
    }
}

/// "~ enters tapped.", "~ enters tapped unless you control two or more basic lands.",
/// "~ enters with two +1/+1 counters on it.", "~ enters tapped with two charge counters on it.",
/// "~ escapes with a +1/+1 counter on it."
fn entering(r: &mut Reader<'_>) -> Option<Ability> {
    r.source().then_some(())?;
    let escaped = r.word("escapes");
    if !escaped {
        r.need("enters")?;
    }
    let tapped = !escaped && r.word("tapped");
    if tapped && !r.words("with") {
        let condition = if r.word("unless") {
            Some(Condition::Not(Box::new(holds(r)?)))
        } else {
            None
        };
        return Some(replacement(ReplaceBy::Tapped, condition));
    }
    if !tapped {
        r.need("with")?;
    }
    // "enters with X +1/+1 counters on it, where X is the number of ...": the where clause gives X its count.
    let named = where_x::ahead(r);
    let outer = std::mem::replace(&mut r.where_x, named);
    let found = counters::entering(r);
    r.where_x = outer;
    let (counter, mut count) = found?;
    r.need("on it")?;
    if named {
        count = where_x::counted(r)?;
    }
    Some(replacement(
        ReplaceBy::WithCounters {
            counter,
            count,
            tapped,
        },
        escaped.then_some(Condition::CastWith(CastWay::Escape)),
    ))
}

/// "If you control two or more other lands, ~ enters tapped.": the card enters tapped when what a player controls holds.
fn entering_tapped_if(r: &mut Reader<'_>) -> Option<Ability> {
    r.need("if")?;
    let condition = control(r)?;
    r.punct(',').then_some(())?;
    r.source().then_some(())?;
    r.need("enters tapped")?;
    Some(replacement(ReplaceBy::Tapped, Some(condition)))
}

/// "If you control a commander, you may cast this spell without paying its mana cost.": a cast open while the condition holds.
fn free_cast(r: &mut Reader<'_>) -> Option<Ability> {
    r.need("if")?;
    let condition = control(r)?;
    r.punct(',').then_some(())?;
    r.need("you may cast")?;
    r.source().then_some(())?;
    r.need("without paying its mana cost")?;
    Some(Ability::FreeCast {
        condition: Some(condition),
        cost: None,
    })
}

/// "Creatures your opponents control enter tapped.", "Lands you control enter untapped.": a
/// replacement of the entering of every permanent the group names.
fn group_enters_tapped(r: &mut Reader<'_>) -> Option<Ability> {
    let what = phrase(r, Form::All)?;
    let permanents = !what.0.is_empty()
        && !what
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Spell | Pred::This | Pred::In(_)));
    permanents.then_some(())?;
    r.word("enter").then_some(())?;
    // "Lands you control enter untapped." (CR 614.1c): the writer `group_enters` words both.
    let by = if r.word("untapped") {
        ReplaceBy::Untapped
    } else {
        r.word("tapped").then_some(())?;
        ReplaceBy::Tapped
    };
    Some(Ability::Replacement {
        when: ReplaceWhen::Enters { what },
        by,
        condition: None,
        from: ZoneKind::Battlefield,
    })
}

/// "Nontoken creatures you control enter with an additional +1/+1 counter on them for each creature that died under your
/// control this turn.", "Each other creature you control enters with an additional +1/+1 counter on it.": a replacement
/// of the entering of every permanent the group names that puts counters on it, as many as the number says or one for
/// each of what follows "for each".
fn group_enters_with(r: &mut Reader<'_>) -> Option<Ability> {
    let each = r.word("each");
    let what = phrase(r, if each { Form::Each } else { Form::All })?;
    entering_group(&what).then_some(())?;
    r.word(if each { "enters" } else { "enter" })
        .then_some(())?;
    r.need("with")?;
    let (counter, number) = counters::additional(r)?;
    r.need(if each { "on it" } else { "on them" })?;
    let count = match r.attempt(for_each) {
        Some(per) if number == 1 => per,
        Some(_) => return None,
        None => Amount::Fixed(number),
    };
    Some(Ability::Replacement {
        when: ReplaceWhen::Enters { what },
        by: ReplaceBy::WithCounters {
            counter,
            count,
            tapped: false,
        },
        condition: None,
        from: ZoneKind::Battlefield,
    })
}

/// Whether the group names permanents that are not the card itself and not in a zone: the objects a replacement of
/// entering may be about.
fn entering_group(what: &Selector) -> bool {
    !what.0.is_empty()
        && !what
            .0
            .iter()
            .any(|pred| matches!(pred, Pred::Spell | Pred::This | Pred::In(_)))
}

/// What `group_enters_with` reads, written back.
fn group_enters_with_texts(what: &Selector, counter: &CounterKind, count: &Amount) -> Vec<String> {
    let (number, tail) = match count {
        Amount::Fixed(number) => (*number, String::new()),
        other => match for_each_text(other) {
            Some(per) => (1, format!(" for each {per}")),
            None => return Vec::new(),
        },
    };
    let Some(counters) = counters::additional_text(counter, number) else {
        return Vec::new();
    };
    let mut texts = Vec::new();
    if let Some(group) = phrase_text(what, Form::All) {
        texts.push(format!("{group} enter with {counters} on them{tail}"));
    }
    if let Some(group) = phrase_text(what, Form::Each) {
        texts.push(format!("each {group} enters with {counters} on it{tail}"));
    }
    texts
}

/// "As ~ enters, choose a color.", "As it enters, choose a color other than red.", "As ~ enters, you may pay 2 life.
/// If you don't, it enters tapped."
fn as_entering(r: &mut Reader<'_>) -> Option<Ability> {
    r.need("as")?;
    (r.source() || r.word("it")).then_some(())?;
    r.need("enters")?;
    r.punct(',').then_some(())?;
    if r.words("choose a color other than") {
        let other = color(r.take_word()?)?;
        return Some(replacement(
            ReplaceBy::Choose(EntersChoice::ColorOtherThan(other)),
            None,
        ));
    }
    if r.words("choose a color") {
        return Some(replacement(ReplaceBy::Choose(EntersChoice::Color), None));
    }
    if r.words("choose a creature type") {
        return Some(replacement(
            ReplaceBy::Choose(EntersChoice::CreatureType),
            None,
        ));
    }
    if r.words("choose a land type") {
        return Some(replacement(ReplaceBy::Choose(EntersChoice::LandType), None));
    }
    if let Some(kind) = super::e15b_entering::read_choose_type(r) {
        return Some(replacement(ReplaceBy::Choose(kind), None));
    }
    if let Some(kind) = super::r4702_names::r4702_read_name(r) {
        return Some(replacement(ReplaceBy::Choose(kind), None));
    }
    if r.words("choose a player") {
        return Some(replacement(ReplaceBy::Choose(EntersChoice::Player), None));
    }
    if r.words("an opponent chooses a creature type") {
        return Some(replacement(
            ReplaceBy::OpponentChooses(EntersChoice::CreatureType),
            None,
        ));
    }
    if r.words("an opponent chooses a color") {
        return Some(replacement(
            ReplaceBy::OpponentChooses(EntersChoice::Color),
            None,
        ));
    }
    if r.words("choose an opponent") {
        return Some(replacement(ReplaceBy::Choose(EntersChoice::Opponent), None));
    }
    if r.words("you may reveal") {
        return reveal_or_tapped(r);
    }
    if r.words("you may behold") {
        return r5508_behold_or_tapped(r);
    }
    r.need("you may pay")?;
    let life = r.number().filter(|life| *life > 0)?;
    r.need("life")?;
    r.punct('.').then_some(())?;
    r.need("if you don't")?;
    r.punct(',').then_some(())?;
    r.need("it enters tapped")?;
    Some(replacement(ReplaceBy::PayLifeOrTapped(life), None))
}

/// "a Jace. If you don't, ~ enters tapped.": a land that enters tapped unless its controller beholds a permanent or card
/// of the kind (chooses one they control or reveals one from their hand).
fn r5508_behold_or_tapped(r: &mut Reader<'_>) -> Option<Ability> {
    (r.word("a") || r.word("an")).then_some(())?;
    let of = phrase(r, Form::Subject)?;
    (!of.0.iter().any(|pred| matches!(pred, Pred::In(_)))).then_some(())?;
    r.punct('.').then_some(())?;
    r.need("if you don't")?;
    r.punct(',').then_some(())?;
    (r.source() || r.word("it")).then_some(())?;
    r.need("enters tapped")?;
    Some(replacement(ReplaceBy::BeholdOrTapped(of), None))
}

/// "a Faerie card from your hand. If you don't, ~ enters tapped.": a land that enters tapped unless its controller reveals
/// a card of the kind from their hand.
fn reveal_or_tapped(r: &mut Reader<'_>) -> Option<Ability> {
    (r.word("a") || r.word("an")).then_some(())?;
    let of = phrase(r, Form::Subject)?;
    of.0.contains(&Pred::In(ZoneKind::Hand)).then_some(())?;
    r.punct('.').then_some(())?;
    r.need("if you don't")?;
    r.punct(',').then_some(())?;
    (r.source() || r.word("it")).then_some(())?;
    r.need("enters tapped")?;
    Some(replacement(ReplaceBy::RevealOrTapped(of), None))
}

/// What must hold for a permanent not to enter tapped: one thing, or several joined by "or" ("you have two or more
/// opponents or a player has 13 or less life").
pub(super) fn holds(r: &mut Reader<'_>) -> Option<Condition> {
    let first = held(r)?;
    if let Some(all) = r.attempt(|r| and_also(r, &first)) {
        return Some(all);
    }
    let mut any = vec![first];
    while let Some(next) = r.attempt(|r| {
        r.need("or")?;
        held(r)
    }) {
        any.push(next);
    }
    if any.len() == 1 {
        any.pop()
    } else {
        Some(Condition::Any(any))
    }
}

/// "and an Urza's Power-Plant" after "you control an Urza's Mine": more kinds of permanent the same player controls, the
/// verb said once; all of them must be controlled.
fn and_also(r: &mut Reader<'_>, first: &Condition) -> Option<Condition> {
    let Condition::Compare {
        left: Amount::Count(Selector(preds)),
        op: Cmp::Ge,
        right: Amount::Fixed(1),
    } = first
    else {
        return None;
    };
    let who = preds.iter().find_map(|pred| match pred {
        Pred::ControlledBy(who) => Some(who.clone()),
        _ => None,
    })?;
    let mut all = vec![first.clone()];
    while r.word("and") {
        (r.word("a") || r.word("an")).then_some(())?;
        let mut kind = one_kind(r)?.0;
        kind.push(Pred::ControlledBy(who.clone()));
        all.push(Condition::Compare {
            left: Amount::Count(Selector(kind)),
            op: Cmp::Ge,
            right: Amount::Fixed(1),
        });
    }
    (all.len() > 1).then_some(Condition::All(all))
}

/// One thing that can hold: what a player controls, how many opponents there are, or how low a life total is.
fn held(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(control)
        .or_else(|| r.attempt(opponents))
        .or_else(|| r.attempt(low_life))
}

/// "you have two or more opponents".
fn opponents(r: &mut Reader<'_>) -> Option<Condition> {
    r.need("you have")?;
    let number = number_word(r.take_word()?)?;
    r.need("or more opponents")?;
    Some(Condition::Compare {
        left: Amount::Players(Ref::Opponents),
        op: Cmp::Ge,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// The players a life total is about and whether one of them is enough ("a player", "an opponent") or all must have it
/// ("each opponent", "each player").
const LIFE_SUBJECTS: [(&str, Ref, bool); 4] = [
    ("a player has", Ref::EachPlayer, true),
    ("an opponent has", Ref::Opponents, true),
    ("each opponent has", Ref::Opponents, false),
    ("each player has", Ref::EachPlayer, false),
];

/// "a player has 13 or less life", "an opponent has 10 or less life", "each opponent has 20 or more life": the lowest or
/// highest life total among the players, whichever one player or every player having it comes to.
fn low_life(r: &mut Reader<'_>) -> Option<Condition> {
    let (who, any) = LIFE_SUBJECTS
        .iter()
        .find_map(|(words, who, any)| r.words(words).then(|| (who.clone(), *any)))?;
    let life = i32::try_from(r.number()?).ok()?;
    let less = if r.words("or less life") {
        true
    } else if r.words("or more life") {
        false
    } else {
        return None;
    };
    // One player with at most the amount is the lowest total at most it; all of them is the highest total at most it.
    let left = if any == less {
        Amount::LowestLife(who)
    } else {
        Amount::HighestLife(who)
    };
    Some(Condition::Compare {
        left,
        op: if less { Cmp::Le } else { Cmp::Ge },
        right: Amount::Fixed(life),
    })
}

/// What a permanent must control for it not to enter tapped: "you control a Forest or a Plains",
/// "you control two or fewer other lands", "your opponents control eight or more lands".
pub(super) fn control(r: &mut Reader<'_>) -> Option<Condition> {
    let who = if r.words("you control") {
        Ref::You
    } else if r.words("your opponents control") {
        Ref::Opponents
    } else {
        return None;
    };
    let (op, number, selector) = if r.words("your commander") {
        (Cmp::Ge, 1, your_commander())
    } else if r.word("a") || r.word("an") {
        (Cmp::Ge, 1, one_kind(r)?)
    } else if r.words("at least") {
        let number = number_word(r.take_word()?)?;
        (Cmp::Ge, number, phrase(r, Form::All)?)
    } else {
        // "nine or fewer" and "9 or fewer" ("Name Sticker" Goblin).
        let number = match r.number() {
            Some(number) => number,
            None => number_word(r.take_word()?)?,
        };
        let op = if r.words("or more") {
            Cmp::Ge
        } else if r.words("or fewer") {
            Cmp::Le
        } else {
            return None;
        };
        (op, number, phrase(r, Form::All)?)
    };
    // Who controls it is the verb's, not a suffix of the phrase.
    let mut preds = selector.0;
    if preds
        .iter()
        .any(|pred| matches!(pred, Pred::ControlledBy(_)))
    {
        return None;
    }
    preds.push(Pred::ControlledBy(who));
    Some(Condition::Compare {
        left: Amount::Count(Selector(preds)),
        op,
        right: Amount::Fixed(i32::try_from(number).ok()?),
    })
}

/// "your commander": the card its owner designated, whoever controls it now (the controller is the verb's).
fn your_commander() -> Selector {
    Selector(vec![Pred::Commander, Pred::OwnedBy(Ref::You)])
}

/// One thing after "a": "planeswalker", "basic land", "Forest or a Plains", "Mount or Vehicle".
pub(super) fn one_kind(r: &mut Reader<'_>) -> Option<Selector> {
    let first = phrase(r, Form::Subject)?;
    let [Pred::Subtype(_)] = first.0.as_slice() else {
        return Some(first);
    };
    let mut kinds = first.0;
    while r.word("or") {
        let _ = r.word("a") || r.word("an");
        kinds.push(Pred::Subtype(Subtype(subtype(r)?)));
    }
    Some(Selector(if kinds.len() > 1 {
        vec![Pred::AnyOf(kinds)]
    } else {
        kinds
    }))
}

/// The wordings of "the players play with their hands revealed", by the players it names.
const EP27_HANDS: [(&str, Ref); 3] = [
    ("play with your hand revealed", Ref::You),
    (
        "your opponents play with their hands revealed",
        Ref::Opponents,
    ),
    ("players play with their hands revealed", Ref::EachPlayer),
];

/// "Players play with their hands revealed.", "Your opponents play with ...", "Play with your hand revealed."
fn ep27_hand_revealed(r: &mut Reader<'_>) -> Option<Ref> {
    EP27_HANDS
        .iter()
        .find(|(text, _)| r.words(text))
        .map(|(_, who)| who.clone())
}

/// The sentence of a `RevealHand` rule; none for players it has no wording for.
fn ep27_hand_revealed_text(who: &Ref) -> Option<String> {
    let (text, _) = EP27_HANDS.iter().find(|(_, named)| named == who)?;
    let mut chars = text.chars();
    let first = chars.next()?;
    Some(first.to_uppercase().chain(chars).collect())
}

/// "~ can't be countered.", "~ attacks each combat if able.", "All creatures attack each combat if able.",
/// "Play with the top card of your library revealed."
fn rule(r: &mut Reader<'_>) -> Option<Ability> {
    let rule = if r.words("play with the top card of your library revealed") {
        GameRule::RevealTop(Ref::You)
    } else if let Some(who) = r.attempt(ep27_hand_revealed) {
        GameRule::RevealHand(who)
    } else if r
        .attempt(|r| {
            (r.words("a deck can have any number of cards named") && r.source()).then_some(())
        })
        .is_some()
    {
        GameRule::AnyNumberInDeck
    } else if let Some(most) = r.attempt(|r| {
        if !r.words("a deck can have up to") {
            return None;
        }
        let most = number_word(r.peek_word()?).filter(|most| *most > 1)?;
        r.skip();
        (r.words("cards named") && r.source()).then_some(most)
    }) {
        GameRule::UpToInDeck(most)
    } else if let Some(rule) = r.attempt(super::r303b_statics::r303b_rule_read) {
        rule
    } else if let Some(rule) = r.attempt(super::w17b_statics::w17b_read) {
        rule
    } else if let Some(rule) = r.attempt(super::r5501_echo::r5501_echo_rather) {
        rule
    } else if let Some(rule) = r.attempt(super::r5509_rules::r5509_rule_read) {
        rule
    } else if let Some(rule) = r.attempt(player_rule) {
        rule
    } else if let Some(rule) = r.attempt(super::w8a_declaration_limits::w8a_limit) {
        rule
    } else if let Some(rule) = r.attempt(super::r5502_attack_with_one::r5502_read) {
        rule
    } else if let Some(rule) = r.attempt(super::r5502_blocked_by_one::r5502_read) {
        rule
    } else if r.source() {
        if r.words("can be your commander") {
            GameRule::CanBeCommander
        } else if r.words("can't be countered") {
            return Some(Ability::Rule {
                rule: GameRule::CantBeCountered(Ref::This),
                condition: None,
                from: ZoneKind::Stack,
            });
        } else if r.words("attacks each combat if able") {
            GameRule::MustAttack(Ref::This)
        } else if r.words("blocks each combat if able") {
            GameRule::MustBlock(Ref::This)
        } else {
            return None;
        }
    } else if let Some(spells) = r.attempt(super::c11h_rules::c11h_cant_be_countered) {
        return Some(spells);
    } else {
        let who = plural(r)?;
        if r.words("attack each combat if able") {
            GameRule::MustAttack(who)
        } else if r.words("block each combat if able") {
            GameRule::MustBlock(who)
        } else {
            return None;
        }
    };
    Some(Ability::Rule {
        rule,
        condition: None,
        from: ZoneKind::Battlefield,
    })
}

/// "You may activate the loyalty abilities of planeswalkers you control twice each turn rather than only once."
/// The rule that lets a player's creatures boast twice on each of their turns (Birgi).
const R4701_BOAST_TWICE: &str =
    "creatures you control can boast twice during each of your turns rather than once";

const LOYALTY_TWICE: &str = "you may activate the loyalty abilities of planeswalkers you control twice each turn rather than only once";

/// The rule of Urza, Planeswalker, lowercase.
const P158_LOYALTY_TWICE_THIS: &str =
    "you may activate the loyalty abilities of ~ twice each turn rather than only once";

/// The rules about a player's hand, land plays and library: "You have no maximum hand size.", "You may play an
/// additional land on each of your turns.", "You may look at the top card of your library any time."
fn player_rule(r: &mut Reader<'_>) -> Option<GameRule> {
    if r.words("you have no maximum hand size") {
        return Some(GameRule::NoMaxHandSize(Ref::You));
    }
    if r.words("players have no maximum hand size") {
        return Some(GameRule::NoMaxHandSize(Ref::EachPlayer));
    }
    if r.words(LOYALTY_TWICE) {
        return Some(GameRule::LoyaltyTwice(Ref::You));
    }
    if r.words(P158_LOYALTY_TWICE_THIS) {
        return Some(GameRule::P158LoyaltyTwiceThis);
    }
    if r.words(R4701_BOAST_TWICE) {
        return Some(GameRule::BoastTwice(Ref::You));
    }
    if r.words("you control your opponents while they're searching their libraries") {
        return Some(GameRule::ControlSearches(Ref::Opponents));
    }
    if let Some(rule) = r.attempt(|r| {
        r.need("while an opponent is searching their library")?;
        r.punct(',').then_some(())?;
        r.need("they exile each card they find")?;
        r.punct('.').then_some(())?;
        r.need("you may play those cards for as long as they remain exiled")?;
        r.punct(',').then_some(())?;
        r.need("and you may spend mana as though it were mana of any color to cast them")?;
        Some(GameRule::ExileFound(Ref::Opponents))
    }) {
        return Some(rule);
    }
    if r.words("you gain life rather than lose life from radiation") {
        return Some(GameRule::RadiationGainsLife(Ref::You));
    }
    if let Some(rule) = r.attempt(super::rmt4_untap_limit::read) {
        return Some(rule);
    }
    if r.words("skip your draw step") {
        return Some(GameRule::SkipDrawStep(Ref::You));
    }
    if r.words(R6007_EXHAUST_AGAIN) {
        return Some(GameRule::R6007ExhaustAgain(Ref::You));
    }
    if r.words("you may look at the top card of your library any time") {
        return Some(GameRule::LookAtTopAnyTime(Ref::You));
    }
    if let Some(rule) = life_gain::rule(r) {
        return Some(rule);
    }
    if let Some(rule) = r.attempt(super::c4_rules::read) {
        return Some(rule);
    }
    if let Some(rule) = r.attempt(super::r6402_change_roll::r6402_read) {
        return Some(rule);
    }
    if let Some(rule) = r.attempt(super::r4707_costs::read) {
        return Some(rule);
    }
    if let Some(rule) = r.attempt(|r| {
        r.need("while voting")?;
        r.punct(',').then_some(())?;
        r.need("you may vote an additional time")?;
        Some(GameRule::VoteAgain(Ref::You))
    }) {
        return Some(rule);
    }
    if let Some(rule) = r.attempt(|r| {
        r.need("while voting")?;
        r.punct(',').then_some(())?;
        r.need("you get an additional vote")?;
        Some(GameRule::ExtraVote(Ref::You))
    }) {
        return Some(rule);
    }
    lands::additional(r)
}

/// A group of permanents: "all creatures", "creatures you control", "other creatures you control",
/// "creatures you control of the chosen type".
pub(super) fn plural(r: &mut Reader<'_>) -> Option<Ref> {
    if let Some(objects) = all(r) {
        return Some(objects);
    }
    let Selector(mut preds) = phrase(r, Form::All)?;
    if r.words("of the chosen color") {
        preds.push(Pred::ChosenColor);
    } else if r.words("of the chosen type") {
        preds.push(Pred::ChosenSubtype);
    }
    Some(Ref::Each(Selector(preds)))
}

/// The permanent a static ability changes: the card, what it is attached to or a group.
pub(super) fn subject(r: &mut Reader<'_>, itself: bool) -> Option<(Ref, bool)> {
    if itself && r.source() {
        // "this Spacecraft and creatures you control have hexproof": the card and a group it need not belong to.
        let and_group = r.attempt(|r| {
            r.word("and").then_some(())?;
            match plural(r)? {
                Ref::Each(group) if group.0.len() > 1 => Some(Pred::R117AllOf(group.0)),
                _ => None,
            }
        });
        return Some(match and_group {
            Some(group) => (
                Ref::Each(Selector(vec![Pred::AnyOf(vec![Pred::This, group])])),
                true,
            ),
            None => (Ref::This, false),
        });
    }
    let attached = r.attempt(|r| {
        (r.word("equipped") || r.word("enchanted")).then_some(())?;
        r.word("creature").then_some(())
    });
    if attached.is_some() {
        return Some((Ref::Attached, false));
    }
    if let Some(pair) = super::soulbond::subject(r) {
        return Some(pair);
    }
    if let Some(group) = each(r) {
        return Some((group, false));
    }
    plural(r).map(|group| (group, true))
}

/// "Enchanted land has ...": an Aura that enchants something other than a creature gives it an ability, and the data
/// holds the permanent as `Attached` all the same. Only a verb "has" follows; the writer says "land", "artifact" and
/// "permanent" for an ability given and no other noun.
fn enchanted_other(r: &mut Reader<'_>) -> Option<(Ref, bool)> {
    r.attempt(|r| {
        r.word("enchanted").then_some(())?;
        (r.word("land") || r.word("artifact") || r.word("permanent")).then_some(())?;
        (r.peek_word() == Some("has")).then_some((Ref::Attached, false))
    })
}

/// "~ can't block.", "Enchanted creature can't attack or block.", "~ can't be blocked.", "~ can't be blocked by
/// creatures with power 2 or less."
fn cannot(r: &mut Reader<'_>) -> Option<Ability> {
    // The condition may come first: "As long as you have the city's blessing, Detectives you control can't be blocked."
    let leading = leading_condition(r);
    // After a condition about the attached creature, "it" is that creature: "As long as another player controls
    // enchanted creature, it can't attack or block."
    let it = leading
        .as_ref()
        .and_then(as_long_as::subject_of)
        .filter(|_| r.word("it"));
    let (affected, _) = match it {
        Some(it) => (it, false),
        None => subject(r, true)?,
    };
    r.need("can't")?;
    let mods = if r.words("attack or block") {
        vec![Modification::CantAttack, Modification::CantBlock]
    } else if r.words("block and can't be blocked") {
        vec![Modification::CantBlock, Modification::CantBeBlocked]
    } else if r.words("be blocked by more than one creature") {
        vec![Modification::MaxBlockers(1)]
    } else if r.words("be blocked by") {
        vec![Modification::CantBeBlockedBy(phrase(r, Form::All)?)]
    } else if r.words("be blocked except by") {
        if let Some(count) = evasion::or_more(r) {
            vec![Modification::MinBlockers(count)]
        } else {
            vec![Modification::CantBeBlockedBy(evasion::except(phrase(
                r,
                Form::All,
            )?)?)]
        }
    } else if r.words(super::r371_owner::UNLESS_AT_OWNER) {
        vec![Modification::CantBeBlockedUnlessAttackingOwner]
    } else if r.words("be blocked") {
        vec![Modification::CantBeBlocked]
    } else if let Some(restriction) = r.attempt(|r| {
        r.word("attack").then_some(())?;
        w6a_attacks_you::w6a_whom(r)
    }) {
        vec![restriction]
    } else if r.word("attack") {
        vec![Modification::CantAttack]
    } else if r.word("block") {
        vec![Modification::CantBlock]
    } else {
        return None;
    };
    let condition = leading
        .or_else(|| r.attempt(|r| as_long_as::read(r, Some(&affected))))
        // "~ can't be blocked if you control a Spacecraft.": the "if" of a restriction is "as long as".
        .or_else(|| {
            r.attempt(|r| {
                r.word("if").then_some(())?;
                control(r)
            })
        });
    // The pair exists only while the card is paired: "Each of those creatures has ..." alone names nobody.
    if !super::soulbond::allowed(&affected, condition.as_ref()) {
        return None;
    }
    Some(statics(affected, mods, condition))
}

/// The tails "if you control a Spacecraft" a restriction is also worded with, for a condition of what a player controls.
fn r117_if_tails(mods: &[Modification], helds: &[String]) -> Vec<String> {
    let restriction = |m: &Modification| {
        matches!(
            m,
            Modification::CantAttack
                | Modification::CantBlock
                | Modification::CantBeBlocked
                | Modification::CantBeBlockedBy(_)
        )
    };
    if mods.is_empty() || !mods.iter().all(restriction) {
        return Vec::new();
    }
    helds
        .iter()
        .filter(|held| {
            held.starts_with("you control ") || held.starts_with("your opponents control ")
        })
        .map(|held| format!(" if {held}"))
        .collect()
}

/// The condition a sentence opens with: "As long as it's your turn, ...".
pub(super) fn leading_condition(r: &mut Reader<'_>) -> Option<Condition> {
    r.attempt(|r| {
        // "During your turn, creature tokens you control get +1/+4."
        let condition = as_long_as::read(r, None)
            .or_else(|| r.words("during your turn").then_some(Condition::YourTurn))?;
        r.punct(',').then_some(condition)
    })
}

/// "Equipped creature gets +2/+0.", "Creatures you control have haste.", "Enchanted creature gets
/// +1/+1 and has flying.", "Equipped creature gets +2/+2 and has protection from white and from black.", "~ has haste as
/// long as an opponent has 10 or less life."; an X means nothing to a permanent, so it is not read. The card itself is
/// given something only under a condition.
fn modifies(r: &mut Reader<'_>) -> Option<Ability> {
    // The condition may come first: "As long as you're the monarch, permanents you control have hexproof."
    let leading = leading_condition(r);
    // After a condition about the card itself, "it" is the card: "As long as ~ is monstrous, it has menace."
    let it = leading
        .as_ref()
        .and_then(as_long_as::subject_of)
        .filter(|_| r.word("it"));
    // "As long as ~ has three or more fire counters on it, it's an artifact creature."
    let its = leading
        .as_ref()
        .and_then(as_long_as::subject_of)
        .filter(|_| it.is_none() && r.word("it's"));
    if let Some(its) = its {
        r.words("an artifact creature").then_some(())?;
        return Some(statics(
            its,
            super::becomes::artifact_creature_mods(),
            leading,
        ));
    }
    let (affected, plural) = if let Some(it) = it {
        (it, false)
    } else {
        subject(r, true).or_else(|| enchanted_other(r))?
    };
    // "Equipped creature gets +X/+X, where X is the number of creature cards in all graveyards."
    let named = where_x::ahead(r);
    let x_free = std::mem::replace(&mut r.x_free, false);
    let outer = std::mem::replace(&mut r.where_x, named);
    let granting = std::mem::replace(&mut r.static_grant, true);
    // "Enchanted creature gets +1/+1 for each Aura attached to it": "it" is the card or what it is attached to.
    let itself = matches!(affected, Ref::This | Ref::Attached).then(|| affected.clone());
    let outer_subject = r.subject.clone();
    if itself.is_some() {
        r.subject = itself;
    }
    let mods = r.attempt(|r| {
        // "Enchanted creature is a Treefolk with base power and toughness 0/4 and loses all abilities."
        if affected == Ref::Attached
            && let Some(form) = r.attempt(aura_forms::form)
        {
            return Some(form);
        }
        if let Some(lost) = r.attempt(|r| super::lost_abilities::form(r, plural)) {
            return Some(lost);
        }
        predicate_mods(r, plural)
    });
    r.x_free = x_free;
    r.where_x = outer;
    r.static_grant = granting;
    r.subject = outer_subject;
    let mut mods = mods?;
    if named {
        let count = where_x::counted(r)?;
        mods = where_x::put_in(&mods, &count)?;
    }
    let condition = leading.or_else(|| r.attempt(|r| as_long_as::read(r, Some(&affected))));
    if !super::soulbond::allowed(&affected, condition.as_ref()) {
        return None;
    }
    if affected == Ref::This
        && condition.is_none()
        && !counts_stats(&mods)
        && !chosen_protection(&mods)
    {
        return None;
    }
    Some(statics(affected, mods, condition))
}

/// What a permanent gets and has: "gets +1/+1", "has flying", "gets +1/+1 and has flying", and as the last part "is
/// goaded" ("gets +2/+2 and is goaded", "has indestructible and is goaded", "gets +1/+1, has deathtouch, and is goaded").
pub(super) fn predicate_mods(r: &mut Reader<'_>, plural: bool) -> Option<Vec<Modification>> {
    let (gets, has, is) = if plural {
        ("get", "have", "are")
    } else {
        ("gets", "has", "is")
    };
    // The last part: "and is goaded", "and can't be blocked by more than one creature".
    let lose = if plural { "lose" } else { "loses" };
    let tail = |r: &mut Reader<'_>| {
        if r.words(&format!("and {is} goaded")) {
            Some(Modification::Goaded)
        } else if r.words(&format!("and can't {}", super::r371_owner::UNLESS_AT_OWNER)) {
            Some(Modification::CantBeBlockedUnlessAttackingOwner)
        } else if r.words("and can't be blocked by more than one creature") {
            Some(Modification::MaxBlockers(1))
        } else if let Some(restriction) = r.attempt(|r| {
            r.word("and").then_some(())?;
            w6a_attacks_you::w6a_restriction(r)
        }) {
            Some(restriction)
        } else if r.words(&format!("and {lose} all creature types")) {
            Some(Modification::SetCreatureTypes(Vec::new()))
        } else {
            None
        }
    };
    if !plural && r.words("isn't a creature") {
        return Some(vec![Modification::RemoveType(CardType::Creature)]);
    }
    if !plural && r.words("can't be turned face up") {
        return Some(vec![Modification::CantBeTurnedFaceUp]);
    }
    if r.words(&format!("{lose} all creature types")) {
        return Some(vec![Modification::SetCreatureTypes(Vec::new())]);
    }
    if let Some(land_types) = r.attempt(|r| super::land_types::mods(r, plural)) {
        return Some(land_types);
    }
    let mut mods = Vec::new();
    if r.word(gets) {
        let stats = power_toughness(r)?;
        mods.push(counted_stats(r, stats)?);
        if let Some(last) = tail(r) {
            mods.push(last);
            return Some(mods);
        }
        // ", where X is ..." names the X of the change and ends the clause.
        if r.at_punct(',') && r.word_at(1) == Some("where") {
            return Some(mods);
        }
        let listed = r.punct(',');
        if listed || r.word("and") {
            // "Equipped creature gets +1/+0 and is a Monk in addition to its other types."
            if let Some(kind) = r.attempt(|r| of_a_kind(r, is)) {
                mods.push(kind);
                return Some(mods);
            }
            // "Equipped creature gets +10/+10 and loses flying."
            if let Some(lost) = r.attempt(|r| {
                r.word(lose).then_some(())?;
                keyword(r)
            }) {
                mods.push(Modification::RemoveKeyword(lost));
                return Some(mods);
            }
            r.word(has).then_some(())?;
            mods.extend(gives(r)?);
        }
        if listed {
            r.punct(',').then_some(())?;
            if let Some(last) = tail(r) {
                mods.push(last);
            } else {
                mods.push(of_a_kind(r, is)?);
            }
        }
        return Some(mods);
    }
    // "Enchanted creature has base power and toughness 8/8 and has ...": the size comes first.
    if let Some(base) = r.attempt(|r| base_stats(r, has)) {
        mods.push(base);
        if r.words(&format!("and {has}")) {
            mods.extend(gives(r)?);
        }
        mods.extend(tail(r));
        return Some(mods);
    }
    r.word(has).then_some(())?;
    mods.extend(gives(r)?);
    mods.extend(tail(r));
    Some(mods)
}

/// "has base power and toughness 8/8": the size a permanent has whatever its card prints.
fn base_stats(r: &mut Reader<'_>, has: &str) -> Option<Modification> {
    r.word(has).then_some(())?;
    r.words("base power and toughness").then_some(())?;
    let power = i32::try_from(r.number()?).ok()?;
    r.punct('/').then_some(())?;
    let toughness = i32::try_from(r.number()?).ok()?;
    Some(Modification::SetPT {
        power: Amount::Fixed(power),
        toughness: Amount::Fixed(toughness),
    })
}

/// "and is a Monk in addition to its other types" (the "and" optional): the creature type a permanent gets as well.
fn of_a_kind(r: &mut Reader<'_>, is: &str) -> Option<Modification> {
    r.word("and");
    r.word(is).then_some(())?;
    (r.word("a") || r.word("an")).then_some(())?;
    let kind = subtype(r)?;
    r.words("in addition to its other types")
        .then_some(Modification::AddSubtype(Subtype(kind)))
}

/// What a permanent is given: keywords, or one activated or triggered ability in quotes ("Enchanted creature has
/// \"{R}, {T}: Copy target instant or sorcery spell you control.\"", "Lands you control have \"{T}: Add one mana of any
/// color.\"", "Sliver creatures you control have \"When this creature enters, ...\"").
pub(super) fn gives(r: &mut Reader<'_>) -> Option<Vec<Modification>> {
    if let Some(ability) = quoted_ability(r) {
        return Some(vec![Modification::GrantAbility(Arc::new(ability))]);
    }
    let mut mods = granted(r)?;
    // "Enchanted creature has flying and \"Sacrifice a creature: ~ gets +2/+1 until end of turn.\""
    if let [Modification::AddKeyword(_)] = mods.as_slice()
        && let Some(ability) = r.attempt(|r| {
            r.need("and")?;
            quoted_ability(r)
        })
    {
        mods.push(Modification::GrantAbility(Arc::new(ability)));
    }
    Some(mods)
}

/// One activated or triggered ability in quotes.
pub(super) fn quoted_ability(r: &mut Reader<'_>) -> Option<Ability> {
    r.quoted(abilities::activated)
        .or_else(|| r.quoted(abilities::triggered))
        .or_else(|| r.quoted(super::dk1a_attached::granted_static))
}

/// What `gives` reads, written back.
pub(super) fn given_text(mods: &[Modification]) -> Option<String> {
    match mods {
        [Modification::GrantAbility(ability)]
            if super::dk1a_attached::granted_static_text(ability).is_some() =>
        {
            super::dk1a_attached::granted_static_text(ability)
        }
        [Modification::GrantAbility(ability)]
            if matches!(
                **ability,
                Ability::Activated { .. } | Ability::Triggered { .. } | Ability::Loyalty { .. }
            ) =>
        {
            Some(format!(
                "\"{}\"",
                super::rmt7_atoms::rmt7_bracketed_loyalty(ability, render::ability(ability)?)?
            ))
        }
        // A static ability in quotes: "Creature tokens you control get +2/+2".
        [Modification::GrantAbility(ability)]
            if matches!(**ability, Ability::Static { .. })
                && super::e10c_granted::e10c_given_text(mods).is_none() =>
        {
            Some(format!("\"{}\"", render::ability(ability)?))
        }
        [Modification::GrantAbility(_), ..] => super::e10c_granted::e10c_given_text(mods),
        [
            keyword @ Modification::AddKeyword(_),
            Modification::GrantAbility(ability),
        ] if matches!(
            **ability,
            Ability::Activated { .. } | Ability::Triggered { .. }
        ) =>
        {
            Some(format!(
                "{} and \"{}\"",
                granted_text(std::slice::from_ref(keyword))?,
                render::ability(ability)?
            ))
        }
        _ => granted_text(mods),
    }
}

/// The count of a spell's own cost increase for each target beyond the first.
fn beyond_the_first() -> Amount {
    Amount::Sum(vec![Amount::TargetCount(0), Amount::Fixed(-1)])
}

/// Whether the count is the targets beyond the first.
pub(super) fn counts_targets(per: &Amount) -> bool {
    *per == beyond_the_first()
}

/// The spells a cost modifier names: "This spell", "Noncreature spells", "Artifact spells you cast", "Spells your opponents
/// cast", "Spells you cast from anywhere other than your hand". The flag says the spell is the card itself.
pub(super) fn cost_subject(r: &mut Reader<'_>) -> Option<(Selector, bool)> {
    if r.source() {
        return Some((Selector::this(), true));
    }
    let first = match r.attempt(cost_conditions::shared_spells) {
        Some(shared) => shared,
        None => phrase(r, Form::All)?,
    };
    let mut applies_to = cost_conditions::more_spells(r, first)?;
    (applies_to.0.first() == Some(&Pred::Spell)).then_some(())?;
    // "Spells with the chosen name you cast": read here only, where the name is the one the permanent chose.
    if r.words("with the chosen name") {
        applies_to.0.push(Pred::ChosenName);
    }
    if r.words("you cast") {
        applies_to.0.push(Pred::ControlledBy(Ref::You));
    } else if r.words("your opponents cast") {
        applies_to.0.push(Pred::ControlledBy(Ref::Opponents));
    }
    // "Spells your opponents cast with the chosen name": the name belongs to the spells, before who casts them.
    if let Some(Pred::ControlledBy(_)) = applies_to.0.last()
        && r.words("with the chosen name")
    {
        let at = applies_to.0.len() - 1;
        applies_to.0.insert(at, Pred::ChosenName);
    }
    // "Creature spells you cast with power 4 or greater": a number of the spell after who casts it.
    if let Some(number) = r.attempt(|r| match selectors::suffix(r, Form::All)? {
        number @ Pred::Compare { .. } => Some(number),
        _ => None,
    }) {
        applies_to.0.push(number);
    }
    if r.words("from anywhere other than your hand") {
        applies_to.0.push(not_cast_from_hand());
    }
    Some((applies_to, false))
}

/// "Cast from anywhere other than your hand".
fn not_cast_from_hand() -> Pred {
    Pred::Not(Box::new(Pred::CastFrom(ZoneKind::Hand)))
}

/// The mana of a cost change and whether it is `{X}` (then one mana is changed as many times as "where X is" counts).
pub(super) fn cost_mana(r: &mut Reader<'_>) -> Option<(ManaCostX, bool)> {
    let mut text = String::new();
    while let Some(symbol) = r.symbol() {
        text.extend(["{", symbol, "}"]);
    }
    let mana: ManaCostX = text.parse().ok()?;
    if text == "{X}" {
        return Some(("{1}".parse().ok()?, true));
    }
    (!mana.has_x()).then_some((mana, false))
}

/// How many times the mana changes the cost: once, for each target beyond the first, for each thing counted, or as
/// many times as the number "where X is" gives.
pub(super) fn cost_times(r: &mut Reader<'_>, itself: bool, x: bool) -> Option<Amount> {
    if let Some(tallied) = r.attempt(|r| super::c11a_turn_costs::c11a_turn_count(r, x)) {
        return Some(tallied);
    }
    if !x && let Some(types) = r.attempt(super::r4703_reads::r4703_sacrificed_types) {
        return Some(types);
    }
    if !itself
        && !x
        && let Some(counted) = r.attempt(super::r402_spell_costs::r402_for_each)
    {
        return Some(counted);
    }
    if x {
        r.punct(',').then_some(())?;
        r.need("where x is")?;
        // A count of objects is "for each" ("{1} less to cast for each artifact you control").
        let amount = defining::counting(r)?;
        return (!matches!(amount, Amount::Count(_))).then_some(amount);
    }
    if itself && r.words("for each target beyond the first") {
        return Some(beyond_the_first());
    }
    Some(r.attempt(for_each).unwrap_or_else(Amount::one))
}

/// "Noncreature spells cost {1} more to cast.", "Artifact spells you cast cost {1} less to cast.", "Spells your
/// opponents cast cost {1} more to cast.", "This spell costs {1} more to cast for each target beyond the first.",
/// "This spell costs {1} less to cast for each creature card in your graveyard.", "This spell costs {X} less to cast,
/// where X is the total power of creatures you control."
fn cost_modifier(r: &mut Reader<'_>) -> Option<Ability> {
    let leading = r.attempt(cost_conditions::leading);
    let (mut applies_to, itself) = cost_subject(r)?;
    r.need(if itself { "costs" } else { "cost" })?;
    let (mana, x) = cost_mana(r)?;
    let change = if r.word("more") {
        CostChange::Increase
    } else if r.word("less") {
        CostChange::Reduce
    } else {
        return None;
    };
    r.need("to cast")?;
    let per = cost_times(r, itself, x)?;
    let wanted = (itself && leading.is_none())
        .then(|| r.attempt(cost_conditions::c9_fight_targets))
        .flatten();
    let condition = match (leading, wanted) {
        (Some(held), _) => Some(held),
        (None, Some(wanted)) => {
            applies_to.0.push(Pred::Targeting(wanted));
            None
        }
        (None, None) => r.attempt(cost_conditions::trailing),
    };
    Some(Ability::CostModifier {
        targeting: None,
        applies_to,
        change,
        mana,
        per,
        condition,
        activating: None,
        by: None,
        least: 0,
        life: 0,
    })
}

/// The spells a cost modifier names, as the card words them before "cost".
pub(super) fn cost_subject_text(applies_to: &Selector) -> Option<String> {
    if *applies_to == Selector::this() {
        return Some("~".to_owned());
    }
    let mut other = false;
    let (mut who, mut spells) = (None, Vec::new());
    for pred in &applies_to.0 {
        match pred {
            Pred::ControlledBy(Ref::You) if who.is_none() => who = Some(" you cast"),
            Pred::ControlledBy(Ref::Opponents) if who.is_none() => {
                who = Some(" your opponents cast");
            }
            Pred::ControlledBy(_) => return None,
            _ if *pred == not_cast_from_hand() => other = true,
            _ => spells.push(pred.clone()),
        }
    }
    let selector = Selector(spells);
    (selector.0.first() == Some(&Pred::Spell)).then_some(())?;
    let cast = who.unwrap_or("");
    let group = match selector.0.as_slice() {
        [Pred::Spell, Pred::AnyOf(kinds)]
            if kinds.len() > 1
                && kinds
                    .iter()
                    .all(|kind| matches!(kind, Pred::Subtype(_) | Pred::Color(_))) =>
        {
            cost_conditions::spells_text(kinds)?
        }
        _ => phrase_text(&selector, Form::All)?,
    };
    let from = if other && who.is_some() {
        " from anywhere other than your hand"
    } else if other {
        return None;
    } else {
        ""
    };
    Some(format!("{group}{cast}{from}"))
}

/// The wordings of a cost change of spells, or of activated abilities of a kind with no condition; none for a change
/// with a target selector, a least amount or life.
fn cost_change_texts(ability: &Ability) -> Vec<String> {
    let Ability::CostModifier {
        targeting: None,
        applies_to,
        change,
        mana,
        per,
        condition,
        activating,
        by: None,
        least: 0,
        life: 0,
    } = ability
    else {
        return Vec::new();
    };
    match (activating, condition) {
        (None, _) => cost_modifier_texts(applies_to, *change, mana, per, condition.as_ref()),
        (Some(kind), None) => super::g13g_activation_costs::g13g_activation_texts(
            *kind, applies_to, *change, mana, per,
        ),
        _ => Vec::new(),
    }
}

/// The wording of a cost modifier the template reads.
fn cost_modifier_texts(
    applies_to: &Selector,
    change: CostChange,
    mana: &ManaCostX,
    per: &Amount,
    condition: Option<&Condition>,
) -> Vec<String> {
    if let Some(text) =
        super::c11a_turn_costs::c11a_first_spell_text(applies_to, change, mana, per, condition)
    {
        return vec![text];
    }
    if let Some(wanted) = cost_conditions::c9_fight_targets_text(applies_to) {
        if condition.is_some() {
            return Vec::new();
        }
        return cost_sentences("~", &Selector::this(), change, mana, per, None)
            .into_iter()
            .map(|sentence| format!("{sentence}{wanted}"))
            .collect();
    }
    let Some(subject) = cost_subject_text(applies_to) else {
        return Vec::new();
    };
    let mut subjects = Vec::new();
    subjects.extend(cost_conditions::shared_subject_text(applies_to));
    subjects.extend(cost_conditions::cast_before_number(&subject));
    subjects.extend(super::e15b_entering::cast_before_chosen(&subject));
    subjects.push(subject);
    let mut texts: Vec<String> = subjects
        .into_iter()
        .flat_map(|subject| cost_sentences(&subject, applies_to, change, mana, per, condition))
        .map(|sentence| super::w21a_atoms::w21a_colored_only(sentence, change))
        .collect();
    // "Each artifact spell costs ...": the subject of one spell.
    if condition.is_none() {
        let each: Vec<String> = texts
            .iter()
            .filter_map(|text| super::r402_spell_costs::r402_each_spell(text))
            .collect();
        texts.extend(each);
    }
    texts
}

/// The sentences of a cost modifier whose spells are worded as `subject`.
pub(super) fn cost_sentences(
    subject: &str,
    applies_to: &Selector,
    change: CostChange,
    mana: &ManaCostX,
    per: &Amount,
    condition: Option<&Condition>,
) -> Vec<String> {
    let itself = *applies_to == Selector::this();
    let verb = if itself { "costs" } else { "cost" };
    let more = match change {
        CostChange::Increase => "more",
        CostChange::Reduce | CostChange::ReduceColored => "less",
        CostChange::R122ReduceOrGeneric => return Vec::new(),
    };
    if let Some(wordings) = super::c11a_turn_costs::c11a_turn_wordings(mana, per) {
        return wordings
            .into_iter()
            .filter(|_| condition.is_none())
            .map(|(mana, tail)| format!("{subject} {verb} {mana} {more} to cast{tail}"))
            .collect();
    }
    let mut tails = Vec::new();
    if per.is_one() {
        tails.push((mana.to_string(), String::new()));
    } else if itself && *per == beyond_the_first() {
        tails.push((
            mana.to_string(),
            " for each target beyond the first".to_owned(),
        ));
    } else if let Some(each) = (!itself)
        .then(|| super::r402_spell_costs::r402_for_each_text(per))
        .flatten()
        .or_else(|| super::r4703_reads::r4703_sacrificed_types_text(per))
        .or_else(|| for_each_text(per))
    {
        tails.push((mana.to_string(), format!(" for each {each}")));
    }
    // "{X} less to cast, where X is the number of differently named lands you control": a count of {1} each.
    if !per.is_one()
        && !matches!(per, Amount::Count(_))
        && mana.to_string() == "{1}"
        && let Some(count) = defining::counting_text(per)
    {
        tails.push(("{X}".to_owned(), format!(", where X is {count}")));
    }
    let sentences: Vec<String> = tails
        .into_iter()
        .map(|(mana, tail)| format!("{subject} {verb} {mana} {more} to cast{tail}"))
        .collect();
    let Some(held) = condition else {
        return sentences;
    };
    sentences
        .iter()
        .flat_map(|sentence| {
            cost_conditions::texts(held)
                .into_iter()
                .flat_map(move |fact| {
                    [
                        format!("{sentence} if {fact}"),
                        format!("if {fact}, {sentence}"),
                    ]
                })
        })
        .collect()
}

pub(super) fn statics(
    affected: Ref,
    mods: Vec<Modification>,
    condition: Option<Condition>,
) -> Ability {
    Ability::Static {
        affected,
        mods,
        condition,
        defining: false,
        from: ZoneKind::Battlefield,
    }
}

/// "Creatures your opponents control enter tapped", "Lands you control enter untapped": a group, not the permanent itself.
fn group_enters(ability: &Ability) -> Option<String> {
    let Ability::Replacement {
        when: ReplaceWhen::Enters { what },
        by,
        condition: None,
        from: ZoneKind::Battlefield,
    } = ability
    else {
        return None;
    };
    let how = match by {
        ReplaceBy::Tapped => "tapped",
        ReplaceBy::Untapped => "untapped",
        _ => return None,
    };
    if *what == Selector::this() {
        return None;
    }
    phrase_text(what, Form::All).map(|group| format!("{group} enter {how}"))
}

/// Every wording of a static ability, a replacement of the entering or a rule the readers produce;
/// empty for any other ability.
#[allow(clippy::too_many_lines)] // one arm for every kind of ability
pub fn texts(ability: &Ability) -> Vec<String> {
    let mut group =
        super::w5d_replaced::w5d_or_sentences(super::c11h_prevent::c11h_texts(ability), ability);
    group.extend(super::w14c_alt_costs::w14c_alt_cost_texts(ability));
    group.extend(super::e18a_first::free_activation_texts(ability));
    group.extend(super::clread27_loyalty::clread27_loyalty_texts(ability));
    group.extend(super::t15a_alt_costs::t15a_alt_cost_texts(ability));
    group.extend(super::w17c_cast_only::w17c_cast_only_texts(ability));
    group.extend(super::r405_cast_target::r405_cant_target_texts(ability));
    group.extend(super::ep32_discard::ep32_discarded_texts(ability));
    group.extend(super::w19a_flash::w19a_flash_texts(ability));
    group.extend(group_enters(ability));
    super::r109_entering::r109_wordings(ability, &mut group);
    let sentences = match ability {
        _ if !group.is_empty() => group,
        Ability::Replacement {
            when: ReplaceWhen::Enters { what },
            by,
            condition,
            from: ZoneKind::Battlefield,
        } if *what == Selector::this() => entering_texts(by, condition.as_ref()),
        Ability::Replacement {
            when: ReplaceWhen::Enters { what },
            by:
                ReplaceBy::WithCounters {
                    counter,
                    count,
                    tapped: false,
                },
            condition: None,
            from: ZoneKind::Battlefield,
        } => group_enters_with_texts(what, counter, count),
        Ability::Rule {
            rule: GameRule::NoLifeLossFromDamage(Ref::You),
            condition,
            from: ZoneKind::Battlefield,
        } => no_life_loss_texts(condition.as_ref()),
        Ability::Rule {
            rule,
            condition,
            from,
        } => rule_texts(rule, condition.as_ref(), *from),
        Ability::Static {
            affected: affected @ Ref::Each(Selector(spells)),
            mods,
            condition: None,
            defining: false,
            from: ZoneKind::Battlefield,
        } if spells.first() == Some(&Pred::Spell) => super::spell_keywords::texts(affected, mods),
        Ability::Static {
            affected: affected @ Ref::Each(Selector(cards)),
            mods,
            condition: None,
            defining: false,
            from: ZoneKind::Battlefield,
        } if super::card_grants::names_cards(cards) => super::card_grants::texts(affected, mods),
        Ability::Static {
            affected,
            mods,
            condition,
            defining: false,
            from: ZoneKind::Battlefield,
        } => {
            let mut written = static_texts(affected, mods, condition.as_ref());
            written.extend(evasion::texts(affected, mods, condition.as_ref()));
            written.extend(super::untap_rules::texts(
                affected,
                mods,
                condition.as_ref(),
            ));
            let last = super::r5501_attached::r5501_last_chosen(&written);
            written.extend(last);
            written
        }
        Ability::CostModifier { .. } => cost_change_texts(ability),
        Ability::Replacement {
            when: ReplaceWhen::LifeGain { .. },
            ..
        } => life_gain::replacement_sentences(ability),
        Ability::Replacement {
            when,
            by,
            condition: None,
            from: ZoneKind::Battlefield,
        } if replacements::handles(when) => replacements::sentences(when, by),
        Ability::Replacement {
            when,
            by,
            condition: None,
            from: ZoneKind::Battlefield,
        } if crate::r406_actions::r406_is_action(when) => super::r406_actions::r406_texts(when, by),
        Ability::Replacement {
            when: ReplaceWhen::BecomesAttached { what },
            by,
            condition: None,
            from: ZoneKind::Battlefield,
        } => super::r5501_attached::r5501_as_attached_texts(what, by),
        Ability::Static { defining: true, .. } => defining::sentences(ability),
        _ => Vec::new(),
    };
    sentences
        .iter()
        .map(|sentence| format!("{}.", capitalize(sentence)))
        .collect()
}

#[allow(clippy::too_many_lines)]
fn entering_texts(by: &ReplaceBy, condition: Option<&Condition>) -> Vec<String> {
    match (by, condition) {
        (ReplaceBy::Tapped, None) => vec!["~ enters tapped".to_owned()],
        (ReplaceBy::EntersPrepared, None) => vec!["~ enters prepared".to_owned()],
        (ReplaceBy::UnderChosenOpponent, None) => {
            vec![super::ep28_under::UNDER_OPPONENT.to_owned()]
        }
        (ReplaceBy::Tapped, Some(Condition::Not(held))) => holds_texts(held)
            .into_iter()
            .map(|held| format!("~ enters tapped unless {held}"))
            .collect(),
        (ReplaceBy::Tapped, Some(held)) => control_texts(held)
            .into_iter()
            .map(|held| format!("if {held}, ~ enters tapped"))
            .collect(),
        (
            ReplaceBy::WithCounters {
                counter,
                count,
                tapped,
            },
            None,
        ) => {
            // "enters tapped with two charge counters" and "enters tapped and with three coin counters".
            let ways: &[&str] = if *tapped {
                &[" tapped", " tapped and"]
            } else {
                &[""]
            };
            // A counted number is X, named at the end of the sentence.
            let (shown, tail) = match defining::value_text(count) {
                Some(said) => (Amount::X, format!(", where X is {said}")),
                None => (count.clone(), String::new()),
            };
            let counted = if *tapped {
                Vec::new()
            } else {
                super::gn1q_enters::gn1q_enters_texts(counter, count)
            };
            let Some(counters) = counters::entering_text(counter, &shown) else {
                return counted;
            };
            ways.iter()
                .map(|way| format!("~ enters{way} with {counters} on it{tail}"))
                .chain(counted)
                .collect()
        }
        (
            ReplaceBy::WithCounters { counter, count, .. },
            Some(Condition::CastWith(CastWay::Escape)),
        ) => counters::entering_text(counter, count)
            .map(|counters| format!("~ escapes with {counters} on it"))
            .into_iter()
            .collect(),
        (ReplaceBy::Choose(EntersChoice::Color), None) => {
            vec!["As ~ enters, choose a color".to_owned()]
        }
        (ReplaceBy::Choose(EntersChoice::ColorOtherThan(other)), None) => {
            let other = color_name(*other);
            vec![
                format!("As ~ enters, choose a color other than {other}"),
                format!("As it enters, choose a color other than {other}"),
            ]
        }
        (ReplaceBy::Choose(EntersChoice::CreatureType), None) => {
            vec!["As ~ enters, choose a creature type".to_owned()]
        }
        (ReplaceBy::Choose(EntersChoice::Colors(n)), None) => super::amounts::count_word(*n)
            .map(|n| format!("As ~ enters, choose {n} colors"))
            .into_iter()
            .collect(),
        (ReplaceBy::Choose(EntersChoice::Players(n)), None) => super::amounts::count_word(*n)
            .map(|n| format!("As ~ enters, choose {n} players"))
            .into_iter()
            .collect(),
        (ReplaceBy::Choose(EntersChoice::ColorAndCreatureType), None) => {
            vec!["As ~ enters, choose a color and a creature type".to_owned()]
        }
        (ReplaceBy::Choose(EntersChoice::LandType), None) => {
            vec!["As ~ enters, choose a land type".to_owned()]
        }
        (ReplaceBy::Choose(EntersChoice::Player), None) => {
            vec!["As ~ enters, choose a player".to_owned()]
        }
        (ReplaceBy::Choose(EntersChoice::Opponent), None) => {
            vec!["As ~ enters, choose an opponent".to_owned()]
        }
        (ReplaceBy::OpponentChooses(EntersChoice::CreatureType), None) => {
            vec!["As ~ enters, an opponent chooses a creature type".to_owned()]
        }
        (ReplaceBy::OpponentChooses(EntersChoice::Color), None) => {
            vec!["As ~ enters, an opponent chooses a color".to_owned()]
        }
        (
            ReplaceBy::Choose(
                kind @ (EntersChoice::CardType
                | EntersChoice::BasicLandType
                | EntersChoice::R702CraftedSharedType
                | EntersChoice::CardTypeOf(_)),
            ),
            None,
        ) => super::e15b_entering::choose_type_texts(*kind),
        (
            ReplaceBy::Choose(
                kind @ (EntersChoice::CardName
                | EntersChoice::NonlandCardName
                | EntersChoice::NoncreatureNonlandCardName
                | EntersChoice::NonbasicLandCardName
                | EntersChoice::RevealedNonlandName),
            ),
            None,
        ) => super::r4702_names::r4702_name_texts(*kind),
        (ReplaceBy::PayLifeOrTapped(life), None) => vec![format!(
            "As ~ enters, you may pay {life} life. If you don't, it enters tapped"
        )],
        (ReplaceBy::RevealOrTapped(of), None) => reveal_texts(of),
        (ReplaceBy::BeholdOrTapped(of), None) => r5508_behold_texts(of),
        (
            ReplaceBy::PayOrGraveyard {
                cost,
                optional,
                r118_counter_each,
            },
            None,
        ) if r118_counter_each.is_empty() => {
            super::e14b_entering::pay_or_graveyard_texts(cost, *optional)
        }
        (ReplaceBy::RevealOrTapped(of), Some(Condition::Not(held))) => {
            reveal_unless_texts(of, held)
        }
        (ReplaceBy::TappedForCounters { counter, count }, None) => {
            super::w13b_mill_rad::w13b_tapped_texts(counter, *count)
        }
        (ReplaceBy::WithCounterOf(kinds), None) => super::e15b_entering::counter_of_texts(kinds),
        (ReplaceBy::AsEnters(effects), None) => super::r304_as_enters::texts(effects),
        (ReplaceBy::ChooseAfter { first, choice }, None) => {
            super::r5504_look::r5504_texts(first, *choice)
        }
        (
            ReplaceBy::AsEntersWith {
                effects,
                counter,
                count,
            },
            None,
        ) => super::r304_as_enters::with_texts(effects, counter, count),
        (ReplaceBy::DayIfNeither, None) => {
            vec!["If it's neither day nor night, it becomes day as ~ enters".to_owned()]
        }
        (
            ReplaceBy::AsCopy {
                of,
                except,
                tapped,
                until_end_of_turn,
                must: false,
                counters,
                except_if,
                r109_embalmed,
                r707_when_you_do,
                r115_turned_up: false,
                r121_copied_counters: false,
            },
            None,
        ) if r707_when_you_do.is_empty()
            && counters.is_empty()
            && except_if.is_empty()
            && r109_embalmed.is_empty() =>
        {
            copies::enters_texts(of, except, *tapped, *until_end_of_turn)
        }
        (
            ReplaceBy::AsCopy {
                of,
                except,
                tapped,
                until_end_of_turn,
                must: false,
                counters,
                except_if,
                r109_embalmed,
                r707_when_you_do,
                r115_turned_up: false,
                r121_copied_counters: false,
            },
            None,
        ) if r707_when_you_do.is_empty() && except_if.is_empty() && r109_embalmed.is_empty() => {
            super::r305c_copies::r305c_counter_copy_texts(
                of,
                except,
                *tapped,
                *until_end_of_turn,
                counters,
            )
        }
        _ => Vec::new(),
    }
}

/// What holds for a permanent not to enter tapped, as `holds` reads it: one thing, or several joined by "or".
pub(super) fn holds_texts(condition: &Condition) -> Vec<String> {
    if let Some(turns) = super::rmt8_conditions::condition_text(condition) {
        return vec![turns];
    }
    let (list, joiner) = match condition {
        Condition::Any(list) => (list, " or "),
        Condition::All(list) => (list, " and "),
        _ => return control_texts(condition),
    };
    list.iter().fold(vec![String::new()], |written, item| {
        let choices = control_texts(item);
        written
            .iter()
            .flat_map(|start| {
                choices.iter().map(move |choice| {
                    if start.is_empty() {
                        choice.clone()
                    } else if joiner == " and " {
                        // "you control an Urza's Mine and an Urza's Power-Plant": the verb is said once.
                        let rest = choice.strip_prefix("you control ").unwrap_or(choice);
                        format!("{start}{joiner}{rest}")
                    } else {
                        format!("{start}{joiner}{choice}")
                    }
                })
            })
            .collect()
    })
}

/// "you control two or more basic lands", "you have two or more opponents", "an opponent has 10 or less life": one thing
/// that holds, as `held` reads it.
pub(super) fn control_texts(condition: &Condition) -> Vec<String> {
    if let Condition::Compare {
        left: Amount::Players(Ref::Opponents),
        op: Cmp::Ge,
        right: Amount::Fixed(number),
    } = condition
    {
        return u32::try_from(*number)
            .ok()
            .and_then(count_word)
            .map(|words| format!("you have {words} or more opponents"))
            .into_iter()
            .collect();
    }
    if let Condition::Compare {
        left: left @ (Amount::LowestLife(who) | Amount::HighestLife(who)),
        op: op @ (Cmp::Le | Cmp::Ge),
        right: Amount::Fixed(life),
    } = condition
    {
        let (less, any) = (
            *op == Cmp::Le,
            matches!(left, Amount::LowestLife(_)) == (*op == Cmp::Le),
        );
        return LIFE_SUBJECTS
            .iter()
            .find(|(_, subject, one)| subject == who && *one == any)
            .map(|(words, _, _)| {
                let end = if less { "less" } else { "more" };
                format!("{words} {life} or {end} life")
            })
            .into_iter()
            .collect();
    }
    let Condition::Compare {
        left: Amount::Count(Selector(preds)),
        op,
        right: Amount::Fixed(number),
    } = condition
    else {
        return Vec::new();
    };
    let Ok(number) = u32::try_from(*number) else {
        return Vec::new();
    };
    let mut rest: Vec<Pred> = preds.clone();
    let Some(at) = rest
        .iter()
        .position(|pred| matches!(pred, Pred::ControlledBy(_)))
    else {
        return Vec::new();
    };
    let (verb, one) = match rest.remove(at) {
        Pred::ControlledBy(Ref::You) => ("you control", true),
        Pred::ControlledBy(Ref::Opponents) => ("your opponents control", false),
        _ => return Vec::new(),
    };
    let selector = Selector(rest);
    if one && *op == Cmp::Ge && number == 1 && selector == your_commander() {
        return vec![format!("{verb} your commander")];
    }
    match (op, number) {
        (Cmp::Ge, 1) if one => single_texts(&selector)
            .into_iter()
            .map(|kind| format!("{verb} {kind}"))
            .collect(),
        // r7d: one or more among the opponents' permanents is "an opponent controls a ...".
        (Cmp::Ge, 1) => single_texts(&selector)
            .into_iter()
            .map(|kind| format!("an opponent controls {kind}"))
            .collect(),
        (Cmp::Ge | Cmp::Le, 2..) | (Cmp::Le, 1) => {
            let (Some(words), Some(group)) =
                (count_word(number), phrase_text(&selector, Form::All))
            else {
                return Vec::new();
            };
            let more = if *op == Cmp::Ge { "more" } else { "fewer" };
            let mut texts = vec![
                format!("{verb} {words} or {more} {group}"),
                format!("{verb} {number} or {more} {group}"),
            ];
            // "you control at least three other enchantments" (Invasion of Theros).
            if *op == Cmp::Ge {
                texts.push(format!("{verb} at least {words} {group}"));
            }
            texts
        }
        _ => Vec::new(),
    }
}

/// "a planeswalker", "a Forest or a Plains" and "a Forest or Plains".
pub(super) fn single_texts(selector: &Selector) -> Vec<String> {
    if let [Pred::AnyOf(kinds)] = selector.0.as_slice() {
        let names: Option<Vec<&str>> = kinds
            .iter()
            .map(|kind| match kind {
                Pred::Subtype(Subtype(name)) => Some(name.as_str()),
                _ => None,
            })
            .collect();
        let Some((first, others)) = names.as_deref().and_then(|names| names.split_first()) else {
            return Vec::new();
        };
        let with_articles: Vec<String> = others
            .iter()
            .map(|name| format!("{} {name}", article(name)))
            .collect();
        return vec![
            format!(
                "{} {first} or {}",
                article(first),
                with_articles.join(" or ")
            ),
            format!("{} {first} or {}", article(first), others.join(" or ")),
        ];
    }
    // "another Human": the card itself is left out of the count (t18); the phrase carries "another" as its article.
    if selector.0.contains(&Pred::Other) {
        return phrase_text(selector, Form::Subject)
            .filter(|text| text.starts_with("another "))
            .into_iter()
            .collect();
    }
    phrase_text(selector, Form::Subject)
        .map(|text| format!("{} {text}", article(&text)))
        .into_iter()
        .collect()
}

/// The wordings of a card's flash permission from its hand and of the revealed cards of hands and libraries.
fn ep27_rule_texts(
    rule: &GameRule,
    condition: Option<&Condition>,
    from: ZoneKind,
) -> Option<Vec<String>> {
    match (rule, from) {
        (GameRule::ControlSearches(Ref::Opponents), ZoneKind::Battlefield) => Some(vec![
            "You control your opponents while they're searching their libraries".to_owned(),
        ]),
        (_, ZoneKind::Hand) => {
            let mut texts = super::ep27_flash::ep27_flash_texts(rule, condition, from);
            texts.extend(super::r401_flash::r401_flash_texts(rule, condition, from));
            texts.extend(super::ep29_flash::ep29_flash_texts(rule, condition));
            texts.extend(super::r4701_flash::r4701_flash_texts(rule, condition));
            Some(texts)
        }
        (GameRule::RevealHand(who), ZoneKind::Battlefield) if condition.is_none() => {
            Some(ep27_hand_revealed_text(who).into_iter().collect())
        }
        (GameRule::RevealTop(Ref::You), ZoneKind::Battlefield) if condition.is_none() => {
            Some(vec![
                "Play with the top card of your library revealed".to_owned(),
            ])
        }
        (GameRule::RadiationGainsLife(Ref::You), ZoneKind::Battlefield) if condition.is_none() => {
            Some(vec![
                "You gain life rather than lose life from radiation".to_owned(),
            ])
        }
        _ => None,
    }
}

/// The rule of Elvish Refueler, lowercase.
const R6007_EXHAUST_AGAIN: &str = "during your turn, as long as you haven't activated an exhaust ability this turn, you may activate exhaust abilities as though they haven't been activated";

/// The wordings of the rules about a player's hand size, draw step and searches of a permanent.
fn player_rule_texts(rule: &GameRule) -> Option<Vec<String>> {
    Some(vec![match rule {
        GameRule::NoMaxHandSize(Ref::You) => "You have no maximum hand size".to_owned(),
        GameRule::NoMaxHandSize(Ref::EachPlayer) => "Players have no maximum hand size".to_owned(),
        GameRule::LoyaltyTwice(Ref::You) => {
            let mut text = LOYALTY_TWICE.to_owned();
            text[..1].make_ascii_uppercase();
            text
        }
        GameRule::P158LoyaltyTwiceThis => {
            let mut text = P158_LOYALTY_TWICE_THIS.to_owned();
            text[..1].make_ascii_uppercase();
            text
        }
        GameRule::BoastTwice(Ref::You) => {
            let mut text = R4701_BOAST_TWICE.to_owned();
            text[..1].make_ascii_uppercase();
            text
        }
        GameRule::SkipDrawStep(Ref::You) => "Skip your draw step".to_owned(),
        GameRule::R6007ExhaustAgain(Ref::You) => {
            let mut text = R6007_EXHAUST_AGAIN.to_owned();
            text[..1].make_ascii_uppercase();
            text
        }
        GameRule::ControlSearches(Ref::Opponents) => {
            "You control your opponents while they're searching their libraries".to_owned()
        }
        GameRule::ExileFound(Ref::Opponents) => "While an opponent is searching their library, they exile each card they find. You may play those cards for as long as they remain exiled, and you may spend mana as though it were mana of any color to cast them".to_owned(),
        _ => return None,
    }])
}

#[allow(clippy::too_many_lines)]
fn rule_texts(rule: &GameRule, condition: Option<&Condition>, from: ZoneKind) -> Vec<String> {
    if let Some(texts) = ep27_rule_texts(rule, condition, from) {
        return texts;
    }
    if from == ZoneKind::Battlefield
        && let Some(texts) = player_rule_texts(rule)
    {
        return texts;
    }
    if from == ZoneKind::Battlefield
        && condition.is_none()
        && let Some(text) = super::r5501_echo::r5501_echo_rather_text(rule)
    {
        return vec![text];
    }
    // Only a card that casts itself from its graveyard words a condition here; the others are said without one.
    if matches!(from, ZoneKind::Graveyard | ZoneKind::Exile) {
        return super::c8_eg_cast_itself::c8_eg_texts(rule, condition, from);
    }
    if let (GameRule::Cant { who, action }, ZoneKind::Battlefield) = (rule, from) {
        return super::r9w_cant::r9w_cant_texts(who, action, condition);
    }
    if condition.is_some() && from == ZoneKind::Battlefield {
        let mut written = super::gn1q_combat::gn1q_combat_texts(rule, condition);
        written.extend(super::gn1q_cast::gn1q_cast_texts(rule, condition));
        if !written.is_empty() {
            return written;
        }
    }
    if let Some(condition) = condition {
        return super::w14a_limits::w14a_limit_while_texts(rule, condition);
    }
    if from == ZoneKind::Battlefield {
        let written = super::gn1q_rules::gn1q_rule_texts(rule);
        if !written.is_empty() {
            return written;
        }
    }
    match (rule, from) {
        (GameRule::CantBeCountered(Ref::This), ZoneKind::Stack) => {
            vec!["~ can't be countered".to_owned()]
        }
        (GameRule::CantBeCountered(Ref::Each(_)), ZoneKind::Battlefield) => {
            super::c11h_rules::c11h_cant_be_countered_texts(rule)
        }
        (GameRule::LookAtTopAnyTime(Ref::You), ZoneKind::Battlefield) => {
            vec!["You may look at the top card of your library any time".to_owned()]
        }
        (GameRule::AdditionalLandPlays { who, count }, ZoneKind::Battlefield) => {
            lands::additional_texts(who, count)
        }
        (GameRule::MayCast(permission), ZoneKind::Battlefield) => {
            lands::from_a_zone_text(permission)
                .into_iter()
                .chain(lands::cast_from_the_top_text(permission))
                .chain(super::c11b_once::c11b_once_text(permission))
                .chain(super::gn1q_cast::gn1q_cast_texts(rule, None))
                .collect()
        }
        (GameRule::CantGainLife(who), ZoneKind::Battlefield) => life_gain::rule_sentences(who),
        (
            GameRule::CantSearch(_)
            | GameRule::OwnSpellsCantSearch(_)
            | GameRule::SearchTop { .. }
            | GameRule::DrawFromBottom(_)
            | GameRule::SkipExtraTurns(_)
            | GameRule::FlipTwoCoins(_)
            | GameRule::ExtraDie(_)
            | GameRule::ExtraPlanarDie(_)
            | GameRule::PlaneswalkLookTwo(_),
            ZoneKind::Battlefield,
        ) => super::c4_rules::texts(rule),
        (GameRule::R6402ChangeRoll { .. }, ZoneKind::Battlefield) => {
            super::r6402_change_roll::r6402_texts(rule)
        }
        (
            GameRule::KeepUnspentMana { .. }
            | GameRule::UnspentManaBecomes { .. }
            | GameRule::SpendManaAs { .. }
            | GameRule::DrawLimit { .. }
            | GameRule::AbilitiesAsThoughHaste(_)
            | GameRule::PayLifeForMana { .. }
            | GameRule::PayLifeForOneSymbol { .. }
            | GameRule::OpponentsCantMakeSacrifice(_)
            | GameRule::OpponentsCantMakeDiscardOrSacrifice(_),
            ZoneKind::Battlefield,
        ) => super::ep24_rules::ep24_rule_texts(rule),
        (GameRule::VoteAgain(Ref::You) | GameRule::ExtraVote(Ref::You), ZoneKind::Battlefield) => {
            vec![super::ep33_spend::ep33_vote_text(rule)]
        }
        (
            GameRule::GraveyardCardsUntargetable
            | GameRule::CantLoseGame { .. }
            | GameRule::CantCastSpells { .. }
            | GameRule::ToughnessAssignsDamage(_)
            | GameRule::LethalByPower(_)
            | GameRule::DevotionIncreased { .. }
            | GameRule::DamageAsInfect(_)
            | GameRule::VentureLimit { .. }
            | GameRule::CountersRemain,
            ZoneKind::Battlefield,
        ) => super::w17b_statics::w17b_texts(rule),
        (GameRule::Flagbearers, ZoneKind::Battlefield) => {
            super::r5509_rules::r5509_rule_texts(rule)
        }
        (
            GameRule::DamageAsWither
            | GameRule::ManaBurn
            | GameRule::KeepsDamage
            | GameRule::AttackAsThoughHasteAt(_),
            ZoneKind::Battlefield,
        ) => super::r303b_statics::r303b_rule_texts(rule),
        (GameRule::Combat { .. }, ZoneKind::Battlefield) => {
            let mut written = super::r7d_statics::combat_texts(rule);
            written.extend(super::r5502_blocked_by_one::r5502_texts(rule));
            written.add_new(super::gn1q_combat::gn1q_combat_texts(rule, None));
            written
        }
        (GameRule::UntapDuring { .. } | GameRule::UntapLimit { .. }, ZoneKind::Battlefield) => {
            super::rmt4_untap_limit::untap_rule_texts(rule)
        }
        (GameRule::Ce7DrawDuring(crate::refs::Ref::Opponents), ZoneKind::Battlefield) => {
            vec!["You draw a card during each opponent's draw step".to_owned()]
        }
        (GameRule::CanBeCommander, ZoneKind::Battlefield) => {
            vec!["~ can be your commander".to_owned()]
        }
        (GameRule::AnyNumberInDeck, ZoneKind::Battlefield) => {
            vec!["A deck can have any number of cards named ~".to_owned()]
        }
        (GameRule::UpToInDeck(most), ZoneKind::Battlefield) => count_word(*most)
            .map(|word| format!("A deck can have up to {word} cards named ~"))
            .into_iter()
            .collect(),
        (GameRule::MustAttack(who), ZoneKind::Battlefield) => each_combat(who, "attack"),
        (GameRule::MustAttackWithOne { .. }, ZoneKind::Battlefield) => {
            super::r5502_attack_with_one::r5502_texts(rule)
        }
        (GameRule::MustBlock(who), ZoneKind::Battlefield) => each_combat(who, "block"),
        (GameRule::DamageCantBePrevented { source, combat }, ZoneKind::Battlefield) => {
            prevention::static_texts(source, *combat)
        }
        (GameRule::AttackTax { .. }, ZoneKind::Battlefield) => {
            let mut written = super::attack_tax::static_texts(rule);
            written.extend(super::g11c_taxes::g11c_self_attack_texts(rule));
            written
        }
        (GameRule::BlockTax { .. }, ZoneKind::Battlefield) => {
            super::g11c_taxes::g11c_block_texts(rule)
        }
        (
            GameRule::AttackLimit(_) | GameRule::AttackLimitAt { .. } | GameRule::BlockLimit(_),
            ZoneKind::Battlefield,
        ) => super::w8a_declaration_limits::w8a_limit_texts(rule),
        _ => Vec::new(),
    }
}

/// "~ attacks each combat if able", "all creatures attack each combat if able".
fn each_combat(who: &Ref, verb: &str) -> Vec<String> {
    subjects(who, true)
        .into_iter()
        .map(|(subject, plural)| {
            let verb = if plural {
                verb.to_owned()
            } else {
                format!("{verb}s")
            };
            format!("{subject} {verb} each combat if able")
        })
        .collect()
}

/// The subjects of a static ability and whether each is plural: the card, what it is attached to
/// (an Equipment says "equipped", an Aura "enchanted") or a group.
pub(super) fn subjects(affected: &Ref, itself: bool) -> Vec<(String, bool)> {
    let pair = super::soulbond::subject_texts(affected);
    if !pair.is_empty() {
        return pair;
    }
    match affected {
        Ref::You => vec![("You".to_owned(), true)],
        Ref::Union(parts) => super::player_keywords::union_subject(parts)
            .map_or_default(|subject| vec![(subject, true)]),
        Ref::This if itself => vec![("~".to_owned(), false)],
        Ref::Attached => vec![
            ("Equipped creature".to_owned(), false),
            ("Enchanted creature".to_owned(), false),
        ],
        Ref::Each(selector) if r117_itself_and(selector).is_some() => {
            let Some(group) = r117_itself_and(selector) else {
                return Vec::new();
            };
            subjects(&group, false)
                .into_iter()
                .filter(|(_, plural)| *plural)
                .map(|(text, _)| {
                    let lowered = leading_subject(&text, &group);
                    (format!("~ and {lowered}"), true)
                })
                .collect()
        }
        Ref::Each(selector) => {
            let mut spells = super::w21_spells::subjects(selector);
            spells.extend(super::w21_spells::blockers(selector));
            if !spells.is_empty() {
                return spells;
            }
            let (preds, chosen) = match selector.0.split_last() {
                Some((Pred::ChosenColor, rest)) => (rest, " of the chosen color"),
                Some((Pred::ChosenSubtype, rest)) => (rest, " of the chosen type"),
                _ => (selector.0.as_slice(), ""),
            };
            let chosen_inside = preds
                .iter()
                .any(|pred| matches!(pred, Pred::ChosenColor | Pred::ChosenSubtype));
            if chosen_inside {
                return Vec::new();
            }
            // One at a time: "Each creature you control with a +1/+1 counter on it has flying."
            let each = phrase_text(&Selector(preds.to_vec()), Form::Each)
                .map(|one| (format!("Each {one}{chosen}"), false));
            let Some(group) = phrase_text(&Selector(preds.to_vec()), Form::All) else {
                return each.into_iter().collect();
            };
            // "All creatures", but "Creatures you control" and "Attacking creatures".
            let prefix = if !preds.is_empty() && preds.iter().all(is_a_type) {
                "all "
            } else {
                ""
            };
            let plain = format!("{prefix}{group}{chosen}");
            // Slivers and tokens are everyone's: "All Sliver creatures get +1/+1", but "Creature tokens get -1/-0".
            let everyones = prefix.is_empty()
                && preds
                    .iter()
                    .any(|pred| matches!(pred, Pred::Subtype(_) | Pred::Token))
                && !preds
                    .iter()
                    .any(|pred| matches!(pred, Pred::ControlledBy(_) | Pred::Other));
            let mut written = if everyones {
                vec![(format!("all {plain}"), true), (plain, true)]
            } else {
                vec![(plain, true)]
            };
            written.extend(each);
            written
        }
        _ => Vec::new(),
    }
}

/// The subject after a leading condition: lowered, except a subtype that opens it keeps its capital ("As long as you
/// have the city's blessing, Detectives you control can't be blocked.").
/// The group of "~ and creatures you control": the selector `subject` reads for the card and a group.
fn r117_itself_and(selector: &Selector) -> Option<Ref> {
    let [Pred::AnyOf(sides)] = selector.0.as_slice() else {
        return None;
    };
    let [Pred::This, Pred::R117AllOf(group)] = sides.as_slice() else {
        return None;
    };
    Some(Ref::Each(Selector(group.clone())))
}

fn leading_subject(subject: &str, affected: &Ref) -> String {
    let named = match affected {
        Ref::Each(selector) => selector.0.iter().any(|pred| {
            matches!(pred, Pred::Subtype(Subtype(name)) if subject.starts_with(name.as_str()))
        }),
        _ => false,
    };
    let mut words = subject.chars();
    match words.next() {
        Some(first) if !named => first.to_lowercase().chain(words).collect(),
        _ => subject.to_owned(),
    }
}

/// The other names of the permanent an Aura is attached to, as the subject of a static ability.
const OTHER_ATTACHED: [&str; 4] = [
    "Enchanted land",
    "Enchanted artifact",
    "Enchanted permanent",
    "Enchanted planeswalker",
];

fn static_texts(
    affected: &Ref,
    mods: &[Modification],
    condition: Option<&Condition>,
) -> Vec<String> {
    // The wordings of the condition, each as the tail of the sentence; one empty tail for no condition.
    let helds: Vec<String> = condition.map_or_default(as_long_as::texts);
    let mut tails: Vec<String> = if condition.is_some() {
        helds
            .iter()
            .map(|held| format!(" as long as {held}"))
            .collect()
    } else {
        vec![String::new()]
    };
    tails.extend(condition.and_then(super::rmt7_atoms::rmt7_condition_tail));
    tails.extend(r117_if_tails(mods, &helds));
    let mut subjects = subjects(affected, true);
    // "Creatures can't attack you." says no "All".
    if let [Modification::CantAttackYou(_)] = mods {
        let plain: Vec<(String, bool)> = subjects
            .iter()
            .filter_map(|(text, plural)| Some((text.strip_prefix("all ")?.to_owned(), *plural)))
            .collect();
        subjects.extend(plain);
    }
    // An Aura that gives a keyword or an ability may enchant a land, an artifact or any permanent.
    if *affected == Ref::Attached
        && !mods.is_empty()
        && mods.iter().all(|m| {
            matches!(
                m,
                Modification::GrantAbility(_)
                    | Modification::AddKeyword(_)
                    | Modification::SetChosenColor
                    | Modification::CantAttack
                    | Modification::CantBlock
            )
        })
        && mods
            .iter()
            .filter(|m| matches!(m, Modification::GrantAbility(_)))
            .count()
            <= 1
    {
        subjects.extend(OTHER_ATTACHED.map(|subject| (subject.to_owned(), false)));
    }
    let mut written: Vec<String> = subjects
        .into_iter()
        .flat_map(|(subject, plural)| {
            let predicates = predicate_variants(
                mods,
                plural,
                matches!(affected, Ref::This),
                condition.is_some(),
            );
            predicates
                .into_iter()
                .map(move |predicate| (subject.clone(), predicate))
        })
        .flat_map(|(subject, predicate)| {
            // The condition may also come first: "As long as you're the monarch, creatures you control have flying."
            let leading = helds.iter().map(|held| {
                let lowered = leading_subject(&subject, affected);
                format!("as long as {held}, {lowered} {predicate}")
            });
            let trailing = tails
                .iter()
                .map(|tail| format!("{subject} {predicate}{tail}"));
            // A subtype keeps its capital: "During your turn, Spacecraft you control have hexproof."
            let during = (condition == Some(&Condition::YourTurn)).then(|| {
                let lowered = leading_subject(&subject, affected);
                format!("during your turn, {lowered} {predicate}")
            });
            // "As long as ~ is monstrous, it has menace."
            let pronoun = helds
                .iter()
                .filter(|held| {
                    [
                        "~ ",
                        "equipped creature ",
                        "enchanted creature ",
                        "enchanted permanent ",
                        "enchanted land ",
                    ]
                    .iter()
                    .any(|start| held.starts_with(start))
                        || super::dk1a_attached::ends_with_attached(held)
                })
                .map(|held| match predicate.strip_prefix("is ") {
                    Some(rest) => format!("as long as {held}, it's {rest}"),
                    None => format!("as long as {held}, it {predicate}"),
                });
            trailing
                .chain(leading)
                .chain(pronoun)
                .chain(during)
                .collect::<Vec<_>>()
        })
        .collect();
    written.extend(first_spell_texts(affected, mods, condition));
    written
}

/// A keyword given twice ("Cascade, cascade.") is not worded as one list.
pub(super) fn repeated_keyword(mods: &[Modification]) -> bool {
    mods.iter()
        .enumerate()
        .any(|(at, m)| matches!(m, Modification::AddKeyword(_)) && mods[..at].contains(m))
}

/// "The first historic spell you cast each turn has convoke."
fn first_spell_texts(
    affected: &Ref,
    mods: &[Modification],
    condition: Option<&Condition>,
) -> Vec<String> {
    let (Ref::Each(selector), Some(condition)) = (affected, condition) else {
        return Vec::new();
    };
    let predicates = predicate_variants(mods, false, false, false);
    super::w21_spells::first_subjects(selector, condition)
        .into_iter()
        .flat_map(|(subject, _)| {
            predicates
                .iter()
                .map(move |predicate| format!("{subject} {predicate}"))
        })
        .collect()
}

/// The predicate in each wording of the ability it gives in quotes: a triggered ability says "it deals" where another
/// wording says "~ deals".
pub(super) fn predicate_variants(
    mods: &[Modification],
    plural: bool,
    itself: bool,
    conditional: bool,
) -> Vec<String> {
    if repeated_keyword(mods) {
        return Vec::new();
    }
    let mut written = if itself && !conditional && !chosen_protection(mods) && !entered_choice(mods)
    {
        Vec::new()
    } else {
        static_parts::predicates(mods, plural)
    };
    if !plural && !itself {
        written.extend(aura_forms::texts(mods));
    }
    let Some(first) = predicate(mods, plural, itself, conditional) else {
        return written;
    };
    written.insert(0, first.clone());
    for modification in mods {
        let Modification::GrantAbility(ability) = modification else {
            continue;
        };
        let Some(plain) = render::ability(ability) else {
            continue;
        };
        for inner in render::variants(ability) {
            if inner != plain {
                written.push(first.swap_all(&format!("\"{plain}\""), &format!("\"{inner}\"")));
            }
        }
    }
    count_wordings(&mut written);
    written
}

/// Whether the changes are protection from what the card's controller chose as it entered, which a card gives itself
/// without a printed keyword line: "This creature has protection from the chosen color."
/// Whether every modification reads what the source chose as it entered: "~ is the chosen color".
fn entered_choice(mods: &[Modification]) -> bool {
    !mods.is_empty()
        && mods.iter().all(|modification| {
            matches!(
                modification,
                Modification::AddChosenSubtype | Modification::SetChosenColor
            )
        })
}

fn chosen_protection(mods: &[Modification]) -> bool {
    !mods.is_empty()
        && mods.iter().all(|modification| {
            matches!(
                modification,
                Modification::AddKeyword(Keyword::Protection(Selector(preds)))
                    if preds.contains(&Pred::ChosenColor)
                        || preds.contains(&Pred::ChosenSubtype)
                        || preds.contains(&Pred::ControlledBy(Ref::Chosen))
            )
        })
}

/// The other ways a card words what a bonus counts: "for each opponent you have" and "for each artifact and/or
/// enchantment you control" for the "for each opponent" and "... artifact or enchantment ..." the writer says.
fn count_wordings(written: &mut Vec<String>) {
    let mut more = Vec::new();
    for text in written.iter() {
        let Some(at) = text.place_of("for each ") else {
            continue;
        };
        let (head, count) = text.split_at(at);
        if let Some(rest) = count.strip_prefix("for each opponent")
            && !rest.starts_with('s')
        {
            more.push(format!("{head}for each opponent you have{rest}"));
        }
        if count.contains(" or ") {
            more.push(format!("{head}{}", count.swap_once(" or ", " and/or ")));
        }
    }
    written.extend(more);
}

/// The modifications before the last part of a sentence and the last part: "is goaded", "can't be blocked by more than
/// one creature", "lose all creature types" and "is a Monk in addition to its other types".
fn last_part(mods: &[Modification], plural: bool) -> (&[Modification], Option<String>) {
    let is = if plural { "are" } else { "is" };
    match mods.split_last() {
        Some((Modification::Goaded, rest)) if !rest.is_empty() => {
            (rest, Some(format!("{is} goaded")))
        }
        Some((Modification::CantBeBlockedUnlessAttackingOwner, rest)) if !rest.is_empty() => (
            rest,
            Some(format!("can't {}", super::r371_owner::UNLESS_AT_OWNER)),
        ),
        Some((
            restriction @ (Modification::CantAttackYou(_) | Modification::CantAttackOwner(_)),
            rest,
        )) if !rest.is_empty() => (
            rest,
            w6a_attacks_you::w6a_text(restriction).map(str::to_owned),
        ),
        Some((Modification::MaxBlockers(1), rest)) if !rest.is_empty() => (
            rest,
            Some("can't be blocked by more than one creature".to_owned()),
        ),
        // "As long as enchanted creature is blue, it gets +1/+1 and can't be blocked." (df1)
        Some((Modification::CantBeBlocked, rest)) if !rest.is_empty() => {
            (rest, Some("can't be blocked".to_owned()))
        }
        Some((Modification::SetCreatureTypes(types), rest))
            if types.is_empty() && !rest.is_empty() =>
        {
            let lose = if plural { "lose" } else { "loses" };
            (rest, Some(format!("{lose} all creature types")))
        }
        Some((Modification::AddSubtype(Subtype(kind)), rest)) if !rest.is_empty() && !plural => (
            rest,
            Some(format!(
                "is {} {kind} in addition to its other types",
                article(kind)
            )),
        ),
        _ => (mods, None),
    }
}

/// "can't attack or block", "gets +1/+1 and has flying", "have haste". The card itself gets a bonus or a keyword only
/// under a condition, and a restriction is not read under one.
#[allow(clippy::too_many_lines)]
pub(super) fn predicate(
    mods: &[Modification],
    plural: bool,
    itself: bool,
    conditional: bool,
) -> Option<String> {
    if let Some(lost) = super::lost_abilities::text(mods, plural) {
        return Some(lost);
    }
    if let Some(blocks) = super::wf25_writers::wf25_predicate(mods, conditional) {
        return Some(blocks);
    }
    match mods {
        [Modification::CantAttack, Modification::CantBlock] => {
            return Some("can't attack or block".to_owned());
        }
        [Modification::CantAttack] => return Some("can't attack".to_owned()),
        [Modification::CantBeBlockedUnlessAttackingOwner] => {
            return Some(format!("can't {}", super::r371_owner::UNLESS_AT_OWNER));
        }
        [restriction @ (Modification::CantAttackYou(_) | Modification::CantAttackOwner(_))] => {
            return w6a_attacks_you::w6a_text(restriction).map(str::to_owned);
        }
        [Modification::CantBlock] => return Some("can't block".to_owned()),
        [Modification::CantBeTurnedFaceUp] if !plural => {
            return Some("can't be turned face up".to_owned());
        }
        [Modification::CantBeBlocked] => {
            return Some("can't be blocked".to_owned());
        }
        [Modification::MaxBlockers(1)] => {
            return Some("can't be blocked by more than one creature".to_owned());
        }
        [Modification::BlockedByAll] if !plural => {
            return Some(evasion::R377_BLOCKED_BY_ALL.to_owned());
        }
        [more @ Modification::BlocksAdditional(_)] => {
            return super::w14c_block_capacity::w14c_blocks_additional_text(more);
        }
        [Modification::BlocksAdditionalPer(per)] => {
            return super::rmt7_atoms::rmt7_blocks_per_text(per);
        }
        [Modification::MinBlockers(count @ 2..)] => {
            return Some(format!(
                "can't be blocked except by {} or more creatures",
                count_word(*count)?
            ));
        }
        [Modification::CanBlockOnly(only)] => {
            return Some(format!("can block only {}", phrase_text(only, Form::All)?));
        }
        [Modification::CantBlock, Modification::CantBeBlocked] => {
            return Some("can't block and can't be blocked".to_owned());
        }
        [Modification::SetCreatureTypes(types)] if types.is_empty() => {
            return Some(format!(
                "{} all creature types",
                if plural { "lose" } else { "loses" }
            ));
        }
        // Only a condition takes a type away: "As long as your devotion to white is less than five, ~ isn't a creature."
        [Modification::RemoveType(CardType::Creature)] if conditional && !plural => {
            return Some("isn't a creature".to_owned());
        }
        // A Vehicle that is a creature as long as it holds enough counters.
        [
            Modification::AddType(CardType::Artifact),
            Modification::AddType(CardType::Creature),
        ] if conditional && itself && !plural => {
            return Some("is an artifact creature".to_owned());
        }
        // A card does not give itself a bonus, but it may grow by a count: "This creature gets +1/+1 for each Elf."
        _ if !conditional && itself && !counts_stats(mods) && !chosen_protection(mods) => {
            return None;
        }
        _ => {}
    }
    let (gets, has) = if plural {
        ("get", "have")
    } else {
        ("gets", "has")
    };
    let (mods, last) = last_part(mods, plural);
    let (stats, rest) = match mods.split_first() {
        Some((Modification::ModifyPT { power, toughness }, rest)) => {
            let (stats, tail) = stats_text(power, toughness)?;
            (Some(format!("{gets} {stats}{tail}")), rest)
        }
        Some((
            Modification::SetPT {
                power: Amount::Fixed(power),
                toughness: Amount::Fixed(toughness),
            },
            rest,
        )) => (
            Some(format!(
                "{has} base power and toughness {power}/{toughness}"
            )),
            rest,
        ),
        _ => (None, mods),
    };
    let mut parts: Vec<String> = stats.into_iter().collect();
    if !rest.is_empty() {
        parts.push(format!("{has} {}", given_text(rest)?));
    }
    if let Some(last) = last {
        return match parts.as_slice() {
            [one] => Some(format!("{one} and {last}")),
            [first, second] => Some(format!("{first}, {second}, and {last}")),
            _ => None,
        };
    }
    (!parts.is_empty()).then(|| parts.join(" and "))
}

/// "As ~ enters, you may reveal a Faerie card from your hand. If you don't, ~ enters tapped".
fn reveal_texts(of: &Selector) -> Vec<String> {
    let Some(card) = phrase_text(of, Form::Subject) else {
        return Vec::new();
    };
    let article = article(&card);
    ["~", "it"]
        .into_iter()
        .map(|tail| {
            format!(
                "As ~ enters, you may reveal {article} {card}. If you don't, {tail} enters tapped"
            )
        })
        .collect()
}

/// "As ~ enters, you may behold a Jace. If you don't, ~ enters tapped".
fn r5508_behold_texts(of: &Selector) -> Vec<String> {
    let Some(what) = phrase_text(of, Form::Subject) else {
        return Vec::new();
    };
    let article = article(&what);
    ["~", "it"]
        .into_iter()
        .map(|tail| {
            format!(
                "As ~ enters, you may behold {article} {what}. If you don't, {tail} enters tapped"
            )
        })
        .collect()
}

/// "As ~ enters, you may reveal a Dragon card from your hand. ~ enters tapped unless you revealed a Dragon card this way
/// or you control a Dragon": the reveal and the permanent that makes it needless.
fn reveal_unless_texts(of: &Selector, held: &Condition) -> Vec<String> {
    let Some(card) = phrase_text(of, Form::Subject) else {
        return Vec::new();
    };
    let article = article(&card);
    let revealed = card.split(" from ").next().unwrap_or(&card).to_owned();
    holds_texts(held)
        .into_iter()
        .map(|held| {
            format!(
                "As ~ enters, you may reveal {article} {card}. ~ enters tapped unless you revealed {article} {revealed} this way or {held}"
            )
        })
        .collect()
}
