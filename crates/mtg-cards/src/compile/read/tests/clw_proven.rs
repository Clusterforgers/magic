//! Goal: clauses whose rules took another shape read back: endure asks the creature's controller, a spell is cast out of a
//! hand looked at and out of exile without a choice before it, a price counts for every step it stands before, a copy is
//! followed by what is done once it entered, an Aura returns only what it can hold; near misses are refused on both sides.
use rstest::rstest;

use super::czb_toward::{Swaps, refused};

#[rstest]
#[case::endures(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":"Token"},"Other"],"to":"Battlefield"}},"effects":[{"If":{"condition":{"Compare":{"left":{"AnyCounters":"This"},"op":"Ge","right":1}},"then":[{"If":{"condition":{"Compare":{"left":{"Count":[{"Is":"Triggering"},{"In":"Battlefield"},{"CanGetCounter":"+1/+1"}]},"op":"Ge","right":1}},"then":[{"OneOf":{"who":{"ControllerOf":"Triggering"},"options":[[{"PutCounters":{"on":"Triggering","counter":"+1/+1","count":{"AnyCounters":"This"}}}],[{"CreateToken":{"who":{"ControllerOf":"Triggering"},"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]]}}],"otherwise":[{"CreateToken":{"who":{"ControllerOf":"Triggering"},"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]}}]}}]}}"#,
    "Whenever another nontoken creature you control enters, it endures X, where X is the number of counters on this creature.",
    &[
        ("it endures X", "it endures 2"),
        ("it endures", "this creature endures"),
        ("another nontoken", "another"),
    ],
    &[
        (r#""options":[[{"PutCounters":{"on":"Triggering","counter":"+1/+1""#, r#""options":[[{"PutCounters":{"on":"Triggering","counter":"-1/-1""#),
        (r#""OneOf":{"who":{"ControllerOf":"Triggering"}"#, r#""OneOf":{"who":"EachPlayer""#),
        (r#","otherwise":[{"CreateToken":{"who":{"ControllerOf":"Triggering"},"token":{"Sized":{"size":{"AnyCounters":"This"},"token":{"name":"Spirit","colors":["White"],"types":["Creature"],"subtypes":["Spirit"]}}}}}]"#, ""),
        (r#"{"CreateToken":{"who":{"ControllerOf":"Triggering"}"#, r#"{"CreateToken":{"who":"Opponents""#),
        (r#""colors":["White"]"#, r#""colors":["Black"]"#),
    ],
)]
#[case::a_spell_out_of_a_hand(
    r#"{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"LookAtHand":{"of":"Triggering"}},{"CastFromZone":{"what":{"Each":[{"OwnedBy":"Triggering"},{"In":"Hand"}]},"free":true}}]}}"#,
    "Whenever this creature deals combat damage to a player, look at that player's hand. You may cast a spell from among those cards without paying its mana cost.",
    &[
        (" without paying its mana cost", ""),
        ("You may cast a spell", "You may cast any number of spells"),
        ("look at that player's hand", "that player reveals their hand"),
        ("You may cast", "That player may cast"),
    ],
    &[
        (r#","free":true"#, ""),
        (r#"{"In":"Hand"}"#, r#"{"In":"Graveyard"}"#),
        (r#"{"OwnedBy":"Triggering"}"#, r#"{"OwnedBy":"You"}"#),
        (r#"{"LookAtHand":{"of":"Triggering"}}"#, r#"{"LookAtHand":{"of":"You"}}"#),
        (r#"{"LookAtHand":{"of":"Triggering"}},"#, ""),
    ],
)]
#[case::a_spell_out_of_exile(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":[{"WasCast":{"by":"You"}},"This"],"to":"Battlefield"}},"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Shield":{"when":{"Countered":{"what":[{"Is":{"Target":0}},"Spell"]}},"by":{"MoveTo":"Exile"},"duration":"UntilEndOfTurn"}},{"Counter":{"what":{"Target":0},"as":"countered"}},{"CastFromZone":{"what":{"Each":[{"Is":{"Bound":"countered"}},{"In":"Exile"}]},"free":true}}]}}"#,
    "When this creature enters, if you cast it, counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard, then you may cast it without paying its mana cost.",
    &[
        (" without paying its mana cost", ""),
        ("then you may cast it", "then its owner may cast it"),
        ("exile it instead of putting it into its owner's graveyard, then ", ""),
    ],
    &[
        (r#"{"Each":[{"Is":{"Bound":"countered"}},{"In":"Exile"}]},"free":true"#, r#"{"Each":[{"Is":{"Bound":"countered"}},{"In":"Exile"}]}"#),
        (r#"{"Is":{"Bound":"countered"}},{"In":"Exile"}"#, r#"{"In":"Exile"}"#),
        (r#"{"Is":{"Bound":"countered"}},{"In":"Exile"}"#, r#"{"Is":{"Bound":"countered"}},{"In":"Graveyard"}"#),
    ],
)]
#[case::for_each_counts_both_steps(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"LookAtTop":{"who":"EachPlayer","as":"top"}},{"Reveal":{"what":{"Bound":"top"}}},{"AddMana":{"mana":{"Fixed":["Green"]},"times":{"Count":[{"Is":{"Bound":"top"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Not":{"Type":"Land"}}]}}},{"GainLife":{"amount":{"Count":[{"Is":{"Bound":"top"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Not":{"Type":"Land"}}]}}},{"Draw":{"who":"EachPlayer"}}]}}"#,
    "{T}: Each player reveals the top card of their library. For each nonland card revealed this way, add {G} and you gain 1 life. Then each player draws a card.",
    &[
        ("For each nonland card revealed this way, add {G} and you gain 1 life", "Add {G} and you gain 1 life"),
        ("gain 1 life", "gain 2 life"),
        ("For each nonland card", "For each land card"),
    ],
    &[
        (r#","times":{"Count":[{"Is":{"Bound":"top"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Not":{"Type":"Land"}}]}"#, ""),
        (r#""amount":{"Count":[{"Is":{"Bound":"top"}},{"AnyOf":[{"In":"Battlefield"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Stack"}]},{"Not":{"Type":"Land"}}]}"#, r#""amount":1"#),
    ],
)]
#[case::a_copy_with_a_mana_value(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":[{"Type":"Creature"},{"Compare":{"stat":"ManaValue","op":"Le","to":{"ManaSpent":{"of":null}}}}],"except":[{"AddSubtype":"Bird"},{"AddKeyword":"Flying"}]}}}}"#,
    "You may have this creature enter as a copy of any creature on the battlefield with mana value less than or equal to the amount of mana spent to cast this creature, except it's a Bird in addition to its other types and it has flying.",
    &[
        (" with mana value less than or equal to the amount of mana spent to cast this creature", ""),
        ("less than or equal", "greater than or equal"),
        ("any creature on the battlefield", "any creature card in a graveyard"),
        (" and it has flying", ""),
    ],
    &[
        (r#","to":{"ManaSpent":{"of":null}}"#, r#","to":3"#),
        (r#""op":"Le""#, r#""op":"Ge""#),
        (r#"{"Type":"Creature"}"#, r#"{"Type":"Artifact"}"#),
    ],
)]
#[case::a_copy_and_what_follows(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsCopy":{"of":[{"Type":"Creature"},{"In":"Graveyard"}],"except":[{"AddKeyword":"Flying"}],"r707_when_you_do":[{"Exile":{"what":{"Bound":"copied"}}}]}}}}"#,
    "You may have this creature enter as a copy of any creature card in a graveyard, except it has flying. When you do, exile that card.",
    &[
        (" When you do, exile that card.", ""),
        ("exile that card", "return that card to its owner's hand"),
        ("exile that card", "exile this creature"),
        ("in a graveyard", "in your graveyard"),
    ],
    &[
        (r#","r707_when_you_do":[{"Exile":{"what":{"Bound":"copied"}}}]"#, ""),
        (r#"{"Exile":{"what":{"Bound":"copied"}}}"#, r#"{"Exile":{"what":"This"}}"#),
        (r#"{"In":"Graveyard"}"#, r#"{"In":"Battlefield"}"#),
    ],
)]
#[case::what_an_aura_returns(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"AnyOf":[{"Subtype":"Aura"},{"Subtype":"Equipment"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]},"bounds":{"min":0,"max":99}}],"effects":[{"Move":{"what":{"Target":0},"to":{"BattlefieldAttached":{"to":"Attached","or_stays":true}}}}]}}"#,
    "When this Aura enters, return any number of target Aura and/or Equipment cards from your graveyard to the battlefield attached to enchanted creature.",
    &[
        (" attached to enchanted creature", ""),
        ("any number of target", "target"),
        ("from your graveyard", "from a graveyard"),
    ],
    &[
        (r#","or_stays":true"#, ""),
        (r#""to":"Attached""#, r#""to":"This""#),
        (r#""min":0,"max":99"#, r#""min":1,"max":1"#),
    ],
)]
fn a_clause_and_its_rules_alone_read_as_each_other(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
