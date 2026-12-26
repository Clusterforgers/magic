//! Equip (CR 702.6): "[Cost]: Attach this permanent to target creature you control. Activate only as a sorcery."

use mtg_cards::ability::{Ability, Timing};
use mtg_cards::cost::Cost;
use mtg_cards::effect::Effect;
use mtg_cards::keyword::Keyword;
use mtg_cards::refs::{Bounds, Pred, Ref, Selector, TargetSpec, Targetable, ZoneKind};
use mtg_cards::value::Condition;
use mtg_core::card::CardType;

use super::KeywordRules;

/// The rules of equip.
#[derive(Debug)]
pub(super) struct Equip;

impl KeywordRules for Equip {
    fn adds_abilities(&self, keyword: &Keyword) -> Vec<Ability> {
        let Keyword::Equip(cost) = keyword else {
            return Vec::new();
        };
        vec![attach_to_a_creature_you_control(cost, false, None)]
    }
}

/// The rules of equip with a restriction ("Equip legendary creature {1}"); "Equip planeswalker" attaches the permanent to
/// a planeswalker as though it were a creature (CR 702.6).
#[derive(Debug)]
pub(super) struct EquipTo;

impl KeywordRules for EquipTo {
    fn adds_abilities(&self, keyword: &Keyword) -> Vec<Ability> {
        let Keyword::EquipTo { to, cost } = keyword else {
            return Vec::new();
        };
        let mut ability = attach_to_a_creature_you_control(cost, false, None);
        if let Ability::Activated { targets, .. } = &mut ability
            && let Some(Targetable::Object(Selector(host))) =
                targets.first_mut().map(|spec| &mut spec.what)
        {
            if names_planeswalkers(to) {
                host.retain(|pred| *pred != Pred::Type(CardType::Creature));
            }
            host.extend(to.0.iter().cloned());
        }
        vec![ability]
    }
}

/// Whether the restriction of the keyword names planeswalkers in place of creatures.
fn names_planeswalkers(to: &Selector) -> bool {
    to.0.contains(&Pred::Type(CardType::Planeswalker))
}

/// Whether the keyword is "equip planeswalker", which lets its permanent be attached to one.
pub(crate) fn equips_planeswalkers(keyword: &Keyword) -> bool {
    matches!(keyword, Keyword::EquipTo { to, .. } if names_planeswalkers(to))
}

/// "[Cost]: Attach this permanent to target creature you control. Activate only as a sorcery." With `another`, the
/// creature is another one than the permanent itself, and `condition` is what must hold to activate it (reconfigure,
/// CR 702.151a).
pub(super) fn attach_to_a_creature_you_control(
    cost: &Cost,
    another: bool,
    condition: Option<Condition>,
) -> Ability {
    let mut host = vec![Pred::Type(CardType::Creature), Pred::ControlledBy(Ref::You)];
    if another {
        host.push(Pred::Other);
    }
    Ability::Activated {
        cost: cost.clone(),
        timing: Timing::Sorcery,
        condition,
        limit: None,
        by: mtg_cards::ability::Activators::Controller,
        from: ZoneKind::Battlefield,
        uncopiable: false,
        targets: vec![TargetSpec {
            what: Targetable::Object(Selector(host)),
            bounds: Bounds::default(),
            divide: None,
        }],
        effects: vec![Effect::Attach {
            what: Ref::This,
            to: Ref::Target(0),
            bind: None,
        }],
    }
}

#[cfg(test)]
mod tests {
    //! Goal: Equip adds one activated ability that costs its equip cost, may be activated only as a sorcery and attaches its source to the one creature its controller controls that it targets, equip planeswalker targets a planeswalker in place of a creature, the attach ability that reconfigure shares leaves the source out of the creatures it may target, and no other keyword adds it.
    use mtg_cards::ability::Ability;
    use rstest::rstest;

    use super::*;

    fn written(cost: &str, targets: &str) -> Ability {
        serde_json::from_str(&format!(
            r#"{{"Activated":{{"cost":"{cost}","timing":"Sorcery","targets":[{{"what":{{"Object":[{targets}]}}}}],"effects":[{{"Attach":{{"what":"This","to":{{"Target":0}}}}}}]}}}}"#
        ))
        .unwrap()
    }

    const YOURS: &str = r#"{"Type":"Creature"},{"ControlledBy":"You"}"#;

    #[rstest]
    #[case::one("{1}")]
    #[case::five("{5}")]
    #[case::colored("{R}")]
    #[case::mixed("{2}{B}{B}")]
    fn equip_attaches_the_source_to_a_creature_you_control_at_sorcery_speed(#[case] cost: &str) {
        let keyword = Keyword::Equip(Cost::mana(cost.parse().unwrap()));
        assert_eq!(Equip.adds_abilities(&keyword), [written(cost, YOURS)]);
    }

    #[rstest]
    #[case::legendary(r#"{"Supertype":"Legendary"}"#)]
    #[case::commander(r#""Commander""#)]
    #[case::token(r#""Token""#)]
    #[case::a_type(r#"{"Subtype":"Knight"}"#)]
    fn equip_to_narrows_the_creatures_it_attaches_to(#[case] restriction: &str) {
        let to: Selector = serde_json::from_str(&format!("[{restriction}]")).unwrap();
        let keyword = Keyword::EquipTo {
            to: Box::new(to),
            cost: Cost::mana("{3}".parse().unwrap()),
        };
        assert_eq!(
            EquipTo.adds_abilities(&keyword),
            [written("{3}", &format!("{YOURS},{restriction}"))]
        );
        assert_eq!(Equip.adds_abilities(&keyword), []);
    }

    #[rstest]
    #[case::planeswalker(r#"{"Type":"Planeswalker"}"#, true)]
    #[case::a_named_walker(r#"{"Type":"Planeswalker"},{"Supertype":"Legendary"}"#, true)]
    #[case::creature(r#"{"Subtype":"Knight"}"#, false)]
    fn clread7_equip_planeswalker_asks_for_no_creature(
        #[case] restriction: &str,
        #[case] walkers: bool,
    ) {
        let keyword = Keyword::EquipTo {
            to: Box::new(serde_json::from_str(&format!("[{restriction}]")).unwrap()),
            cost: Cost::mana("{1}".parse().unwrap()),
        };
        let yours = if walkers {
            r#"{"ControlledBy":"You"}"#
        } else {
            YOURS
        };
        assert_eq!(equips_planeswalkers(&keyword), walkers);
        assert_eq!(
            EquipTo.adds_abilities(&keyword),
            [written("{1}", &format!("{yours},{restriction}"))]
        );
    }

    #[test]
    fn another_creature_is_every_creature_you_control_but_the_source() {
        let cost = Cost::mana("{2}".parse().unwrap());
        assert_eq!(
            attach_to_a_creature_you_control(&cost, true, None),
            written("{2}", &format!(r#"{YOURS},"Other""#))
        );
    }

    #[rstest]
    #[case::flying(Keyword::Flying)]
    #[case::ward(Keyword::Ward(Cost::mana("{1}".parse().unwrap())))]
    #[case::enchant(Keyword::Enchant(mtg_cards::refs::Selector::default()))]
    fn no_other_keyword_adds_it(#[case] keyword: Keyword) {
        assert_eq!(Equip.adds_abilities(&keyword), []);
    }
}
