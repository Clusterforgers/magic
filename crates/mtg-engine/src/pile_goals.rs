//! How full the graveyard of a player is for the cards that ask for it (threshold, delirium, descend, spell mastery):
//! the count the rules make now beside the number they ask for, with the cards that ask.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, PoisonError, RwLock, Weak};

use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::{Amount, Cmp, Condition};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::ability_reader::{printed_rules, rules_of_every_face};
use crate::object::GameObject;
use crate::resolve::Scope;
use crate::state::GameState;
use crate::zones::Zone;

/// What a graveyard holds beside what cards ask it to hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PileGoal {
    /// What is counted: "cards", "card types", "instant or sorcery cards".
    pub what: String,
    /// How many there are now.
    pub have: u32,
    /// How many the cards ask for.
    pub need: u32,
    /// The cards that ask, in id order.
    pub cards: Vec<ObjectId>,
}

/// One "`need` or more `what` in your graveyard" of a card.
#[derive(Debug, Clone, PartialEq)]
struct Asked {
    what: String,
    amount: Amount,
    need: u32,
}

/// What each ability asks. The weak reference keeps the address of its ability from serving another.
type Known = HashMap<usize, (Weak<Ability>, Arc<[Asked]>)>;

static KNOWN: LazyLock<RwLock<Known>> = LazyLock::new(RwLock::default);

/// The goals of the graveyard of `seat`, nearest number first, asked by the face-up permanents they control and the
/// cards in their graveyard; with `own`, also by the cards in their hand and command zone, which no other player reads.
pub fn pile_goals(state: &GameState, seat: PlayerId, own: bool) -> Vec<PileGoal> {
    let mut goals: Vec<PileGoal> = Vec::new();
    for object in state.objects().filter(|one| asks(one, seat, own)) {
        // A permanent has the abilities of the face in use; a card anywhere else may be played as any of its faces.
        let card = object.card();
        let rules: Vec<&Arc<Ability>> = if object.zone() == Zone::Battlefield {
            printed_rules(card).collect()
        } else {
            rules_of_every_face(card).collect()
        };
        for asked in rules.into_iter().flat_map(|rules| asked_by(rules).to_vec()) {
            let scope = Scope::announcing(state, seat, object.reference());
            let Some(have) = scope
                .amount(&asked.amount)
                .ok()
                .and_then(|have| u32::try_from(have).ok())
            else {
                continue;
            };
            let same = |goal: &&mut PileGoal| goal.what == asked.what && goal.need == asked.need;
            match goals.iter_mut().find(same) {
                Some(goal) if goal.cards.last() == Some(&object.id()) => {}
                Some(goal) => goal.cards.push(object.id()),
                None => goals.push(PileGoal {
                    what: asked.what.clone(),
                    have,
                    need: asked.need,
                    cards: vec![object.id()],
                }),
            }
        }
    }
    goals.sort_by(|a, b| (a.need, &a.what).cmp(&(b.need, &b.what)));
    goals
}

/// Whether the goals of `seat` count what `object` asks.
fn asks(object: &GameObject, seat: PlayerId, own: bool) -> bool {
    match object.zone() {
        Zone::Battlefield => object.controller() == seat && object.face_down.is_none(),
        Zone::Graveyard(of) => of == seat,
        Zone::Hand(of) | Zone::Command(of) => own && of == seat,
        _ => false,
    }
}

/// What an ability asks of its player's graveyard, read once per ability.
fn asked_by(ability: &Arc<Ability>) -> Arc<[Asked]> {
    let key = Arc::as_ptr(ability) as usize;
    if let Some((_, asked)) = KNOWN
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)
    {
        return Arc::clone(asked);
    }
    let mut found = Vec::new();
    if let Ok(tree) = serde_json::to_value(&**ability) {
        conditions(&tree, &mut found);
    }
    let asked: Arc<[Asked]> = found.into();
    KNOWN
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, (Arc::downgrade(ability), Arc::clone(&asked)));
    asked
}

/// Every comparison in the tree of an ability, wherever it stands: a condition, a cost, an "instead".
fn conditions(tree: &serde_json::Value, found: &mut Vec<Asked>) {
    match tree {
        serde_json::Value::Object(fields) => {
            if let Some(inner) = fields.get("Compare") {
                let whole = serde_json::json!({ "Compare": inner });
                let asked = serde_json::from_value(whole)
                    .ok()
                    .and_then(|condition| goal_of(&condition));
                if let Some(asked) = asked.filter(|asked| !found.contains(asked)) {
                    found.push(asked);
                }
            }
            fields.values().for_each(|one| conditions(one, found));
        }
        serde_json::Value::Array(items) => items.iter().for_each(|one| conditions(one, found)),
        _ => {}
    }
}

/// The goal of "two or more ... in your graveyard"; none for any other comparison, and none for one card, which is there
/// or not.
fn goal_of(condition: &Condition) -> Option<Asked> {
    let Condition::Compare {
        left,
        op: Cmp::Ge,
        right: Amount::Fixed(need),
    } = condition
    else {
        return None;
    };
    let need = u32::try_from(*need).ok().filter(|need| *need > 1)?;
    let what = match left {
        Amount::Count(of) => format!("{}cards", kinds_of(of)?),
        Amount::CardTypes(of) if kinds_of(of)?.is_empty() => "card types".to_owned(),
        _ => return None,
    };
    Some(Asked {
        what,
        amount: left.clone(),
        need,
    })
}

/// The kinds of card a selector of your graveyard picks, each word with a space after it: empty for every card, none for
/// a selector that reads another zone, another player's cards or anything but the kind of card.
fn kinds_of(of: &Selector) -> Option<String> {
    let (mut here, mut yours) = (false, false);
    let mut words = String::new();
    for pred in &of.0 {
        match pred {
            Pred::In(ZoneKind::Graveyard) => here = true,
            Pred::OwnedBy(Ref::You) => yours = true,
            Pred::AnyOf(any) if permanents(any) => words.push_str("permanent "),
            Pred::AnyOf(any) => {
                let kinds: Option<Vec<String>> = any.iter().map(kind).collect();
                words.push_str(&kinds?.join(" or "));
                words.push(' ');
            }
            one => {
                words.push_str(&kind(one)?);
                words.push(' ');
            }
        }
    }
    (here && yours).then_some(words)
}

fn kind(pred: &Pred) -> Option<String> {
    match pred {
        Pred::Type(card_type) => Some(format!("{card_type:?}").to_lowercase()),
        Pred::Subtype(subtype) => serde_json::to_value(subtype)
            .ok()
            .and_then(|word| word.as_str().map(str::to_owned)),
        _ => None,
    }
}

/// Whether the predicates are the types of a permanent card.
fn permanents(any: &[Pred]) -> bool {
    const TYPES: [CardType; 6] = [
        CardType::Artifact,
        CardType::Battle,
        CardType::Creature,
        CardType::Enchantment,
        CardType::Land,
        CardType::Planeswalker,
    ];
    any.len() == TYPES.len() && TYPES.iter().all(|one| any.contains(&Pred::Type(*one)))
}

#[cfg(test)]
#[path = "pile_goals_tests.rs"]
mod tests;
