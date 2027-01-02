//! Goal: each shape and each word only one side has is found in wrong rules and not in the right ones of the same text,
//! and every exception is still needed.

use std::path::Path;

use rstest::rstest;
use serde_json::{Value, json};

use super::exceptions::EXCEPTIONS;
use super::*;
use crate::card::Card;

fn printed(oracle_text: &str) -> PrintedFace {
    PrintedFace {
        name: "Test Face".to_owned(),
        oracle_text: oracle_text.to_owned(),
        ..PrintedFace::default()
    }
}

/// The findings of `shape` about rules under a text.
fn shapes(oracle_text: &str, rules: &Value) -> Vec<String> {
    let mut found = Vec::new();
    let text = Text::of(&printed(oracle_text));
    shape::check(&text, rules, &mut found);
    reach::check(&text, rules, &mut found);
    found
}

/// The creatures with power 4 or greater.
fn cl19_strong() -> Value {
    json!({"Each": [{"Type": "Creature"}, {"Compare": {"stat": "Power", "op": "Ge", "to": 4}}]})
}

/// Of the cards named, any number make up one pile and the others the second.
fn cl19_piles() -> Value {
    json!({"Choose": {"from": {"Bound": "top"}, "count": {"min": 0, "max": null}, "as": "a", "rest_as": "b"}})
}

/// The cards of a pile put into a hand or a library.
fn cl19_to(pile: &str, to: &str) -> Value {
    json!({"Move": {"what": {"Bound": pile}, "to": to}})
}

/// A trigger on another creature of yours leaving the battlefield for one of the zones.
fn cl19_leaves(zones: &[&str]) -> Value {
    let moves: Vec<Value> = zones
        .iter()
        .map(|to| json!({"ZoneChange": {"what": ["Other"], "from": "Battlefield", "to": to}}))
        .collect();
    json!([{"Triggered": {"when": {"AnyOf": moves}, "effects": [{"Draw": {}}]}}])
}

/// The findings of `vocabulary` about rules under a text.
fn names(oracle_text: &str, rules: &Value) -> Vec<String> {
    let mut found = Vec::new();
    vocabulary::check(
        &Text::of(&printed(oracle_text)),
        &Facts::of(rules),
        &mut found,
    );
    found
}

fn steps(effects: Value) -> Value {
    let mut rules = json!([{ "Spell": {} }]);
    rules[0]["Spell"]["effects"] = effects;
    rules
}

#[rstest]
#[case::attachments_after_the_move(
    "Return target creature to its owner's hand and each Aura attached to it.",
    steps(json!([{"Move": {"what": {"Target": 0}, "to": "Hand"}}, {"Move": {"what": {"Each": [{"AttachedTo": {"Target": 0}}]}, "to": "Hand"}}])),
    steps(json!([{"Together": {"effects": [{"Move": {"what": {"Target": 0}, "to": "Hand"}}, {"Move": {"what": {"Each": [{"AttachedTo": {"Target": 0}}]}, "to": "Hand"}}]}}])),
    "`AttachedTo`"
)]
#[case::an_aura_attached_after_it_entered(
    "Return this card from your graveyard to the battlefield attached to target creature.",
    steps(json!([{"Move": {"what": "This", "to": {"Battlefield": {}}}}, {"Attach": {"what": "This", "to": {"Target": 0}}}])),
    steps(json!([{"Move": {"what": "This", "to": {"BattlefieldAttached": {"to": {"Target": 0}}}}}])),
    "`BattlefieldAttached`"
)]
#[case::a_look_by_the_wrong_player(
    "Destroy target creature. Its controller manifests dread.",
    steps(json!([{"LookAtTop": {"who": {"ControllerOf": {"Target": 0}}, "count": 2, "as": "l"}}, {"Choose": {"who": {"ControllerOf": {"Target": 0}}, "from": {"Bound": "l"}, "as": "k"}}])),
    steps(json!([{"PlayerLooksAtTop": {"who": {"ControllerOf": {"Target": 0}}, "of": {"ControllerOf": {"Target": 0}}, "count": 2, "as": "l"}}, {"Choose": {"who": {"ControllerOf": {"Target": 0}}, "from": {"Bound": "l"}, "as": "k"}}])),
    "`PlayerLooksAtTop`"
)]
#[case::blocked_creatures_after_the_blocker_died(
    "Destroy this creature and all creatures it blocked.",
    steps(json!([{"Destroy": {"what": "This"}}, {"Destroy": {"what": {"Each": [{"BlockedBy": "This"}]}}}])),
    steps(json!([{"Destroy": {"what": {"Each": [{"BlockedBy": "This"}]}}}, {"Destroy": {"what": "This"}}])),
    "`BlockedBy`"
)]
#[case::controller_of_a_card_in_hand(
    "Return target creature to its owner's hand. If you controlled it, investigate.",
    steps(json!([{"Move": {"what": {"Target": 0}, "to": "Hand", "as": "m"}}, {"If": {"condition": {"Matches": {"subject": {"Bound": "m"}, "selector": [{"ControlledBy": "You"}]}}}}])),
    steps(json!([{"Move": {"what": {"Target": 0}, "to": "Hand", "as": "m"}}, {"If": {"condition": {"Matches": {"subject": {"Target": 0}, "selector": [{"ControlledBy": "You"}]}}}}])),
    "`Matches`"
)]
#[case::name_of_a_permanent_that_left(
    "Exile target land. Search for all cards with the same name as that land.",
    steps(json!([{"Exile": {"what": {"Target": 0}, "as": "e"}}, {"Search": {"filter": [{"SharesName": {"Bound": "e"}}]}}])),
    steps(json!([{"Exile": {"what": {"Target": 0}}}, {"Search": {"filter": [{"SharesName": {"Target": 0}}]}}])),
    "`SharesName`"
)]
#[case::a_limit_after_the_choice(
    "Choose any number of cards with total mana value 6 or less.",
    steps(json!([{"If": {"condition": {"Compare": {"left": {"Total": {"of": [{"Is": {"Bound": "c"}}], "stat": "ManaValue"}}, "op": "Le", "right": 6}}, "then": [{"Move": {"what": {"Bound": "c"}, "to": "Hand"}}]}}])),
    steps(json!([{"ChooseWithin": {"total": 6, "as": "c"}}, {"Move": {"what": {"Bound": "c"}, "to": "Hand"}}])),
    "total is asked after the choice"
)]
#[case::forgotten_first(
    "Note a number.",
    steps(json!([{"Forget": {"slot": "n"}}, {"RememberValue": {"slot": "n"}}])),
    steps(json!([{"RememberValue": {"slot": "n"}}])),
    "forgotten"
)]
#[case::any_type_for_any_color(
    "Spend mana as though it were mana of any color to cast it.",
    steps(json!([{"MayCast": {"spend_as": "AnyType"}}])),
    steps(json!([{"MayCast": {"spend_as": "AnyColor"}}])),
    "any type may be spent"
)]
#[case::any_color_for_any_type(
    "Mana of any type can be spent to cast it.",
    steps(json!([{"MayCast": {"spend_as": "AnyColor"}}])),
    steps(json!([{"MayCast": {"spend_as": "AnyType"}}])),
    "any color may be spent"
)]
#[case::another_player_is_no_opponent(
    "Another player gains control of it.",
    steps(json!([{"ChoosePlayer": {"from": "Opponents"}}])),
    steps(json!([{"ChoosePlayer": {"from": "OtherPlayers"}}])),
    "a teammate"
)]
#[case::a_cast_the_text_demands(
    "That player casts the copy if able.",
    steps(json!([{"CastFromZone": {"what": {"Bound": "c"}}}])),
    steps(json!([{"CastFromZone": {"what": {"Bound": "c"}, "must": true}}])),
    "`must`"
)]
#[case::haste_is_not_copied(
    "Create a token that's a copy of target creature. It gains haste.",
    steps(json!([{"CreateToken": {"token": {"CopyOf": {"of": {"Target": 0}, "except": [{"AddKeyword": "Haste"}]}}}}])),
    steps(json!([{"CreateToken": {"token": {"CopyOf": {"of": {"Target": 0}}}, "as": "t"}}, {"Continuous": {"affected": {"Bound": "t"}, "mods": [{"AddKeyword": "Haste"}]}}])),
    "copiable value"
)]
#[case::created_is_not_entered(
    "Draw a card for each token you created this turn.",
    steps(json!([{"Draw": {"count": {"Tally": {"event": "Entered", "filter": ["Token"]}}}}])),
    steps(json!([{"Draw": {"count": {"Tally": {"event": "TokensCreated"}}}}])),
    "tokens that entered"
)]
#[case::less_is_not_less_or_equal(
    "Creatures with power less than this creature's power can't block it.",
    steps(json!([{"Compare": {"stat": "Power", "op": "Le"}}])),
    steps(json!([{"Compare": {"stat": "Power", "op": "Lt"}}])),
    "less than or equal"
)]
#[case::one_opponent_has_more(
    "If an opponent controls more lands than you, draw a card.",
    steps(json!([{"Count": [{"ControlledBy": "Opponents"}]}])),
    steps(json!([{"Largest": [{"ControlledBy": "Opponents"}]}])),
    "added up over all"
)]
#[case::creature_types_are_not_subtypes(
    "Creatures that share a creature type get +1/+1.",
    steps(json!([{"Distinct": {"stat": "Subtypes"}}])),
    steps(json!([{"Distinct": {"stat": "CreatureType"}}])),
    "creature types"
)]
#[case::a_token_created_with_counters(
    "Create a 0/0 Hydra token with X +1/+1 counters on it.",
    steps(json!([{"CreateToken": {"as": "t"}}, {"PutCounters": {"on": {"Bound": "t"}}}])),
    steps(json!([{"CreateToken": {"as": "t", "counters": []}}])),
    "enters with its counters"
)]
#[case::greatest_of_your_own(
    "Tap target creature you control with the greatest power.",
    json!([{"Object": [{"GreatestAmong": {"group": [{"ControlledBy": "You"}]}}]}]),
    json!([{"Object": [{"ControlledBy": "You"}, {"GreatestAmong": {"group": [{"ControlledBy": "You"}]}}]}]),
    "greatest or least of a group"
)]
#[case::counters_on_each(
    "Each creature you control gets +1/+1 for each +1/+1 counter on it.",
    json!([{"Static": {"affected": {"Each": []}, "mods": [{"ModifyPT": {"power": {"Counters": {"on": "This"}}}}]}}]),
    json!([{"Static": {"affected": {"Each": []}, "mods": [{"ModifyPT": {"power": {"Counters": {"on": "Affected"}}}}]}}]),
    "`Affected`, not `This`"
)]
#[case::counters_behind_a_condition(
    "Put a creature card onto the battlefield. If it is red, it enters with a number of +1/+1 counters on it.",
    steps(json!([{"Move": {"to": {"Battlefield": {}}, "as": "m"}}, {"If": {"then": [{"PutCounters": {"on": {"Bound": "m"}}}]}}])),
    steps(json!([{"Move": {"to": {"R6502BattlefieldAs": {"becomes": [], "r122_typed_counters": []}}}}])),
    "enters with its counters"
)]
#[case::returned_with_counters(
    "Return it to the battlefield with a finality counter on it.",
    steps(json!([{"Move": {"to": {"Battlefield": {}}, "as": "m"}}, {"PutCounters": {"on": {"Bound": "m"}}}])),
    steps(json!([{"Move": {"to": {"R6502BattlefieldAs": {"becomes": [], "r110_counters": []}}}}])),
    "enters with its counters"
)]
#[case::becomes_a_creature_only(
    "If this permanent is an enchantment, it becomes a 4/4 Giant creature.",
    steps(json!([{"Continuous": {"mods": [{"SetPT": {"power": 4, "toughness": 4}}, {"AddType": "Creature"}, {"AddSubtype": "Giant"}]}}])),
    steps(json!([{"Continuous": {"mods": [{"SetPT": {"power": 4, "toughness": 4}}, {"SetTypes": ["Creature"]}, {"SetCreatureTypes": ["Giant"]}]}}])),
    "CR 205.1a"
)]
#[case::exiled_until(
    "Exile cards from the top of your library until you exile a land card.",
    steps(json!([{"RevealUntil": {"as": "f", "revealed_as": "r"}}, {"Exile": {"what": {"Bound": "r"}}}])),
    steps(json!([{"ExileUntil": {"as": "f"}}])),
    "`ExileUntil`"
)]
#[case::changed_as_it_enters(
    "Return it to the battlefield. It's a Vampire in addition to its other types.",
    steps(json!([{"Move": {"what": {"Target": 0}, "to": {"Battlefield": {}}, "as": "m"}}, {"Continuous": {"affected": {"Bound": "m"}, "mods": [{"AddSubtype": "Vampire"}], "duration": "Forever"}}])),
    steps(json!([{"Move": {"what": {"Target": 0}, "to": {"R6502BattlefieldAs": {"mods": [{"AddSubtype": "Vampire"}]}}}}])),
    "CR 614.12"
)]
#[case::clread20_the_rest_of_one_kind(
    "Look at the top four cards of your library. You may reveal a land card from among them and put it on top of your library. Put the rest on the bottom of your library in a random order.",
    steps(json!([{"LookAtTop": {"as": "top"}}, {"Choose": {"from": {"Each": [{"In": "Library"}, {"Is": {"Bound": "top"}}, {"Type": "Land"}]}, "as": "kept", "rest_as": "rest"}}, {"Move": {"what": {"Bound": "rest"}, "to": {"Library": {"place": "Bottom"}}}}])),
    steps(json!([{"LookAtTop": {"as": "top"}}, {"Choose": {"from": {"Each": [{"In": "Library"}, {"Is": {"Bound": "top"}}, {"Type": "Land"}]}, "as": "kept"}}, {"Move": {"what": {"Each": [{"In": "Library"}, {"Is": {"Bound": "top"}}, {"Not": {"Is": {"Bound": "kept"}}}]}, "to": {"Library": {"place": "Bottom"}}}}])),
    "of another kind"
)]
#[case::clread20_the_rest_of_all_the_cards(
    "Discard X cards. Look at the top cards.",
    steps(json!([{"Choose": {"from": {"Each": [{"In": "Library"}, {"Is": {"Bound": "top"}}, "Other"]}, "as": "k", "rest_as": "r"}}, {"Move": {"what": {"Bound": "r"}, "to": "Hand"}}])),
    steps(json!([{"Choose": {"from": {"Each": [{"In": "Library"}, {"Is": {"Bound": "top"}}]}, "as": "k", "rest_as": "r"}}, {"Move": {"what": {"Bound": "r"}, "to": "Hand"}}])),
    "of another kind"
)]
#[case::clread20_a_vehicle_is_no_creature_type(
    "It becomes a Vehicle artifact.",
    json!([{"SetCreatureTypes": ["Vehicle"]}]),
    json!([{"Cle2SetArtifactTypes": ["Vehicle"]}, {"SetCreatureTypes": ["Goblin"]}]),
    "`Cle2SetArtifactTypes`"
)]
#[case::clread20_a_card_target_among_permanents(
    "Exile up to one target nonland permanent and up to one target card from a graveyard.",
    json!([{"Triggered": {"targets": [{"what": {"Object": [{"Not": {"Type": "Land"}}]}}, {"what": {"Object": [{"In": "Graveyard"}]}}], "effects": [{"Exile": {"what": {"Each": [{"AnyOf": [{"Is": {"Target": 0}}, {"Is": {"Target": 1}}]}]}}}]}}]),
    json!([{"Triggered": {"targets": [{"what": {"Object": [{"Not": {"Type": "Land"}}]}}, {"what": {"Object": [{"In": "Graveyard"}]}}], "effects": [{"Exile": {"what": {"Target": 0}}}, {"Exile": {"what": {"Target": 1}}}]}}]),
    "looked for on the battlefield"
)]
#[case::clread20_another_card_than_the_target(
    "Return target card from your graveyard.",
    json!([{"Spell": {"targets": [{"what": {"Object": [{"In": "Graveyard"}]}}], "effects": [{"Destroy": {"what": {"Each": [{"Is": {"Target": 0}}]}}}]}}]),
    json!([{"Spell": {"targets": [{"what": {"Object": [{"In": "Graveyard"}]}}], "effects": [{"Destroy": {"what": {"Each": [{"Not": {"Is": {"Target": 0}}}]}}}, {"Exile": {"what": {"Each": [{"In": "Graveyard"}, {"Is": {"Target": 0}}]}}}]}}]),
    "looked for on the battlefield"
)]
#[case::clread20_the_giver_is_sacrificed(
    "Sacrifice this Aura. Its controller draws a card.",
    steps(json!([{"Sacrifice": {"filter": [{"Is": "Granter"}]}}, {"Draw": {"who": {"ControllerOf": "Granter"}}}])),
    steps(json!([{"Bind": {"what": {"ControllerOf": "Granter"}, "as": "h"}}, {"Sacrifice": {"who": {"Bound": "h"}, "filter": [{"Is": "Granter"}]}}, {"Draw": {"who": {"Bound": "h"}}}])),
    "bind it before"
)]
#[case::clread20_as_many_as_it_can_find(
    "Search target player's library for X cards and exile them.",
    json!([{"Search": {"filter": [], "count": {"min": 0, "max": "X"}}}]),
    json!([{"Search": {"filter": [], "count": {"min": "X", "max": "X"}}}]),
    "CR 701.23d"
)]
#[case::clread20_what_was_tapped_already(
    "Tap all creatures blocked by it. They don't untap during their controllers' next untap steps.",
    steps(json!([{"Tap": {"as": "t"}}, {"Continuous": {"affected": {"Bound": "t"}, "mods": ["DoesntUntap"]}}])),
    steps(json!([{"Bind": {"as": "t"}}, {"Tap": {"what": {"Bound": "t"}}}, {"Continuous": {"affected": {"Bound": "t"}, "mods": ["DoesntUntap"]}}])),
    "already tapped"
)]
#[case::cl18_chosen_to_be_sacrificed(
    "You may sacrifice an enchantment.",
    steps(json!([{"Choose": {"from": {"Each": [{"Type": "Enchantment"}, {"ControlledBy": "You"}]}, "as": "s"}}, {"Sacrifice": {"what": {"Bound": "s"}}}])),
    steps(json!([{"Choose": {"from": {"Each": [{"Type": "Enchantment"}, {"ControlledBy": "You"}, "CanBeSacrificed"]}, "as": "s"}}, {"Sacrifice": {"what": {"Bound": "s"}}}])),
    "`CanBeSacrificed`"
)]
#[case::cl19_chosen_and_sacrificed_after_a_look(
    "Sacrifice it unless you sacrifice any number of creatures with total power 12 or greater.",
    steps(json!([{"Choose": {"from": {"Each": [{"Type": "Creature"}, {"ControlledBy": "You"}]}, "as": "s"}}, {"Reveal": {"what": {"Bound": "s"}}}, {"If": {"condition": "YourTurn", "then": [{"Sacrifice": {"filter": [{"Is": {"Bound": "s"}}]}}]}}])),
    steps(json!([{"Choose": {"from": {"Each": [{"In": "Hand"}, {"Type": "Creature"}]}, "as": "s"}}, {"Reveal": {"what": {"Bound": "s"}}}, {"If": {"condition": "YourTurn", "then": [{"Sacrifice": {"filter": [{"Is": {"Bound": "s"}}]}}]}}])),
    "`CanBeSacrificed`"
)]
#[case::cl19_a_keyword_with_variants(
    "This creature gains hexproof until end of turn if you control a creature with hexproof.",
    steps(json!([{"If": {"condition": {"Exists": [{"HasKeyword": "Hexproof"}]}, "then": [{"Continuous": {"affected": "This", "mods": [{"AddKeyword": "Hexproof"}]}}]}}])),
    steps(json!([{"Continuous": {"affected": "This", "mods": [{"KeywordsOf": {"from": {"Each": [{"Type": "Creature"}]}, "keywords": ["Hexproof"]}}]}}])),
    "without its variants"
)]
#[case::cl19_a_yes_for_each_opponent(
    "For each opponent, you may put up to one target creature card from that player's graveyard onto the battlefield under your control.",
    json!([{"Spell": {"targets": [{"what": {"PerPlayer": {"players": "Opponents", "what": [{"In": "Graveyard"}]}}}], "effects": [{"May": {"effects": [{"Move": {"what": {"Target": 0}, "to": "Hand"}}]}}]}}]),
    json!([{"Spell": {"targets": [{"what": {"PerPlayer": {"players": "Opponents", "what": [{"In": "Graveyard"}]}}}], "effects": [{"Choose": {"from": {"Target": 0}, "count": {"min": 0, "max": null}, "as": "t"}}, {"Move": {"what": {"Bound": "t"}, "to": "Hand"}}]}}]),
    "a choice for each player"
)]
#[case::cl19_no_creature_any_more(
    "It gains \"When this creature dies, exile it.\"",
    json!([{"Triggered": {"when": {"ZoneChange": {"what": ["This", {"Type": "Creature"}], "from": "Battlefield", "to": "Graveyard"}}, "effects": [{"Exile": {"what": "This"}}]}}]),
    json!([{"Triggered": {"when": {"ZoneChange": {"what": ["This"], "from": "Battlefield", "to": "Graveyard"}}, "effects": [{"Exile": {"what": "This"}}]}}]),
    "whatever it has become"
)]
#[case::cl19_who_activates(
    "Abilities you activate that aren't mana abilities cost {2} less to activate.",
    json!([{"CostModifier": {"applies_to": [{"ControlledBy": "You"}], "change": "Reduce", "mana": "{2}", "activating": "Any"}}]),
    json!([{"CostModifier": {"applies_to": [], "change": "Reduce", "mana": "{2}", "activating": "Any", "by": "You"}}]),
    "who activates"
)]
#[case::cl19_whose_hand(
    "Your opponents can't cast spells from anywhere other than their hands.",
    json!([{"Rule": {"rule": {"Cant": {"who": "Opponents", "action": {"Cast": {"filter": [{"Not": {"WasCast": {"from": "Hand"}}}]}}}}}}]),
    json!([{"Rule": {"rule": {"Cant": {"who": "Opponents", "action": {"Cast": {"filter": [{"Not": {"WasCast": {"by": "EachPlayer", "from": "Hand"}}}]}}}}}}]),
    "another player's hand"
)]
#[case::cl19_out_of_the_game(
    "Whenever another creature you control leaves the battlefield without dying, draw a card.",
    cl19_leaves(&["Hand", "Exile", "Library", "Command"]),
    cl19_leaves(&["Hand", "Exile", "Library", "Command", "Outside"]),
    "`Outside`"
)]
#[case::cl19_this_combat_alone(
    "That token gains haste until end of turn and attacks this combat if able.",
    steps(json!([{"Rule": {"rule": {"MustAttack": {"Bound": "t"}}, "duration": "UntilEndOfTurn"}}])),
    steps(json!([{"Rule": {"rule": {"MustAttack": {"Bound": "t"}}, "duration": "UntilEndOfCombat"}}])),
    "`UntilEndOfCombat`"
)]
#[case::cl19_up_to_an_amount(
    "Distribute up to that many +1/+1 counters among any number of target creatures.",
    json!([{"Spell": {"targets": [{"what": {"Object": [{"Type": "Creature"}]}, "divide": 3}], "effects": [{"PutCounters": {"on": {"Target": 0}, "counter": "+1/+1", "count": "Divided"}}]}}]),
    json!([{"Spell": {"targets": [{"what": {"Object": [{"Type": "Creature"}]}, "divide": {"DividedUpTo": 3}}], "effects": [{"PutCounters": {"on": {"Target": 0}, "counter": "+1/+1", "count": "Divided"}}]}}]),
    "`DividedUpTo`"
)]
#[case::cl19_the_creatures_taken(
    "Gain control of all creatures with power 4 or greater until end of turn. Untap those creatures.",
    steps(json!([{"Continuous": {"affected": cl19_strong(), "mods": [{"SetController": "You"}]}}, {"Untap": {"what": cl19_strong()}}])),
    steps(json!([{"Bind": {"what": cl19_strong(), "as": "t"}}, {"Continuous": {"affected": {"Bound": "t"}, "mods": [{"SetController": "You"}]}}, {"Untap": {"what": {"Bound": "t"}}}])),
    "`Bind` them first"
)]
#[case::cl19_the_number_removed(
    "Otherwise, remove all but one +1/+1 counter from it, then you gain 1 life for each +1/+1 counter removed this way.",
    steps(json!([{"RemoveCounters": {"from": "This", "counter": "+1/+1", "count": {"Bound": "n"}}}, {"GainLife": {"amount": {"Bound": "n"}}}])),
    steps(json!([{"RemoveCounters": {"from": "This", "counter": "+1/+1", "count": {"Bound": "n"}}}, {"GainLife": {"amount": {"R110RemovedThisWay": "+1/+1"}}}])),
    "`R110RemovedThisWay`"
)]
#[case::cl19_past_the_number(
    "For each card less than two a player draws this way, that player gains 2 life.",
    steps(json!([{"GainLife": {"amount": {"Difference": [2, {"Bound": "n"}]}}}])),
    steps(json!([{"GainLife": {"amount": {"Sum": [2, {"Times": {"by": -1, "of": {"Bound": "n"}}}]}}}])),
    "nothing left"
)]
#[case::cl19_an_empty_pile(
    "Put one pile into your hand and the other on the bottom of your library in any order.",
    steps(json!([cl19_piles(), {"May": {"effects": [cl19_to("a", "Hand"), cl19_to("b", "Library")]}}, {"If": {"condition": {"Not": "Performed"}, "then": [cl19_to("b", "Hand"), cl19_to("a", "Library")]}}])),
    steps(json!([cl19_piles(), {"Either": {"first": [cl19_to("a", "Hand"), cl19_to("b", "Library")], "second": [cl19_to("b", "Hand"), cl19_to("a", "Library")]}}])),
    "an empty pile"
)]
#[case::cl19_a_commander_not_in_the_hand(
    "This creature deals 1 damage to you for each card put into your hand this way.",
    steps(json!([{"DealDamage": {"to": "You", "amount": {"CountOf": {"of": {"Bound": "p"}, "filter": []}}}}])),
    steps(json!([{"DealDamage": {"to": "You", "amount": {"CountOf": {"of": {"Bound": "p"}, "filter": [{"In": "Hand"}]}}}}])),
    "903.9b"
)]
#[case::cl18_the_turn_of_a_team(
    "Each spell costs {3} more to cast except during its controller's turn.",
    json!([{"CostModifier": {"applies_to": ["Spell", {"Not": {"ControlledBy": "ActivePlayer"}}], "change": {"Increase": "{3}"}}}]),
    json!([{"CostModifier": {"applies_to": ["Spell", {"ControlledBy": {"PlayersWhere": {"who": "EachPlayer", "test": {"Not": "YourTurn"}}}}], "change": {"Increase": "{3}"}}}]),
    "`YourTurn`"
)]
#[case::clread20_the_opponents_of_a_player(
    "Each of its controller's opponents draws a card.",
    json!([{"PlayersWhere": {"who": "EachPlayer", "test": {"Not": {"Among": {"ControllerOf": "Triggering"}}}}}]),
    json!([{"OpponentsOf": {"ControllerOf": "Triggering"}}]),
    "`OpponentsOf`"
)]
fn a_shape_is_found_in_wrong_rules_only(
    #[case] text: &str,
    #[case] wrong: Value,
    #[case] right: Value,
    #[case] finding: &str,
) {
    let found = shapes(text, &wrong);
    assert!(found.iter().any(|one| one.contains(finding)), "{found:?}");
    assert_eq!(shapes(text, &right), Vec::<String>::new());
}

#[rstest]
#[case::still_what_it_was(
    "Until end of turn, ~ becomes a 4/4 Soldier creature that's still a planeswalker."
)]
#[case::besides_its_types("It becomes a 4/4 Giant creature in addition to its other types.")]
#[case::a_land("Target land becomes a 1/1 creature until end of turn.")]
#[case::an_artifact_creature("~ becomes a 2/2 Golem artifact creature until end of turn.")]
fn a_thing_that_keeps_its_types_may_only_gain_one(#[case] text: &str) {
    let rules = steps(json!([{"Continuous": {"mods": [{"AddType": "Creature"}]}}]));
    assert_eq!(shapes(text, &rules), Vec::<String>::new());
}

#[rstest]
#[case::subtype("Create a Zombie.", json!([{"Subtype": "Goblin"}, "Zombie"]), json!([{"Subtype": "Zombie"}]), "subtype Goblin")]
#[case::subtype_of_the_text("Destroy target Goblin.", json!(["Creature"]), json!([{"Subtype": "Goblin"}]), "subtype Goblin")]
#[case::plural("Goblins you control get +1/+1.", json!(["Creature"]), json!([{"Subtype": "Goblin"}]), "subtype Goblin")]
#[case::outlaws("Outlaws you control get +1/+1.", json!([{"Subtype": "Cleric"}]), json!([{"Subtype": "Rogue"}]), "subtype Cleric")]
#[case::keyword("It gains first strike.", json!([{"AddKeyword": "Trample"}]), json!([{"AddKeyword": "FirstStrike"}]), "keyword Trample")]
#[case::color("Destroy target black creature.", json!([{"Color": "White"}]), json!([{"Color": "Black"}]), "color White")]
#[case::number("Draw three cards.", json!([{"count": 4}, 3]), json!([{"count": 3}]), "number 4")]
#[case::number_of_the_text("Draw four cards.", json!([{"count": 9}]), json!([{"count": 4}]), "number four")]
#[case::other_side_of_a_bound("If you control six or more lands, draw a card.", json!([{"right": 8}]), json!([{"op": "Gt"}, {"right": 5}]), "number 8")]
#[case::counter("Put a stun counter on it.", json!([{"counter": "+1/+1"}]), json!([{"counter": {"Other": "stun"}}]), "stun counter")]
#[case::plain_counter("It enters with a +1/+1 counter on it.", json!(["Draw"]), json!([{"counter": "+1/+1"}]), "+1/+1 counter")]
#[case::stat("Return up to that many target permanents.", json!([{"stat": "Power"}]), json!(["Triggering"]), "stat Power")]
#[case::cost("{2}{G}{W}: Draw a card.", json!([{"Mana": "{2}{G}{G}"}, {"right": 2}]), json!([{"Mana": "{2}{G}{W}"}, {"right": 2}]), "cost {2}{G}{W}")]
#[case::cost_in_another_order("{G}{W}, {T}: Draw a card.", json!([{"Mana": "{G}"}]), json!([{"Mana": "{W}{G}"}]), "cost {G}{W}")]
fn a_name_only_one_side_has_is_found(
    #[case] text: &str,
    #[case] wrong: Value,
    #[case] right: Value,
    #[case] finding: &str,
) {
    let found = names(text, &wrong);
    assert!(found.iter().any(|one| one.contains(finding)), "{found:?}");
    assert_eq!(names(text, &right), Vec::<String>::new());
}

#[rstest]
#[case::a_vengeance_from_anywhere("Sorcery \u{2014} Vengeance", json!([{"Draw": {}}]), true)]
#[case::a_vengeance_from_the_graveyard("Sorcery \u{2014} Vengeance", json!([{"Keyword": "Aftermath"}, {"Draw": {}}]), false)]
#[case::another_sorcery("Sorcery \u{2014} Adventure", json!([{"Draw": {}}]), false)]
fn a_vengeance_is_cast_from_the_graveyard_only(
    #[case] type_line: &str,
    #[case] rules: Value,
    #[case] wrong: bool,
) {
    let mut face = printed("Draw a card.");
    face.type_line = type_line.to_owned();
    let mut found = Vec::new();
    vocabulary::check(&Text::of(&face), &Facts::of(&rules), &mut found);
    assert_eq!(
        found.iter().any(|one| one.contains("Vengeance")),
        wrong,
        "{found:?}"
    );
}

#[rstest]
#[case::reminder("Draw a card. (Then destroy two Goblins.)")]
#[case::ability_word("Goblin Tactics \u{2014} Draw a card.")]
#[case::own_name("When Test Face enters, draw a card.")]
fn words_that_are_no_rules_are_not_read(#[case] text: &str) {
    assert_eq!(names(text, &json!(["Draw"])), Vec::<String>::new());
}

/// The faces of a Scryfall card.
fn faces_of(card: &Value) -> Vec<PrintedFace> {
    let word = |face: &Value, key: &str| face.get(key).and_then(Value::as_str).map(str::to_owned);
    let whole = [card.clone()];
    let faces = card
        .get("card_faces")
        .and_then(Value::as_array)
        .map_or(&whole[..], Vec::as_slice);
    faces
        .iter()
        .map(|face| PrintedFace {
            name: word(face, "name").unwrap_or_default(),
            type_line: word(face, "type_line").unwrap_or_default(),
            oracle_text: word(face, "oracle_text").unwrap_or_default(),
            power: word(face, "power"),
            toughness: word(face, "toughness"),
            ..PrintedFace::default()
        })
        .collect()
}

#[test]
fn every_exception_is_still_needed() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let read = |path: String| std::fs::read_to_string(crates.join(path)).ok();
    let mut idle = Vec::new();
    for &(name, words, _) in EXCEPTIONS {
        let slug = name
            .to_lowercase()
            .replace(['\'', ','], "")
            .replace([' ', '-'], "_");
        let (rules, shown) = [
            ("mtg-cli/drafts", "mtg-cli/drafts/fixtures"),
            ("mtg-cards/cards", "mtg-cards/tests/fixtures/corpus"),
        ]
        .iter()
        .find_map(|(cards, fixtures)| {
            Some((
                read(format!("{cards}/{slug}.json"))?,
                read(format!("{fixtures}/{slug}.json"))?,
            ))
        })
        .unwrap_or_else(|| panic!("no files of {name}"));
        let card: Card = serde_json::from_str(&rules).unwrap();
        let shown = faces_of(&serde_json::from_str(&shown).unwrap());
        let needed = card.faces.iter().zip(&shown).any(|(face, shown)| {
            face.name == name
                && every_finding(face, shown)
                    .iter()
                    .any(|found| found.contains(words))
        });
        if !needed {
            idle.push(format!("{name}: nothing finds `{words}` any more"));
        }
    }
    assert!(idle.is_empty(), "{}", idle.join("\n"));
}

fn trigger(when: Value, fields: Value) -> Value {
    let mut rules = json!([{ "Triggered": {} }]);
    rules[0]["Triggered"] = fields;
    rules[0]["Triggered"]["when"] = when;
    rules
}

#[rstest]
#[case::your_step(
    "At the beginning of your upkeep, draw a card.",
    trigger(json!({"StepBegins": {"step": "Upkeep"}}), json!({})),
    trigger(json!({"StepBegins": {"step": "Upkeep", "whose": "You"}}), json!({})),
    "`whose`"
)]
#[case::a_condition_asked_again(
    "At the beginning of your upkeep, if this card is in your graveyard, you may pay 1 life.",
    trigger(json!({"StepBegins": {"whose": "You"}}), json!({"from": "Graveyard"})),
    trigger(json!({"StepBegins": {"whose": "You"}}), json!({"from": "Graveyard", "if": {"Compare": 1}})),
    "CR 603.4"
)]
#[case::a_condition_no_word_asks_for(
    "Whenever Test Face and at least one Human attack, draw a card.",
    trigger(json!({"Attacks": ["This"]}), json!({"if": {"CountOf": {"op": "Ge"}}})),
    trigger(json!({"Attacks": ["This"]}), json!({"if": {"AtTrigger": {"CountOf": {"op": "Ge"}}}})),
    "`AtTrigger`"
)]
#[case::a_step_of_the_event(
    "Whenever you untap a permanent during your untap step, draw a card.",
    trigger(json!({"Untapped": []}), json!({"if": {"Step": "Untap"}})),
    trigger(json!({"Untapped": []}), json!({"if": {"AtTrigger": {"Step": "Untap"}}})),
    "`AtTrigger`"
)]
#[case::until_end_of_turn_whenever(
    "Until end of turn, whenever a creature dies, draw a card.",
    steps(json!([{"DelayedTrigger": {"once": false}}])),
    steps(json!([{"DelayedTrigger": {"once": false, "this_turn": true}}])),
    "rest of the game"
)]
#[case::two_cards_at_once(
    "Put a creature card and/or a land card from your hand onto the battlefield.",
    steps(json!([{"Move": {"what": {"Bound": "a"}, "to": {"Battlefield": {}}}}, {"Move": {"what": {"Bound": "b"}, "to": {"Battlefield": {}}}}])),
    steps(json!([{"Move": {"what": {"Union": [{"Bound": "a"}, {"Bound": "b"}]}, "to": {"Battlefield": {}}}}])),
    "one after the other"
)]
#[case::a_pair_put_onto_the_battlefield(
    "Search your library for a Forest card and a Plains card, put them onto the battlefield tapped, then shuffle.",
    steps(json!([{"Move": {"what": {"Bound": "a"}, "to": {"Battlefield": {}}}}, {"Move": {"what": {"Bound": "b"}, "to": {"Battlefield": {}}}}])),
    steps(json!([{"Move": {"what": {"Union": [{"Bound": "a"}, {"Bound": "b"}]}, "to": {"Battlefield": {}}}}])),
    "one after the other"
)]
#[case::shares_with_itself(
    "If two cards that share a color were milled this way, repeat this process.",
    steps(json!([{"If": {"condition": {"CountOf": {"subject": {"Bound": "m"}, "selector": [{"SharesColor": {"Bound": "m"}}]}}}}])),
    steps(json!([{"If": {"condition": {"CountOf": {"subject": {"Bound": "m"}, "selector": [{"SharesColor": "Candidate"}]}}}}])),
    "with itself"
)]
#[case::as_long_as_you_control(
    "It doesn't untap for as long as you control this creature.",
    steps(json!([{"Continuous": {"duration": "WhileSourceOnBattlefield"}}])),
    steps(json!([{"Continuous": {"duration": "WhileYouControlSource"}}])),
    "`WhileYouControlSource`"
)]
#[case::when_you_do(
    "If a creature would die, exile it instead. When you do, create a token.",
    json!([{"Replacement": {"by": {"Instead": [{"Exile": {}}, {"CreateToken": {}}]}}}]),
    json!([{"Replacement": {"by": {"Instead": [{"Exile": {}}, {"Reflexive": {"effects": [{"CreateToken": {}}]}}]}}}]),
    "`Reflexive`"
)]
#[case::you_attacked(
    "If you attacked with a token this turn, draw a card.",
    steps(json!([{"Tally": {"event": "Attacked", "who": "EachPlayer"}}])),
    steps(json!([{"Tally": {"event": "Attacked", "who": "You"}}])),
    "every player count"
)]
#[case::another_spell(
    "If you've cast another spell this turn, draw a card.",
    steps(json!([{"Compare": {"left": {"Tally": {"event": "SpellCast"}}, "op": "Ge", "right": 2}}])),
    steps(json!([{"Compare": {"left": {"Tally": {"event": "SpellCast", "filter": ["Other"]}}, "op": "Ge", "right": 1}}])),
    "CR 707.10"
)]
#[case::whom_it_attacks(
    "Put it onto the battlefield tapped and attacking that player.",
    steps(json!([{"JoinAttack": {"what": {"Bound": "c"}}}])),
    steps(json!([{"JoinAttack": {"what": {"Bound": "c"}, "against": "Against"}}])),
    "CR 508.4"
)]
#[case::is_dealt_damage(
    "Whenever Test Face is dealt damage, draw a card.",
    trigger(json!({"DealsDamage": {"source": [], "to": "This"}}), json!({})),
    trigger(json!({"Batch": {"DealsDamage": {"source": [], "to": "This"}}}), json!({})),
    "`Batch`"
)]
#[case::damage_to_your_opponents(
    "Whenever one or more Pirates you control deal damage to your opponents, draw a card.",
    trigger(json!({"Batch": {"DealsDamage": {"to": "Opponents"}}}), json!({})),
    trigger(json!({"Batch": {"AllPlayers": {"DealsDamage": {"to": "Opponents"}}}}), json!({})),
    "`AllPlayers`"
)]
#[case::first_counters(
    "Whenever counters are put on a creature, if it's the first time, draw a card.",
    trigger(json!({"CountersPut": {}}), json!({"if": {"Compare": {"left": 0, "op": "Eq", "right": 1}}})),
    trigger(json!({"Batch": {"CountersPut": {"each": true}}}), json!({"if": {"AtTrigger": {"Compare": {"left": 0, "op": "Eq", "right": "Triggering"}}}})),
    "count the batch"
)]
#[case::once_each_turn(
    "Once each turn, you may cast a spell from exile.",
    json!([{"Rule": {"rule": {"MayCast": {"once": true}}}}]),
    json!([{"Rule": {"rule": {"MayCast": {"once": true, "any_turn": true}}}}]),
    "`any_turn`"
)]
#[case::once_during_your_turns(
    "Once during each of your turns, you may cast a spell from exile.",
    json!([{"Rule": {"rule": {"MayCast": {"once": true, "any_turn": true}}}}]),
    json!([{"Rule": {"rule": {"MayCast": {"once": true}}}}]),
    "in every turn"
)]
#[case::a_copy_is_cast(
    "Copy that card. You may cast the copy.",
    steps(json!([{"CastFromZone": {"what": {"Bound": "c"}, "play": true}}])),
    steps(json!([{"CastFromZone": {"what": {"Bound": "c"}}}])),
    "CR 305.1"
)]
#[case::the_mode_of_a_trigger(
    "When Test Face enters, choose one \u{2014}\n\u{2022} Draw a card.\n\u{2022} Scry 1.",
    trigger(json!("Enters"), json!({"effects": [{"OneOf": {}}]})),
    trigger(json!("Enters"), json!({"effects": [{"Modal": {}}]})),
    "CR 700.2"
)]
fn a_wrong_time_is_found(
    #[case] text: &str,
    #[case] wrong: Value,
    #[case] right: Value,
    #[case] finding: &str,
) {
    let read = |rules: &Value| {
        let mut found = Vec::new();
        timing::check(&Text::of(&printed(text)), rules, &mut found);
        found
    };
    let found = read(&wrong);
    assert!(found.iter().any(|one| one.contains(finding)), "{found:?}");
    assert_eq!(read(&right), Vec::<String>::new());
}

#[rstest]
#[case::a_land_among_the_permanent_cards("Return target nonland permanent card from your graveyard to your hand.", json!([{"AnyOf": [{"Type": "Artifact"}, {"Type": "Battle"}]}]), json!([{"Not": {"Type": "Land"}}, {"AnyOf": [{"Type": "Artifact"}, {"Type": "Battle"}]}]), "nonland")]
#[case::your_next_turn_is_before_the_upkeep("It's a creature until your next upkeep.", json!([{"duration": "UntilYourNextTurn"}]), json!([{"duration": "UntilYourNextUpkeep"}]), "until your next upkeep")]
#[case::the_beginning_of_the_upkeep("Until the beginning of your next upkeep, you may play that card.", json!([{"duration": "UntilYourNextTurn"}]), json!([{"duration": "UntilYourNextUpkeep"}]), "next upkeep")]
#[case::the_beginning_of_the_upkeep_is_said("Until the beginning of your next upkeep, you may play that card.", json!([{"duration": "UntilYourNextTurn"}]), json!([{"duration": "UntilYourNextUpkeep"}]), "beginning of * upkeep")]
#[case::a_won_flip("Flip a coin. If you win the flip, draw a card. If you lose the flip, discard a card.", json!([{"FlipCoin": {"lose": [{"Discard": {}}, {"Draw": {}}]}}]), json!([{"FlipCoin": {"win": [{"Draw": {}}], "lose": [{"Discard": {}}]}}]), "win/wins the flip")]
#[case::a_lost_flip("Flip a coin. If that player loses the flip, they discard a card.", json!([{"FlipCoin": {"win": [{"Discard": {}}]}}]), json!([{"FlipCoin": {"lose": [{"Discard": {}}]}}]), "lose/loses the flip")]
#[case::a_clash_is_no_flip("Flip a coin. If you win the flip, clash with an opponent.", json!([{"FlipCoin": {"lose": [{"Clash": {"win": []}}]}}]), json!([{"FlipCoin": {"win": [{"Clash": {}}]}}]), "win/wins the flip")]
fn clread20_a_word_the_rules_leave_out_is_found(
    #[case] text: &str,
    #[case] wrong: Value,
    #[case] right: Value,
    #[case] finding: &str,
) {
    let found = |rules: &Value| words::check(&Text::of(&printed(text)), &Facts::of(rules));
    let said = found(&wrong);
    assert!(said.iter().any(|one| one.contains(finding)), "{said:?}");
    let right = found(&right);
    assert!(!right.iter().any(|one| one.contains(finding)), "{right:?}");
}

/// "Hexproof" asked of a card means each variant of it, the five colors together (CR 702.11e).
#[rstest]
#[case::every_color(&["White", "Blue", "Black", "Red", "Green"], "Put a hexproof counter on it.", 0)]
#[case::a_color_left_out(&["White", "Blue", "Black", "Red"], "Put a hexproof counter on it.", 4)]
#[case::no_word_asks_for_it(&["White", "Blue", "Black", "Red", "Green"], "Put a flying counter on it.", 5)]
fn cl20_colors_the_text_does_not_name(
    #[case] colors: &[&str],
    #[case] text: &str,
    #[case] findings: usize,
) {
    let rules: Vec<Value> = colors
        .iter()
        .map(|color| json!({"HasKeyword": {"HexproofFrom": [{"Color": color}]}}))
        .collect();
    let rules = Value::from(rules);
    let mut found = Vec::new();
    vocabulary::check(&Text::of(&printed(text)), &Facts::of(&rules), &mut found);
    let of_colors = found.iter().filter(|one| one.contains("the color"));
    assert_eq!(of_colors.count(), findings, "{found:?}");
}

#[rstest]
#[case::the_target(json!([{"DamagedBy": "This"}]), 1)]
#[case::whoever_was_dealt_it(json!(["DamagedThisWay"]), 0)]
fn cl20_dealt_damage_this_way(#[case] rules: Value, #[case] findings: usize) {
    let text =
        "It deals 3 damage to target creature. If a Werewolf is dealt damage this way, destroy it.";
    let found = words::check(&Text::of(&printed(text)), &Facts::of(&rules));
    let asked = found
        .iter()
        .filter(|one| one.contains("dealt damage this way"));
    assert_eq!(asked.count(), findings, "{found:?}");
}

#[rstest]
#[case::asked_again_as_it_resolves(json!({"when": {"ZoneChange": {"what": ["This"], "to": "Battlefield"}}, "if": {"Matches": {"subject": "This", "selector": ["Untapped"]}}}), 1)]
#[case::part_of_the_event(json!({"when": {"ZoneChange": {"what": ["This", "Untapped"], "to": "Battlefield"}}}), 0)]
fn cl20_enters_untapped_is_the_event(#[case] rules: Value, #[case] findings: usize) {
    let text = "When this land enters untapped, create a Food token.";
    let found = words::check(&Text::of(&printed(text)), &Facts::of(&rules));
    let asked = found.iter().filter(|one| one.contains("enters untapped"));
    assert_eq!(asked.count(), findings, "{found:?}");
}

#[rstest]
#[case::whatever_attacks_now("Whenever you attack with eight or more creatures, those creatures get +4/+4 until end of turn.", json!({"affected": {"Each": ["Attacking"]}}), 1)]
#[case::they_who_attacked("Whenever one or more creatures you control attack, they gain indestructible until end of turn.", json!({"affected": {"Each": ["Attacking"]}}), 1)]
#[case::the_group_declared("Whenever you attack with eight or more creatures, those creatures get +4/+4 until end of turn.", json!({"affected": "Triggering"}), 0)]
#[case::all_that_attack("Whenever you attack with three or more creatures, attacking creatures gain trample until end of turn.", json!({"affected": {"Each": ["Attacking"]}}), 0)]
fn cl20_those_who_were_declared(#[case] text: &str, #[case] rules: Value, #[case] findings: usize) {
    let found = words::check(&Text::of(&printed(text)), &Facts::of(&rules));
    let asked = (found.iter())
        .filter(|one| one.contains(", those creatures`") || one.contains(", they`"));
    assert_eq!(asked.count(), findings, "{found:?}");
}
