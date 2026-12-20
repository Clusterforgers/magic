//! Goal: the steps inside an optional step or payment read back in the words the printed text gives them: an object the first step chooses is named where the next step acts on it (with "up to one" of a "you may" as "a"), the source chosen in its own zone as "this card from your graveyard", cards exiled with the source as "exiled with ~", two card types before "card", the ability a trigger is about as "that ability", and the link of an imprint left unsaid; data with another chooser, an object the step does not act on, a remembered set per player, another zone, kind or number, or a copy that keeps its targets never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp6_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP6_SCROUNGER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"End"}},"if":{"Compare":{"left":{"Tally":{"event":"Died","who":"EachPlayer","filter":[{"Type":"Creature"}]}},"op":"Ge","right":1}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Planeswalker"},{"Subtype":"Liliana"},{"ControlledBy":"You"}]},"as":"card"}},{"PutCounters":{"on":{"Bound":"card"},"counter":"loyalty"}}]}}]}}"#;
const CP6_SCROUNGER_TEXT: &str = "At the beginning of each end step, if a creature died this turn, you may put a loyalty counter on a Liliana planeswalker you control.";
const CP6_DUSTSPEAKER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]},"as":"card"}},{"Move":{"what":{"Bound":"card"},"to":{"Library":{"place":"Bottom"}}}}]}},{"If":{"condition":"Performed","then":[{"ExileTop":{"count":2,"as":"impulse"}},{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"impulse"},"play":true}},"duration":"UntilEndOfTurn"}}]}}]}}"#;
const CP6_DUSTSPEAKER_TEXT: &str = "Whenever this creature attacks, you may put an instant or sorcery card from your graveyard on the bottom of your library. If you do, exile the top two cards of your library. You may play those cards this turn.";
const CP6_CHROME_MOX: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"Not":{"Type":"Artifact"}},{"Not":{"Type":"Land"}},{"In":"Hand"},{"OwnedBy":"You"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Exile":{"what":{"Bound":"picked"},"as":"exiled2"}},{"Remember":{"what":{"Bound":"exiled2"},"slot":"imprinted"}}]}}]}}"#;
const CP6_CHROME_MOX_TEXT: &str =
    "When this artifact enters, you may exile a nonartifact, nonland card from your hand.";
const CP6_DEATHBONNET: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"In":"Graveyard"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Exile":{"what":{"Bound":"picked"},"as":"exiled2"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"exiled2"},"selector":[{"Type":"Creature"}],"op":"Ge","right":1}},"then":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}]}}]}}"#;
const CP6_DEATHBONNET_TEXT: &str = "At the beginning of your upkeep, you may exile a card from a graveyard. If a creature card was exiled this way, put a +1/+1 counter on this creature.";
const CP6_FORAGER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]},{"ExiledWith":"This"},{"In":"Exile"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand"}}]}}]}}"#;
const CP6_FORAGER_TEXT: &str = "Whenever this creature attacks, you may return an instant or sorcery card exiled with this creature to its owner's hand.";
const CP6_SHIP: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ExiledWith":"This"},{"In":"Exile"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Battlefield":{"under":"You"}}}}]}}]}}"#;
const CP6_SHIP_TEXT: &str = "Whenever this Vehicle deals combat damage to a player, you may put a creature card exiled with this Vehicle onto the battlefield under your control.";
const CP6_GENJU: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Is":"Attached"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":["This",{"In":"Graveyard"},{"OwnedBy":"You"}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":"Hand"}}]}}]}}"#;
const CP6_GENJU_TEXT: &str = "When enchanted creature is put into a graveyard, you may return this card from your graveyard to your hand.";
const CP6_SCAVENGER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Artifact"},{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]}}],"effects":[{"May":{"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}]}}"#;
const CP6_SCAVENGER_TEXT: &str = "When this creature enters, you may return target artifact creature card from your graveyard to your hand.";
const CP6_SPEWER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"cost":"{2}","unpaid":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"blighted"}},{"PutCounters":{"on":{"Bound":"blighted"},"counter":"-1/-1","count":2}}]}}]}}"#;
const CP6_SPEWER_TEXT: &str = "When this creature enters, you may pay {2}. If you don't, blight 2.";
const CP6_RINGS: &str = r#"{"Triggered":{"when":{"Did":{"action":"Activated","who":"You"}},"effects":[{"Pay":{"cost":"{2}","paid":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}]}}"#;
const CP6_RINGS_TEXT: &str = "Whenever you activate an ability, if it isn't a mana ability, you may pay {2}. If you do, copy that ability. You may choose new targets for the copy.";
const CP6_ARMORY: &str = r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"to":"Battlefield"}},{"Attacks":{"what":["This"]}}]},"targets":[{"what":{"Object":[{"Subtype":"Equipment"}]},"bounds":{"min":0,"max":{"Count":[{"Subtype":"Equipment"}]}}}],"effects":[{"May":{"effects":[{"Attach":{"what":{"Target":0},"to":"This"}}]}}]}}"#;
const CP6_ARMORY_TEXT: &str = "Whenever this creature enters or attacks, you may attach any number of target Equipment to it.";

#[rstest]
#[case::chosen_at_its_step(CP6_SCROUNGER, CP6_SCROUNGER_TEXT)]
#[case::chosen_then_if_you_do(CP6_DUSTSPEAKER, CP6_DUSTSPEAKER_TEXT)]
#[case::imprint_link_unsaid(CP6_CHROME_MOX, CP6_CHROME_MOX_TEXT)]
#[case::unread_name_and_this_way(CP6_DEATHBONNET, CP6_DEATHBONNET_TEXT)]
#[case::exiled_with_to_hand(CP6_FORAGER, CP6_FORAGER_TEXT)]
#[case::exiled_with_onto_battlefield(CP6_SHIP, CP6_SHIP_TEXT)]
#[case::source_from_its_graveyard(CP6_GENJU, CP6_GENJU_TEXT)]
#[case::two_types_before_card(CP6_SCAVENGER, CP6_SCAVENGER_TEXT)]
#[case::chosen_in_a_payment(CP6_SPEWER, CP6_SPEWER_TEXT)]
#[case::that_ability(CP6_RINGS, CP6_RINGS_TEXT)]
#[case::target_attached_to_source(CP6_ARMORY, CP6_ARMORY_TEXT)]
#[case::that_triggered_ability(
    &CP6_RINGS.replace(r#""Dealer""#, r#""Triggering""#),
    CP6_RINGS_TEXT
)]
fn cp6_inner_steps_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(cp6_written(json, clause), "{json}");
}

#[rstest]
// Another player chooses: the payer's choice is not said as the opponent's.
#[case::other_chooser(
    &CP6_SCROUNGER.replace(r#"{"Choose":{"#, r#"{"Choose":{"who":"Opponents","#),
    CP6_SCROUNGER_TEXT
)]
// The counter goes on the source, not on what was chosen.
#[case::choice_not_acted_on(
    &CP6_SCROUNGER.replace(r#""on":{"Bound":"card"}"#, r#""on":"This""#),
    CP6_SCROUNGER_TEXT
)]
// Choosing exactly one is no "you may" of up to one when nothing else is optional.
#[case::bounded_choice_kept(
    &CP6_CHROME_MOX.replace(r#""count":{"min":0,"max":1}"#, r#""count":{"min":0,"max":2}"#),
    CP6_CHROME_MOX_TEXT
)]
// A set remembered per player is no imprint link.
#[case::remembered_per_player(
    &CP6_CHROME_MOX.replace(r#""slot":"imprinted""#, r#""slot":"imprinted","per":"You""#),
    CP6_CHROME_MOX_TEXT
)]
// A card exiled with another object is not "exiled with ~".
#[case::exiled_with_other(
    &CP6_FORAGER.replace(r#"{"ExiledWith":"This"}"#, r#"{"ExiledWith":"Attached"}"#),
    CP6_FORAGER_TEXT
)]
// A card in a graveyard is not one exiled with the source.
#[case::not_in_exile(
    &CP6_FORAGER.replace(r#"{"In":"Exile"}"#, r#"{"In":"Graveyard"}"#),
    CP6_FORAGER_TEXT
)]
// The source in your library is not "this card from your graveyard".
#[case::source_in_library(
    &CP6_GENJU.replace(r#"{"In":"Graveyard"}"#, r#"{"In":"Library"}"#),
    CP6_GENJU_TEXT
)]
// The source in an opponent's graveyard is not in yours.
#[case::source_owned_by_other(
    &CP6_GENJU.replace(r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#),
    CP6_GENJU_TEXT
)]
// An artifact or a creature card is not an artifact creature card.
#[case::either_type(
    &CP6_SCAVENGER.replace(
        r#"{"Type":"Artifact"},{"Type":"Creature"}"#,
        r#"{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]}"#
    ),
    CP6_SCAVENGER_TEXT
)]
// Counters put on the source are no blight.
#[case::payment_on_source(
    &CP6_SPEWER.replace(r#""on":{"Bound":"blighted"}"#, r#""on":"This""#),
    CP6_SPEWER_TEXT
)]
// An Equipment card in a graveyard is attached once it is a permanent, not as a target there.
#[case::attached_from_graveyard(
    &CP6_ARMORY.replace(r#""Object":[{"Subtype":"Equipment"}]"#, r#""Object":[{"Subtype":"Equipment"},{"In":"Graveyard"}]"#),
    CP6_ARMORY_TEXT
)]
// Copied twice is not copied once.
#[case::copied_twice(
    &CP6_RINGS.replace(r#""new_targets":true"#, r#""count":2,"new_targets":true"#),
    CP6_RINGS_TEXT
)]
// The copy keeps its targets.
#[case::same_targets(
    &CP6_RINGS.replace(r#","new_targets":true"#, ""),
    CP6_RINGS_TEXT
)]
fn cp6_other_data_reads_otherwise(#[case] json: &str, #[case] clause: &str) {
    assert!(!cp6_written(json, clause), "{json}");
}
