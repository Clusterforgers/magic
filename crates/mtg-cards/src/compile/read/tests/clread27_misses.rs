//! Goal: a payment with a most ("up to three times") and the choice of up to that many modes after it are said by those
//! rules alone, and so is "its owner's hand"; the forms that leave one of them out are refused.
use super::czb_toward::{Swaps, refused};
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
fn clread27_what_is_left_out_is_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
