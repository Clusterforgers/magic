//! Goal: a clause whose rules read a player's targets, a card's place, its owner or its new controller is said by those
//! rules alone; the forms that leave one of them out are refused.
use super::czb_toward::{Swaps, refused};
use super::*;

#[rstest]
#[case::new_or_attacked(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"Not":{"Matches":{"subject":"This","selector":[{"AnyOf":["AttackedThisTurn","Clread21NewToController"]}]}}},"effects":[{"Sacrifice":{"filter":["This"]}}]}}"#,
    "At the beginning of your end step, if this creature didn't attack or come under your control this turn, sacrifice it.",
    &[
        ("your end step", "each end step"),
        ("under your control", "under an opponent's control"),
        ("didn't attack or", "didn't"),
        ("this turn", "since your last turn"),
        ("sacrifice", "exile"),
    ],
    &[
        (r#""Clread21NewToController""#, r#""EnteredThisTurn""#),
        (r#","Clread21NewToController""#, ""),
        (r#"{"Not":{"Matches":{"subject":"This","selector":[{"AnyOf":["AttackedThisTurn","Clread21NewToController"]}]}}}"#, r#"{"Compare":{"left":{"Sum":[{"Tally":{"event":"Entered","who":"EachPlayer","filter":["This"]}},{"Count":["This","AttackedThisTurn"]}]},"op":"Eq","right":0}}"#),
    ],
)]
#[case::new_this_turn(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"if":{"Not":{"Matches":{"subject":"This","selector":["AttackedThisTurn"]}}},"effects":[{"If":{"condition":{"Not":{"Matches":{"subject":"This","selector":["Clread21NewToController"]}}},"then":[{"DealDamage":{"source":"This","to":"You","amount":2}}]}}]}}"#,
    "At the beginning of your end step, if this creature didn't attack this turn, it deals 2 damage to you unless it came under your control this turn.",
    &[
        ("unless it came", "if it came"),
        ("under your control", "under an opponent's control"),
        ("came under your control this turn", "attacked this turn"),
    ],
    &[
        (r#"{"Not":{"Matches":{"subject":"This","selector":["Clread21NewToController"]}}}"#, r#"{"Not":{"NewlyControlled":"This"}}"#),
        (r#"{"Not":{"Matches":{"subject":"This","selector":["Clread21NewToController"]}}}"#, r#"{"Matches":{"subject":"This","selector":["Clread21NewToController"]}}"#),
        (r#""Clread21NewToController""#, r#""EnteredThisTurn""#),
    ],
)]
#[case::any_target(
    r#"{"Triggered":{"when":{"SpellCast":{"what":[{"AnyOf":[{"Targeting":[]},{"TargetsPlayer":"EachPlayer"}]}],"by":"You"}},"effects":[{"Draw":{"count":"TriggeringTargets"}}]}}"#,
    "Whenever you cast a spell with one or more targets, draw that many cards.",
    &[
        ("you cast", "a player casts"),
        ("one or more targets", "a single target"),
        ("that many cards", "a card"),
    ],
    &[
        (r#"{"AnyOf":[{"Targeting":[]},{"TargetsPlayer":"EachPlayer"}]}"#, r#"{"Targeting":[]}"#),
        (r#"{"AnyOf":[{"Targeting":[]},{"TargetsPlayer":"EachPlayer"}]}"#, r#"{"TargetsPlayer":"EachPlayer"}"#),
        (r#""TriggeringTargets""#, "1"),
    ],
)]
#[case::under_the_payers_control(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":[{"Mana":"{4}"},{"PayLife":2}],"paid":[{"Choose":{"from":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"as":"picked"}},{"Move":{"what":{"Bound":"picked"},"to":{"Battlefield":{"under":"You"}}}}]}}]}}"#,
    "At the beginning of your upkeep, you may pay {4} and 2 life. If you do, return a card exiled with this enchantment to the battlefield.",
    &[
        ("return a card", "return all cards"),
        ("exiled with this enchantment", "from your graveyard"),
        ("to the battlefield", "to the battlefield under its owner's control"),
    ],
    &[
        (r#"{"under":"You"}"#, "{}"),
    ],
)]
#[case::creature_cards_alone(
    r#"{"Static":{"affected":"This","mods":[{"ModifyPT":{"power":{"Total":{"of":[{"ExiledWith":"This"},{"In":"Exile"},{"Type":"Creature"}],"stat":"Power"}},"toughness":{"Total":{"of":[{"ExiledWith":"This"},{"In":"Exile"},{"Type":"Creature"}],"stat":"Toughness"}}}}]}}"#,
    "This creature gets +X/+Y, where X is the exiled creature card's power and Y is its toughness.",
    &[
        ("power and Y", "mana value and Y"),
        ("the exiled creature card's", "the exiled card's"),
    ],
    &[
        (r#",{"Type":"Creature"}"#, ""),
        (r#""stat":"Toughness""#, r#""stat":"Power""#),
    ],
)]
#[case::to_your_hand(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"AnyOf":["This",{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Other"}]}}]},{"OwnedBy":"You"}],"from":"Battlefield","to":"Hand"}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Soldier","colors":["White"],"types":["Creature"],"subtypes":["Soldier"],"power":1,"toughness":1}}}}]}}"#,
    "Whenever this creature or another creature is returned to your hand from the battlefield, create a 1/1 white Soldier creature token.",
    &[
        ("your hand", "its owner's hand"),
        ("another creature", "another permanent"),
        ("this creature or another", "another"),
    ],
    &[
        (r#",{"OwnedBy":"You"}"#, ""),
        (r#"{"OwnedBy":"You"}"#, r#"{"ControlledBy":"You"}"#),
        (r#""from":"Battlefield","#, ""),
    ],
)]
#[case::from_your_graveyard(
    r#"{"Activated":{"cost":["Tap",{"Sacrifice":{"filter":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":"Other"}]}},{"Type":"Artifact"}]}]}}],"effects":[{"RepeatEach":{"over":"Opponents","as":"each","effects":[{"Mill":{"as":"milled2"}},{"Pay":{"who":{"Bound":"each"},"cost":[{"PayLife":3}],"unpaid":[{"Move":{"what":{"Each":[{"Is":{"Bound":"milled2"}},{"In":"Graveyard"}]},"to":"Hand"}}]}}]}}]}}"#,
    "{T}, Sacrifice another creature or an artifact: For each opponent, you mill a card, then return that card from your graveyard to your hand unless that player pays 3 life.",
    &[
        ("unless that player pays", "unless you pay"),
    ],
    &[
        (r#"{"Each":[{"Is":{"Bound":"milled2"}},{"In":"Graveyard"}]}"#, r#"{"Bound":"milled2"}"#),
        (r#""PayLife":3"#, r#""PayLife":2"#),
    ],
)]
#[case::while_it_is_there(
    r#"{"Triggered":{"when":{"Blocks":{"what":["This"]}},"targets":[{"what":{"Object":[{"Type":"Creature"},{"BlockedBy":"This"}]}}],"effects":[{"If":{"condition":{"Compare":{"left":{"Count":["This"]},"op":"Ge","right":1}},"then":[{"Let":{"as":"mine","amount":{"Stat":{"of":"This","stat":"Power"}}}},{"Let":{"as":"theirs","amount":{"Stat":{"of":{"Target":0},"stat":"Power"}}}},{"Continuous":{"affected":"This","mods":[{"SetPower":{"Bound":"theirs"}}],"duration":"UntilEndOfCombat"}},{"Continuous":{"affected":{"Target":0},"mods":[{"SetPower":{"Bound":"mine"}}],"duration":"UntilEndOfCombat"}}]}}]}}"#,
    "Whenever this creature blocks, exchange its power and the power of target creature it's blocking until end of combat.",
    &[
        ("its power and the power", "its toughness and the toughness"),
        ("until end of combat", "until end of turn"),
    ],
    &[
        (r#""op":"Ge""#, r#""op":"Eq""#),
        (r#"{"Bound":"theirs"}"#, r#"{"Bound":"mine"}"#),
    ],
)]
#[case::types_of_the_spells(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Draw":{"count":{"TallyTypes":{"event":"SpellCast","who":"You","filter":[]}}}}]}}"#,
    "At the beginning of your end step, draw a card for each card type among spells you've cast this turn.",
    &[
        ("card type", "color"),
        ("you've cast", "cast"),
        ("each card type among", "each of the"),
    ],
    &[
        (r#"{"TallyTypes":{"event":"SpellCast","who":"You","filter":[]}}"#, r#"{"CardTypes":[{"DidThisTurn":{"event":"SpellCast","by":"You"}}]}"#),
        (r#""who":"You""#, r#""who":"EachPlayer""#),
    ],
)]
#[case::permanent_types(
    r#"{"Activated":{"cost":[{"Mana":"{4}"},"Tap"],"condition":{"Compare":{"left":{"Distinct":{"of":[{"In":"Graveyard"},{"OwnedBy":"You"}],"stat":"R6018PermanentTypes"}},"op":"Ge","right":4}},"effects":[{"Transform":{"what":"This"}}]}}"#,
    "{4}, {T}: Transform this artifact. Activate only if there are four or more permanent types among cards in your graveyard.",
    &[
        ("permanent types", "card types"),
        ("your graveyard", "all graveyards"),
        ("four", "three"),
    ],
    &[
        (r#"{"Distinct":{"of":[{"In":"Graveyard"},{"OwnedBy":"You"}],"stat":"R6018PermanentTypes"}}"#, r#"{"CardTypes":[{"In":"Graveyard"},{"OwnedBy":"You"}]}"#),
        (r#""R6018PermanentTypes""#, r#""ManaValue""#),
    ],
)]
#[case::all_players(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"SetLife":{"who":"EachPlayer","amount":{"HighestLife":"EachPlayer"}}}]}}"#,
    "When this creature enters, each player's life total becomes the highest life total among all players.",
    &[
        ("among all players", "among your opponents"),
        ("highest", "lowest"),
        ("each player's", "your"),
    ],
    &[
        (r#"{"HighestLife":"EachPlayer"}"#, r#"{"HighestLife":"Opponents"}"#),
        (r#""who":"EachPlayer","#, ""),
    ],
)]
#[case::your_life_total(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"if":{"Compare":{"left":{"Life":"You"},"op":"Lt","right":{"StartingLife":"You"}}},"effects":[{"SetLife":{"amount":{"StartingLife":"You"}}}]}}"#,
    "When this creature enters, if your life total is less than your starting life total, it becomes equal to your starting life total.",
    &[
        ("it becomes", "that player's life total becomes"),
        ("less than", "greater than"),
    ],
    &[
        (r#"{"SetLife":{"amount":{"StartingLife":"You"}}}"#, r#"{"SetLife":{"who":"Opponents","amount":{"StartingLife":"You"}}}"#),
        (r#"{"SetLife":{"amount":{"StartingLife":"You"}}}"#, r#"{"SetLife":{"amount":{"Life":"You"}}}"#),
    ],
)]
#[case::all_that_were_exiled(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield"}},{"Did":{"action":"ChangedController","what":["This"]}}]},"effects":[{"Move":{"what":{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]},"to":"Graveyard"}}]}}"#,
    "When you lose control of this enchantment, put all cards exiled with this enchantment into their owner's graveyard.",
    &[
        ("all cards", "a card"),
        ("graveyard", "hand"),
        ("exiled with this enchantment", "you own in exile"),
    ],
    &[
        (r#""to":"Graveyard""#, r#""to":"Hand""#),
        (r#"{"ExiledWith":"This"}"#, r#"{"OwnedBy":"You"}"#),
    ],
)]
fn clread26_what_is_left_out_is_refused(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
