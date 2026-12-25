//! Goal: a trigger that pays to return its card from the graveyard (to the battlefield, tapped and attacking, with a counter, or to the hand), an either-or sacrifice, the processors' exiled cards, a "you may" with a reflexive "When you do", a "you may have ~ deal" step of another subject and a copy exception of a size and a creature type read whole, work from the graveyard where their words say so, and write back as the same text; near misses stay with the table.
use super::*;

/// The JSON of a payment trigger from the graveyard with this event, cost and paid steps.
fn from_graveyard(when: &str, cost: &str, paid: &str) -> String {
    format!(
        r#"{{"Triggered":{{"when":{when},"from":"Graveyard","effects":[{{"Pay":{{"cost":{cost},"paid":{paid}}}}}]}}}}"#
    )
}

const CRIME: &str = r#"{"W11cCrime":{"who":"You"}}"#;
const THREE_ATTACK: &str =
    r#"{"GroupAttacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"at_least":3}}"#;
const SURVEIL: &str = r#"{"Surveilled":{"who":"You"}}"#;

#[rstest]
#[case::forsaken_miner(
    "Whenever you commit a crime, you may pay {B}. If you do, return this card from your graveyard to the battlefield.",
    from_graveyard(
        CRIME,
        r#""{B}""#,
        r#"[{"Move":{"what":"This","to":{"Battlefield":{}}}}]"#
    )
)]
#[case::warcry_phoenix(
    "Whenever you attack with three or more creatures, you may pay {2}{R}. If you do, return this card from your graveyard to the battlefield tapped and attacking.",
    from_graveyard(
        THREE_ATTACK,
        r#""{2}{R}""#,
        r#"[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true}}}},{"JoinAttack":{"what":"This"}}]"#
    )
)]
#[case::phoenix_chick(
    "Whenever you attack with three or more creatures, you may pay {R}{R}. If you do, return this card from your graveyard to the battlefield tapped and attacking with a +1/+1 counter on it.",
    from_graveyard(
        THREE_ATTACK,
        r#""{R}{R}""#,
        r#"[{"Move":{"what":"This","to":{"Battlefield":{"tapped":true,"counters":[["+1/+1",1]]}}}},{"JoinAttack":{"what":"This"}}]"#
    )
)]
#[case::blood_operative(
    "Whenever you surveil, if this card is in your graveyard, you may pay 3 life. If you do, return this card to your hand.",
    from_graveyard(
        SURVEIL,
        r#"[{"PayLife":3}]"#,
        r#"[{"Move":{"what":"This","to":"Hand"}}]"#
    )
    .replacen(r#""from""#, r#""if":{"Compare":{"left":{"Count":["This",{"In":"Graveyard"}]},"op":"Ge","right":1}},"from""#, 1)
)]
fn returns_from_the_graveyard(#[case] text: &str, #[case] json: String) {
    reads_as(text, ClauseKind::Triggered, false, &json);
}

#[rstest]
#[case::wolfbat(
    "Whenever you draw your second card each turn, you may pay {B}. If you do, return this card from your graveyard to the battlefield with a finality counter on it."
)]
#[case::sunstreak_phoenix(
    "Whenever day becomes night or night becomes day, you may pay {1}{R}. If you do, return this card from your graveyard to the battlefield tapped."
)]
#[case::gigapede(
    "At the beginning of your upkeep, if this card is in your graveyard, you may discard a card. If you do, return this card to your hand."
)]
#[case::old_man_willow(
    "Whenever ~ attacks, you may sacrifice another creature or a token. When you do, target creature an opponent controls gets -2/-2 until end of turn."
)]
#[case::gut(
    "Whenever you attack, you may sacrifice another creature or an artifact. If you do, create a 4/1 black Skeleton creature token with menace that's tapped and attacking."
)]
#[case::west_wind_avatar(
    "Whenever this creature enters or attacks, you may sacrifice a token or a land. If you do, draw a card."
)]
#[case::a_land_or_lander(
    "When this creature enters, you may sacrifice a land or Lander. If you do, draw a card."
)]
#[case::wasteland_strangler(
    "When this creature enters, you may put a card an opponent owns from exile into that player's graveyard. If you do, target creature gets -3/-3 until end of turn."
)]
#[case::an_activation_with_a_counter(
    "{4}{B}{B}: Return ~ from your graveyard to the battlefield with a +1/+1 counter on it."
)]
#[case::oracle_of_dust(
    "{2}, Put a card an opponent owns from exile into that player's graveyard: Draw a card, then discard a card."
)]
#[case::dokuchi_silencer(
    "Whenever this creature deals combat damage to a player, you may discard a creature card. When you do, destroy target creature or planeswalker that player controls."
)]
#[case::nightmare_shepherd(
    "Whenever another nontoken creature you control dies, you may exile it. If you do, create a token that's a copy of that creature, except it's 1/1 and it's a Nightmare in addition to its other types."
)]
#[case::valakut(
    "Whenever a Mountain you control enters, if you control at least five other Mountains, you may have ~ deal 3 damage to any target."
)]
#[case::ice_cream_kitty(
    "{2}, Sacrifice another creature or token: Draw a card. Activate only as a sorcery."
)]
#[case::generous_plunderer(
    "At the beginning of your upkeep, you may create a Treasure token. When you do, target opponent creates a tapped Treasure token."
)]
fn reads_whole_and_writes_back(#[case] text: &str) {
    let kind = if text.starts_with('{') {
        ClauseKind::Activated
    } else {
        ClauseKind::Triggered
    };
    golden(text, kind, false);
}

#[rstest]
#[case::the_battlefield_needs_the_graveyard_named(
    "Whenever you commit a crime, you may pay {B}. If you do, return this card to the battlefield."
)]
#[case::attacking_without_tapped(
    "Whenever you commit a crime, you may pay {B}. If you do, return this card from your graveyard to the battlefield attacking."
)]
#[case::to_the_hand_without_the_graveyard_named(
    "Whenever you commit a crime, you may pay {B}. If you do, return it to your hand."
)]
#[case::two_of_one_kind(
    "Whenever ~ attacks, you may sacrifice a creature or a creature. If you do, draw a card."
)]
#[case::a_card_you_own_from_exile(
    "When ~ enters, you may put a card you own from exile into your graveyard. If you do, draw a card."
)]
#[case::have_with_the_said_verb(
    "Whenever a Mountain you control enters, you may have ~ deals 3 damage to any target."
)]
#[case::have_without_a_subject(
    "Whenever a Mountain you control enters, you may have deal 3 damage to any target."
)]
#[case::a_card_that_left_exiles_itself(
    "When ~ dies, you may exile this card. When you do, return target creature card from your graveyard to your hand."
)]
fn near_misses_stay_unread(#[case] text: &str) {
    assert_eq!(clause(text, ClauseKind::Triggered, false), None, "{text}");
}

#[test]
fn counters_put_as_the_card_enters_are_said_as_entering_with_them() {
    let ability: crate::ability::Ability = serde_json::from_str(
        r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"Pay":{"cost":[{"ExiledToGraveyard":{"filter":[{"OwnedBy":"Opponents"}],"count":2}}],"paid":[{"PutCounters":{"on":"This","counter":"+1/+1","count":4}}]}}]}}}"#,
    )
    .expect("the ability parses");
    let written = crate::compile::read::render::variants(&ability);
    assert!(
        written.iter().any(|text| text == "As ~ enters, you may put two cards your opponents own from exile into their owners' graveyards. If you do, ~ enters with four +1/+1 counters on it."),
        "{written:?}"
    );
}

#[test]
fn a_return_from_the_graveyard_may_name_the_zone_in_its_event() {
    let ability: crate::ability::Ability = serde_json::from_str(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Subtype":"Dragon"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"from":"Graveyard","effects":[{"Pay":{"cost":"{1}{B}","paid":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}]}}"#,
    )
    .expect("the ability parses");
    let written = crate::compile::read::render::variants(&ability);
    assert!(
        written.iter().any(|text| text == "Whenever a Dragon you control dies while ~ is in your graveyard, you may pay {1}{B}. If you do, return ~ from your graveyard to the battlefield."),
        "{written:?}"
    );
}
