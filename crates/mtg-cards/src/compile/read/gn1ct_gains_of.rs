//! gn1ct: permanents that have the activated abilities of other objects: "This creature has all activated abilities of
//! all creature cards exiled with it.", "As long as ~ is on the battlefield, it has all activated abilities of all
//! creature cards in all graveyards.", "Creatures you control have all activated abilities of all land cards exiled
//! with this creature."

use super::render::capitalize;
use super::selectors::{Form, phrase_text};
use crate::ability::Ability;
use crate::modify::Modification;
use crate::refs::{Pred, Ref, Selector, ZoneKind};

/// The wordings of the objects whose abilities are had: "all creature cards in all graveyards", "each other creature
/// with a +1/+1 counter on it", "the exiled card".
fn sources(of: &Selector) -> Vec<String> {
    // The zone of the cards is said before their owner: "all Elf cards in your graveyard".
    let zone_first = super::gn1ct_order::gn1ct_zone_first(&of.0).map(Selector);
    let of = zone_first.as_ref().unwrap_or(of);
    let mut found = Vec::new();
    if let Some(all) = phrase_text(of, Form::All) {
        found.push(format!("all {all}"));
        found.push(all);
    }
    if let Some(each) = phrase_text(of, Form::Each) {
        found.push(format!("each {each}"));
    }
    found.extend(exiled_with(of));
    found.extend(super::en1_wordings::en1_exiled_sources(of));
    let mut more = Vec::new();
    for text in &found {
        let every = text
            .replace(" from a graveyard", " in all graveyards")
            .replace(" from your graveyard", " in your graveyard");
        let it = every.replace("exiled with ~", "exiled with it");
        let name = every.replace(" not named ~", " that don't have the same name as ~");
        more.extend([every, it, name]);
    }
    for text in more {
        if !found.contains(&text) {
            found.push(text);
        }
    }
    found
}

/// Adds the wordings of a static ability that gives the activated abilities of a group of objects.
pub(super) fn gn1ct_gains_of_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Static {
        affected,
        mods,
        condition: None,
        defining: false,
        from: ZoneKind::Battlefield,
    } = ability
    else {
        return;
    };
    let [Modification::GainAbilitiesOf(Ref::Each(of))] = mods.as_slice() else {
        return;
    };
    let subjects: Vec<(String, &str)> = match affected {
        Ref::This => vec![
            ("~".to_owned(), "has"),
            ("As long as ~ is on the battlefield, it".to_owned(), "has"),
        ],
        Ref::Each(group) => phrase_text(group, Form::All)
            .map(|group| (capitalize(&group), "have"))
            .into_iter()
            .collect(),
        _ => return,
    };
    for source in sources(of) {
        for (subject, verb) in &subjects {
            let text = format!("{subject} {verb} all activated abilities of {source}.");
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}

/// The cards the permanent exiled: "all creature cards exiled with it", and "the exiled card" for the one card of no
/// kind.
fn exiled_with(of: &Selector) -> Vec<String> {
    let exiled = [Pred::ExiledWith(Ref::This), Pred::In(ZoneKind::Exile)];
    if !exiled.iter().all(|pred| of.0.contains(pred)) {
        return Vec::new();
    }
    let kind: Vec<&Pred> = of.0.iter().filter(|pred| !exiled.contains(pred)).collect();
    let noun = match kind.as_slice() {
        [] => return vec!["the exiled card".to_owned()],
        [Pred::Type(kind)] => super::selectors::type_name(*kind).to_owned(),
        [Pred::Subtype(kind)] => kind.0.clone(),
        _ => return Vec::new(),
    };
    ["it", "~"]
        .iter()
        .map(|source| format!("all {noun} cards exiled with {source}"))
        .collect()
}
