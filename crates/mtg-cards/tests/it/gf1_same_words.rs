//! Goal: clauses that say the same on two `Verified` cards are played by the same rules: every pair of forms for the same words is on the list below with the reason it means the same, and no entry of the list is left over.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use mtg_cards::same_words::{SameWords, clauses};
use mtg_cards::support::{Caps, Support, support};

use crate::common;

/// How the words begin and why their forms mean the same.
const SAME: &[(&str, &str)] = &[
    (
        "as long as your life total is less than or equal to half your starting life total, ~ has",
        "twice the life against the start, or the life against half of it rounded down: life is a whole number",
    ),
    (
        "each player exiles all creature cards from their graveyard, then sacrifices all creatures they control",
        "one sacrifice of all creatures or one for each player, and nobody chooses",
    ),
    (
        "if enchanted land would be destroyed, instead sacrifice ~ and that land gains indestructible",
        "the land is fixed as the effect begins, before the Aura is gone",
    ),
    (
        "at the beginning of the end step, if there are two or more ki counters on ~",
        "the count of ~ with two ki counters is one exactly when it has two",
    ),
    (
        "backup 1",
        "the abilities it gives stand on the lines below the keyword",
    ),
    (
        "destroy target artifact, enchantment, or creature with flying.",
        "three kinds of target or one of three kinds",
    ),
    (
        "look at the top two cards of your library. put one of them into your hand and the other",
        "one card has one order",
    ),
    (
        "morbid \u{2014} ~ enters with two +1/+1 counters",
        "a count that is one when the condition holds",
    ),
    (
        "other creatures you control get -1/-1.",
        "on an Aura the others are those it does not enchant",
    ),
    (
        "prevent all damage that would be dealt by enchanted creature.",
        "an enchanted creature is a creature",
    ),
    (
        "put any number of target creature cards from your graveyard on top",
        "no more than there are, said or not",
    ),
    (
        "raid \u{2014} ~ enters with a +1/+1 counter",
        "one or more is more than none",
    ),
    (
        "revolt \u{2014} ~ enters with two +1/+1 counters",
        "a count that is one when the condition holds",
    ),
    (
        "target creature gets -2/-2 until end of turn. if ~ was kicked",
        "the amount or the step differs by the kicker",
    ),
    (
        "when ~ dies or is put into exile from the battlefield, you may put it",
        "the card is what the event is about",
    ),
    (
        "when ~ enters, create a mutagen token.",
        "the token written out or by its name",
    ),
    (
        "when ~ enters, empower jace 5.",
        "the action written out or by its name",
    ),
    (
        "when ~ enters, mill three cards, then you may return a land card",
        "choosing none is not returning one",
    ),
    (
        "when ~ enters, you may search your library for any number of cards named ~",
        "no more than there are, said or not",
    ),
    (
        "whenever enchanted creature attacks or blocks, its controller loses 3 life.",
        "one trigger on two events or a trigger on each",
    ),
    (
        "you may cast ~ from your graveyard using its blitz ability.",
        "the cost is that of each card's own blitz",
    ),
    (
        "you can't cast ~ during your first, second, or third turns",
        "not during the first three is after them or in another turn",
    ),
    (
        "when ~ enters, return target creature card from your graveyard to the battlefield.",
        "one of them remembers the creature for its other abilities, which changes nothing here",
    ),
    (
        "whenever ~ attacks, look at the top card of your library. if it's a land card, you may put it onto",
        "a choice of up to one land among one card, or an if with a may",
    ),
    (
        "you may cast spirit spells as though they had flash.",
        "what is cast is a spell",
    ),
    (
        "~ enters with a +1/+1 counter on it for each creature that died this turn.",
        "two names of one tally",
    ),
    (
        "~'s power is equal to the number of",
        "the toughness is on the card, not in the words",
    ),
    (
        "when ~ dies, turn the exiled card face up. if it's a creature card, put it onto the battlefield",
        "one card alone is exiled with ~, and it is the one kept in mind",
    ),
    (
        "when ~ enters, return target creature card from your graveyard to the battlefield.",
        "the creature is noted for the other abilities of ~",
    ),
];

#[test]
fn the_same_words_are_played_by_the_same_rules() {
    let library = common::Corpus::repo().library();
    let caps = Caps::everything();
    let found = common::par_map(&common::printed(), |printed| {
        let card = library.card(&printed.oracle_id)?;
        (support(Some(card), printed, &caps).support == Support::Verified)
            .then(|| (printed.name.clone(), clauses(card, printed)))
    });
    let mut same = SameWords::default();
    for (name, clauses) in found.into_iter().flatten() {
        same.add(&name, clauses);
    }
    let mut unused: BTreeSet<&str> = SAME.iter().map(|(words, _)| *words).collect();
    let mut wrong = Vec::new();
    for (words, forms) in same.split() {
        let known = SAME.iter().find(|(start, _)| words.starts_with(start));
        if let Some((start, _)) = known {
            unused.remove(start);
            continue;
        }
        let forms = (forms.iter()).map(|(rules, cards)| format!("  {cards:?}: {rules}"));
        wrong.push(format!("{words}\n{}", forms.collect::<Vec<_>>().join("\n")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(unused.is_empty(), "no longer needed: {unused:?}");
}
