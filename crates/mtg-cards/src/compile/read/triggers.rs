//! Triggers: the event a triggered ability waits for, and the condition of an intervening "if",
//! read from "when ~ enters", "whenever you cast a creature spell" or "at the beginning of your
//! upkeep" and written back the same way.

use super::amounts::{count_word, number_word};
use super::batches;
use super::counters;
use super::g9c_blocks::g9c_happening;
use super::selectors::{Form, phrase, phrase_text};
use super::tokens::Reader;
use crate::keyword::Keyword;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::{Step, TriggerPattern, untapped_words};
use crate::value::{Amount, CastWay, Cmp, Condition, CounterKind};
use mtg_core::card::CardType;

/// Whether the pattern is "when you cycle this card", the one trigger that works from the graveyard.
pub fn cycled_itself(pattern: &TriggerPattern) -> bool {
    matches!(
        pattern,
        TriggerPattern::Cycled { what, by: Ref::You } if what.0 == [Pred::This]
    )
}

/// Whether the pattern is the card itself being cast by its controller ("When you cast this spell"), so its ability works
/// from the stack.
pub fn cast_itself(pattern: &TriggerPattern) -> bool {
    matches!(
        pattern,
        TriggerPattern::SpellCast { what, by: Ref::You } if what.0 == [Pred::This]
    )
}

/// Whether the pattern is the card itself put into a graveyard from anywhere, so its ability works from the graveyard.
pub fn graveyard_itself(pattern: &TriggerPattern) -> bool {
    matches!(
        pattern,
        TriggerPattern::ZoneChange { what, from: None, to: Some(ZoneKind::Graveyard) } if what.0 == [Pred::This]
    )
}

/// Whether the pattern is the card itself entering, attacking or dealing damage, so the card's keyword actions may call it
/// "it".
pub fn itself_acts(pattern: &TriggerPattern) -> bool {
    match pattern {
        TriggerPattern::Attacks { what }
        | TriggerPattern::AttacksAlone { what }
        | TriggerPattern::Exerted { what }
        | TriggerPattern::ZoneChange {
            what,
            to: Some(ZoneKind::Battlefield),
            ..
        }
        // "Whenever this creature becomes the target of a spell you control, it connives."
        | TriggerPattern::BecomesTarget { what, .. } => what.0 == [Pred::This],
        // "Whenever ~ is dealt damage, it fights up to one target creature" (enrage).
        TriggerPattern::DealsDamage { source, to, .. } => {
            source.0 == [Pred::This] || *to == Some(Ref::This)
        }
        TriggerPattern::AnyOf(patterns) => patterns.iter().all(itself_acts),
        // "Whenever ~ is dealt damage, it deals that much damage to any target", "When you do, it gets +1/+0".
        TriggerPattern::Batch(inner) => itself_acts(inner),
        TriggerPattern::Did { .. } => super::r7e_events::r7e_did_itself(pattern),
        _ => false,
    }
}

/// What "it" means in the effects of a trigger about one creature: the card itself when it attacks, blocks, becomes
/// blocked or enters, and the creature that attacks, becomes blocked or enters otherwise. A creature that blocks
/// shares the cause with the creature it blocks, so another blocker has no "it".
pub fn event_creature(pattern: &TriggerPattern) -> Option<Ref> {
    let (what, named_by_the_cause) = match pattern {
        TriggerPattern::Attacks { what }
        | TriggerPattern::AttacksAlone { what }
        | TriggerPattern::BecomesBlocked { what, .. }
        | TriggerPattern::Unblocked { what }
        | TriggerPattern::Mutates { what }
        | TriggerPattern::Exerted { what }
        | TriggerPattern::Tapped { what }
        | TriggerPattern::TappedNotAttacking { what }
        | TriggerPattern::Untapped { what, .. }
        | TriggerPattern::PhasedOut { what }
        | TriggerPattern::PhasedIn { what }
        | TriggerPattern::ZoneChange {
            what,
            to: Some(ZoneKind::Battlefield),
            ..
        } => (what, true),
        TriggerPattern::Blocks { what, .. } => (what, false),
        // The card that dies, or is put into a graveyard, is "it" in what the card does about itself.
        TriggerPattern::ZoneChange {
            what,
            to: Some(ZoneKind::Graveyard),
            ..
        } if what.0 == [Pred::This] => return Some(Ref::This),
        // The creature that deals the damage is "it": "Whenever a Vampire you control deals combat damage to a player".
        TriggerPattern::DealsDamage { source, to, .. }
            if !source.0.is_empty()
                && !source
                    .0
                    .iter()
                    .any(|pred| matches!(pred, Pred::This | Pred::Is(_)))
                && to
                    .as_ref()
                    .is_none_or(|to| matches!(to, Ref::EachPlayer | Ref::Opponents | Ref::You)) =>
        {
            return Some(Ref::Dealer);
        }
        // "Whenever ~ or another creature you control enters": the permanent that entered, the card included.
        TriggerPattern::AnyOf(patterns)
            if patterns.iter().all(|pattern| {
                matches!(
                    pattern,
                    TriggerPattern::ZoneChange {
                        to: Some(ZoneKind::Battlefield),
                        ..
                    }
                )
            }) =>
        {
            return Some(Ref::Triggering);
        }
        // "Whenever this creature or equipped creature attacks": the creature that attacks.
        TriggerPattern::AnyOf(patterns)
            if patterns
                .iter()
                .all(|pattern| matches!(pattern, TriggerPattern::Attacks { .. })) =>
        {
            return Some(Ref::Triggering);
        }
        // "Whenever equipped creature is dealt damage, it deals that much damage": the creature dealt the damage.
        TriggerPattern::Batch(inner)
            if matches!(
                &**inner,
                TriggerPattern::DealsDamage {
                    to: Some(Ref::Attached),
                    ..
                }
            ) =>
        {
            return Some(Ref::Attached);
        }
        _ => return None,
    };
    if what.0 == [Pred::This] {
        Some(Ref::This)
    } else {
        named_by_the_cause.then_some(Ref::Triggering)
    }
}

/// The object a trigger's event is about, which a where clause calls "its" or "that creature": the card for an event of
/// its own, the creature of the event otherwise.
pub fn event_subject(pattern: &TriggerPattern) -> Option<Ref> {
    let (TriggerPattern::Attacks { what }
    | TriggerPattern::BecomesBlocked { what, .. }
    | TriggerPattern::Unblocked { what }
    | TriggerPattern::Blocks { what, .. }
    | TriggerPattern::ZoneChange { what, .. }) = pattern
    else {
        return None;
    };
    Some(if what.0 == [Pred::This] {
        Ref::This
    } else {
        Ref::Triggering
    })
}

/// Whether the pattern is the card itself becoming a target (counted or not) or dealing damage to a player, so the card's
/// effects may call it "it".
pub fn targeted_itself(pattern: &TriggerPattern) -> bool {
    match pattern {
        TriggerPattern::Nth { event, .. } => targeted_itself(event),
        TriggerPattern::BecomesTarget { what, .. } => what.0 == [Pred::This],
        TriggerPattern::DealsDamage {
            source,
            to: Some(_),
            ..
        } => source.0 == [Pred::This],
        _ => false,
    }
}

/// Whether the pattern is the card itself dying or leaving the battlefield, so the card's damage may say "it deals".
pub fn leaves_itself(pattern: &TriggerPattern) -> bool {
    matches!(
        pattern,
        TriggerPattern::ZoneChange {
            what,
            from: Some(ZoneKind::Battlefield),
            to: Some(ZoneKind::Graveyard) | None,
        } if what.0 == [Pred::This]
    )
}

/// The steps a trigger names and the words for each.
const STEPS: [(Step, &str); 5] = [
    (Step::Upkeep, "upkeep"),
    (Step::Draw, "draw step"),
    (Step::End, "end step"),
    (Step::Main1, "precombat main phase"),
    (Step::Main2, "postcombat main phase"),
];

/// The newer wordings of the main phases: the card text says "first" and "second" where the rules
/// said "precombat" and "postcombat". Both are read; the older is written.
const NEWER_STEPS: [(Step, &str); 2] = [
    (Step::Main1, "first main phase"),
    (Step::Main2, "second main phase"),
];

/// The event of a trigger, from its first word: "When ~ enters", "Whenever you cast a spell",
/// "At the beginning of your upkeep", and two events of one ability: "When ~ enters and whenever one or more creature
/// tokens you control deal combat damage to a player".
pub fn pattern(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    if let Some(found) = r.attempt(super::l292_haunt::l292_haunt_head) {
        return Some(found);
    }
    let first = single_event(r)?;
    let second = r.attempt(|r| {
        r.word("and").then_some(())?;
        single_event(r)
    });
    Some(match second {
        Some(second) => TriggerPattern::AnyOf(vec![first, second]),
        None => first,
    })
}

/// The event of one "When" or "Whenever" or "At the beginning of".
fn single_event(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    if r.words("at the beginning of") {
        return step(r);
    }
    if r.words("at end of combat on your turn") {
        return Some(TriggerPattern::StepBegins {
            step: Step::EndCombat,
            whose: Ref::You,
        });
    }
    if !(r.word("when") || r.word("whenever")) {
        return None;
    }
    if let Some(found) = r.attempt(super::r379_atoms::r379_voting) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::w9d_exert::w9d_event) {
        return Some(found);
    }
    if let Some(found) = r
        .attempt(super::l31a_events::l31a_targeted)
        .or_else(|| r.attempt(super::l31a_events::l31a_action))
        .or_else(|| r.attempt(super::r375_events::r375_event))
        .or_else(|| r.attempt(super::r405_events::r405_event))
        .or_else(|| r.attempt(super::un34_stickers::un34_sticker_event))
    {
        return Some(found);
    }
    if let Some(found) = r.attempt(player_event) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::day_night::changes) {
        return Some(found);
    }
    if let Some(found) = r.attempt(attached_tapped_for_mana) {
        return Some(found);
    }
    if let Some(found) = r.attempt(chosen_tapped_for_mana) {
        return Some(found);
    }
    if let Some(found) = r.attempt(super::l291_nth_counter::event) {
        return Some(found);
    }
    if let Some(found) = r.attempt(counter_event) {
        return Some(found);
    }
    if let Some(found) = r.attempt(together) {
        return Some(found);
    }
    let what = subject(r)?;
    if let Some(found) = r.attempt(|r| with_another(r, &what)) {
        return Some(found);
    }
    verbs(r, &what)
}

/// "enchanted land is tapped for mana" (also "enchanted Forest"): the land an Aura is attached to, tapped by any player.
fn attached_tapped_for_mana(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    r.word("enchanted").then_some(())?;
    let land = phrase(r, Form::Subject)?;
    r.need("is tapped for mana")?;
    let mut what = vec![Pred::Is(Ref::Attached)];
    what.extend(land.0);
    Some(TriggerPattern::TappedForMana {
        what: Selector(what),
        by: Ref::EachPlayer,
        produced: None,
        chosen_color: false,
    })
}

/// "a basic land is tapped for mana of the chosen color": a permanent of any player whose tap makes mana of the color
/// the source chose.
fn chosen_tapped_for_mana(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    (r.word("a") || r.word("an")).then_some(())?;
    let what = phrase(r, Form::Subject)?;
    r.need("is tapped for mana of the chosen color")?;
    Some(TriggerPattern::TappedForMana {
        what,
        by: Ref::EachPlayer,
        produced: None,
        chosen_color: true,
    })
}

/// The card itself and a second subject doing the same: "~ or another Elf you control enters", "this creature or
/// another creature dies or deals combat damage to a player", "this creature or equipped creature attacks". The events
/// are the verbs of the card and then of the second subject, one verb at a time.
fn with_another(r: &mut Reader<'_>, first: &Selector) -> Option<TriggerPattern> {
    (*first == Selector::this()).then_some(())?;
    r.word("or").then_some(())?;
    let second = subject(r)?;
    (second.0.contains(&Pred::Other) || second.0 == [Pred::Is(Ref::Attached)]).then_some(())?;
    // The verbs are read twice, once for each subject.
    let firsts = r.lookahead(|r| verb_list(r, first))?;
    let seconds = verb_list(r, &second)?;
    // A count of one event is not part of a list of events.
    let counted = |found: &[TriggerPattern]| {
        found
            .iter()
            .any(|found| matches!(found, TriggerPattern::Nth { .. }))
    };
    (firsts.len() == seconds.len() && !counted(&firsts) && !counted(&seconds)).then_some(())?;
    let events: Vec<TriggerPattern> = firsts
        .into_iter()
        .zip(seconds)
        .flat_map(|(itself, other)| [itself, other])
        .collect();
    Some(TriggerPattern::AnyOf(events))
}

/// The events that happen together: "one or more creatures you control deal combat damage to a player", "one or more
/// cards are put into your graveyard from your library", "one or more creatures attack".
fn together(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    let at_least = if r.words("one or more") {
        1
    } else {
        let number = number_word(r.take_word()?)?;
        r.need("or more")?;
        number
    };
    if at_least == 1
        && let Some(found) = r.attempt(counters_batch)
    {
        return Some(found);
    }
    if at_least == 1 && r.words("cards are put into your graveyard from your library") {
        let what = Selector(vec![Pred::OwnedBy(Ref::You)]);
        return Some(TriggerPattern::Batch(Box::new(
            TriggerPattern::ZoneChange {
                what,
                from: Some(ZoneKind::Library),
                to: Some(ZoneKind::Graveyard),
            },
        )));
    }
    if at_least == 1
        && let Some(found) = r.attempt(super::w8b_milled::w8b_batch)
    {
        return Some(found);
    }
    if at_least == 1
        && let Some(found) = r.attempt(super::w15b_time::w15b_exiled_batch)
    {
        return Some(found);
    }
    if at_least == 1 && r.words("cards leave your graveyard") {
        return Some(TriggerPattern::Batch(Box::new(
            TriggerPattern::ZoneChange {
                what: Selector(vec![Pred::OwnedBy(Ref::You)]),
                from: Some(ZoneKind::Graveyard),
                to: None,
            },
        )));
    }
    let what = phrase(r, Form::All)?;
    if at_least == 1 && r.words("phase out") {
        return Some(TriggerPattern::Batch(Box::new(TriggerPattern::PhasedOut {
            what,
        })));
    }
    if r.word("attack") {
        return Some(TriggerPattern::GroupAttacks { what, at_least });
    }
    if at_least != 1 || !r.word("deal") {
        return None;
    }
    let damage = damage_dealt(r, &what)?;
    Some(TriggerPattern::Batch(Box::new(damage)))
}

/// "+1/+1 counters are put on this creature", "counters are put on a creature you control", after "one or more": the
/// counters of one batch.
fn counters_batch(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    let counter = if r.words("counters are put on") {
        None
    } else {
        let counter = counters::kind(r)?;
        r.words("counters are put on").then_some(())?;
        Some(counter)
    };
    // "On a creature you control" is an event of each creature; "on one or more creatures you control" one of them all.
    let (what, each) = match subject(r) {
        Some(what) => {
            let each = !what.0.contains(&Pred::This);
            (what, each)
        }
        None => r.attempt(|r| {
            let _ = r.words("one or more");
            Some((phrase(r, Form::All)?, false))
        })?,
    };
    let put = TriggerPattern::CountersPut {
        what,
        counter: counter.clone(),
        each,
    };
    // The counters of any kind put on the object in a turn are counted.
    if counter.is_none() {
        let timed = first_time(r, put.clone());
        if matches!(timed, TriggerPattern::Nth { .. }) {
            return Some(timed);
        }
    }
    Some(TriggerPattern::Batch(Box::new(put)))
}

/// "a +1/+1 counter is put on ~", "a counter is removed from a creature you control".
fn counter_event(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    (r.word("a") || r.word("an")).then_some(())?;
    // A plain "counter" is a counter of any kind.
    let counter = if r.word("counter") {
        None
    } else {
        Some(counters::trigger_kind(r)?)
    };
    let putting = if r.words("is put on") {
        true
    } else if r.words("is removed from") {
        false
    } else {
        return None;
    };
    let what = subject(r)?;
    Some(if putting {
        TriggerPattern::CountersPut {
            what,
            counter,
            each: false,
        }
    } else {
        TriggerPattern::CountersRemoved { what, counter }
    })
}

/// "your upkeep", "each end step", "each opponent's draw step", "combat on your turn", "each combat".
fn step(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    let combat = |whose| TriggerPattern::StepBegins {
        step: Step::BeginCombat,
        whose,
    };
    if r.words("combat on your turn") {
        return Some(combat(Ref::You));
    }
    if r.words("each combat") {
        return Some(combat(Ref::EachPlayer));
    }
    let whose = if r.word("your") {
        Ref::You
    } else if r.words("the monarch's") {
        Ref::Monarch
    } else if r.words("each opponent's") {
        Ref::Opponents
    } else if r.words("each player's") || r.word("each") {
        Ref::EachPlayer
    } else {
        return None;
    };
    let (step, _) = STEPS
        .iter()
        .chain(&NEWER_STEPS)
        .find(|(_, words)| r.words(words))?;
    Some(TriggerPattern::StepBegins { step: *step, whose })
}

/// The one doing it: "you", "an opponent" or "a player", and whether the verb takes an "s".
fn player(r: &mut Reader<'_>) -> Option<(Ref, bool)> {
    if r.word("you") {
        Some((Ref::You, false))
    } else if r.words("an opponent") {
        Some((Ref::Opponents, true))
    } else if r.words("a player") {
        Some((Ref::EachPlayer, true))
    } else if r.words("enchanted player") {
        Some((Ref::AttachedPlayer, true))
    } else {
        None
    }
}

/// What follows "you cast" or "an opponent casts": the nth spell of a turn, the card itself ("this spell", on the stack)
/// or a kind of spell.
fn spell_cast(r: &mut Reader<'_>, by: Ref, third: bool) -> Option<TriggerPattern> {
    if let Some(nth) = each_turn(r, "spell", if third { "their" } else { "your" }) {
        let event = TriggerPattern::SpellCast {
            what: Selector::default(),
            by,
        };
        return Some(TriggerPattern::Nth {
            event: Box::new(event),
            nth,
        });
    }
    if !third && r.source() {
        return Some(TriggerPattern::SpellCast {
            what: Selector::this(),
            by,
        });
    }
    let copied = r.words(if third { "or copies" } else { "or copy" });
    let mut spell = w2e_spell(r)?;
    if copied {
        let what = Selector(spell);
        return Some(TriggerPattern::AnyOf(vec![
            TriggerPattern::SpellCast {
                what: what.clone(),
                by: by.clone(),
            },
            TriggerPattern::SpellCopied { what, by },
        ]));
    }
    if !third {
        super::c4_cast_hand::from_hand(&mut spell, r);
    }
    Some(TriggerPattern::SpellCast {
        what: Selector(spell),
        by,
    })
}

/// What follows "you cycle": "another card", "~" or "a card", with the count of the turn of a card other than this one.
fn w2e_cycled(r: &mut Reader<'_>, by: Ref) -> Option<TriggerPattern> {
    let what = if r.words("another card") {
        Selector(vec![Pred::Other])
    } else if r.source() {
        Selector::this()
    } else {
        r.need("a card")?;
        Selector::default()
    };
    // The card itself is cycled once, so it has no count.
    let itself = what == Selector::this();
    let cycled = TriggerPattern::Cycled { what, by };
    Some(if itself {
        cycled
    } else {
        first_time(r, cycled)
    })
}

/// The spell of a cast or a copy, "an instant or sorcery spell", without the noun: the pattern is about a spell already.
fn w2e_spell(r: &mut Reader<'_>) -> Option<Vec<Pred>> {
    if let Some(spell) = super::w14b_or_spell::w14b_read(r) {
        return Some(spell);
    }
    let mut spell = subject(r)?.0;
    if spell.first() != Some(&Pred::Spell) || spell.contains(&Pred::Other) {
        return None;
    }
    spell.remove(0);
    Some(spell)
}

/// The kind of spell after "you next cast" ("an instant or sorcery spell", "a creature spell"), without `Spell`.
pub(super) fn w2g_next_spell(r: &mut Reader<'_>) -> Option<Selector> {
    w2e_spell(r).map(Selector)
}

/// "you cast a creature spell", "an opponent casts a spell", "you sacrifice a Clue".
/// "you venture into the dungeon" or "you complete a dungeon" after the player and the verb (CR 701.49, 309.7).
fn w11d_dungeon_event(r: &mut Reader<'_>, verb: &str, by: Ref) -> Option<TriggerPattern> {
    if verb.starts_with("venture") {
        r.need("into the dungeon")?;
        Some(TriggerPattern::Ventured {
            who: by,
            room: None,
        })
    } else {
        r.need("a dungeon")?;
        Some(TriggerPattern::CompletedDungeon { who: by })
    }
}

/// The patterns `w11d_dungeon_event` reads, written back.
fn w11d_dungeon_text(pattern: &TriggerPattern) -> Option<String> {
    match pattern {
        TriggerPattern::Ventured { who, room: None } => Some(format!(
            "Whenever {} into the dungeon",
            player_verb(who, "venture")?
        )),
        TriggerPattern::CompletedDungeon { who } => Some(format!(
            "Whenever {} a dungeon",
            player_verb(who, "complete")?
        )),
        _ => None,
    }
}

/// "draw a card", "draw your second card each turn": the card draws of a player.
fn draw_event(r: &mut Reader<'_>, by: Ref, whose: &str) -> Option<TriggerPattern> {
    if let Some(nth) = each_turn(r, "card", whose) {
        let event = TriggerPattern::Drew {
            who: by,
            what: Selector::default(),
            first_in_draw_step: None,
        };
        return Some(TriggerPattern::Nth {
            event: Box::new(event),
            nth,
        });
    }
    let they = if whose == "your" { "you" } else { "they" };
    // "your first card during each of your draw steps".
    let first = if r.words(&format!(
        "{whose} first card during each of {whose} draw steps"
    )) {
        Some(true)
    } else {
        r.need("a card")?;
        // "except the first one they draw in each of their draw steps".
        r.words(&format!(
            "except the first one {they} draw in each of {whose} draw steps"
        ))
        .then_some(false)
    };
    Some(TriggerPattern::Drew {
        who: by,
        what: Selector::default(),
        first_in_draw_step: first,
    })
}

/// "Whenever you draw a card", with the first card of each draw step or every other card when the pattern names one.
fn draw_text(who: &Ref, first: Option<bool>) -> Option<String> {
    let verb = player_verb(who, "draw")?;
    let (they, whose) = if *who == Ref::You {
        ("you", "your")
    } else {
        ("they", "their")
    };
    Some(match first {
        None => format!("Whenever {verb} a card"),
        Some(true) => {
            format!("Whenever {verb} {whose} first card during each of {whose} draw steps")
        }
        Some(false) => format!(
            "Whenever {verb} a card except the first one {they} draw in each of {whose} draw steps"
        ),
    })
}

#[allow(clippy::too_many_lines)] // one branch for each verb
fn player_event(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    let (by, third) = player(r)?;
    let verb = r.take_word()?;
    let whose = if third { "their" } else { "your" };
    if verb == if third { "casts" } else { "cast" } {
        spell_cast(r, by, third)
    } else if verb == if third { "copies" } else { "copy" } {
        Some(TriggerPattern::SpellCopied {
            what: Selector(w2e_spell(r)?),
            by,
        })
    } else if verb == if third { "puts" } else { "put" } {
        super::r4706_counters::r4706_put_event(r, by)
    } else if verb == if third { "sacrifices" } else { "sacrifice" } {
        if r.words("one or more") {
            return super::dk27_batches::dk27_sacrificed_batch(r, by);
        }
        Some(TriggerPattern::Sacrificed {
            what: subject(r)?,
            by,
        })
    } else if verb == if third { "gains" } else { "gain" } {
        r.need("life")?;
        Some(first_time(r, TriggerPattern::LifeGained { who: by }))
    } else if verb == if third { "loses" } else { "lose" } {
        r.need("life")?;
        Some(first_time(r, TriggerPattern::LifeLost { who: by }))
    } else if verb == if third { "draws" } else { "draw" } {
        draw_event(r, by, whose)
    } else if verb == "reveal" {
        super::r4708_reveal::r4708_revealed(r, &by)
    } else if verb == "crank" && by == Ref::You && r.word("this") && r.name() == Some("Contraption")
    {
        Some(TriggerPattern::P170bCranked {})
    } else if verb == if third { "discards" } else { "discard" } {
        if r.words("one or more") {
            let batch = super::dk27_batches::dk27_discarded_batch(r, by)?;
            return Some(l293_first(r, batch));
        }
        r.need("a card")?;
        Some(TriggerPattern::Discarded {
            what: Selector::default(),
            by,
        })
    } else if verb == if third { "cycles" } else { "cycle" } {
        w2e_cycled(r, by)
    } else if verb == if third { "mills" } else { "mill" } {
        super::w8b_milled::w8b_mills(r, by)
    } else if verb == if third { "surveils" } else { "surveil" } {
        Some(first_time(r, TriggerPattern::Surveilled { who: by }))
    } else if verb == if third { "creates" } else { "create" } {
        tokens_created(r, &by)
    } else if verb == "fully" || verb == if third { "unlocks" } else { "unlock" } {
        super::dk1c5_rooms::dk1c5_door_event(r, verb, by, third)
    } else if verb == if third { "ventures" } else { "venture" }
        || verb == if third { "completes" } else { "complete" }
    {
        w11d_dungeon_event(r, verb, by)
    } else if verb == if third { "becomes" } else { "become" } {
        r.need("the monarch")?;
        Some(TriggerPattern::BecomesMonarch { who: by })
    } else if verb == if third { "is" } else { "are" } {
        r.need("attacked")?;
        Some(TriggerPattern::PlayerAttacked { who: by })
    } else if verb == if third { "attacks" } else { "attack" } {
        if by == Ref::You && r.peek_word() == Some("with") {
            return attack_with(r);
        }
        if r.peek_word() == Some("with") {
            return super::opponent_attacks::attacks_with(r, &by);
        }
        // "Whenever you attack, ...": one or more creatures you control attack (CR 508.1).
        if by == Ref::You && r.at_punct(',') {
            return Some(TriggerPattern::GroupAttacks {
                what: Selector(vec![
                    Pred::Type(CardType::Creature),
                    Pred::ControlledBy(Ref::You),
                ]),
                at_least: 1,
            });
        }
        let at = if r.words("enchanted player") {
            Ref::AttachedPlayer
        } else {
            r.word("you").then_some(Ref::You)?
        };
        r.need("with one or more creatures")?;
        Some(TriggerPattern::PlayerAttacks { by, at })
    } else if verb == if third { "proliferates" } else { "proliferate" } {
        Some(TriggerPattern::Proliferated { who: by })
    } else if verb == if third { "clashes" } else { "clash" } {
        Some(super::l293_events::l293_clashed(r, by))
    } else if verb == if third { "wins" } else { "win" } {
        if r.words("a clash") {
            return Some(TriggerPattern::W15cClashWon { who: by });
        }
        r.need("a coin flip")?;
        Some(TriggerPattern::CoinFlipWon { who: by })
    } else if (verb == if third { "opens" } else { "open" }
        || verb == if third { "rolls" } else { "roll" }
        || verb == if third { "visits" } else { "visit" }
        || verb == if third { "claims" } else { "claim" })
        && let Some(found) = r.attempt(|r| super::un33_attractions::un33_event(r, verb, by.clone()))
    {
        Some(found)
    } else if verb == if third { "rolls" } else { "roll" } {
        if let Some(found) = r.attempt(|r| super::l291_dice::results(r, by.clone())) {
            return Some(found);
        }
        let (highest, each) = if r.words("one or more dice") {
            (false, false)
        } else if r.words("a die's highest natural result") {
            (true, false)
        } else {
            r.need("a die")?;
            (false, true)
        };
        Some(TriggerPattern::DiceRolled {
            who: by,
            highest,
            results: Vec::new(),
            at_least: 0,
            on_a_die: false,
            natural: false,
            each,
        })
    } else if verb == if third { "bolsters" } else { "bolster" } {
        Some(TriggerPattern::Bolstered { who: by })
    } else if verb == if third { "amasses" } else { "amass" } {
        Some(TriggerPattern::Amassed { who: by })
    } else if verb == if third { "expends" } else { "expend" } {
        let n = r.number().filter(|n| *n > 0)?;
        Some(TriggerPattern::Expend { who: by, n })
    } else if verb == if third { "commits" } else { "commit" } {
        r.need("a crime")?;
        Some(TriggerPattern::W11cCrime { who: by })
    } else if verb == if third { "faces" } else { "face" } {
        r.need("a dilemma")?;
        Some(TriggerPattern::R116Dilemma { who: by })
    } else if verb == if third { "activates" } else { "activate" } {
        super::l294_activations::event(r, by)
    } else if verb == if third { "taps" } else { "tap" } {
        let what = subject(r)?;
        r.need("for mana")?;
        Some(TriggerPattern::TappedForMana {
            what,
            by,
            produced: None,
            chosen_color: false,
        })
    } else {
        None
    }
}

/// "you create one or more tokens for the first time each turn": the first token of the turn that enters under your
/// control. Only the count of the turn has a pattern; the event of every token is a token entering.
fn tokens_created(r: &mut Reader<'_>, by: &Ref) -> Option<TriggerPattern> {
    (*by == Ref::You && r.words("one or more tokens")).then_some(())?;
    let created = TriggerPattern::ZoneChange {
        what: Selector(vec![Pred::Token, Pred::ControlledBy(Ref::You)]),
        from: None,
        to: Some(ZoneKind::Battlefield),
    };
    let counted = first_time(r, created);
    matches!(counted, TriggerPattern::Nth { .. }).then_some(counted)
}

/// "you attack with two or more creatures": that many of the creatures you control attack together.
fn attack_with(r: &mut Reader<'_>) -> Option<TriggerPattern> {
    r.need("with")?;
    let at_least = if r.words("one or more") {
        1
    } else {
        let number = number_word(r.take_word()?)?;
        r.need("or more")?;
        number
    };
    r.need("creatures")?;
    Some(TriggerPattern::GroupAttacks {
        what: Selector(vec![
            Pred::Type(CardType::Creature),
            Pred::ControlledBy(Ref::You),
        ]),
        at_least,
    })
}

/// "your second card each turn", "their first spell each turn": which one of the turn, for a noun.
fn each_turn(r: &mut Reader<'_>, noun: &str, whose: &str) -> Option<u32> {
    r.attempt(|r| {
        r.need(whose)?;
        let at = ORDINALS.iter().position(|word| r.word(word))?;
        r.need(noun)?;
        r.need("each turn")?;
        u32::try_from(at + 1).ok()
    })
}

/// The ordinals a count of a turn names.
const ORDINALS: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];

/// A tap other than to attack (`TriggerPattern::TappedNotAttacking`).
const NOT_ATTACKING: &str = "becomes tapped, if it isn't being declared as an attacker";

/// The card itself, or an object with its article: "a creature you control", "another creature".
pub(super) fn subject(r: &mut Reader<'_>) -> Option<Selector> {
    if r.source() {
        return Some(Selector::this());
    }
    // What an Equipment or an Aura is attached to.
    let attached = r.attempt(|r| {
        (r.word("equipped") || r.word("enchanted")).then_some(())?;
        r.word("creature").then_some(())
    });
    if attached.is_some() {
        return Some(Selector(vec![Pred::Is(Ref::Attached)]));
    }
    r.attempt(|r| {
        let article = r.word("a") || r.word("an");
        let selector = phrase(r, Form::Subject)?;
        // "another" stands for the article and for "other", and "your commander" needs none.
        let bare = selector.0.contains(&Pred::Other) || own_commander(&selector);
        (article != bare).then_some(selector)
    })
}

/// What the subject does: "enters", "dies", "leaves the battlefield", "attacks", and several of them
/// joined by "or".
fn verbs(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    let mut found = verb_list(r, what)?;
    super::g9c_blocks::g9c_shared_kind(&mut found);
    if found.len() == 1 {
        found.pop()
    } else if found
        .iter()
        .any(|found| matches!(found, TriggerPattern::Nth { .. }))
    {
        // A count of one event is not part of a list of events.
        None
    } else {
        Some(TriggerPattern::AnyOf(found))
    }
}

/// The events of the verbs the subject does, in the order they are written.
fn verb_list(r: &mut Reader<'_>, what: &Selector) -> Option<Vec<TriggerPattern>> {
    let mut found = vec![verb(r, what)?];
    while r.word("or") {
        let next = verb(r, what)?;
        if found.contains(&next) {
            return None;
        }
        found.push(next);
    }
    Some(found)
}

/// "is put into a graveyard from anywhere other than the battlefield", also "into your graveyard" (the cards it owns),
/// "enters from anywhere other than a graveyard or exile" and "enters from anywhere other than your hand" (or "your
/// graveyard").
fn from_elsewhere(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    if r.words(ELSEWHERE_BUT_GRAVEYARD_OR_EXILE) {
        return Some(TriggerPattern::ZoneChangeExcept {
            what: what.clone(),
            except: ZoneKind::Graveyard,
            owner: None,
            nor: Some(ZoneKind::Exile),
            to: Some(ZoneKind::Battlefield),
        });
    }
    if r.words(ELSEWHERE_BUT) {
        let (_, except) = YOUR_ZONES.iter().find(|(words, _)| r.words(words))?;
        return Some(TriggerPattern::ZoneChangeExcept {
            what: what.clone(),
            except: *except,
            owner: Some(Ref::You),
            nor: None,
            to: Some(ZoneKind::Battlefield),
        });
    }
    r.need("is put into")?;
    let mut picked = what.clone();
    if r.words("your graveyard") {
        picked.0.push(Pred::OwnedBy(Ref::You));
    } else {
        r.need("a graveyard")?;
    }
    r.need("from anywhere other than the battlefield")?;
    Some(TriggerPattern::ZoneChangeExcept {
        what: picked,
        except: ZoneKind::Battlefield,
        owner: None,
        nor: None,
        to: Some(ZoneKind::Graveyard),
    })
}

fn verb(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    let (from, to) = if let Some(elsewhere) = r.attempt(|r| from_elsewhere(r, what)) {
        return Some(elsewhere);
    } else if r.word("enters") {
        if r.words("from a graveyard") {
            (Some(ZoneKind::Graveyard), Some(ZoneKind::Battlefield))
        } else {
            // The older wording, "enters the battlefield", says the same.
            r.words("the battlefield");
            (None, Some(ZoneKind::Battlefield))
        }
    } else if r.word("dies") || r.words("is put into a graveyard from the battlefield") {
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard))
    } else if r.words("is put into a graveyard from anywhere") {
        (None, Some(ZoneKind::Graveyard))
    } else if r.words("leaves the battlefield") {
        (Some(ZoneKind::Battlefield), None)
    } else if r.word("attacks") {
        if r.words("and isn't blocked") {
            return Some(TriggerPattern::Unblocked { what: what.clone() });
        }
        if let Some(attacked) = super::c10_pa_attacks::c10_pa_attacked(r, what) {
            return Some(attacked);
        }
        let attacks = TriggerPattern::Attacks { what: what.clone() };
        return Some(first_time(r, attacks));
    } else if r.words("becomes the target of a spell or ability") {
        return becomes_target(r, what);
    } else if r.words("is dealt damage") {
        return dealt_damage(r, what);
    } else if r.word("blocks") {
        return Some(super::g9c_blocks::g9c_blocks(r, what));
    } else if r.words("becomes blocked") {
        return Some(super::g9c_blocks::g9c_blocked(r, what));
    } else if r.words("becomes tapped") {
        return Some(TriggerPattern::Tapped { what: what.clone() });
    } else if r.words("phases out") || r.words("phase out") {
        return Some(TriggerPattern::PhasedOut { what: what.clone() });
    } else if r.words("phases in") || r.words("phase in") {
        return Some(TriggerPattern::PhasedIn { what: what.clone() });
    } else if r.words("becomes untapped") {
        let untap_step = r.words("during your untap step");
        return Some(TriggerPattern::Untapped {
            what: what.clone(),
            untap_step,
        });
    } else if r.word("explores") {
        return Some(TriggerPattern::Explored { what: what.clone() });
    } else if r.words("becomes crewed") {
        return Some(first_time(
            r,
            TriggerPattern::BecomesCrewed { what: what.clone() },
        ));
    } else if r.words("becomes saddled") {
        return Some(first_time(
            r,
            TriggerPattern::BecomesSaddled { what: what.clone() },
        ));
    } else if r.words("becomes monstrous") {
        return Some(TriggerPattern::BecomesMonstrous { what: what.clone() });
    } else if r.words("becomes renowned") {
        return Some(TriggerPattern::BecomesRenowned { what: what.clone() });
    } else if r.words("exploits a creature") {
        return Some(TriggerPattern::Exploits { what: what.clone() });
    } else if r.words("becomes level") {
        return Some(TriggerPattern::BecomesLevel {
            what: what.clone(),
            level: r.number()?,
        });
    } else if r.words("is turned face up") {
        return Some(TriggerPattern::TurnedFaceUp { what: what.clone() });
    } else if let Some(fought) = super::r5513_events::r5513_fights(r, what) {
        return Some(fought);
    } else if r.word("mutates") {
        return Some(TriggerPattern::Mutates { what: what.clone() });
    } else if r.word("adapts") {
        return Some(TriggerPattern::Adapted { what: what.clone() });
    } else if r.word("connives") {
        return Some(TriggerPattern::Connived { what: what.clone() });
    } else if r.words("becomes attached to") {
        return Some(TriggerPattern::Attached {
            what: what.clone(),
            to: subject(r)?,
        });
    } else if r.words("becomes unattached from a permanent") {
        return Some(TriggerPattern::Unattached {
            what: what.clone(),
            from: Selector::default(),
        });
    } else if r.word("deals") {
        return deals_damage(r, what);
    } else {
        return None;
    };
    Some(TriggerPattern::ZoneChange {
        what: what.clone(),
        from,
        to,
    })
}

/// What follows "becomes the target of a spell or ability": "you control", "an opponent controls" or nothing, and
/// "for the first time each turn" (a count of the controller's own spells and abilities, so not for an opponent's).
fn becomes_target(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    let controller = if r.words("you control") {
        Some(Ref::You)
    } else if r.words("an opponent controls") {
        Some(Ref::Opponents)
    } else {
        None
    };
    let by = Selector(controller.iter().cloned().map(Pred::ControlledBy).collect());
    let target = TriggerPattern::BecomesTarget {
        what: what.clone(),
        by,
    };
    let counted = first_time(r, target);
    let opponents = controller == Some(Ref::Opponents);
    (!(opponents && matches!(counted, TriggerPattern::Nth { .. }))).then_some(counted)
}

/// The event as it stands, or its nth time of the turn when "for the first time each turn" follows: "for the second time
/// each turn".
fn first_time(r: &mut Reader<'_>, event: TriggerPattern) -> TriggerPattern {
    let nth = r.attempt(|r| {
        r.need("for the")?;
        let at = ORDINALS.iter().position(|word| r.word(word))?;
        r.need("time each turn")?;
        u32::try_from(at + 1).ok()
    });
    match nth {
        Some(nth) => TriggerPattern::Nth {
            event: Box::new(event),
            nth,
        },
        None => event,
    }
}

/// "is dealt damage": one object is dealt damage once for all the damage dealt to it at the same time, from any number
/// of sources (the batch, of which only the first of a turn is counted); a group per source and creature.
fn dealt_damage(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    let to = match what.0.as_slice() {
        [Pred::This] => Ref::This,
        [Pred::Is(Ref::Attached)] => Ref::Attached,
        _ => Ref::Each(what.clone()),
    };
    let one = !matches!(&to, Ref::Each(group) if !super::r7e_events::one_object(group));
    let damaged = TriggerPattern::DealsDamage {
        source: Selector::default(),
        to: Some(to),
        combat: None,
    };
    if !one {
        return Some(first_time(r, damaged));
    }
    match first_time(r, TriggerPattern::Batch(Box::new(damaged))) {
        TriggerPattern::Nth { nth, .. } if nth != 1 => None,
        counted => Some(counted),
    }
}

/// "deals damage": one object deals damage once for all the damage it deals at the same time, to any number of
/// recipients (the batch), unless the recipient is named.
fn deals_damage(r: &mut Reader<'_>, what: &Selector) -> Option<TriggerPattern> {
    let dealt = damage_dealt(r, what)?;
    if matches!(&dealt, TriggerPattern::DealsDamage { to: None, .. })
        && super::r7e_events::one_object(what)
    {
        return Some(TriggerPattern::Batch(Box::new(dealt)));
    }
    Some(dealt)
}

/// What follows "deals": "combat damage to a player", "damage to an opponent", "noncombat damage".
fn damage_dealt(r: &mut Reader<'_>, source: &Selector) -> Option<TriggerPattern> {
    let combat = if r.words("combat damage") {
        Some(true)
    } else if r.words("noncombat damage") {
        Some(false)
    } else {
        r.need("damage")?;
        None
    };
    let to = if r.words("to its owner") {
        Some(Ref::OwnerOf(Box::new(Ref::Dealer)))
    } else if r.words("to a player") {
        Some(Ref::EachPlayer)
    } else if r.words("to an opponent") {
        Some(Ref::Opponents)
    } else if r.words("to you") {
        Some(Ref::You)
    } else {
        None
    };
    Some(TriggerPattern::DealsDamage {
        source: source.clone(),
        to,
        combat,
    })
}

/// An intervening "if" of one condition, or of two joined by "and" that both must hold ("if it's on the battlefield and
/// you control nine or fewer creatures named ~").
pub fn both_conditions(r: &mut Reader<'_>) -> Option<Condition> {
    let first = r.attempt(on_the_battlefield).or_else(|| condition(r))?;
    let second = r.attempt(|r| {
        r.word("and").then_some(())?;
        condition(r)
    });
    Some(match second {
        Some(second) => Condition::All(vec![first, second]),
        None => first,
    })
}

/// "it's on the battlefield": the card the trigger is about is still there (Animate Dead, "Name Sticker" Goblin).
fn on_the_battlefield(r: &mut Reader<'_>) -> Option<Condition> {
    r.it.as_ref()
        .is_none_or(|it| *it == Ref::This)
        .then_some(())?;
    (r.words("it's on the battlefield") || (r.source() && r.words("is on the battlefield")))
        .then_some(())?;
    // A lone "it's on the battlefield" stays with the readers that word the whole ability (Animate Dead).
    r.lookahead(|r| r.word("and").then_some(()))?;
    Some(on_the_battlefield_condition())
}

/// The condition [`on_the_battlefield`] reads.
fn on_the_battlefield_condition() -> Condition {
    Condition::Matches {
        subject: Ref::This,
        selector: Selector(vec![Pred::In(ZoneKind::Battlefield)]),
    }
}

/// The words of an intervening "if" of "it's on the battlefield" and another condition, each in all its wordings.
pub(super) fn both_conditions_texts(condition: &Condition) -> Vec<String> {
    let Condition::All(parts) = condition else {
        return Vec::new();
    };
    let [first, second] = parts.as_slice() else {
        return Vec::new();
    };
    // Other pairs keep the writers that word them ("an Urza's Mine and an Urza's Power-Plant").
    if *first != on_the_battlefield_condition() {
        return Vec::new();
    }
    let firsts = ["it's on the battlefield", "~ is on the battlefield"];
    let mut seconds: Vec<String> = condition_text(second).into_iter().collect();
    for text in super::conditional::condition_texts(second)
        .into_iter()
        .chain(super::statics::control_texts(second))
    {
        if !seconds.contains(&text) {
            seconds.push(text);
        }
    }
    firsts
        .iter()
        .flat_map(|one| {
            seconds
                .iter()
                .map(move |other| format!("{one} and {other}"))
        })
        .collect()
}

/// The condition of an intervening "if": "you have 40 or more life", "you're the monarch", "there is no monarch".
pub fn condition(r: &mut Reader<'_>) -> Option<Condition> {
    if let Some(those) = r.attempt(super::opponent_attacks::those_attacking) {
        return Some(those);
    }
    if let Some(kind) = super::as_long_as::r116_this_kind(r) {
        return Some(kind);
    }
    if let Some(attacked) = r.attempt(super::r5513_events::r5513_condition) {
        return Some(attacked);
    }
    if let Some(kind) = super::r4706_counters::r4706_not_subtype(r) {
        return Some(kind);
    }
    if let Some(coven) = r.attempt(super::w2c_counts::w2c_coven) {
        return Some(coven);
    }
    if let Some(paid) = r.attempt(|r| cost_paid(r, false)) {
        return Some(paid);
    }
    if let Some(presence) = r.attempt(super::e16b_presence::read) {
        return Some(presence);
    }
    if let Some(spent) = r.attempt(|r| super::spent::was_spent(r, false)) {
        return Some(spent);
    }
    if let Some(spent) = r.attempt(super::spent::amount_spent) {
        return Some(spent);
    }
    if let Some(monarch) = monarch_condition(r) {
        return Some(monarch);
    }
    if let Some(phase) = r.attempt(super::c4_phase::read) {
        return Some(phase);
    }
    if let Some(bare) = r.attempt(no_counters) {
        return Some(bare);
    }
    if let Some(had) = r.attempt(super::c11c_had_counters::c11c_had) {
        return Some(had);
    }
    if let Some(fact) = super::facts::read(r) {
        return Some(fact);
    }
    // "if you control your commander", "if you control three or more artifacts"
    if let Some(control) = r.attempt(super::statics::control) {
        return Some(control);
    }
    r.need("you have")?;
    // "you have exactly 13 life" (Disciple of Perdition, Jerren).
    let exactly = r.word("exactly");
    let number = i32::try_from(r.number()?).ok()?;
    let op = if exactly {
        Cmp::Eq
    } else if r.words("or more") {
        Cmp::Ge
    } else if r.words("or less") {
        Cmp::Le
    } else {
        return None;
    };
    r.word("life").then_some(())?;
    Some(Condition::Compare {
        left: Amount::Life(Ref::You),
        op,
        right: Amount::Fixed(number),
    })
}

/// The alternative costs a permanent or spell can be asked about: "its prowl cost was paid".
const PAID_WAYS: [(&str, CastWay); 6] = [
    ("prowl", CastWay::Prowl),
    ("emerge", CastWay::Emerge),
    ("mayhem", CastWay::Mayhem),
    ("spectacle", CastWay::Spectacle),
    ("freerunning", CastWay::Freerunning),
    ("madness", CastWay::Madness),
];

/// "its prowl cost was paid", or "this spell's prowl cost was paid" with `spell`: it was cast for that alternative cost.
pub fn cost_paid(r: &mut Reader<'_>, spell: bool) -> Option<Condition> {
    // Gift (CR 702.174): the one optional additional cost a card with the keyword has.
    if r.words("the gift was promised") {
        return Some(Condition::AdditionalCostPaid);
    }
    // A card with two kickers names the one that was paid: "it was kicked with its {W} kicker".
    if !spell && r.words("it was kicked with its") {
        let cost = super::costs::cost(r)?;
        r.need("kicker")?;
        return Some(Condition::KickedWith(cost));
    }
    if spell {
        r.source().then_some(())?;
        if r.words("was kicked") {
            return Some(Condition::Kicked);
        }
        r.punct('\'').then_some(())?;
        r.need("s")?;
    } else {
        r.need("its")?;
    }
    let word = r.take_word()?;
    let way = PAID_WAYS.iter().find(|(name, _)| *name == word)?.1;
    r.need("cost was paid")?;
    Some(Condition::CastWith(way))
}

/// The condition `cost_paid` reads, written back for the same `spell`.
pub fn cost_paid_text(condition: &Condition, spell: bool) -> Option<String> {
    if *condition == Condition::AdditionalCostPaid {
        return Some("the gift was promised".to_owned());
    }
    if let Condition::KickedWith(cost) = condition {
        let cost = super::costs::text(cost)?;
        return (!spell).then(|| format!("it was kicked with its {cost} kicker"));
    }
    if *condition == Condition::Kicked {
        return spell.then(|| "this spell was kicked".to_owned());
    }
    let Condition::CastWith(way) = condition else {
        return None;
    };
    let name = PAID_WAYS.iter().find(|(_, paid)| paid == way)?.0;
    let owner = if spell { "this spell's" } else { "its" };
    Some(format!("{owner} {name} cost was paid"))
}

/// "while saddled" after an attack: the creature is saddled (CR 702.171b).
pub fn saddled() -> Condition {
    Condition::Matches {
        subject: Ref::This,
        selector: Selector(vec![Pred::HasKeyword(Keyword::Saddled)]),
    }
}

/// "~ has no charge counters on it": the card holds none of that counter, and "it" is the card in the effects that follow.
fn no_counters(r: &mut Reader<'_>) -> Option<Condition> {
    r.source().then_some(())?;
    r.need("has no")?;
    let counter = counters::kind(r)?;
    r.need("counters on")?;
    r.word("it").then_some(())?;
    r.it = Some(Ref::This);
    Some(Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op: Cmp::Eq,
        right: Amount::Fixed(0),
    })
}

/// Who is the monarch: "you're the monarch", "an opponent is the monarch", "there is no monarch".
pub fn monarch_condition(r: &mut Reader<'_>) -> Option<Condition> {
    if r.words("you're the monarch") {
        Some(Condition::Monarch(Ref::You))
    } else if r.words("an opponent is the monarch") {
        Some(Condition::Monarch(Ref::Opponents))
    } else if r.attacked_player && r.words("that player is the monarch") {
        Some(Condition::Monarch(Ref::Defending))
    } else if r.words("you were the monarch as the turn began") {
        Some(Condition::MonarchAtTurnStart(Ref::You))
    } else if r.words("an opponent was the monarch as the turn began") {
        Some(Condition::MonarchAtTurnStart(Ref::Opponents))
    } else if r.words("there is no monarch") {
        Some(no_monarch())
    } else if r.words("you have the city's blessing") {
        Some(Condition::CitysBlessing(Ref::You))
    } else if r.words("you have an enduring story") {
        Some(Condition::EnduringStory(Ref::You))
    } else if r.words("you've completed a dungeon") {
        Some(Condition::CompletedDungeon(Ref::You))
    } else if r.words("you have the initiative") {
        Some(Condition::Initiative(Ref::You))
    } else if let Some(found) = super::r5521_conditions::r5521_condition(r) {
        Some(found)
    } else {
        super::day_night::condition(r)
    }
}

/// "There is no monarch": no player is the monarch.
fn no_monarch() -> Condition {
    Condition::Not(Box::new(Condition::Monarch(Ref::EachPlayer)))
}

/// The condition `monarch_condition` reads, written back.
pub fn monarch_text(condition: &Condition) -> Option<String> {
    Some(match condition {
        Condition::Monarch(Ref::You) => "you're the monarch".to_owned(),
        Condition::Monarch(Ref::Opponents) => "an opponent is the monarch".to_owned(),
        Condition::Monarch(Ref::Defending) => "that player is the monarch".to_owned(),
        Condition::MonarchAtTurnStart(Ref::You) => {
            "you were the monarch as the turn began".to_owned()
        }
        Condition::MonarchAtTurnStart(Ref::Opponents) => {
            "an opponent was the monarch as the turn began".to_owned()
        }
        Condition::CitysBlessing(Ref::You) => "you have the city's blessing".to_owned(),
        Condition::EnduringStory(Ref::You) => "you have an enduring story".to_owned(),
        Condition::CompletedDungeon(Ref::You) => "you've completed a dungeon".to_owned(),
        Condition::Initiative(Ref::You) => "you have the initiative".to_owned(),
        condition if *condition == no_monarch() => "there is no monarch".to_owned(),
        _ => {
            return super::r5521_conditions::r5521_condition_text(condition)
                .or_else(|| super::day_night::condition_text(condition));
        }
    })
}

/// The condition as the card words it, after "if".
pub fn condition_text(condition: &Condition) -> Option<String> {
    if let Some(both) = both_conditions_texts(condition).into_iter().next() {
        return Some(both);
    }
    if let Some(attacked) = super::r5513_events::r5513_condition_text(condition) {
        return Some(attacked);
    }
    if let Some(kind) = super::r4706_counters::r4706_not_subtype_text(condition) {
        return Some(kind);
    }
    if let Some(turns) = super::rmt8_conditions::condition_text(condition) {
        return Some(turns);
    }
    if let Some(coven) = super::w2c_counts::w2c_coven_texts(condition)
        .into_iter()
        .next()
    {
        return Some(coven);
    }
    if let Some(paid) = cost_paid_text(condition, false) {
        return Some(paid);
    }
    if let Some(presence) = super::e16b_presence::text(condition) {
        return Some(presence);
    }
    if let Some(spent) = super::spent::was_spent_text(condition, false) {
        return Some(spent);
    }
    if let Some(spent) = super::spent::amount_spent_text(condition) {
        return Some(spent);
    }
    if let Some(monarch) = monarch_text(condition) {
        return Some(monarch);
    }
    if let Some(phase) = super::c4_phase::text(condition) {
        return Some(phase);
    }
    if let Some(had) = super::c11c_had_counters::c11c_had_texts(condition)
        .into_iter()
        .next()
    {
        return Some(had);
    }
    if let Some(fact) = super::facts::texts(condition).into_iter().next() {
        return Some(fact);
    }
    if let Some(kind) = super::r6d_kind::own_text(condition) {
        return Some(kind);
    }
    if let Some(control) = super::statics::control_texts(condition).into_iter().next() {
        return Some(control);
    }
    if let Some(none) = super::as_long_as::none_texts(condition).into_iter().next() {
        return Some(none);
    }
    if let Condition::Compare {
        left: Amount::Counters {
            on: Ref::This,
            counter,
        },
        op: Cmp::Eq,
        right: Amount::Fixed(0),
    } = condition
    {
        return Some(format!(
            "~ has no {} counters on it",
            counters::kind_text(counter)?
        ));
    }
    let Condition::Compare {
        left: Amount::Life(Ref::You),
        op,
        right: Amount::Fixed(number),
    } = condition
    else {
        // "if ~ isn't a creature": only when no other wording says the condition.
        return super::as_long_as::r116_this_kind_text(condition);
    };
    let more = match op {
        Cmp::Ge => "more",
        Cmp::Le => "less",
        Cmp::Eq => return Some(format!("you have exactly {number} life")),
        _ => return None,
    };
    Some(format!("you have {number} or {more} life"))
}

/// "a" or "an" for the words after it ("an Elf", "an 8/8 token", "a 1/1 token").
pub fn article(words: &str) -> &'static str {
    let vowel = words
        .chars()
        .next()
        .is_some_and(|first| "aeiou".contains(first.to_ascii_lowercase()));
    let eight = ["8", "11", "18"].iter().any(|number| {
        words
            .strip_prefix(number)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
    });
    // "an X/X creature".
    let sized = words.starts_with("X/");
    if vowel || eight || sized { "an" } else { "a" }
}

/// A subject with its article: "~", "a creature you control", "another Elf".
pub(super) fn subject_text(what: &Selector) -> Option<String> {
    if what.0 == [Pred::This] {
        return Some("~".to_owned());
    }
    if what.0 == [Pred::Is(Ref::Attached)] {
        return Some("equipped creature".to_owned());
    }
    let text = phrase_text(what, Form::Subject)?;
    if what.0.contains(&Pred::Other) || own_commander(what) {
        Some(text)
    } else {
        Some(format!("{} {text}", article(&text)))
    }
}

/// Whether the selector is "your commander": a commander its owner designated.
fn own_commander(what: &Selector) -> bool {
    what.0.contains(&Pred::Commander) && what.0.contains(&Pred::OwnedBy(Ref::You))
}

/// "you cast", "an opponent casts", "a player casts" for the verb ("cast" or "sacrifice").
/// "Whenever you roll one or more dice" or "Whenever you roll a die's highest natural result".
fn c11e_rolled_text(who: &Ref, highest: bool, each: bool) -> Option<String> {
    let what = if highest {
        "a die's highest natural result"
    } else if each {
        "a die"
    } else {
        "one or more dice"
    };
    Some(format!("Whenever {} {what}", player_verb(who, "roll")?))
}

pub(super) fn player_verb(by: &Ref, verb: &str) -> Option<String> {
    Some(match by {
        Ref::You => format!("you {verb}"),
        Ref::Opponents => format!("an opponent {verb}s"),
        Ref::EachPlayer => format!("a player {verb}s"),
        Ref::AttachedPlayer => format!("enchanted player {verb}s"),
        other if super::rmt8_conditions::is_another_player(other) => {
            format!("another player {verb}s")
        }
        _ => return None,
    })
}

/// The subject of a pattern that is about one thing happening to it, and what happens. The damage one object is dealt
/// or deals in one event has no such words: the singular wording is the batch's (`r7e_events`).
pub(super) fn happening(pattern: &TriggerPattern) -> Option<(Selector, String)> {
    if super::r7e_events::fix10_one_object_event(pattern) {
        return None;
    }
    one_happening(pattern)
}

/// The verb of a permanent entering from any zone but a graveyard or exile ("Name Sticker" Goblin).
const ELSEWHERE_BUT_GRAVEYARD_OR_EXILE: &str =
    "enters from anywhere other than a graveyard or exile";

/// The opening of "enters from anywhere other than your hand".
const ELSEWHERE_BUT: &str = "enters from anywhere other than";

/// The zones of its own a player is named by in "enters from anywhere other than your hand".
const YOUR_ZONES: [(&str, ZoneKind); 2] = [
    ("your hand", ZoneKind::Hand),
    ("your graveyard", ZoneKind::Graveyard),
];

/// The subject and the verb of a move from anywhere but one or two zones.
fn elsewhere_happening(pattern: &TriggerPattern) -> Option<(Selector, String)> {
    match pattern {
        TriggerPattern::ZoneChangeExcept {
            what,
            except,
            owner: Some(Ref::You),
            nor: None,
            to: Some(ZoneKind::Battlefield),
        } => {
            let (words, _) = YOUR_ZONES.iter().find(|(_, kind)| kind == except)?;
            Some((what.clone(), format!("{ELSEWHERE_BUT} {words}")))
        }
        TriggerPattern::ZoneChangeExcept {
            what,
            except: ZoneKind::Battlefield,
            owner: None,
            nor: None,
            to: Some(ZoneKind::Graveyard),
        } => {
            let mut rest = what.clone();
            let own = rest
                .0
                .iter()
                .position(|pred| *pred == Pred::OwnedBy(Ref::You));
            let whose = if let Some(at) = own {
                rest.0.remove(at);
                "your"
            } else {
                "a"
            };
            let verb =
                format!("is put into {whose} graveyard from anywhere other than the battlefield");
            Some((rest, verb))
        }
        TriggerPattern::ZoneChangeExcept {
            what,
            except: ZoneKind::Graveyard,
            owner: None,
            nor: Some(ZoneKind::Exile),
            to: Some(ZoneKind::Battlefield),
        } => Some((what.clone(), ELSEWHERE_BUT_GRAVEYARD_OR_EXILE.to_owned())),
        _ => None,
    }
}

/// The subject and the verb of `happening`.
fn one_happening(pattern: &TriggerPattern) -> Option<(Selector, String)> {
    let said = |what: &Selector, verb: &str| Some((what.clone(), verb.to_owned()));
    match pattern {
        TriggerPattern::ZoneChange { what, from, to } => {
            let verb = match (from, to) {
                (None, Some(ZoneKind::Battlefield)) => "enters",
                (Some(ZoneKind::Graveyard), Some(ZoneKind::Battlefield)) => {
                    "enters from a graveyard"
                }
                (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard)) => "dies",
                (None, Some(ZoneKind::Graveyard)) => "is put into a graveyard from anywhere",
                (Some(ZoneKind::Battlefield), None) => "leaves the battlefield",
                _ => return None,
            };
            said(what, verb)
        }
        TriggerPattern::ZoneChangeExcept { .. } => elsewhere_happening(pattern),
        TriggerPattern::Attacks { what } => said(what, "attacks"),
        TriggerPattern::AttacksAlone { what } => said(what, "attacks alone"),
        TriggerPattern::AttacksPlayer { what, at } => {
            said(what, super::e16c_attacks::e16c_attacks_player(at)?)
        }
        TriggerPattern::AttacksPlayerOrPlaneswalker { what, at: Ref::You } => {
            said(what, "attacks you or a planeswalker you control")
        }
        TriggerPattern::Unblocked { what } => said(what, "attacks and isn't blocked"),
        TriggerPattern::Tapped { what } => said(what, "becomes tapped"),
        TriggerPattern::TappedNotAttacking { what } => said(what, NOT_ATTACKING),
        TriggerPattern::Untapped { what, untap_step } => {
            said(what, &untapped_words("", *untap_step))
        }
        TriggerPattern::PhasedOut { what } => said(what, "phases out"),
        TriggerPattern::PhasedIn { what } => said(what, "phases in"),
        TriggerPattern::Explored { what } => said(what, "explores"),
        TriggerPattern::Connived { what } => said(what, "connives"),
        TriggerPattern::BecomesMonstrous { what } => said(what, "becomes monstrous"),
        TriggerPattern::BecomesRenowned { what } => said(what, "becomes renowned"),
        TriggerPattern::Exploits { what } => said(what, "exploits a creature"),
        TriggerPattern::BecomesCrewed { what } => said(what, "becomes crewed"),
        TriggerPattern::BecomesSaddled { what } => said(what, "becomes saddled"),
        TriggerPattern::BecomesLevel { what, level } => {
            said(what, &format!("becomes level {level}"))
        }
        TriggerPattern::TurnedFaceUp { what } => said(what, "is turned face up"),
        TriggerPattern::Mutates { what } => said(what, "mutates"),
        TriggerPattern::Adapted { what } => said(what, "adapts"),
        TriggerPattern::Attached { what, to } if !what.is_empty() && !to.is_empty() => {
            said(what, &format!("becomes attached to {}", subject_text(to)?))
        }
        TriggerPattern::Unattached { what, from } if !what.is_empty() && from.is_empty() => {
            said(what, "becomes unattached from a permanent")
        }
        TriggerPattern::BecomesTarget { what, by } => {
            let whose = match by.0.as_slice() {
                [] => "",
                [Pred::ControlledBy(Ref::You)] => " you control",
                [Pred::ControlledBy(Ref::Opponents)] => " an opponent controls",
                _ => return None,
            };
            said(
                what,
                &format!("becomes the target of a spell or ability{whose}"),
            )
        }
        TriggerPattern::DealsDamage {
            source,
            to: Some(to),
            combat: None,
        } if source.is_empty() && !matches!(to, Ref::You | Ref::Opponents | Ref::EachPlayer) => {
            said(&damaged_subject(to)?, "is dealt damage")
        }
        // The creature an Equipment is attached to, however the translator names it: "equipped creature deals combat damage".
        TriggerPattern::DealsDamage { source, to, combat } => said(
            &if source.0 == [Pred::Type(CardType::Creature), Pred::Is(Ref::Attached)] {
                Selector(vec![Pred::Is(Ref::Attached)])
            } else {
                source.clone()
            },
            &format!("deals {}", damage_text(*combat, to.as_ref())?),
        ),
        // An action of `Did`, or nothing.
        _ => g9c_happening(pattern).or_else(|| super::r7e_events::r7e_did_happening(pattern)),
    }
}

/// "combat damage to a player", "damage to an opponent", "noncombat damage".
fn damage_text(combat: Option<bool>, to: Option<&Ref>) -> Option<String> {
    let kind = match combat {
        Some(true) => "combat damage",
        Some(false) => "noncombat damage",
        None => "damage",
    };
    let to = match to {
        None => "",
        Some(Ref::EachPlayer) => " to a player",
        Some(Ref::Opponents) => " to an opponent",
        Some(Ref::You) => " to you",
        Some(Ref::OwnerOf(dealer)) if **dealer == Ref::Dealer => " to its owner",
        Some(_) => return None,
    };
    Some(format!("{kind}{to}"))
}

/// The step as the card words it after "the beginning of".
fn step_text(step: Step, whose: &Ref) -> Option<String> {
    if step == Step::BeginCombat {
        return match whose {
            Ref::You => Some("combat on your turn".to_owned()),
            Ref::EachPlayer => Some("each combat".to_owned()),
            _ => None,
        };
    }
    let (_, words) = STEPS.iter().find(|(named, _)| *named == step)?;
    // "At the beginning of the upkeep of enchanted creature's controller".
    if *whose == Ref::ControllerOf(Box::new(Ref::Attached)) {
        return Some(format!("the {words} of enchanted creature's controller"));
    }
    let owner = match whose {
        // A main phase may come more than once a turn: "each of enchanted player's postcombat main phases".
        Ref::AttachedPlayer if matches!(step, Step::Upkeep | Step::Draw | Step::End) => {
            "enchanted player's"
        }
        Ref::You => "your",
        Ref::Opponents => "each opponent's",
        Ref::EachPlayer => "each",
        Ref::Monarch => "the monarch's",
        _ => return None,
    };
    Some(format!("{owner} {words}"))
}

/// A permanent tapped for mana: "Whenever you tap a land for mana", "Whenever enchanted land is tapped for mana".
fn tapped_for_mana_text(pattern: &TriggerPattern) -> Option<String> {
    let TriggerPattern::TappedForMana {
        what,
        by,
        produced,
        chosen_color,
    } = pattern
    else {
        return None;
    };
    // "Whenever a basic land is tapped for mana of the chosen color": a land of any player, in the passive.
    if *chosen_color {
        (produced.is_none() && *by == Ref::EachPlayer).then_some(())?;
        let land = phrase_text(what, Form::Subject)?;
        return Some(format!(
            "Whenever {} {land} is tapped for mana of the chosen color",
            article(&land)
        ));
    }
    // "Whenever you tap a permanent for {C}": a tap that makes mana of one type.
    if let Some(produced) = produced {
        return Some(format!(
            "Whenever {} {} for {{{}}}",
            player_verb(by, "tap")?,
            subject_text(what)?,
            produced.symbol()
        ));
    }
    if *by == Ref::EachPlayer
        && what.0.len() > 1
        && what.0.first() == Some(&Pred::Is(Ref::Attached))
    {
        let land = phrase_text(&Selector(what.0[1..].to_vec()), Form::Subject)?;
        return Some(format!("Whenever enchanted {land} is tapped for mana"));
    }
    Some(format!(
        "Whenever {} {} for mana",
        player_verb(by, "tap")?,
        subject_text(what)?
    ))
}

/// "Whenever you discard one or more cards at random, select one or more targets at random, choose one or more modes at
/// random, flip one or more coins, or roll one or more dice".
fn r120_random_text(who: &Ref) -> Option<String> {
    let subject = player_verb(who, "discard")?;
    let third = !subject.starts_with("you ");
    let verb = |plain: &str, third_person: &str| {
        if third {
            third_person.to_owned()
        } else {
            plain.to_owned()
        }
    };
    Some(format!(
        "Whenever {subject} one or more cards at random, {} one or more targets at random, {} one or more modes at \
         random, {} one or more coins, or {} one or more dice",
        verb("select", "selects"),
        verb("choose", "chooses"),
        verb("flip", "flips"),
        verb("roll", "rolls"),
    ))
}

/// "Whenever you amass", "Whenever an opponent expends 4": a keyword action of a player, with its number.
fn w9a_player_action_text(pattern: &TriggerPattern) -> Option<String> {
    let (who, verb, n) = match pattern {
        TriggerPattern::Amassed { who } => (who, "amass", None),
        TriggerPattern::Expend { who, n } => (who, "expend", Some(*n)),
        TriggerPattern::W11cCrime { who } => {
            return Some(format!("Whenever {} a crime", player_verb(who, "commit")?));
        }
        TriggerPattern::R116Dilemma { who } => {
            return Some(format!("Whenever {} a dilemma", player_verb(who, "face")?));
        }
        TriggerPattern::R120RandomAction { who } => return r120_random_text(who),
        TriggerPattern::Bolstered { who } => (who, "bolster", None),
        TriggerPattern::Surveilled { who } => (who, "surveil", None),
        _ => return None,
    };
    let n = n.map_or_default(|n| format!(" {n}"));
    Some(format!("Whenever {}{n}", player_verb(who, verb)?))
}

/// "Whenever you are attacked", "whenever a player attacks you with one or more creatures".
fn player_attack_text(pattern: &TriggerPattern) -> Option<String> {
    match pattern {
        TriggerPattern::PlayerAttacked { who } => {
            let (subject, be) = match who {
                Ref::You => ("you", "are"),
                Ref::Opponents => ("an opponent", "is"),
                Ref::EachPlayer => ("a player", "is"),
                Ref::AttachedPlayer => ("enchanted player", "is"),
                _ => return None,
            };
            Some(format!("Whenever {subject} {be} attacked"))
        }
        TriggerPattern::PlayerAttacks { by, at } => {
            let at = match at {
                Ref::You => "you",
                Ref::AttachedPlayer => "enchanted player",
                _ => return None,
            };
            Some(format!(
                "Whenever {} {at} with one or more creatures",
                player_verb(by, "attack")?
            ))
        }
        _ => None,
    }
}

/// The event as the card words it, from "When" to the end of the event.
#[allow(clippy::too_many_lines)] // one arm for each pattern
pub fn pattern_text(pattern: &TriggerPattern) -> Option<String> {
    if let Some(head) = super::r307c_events::r307c_pattern_text(pattern) {
        return Some(head);
    }
    if let Some(head) = super::r4706_counters::r4706_put_text(pattern) {
        return Some(head);
    }
    match pattern {
        TriggerPattern::PlayerBecomesTarget { .. } => {
            super::l290_writers::l290_player_targeted_text(pattern)
        }
        TriggerPattern::PlayerAttacks {
            at: Ref::PlayersWhere { .. },
            ..
        } => super::l290_writers::l290_attacks_initiative_text(pattern),
        TriggerPattern::Exerted { what } => super::w9d_exert::w9d_event_text(what),
        TriggerPattern::NthCounterPut { .. } => super::l291_nth_counter::text(pattern),
        TriggerPattern::BecomesBlocked {
            by, once: false, ..
        } if !by.0.is_empty() => super::g9a_blocks::g9a_pair_text(pattern),
        TriggerPattern::StepBegins {
            step: Step::EndCombat,
            whose: Ref::You,
        } => Some("At end of combat on your turn".to_owned()),
        TriggerPattern::StepBegins { step, whose } => {
            Some(format!("At the beginning of {}", step_text(*step, whose)?))
        }
        TriggerPattern::SpellCast { what, by } => spell_cast_text(pattern, what, by),
        TriggerPattern::Did { .. } => super::r379_atoms::r379_voting_text(pattern)
            .or_else(|| super::r7e_events::r7e_did_text(pattern)),
        TriggerPattern::SpellCopied { what, by } => super::w2e_copied::w2e_copy_text(what, by),
        TriggerPattern::Sacrificed { what, by } => Some(format!(
            "Whenever {} {}",
            player_verb(by, "sacrifice")?,
            subject_text(what)?
        )),
        TriggerPattern::Milled { .. } => super::w8b_milled::w8b_text(pattern),
        TriggerPattern::BecomesMonarch { who } => Some(format!(
            "Whenever {} the monarch",
            player_verb(who, "become")?
        )),
        TriggerPattern::Ventured { .. } | TriggerPattern::CompletedDungeon { .. } => {
            w11d_dungeon_text(pattern)
        }
        TriggerPattern::OpenedAttraction { .. }
        | TriggerPattern::RolledToVisit { .. }
        | TriggerPattern::VisitedAttraction { .. }
        | TriggerPattern::ClaimedPrize { .. } => super::un33_attractions::un33_event_text(pattern),
        TriggerPattern::DoorUnlocked { .. } => super::dk1c5_rooms::dk1c5_door_text(pattern),
        TriggerPattern::P170bCranked {} => Some("Whenever you crank this Contraption".to_owned()),
        TriggerPattern::ZoneChange {
            what,
            from: Some(ZoneKind::Battlefield),
            to: Some(ZoneKind::Graveyard),
        } if what.0 == [Pred::HauntedBy(Ref::This)] => {
            Some("When the creature ~ haunts dies".to_owned())
        }
        TriggerPattern::DayNightChanges { to } => Some(super::day_night::changes_text(*to)),
        TriggerPattern::Proliferated { who } => {
            Some(format!("Whenever {}", player_verb(who, "proliferate")?))
        }
        TriggerPattern::W15cClashWon { who } => {
            Some(format!("Whenever {} a clash", player_verb(who, "win")?))
        }
        TriggerPattern::CoinFlipWon { who } => {
            Some(format!("Whenever {} a coin flip", player_verb(who, "win")?))
        }
        TriggerPattern::DiceRolled {
            who,
            highest: false,
            results,
            at_least: 0,
            on_a_die: false,
            natural,
            each: false,
        } if !results.is_empty() => Some(format!(
            "Whenever {} {}",
            player_verb(who, "roll")?,
            super::l291_dice::results_text(results, *natural)?
        )),
        TriggerPattern::DiceRolled {
            who,
            highest: false,
            results,
            at_least,
            on_a_die,
            natural: false,
            each: false,
        } if results.is_empty() && *at_least > 0 => Some(format!(
            "Whenever {} a {at_least} or higher{}",
            player_verb(who, "roll")?,
            if *on_a_die { " on a die" } else { "" }
        )),
        TriggerPattern::DiceRolled {
            who,
            highest,
            results,
            at_least: 0,
            on_a_die: false,
            natural: false,
            each,
        } if results.is_empty() && !(*highest && *each) => c11e_rolled_text(who, *highest, *each),
        TriggerPattern::Amassed { .. }
        | TriggerPattern::Expend { .. }
        | TriggerPattern::W11cCrime { .. }
        | TriggerPattern::R116Dilemma { .. }
        | TriggerPattern::R120RandomAction { .. }
        | TriggerPattern::Bolstered { .. }
        | TriggerPattern::Surveilled { .. } => w9a_player_action_text(pattern),
        TriggerPattern::LifeGained { who } => {
            Some(format!("Whenever {} life", player_verb(who, "gain")?))
        }
        // "Whenever damage that would be dealt to you is prevented": the damage prevented is the amount of the event.
        TriggerPattern::DamagePrevented { who } => {
            let whom = match who {
                Ref::You => "you",
                Ref::Opponents => "an opponent",
                Ref::EachPlayer => "a player",
                _ => return None,
            };
            Some(format!(
                "Whenever damage that would be dealt to {whom} is prevented"
            ))
        }
        TriggerPattern::LifeLost { who } => {
            Some(format!("Whenever {} life", player_verb(who, "lose")?))
        }
        TriggerPattern::Drew {
            who,
            what,
            first_in_draw_step,
        } if what.is_empty() => draw_text(who, *first_in_draw_step),
        TriggerPattern::Discarded { what, by } if what.is_empty() => {
            Some(format!("Whenever {} a card", player_verb(by, "discard")?))
        }
        TriggerPattern::Discarded { what, by } if what.0 == [Pred::Other] => Some(format!(
            "Whenever {} another card",
            player_verb(by, "discard")?
        )),
        TriggerPattern::Cycled { what, by } => cycled_text(what, by),
        TriggerPattern::PlayerAttacked { .. } | TriggerPattern::PlayerAttacks { .. } => {
            player_attack_text(pattern)
        }
        TriggerPattern::TappedForMana { .. } => tapped_for_mana_text(pattern),
        TriggerPattern::CountersPut { what, counter, .. } => {
            counter_text(what, counter.as_ref(), "put on")
        }
        TriggerPattern::CountersRemoved { what, counter } => {
            counter_text(what, counter.as_ref(), "removed from")
        }
        TriggerPattern::Nth { event, nth } => nth_text(event, *nth),
        TriggerPattern::FirstDrawRevealed { .. } => {
            super::r4708_reveal::r4708_revealed_text(pattern)
        }
        TriggerPattern::Batch(inner) => super::r7e_events::r7e_one_object_damage(inner)
            .or_else(|| batch_text(inner))
            .or_else(|| super::r7e_events::r7e_player_batch(inner)),
        TriggerPattern::GroupAttacks { what, at_least } => {
            super::g13d_attacked::g13d_attacked_text(&what.0, *at_least)
                .or_else(|| group_attacks_text(what, *at_least))
        }
        TriggerPattern::AnyOf(patterns) => super::l292_haunt::l292_haunt_text(patterns)
            .or_else(|| super::l31a_events::l31a_targeted_text(patterns))
            .or_else(|| super::g9c_blocks::g9c_shared_text(patterns))
            .or_else(|| super::w2e_copied::w2e_cast_or_copy_text(patterns))
            .or_else(|| any_of_text(patterns))
            .or_else(|| super::w6e_control::w6e_joined_step(patterns))
            .or_else(|| super::r7e_events::r7e_any_of(patterns)),
        _ => {
            if let Some(each) = super::r7e_events::fix10_each_source(pattern)
                .or_else(|| super::e16c_attacks::e16c_group_at_text(pattern))
            {
                return Some(each);
            }
            let (what, verb) = happening(pattern)?;
            about(&what, &[verb])
        }
    }
}

/// "Whenever one or more creatures you control attack", "Whenever two or more Knights attack".
pub(super) fn group_attacks_text(what: &Selector, at_least: u32) -> Option<String> {
    let count = if at_least == 1 {
        "one"
    } else {
        count_word(at_least)?
    };
    Some(format!(
        "Whenever {count} or more {} attack",
        phrase_text(what, Form::All)?
    ))
}

/// "Whenever you cycle a card", "Whenever a player cycles another card" and "When you cycle ~".
fn cycled_text(what: &Selector, by: &Ref) -> Option<String> {
    let card = match what.0.as_slice() {
        [] => "a card",
        [Pred::Other] => "another card",
        // Only the owner cycles the card in their hand, so any player is you.
        [Pred::This] if matches!(by, Ref::You | Ref::EachPlayer) => {
            return Some("When you cycle ~".to_owned());
        }
        _ => return None,
    };
    Some(format!("Whenever {} {card}", player_verb(by, "cycle")?))
}

/// Several events of one subject ("~ enters or attacks"), or of the card and a second subject in turn: "Whenever ~ or
/// another Elf you control enters or dies".
fn any_of_text(patterns: &[TriggerPattern]) -> Option<String> {
    any_of_listed(patterns).or_else(|| super::c4_joined_events::joined_text(patterns))
}

/// The events of one subject, or of the card and a second subject, as one list of verbs.
fn any_of_listed(patterns: &[TriggerPattern]) -> Option<String> {
    let happenings: Vec<(Selector, String)> =
        patterns.iter().map(happening).collect::<Option<Vec<_>>>()?;
    let (what, _) = happenings.first()?;
    if happenings.iter().all(|(other, _)| other == what) {
        let verbs: Vec<String> = happenings.iter().map(|(_, verb)| verb.clone()).collect();
        return about(what, &verbs);
    }
    let second = &happenings.get(1)?.0;
    let mut verbs = Vec::new();
    for pair in happenings.chunks(2) {
        let [(itself, verb), (other, same)] = pair else {
            return None;
        };
        if *itself != Selector::this() || other != second || verb != same {
            return None;
        }
        verbs.push(verb.as_str());
    }
    (second.0.contains(&Pred::Other) || second.0 == [Pred::Is(Ref::Attached)]).then_some(())?;
    Some(format!(
        "Whenever ~ or {} {}",
        subject_text(second)?,
        verbs.join(" or ")
    ))
}

/// What is dealt damage, as the subject of "is dealt damage": the card itself, what an Equipment or Aura is attached to
/// or the objects a selector names.
fn damaged_subject(to: &Ref) -> Option<Selector> {
    match to {
        Ref::This => Some(Selector::this()),
        Ref::Attached => Some(Selector(vec![Pred::Is(Ref::Attached)])),
        Ref::Each(what) => Some(what.clone()),
        _ => None,
    }
}

/// "Whenever you draw your second card each turn", "Whenever you cast your first spell each turn", "Whenever ~ attacks
/// for the first time each turn".
fn nth_text(event: &TriggerPattern, nth: u32) -> Option<String> {
    let ordinal = ORDINALS.get(usize::try_from(nth.checked_sub(1)?).ok()?)?;
    let (by, verb, noun) = match event {
        TriggerPattern::Drew {
            who,
            what,
            first_in_draw_step: None,
        } if what.is_empty() => (who, "draw", "card"),
        TriggerPattern::SpellCast { what, by } if what.is_empty() => (by, "cast", "spell"),
        // "Whenever you cast your fourth noncreature spell each turn".
        TriggerPattern::SpellCast { what, by } => {
            let mut preds = vec![Pred::Spell];
            preds.extend(what.0.iter().cloned());
            let spell = subject_text(&Selector(preds))?;
            let spell = spell.strip_prefix("a ").or(spell.strip_prefix("an "))?;
            let whose = if *by == Ref::You { "your" } else { "their" };
            return Some(format!(
                "Whenever {} {whose} {ordinal} {spell} each turn",
                player_verb(by, "cast")?
            ));
        }
        TriggerPattern::Attacks { .. }
        | TriggerPattern::BecomesCrewed { .. }
        | TriggerPattern::BecomesSaddled { .. }
        | TriggerPattern::BecomesTarget { .. }
        | TriggerPattern::DealsDamage { .. }
        | TriggerPattern::LifeGained { .. }
        | TriggerPattern::LifeLost { .. }
        | TriggerPattern::Cycled { .. }
        | TriggerPattern::Surveilled { .. } => {
            let counted = pattern_text(event)?;
            return Some(format!("{counted} for the {ordinal} time each turn"));
        }
        TriggerPattern::Did { action, what, .. }
            if what.is_empty() && super::l31a_events::l31a_counted(*action) =>
        {
            let counted = pattern_text(event)?;
            return Some(format!("{counted} for the {ordinal} time each turn"));
        }
        // The damage of one batch is one time, and the engine counts only the first batch of a turn.
        TriggerPattern::Batch(inner) if nth == 1 => {
            let counted = super::r7e_events::r7e_one_object_damage(inner)
                .or_else(|| super::e16a_history::first_discards(inner))?;
            return Some(format!("{counted} for the first time each turn"));
        }
        // The counters of one batch are one time: the first counter put in the turn (of its kind) is the one that counts.
        TriggerPattern::CountersPut { .. } => {
            let counted = batch_text(event)?;
            return Some(format!("{counted} for the {ordinal} time each turn"));
        }
        TriggerPattern::ZoneChange {
            what,
            from: None,
            to: None | Some(ZoneKind::Battlefield),
        } if what.0 == [Pred::Token, Pred::ControlledBy(Ref::You)] && nth == 1 => {
            return Some(
                "Whenever you create one or more tokens for the first time each turn".to_owned(),
            );
        }
        _ => return None,
    };
    let whose = if *by == Ref::You { "your" } else { "their" };
    Some(format!(
        "Whenever {} {whose} {ordinal} {noun} each turn",
        player_verb(by, verb)?
    ))
}

/// "Whenever one or more creatures you control deal combat damage to a player", "Whenever one or more cards are put
/// into your graveyard from your library".
fn batch_text(inner: &TriggerPattern) -> Option<String> {
    match inner {
        TriggerPattern::PlayerCountersPut { .. } => {
            super::e16c_attacks::e16c_player_counters_text(inner)
        }
        TriggerPattern::DealsDamage { source, to, combat } => Some(format!(
            "Whenever one or more {} deal {}",
            phrase_text(source, Form::All)?,
            damage_text(*combat, to.as_ref())?
        )),
        TriggerPattern::ZoneChange {
            what,
            from: Some(ZoneKind::Library),
            to: Some(ZoneKind::Graveyard),
        } if what.0 == [Pred::OwnedBy(Ref::You)] => Some(
            "Whenever one or more cards are put into your graveyard from your library".to_owned(),
        ),
        TriggerPattern::ZoneChange { what, from, to } => batches::zone_change(what, *from, *to),
        TriggerPattern::PhasedOut { what } => Some(format!(
            "Whenever one or more {} phase out",
            phrase_text(what, Form::All)?
        )),
        TriggerPattern::Milled {
            what,
            by,
            per_player,
        } => super::w8b_milled::w8b_batch_text(what, by, *per_player),
        TriggerPattern::CountersPut {
            what,
            counter,
            each,
        } => {
            let kind = match counter {
                Some(counter) => format!("{} ", counters::kind_text(counter)?),
                None => String::new(),
            };
            // A permanent alone is one event either way; any other subject is singular only for an event of each.
            let on = if *each || what.0.contains(&Pred::This) {
                subject_text(what)?
            } else {
                format!("one or more {}", phrase_text(what, Form::All)?)
            };
            Some(format!(
                "Whenever one or more {kind}counters are put on {on}"
            ))
        }
        _ => None,
    }
}

/// "Whenever a +1/+1 counter is put on ~", "Whenever a counter is removed from a creature you control".
fn counter_text(what: &Selector, counter: Option<&CounterKind>, moved: &str) -> Option<String> {
    let place = if what.is_empty() {
        "a permanent".to_owned()
    } else {
        subject_text(what)?
    };
    Some(format!(
        "Whenever {} is {moved} {place}",
        counters::trigger_kind_text(counter)?
    ))
}

/// "When ~ enters", "Whenever a land you control enters", "Whenever ~ enters or attacks": "when" is
/// for the card itself entering, dying, leaving, becoming monstrous or being turned face up, "whenever" for the rest.
fn about(what: &Selector, verbs: &[String]) -> Option<String> {
    let once = what.0 == [Pred::This]
        && verbs.iter().all(|verb| {
            verb.starts_with("becomes level ")
                || verb.starts_with(ELSEWHERE_BUT)
                || matches!(
                    verb.as_str(),
                    "enters"
                        | "enters from a graveyard"
                        | "dies"
                        | "is put into a graveyard from anywhere"
                        | "leaves the battlefield"
                        | "becomes monstrous"
                        | "becomes renowned"
                        | "exploits a creature"
                        | "is turned face up"
                )
        });
    Some(format!(
        "{} {} {}",
        if once { "When" } else { "Whenever" },
        subject_text(what)?,
        verbs.join(" or ")
    ))
}

/// The words of a cast trigger: "When you cast ~", or the first cast writer that words the pattern.
fn spell_cast_text(pattern: &TriggerPattern, what: &Selector, by: &Ref) -> Option<String> {
    if *by == Ref::You && what.0 == [Pred::This] {
        return Some("When you cast ~".to_owned());
    }
    super::r7e_events::r7e_cast_text(pattern)
        .or_else(|| super::c4_cast_hand::cast_text(what, by))
        .or_else(|| super::r9w_players::r9w_cast_text(what, by))
}

/// A batch of discards, or the first of the turn when "for the first time each turn" follows (only the first is counted).
fn l293_first(r: &mut Reader<'_>, batch: TriggerPattern) -> TriggerPattern {
    match first_time(r, batch.clone()) {
        counted @ TriggerPattern::Nth { nth: 1, .. } => counted,
        _ => batch,
    }
}
