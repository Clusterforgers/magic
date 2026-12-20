//! Goal: steps inside an optional step or payment that name what their ability bound, the trigger's object or a chosen value read back as printed: a reflexive trigger names the bound object as the ability names it ("When you do, put a +1/+1 counter on that creature"), a card returns "attached to that creature", a color or card type chosen by the step is said where it is chosen and "that color" or "that type" after it, and the source becomes a copy of "that creature"; data that binds for more than the reflexive trigger, chooses after another step or by another player, enters under another control, or has a target of its own never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn cp9_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const CP9_ANOINTER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"}]}},"effects":[{"Pay":{"cost":"{3}","paid":[{"Bind":{"what":"Triggering","as":"when"}},{"Reflexive":{"effects":[{"PutCounters":{"on":{"Bound":"when"},"counter":"+1/+1"}}]}}]}}]}}"#;
const CP9_ANOINTER_TEXT: &str = "Whenever a creature attacks, you may pay {3}. When you do, put a +1/+1 counter on that creature.";
const CP9_KATANA: &str = r#"{"Triggered":{"when":{"AttacksAlone":{"what":[{"AnyOf":[{"Subtype":"Samurai"},{"Subtype":"Warrior"}]},{"ControlledBy":"You"}]}},"effects":[{"Pay":{"cost":"{1}","paid":[{"Bind":{"what":"Triggering","as":"when"}},{"Reflexive":{"effects":[{"Attach":{"what":"This","to":{"Bound":"when"}}}]}}]}}]}}"#;
const CP9_KATANA_TEXT: &str = "Whenever a Samurai or Warrior you control attacks alone, you may pay {1}. When you do, attach this Equipment to it.";
const CP9_KAPPA: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Pay":{"cost":[{"RemoveCounters":{"counter":{"Other":"deathtouch"}}}],"paid":[{"Bind":{"what":"Triggering","as":"when"}},{"Reflexive":{"targets":[{"what":{"Object":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Enchantment"}]},{"ControlledBy":{"Bound":"when"}}]}}],"effects":[{"Exile":{"what":{"Target":0}}}]}}]}}]}}"#;
const CP9_KAPPA_TEXT: &str = "Whenever this creature deals combat damage to a player, you may remove a deathtouch counter from it. When you do, exile target artifact or enchantment that player controls.";
const CP9_LEATHERHEAD: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"Pay":{"cost":"{X}","paid":[{"Bind":{"what":"Triggering","as":"when"}},{"Reflexive":{"effects":[{"PutCounters":{"on":{"Bound":"when"},"counter":"+1/+1","count":"X"}}]}}]}}]}}"#;
const CP9_LEATHERHEAD_TEXT: &str = "Whenever another creature you control enters, you may pay {X}. When you do, put X +1/+1 counters on that creature.";
const CP9_BREATH: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Ge","to":6}}],"to":"Battlefield"}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"BattlefieldAttached":{"to":"Triggering"}}}}]}}]}}"#;
const CP9_BREATH_TEXT: &str = "When a creature with mana value 6 or greater enters, you may return this card from your graveyard to the battlefield attached to that creature.";
const CP9_SHROUD: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Subtype":"Ninja"},{"ControlledBy":"You"}],"to":"Battlefield"}},"from":"Graveyard","effects":[{"May":{"effects":[{"Move":{"what":"This","to":{"BattlefieldAttached":{"to":"Triggering"}}}}]}}]}}"#;
const CP9_SHROUD_TEXT: &str = "When a Ninja you control enters, you may return this card from your graveyard to the battlefield attached to that creature.";
const CP9_CROSIS: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Pay":{"cost":"{2}{B}","paid":[{"ChooseValue":{"kind":"Color","as":"chosen"}},{"Reveal":{"what":{"Each":[{"OwnedBy":"Triggering"},{"In":"Hand"}]}}},{"Discard":{"who":"Triggering","count":{"Count":[{"In":"Hand"},{"OwnedBy":"Triggering"},{"ChosenAs":"chosen"}]},"filter":[{"ChosenAs":"chosen"}]}}]}}]}}"#;
const CP9_CROSIS_TEXT: &str = "Whenever ~ deals combat damage to a player, you may pay {2}{B}. If you do, choose a color, then that player reveals their hand and discards all cards of that color.";
const CP9_DROMAR: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Pay":{"cost":"{2}{U}","paid":[{"ChooseValue":{"kind":"Color","as":"chosen"}},{"Move":{"what":{"Each":[{"Type":"Creature"},{"ChosenAs":"chosen"}]},"to":"Hand"}}]}}]}}"#;
const CP9_DROMAR_TEXT: &str = "Whenever ~ deals combat damage to a player, you may pay {2}{U}. If you do, choose a color, then return all creatures of that color to their owners' hands.";
const CP9_RITH: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Pay":{"cost":"{2}{G}","paid":[{"ChooseValue":{"kind":"Color","as":"chosen"}},{"CreateToken":{"token":{"Custom":{"name":"Saproling","colors":["Green"],"types":["Creature"],"subtypes":["Saproling"],"power":1,"toughness":1}},"count":{"Count":[{"ChosenAs":"chosen"}]}}}]}}]}}"#;
const CP9_RITH_TEXT: &str = "Whenever ~ deals combat damage to a player, you may pay {2}{G}. If you do, choose a color, then create a 1/1 green Saproling creature token for each permanent of that color.";
const CP9_TREVA: &str = r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Pay":{"cost":"{2}{W}","paid":[{"ChooseValue":{"kind":"Color","as":"chosen"}},{"GainLife":{"amount":{"Count":[{"ChosenAs":"chosen"}]}}}]}}]}}"#;
const CP9_TREVA_TEXT: &str = "Whenever ~ deals combat damage to a player, you may pay {2}{W}. If you do, choose a color, then you gain 1 life for each permanent of that color.";
const CP9_QUELLER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"May":{"effects":[{"ChooseValue":{"kind":"CardType","as":"chosen"}},{"Sacrifice":{"who":"EachPlayer","filter":[{"ChosenAs":"chosen"}]}}]}}]}}"#;
const CP9_QUELLER_TEXT: &str = "At the beginning of your upkeep, you may choose a card type. If you do, each player sacrifices a permanent of their choice of that type.";
const CP9_DOPPELGANGER: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"BecomeCopy":{"what":"This","of":"Triggering","duration":"UntilEndOfTurn"}}]}}]}}"#;
const CP9_DOPPELGANGER_TEXT: &str = "Whenever another creature you control enters, you may have this creature become a copy of that creature until end of turn.";
const CP9_PUCA: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":"{1}","paid":[{"BecomeCopy":{"what":"This","of":{"Departed":"Triggering"},"except":["ThisAbility"],"duration":"Forever"}}]}}]}}"#;
const CP9_PUCA_TEXT: &str = "Whenever a creature dies, you may pay {1}. If you do, this creature becomes a copy of that creature, except it has this ability.";

#[rstest]
#[case::reflexive_counter_on_the_trigger_object(CP9_ANOINTER, CP9_ANOINTER_TEXT)]
#[case::reflexive_attach_to_it(CP9_KATANA, CP9_KATANA_TEXT)]
#[case::reflexive_target_of_that_player(CP9_KAPPA, CP9_KAPPA_TEXT)]
#[case::reflexive_x_counters(CP9_LEATHERHEAD, CP9_LEATHERHEAD_TEXT)]
#[case::attached_to_a_large_creature(CP9_BREATH, CP9_BREATH_TEXT)]
#[case::attached_to_a_ninja(CP9_SHROUD, CP9_SHROUD_TEXT)]
#[case::chosen_color_discard(CP9_CROSIS, CP9_CROSIS_TEXT)]
#[case::chosen_color_bounce(CP9_DROMAR, CP9_DROMAR_TEXT)]
#[case::chosen_color_tokens(CP9_RITH, CP9_RITH_TEXT)]
#[case::chosen_color_life(CP9_TREVA, CP9_TREVA_TEXT)]
#[case::chosen_card_type_sacrifice(CP9_QUELLER, CP9_QUELLER_TEXT)]
#[case::copy_of_the_entering_creature(CP9_DOPPELGANGER, CP9_DOPPELGANGER_TEXT)]
#[case::copy_of_the_creature_that_died(CP9_PUCA, CP9_PUCA_TEXT)]
fn cp9_named_steps_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(cp9_written(json, clause), "{json}");
}

#[rstest]
// The source bound for the reflexive trigger is ~, not the attacking creature.
#[case::bound_source(
    &CP9_ANOINTER.replace(r#"{"what":"Triggering","as":"when"}"#, r#"{"what":"This","as":"when"}"#),
    CP9_ANOINTER_TEXT
)]
// A binding that adds to a name keeps more than the reflexive trigger reads.
#[case::binding_adds(
    &CP9_ANOINTER.replace(r#""as":"when"}"#, r#""as":"when","adds":true}"#),
    CP9_ANOINTER_TEXT
)]
// Entering under your control is said.
#[case::under_your_control(
    &CP9_BREATH.replace(r#"{"to":"Triggering"}"#, r#"{"to":"Triggering","under":"You"}"#),
    CP9_BREATH_TEXT
)]
// Returning to the plain battlefield attaches to nothing.
#[case::not_attached(
    &CP9_BREATH.replace(r#"{"BattlefieldAttached":{"to":"Triggering"}}"#, r#"{"Battlefield":{}}"#),
    CP9_BREATH_TEXT
)]
// The color chosen after the hand is revealed is not chosen first.
#[case::chosen_after_the_reveal(
    &CP9_CROSIS.replace(
        r#"{"ChooseValue":{"kind":"Color","as":"chosen"}},{"Reveal":{"what":{"Each":[{"OwnedBy":"Triggering"},{"In":"Hand"}]}}}"#,
        r#"{"Reveal":{"what":{"Each":[{"OwnedBy":"Triggering"},{"In":"Hand"}]}}},{"ChooseValue":{"kind":"Color","as":"chosen"}}"#,
    ),
    CP9_CROSIS_TEXT
)]
// The damaged player chooses the color.
#[case::other_chooser(
    &CP9_CROSIS.replace(r#"{"ChooseValue":{"kind""#, r#"{"ChooseValue":{"who":"Triggering","kind""#),
    CP9_CROSIS_TEXT
)]
// A creature type is no color.
#[case::other_kind(
    &CP9_DROMAR.replace(r#""kind":"Color""#, r#""kind":"CreatureType""#),
    CP9_DROMAR_TEXT
)]
// The sacrifice does not read the chosen type.
#[case::type_not_read(
    &CP9_QUELLER.replace(r#"{"ChosenAs":"chosen"}"#, r#"{"Type":"Creature"}"#),
    CP9_QUELLER_TEXT
)]
// An ability with a target of its own keeps it.
#[case::own_target_kept(
    &CP9_DOPPELGANGER.replacen(
        r#""effects""#,
        r#""targets":[{"what":{"Object":[{"Type":"Artifact"}]}}],"effects""#,
        1,
    ),
    CP9_DOPPELGANGER_TEXT
)]
fn cp9_other_data_reads_otherwise(#[case] json: &str, #[case] clause: &str) {
    assert!(!cp9_written(json, clause), "{json}");
}
