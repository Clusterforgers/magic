//! Goal: a trigger whose first step is optional or a payment reads back in the words cards use for it ("you may X. If you do, Y.", "When you do", "If you don't", "unless", another player's choice and payment, a payment for each of something), and data with another payer, another branch, another count or another object never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn mp1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const MP1_BOGGART_MISCHIEF: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"cost":[{"Blight":1}],"paid":[{"CreateToken":{"token":{"Custom":{"name":"Goblin","colors":["Black","Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}},"count":2}}]}}]}}"#;
const MP1_BOGGART_MISCHIEF_TEXT: &str = "When this enchantment enters, you may blight 1. If you do, create two 1/1 black and red Goblin creature tokens.";
const MP1_WARREN_TORCHMASTER: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Pay":{"cost":[{"Blight":1}],"paid":[{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}]}}]}}"#;
const MP1_WARREN_TORCHMASTER_TEXT: &str = "At the beginning of combat on your turn, you may blight 1. When you do, target creature gains haste until end of turn.";
const MP1_GUTSPLITTER_GANG: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Main1","whose":"You"}},"effects":[{"Pay":{"cost":[{"Blight":2}],"unpaid":[{"LoseLife":{"amount":3}}]}}]}}"#;
const MP1_GUTSPLITTER_GANG_TEXT: &str =
    "At the beginning of your first main phase, you may blight 2. If you don't, you lose 3 life.";
const MP1_APOCALYPSE_DEMON: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"},"Other"]}}],"unpaid":[{"Tap":{"what":"This"}}]}}]}}"#;
const MP1_APOCALYPSE_DEMON_TEXT: &str =
    "At the beginning of your upkeep, tap this creature unless you sacrifice another creature.";
const MP1_NETHER_VOID: &str = r#"{"Triggered":{"when":{"SpellCast":{}},"effects":[{"Pay":{"who":{"ControllerOf":"Triggering"},"cost":"{3}","unpaid":[{"Counter":{"what":"Triggering"}}]}}]}}"#;
const MP1_NETHER_VOID_TEXT: &str =
    "Whenever a player casts a spell, counter it unless that player pays {3}.";
const MP1_CLACKBRIDGE_TROLL: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"BeginCombat","whose":"You"}},"effects":[{"Pay":{"who":"Opponents","cost":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"paid":[{"Tap":{"what":"This"}},{"GainLife":{"amount":3}},{"Draw":{}}]}}]}}"#;
const MP1_CLACKBRIDGE_TROLL_TEXT: &str = "At the beginning of combat on your turn, any opponent may sacrifice a creature of their choice. If a player does, tap this creature, you gain 3 life, and you draw a card.";
const MP1_ARGOTHIAN_WURM: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"who":"EachPlayer","cost":[{"Sacrifice":{"filter":[{"Type":"Land"}]}}],"paid":[{"Move":{"what":"This","to":{"Library":{"place":"Top"}}}}]}}]}}"#;
const MP1_ARGOTHIAN_WURM_TEXT: &str = "When this creature enters, any player may sacrifice a land of their choice. If a player does, put this creature on top of its owner's library.";
const MP1_UNIFYING_THEORY: &str = r#"{"Triggered":{"when":{"SpellCast":{}},"effects":[{"Pay":{"who":"Triggering","cost":"{2}","paid":[{"Draw":{"who":"Triggering"}}]}}]}}"#;
const MP1_UNIFYING_THEORY_TEXT: &str = "Whenever a player casts a spell, that player may pay {2}. If the player does, they draw a card.";
const MP1_FETTERGEIST: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":"{1}","times":{"Count":[{"Type":"Creature"},"Other",{"ControlledBy":"You"}]},"unpaid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const MP1_FETTERGEIST_TEXT: &str = "At the beginning of your upkeep, sacrifice this creature unless you pay {1} for each other creature you control.";
const MP1_SMELLERBEE_REBEL_FIGHTER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Pay":{"cost":[{"Discard":{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}}],"paid":[{"Draw":{"count":{"Count":[{"Type":"Creature"},"Attacking"]}}}]}}]}}"#;
const MP1_SMELLERBEE_REBEL_FIGHTER_TEXT: &str = "Whenever ~ attacks, you may discard your hand. If you do, draw cards equal to the number of attacking creatures.";
const MP1_SAZH_KATZROY: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Search":{"filter":[{"AnyOf":[{"Subtype":"Bird"},{"Not":{"AnyOf":[{"Not":{"Type":"Land"}},{"Not":{"Supertype":"Basic"}}]}}]}],"reveal":true,"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}}]}}]}}"#;
const MP1_SAZH_KATZROY_TEXT: &str = "When ~ enters, you may search your library for a Bird or basic land card, reveal it, put it into your hand, then shuffle.";
const MP1_SIBILANT_SPIRIT: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"May":{"who":"Defending","effects":[{"Draw":{"who":"Defending"}}]}}]}}"#;
const MP1_SIBILANT_SPIRIT_TEXT: &str =
    "Whenever this creature attacks, defending player may draw a card.";
const MP1_MEGATHERIUM: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Pay":{"cost":"{1}","times":{"Count":[{"OwnedBy":"You"},{"In":"Hand"}]},"unpaid":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#;
const MP1_MEGATHERIUM_TEXT: &str =
    "When this creature enters, sacrifice it unless you pay {1} for each card in your hand.";
const MP1_SIGIL_OF_THE_NEW_DAWN: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"OwnedBy":"You"}],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Pay":{"cost":"{1}{W}","paid":[{"Move":{"what":"Triggering","to":"Hand"}}]}}]}}"#;
const MP1_SIGIL_OF_THE_NEW_DAWN_TEXT: &str = "Whenever a creature is put into your graveyard from the battlefield, you may pay {1}{W}. If you do, return that card to your hand.";
const MP1_KNIGHT_OF_THE_MISTS: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Subtype":"Knight"}]}}],"effects":[{"Pay":{"cost":"{U}","unpaid":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}]}}"#;
const MP1_KNIGHT_OF_THE_MISTS_TEXT: &str = "When this creature enters, you may pay {U}. If you don't, destroy target Knight and it can't be regenerated.";
const MP1_SHAKEDOWN_HEAVY: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"May":{"who":"Defending","effects":[{"Draw":{}}]}},{"If":{"condition":"Performed","then":[{"Untap":{"what":"This"}},{"RemoveFromCombat":{"what":"This"}}]}}]}}"#;
const MP1_SHAKEDOWN_HEAVY_TEXT: &str = "Whenever this creature attacks, defending player may have you draw a card. If they do, untap this creature and remove it from combat.";
const MP1_CHEERING_CROWD: &str = r#"{"Triggered":{"when":{"StepBegins":{"step":"Main1"}},"effects":[{"May":{"who":"TriggeringPlayer","effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}},{"If":{"condition":"Performed","then":[{"AddMana":{"who":"TriggeringPlayer","mana":{"Fixed":["Colorless"]},"times":{"AnyCounters":"This"}}}]}}]}}"#;
const MP1_CHEERING_CROWD_TEXT: &str = "At the beginning of each player's first main phase, that player may put a +1/+1 counter on this creature. If they do, they add {C} for each counter on it.";
const MP1_OGRE_MARAUDER: &str = r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Pay":{"who":"Defending","cost":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"unpaid":[{"Continuous":{"affected":"This","mods":[{"GrantAbility":{"Static":{"affected":"This","mods":["CantBeBlocked"]}}}],"duration":"UntilEndOfTurn"}}]}}]}}"#;
const MP1_OGRE_MARAUDER_TEXT: &str = "Whenever this creature attacks, it gains \"this creature can't be blocked\" until end of turn unless defending player sacrifices a creature of their choice.";
const MP1_CURSE_OF_CHAOS: &str = r#"{"Triggered":{"when":{"PlayerAttacks":{"at":"AttachedPlayer"}},"effects":[{"May":{"who":"Triggering","effects":[{"Discard":{"who":"Triggering"}}]}},{"If":{"condition":"Performed","then":[{"Draw":{"who":"Triggering"}}]}}]}}"#;
const MP1_CURSE_OF_CHAOS_TEXT: &str = "Whenever a player attacks enchanted player with one or more creatures, that attacking player may discard a card. If the player does, they draw a card.";

#[rstest]
#[case::blight_if_you_do(MP1_BOGGART_MISCHIEF, MP1_BOGGART_MISCHIEF_TEXT)]
#[case::blight_when_you_do(MP1_WARREN_TORCHMASTER, MP1_WARREN_TORCHMASTER_TEXT)]
#[case::blight_if_you_dont(MP1_GUTSPLITTER_GANG, MP1_GUTSPLITTER_GANG_TEXT)]
#[case::unless_you_sacrifice(MP1_APOCALYPSE_DEMON, MP1_APOCALYPSE_DEMON_TEXT)]
#[case::unless_that_player_pays(MP1_NETHER_VOID, MP1_NETHER_VOID_TEXT)]
#[case::any_opponent_three_steps(MP1_CLACKBRIDGE_TROLL, MP1_CLACKBRIDGE_TROLL_TEXT)]
#[case::any_player_this_creature(MP1_ARGOTHIAN_WURM, MP1_ARGOTHIAN_WURM_TEXT)]
#[case::that_player_may_pay(MP1_UNIFYING_THEORY, MP1_UNIFYING_THEORY_TEXT)]
#[case::pay_for_each(MP1_FETTERGEIST, MP1_FETTERGEIST_TEXT)]
#[case::pay_for_each_card_in_hand(MP1_MEGATHERIUM, MP1_MEGATHERIUM_TEXT)]
#[case::discard_your_hand(MP1_SMELLERBEE_REBEL_FIGHTER, MP1_SMELLERBEE_REBEL_FIGHTER_TEXT)]
#[case::search_two_kinds(MP1_SAZH_KATZROY, MP1_SAZH_KATZROY_TEXT)]
#[case::defending_player_may(MP1_SIBILANT_SPIRIT, MP1_SIBILANT_SPIRIT_TEXT)]
#[case::return_that_card(MP1_SIGIL_OF_THE_NEW_DAWN, MP1_SIGIL_OF_THE_NEW_DAWN_TEXT)]
#[case::if_you_dont_joined(MP1_KNIGHT_OF_THE_MISTS, MP1_KNIGHT_OF_THE_MISTS_TEXT)]
#[case::defending_player_may_have_you(MP1_SHAKEDOWN_HEAVY, MP1_SHAKEDOWN_HEAVY_TEXT)]
#[case::that_player_may_put(MP1_CHEERING_CROWD, MP1_CHEERING_CROWD_TEXT)]
#[case::unless_defending_player_sacrifices(MP1_OGRE_MARAUDER, MP1_OGRE_MARAUDER_TEXT)]
#[case::that_attacking_player_may(MP1_CURSE_OF_CHAOS, MP1_CURSE_OF_CHAOS_TEXT)]
fn mp1_the_printed_wording_reads_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        mp1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::steps_when_unpaid(&MP1_BOGGART_MISCHIEF.replace(r#""paid""#, r#""unpaid""#), MP1_BOGGART_MISCHIEF_TEXT)]
#[case::steps_when_paid(&MP1_GUTSPLITTER_GANG.replace(r#""unpaid""#, r#""paid""#), MP1_GUTSPLITTER_GANG_TEXT)]
#[case::you_pay(
    &MP1_NETHER_VOID.replace(r#""who":{"ControllerOf":"Triggering"},"#, ""),
    MP1_NETHER_VOID_TEXT
)]
#[case::any_player(&MP1_CLACKBRIDGE_TROLL.replace(r#""Opponents""#, r#""EachPlayer""#), MP1_CLACKBRIDGE_TROLL_TEXT)]
#[case::that_card(&MP1_ARGOTHIAN_WURM.replace(r#""what":"This""#, r#""what":"Triggering""#), MP1_ARGOTHIAN_WURM_TEXT)]
#[case::draw_unless_paid(&MP1_UNIFYING_THEORY.replace(r#""paid""#, r#""unpaid""#), MP1_UNIFYING_THEORY_TEXT)]
#[case::each_creature(&MP1_FETTERGEIST.replace(r#""Other","#, ""), MP1_FETTERGEIST_TEXT)]
#[case::each_card_in_graveyard(&MP1_MEGATHERIUM.replace(r#""Hand""#, r#""Graveyard""#), MP1_MEGATHERIUM_TEXT)]
#[case::discard_a_card(
    &MP1_SMELLERBEE_REBEL_FIGHTER.replace(r#"{"count":{"Count":[{"In":"Hand"},{"OwnedBy":"You"}]}}"#, "{}"),
    MP1_SMELLERBEE_REBEL_FIGHTER_TEXT
)]
#[case::snow_land(&MP1_SAZH_KATZROY.replace(r#""Basic""#, r#""Snow""#), MP1_SAZH_KATZROY_TEXT)]
#[case::you_may_have(
    &MP1_SIBILANT_SPIRIT.replace(r#""who":"Defending","effects""#, r#""effects""#),
    MP1_SIBILANT_SPIRIT_TEXT
)]
#[case::return_this(&MP1_SIGIL_OF_THE_NEW_DAWN.replace(r#""what":"Triggering""#, r#""what":"This""#), MP1_SIGIL_OF_THE_NEW_DAWN_TEXT)]
#[case::regenerated(&MP1_KNIGHT_OF_THE_MISTS.replace(r#","regenerate":false"#, ""), MP1_KNIGHT_OF_THE_MISTS_TEXT)]
#[case::reflexive_as_if_you_do(
    &MP1_WARREN_TORCHMASTER.replace(r#""paid""#, r#""unpaid""#),
    MP1_WARREN_TORCHMASTER_TEXT
)]
#[case::they_draw(&MP1_SHAKEDOWN_HEAVY.replace(r#"{"Draw":{}}"#, r#"{"Draw":{"who":"Defending"}}"#), MP1_SHAKEDOWN_HEAVY_TEXT)]
#[case::that_player_draws(
    &MP1_CHEERING_CROWD.replace(r#"{"PutCounters":{"on":"This","counter":"+1/+1"}}"#, r#"{"Draw":{}}"#),
    "At the beginning of each player's first main phase, that player may draw a card. If they do, they add {C} for each counter on it."
)]
#[case::you_sacrifice(&MP1_OGRE_MARAUDER.replace(r#""who":"Defending","#, ""), MP1_OGRE_MARAUDER_TEXT)]
#[case::you_may_have_them_discard(&MP1_CURSE_OF_CHAOS.replace(r#"{"May":{"who":"Triggering","#, r#"{"May":{"#), MP1_CURSE_OF_CHAOS_TEXT)]
fn mp1_other_rules_never_read_back(#[case] json: &str, #[case] clause: &str) {
    assert!(
        !mp1_written(json, clause),
        "{clause}\n{:#?}",
        written_variants(&ability(json))
    );
}
