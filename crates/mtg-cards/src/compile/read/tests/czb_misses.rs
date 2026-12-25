//! Goal: bans, costs, amounts and conditions said by the `czb` writers are refused with another player, zone, number, time or
//! order in the clause or in the data, and with one word less.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::life_total(
    r#"{"Rule":{"rule":{"LifeTotalCantChange":"You"}}}"#,
    "Your life total can't change.",
    &[
        ("Your", "Each player's"),
        ("can't", "can"),
        ("life total", "hand"),
    ],
    &[
        (r#""LifeTotalCantChange":"You""#, r#""LifeTotalCantChange":"EachPlayer""#),
    ],
)]
#[case::chosen_name(
    r#"{"Rule":{"rule":{"PlayersHave":{"who":"You","keyword":{"Protection":["ChosenName"]}}}}}"#,
    "You have protection from the chosen card name.",
    &[
        ("You have", "Each opponent has"),
        ("card name", "color"),
        ("protection", "hexproof"),
    ],
    &[
        (r#""ChosenName""#, r#""ChosenColor""#),
        (r#""who":"You""#, r#""who":"Opponents""#),
    ],
)]
#[case::all_able_to_block(
    r#"{"Rule":{"rule":{"MustBlockAttacker":{"who":{"Each":[{"Type":"Creature"},{"HasKeyword":"Flying"}]},"attacker":"This"}}}}"#,
    "All creatures with flying able to block this creature do so.",
    &[
        ("with flying ", ""),
        ("with flying", "with reach"),
        ("All", "Two"),
        (" do so", ""),
    ],
    &[
        (r#"{"HasKeyword":"Flying"}"#, r#"{"Not":{"HasKeyword":"Flying"}}"#),
        (r#""attacker":"This""#, r#""attacker":"Attached""#),
    ],
)]
#[case::no_other_auras(
    r#"{"Rule":{"rule":{"Cant":{"who":{"Each":[{"Type":"Land"},{"Is":"Attached"}]},"action":{"BeAttachedBy":[{"Subtype":"Aura"},"Other"]}}}}}"#,
    "Enchanted land can't be enchanted by other Auras.",
    &[
        ("other Auras", "Auras"),
        ("Auras", "Equipment"),
        ("Enchanted land", "Lands you control"),
        ("can't", "can"),
    ],
    &[
        (r#","Other""#, ""),
        (r#""Aura""#, r#""Equipment""#),
    ],
)]
#[case::no_attack_on_you(
    r#"{"Static":{"affected":"Attached","mods":[{"CantAttackYou":"Both"}]}}"#,
    "Equipped creature can't attack you or planeswalkers you control.",
    &[
        (" or planeswalkers you control", ""),
        ("attack you", "attack"),
        ("can't", "can"),
        ("Equipped creature", "This creature"),
    ],
    &[
        (r#""affected":"Attached""#, r#""affected":"This""#),
        (r#"{"CantAttackYou":"Both"}"#, r#""CantAttack""#),
    ],
)]
#[case::no_sacrifice(
    r#"{"Rule":{"rule":{"Cant":{"who":"Attached","action":"Sacrifice"}}}}"#,
    "Equipped creature can't be sacrificed.",
    &[
        ("sacrificed", "destroyed"),
        ("can't", "can"),
        ("Equipped", "Target"),
    ],
    &[
        (r#""who":"Attached""#, r#""who":"This""#),
    ],
)]
#[case::no_casting(
    r#"{"Rule":{"rule":{"Cant":{"who":"Opponents","action":{"Cast":{}}}},"condition":"YourTurn"}}"#,
    "During your turn, your opponents can't cast spells.",
    &[
        ("During your turn, ", ""),
        ("your opponents", "players"),
        ("cast spells", "cast creature spells"),
        ("your turn", "combat"),
    ],
    &[
        (r#""condition":"YourTurn""#, r#""condition":{"Not":"YourTurn"}"#),
        (r#""Opponents""#, r#""EachPlayer""#),
        (r#""Cast":{}"#, r#""Cast":{"filter":[{"Type":"Creature"}]}"#),
    ],
)]
#[case::no_activating(
    r#"{"Rule":{"rule":{"Cant":{"who":"Opponents","action":{"ActivateKind":{"kind":"Every","sources":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"},{"Type":"Enchantment"}]}]}}}},"condition":"YourTurn"}}"#,
    "During your turn, your opponents can't activate abilities of artifacts, creatures, or enchantments.",
    &[
        ("artifacts, creatures, or", "artifacts or"),
        ("your opponents", "players"),
        ("abilities", "loyalty abilities"),
        ("enchantments", "planeswalkers"),
    ],
    &[
        (r#"{"Type":"Creature"},"#, ""),
        (r#""kind":"Every""#, r#""kind":"NotMana""#),
    ],
)]
#[case::none_activated(
    r#"{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"ActivateKind":{"kind":"Every","sources":[{"Is":"Attached"}]}}}}}}"#,
    "Enchanted permanent's activated abilities can't be activated.",
    &[
        ("can't be activated", "can't be activated unless they're mana abilities"),
        ("activated abilities", "triggered abilities"),
        ("Enchanted permanent's", "This permanent's"),
    ],
    &[
        (r#""kind":"Every""#, r#""kind":"NotMana""#),
        (r#"{"Is":"Attached"}"#, r#"{"Is":"This"}"#),
    ],
)]
#[case::must_be_blocked(
    r#"{"Rule":{"rule":{"Combat":{"who":"Attached","quirk":{"MustBeBlocked":"Every"}}},"condition":{"Matches":{"subject":"Attached","selector":[{"Color":"Green"}]}}}}"#,
    "As long as enchanted creature is green, all creatures able to block it do so.",
    &[
        ("green", "black"),
        ("As long as enchanted creature is green, all", "All"),
        ("all creatures", "all black creatures"),
    ],
    &[
        (r#""Green""#, r#""Red""#),
        (r#""who":"Attached""#, r#""who":"This""#),
    ],
)]
#[case::ten_above(
    r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":5,"toughness":5}}],"condition":{"Compare":{"left":{"Life":"You"},"op":"Ge","right":{"Sum":[{"StartingLife":"You"},10]}}}}}"#,
    "This creature gets +5/+5 as long as your life total is at least 10 greater than your starting life total.",
    &[
        ("at least 10", "at least 9"),
        ("greater", "less"),
        ("at least 10 greater than", "greater than"),
        ("starting life total", "life total"),
        ("+5/+5", "+5/+4"),
    ],
    &[
        (r#""op":"Ge""#, r#""op":"Gt""#),
        (",10]", ",11]"),
        (r#""StartingLife":"You""#, r#""StartingLife":"Opponents""#),
    ],
)]
#[case::above_the_start(
    r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Menace"}],"condition":{"Compare":{"left":{"Life":"You"},"op":"Gt","right":{"StartingLife":"You"}}}}}"#,
    "As long as your life total is greater than your starting life total, this creature gets +1/+1 and has menace.",
    &[
        ("greater", "less"),
        ("menace", "flying"),
        ("your life", "an opponent's life"),
    ],
    &[
        (r#""op":"Gt""#, r#""op":"Ge""#),
        (r#""op":"Gt""#, r#""op":"Lt""#),
    ],
)]
#[case::difference_of_sides(
    r#"{"Triggered":{"when":{"Attacks":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}]}},"effects":[{"Continuous":{"affected":"Triggering","mods":[{"ModifyPT":{"power":{"Difference":[{"Stat":{"of":"Triggering","stat":"Power"}},{"Stat":{"of":"Triggering","stat":"Toughness"}}]},"toughness":{"Difference":[{"Stat":{"of":"Triggering","stat":"Power"}},{"Stat":{"of":"Triggering","stat":"Toughness"}}]}}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever a creature you control attacks, it gets +X/+X until end of turn, where X is the difference between its power and toughness.",
    &[
        ("power and toughness", "power and mana value"),
        ("difference between", "sum of"),
        ("+X/+X", "+X/+0"),
        ("its power", "this creature's power"),
    ],
    &[
        (r#""stat":"Toughness""#, r#""stat":"ManaValue""#),
        (r#""of":"Triggering","stat":"Power""#, r#""of":"This","stat":"Power""#),
    ],
)]
#[case::third_from_the_top(
    r#"{"Spell":{"effects":[{"Search":{"filter":[],"as":"found"}},{"Shuffle":{}},{"Move":{"what":{"Bound":"found"},"to":{"Library":{"place":{"Below":2}}}}}]}}"#,
    "Search your library for a card, then shuffle and put that card third from the top.",
    &[
        ("third", "second"),
        ("top", "bottom"),
        ("then shuffle and", "and"),
        ("a card", "a land card"),
    ],
    &[
        (r#""Below":2"#, r#""Below":3"#),
        (r#""Below":2"#, r#""Below":1"#),
        (r#"{"Shuffle":{}},"#, ""),
    ],
)]
#[case::counted_in_the_hand(
    r#"{"Spell":{"targets":[{"what":"Opponent"}],"effects":[{"Reveal":{"what":{"Each":[{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}},{"Draw":{"count":{"Count":[{"AnyOf":[{"Subtype":"Mountain"},{"Color":"Red"}]},{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}}]}}"#,
    "Target opponent reveals their hand. You draw a card for each Mountain and red card in it.",
    &[
        ("Target opponent reveals their hand. ", ""),
        ("Mountain and", "Forest and"),
        ("Mountain and red card", "red card"),
        ("You draw", "That player draws"),
        ("in it", "in your hand"),
    ],
    &[
        (r#""Red""#, r#""Black""#),
        (r#"{"OwnedBy":{"Target":0}},{"In":"Hand"}]}}}]"#, r#"{"OwnedBy":"You"},{"In":"Hand"}]}}}]"#),
        (r#"{"In":"Hand"}]}}}]"#, r#"{"In":"Graveyard"}]}}}]"#),
    ],
)]
#[case::its_own_colors(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"Other"]},"mods":[{"AddKeyword":{"HexproofFrom":[{"SharesColor":"Affected"}]}}]}}"#,
    "Each other creature you control has hexproof from each of its colors.",
    &[
        ("other ", ""),
        ("hexproof", "protection"),
        ("each of its colors", "each color"),
        ("its colors", "this creature's colors"),
        (" you control", ""),
    ],
    &[
        (r#""Affected""#, r#""This""#),
        (r#","Other""#, ""),
        ("HexproofFrom", "Protection"),
    ],
)]
#[case::if_you_cant(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"Compare":{"left":{"Counters":{"on":"You","counter":{"Other":"energy"}}},"op":"Ge","right":2}},"then":[{"RemoveCounters":{"from":"You","counter":{"Other":"energy"},"count":2}}],"otherwise":[{"Move":{"what":"This","to":"Hand"}},{"PutCounters":{"on":"You","counter":{"Other":"energy"}}}]}}]}}"#,
    "When this creature enters, pay {E}{E}. If you can't, return this creature to its owner's hand and you get {E}.",
    &[
        ("{E}{E}", "{E}{E}{E}"),
        ("can't", "can"),
        ("If you can't, r", "R"),
        ("you get {E}", "you get {E}{E}"),
        ("hand", "library"),
    ],
    &[
        (r#""op":"Ge","right":2"#, r#""op":"Ge","right":3"#),
        (r#""count":2"#, r#""count":1"#),
        (r#""op":"Ge""#, r#""op":"Gt""#),
    ],
)]
#[case::controls_another(
    r#"{"Static":{"affected":"Attached","mods":[{"AddKeyword":"Shroud"}],"condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},{"ControlledBy":{"ControllerOf":"Attached"}},{"Not":{"Is":"Attached"}}]},"op":"Ge","right":1}}}}"#,
    "Enchanted creature has shroud as long as its controller controls another creature.",
    &[
        ("another", "a"),
        ("another creature", "no other creatures"),
        ("its controller controls", "you control"),
        ("shroud", "hexproof"),
    ],
    &[
        (r#""right":1"#, r#""right":2"#),
        (r#""op":"Ge","right":1"#, r#""op":"Eq","right":0"#),
        (r#"{"Is":"Attached"}"#, r#"{"Is":"This"}"#),
    ],
)]
#[case::instead_of_the_graveyard(
    r#"{"Replacement":{"when":{"ZoneChange":{"what":[{"AnyOf":[{"Type":"Instant"},{"Type":"Sorcery"}]}],"to":"Graveyard"}},"by":{"MoveTo":"Exile"}}}"#,
    "If an instant or sorcery card would be put into a graveyard from anywhere, exile it instead.",
    &[
        ("instant or sorcery card", "instant card"),
        ("a graveyard", "your graveyard"),
        ("from anywhere", "from the battlefield"),
        ("exile it", "return it to its owner's hand"),
        (" instead", ""),
    ],
    &[
        (r#""Graveyard""#, r#""Hand""#),
        (r#""MoveTo":"Exile""#, r#""MoveTo":"Hand""#),
    ],
)]
#[case::one_color_of_mana(
    r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Type":"Land"}],"who":"EachPlayer","change":{"One":"Black"}}}}}"#,
    "If a land is tapped for mana, it produces {B} instead of any other type and amount.",
    &[
        ("{B}", "{R}"),
        ("a land", "a creature"),
        (" and amount", ""),
        ("a land is", "a land you control is"),
    ],
    &[
        (r#""Black""#, r#""White""#),
        (r#""who":"EachPlayer""#, r#""who":"You""#),
    ],
)]
#[case::the_die(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"RollDice":{"sides":20,"results":[{"from":1,"effects":[{"Let":{"as":"number","amount":{"DieResult":"Only"}}},{"Reflexive":{"targets":[{"what":{"Object":[{"Type":"Creature"}]},"bounds":{"min":0,"max":2}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":"+1/+1","count":{"Bound":"number"}}}]}}]}]}}]}}"#,
    "Whenever this creature deals combat damage to a player, roll a d20. When you do, put X +1/+1 counters on each of up to two target creatures, where X is the result.",
    &[
        ("d20", "d12"),
        ("the result", "the result plus 1"),
        ("the result", "twice the result"),
        ("When you do, p", "P"),
        ("up to two", "two"),
    ],
    &[
        (r#""sides":20"#, r#""sides":6"#),
        (r#"{"DieResult":"Only"}"#, r#"{"Sum":[{"DieResult":"Only"},1]}"#),
        (r#""from":1"#, r#""from":2"#),
    ],
)]
#[case::a_roll_less_one(
    r#"{"Triggered":{"when":{"AnyOf":[{"Attacks":{"what":["This"]}},{"Blocks":{"what":["This"]}}]},"effects":[{"RollDice":{"sides":6,"results":[{"from":1,"effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":{"Sum":[{"DieResult":"Only"},-1]},"toughness":0}}],"duration":"UntilEndOfTurn"}}]}]}}]}}"#,
    "Whenever this creature attacks or blocks, roll a six-sided die. This creature gets +X/+0 until end of turn, where X is the result minus 1.",
    &[
        ("minus 1", "plus 1"),
        (" minus 1", ""),
        ("six", "eight"),
        ("attacks or blocks", "attacks"),
    ],
    &[
        (r#""sides":6"#, r#""sides":8"#),
        (",-1]", ",-2]"),
    ],
)]
#[case::shares_a_type(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Counter":{"what":{"Target":0}}},{"CastFromZone":{"what":{"Each":[{"In":"Hand"},{"OwnedBy":"You"}]},"free":true,"spell":[{"SharesType":{"Target":0}}]}}]}}"#,
    "Counter target spell. You may cast a spell that shares a card type with it from your hand without paying its mana cost.",
    &[
        ("card type", "color"),
        ("from your hand", "from your graveyard"),
        (" without paying its mana cost", ""),
        ("You may cast", "Cast"),
        (" that shares a card type with it", ""),
    ],
    &[
        (r#""In":"Hand""#, r#""In":"Exile""#),
        (r#""free":true,"#, ""),
        (r#"{"SharesType":{"Target":0}}"#, r#"{"SharesType":"This"}"#),
    ],
)]
#[case::paid_in_energy(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"PutCounters":{"on":"You","counter":{"Other":"energy"},"count":2}},{"If":{"condition":{"Matches":{"subject":"This","selector":[{"WasCast":{"by":"You","from":"Hand"}}]}},"then":[{"ExileUntil":{"filter":[{"Not":{"Type":"Land"}}],"as":"found","exiled_as":"exiled"}},{"CastFromZone":{"what":{"Bound":"found"},"rather":[{"PayEnergy":{"Stat":{"of":{"Bound":"found"},"stat":"ManaValue"}}}]}}]}}]}}"#,
    "When this creature enters, you get {E}{E}. Then if you cast it from your hand, exile cards from the top of your library until you exile a nonland card. You may cast that card by paying an amount of {E} equal to its mana value rather than paying its mana cost.",
    &[
        ("its mana value", "its power"),
        ("from your hand", "from your graveyard"),
        (" rather than paying its mana cost", ""),
        ("nonland", "land"),
        ("amount of {E}", "amount of life"),
    ],
    &[
        (r#""stat":"ManaValue""#, r#""stat":"Power""#),
        (r#""from":"Hand""#, r#""from":"Graveyard""#),
        (r#""what":{"Bound":"found"},"rather""#, r#""what":{"Bound":"exiled"},"rather""#),
    ],
)]
#[case::fifty_counters(
    r#"{"Activated":{"cost":[{"RemoveCounters":{"counter":"charge","count":50}}],"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":50}}]}}"#,
    "Remove fifty charge counters from this artifact: It deals 50 damage to any target.",
    &[
        ("fifty", "fifteen"),
        ("50", "15"),
        ("charge", "oil"),
        ("any target", "target creature"),
    ],
    &[
        (r#""count":50"#, r#""count":5"#),
        (r#""amount":50"#, r#""amount":5"#),
    ],
)]
#[case::blocking_it(
    r#"{"Activated":{"cost":"{R}","condition":{"All":[{"Compare":{"left":{"Count":[{"Type":"Creature"},{"Blocks":"This"}]},"op":"Ge","right":1}},{"Step":"DeclareBlockers"}]},"limit":"OncePerTurn","effects":[{"Continuous":{"affected":"This","mods":[{"ModifyPT":{"power":2,"toughness":0}}],"duration":"UntilEndOfTurn"}}]}}"#,
    "{R}: This creature gets +2/+0 until end of turn. Activate only during the declare blockers step, only if at least one creature is blocking this creature, and only once each turn.",
    &[
        ("at least one creature is", "at least two creatures are"),
        ("is blocking this creature", "is blocked by this creature"),
    ],
    &[
        (r#""right":1"#, r#""right":2"#),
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
