//! A permanent that becomes a creature for good when a trigger finds it an enchantment (bl1; Opal Caryatid, Hidden
//! Ancients, Veil of Birds): "if this permanent is an enchantment, it becomes a 2/2 Soldier creature", with keywords and
//! a quoted ability after "with", the size of the spell that triggered it ("an Illusion creature with power and
//! toughness each equal to that spell's mana value") and the way back ("it becomes an enchantment"). The permanent has
//! no other card type then (CR 205.1a), so only `SetTypes` words it; a creature type added beside its other types does
//! not.

use mtg_core::card::CardType;

use super::becomes::given_text;
use super::triggers::article;
use crate::ability::Ability;
use crate::effect::Effect;
use crate::modify::{Duration, Modification};
use crate::refs::Ref;
use crate::value::{Amount, StatKind};

/// The effect a stand-in trigger does, whose wording the animation's replaces.
const STAND_IN: &str = "draw a card.";

/// The subjects a card names itself by after its condition ("this enchantment" is `~` to the checker).
const SUBJECTS: [&str; 2] = ["it", "~"];

/// The size of the creature: "5/5 " before its types, or the words after them for the mana value of the spell that
/// triggered the ability.
enum Size {
    /// A number on each side.
    Fixed(i32, i32),
    /// "with power and toughness each equal to that spell's mana value".
    SpellManaValue,
}

/// The size a `SetPT` gives.
fn size(power: &Amount, toughness: &Amount) -> Option<Size> {
    let spell = Amount::Stat {
        of: Ref::Triggering,
        stat: StatKind::ManaValue,
    };
    match (power, toughness) {
        (Amount::Fixed(power), Amount::Fixed(toughness)) if *power >= 0 && *toughness >= 0 => {
            Some(Size::Fixed(*power, *toughness))
        }
        (power, toughness) if *power == spell && *toughness == spell => Some(Size::SpellManaValue),
        _ => None,
    }
}

/// The words after the subject: "becomes a 5/5 Treefolk creature with trample", "becomes an enchantment".
pub(super) fn bl1_becomes_text(mods: &[Modification]) -> Option<String> {
    if matches!(
        mods,
        [Modification::SetCreatureTypes(none), Modification::SetTypes(types)]
            if none.is_empty() && *types == [CardType::Enchantment]
    ) {
        return Some("becomes an enchantment".to_owned());
    }
    let [
        Modification::SetPT { power, toughness },
        Modification::SetCreatureTypes(kinds),
        Modification::SetTypes(types),
        given @ ..,
    ] = mods
    else {
        return None;
    };
    (!kinds.is_empty() && *types == [CardType::Creature]).then_some(())?;
    given
        .iter()
        .all(|found| {
            matches!(
                found,
                Modification::AddKeyword(_) | Modification::GrantAbility(_)
            )
        })
        .then_some(())?;
    let kinds: Vec<&str> = kinds.iter().map(|kind| kind.0.as_str()).collect();
    let kinds = kinds.join(" ");
    let mut with = Vec::new();
    let head = match size(power, toughness)? {
        Size::Fixed(power, toughness) => format!("{power}/{toughness} {kinds}"),
        Size::SpellManaValue => {
            with.push("power and toughness each equal to that spell's mana value".to_owned());
            kinds
        }
    };
    if !given.is_empty() {
        // Abilities of a size in words follow it with "and".
        with.insert(0, given_text(given)?);
    }
    let with = if with.is_empty() {
        String::new()
    } else {
        format!(" with {}", with.join(" and "))
    };
    Some(format!("becomes {} {head} creature{with}", article(&head)))
}

/// The wordings of a trigger whose one effect makes the card itself a creature or an enchantment for good, written
/// after the words the other writers give the same trigger with a stand-in effect.
pub(super) fn bl1_animate_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ability::Triggered { effects, .. } = ability else {
        return;
    };
    let [
        Effect::Continuous {
            affected: Ref::This,
            mods,
            duration: Duration::Forever,
        },
    ] = effects.as_slice()
    else {
        return;
    };
    let Some(becomes) = bl1_becomes_text(mods) else {
        return;
    };
    let mut stand_in = ability.clone();
    if let Ability::Triggered { effects, .. } = &mut stand_in {
        *effects = vec![Effect::Draw {
            who: Ref::You,
            count: Amount::one(),
            bind: None,
        }];
    }
    // A quoted ability ends with its own period inside the quotes.
    let close = if becomes.ends_with('"') { "" } else { "." };
    for text in written(&stand_in) {
        let Some(head) = text.strip_suffix(STAND_IN) else {
            continue;
        };
        for subject in SUBJECTS {
            let wording = format!("{head}{subject} {becomes}{close}");
            if !texts.contains(&wording) {
                texts.push(wording);
            }
        }
    }
}
