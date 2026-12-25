//! Goal: wordings several cards share (cards exiled by the same permanent, targets another player chooses, counts of what a step
//! did) are refused with another player, zone, number, time or order in the clause or in the data, and with one word less.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::shares_a_type_with_the_held(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield"}},"effects":[{"Seek":{"who":{"OwnerOf":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}},"filter":[{"SharesType":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}}]}}]}}"#,
    "When this creature leaves the battlefield, the exiled card's owner seeks a card that shares a card type with the exiled card.",
    &[
        ("card type", "color"),
        ("the exiled card's owner seeks", "you seek"),
        ("shares a card type with the exiled card", "has the same name as the exiled card"),
        ("shares", "doesn't share"),
    ],
    &[
        (r#""SharesType""#, r#""SharesName""#),
        (r#""SharesType""#, r#""SharesColor""#),
    ],
)]
#[case::to_the_most_life(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"if":{"Compare":{"left":{"Players":"MostLife"},"op":"Eq","right":1}},"effects":[{"Continuous":{"affected":"This","mods":[{"SetController":"MostLife"}],"duration":"Forever"}}]}}"#,
    "At the beginning of your upkeep, if a player has more life than each other player, the player with the most life gains control of this creature.",
    &[
        ("the most life", "the least life"),
        ("gains control of", "sacrifices"),
        ("your upkeep", "your end step"),
        (" if a player has more life than each other player,", ""),
    ],
    &[
        (r#""SetController":"MostLife""#, r#""SetController":"Opponents""#),
        (r#""right":1"#, r#""right":2"#),
    ],
)]
#[case::from_the_opening_hand(
    r#"{"OpeningReveal":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Scry":{"count":3}}]}}"#,
    "You may reveal this card from your opening hand. If you do, scry 3 at the beginning of your first upkeep.",
    &[
        ("scry 3", "scry 2"),
        ("first upkeep", "first main phase"),
        ("You may reveal", "Reveal"),
        ("your first", "each"),
        ("opening hand", "hand"),
    ],
    &[
        (r#""Upkeep""#, r#""Main1""#),
        (r#""count":3"#, r#""count":4"#),
    ],
)]
#[case::the_hand_face_down(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"Opponents"}},"effects":[{"ExileHidden":{"what":{"Each":[{"OwnedBy":"You"},{"In":"Hand"}]},"sealed":true,"as":"exiled"}}]}}"#,
    "At the beginning of each opponent's upkeep, exile all cards from your hand face down.",
    &[
        (" face down", ""),
        ("your hand", "your graveyard"),
        ("all cards", "a card"),
        ("exile all", "discard all"),
    ],
    &[
        (r#""sealed":true,"#, ""),
        (r#""In":"Hand""#, r#""In":"Graveyard""#),
        (r#""OwnedBy":"You""#, r#""OwnedBy":"Opponents""#),
    ],
)]
#[case::cast_only_in_a_step(
    r#"{"CastOnly":{"condition":{"Step":"DeclareAttackers"}}}"#,
    "Cast this spell only during the declare attackers step.",
    &[
        ("attackers", "blockers"),
        ("Cast", "Copy"),
        ("only ", ""),
    ],
    &[
        (r#""DeclareAttackers""#, r#""DeclareBlockers""#),
        (r#""DeclareAttackers""#, r#""Upkeep""#),
    ],
)]
#[case::asks_for_a_number(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"Choose":{"Number":{"min":0,"max":1000000}}}}}"#,
    "As this creature enters, choose a number.",
    &[
        ("a number", "a number between 1 and 10"),
        ("a number", "a color"),
        ("enters", "dies"),
    ],
    &[
        (r#""max":1000000"#, r#""max":10"#),
        (r#""min":0"#, r#""min":1"#),
    ],
)]
#[case::a_number_between(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"Choose":{"Number":{"min":1,"max":10}}}}}"#,
    "As this creature enters, choose a number between 1 and 10.",
    &[
        (" between 1 and 10", ""),
        ("10", "9"),
        ("1 and", "2 and"),
    ],
    &[
        (r#""min":1"#, r#""min":0"#),
        (r#""max":10"#, r#""max":11"#),
    ],
)]
#[case::a_copy_of_the_held(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap"],"effects":[{"RepeatEach":{"over":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"as":"card","effects":[{"CopyCard":{"what":{"Bound":"card"},"as":"copy2"}},{"CastFromZone":{"what":{"Bound":"copy2"},"free":true}}]}}]}}"#,
    "{2}, {T}: You may copy the exiled card. If you do, you may cast the copy without paying its mana cost.",
    &[
        ("You may copy", "Copy"),
        (" without paying its mana cost", ""),
        ("the copy without", "the exiled card without"),
        ("you may cast the copy", "you cast the copy"),
    ],
    &[
        (r#","free":true"#, ""),
        (r#"{"CopyCard":{"what":{"Bound":"card"},"as":"copy2"}},"#, ""),
    ],
)]
#[case::two_kept_when_kicked(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":{"Count":[{"Type":"Land"},{"ControlledBy":"You"}]},"as":"top"}},{"Choose":{"from":{"Bound":"top"},"count":{"min":{"When":{"condition":"Kicked","then":2,"otherwise":1}},"max":{"When":{"condition":"Kicked","then":2,"otherwise":1}}},"as":"kept2","rest_as":"rest3"}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest3"},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "Look at the top X cards of your library, where X is the number of lands you control. Put one of those cards into your hand. If this spell was kicked, put two of those cards into your hand instead. Put the rest on the bottom of your library in a random order.",
    &[
        ("two of those", "each of those"),
        ("was kicked", "wasn't kicked"),
        ("a random order", "any order"),
        ("one of those", "two of those"),
        ("lands", "creatures"),
    ],
    &[
        (r#""condition":"Kicked""#, r#""condition":{"Not":"Kicked"}"#),
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
    ],
)]
#[case::each_of_its_color(
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"DealDamage":{"to":{"Each":[{"AnyOf":[{"Is":{"Target":0}},{"SharesColor":{"Target":0}}]},{"Type":"Creature"}]},"amount":1}}]}}"#,
    "{T}: This creature deals 1 damage to target creature and each other creature that shares a color with it.",
    &[
        (" and each other creature that shares a color with it", ""),
        ("shares a color", "shares a creature type"),
        ("1 damage", "2 damage"),
        ("each other creature", "each other permanent"),
        ("target creature and", "target creature you control and"),
    ],
    &[
        (r#""SharesColor":{"Target":0}"#, r#""SharesSubtype":{"Target":0}"#),
        (r#""SharesColor":{"Target":0}"#, r#""SharesColor":"This""#),
        (r#",{"Type":"Creature"}]},"amount""#, r#"]},"amount""#),
    ],
)]
#[case::what_is_devoured(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"Devour":{"counters":2,"of":[{"AnyOf":[{"Type":"Creature"},{"Type":"Planeswalker"}]}]}}}}"#,
    "As this creature enters, you may sacrifice any number of creatures and/or planeswalkers. If you do, it enters with twice that many +1/+1 counters on it.",
    &[
        ("twice that many", "that many"),
        ("creatures and/or planeswalkers", "creatures"),
        ("any number of", "two"),
        ("+1/+1", "-1/-1"),
        ("you may sacrifice", "an opponent sacrifices"),
    ],
    &[
        (r#""counters":2"#, r#""counters":1"#),
        (r#"{"Type":"Planeswalker"}"#, r#"{"Type":"Artifact"}"#),
    ],
)]
#[case::a_number_of_cards(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Manifest":{"count":{"AnyCounters":"This"}}}]}}"#,
    "When this creature dies, manifest a number of cards from the top of your library equal to the number of counters on it.",
    &[
        ("the top", "the bottom"),
        ("your library", "your graveyard"),
        ("number of counters on it", "number of +1/+1 counters on it"),
        ("manifest", "mill"),
        ("dies", "enters"),
    ],
    &[
        (r#"{"AnyCounters":"This"}"#, r#"{"AnyCounters":{"Each":[{"Type":"Creature"}]}}"#),
        (r#"{"AnyCounters":"This"}"#, r#"{"Stat":{"of":"This","stat":"Power"}}"#),
    ],
)]
#[case::becomes_gets_and_gains(
    r#"{"Activated":{"cost":"{W}{U}{B}{R}{G}","effects":[{"Continuous":{"affected":"This","mods":[{"SetCreatureTypes":["Dragon"]},{"AddKeyword":"Flying"},{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}},{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":5,"toughness":3}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{W}{U}{B}{R}{G}: Until end of turn, this creature becomes a Dragon, gets +5/+3, and gains flying and trample.",
    &[
        ("a Dragon", "an Angel"),
        ("+5/+3", "+3/+5"),
        (" and trample", ""),
        ("Until end of turn, t", "T"),
        ("trample", "haste"),
    ],
    &[
        (r#""power":5"#, r#""power":4"#),
        (r#"{"AddKeyword":"Trample"}"#, r#"{"AddKeyword":"Haste"}"#),
        (r#""duration":"UntilEndOfTurn""#, r#""duration":"Forever""#),
    ],
)]
#[case::the_host_is_paid(
    r#"{"Activated":{"cost":[{"Sacrifice":{"filter":[{"Is":"Attached"},{"Type":"Creature"}]}}],"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Sacrifice enchanted creature: Creatures you control get +2/+0 until end of turn.",
    &[
        ("Sacrifice enchanted creature", "Sacrifice a creature"),
        ("Sacrifice", "Tap"),
        ("enchanted creature", "this Aura"),
        ("you control", "your opponents control"),
    ],
    &[
        (r#"{"Is":"Attached"}"#, r#"{"Is":"This"}"#),
        (r#""Sacrifice""#, r#""TapPermanents""#),
    ],
)]
#[case::in_your_turn_if(
    r#"{"Rule":{"rule":{"MayCast":{"what":[{"ExiledWith":"This"}],"from":"Exile","play":true}},"condition":{"All":[{"Compare":{"left":{"Tallied":{"who":"Opponents","what":"LifeLost"}},"op":"Ge","right":1}},"YourTurn"]}}}"#,
    "During your turn, if an opponent lost life this turn, you may play lands and cast spells from among cards exiled with this enchantment.",
    &[
        ("During your turn, i", "I"),
        ("an opponent", "you"),
        (" if an opponent lost life this turn,", ""),
        ("lands and cast", "lands or cast"),
        ("lost life", "gained life"),
    ],
    &[
        (r#","YourTurn""#, r#","InCombat""#),
        (r#""Opponents""#, r#""You""#),
        (r#""YourTurn"]"#, "]"),
    ],
)]
#[case::while_each_is_not(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Not":"Attacking"},"Untapped",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":0,"toughness":2}}]}}"#,
    "Each untapped creature you control gets +0/+2 as long as it's not attacking.",
    &[
        ("not attacking", "attacking"),
        (" as long as it's not attacking", ""),
        ("untapped creature", "creature"),
        ("+0/+2", "+2/+0"),
        ("it's not attacking", "it's not blocking"),
    ],
    &[
        (r#"{"Not":"Attacking"}"#, r#""Attacking""#),
        (r#""Untapped""#, r#""Tapped""#),
    ],
)]
#[case::a_named_equipment(
    r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":0,"toughness":2}},{"AddKeyword":"Deathtouch"}],"condition":{"Compare":{"left":{"Count":[{"Subtype":"Equipment"},{"AttachedTo":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"Named":"Bride's Gown"}]},"op":"Ge","right":1}}}}"#,
    "Equipped creature gets +0/+2 and has deathtouch as long as an Equipment named Bride's Gown is attached to a creature you control.",
    &[
        ("Bride's Gown", "Groom's Finery"),
        ("a creature you control", "this creature"),
        (" as long as an Equipment named Bride's Gown is attached to a creature you control", ""),
        ("you control", "an opponent controls"),
        ("+0/+2", "+2/+0"),
    ],
    &[
        (r#"{"Named":"Bride's Gown"}"#, r#"{"Named":"Batterskull"}"#),
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
    ],
)]
#[case::one_of_each_kind(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"In":"Hand"},{"OwnedBy":"You"}]},"count":{"min":0,"max":1},"as":"picked"}},{"Choose":{"from":{"Each":[{"Type":"Land"},{"In":"Hand"},{"OwnedBy":"You"},{"Not":{"Is":{"Bound":"picked"}}}]},"count":{"min":0,"max":1},"as":"picked2"}},{"Move":{"what":{"Each":[{"AnyOf":[{"Is":{"Bound":"picked"}},{"Is":{"Bound":"picked2"}}]},{"In":"Hand"}]},"to":{"Battlefield":{}}}}]}}"#,
    "Whenever this creature deals combat damage to a player, you may put a creature card and/or a land card from your hand onto the battlefield.",
    &[
        ("creature card and/or a land card", "creature card or a land card"),
        ("a land card", "an artifact card"),
        ("your hand", "your graveyard"),
        ("you may put", "put"),
        ("onto the battlefield", "onto the battlefield tapped"),
    ],
    &[
        (r#"{"Type":"Land"}"#, r#"{"Type":"Artifact"}"#),
        (r#""min":0,"max":1"#, r#""min":1,"max":1"#),
        (r#"{"Battlefield":{}}"#, r#"{"Battlefield":{"tapped":true}}"#),
    ],
)]
#[case::mana_the_land_made(
    r#"{"Triggered":{"when":{"TappedForMana":{"what":[{"Supertype":"Snow"},{"Type":"Land"}]}},"effects":[{"AddMana":{"who":"Triggering","mana":"OfTapped"}},{"Continuous":{"affected":"Triggering","mods":["DoesntUntap"],"duration":"NextUntapStep"}}]}}"#,
    "Whenever a player taps a snow land for mana, that player adds one mana of any type that land produced. That land doesn't untap during its controller's next untap step.",
    &[
        ("that player adds", "you add"),
        ("one mana", "two mana"),
        ("any type that land produced", "any color"),
        ("snow land", "land"),
        ("next untap step", "untap step"),
    ],
    &[
        (r#""mana":"OfTapped""#, r#""mana":{"AnyColor":1}"#),
        (r#""who":"Triggering""#, r#""who":"You""#),
        (r#"{"Supertype":"Snow"},"#, ""),
    ],
)]
#[case::a_hurt_creature(
    r#"{"Activated":{"cost":[{"Mana":"{1}{R}"},"Tap",{"Discard":{}}],"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":3}},{"If":{"condition":{"CountOf":{"subject":{"Target":0},"selector":[{"Type":"Creature"},{"DamagedBy":"This"}],"op":"Ge","right":1}},"then":[{"Rule":{"rule":{"CantBeRegenerated":{"Target":0}},"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "{1}{R}, {T}, Discard a card: This creature deals 3 damage to any target. A creature dealt damage this way can't be regenerated this turn.",
    &[
        ("can't be regenerated", "can't block"),
        (" this turn", ""),
        ("A creature dealt damage this way", "Each creature"),
        ("3 damage", "2 damage"),
        ("dealt damage this way", "destroyed this way"),
    ],
    &[
        (r#""Ge","right":1"#, r#""Eq","right":0"#),
        (r#"{"DamagedBy":"This"}"#, r#"{"DamagedBy":"Attached"}"#),
        (r#""duration":"UntilEndOfTurn""#, r#""duration":"Forever""#),
    ],
)]
#[case::destroyed_for_good(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Pay":{"who":{"ControllerOf":{"Target":0}},"cost":[{"PayLife":1}],"times":{"Stat":{"of":{"Target":0},"stat":"Toughness"}},"unpaid":[{"Destroy":{"what":{"Target":0},"regenerate":false}}]}}]}}"#,
    "Destroy target creature unless its controller pays life equal to its toughness. A creature destroyed this way can't be regenerated.",
    &[
        (" A creature destroyed this way can't be regenerated.", ""),
        ("toughness", "power"),
        ("its controller pays", "you pay"),
        ("Destroy", "Exile"),
        ("can't be", "can be"),
    ],
    &[
        (r#","regenerate":false"#, ""),
        (r#""Toughness""#, r#""Power""#),
        (r#"{"ControllerOf":{"Target":0}}"#, r#""You""#),
    ],
)]
#[case::on_or_off(
    r#"{"Activated":{"cost":"{1}{B}{G}","effects":[{"OneOf":{"options":[[{"PutCounters":{"on":"This","counter":{"Other":"plague"}}}],[{"RemoveCounters":{"from":"This","counter":{"Other":"plague"}}}]]}}]}}"#,
    "{1}{B}{G}: Put a plague counter on this artifact or remove a plague counter from it.",
    &[
        (" or remove a plague counter from it", ""),
        ("Put a plague", "Put a charge"),
        ("or remove a", "and remove a"),
        ("remove a plague counter", "remove all plague counters"),
    ],
    &[
        (r#""RemoveCounters":{"from":"This""#, r#""RemoveCounters":{"from":"Attached""#),
        (r#""PutCounters":{"on":"This","counter":{"Other":"plague"}}"#, r#""PutCounters":{"on":"This","counter":{"Other":"plague"},"count":2}"#),
    ],
)]
#[case::the_revealed_not_cast(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"RevealUntil":{"filter":[{"Not":{"Type":"Land"}},{"Compare":{"stat":"ManaValue","op":"Le","to":3}}],"as":"found","revealed_as":"revealed"}},{"CastFromZone":{"what":{"Bound":"found"},"free":true}},{"Move":{"what":{"Bound":"revealed"},"to":{"Library":{"place":"Bottom","order":"Random"}}}}]}}"#,
    "When this creature dies, reveal cards from the top of your library until you reveal a nonland card with mana value 3 or less. You may cast that card without paying its mana cost. Put all revealed cards not cast this way on the bottom of your library in a random order.",
    &[
        ("a random order", "any order"),
        ("the bottom", "the top"),
        ("not cast this way", "cast this way"),
        ("3 or less", "3 or greater"),
        ("Put all revealed cards not cast this way on the bottom of your library in a random order.", ""),
    ],
    &[
        (r#""order":"Random""#, r#""order":"Chosen""#),
        (r#""what":{"Bound":"revealed"}"#, r#""what":{"Bound":"found"}"#),
    ],
)]
#[case::its_controllers_color(
    r#"{"Activated":{"cost":[{"Mana":"{2}{W}{W}"},"Untap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"ChooseValue":{"who":{"ControllerOf":{"Target":0}},"kind":"Color","as":"color"}},{"Continuous":{"affected":{"Target":0},"mods":[{"AddKeyword":{"Protection":[{"ChosenAs":"color"}]}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{2}{W}{W}, {Q}: Target creature gains protection from the color of its controller's choice until end of turn.",
    &[
        ("its controller's choice", "your choice"),
        ("the color", "the card type"),
        (" until end of turn", ""),
        ("protection", "hexproof"),
    ],
    &[
        (r#""who":{"ControllerOf":{"Target":0}},"#, ""),
        (r#""UntilEndOfTurn""#, r#""Forever""#),
        (r#""Protection""#, r#""HexproofFrom""#),
    ],
)]
#[case::a_target_an_opponent_picks(
    r#"{"Activated":{"cost":["Tap",{"Mana":"{3}"}],"targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}},{"what":{"R112OpponentChooses":{"Object":[{"Type":"Creature"},{"ControlledBy":"Chooser"}]}}}],"effects":[{"Tap":{"what":{"Target":0}}},{"Tap":{"what":{"Target":1}}},{"Fight":{"what":{"Target":0},"with":{"Target":1}}}]}}"#,
    "{3}, {T}: Tap target creature you control and target creature of an opponent's choice they control. Those creatures fight each other.",
    &[
        (" of an opponent's choice they control", ""),
        ("an opponent's choice they control", "an opponent's choice"),
        ("target creature you control and", "target creature and"),
        ("an opponent's choice", "your choice"),
    ],
    &[
        (r#"{"ControlledBy":"Chooser"}"#, r#"{"ControlledBy":"Opponents"}"#),
        (r#""Fight":{"what":{"Target":0},"with":{"Target":1}}"#, r#""Fight":{"what":{"Target":0},"with":"This"}"#),
    ],
)]
#[case::all_kept_if_seven(
    r#"{"Spell":{"effects":[{"LookAtTop":{"count":3,"as":"top"}},{"Choose":{"from":{"Bound":"top"},"count":{"min":{"When":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Lesson"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":3}},"then":3,"otherwise":1}},"max":{"When":{"condition":{"Compare":{"left":{"Count":[{"Subtype":"Lesson"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"op":"Ge","right":3}},"then":3,"otherwise":1}}},"as":"kept2","rest_as":"rest3"}},{"Move":{"what":{"Bound":"kept2"},"to":"Hand"}},{"Move":{"what":{"Bound":"rest3"},"to":{"Library":{"place":"Bottom","order":"Chosen"}}}}]}}"#,
    "Look at the top three cards of your library. Put one of those cards into your hand and the rest on the bottom of your library in any order. Put each of those cards into your hand instead if there are three or more Lesson cards in your graveyard.",
    &[
        ("each of those", "two of those"),
        ("three or more", "four or more"),
        ("in any order", "in a random order"),
        ("your graveyard", "a graveyard"),
        (" instead", ""),
    ],
    &[
        (r#""then":3,"otherwise":1}},"max""#, r#""then":2,"otherwise":1}},"max""#),
        (r#""place":"Bottom""#, r#""place":"Top""#),
        (r#""order":"Chosen""#, r#""order":"Random""#),
    ],
)]
#[case::mana_in_common(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":{"MostCommon":{"of":[{"Type":"Creature"},{"ControlledBy":"You"}],"stat":"CreatureType"}}}}}]}}"#,
    "{T}: Add X mana of any one color, where X is the greatest number of creatures you control that have a creature type in common.",
    &[
        ("any one color", "any combination of colors"),
        ("greatest number of creatures", "number of creatures"),
        ("creature type", "color"),
        ("you control", "your opponents control"),
    ],
    &[
        (r#""CreatureType""#, r#""Color""#),
        (r#""You""#, r#""Opponents""#),
    ],
)]
#[case::a_token_named(
    r#"{"Activated":{"cost":[{"Mana":"{U}"},"Tap",{"Discard":{}}],"effects":[{"CreateToken":{"token":{"Custom":{"name":"Cloud Sprite","colors":["Blue"],"types":["Creature"],"subtypes":["Faerie"],"power":1,"toughness":1,"abilities":[{"Keyword":"Flying"},{"Static":{"affected":"This","mods":[{"CanBlockOnly":[{"Type":"Creature"},{"HasKeyword":"Flying"}]}]}}]}}}}]}}"#,
    r#"{U}, {T}, Discard a card: Create a 1/1 blue Faerie creature token named Cloud Sprite. It has flying and "This token can block only creatures with flying.""#,
    &[
        ("Cloud Sprite", "Cloud Pirate"),
        ("It has flying and", "It has"),
        ("1/1", "1/2"),
        ("It has", "You have"),
        ("block only", "be blocked only by"),
    ],
    &[
        (r#"{"Keyword":"Flying"},"#, ""),
        (r#""Cloud Sprite""#, r#""Cloud Spirit""#),
        (r#"{"HasKeyword":"Flying"}"#, r#"{"HasKeyword":"Reach"}"#),
    ],
)]
#[case::the_token_ends(
    r#"{"Activated":{"cost":[{"Mana":"{R}"},"Tap",{"Discard":{}}],"effects":[{"CreateToken":{"token":{"Custom":{"name":"Spark Elemental","colors":["Red"],"types":["Creature"],"subtypes":["Elemental"],"power":3,"toughness":1,"abilities":[{"Keyword":"Trample"},{"Keyword":"Haste"},{"Triggered":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Sacrifice":{"filter":["This"]}}]}}]}}}}]}}"#,
    r#"{R}, {T}, Discard a card: Create a 3/1 red Elemental creature token named Spark Elemental. It has trample, haste, and "At the beginning of the end step, sacrifice this token.""#,
    &[
        ("trample, haste, and", "trample and"),
        ("the end step", "your end step"),
        ("sacrifice this token", "exile this token"),
        ("haste", "vigilance"),
    ],
    &[
        (r#"{"Keyword":"Haste"},"#, ""),
        (r#""step":"End""#, r#""step":"Upkeep""#),
        (r#""power":3"#, r#""power":2"#),
    ],
)]
#[case::next_spell_for_less(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"Let":{"as":"wizards","amount":{"Count":[{"Subtype":"Wizard"},{"ControlledBy":"You"}]}}},{"Rule":{"rule":{"NextSpell":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"benefit":{"Cost":{"change":"Reduce","mana":"{1}","per":{"Bound":"wizards"}}}}},"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: The next instant or sorcery spell you cast this turn costs {X} less to cast, where X is the number of Wizards you control as this ability resolves.",
    &[
        ("The next instant", "Each instant"),
        ("less to cast", "more to cast"),
        (" as this ability resolves", ""),
        ("Wizards", "creatures"),
        ("instant or sorcery spell", "instant spell"),
    ],
    &[
        (r#""Reduce""#, r#""Increase""#),
        (r#""UntilEndOfTurn""#, r#""UntilYourNextTurn""#),
        (r#",{"Type":"Sorcery"}"#, ""),
        (r#""mana":"{1}""#, r#""mana":"{2}""#),
    ],
)]
#[case::on_a_creature(
    r#"{"Rule":{"rule":{"MayCast":{"what":["TopOfLibrary"],"from":"Library","play":true}},"condition":{"Compare":{"left":{"Count":["This",{"AttachedTo":{"Each":[{"Type":"Creature"}]}}]},"op":"Ge","right":1}}}}"#,
    "As long as this Equipment is attached to a creature, you may play lands and cast spells from the top of your library.",
    &[
        ("a creature", "a permanent"),
        ("As long as this Equipment is attached to a creature, you", "You"),
        ("play lands and ", ""),
        ("the top of your library", "your graveyard"),
    ],
    &[
        (r#""Ge","right":1"#, r#""Ge","right":2"#),
        (r#"{"Type":"Creature"}"#, r#"{"Type":"Land"}"#),
        (r#","play":true"#, ""),
    ],
)]
#[case::the_chosen_name(
    r#"{"Activated":{"cost":[{"Mana":"{3}"},"Tap"],"targets":[{"what":"Player"}],"effects":[{"ChooseValue":{"who":{"Target":0},"kind":{"CardName":[]},"as":"name"}},{"LookAtTop":{"who":{"Target":0},"as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"If":{"condition":{"Matches":{"subject":{"Bound":"top"},"selector":[{"ChosenAs":"name"}]}},"then":[{"Move":{"what":{"Bound":"top"},"to":"Hand"}}],"otherwise":[{"Move":{"what":{"Bound":"top"},"to":"Graveyard"}},{"DealDamage":{"to":{"Target":0},"amount":2}}]}}]}}"#,
    "{3}, {T}: Target player chooses a card name, then reveals the top card of their library. If that card has the chosen name, that player puts it into their hand. Otherwise, they put it into their graveyard and this artifact deals 2 damage to them.",
    &[
        ("has the chosen name", "doesn't have the chosen name"),
        ("into their hand", "onto the battlefield"),
        ("Otherwise, they", "They"),
        ("2 damage", "3 damage"),
        ("chooses a card name", "chooses a color"),
    ],
    &[
        (r#""to":"Hand""#, r#""to":"Exile""#),
        (r#""amount":2"#, r#""amount":1"#),
        (r#"[{"ChosenAs":"name"}]"#, r#"[{"Type":"Land"}]"#),
    ],
)]
#[case::unless_or_else(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"Discard":{}}],"unpaid":[{"Sacrifice":{"filter":["This"]}},{"Draw":{}}]}}]}}"#,
    "At the beginning of your upkeep, you may discard a card. If you don't, sacrifice this creature and draw a card.",
    &[
        ("If you don't", "If you do"),
        ("and draw a card", ""),
        ("your upkeep", "your draw step"),
        ("discard a card", "discard two cards"),
    ],
    &[
        (r#""unpaid""#, r#""paid""#),
        (r#",{"Draw":{}}"#, ""),
        (r#""Discard":{}"#, r#""Discard":{"count":2}"#),
    ],
)]
#[case::more_life(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"targets":[{"what":{"ChosenBy":{"who":"TriggeringPlayer","what":{"PlayerAmong":{"PlayersWhere":{"who":{"OpponentsOf":"TriggeringPlayer"},"test":{"Compare":{"left":{"Life":"You"},"op":"Gt","right":{"Life":"TriggeringPlayer"}}}}}}}}}],"effects":[{"May":{"who":"TriggeringPlayer","effects":[{"DealDamage":{"to":{"Target":0},"amount":1}}]}}]}}"#,
    "At the beginning of each player's upkeep, that player chooses target player who has more life than they do and is their opponent. The first player may have this enchantment deal 1 damage to the second player.",
    &[
        ("more life", "less life"),
        (" and is their opponent", ""),
        ("The first player", "The second player"),
        ("to the second player", "to the first player"),
        ("each player's upkeep", "your upkeep"),
        ("may have", "has"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Lt""#),
        (r#""op":"Gt""#, r#""op":"Ge""#),
        (r#"{"OpponentsOf":"TriggeringPlayer"}"#, r#""EachPlayer""#),
        (r#""to":{"Target":0}"#, r#""to":"TriggeringPlayer""#),
    ],
)]
#[case::back_to_hands(
    r#"{"Spell":{"effects":[{"Move":{"what":{"Each":[{"Type":"Creature"},{"Compare":{"stat":"Toughness","op":"Le","to":{"Count":[{"Subtype":"Island"},{"ControlledBy":"You"}]}}}]},"to":"Hand"}}]}}"#,
    "Return to their owners' hands all creatures with toughness less than or equal to the number of Islands you control.",
    &[
        ("all creatures", "all permanents"),
        ("owners' hands", "owners' libraries"),
        ("less than", "greater than"),
        ("Islands", "Forests"),
        ("you control", "your opponents control"),
    ],
    &[
        (r#""to":"Hand""#, r#""to":"Graveyard""#),
        (r#""op":"Le""#, r#""op":"Lt""#),
        (r#""Toughness""#, r#""Power""#),
    ],
)]
#[case::the_top_creature(
    r#"{"Spell":{"effects":[{"Move":{"what":{"Each":[{"Type":"Creature"},"TopCreatureOfGraveyard",{"OwnedBy":"You"},{"In":"Graveyard"}]},"to":{"Battlefield":{}},"as":"moved2"}},{"Continuous":{"affected":{"Bound":"moved2"},"mods":[{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}},{"DelayedTrigger":{"when":{"StepBegins":{"step":"End"}},"effects":[{"Exile":{"what":{"Bound":"moved2"}}}]}}]}}"#,
    "Return the top creature card of your graveyard to the battlefield. That creature gains haste until end of turn. Exile it at the beginning of the next end step.",
    &[
        ("the top creature card of", "a creature card from"),
        ("your graveyard", "your library"),
        ("to the battlefield", "to your hand"),
        (" Exile it at the beginning of the next end step.", ""),
        ("haste", "trample"),
    ],
    &[
        (r#""TopCreatureOfGraveyard","#, ""),
        (r#""step":"End""#, r#""step":"Upkeep""#),
        (r#""Haste""#, r#""Flying""#),
        (r#"{"Battlefield":{}}"#, r#"{"Battlefield":{"tapped":true}}"#),
    ],
)]
#[case::as_many_as_discarded(
    r#"{"Triggered":{"when":{"Chapter":{"number":2}},"effects":[{"Discard":{"count":2,"optional":true,"as":"discarded"}},{"Draw":{"count":{"Bound":"discarded~moved"}}}]}}"#,
    "II — You may discard up to two cards. If you do, draw that many cards.",
    &[
        ("that many cards", "two cards"),
        ("up to two", "up to three"),
        ("If you do", "If you don't"),
    ],
    &[
        (r#""count":2"#, r#""count":3"#),
        (r#""discarded~moved""#, r#""discarded""#),
        (r#""optional":true,"#, ""),
    ],
)]
#[case::first_main_phase(
    r#"{"OpeningReveal":{"when":{"StepBegins":{"step":"Main1","whose":"You"}},"effects":[{"AddMana":{"mana":{"Fixed":["Green"]}}}]}}"#,
    "You may reveal this card from your opening hand. If you do, at the beginning of your first main phase of the game, add {G}.",
    &[
        ("first main phase of the game", "first main phase each turn"),
        ("first main phase", "first upkeep"),
        ("add {G}", "add {R}"),
        ("You may reveal", "Reveal"),
    ],
    &[
        (r#""Main1""#, r#""Main2""#),
        (r#""Green""#, r#""Red""#),
        (r#""whose":"You""#, r#""whose":"Opponents""#),
    ],
)]
#[case::you_may_instead(
    r#"{"Spell":{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"If":{"condition":{"Matches":{"subject":{"Target":0},"selector":[{"Type":"Creature"},"Attacking"]}},"then":[{"Either":{"first":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Top"}}}}],"second":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}],"otherwise":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}]}}"#,
    "Return target creature to its owner's hand. If that creature is attacking, you may put it on top of its owner's library instead.",
    &[
        ("you may put", "put"),
        ("is attacking", "is blocking"),
        ("on top of", "on the bottom of"),
        ("to its owner's hand", "to the battlefield"),
        (" instead", ""),
    ],
    &[
        (r#""place":"Top""#, r#""place":"Bottom""#),
        (r#"{"Either":{"first":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Top"}}}}],"second":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#, r#"{"May":{"effects":[{"Move":{"what":{"Target":0},"to":{"Library":{"place":"Top"}}}}]}}"#),
        (r#""Attacking""#, r#""Blocking""#),
    ],
)]
fn near_misses_are_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
