//! Goal: a trigger on an event of the card itself off the battlefield (its discard by an opponent's spell or ability or by you, its mill, its return to hand, "from anywhere", its cast with a quality, its cycling) is read to work from the zone it triggers in (CR 113.6j) and reads back as the card prints it from there, and the same rules with another zone, another cause or another card never do.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn zm1a_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

/// The rules with another `from`.
fn zm1a_from(json: &str, zone: &str) -> String {
    let mut rules: serde_json::Value = serde_json::from_str(json).unwrap();
    rules["Triggered"]["from"] = zone.into();
    rules.to_string()
}

const ZM1A_GORILLA_TACTICS: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"from":"Graveyard","effects":[{"CreateToken":{"token":{"Custom":{"name":"Gorilla","colors":["Green"],"types":["Creature"],"subtypes":["Gorilla"],"power":2,"toughness":2}},"count":2}}]}}"#;
const ZM1A_GORILLA_TACTICS_TEXT: &str = "When a spell or ability an opponent controls causes you to discard ~, create two 2/2 green Gorilla creature tokens.";
const ZM1A_QUAGNOTH: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"from":"Graveyard","effects":[{"Move":{"what":"This","to":"Hand"}}]}}"#;
const ZM1A_QUAGNOTH_TEXT: &str = "When a spell or ability an opponent controls causes you to discard this card, return it to your hand.";
const ZM1A_MANGARAS_BLESSING: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"from":"Graveyard","effects":[{"GainLife":{"amount":2}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":"This","to":"Hand"}}]}}]}}"#;
const ZM1A_MANGARAS_BLESSING_TEXT: &str = "When a spell or ability an opponent controls causes you to discard this card, you gain 2 life, and you return this card from your graveyard to your hand at the beginning of the next end step.";
const ZM1A_SAND_GOLEM: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"from":"Graveyard","effects":[{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Move":{"what":"This","to":{"Battlefield":{"counters":[["+1/+1",1]]}}}}]}}]}}"#;
const ZM1A_SAND_GOLEM_TEXT: &str = "When a spell or ability an opponent controls causes you to discard this card, return this card from your graveyard to the battlefield with a +1/+1 counter on it at the beginning of the next end step.";
const ZM1A_AJANIS_LAST_STAND: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"if":{"Compare":{"left":{"Count":[{"Subtype":"Plains"},{"ControlledBy":"You"}]},"op":"Ge","right":1}},"from":"Graveyard","effects":[{"CreateToken":{"token":{"Custom":{"name":"Avatar","colors":["White"],"types":["Creature"],"subtypes":["Avatar"],"power":4,"toughness":4,"abilities":[{"Keyword":"Flying"}]}}}}]}}"#;
const ZM1A_AJANIS_LAST_STAND_TEXT: &str = "When a spell or ability an opponent controls causes you to discard this card, if you control a Plains, create a 4/4 white Avatar creature token with flying.";
const ZM1A_GUERRILLA_TACTICS: &str = r#"{"Triggered":{"when":{"Caused":{"inner":{"Discarded":{"what":["This"]}},"by":"Opponents"}},"from":"Graveyard","targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":4}}]}}"#;
const ZM1A_GUERRILLA_TACTICS_TEXT: &str = "When a spell or ability an opponent controls causes you to discard this card, it deals 4 damage to any target.";
const ZM1A_TITANBONES: &str = r#"{"Triggered":{"when":{"Discarded":{"what":["This"]}},"from":"Graveyard","effects":[{"GainLife":{"amount":3}}]}}"#;
const ZM1A_TITANBONES_TEXT: &str = "When you discard this card, you gain 3 life.";
const ZM1A_NARCOMOEBA: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"Battlefield":{}}}}]}}]}}"#;
const ZM1A_NARCOMOEBA_TEXT: &str = "When this card is put into your graveyard from your library, you may put it onto the battlefield.";
const ZM1A_GOLGARI_BROWNSCALE: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Graveyard","to":"Hand"}},"from":"Hand","effects":[{"GainLife":{"amount":2}}]}}"#;
const ZM1A_GOLGARI_BROWNSCALE_TEXT: &str =
    "When this card is put into your hand from your graveyard, you gain 2 life.";
const ZM1A_PURITY: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Graveyard"}},"from":"Graveyard","effects":[{"Move":{"what":"This","to":{"Library":{"place":"Shuffled"}}}}]}}"#;
const ZM1A_PURITY_TEXT: &str =
    "When ~ is put into a graveyard from anywhere, shuffle it into its owner's library.";
const ZM1A_SCOURGE_OF_THE_SKYCLAVES: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["This","Kicked"]}},"from":"Stack","effects":[{"RepeatEach":{"over":"EachPlayer","as":"each","effects":[{"LoseLife":{"who":{"Bound":"each"},"amount":{"Half":{"of":{"Life":{"Bound":"each"}},"up":true}}}}]}}]}}"#;
const ZM1A_SCOURGE_OF_THE_SKYCLAVES_TEXT: &str =
    "When you cast this spell, if it was kicked, each player loses half their life, rounded up.";
const ZM1A_DECREE_OF_ANNIHILATION: &str = r#"{"Triggered":{"when":{"Cycled":{"what":["This"]}},"from":"Graveyard","effects":[{"Destroy":{"what":{"Each":[{"Type":"Land"}]}}}]}}"#;
const ZM1A_DECREE_OF_ANNIHILATION_TEXT: &str = "When you cycle this card, destroy all lands.";
const ZM1A_CAST: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["This"]}},"from":"Stack","effects":[{"Draw":{}}]}}"#;
const ZM1A_CAST_TEXT: &str = "When you cast this spell, draw a card.";

#[rstest]
#[case::discarded_by_an_opponent(ZM1A_GORILLA_TACTICS, ZM1A_GORILLA_TACTICS_TEXT)]
#[case::returned_from_where_it_went(ZM1A_QUAGNOTH, ZM1A_QUAGNOTH_TEXT)]
#[case::returned_at_the_next_end_step(ZM1A_MANGARAS_BLESSING, ZM1A_MANGARAS_BLESSING_TEXT)]
#[case::put_onto_the_battlefield_at_the_next_end_step(ZM1A_SAND_GOLEM, ZM1A_SAND_GOLEM_TEXT)]
#[case::with_an_intervening_if(ZM1A_AJANIS_LAST_STAND, ZM1A_AJANIS_LAST_STAND_TEXT)]
#[case::dealing_damage_itself(ZM1A_GUERRILLA_TACTICS, ZM1A_GUERRILLA_TACTICS_TEXT)]
#[case::discarded_by_you(ZM1A_TITANBONES, ZM1A_TITANBONES_TEXT)]
#[case::milled_onto_the_battlefield(ZM1A_NARCOMOEBA, ZM1A_NARCOMOEBA_TEXT)]
#[case::put_into_the_hand(ZM1A_GOLGARI_BROWNSCALE, ZM1A_GOLGARI_BROWNSCALE_TEXT)]
#[case::into_a_graveyard_from_anywhere(ZM1A_PURITY, ZM1A_PURITY_TEXT)]
#[case::cast_kicked(ZM1A_SCOURGE_OF_THE_SKYCLAVES, ZM1A_SCOURGE_OF_THE_SKYCLAVES_TEXT)]
#[case::cycled(ZM1A_DECREE_OF_ANNIHILATION, ZM1A_DECREE_OF_ANNIHILATION_TEXT)]
#[case::cast(ZM1A_CAST, ZM1A_CAST_TEXT)]
fn zm1a_own_events_read_back_from_where_they_trigger(#[case] json: &str, #[case] clause: &str) {
    assert!(
        zm1a_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::discard_on_the_battlefield(&zm1a_from(ZM1A_GORILLA_TACTICS, "Battlefield"), ZM1A_GORILLA_TACTICS_TEXT)]
#[case::discard_in_the_hand(&zm1a_from(ZM1A_QUAGNOTH, "Hand"), ZM1A_QUAGNOTH_TEXT)]
#[case::return_on_the_battlefield(&zm1a_from(ZM1A_MANGARAS_BLESSING, "Battlefield"), ZM1A_MANGARAS_BLESSING_TEXT)]
#[case::if_on_the_battlefield(&zm1a_from(ZM1A_AJANIS_LAST_STAND, "Battlefield"), ZM1A_AJANIS_LAST_STAND_TEXT)]
#[case::own_discard_on_the_battlefield(&zm1a_from(ZM1A_TITANBONES, "Battlefield"), ZM1A_TITANBONES_TEXT)]
#[case::mill_on_the_battlefield(&zm1a_from(ZM1A_NARCOMOEBA, "Battlefield"), ZM1A_NARCOMOEBA_TEXT)]
#[case::to_hand_in_the_graveyard(&zm1a_from(ZM1A_GOLGARI_BROWNSCALE, "Graveyard"), ZM1A_GOLGARI_BROWNSCALE_TEXT)]
#[case::kicked_cast_on_the_battlefield(&zm1a_from(ZM1A_SCOURGE_OF_THE_SKYCLAVES, "Battlefield"), ZM1A_SCOURGE_OF_THE_SKYCLAVES_TEXT)]
#[case::cycle_on_the_battlefield(&zm1a_from(ZM1A_DECREE_OF_ANNIHILATION, "Battlefield"), ZM1A_DECREE_OF_ANNIHILATION_TEXT)]
#[case::your_own_spell_causes(&ZM1A_QUAGNOTH.replace(r#""by":"Opponents""#, r#""by":"You""#), ZM1A_QUAGNOTH_TEXT)]
#[case::another_card_discarded(&ZM1A_GORILLA_TACTICS.replace(r#"["This"]"#, r#"["Other"]"#), ZM1A_GORILLA_TACTICS_TEXT)]
#[case::discarded_not_milled(&ZM1A_NARCOMOEBA.replace(r#"{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}"#, r#"{"Discarded":{"what":["This"]}}"#), ZM1A_NARCOMOEBA_TEXT)]
#[case::milled_not_discarded(&ZM1A_TITANBONES.replace(r#"{"Discarded":{"what":["This"]}}"#, r#"{"ZoneChange":{"what":["This"],"from":"Library","to":"Graveyard"}}"#), ZM1A_TITANBONES_TEXT)]
#[case::discarded_not_cycled(&ZM1A_DECREE_OF_ANNIHILATION.replace(r#"{"Cycled":{"what":["This"]}}"#, r#"{"Discarded":{"what":["This"]}}"#), ZM1A_DECREE_OF_ANNIHILATION_TEXT)]
#[case::cast_on_the_battlefield(&zm1a_from(ZM1A_CAST, "Battlefield"), ZM1A_CAST_TEXT)]
#[case::unkicked(&ZM1A_SCOURGE_OF_THE_SKYCLAVES.replace(r#","Kicked""#, ""), ZM1A_SCOURGE_OF_THE_SKYCLAVES_TEXT)]
#[case::dies_not_from_anywhere(&ZM1A_PURITY.replace(r#""to":"Graveyard"}"#, r#""from":"Battlefield","to":"Graveyard"}"#), ZM1A_PURITY_TEXT)]
fn zm1a_other_zones_causes_and_cards_never_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        !zm1a_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::own_cast("When you cast this spell, draw four cards.", Some(ZoneKind::Stack))]
#[case::own_cycle(
    "When you cycle this card, destroy all lands.",
    Some(ZoneKind::Graveyard)
)]
#[case::own_from_anywhere(
    "When ~ is put into a graveyard from anywhere, shuffle it into its owner's library.",
    Some(ZoneKind::Graveyard)
)]
#[case::own_dies("When this creature dies, draw a card.", Some(ZoneKind::Battlefield))]
#[case::own_enters("When this creature enters, draw a card.", Some(ZoneKind::Battlefield))]
#[case::another_cast(
    "Whenever you cast an instant or sorcery spell, copy it.",
    Some(ZoneKind::Battlefield)
)]
#[case::another_cycle(
    "Whenever you cycle another card, draw a card.",
    Some(ZoneKind::Battlefield)
)]
#[case::another_dies(
    "Whenever another creature you control dies, draw a card.",
    Some(ZoneKind::Battlefield)
)]
fn zm1a_reads_the_zone_an_event_triggers_in(#[case] text: &str, #[case] from: Option<ZoneKind>) {
    let read = clause(text, ClauseKind::Triggered, false);
    let read_from = read.as_ref().and_then(|ability| match ability {
        Ability::Triggered { from, .. } => Some(*from),
        _ => None,
    });
    assert_eq!(read_from, from, "{text}\n{read:#?}");
}
