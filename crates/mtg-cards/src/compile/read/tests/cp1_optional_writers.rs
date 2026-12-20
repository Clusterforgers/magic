//! Goal: an optional step or payment of a trigger reads back whatever cost part it pays (counters from among permanents, cards put into the library, a permanent of several kinds or a token, permanents tapped of two kinds, a behold, damage another player takes, a draw or discard said as the step), whoever pays it (the controller of the enchanted permanent), however the data asks "if you do", with "that many" for the number paid, and with the owner left out of a search of your own library; data with another number, kind, zone, payer, comparison or owner never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP1_HUNGRY_HUNGRY_HEIFER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"RemoveCountersAmong":{"from":[]}}],"unpaid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const CP1_HUNGRY_HUNGRY_HEIFER_TEXT: &str = "At the beginning of your upkeep, you may remove a counter from a permanent you control. If you don't, sacrifice this creature.";
const CP1_CHISEI_TEXT: &str = "At the beginning of your upkeep, sacrifice ~ unless you remove a counter from a permanent you control.";
const CP1_SANCTUARY_WARDEN: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This"]}}]},"effects":[{"Pay":{"cost":[{"RemoveCountersAmong":{"from":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}}],"paid":[{"Draw":{}},{"CreateToken":{"token":{"Custom":{"name":"Citizen","colors":["Green","White"],"types":["Creature"],"subtypes":["Citizen"],"power":1,"toughness":1}}}}]}}]}}"#;
const CP1_SANCTUARY_WARDEN_TEXT: &str = "Whenever this creature enters or attacks, you may remove a counter from a creature or planeswalker you control. If you do, draw a card and create a 1/1 green and white Citizen creature token.";
const CP1_OVERSEER_OF_VAULT_76: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Pay":{"cost":[{"RemoveCountersAmong":{"counter":{"Other":"quest"},"count":3,"from":[]}}],"paid":[{"Reflexive":{"effects":[{"PutCounters":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"counter":"+1/+1"}},{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Vigilance"}],"duration":"UntilEndOfTurn"}}]}}]}}]}}"#;
const CP1_OVERSEER_OF_VAULT_76_TEXT: &str = "At the beginning of combat on your turn, you may remove three quest counters from among permanents you control. When you do, put a +1/+1 counter on each creature you control and they gain vigilance until end of turn.";
const CP1_ANURID_SCAVENGER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"ToLibrary":{"from":"Graveyard","filter":[],"bottom":true}}],"unpaid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const CP1_ANURID_SCAVENGER_TEXT: &str = "At the beginning of your upkeep, sacrifice this creature unless you put a card from your graveyard on the bottom of your library.";
const CP1_DEVOURING_SUGARMAW: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"AnyOf":["Token",{"Type":"Artifact"},{"Type":"Enchantment"}]}]}}],"unpaid":[{"Tap":{"what":"This"}}]}}]}}"#;
const CP1_DEVOURING_SUGARMAW_TEXT: &str = "At the beginning of your upkeep, you may sacrifice an artifact, enchantment, or token. If you don't, tap this creature.";
const CP1_RENT_IS_DUE: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Pay":{"cost":[{"TapPermanents":{"filter":[{"AnyOf":[{"Type":"Creature"},{"Subtype":"Treasure"}]}],"count":2}}],"paid":[{"Draw":{}}],"unpaid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const CP1_RENT_IS_DUE_TEXT: &str = "At the beginning of your end step, you may tap two untapped creatures and/or Treasures you control. If you do, draw a card. Otherwise, sacrifice this enchantment.";
const CP1_BEHOLD: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"cost":[{"Behold":{"filter":[{"Subtype":"Dragon"}]}}],"paid":[{"CreateToken":{"token":{"Named":"treasure"}}}]}}]}}"#;
const CP1_BEHOLD_TEXT: &str =
    "When this creature enters, you may behold a Dragon. If you do, create a Treasure token.";
const CP1_VEXING_DEVIL: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"who":"Opponents","cost":[{"DamageToYou":4}],"paid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const CP1_VEXING_DEVIL_TEXT: &str = "When this creature enters, any opponent may have it deal 4 damage to them. If a player does, sacrifice this creature.";
const CP1_COMBUSTION_MAN: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"targets":[{"what":{"Object":[]}}],"effects":[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":[{"DamageToYou":{"Stat":{"of":"This","stat":"Power"}}}],"unpaid":[{"Destroy":{"what":{"Target":0}}}]}}]}}"#;
const CP1_COMBUSTION_MAN_TEXT: &str = "Whenever ~ attacks, destroy target permanent unless its controller has ~ deal damage to them equal to his power.";
const CP1_HORRID_SHADOWSPINNER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Pay":{"cost":[{"Draw":{"Stat":{"of":"This","stat":"Power"}}}],"paid":[{"Discard":{"count":{"Stat":{"of":"This","stat":"Power"}}}}]}}]}}"#;
const CP1_HORRID_SHADOWSPINNER_TEXT: &str = "Whenever this creature attacks, you may draw cards equal to its power. If you do, discard that many cards.";
const CP1_DRAW_TWO: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Pay":{"cost":[{"Draw":2}],"paid":[{"Discard":{}}]}}]}}"#;
const CP1_DRAW_TWO_TEXT: &str =
    "Whenever this creature attacks, you may draw two cards. If you do, discard a card.";
const CP1_POWER_TAINT: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":{"ControllerOf":"Attached"}}},"effects":[{"Pay":{"who":{"ControllerOf":"Attached"},"cost":"{2}","unpaid":[{"LoseLife":{"who":"Triggering","amount":2}}]}}]}}"#;
const CP1_POWER_TAINT_TEXT: &str = "At the beginning of the upkeep of enchanted enchantment's controller, that player loses 2 life unless they pay {2}.";
const CP1_GEOTHERMAL_KAMI: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Enchantment"},{"ControlledBy":"You"}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand","as":"moved2"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"moved2"},"selector":[],"op":"Ge","right":1}},"then":[{"GainLife":{"amount":3}}]}}]}}]}}"#;
const CP1_GEOTHERMAL_KAMI_TEXT: &str = "When this creature enters, you may return an enchantment you control to its owner's hand. If you do, you gain 3 life.";
const CP1_ACADEMY_RECTOR: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":[{"ExileFromGraveyard":{"filter":[{"Is":{"Arrived":{"of":"This","zone":"Graveyard"}}}],"any_player":true}}],"paid":[{"Search":{"filter":[{"Type":"Enchantment"},{"OwnedBy":"You"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"Shuffle":{}}]}}]}}"#;
const CP1_ACADEMY_RECTOR_TEXT: &str = "When this creature dies, you may exile it. If you do, search your library for an enchantment card, put that card onto the battlefield, then shuffle.";
const CP1_LOST_AURAMANCERS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"May":{"effects":[{"Search":{"filter":[{"Type":"Enchantment"},{"OwnedBy":"You"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}}}},{"Shuffle":{}}]}}]}}"#;
const CP1_LOST_AURAMANCERS_TEXT: &str = "When this creature dies, you may search your library for an enchantment card, put it onto the battlefield, then shuffle.";

#[rstest]
#[case::remove_a_counter_if_you_dont(CP1_HUNGRY_HUNGRY_HEIFER, CP1_HUNGRY_HUNGRY_HEIFER_TEXT)]
#[case::remove_a_counter_unless(CP1_HUNGRY_HUNGRY_HEIFER, CP1_CHISEI_TEXT)]
#[case::remove_from_two_kinds(CP1_SANCTUARY_WARDEN, CP1_SANCTUARY_WARDEN_TEXT)]
#[case::remove_from_among(CP1_OVERSEER_OF_VAULT_76, CP1_OVERSEER_OF_VAULT_76_TEXT)]
#[case::graveyard_to_library_bottom(CP1_ANURID_SCAVENGER, CP1_ANURID_SCAVENGER_TEXT)]
#[case::sacrifice_kinds_or_token(CP1_DEVOURING_SUGARMAW, CP1_DEVOURING_SUGARMAW_TEXT)]
#[case::tap_and_or(CP1_RENT_IS_DUE, CP1_RENT_IS_DUE_TEXT)]
#[case::behold(CP1_BEHOLD, CP1_BEHOLD_TEXT)]
#[case::any_opponent_takes_damage(CP1_VEXING_DEVIL, CP1_VEXING_DEVIL_TEXT)]
#[case::its_controller_takes_damage(CP1_COMBUSTION_MAN, CP1_COMBUSTION_MAN_TEXT)]
#[case::draw_then_that_many(CP1_HORRID_SHADOWSPINNER, CP1_HORRID_SHADOWSPINNER_TEXT)]
#[case::draw_two(CP1_DRAW_TWO, CP1_DRAW_TWO_TEXT)]
#[case::enchanted_controller_pays(CP1_POWER_TAINT, CP1_POWER_TAINT_TEXT)]
#[case::if_you_do_counted(CP1_GEOTHERMAL_KAMI, CP1_GEOTHERMAL_KAMI_TEXT)]
#[case::search_after_payment(CP1_ACADEMY_RECTOR, CP1_ACADEMY_RECTOR_TEXT)]
#[case::search_owned(CP1_LOST_AURAMANCERS, CP1_LOST_AURAMANCERS_TEXT)]
fn cp1_the_printed_wording_reads_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        cp1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::three_counters(
    &CP1_OVERSEER_OF_VAULT_76.replace(r#""count":3"#, r#""count":2"#),
    CP1_OVERSEER_OF_VAULT_76_TEXT
)]
#[case::one_kind(
    &CP1_SANCTUARY_WARDEN.replace(r#"{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}"#, r#"{"Type":"Creature"}"#),
    CP1_SANCTUARY_WARDEN_TEXT
)]
#[case::library_top(&CP1_ANURID_SCAVENGER.replace(r#""bottom":true"#, r#""bottom":false"#), CP1_ANURID_SCAVENGER_TEXT)]
#[case::from_hand(&CP1_ANURID_SCAVENGER.replace(r#""Graveyard""#, r#""Hand""#), CP1_ANURID_SCAVENGER_TEXT)]
#[case::no_token(&CP1_DEVOURING_SUGARMAW.replace(r#""Token","#, ""), CP1_DEVOURING_SUGARMAW_TEXT)]
#[case::tap_one(&CP1_RENT_IS_DUE.replace(r#""count":2"#, r#""count":1"#), CP1_RENT_IS_DUE_TEXT)]
#[case::behold_a_dragon_and_exile(
    &CP1_BEHOLD.replace(r#""filter":[{"Subtype":"Dragon"}]"#, r#""filter":[{"Subtype":"Dragon"}],"exile":true"#),
    CP1_BEHOLD_TEXT
)]
#[case::five_damage(&CP1_VEXING_DEVIL.replace(r#""DamageToYou":4"#, r#""DamageToYou":5"#), CP1_VEXING_DEVIL_TEXT)]
#[case::toughness(&CP1_COMBUSTION_MAN.replace(r#""Power""#, r#""Toughness""#), CP1_COMBUSTION_MAN_TEXT)]
#[case::another_count(
    &CP1_HORRID_SHADOWSPINNER.replace(r#""paid":[{"Discard":{"count":{"Stat":{"of":"This","stat":"Power"}}}}]"#, r#""paid":[{"Discard":{"count":{"Stat":{"of":"This","stat":"Toughness"}}}}]"#),
    CP1_HORRID_SHADOWSPINNER_TEXT
)]
#[case::you_pay(&CP1_POWER_TAINT.replace(r#""who":{"ControllerOf":"Attached"},"cost""#, r#""cost""#), CP1_POWER_TAINT_TEXT)]
#[case::fewer_than_one(&CP1_GEOTHERMAL_KAMI.replace(r#""op":"Ge""#, r#""op":"Lt""#), CP1_GEOTHERMAL_KAMI_TEXT)]
#[case::another_object(&CP1_GEOTHERMAL_KAMI.replace(r#""subject":{"Bound":"moved2"}"#, r#""subject":{"Bound":"other"}"#), CP1_GEOTHERMAL_KAMI_TEXT)]
#[case::an_opponents_card(
    &CP1_LOST_AURAMANCERS.replace(r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Triggering"}"#),
    CP1_LOST_AURAMANCERS_TEXT
)]
fn cp1_other_rules_never_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        !cp1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}
