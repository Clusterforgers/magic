//! Goal: a payment with a most ("up to three times") and the choice of up to that many modes after it are said by those
//! rules alone, and so are "its owner's hand", a return under your control, loyalty
//! abilities at instant speed and a count of two kinds; the forms that leave one of them out are refused.
use super::czb_toward::Swaps;
use super::*;

#[rstest]
#[case::paid_up_to_three_times(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"PayAnyTimes":{"cost":"{G}","most":3}},{"Reflexive":{"effects":[{"Modal":{"choose":{"min":0,"max":"Triggering"},"modes":[{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]},{"targets":[{"what":"Player"}],"effects":[{"Exile":{"what":{"Each":[{"In":"Graveyard"},{"OwnedBy":{"Target":0}}]}}}]},{"effects":[{"GainLife":{"amount":4}}]}]}}]}}]}}"#,
    "When this creature enters, you may pay {G} up to three times. When you pay this cost one or more times, choose up to that many \u{2014}\n\u{2022} Destroy target artifact or enchantment.\n\u{2022} Exile target player's graveyard.\n\u{2022} You gain 4 life.",
    &[
        ("up to three times", "any number of times"),
        ("up to three times", "up to two times"),
        ("choose up to that many", "choose up to two"),
        ("choose up to that many", "choose that many"),
        ("pay {G}", "pay {1}"),
    ],
    &[
        (r#""most":3"#, r#""most":2"#),
        (r#","most":3"#, r#""#),
        (r#""max":"Triggering""#, r#""max":2"#),
        (r#""min":0,"max":"Triggering""#, r#""min":1,"max":"Triggering""#),
    ],
)]
#[case::targets_for_each_payment(
    r#"{"Triggered":{"when":{"Tapped":{"what":["This"]}},"effects":[{"PayAnyTimes":{"cost":"{1}","most":4}},{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":"Triggering"}}],"effects":[{"Destroy":{"what":{"Target":0}}}]}}]}}"#,
    "Whenever this creature becomes tapped, you may pay {1} up to four times. When you do, destroy up to that many target creatures.",
    &[
        ("When you do", "If you do"),
        ("up to four times", "any number of times"),
        ("up to that many target", "that many target"),
        ("up to that many target creatures", "target creature"),
    ],
    &[
        (r#""most":4"#, r#""most":3"#),
        (r#","most":4"#, r#""#),
        (r#""max":"Triggering""#, r#""max":2"#),
    ],
)]
#[case::not_from_its_owners_hand(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell",{"Not":{"WasCast":{"from":"Hand"}}}]}}],"effects":[{"Counter":{"what":{"Target":0}}}]}}"#,
    "Counter target spell that wasn't cast from its owner's hand.",
    &[
        ("wasn't cast", "was cast"),
        ("its owner's hand", "your hand"),
        ("its owner's hand", "a graveyard"),
    ],
    &[
        (r#"{"WasCast":{"from":"Hand"}}"#, r#"{"WasCast":{"by":"You","from":"Hand"}}"#),
        (r#"{"Not":{"WasCast":{"from":"Hand"}}}"#, r#"{"WasCast":{"from":"Hand"}}"#),
        (r#""from":"Hand""#, r#""from":"Graveyard""#),
    ],
)]
#[case::loyalty_of_itself(
    r#"{"InstantActivation":{"kind":"Loyalty"}}"#,
    "You may activate loyalty abilities of ~ on any player's turn any time you could cast an instant.",
    &[
        ("on any player's turn any time", "any time"),
        ("loyalty abilities", "equip abilities"),
        ("of ~", "of planeswalkers you control"),
    ],
    &[
        (r#""Loyalty""#, r#""Equip""#),
        (r#""kind":"Loyalty""#, r#""kind":"Loyalty","condition":"YourTurn""#),
    ],
)]
#[case::loyalty_of_a_group_this_turn(
    r#"{"Spell":{"effects":[{"Rule":{"rule":{"Clread13LoyaltyAnyTimeOf":[{"Type":"Planeswalker"},{"Subtype":"Jace"},{"ControlledBy":"You"}]},"duration":"UntilEndOfTurn"}}]}}"#,
    "Until end of turn, you may activate loyalty abilities of Jace planeswalkers you control on any player's turn any time you could cast an instant.",
    &[
        ("Until end of turn, you", "You"),
        ("Jace planeswalkers", "planeswalkers"),
        ("Jace", "Liliana"),
        ("planeswalkers you control", "planeswalkers"),
    ],
    &[
        (r#""UntilEndOfTurn""#, r#""UntilYourNextTurn""#),
        (r#"{"Subtype":"Jace"},"#, r#""#),
        (r#",{"ControlledBy":"You"}"#, r#""#),
    ],
)]
#[case::returned_under_your_control(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"under":"You","tapped":true}}}}]}}"#,
    "When this creature dies, return it to the battlefield tapped.",
    &[
        ("battlefield tapped", "battlefield tapped under its owner's control"),
        ("battlefield tapped", "battlefield"),
    ],
    &[
        (r#""under":"You","#, r#""#),
        (r#","tapped":true"#, r#""#),
    ],
)]
#[case::counted_of_two_kinds(
    r#"{"Static":{"affected":"This","mods":[{"SetPT":{"power":{"Count":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Fungus"},{"Subtype":"Saproling"}]},{"ControlledBy":"You"}]},"toughness":{"Count":[{"Type":"Creature"},{"AnyOf":[{"Subtype":"Fungus"},{"Subtype":"Saproling"}]},{"ControlledBy":"You"}]}}}],"defining":true}}"#,
    "~'s power and toughness are each equal to the number of creatures you control that are Fungi and/or Saprolings.",
    &[
        ("creatures you control", "permanents you control"),
        (" that are Fungi and/or Saprolings", ""),
        ("Fungi and/or Saprolings", "Fungi"),
        ("Fungi and/or", "Elves and/or"),
        ("number of creatures you control", "number of creatures"),
    ],
    &[
        (r#"[{"Subtype":"Fungus"},{"Subtype":"Saproling"}]},{"ControlledBy":"You"}]}}"#, r#"[{"Subtype":"Fungus"},{"Subtype":"Elf"}]},{"ControlledBy":"You"}]}}"#),
        (r#""power":{"Count":[{"Type":"Creature"},"#, r#""power":{"Count":["#),
    ],
)]
#[case::counted_bonus_after_keywords(
    r#"{"Static":{"affected":"Attached","mods":[{"AddKeyword":"Flying"},{"AddKeyword":"Lifelink"},{"ModifyPT":{"power":{"Count":[{"AnyOf":[{"Subtype":"Spirit"},{"Type":"Enchantment"}]},{"ControlledBy":"You"}]},"toughness":{"Count":[{"AnyOf":[{"Subtype":"Spirit"},{"Type":"Enchantment"}]},{"ControlledBy":"You"}]}}}]}}"#,
    "Enchanted creature has flying and lifelink, and it gets +X/+X, where X is the number of permanents you control that are Spirits and/or enchantments.",
    &[
        ("+X/+X", "+X/+0"),
        ("Spirits and/or enchantments", "Spirits"),
        ("permanents you control", "creatures you control"),
        ("flying and lifelink", "flying"),
    ],
    &[
        (r#"{"AddKeyword":"Lifelink"},"#, r#""#),
        (r#"{"Subtype":"Spirit"},{"Type":"Enchantment"}]},{"ControlledBy":"You"}]}}}"#, r#"{"Subtype":"Spirit"},{"Type":"Artifact"}]},{"ControlledBy":"You"}]}}}"#),
    ],
)]
fn clread27_what_is_left_out_is_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}

/// Whether the clause is one of the wordings of the data.
fn written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_text(wording, clause))
}

/// Holds that the clause is written for the data and for no near miss of the two.
fn refused(data: &str, clause: &str, words: Swaps<'_>, rules: Swaps<'_>) {
    assert!(written(data, clause), "refused: {clause}");
    let mut accepted = Vec::new();
    for (from, to) in words {
        assert!(clause.contains(from), "{from} is not in: {clause}");
        let near = clause.replacen(from, to, 1);
        if written(data, &near) {
            accepted.push(near);
        }
    }
    for (from, to) in rules {
        assert!(data.contains(from), "{from} is not in: {data}");
        let near = data.replacen(from, to, 1);
        if serde_json::from_str::<Ability>(&near).is_ok() && written(&near, clause) {
            accepted.push(near);
        }
    }
    assert!(accepted.is_empty(), "accepted: {accepted:#?}");
}
