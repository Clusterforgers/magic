//! Goal: modes that each add a cost, modes that each need another opponent, a base size as one quality, an entry from a
//! graveyard or by a cast from it, and a cost paid instead read back as printed; another cost, number, name, player,
//! zone or characteristic in the clause or in the data is refused.
use rstest::rstest;

use super::*;

/// A part of a text and what stands there in a near miss.
type Swaps<'a> = &'a [(&'a str, &'a str)];

#[rstest]
#[case::a_spree(
    r#"{"Spell":{"effects":[{"Modal":{"choose":{"min":1,"max":3},"mode_costs":["{1}","{2}","{3}{W}{W}"],"modes":[{"effects":[{"Draw":{}}]},{"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]},{"effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}]}]}}]}}"#,
    "Spree\n+ {1} — Draw a card.\n+ {2} — Destroy target creature.\n+ {3}{W}{W} — Destroy all creatures.",
    &[
        ("Spree", "Tiered"),
        ("{1}", "{2}"),
        ("{2}", "{1}"),
        ("{3}{W}{W}", "{3}{W}"),
        ("Draw a card", "Draw two cards"),
        ("+ {2} — Destroy target creature.\n", ""),
        ("+ {1}", "• {1}"),
    ],
    &[
        (r#""max":3"#, r#""max":2"#),
        (r#""min":1"#, r#""min":0"#),
        (r#"["{1}","{2}""#, r#"["{2}","{1}""#),
        (r#""{3}{W}{W}""#, r#""{3}{W}{W}{W}""#),
        (r#""choose":{"min":1,"max":3},"#, ""),
        (r#""mode_costs":["{1}","{2}","{3}{W}{W}"],"#, ""),
    ],
)]
#[case::tiers(
    r#"{"Spell":{"effects":[{"Modal":{"mode_costs":["{0}","{2}"],"modes":[{"label":"Cross-Slash","targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"Destroy":{"what":{"Target":0}}}]},{"label":"Omnislash","effects":[{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}]}]}}]}}"#,
    "Tiered\n• Cross-Slash — {0} — Destroy target creature.\n• Omnislash — {2} — Destroy all creatures.",
    &[
        ("Tiered", "Spree"),
        ("Tiered", "Choose one —"),
        ("{0}", "{1}"),
        ("Omnislash — {2}", "Omnislash"),
        ("Omnislash", "Blade Beam"),
        ("Cross-Slash — ", ""),
    ],
    &[
        (r#"["{0}","{2}"]"#, r#"["{2}","{0}"]"#),
        (r#""label":"Omnislash","#, ""),
        (r#""Modal":{"#, r#""Modal":{"choose":{"min":1,"max":2},"#),
        (r#""mode_costs":["{0}","{2}"],"#, ""),
    ],
)]
#[case::a_mode_for_each_opponent(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},"effects":[{"Modal":{"choose":{"min":1,"max":{"Players":"Opponents"}},"different_players":true,"modes":[{"targets":[{"what":"Opponent"}],"effects":[{"Discard":{"who":{"Target":0},"count":2}}]},{"targets":[{"what":"Opponent"}],"effects":[{"LoseLife":{"who":{"Target":0},"amount":5}}]},{"targets":[{"what":"Opponent"}],"effects":[{"Mill":{"who":{"Target":0},"count":4}}]}]}}]}}"#,
    "When ~ dies, choose one or more. Each mode must target a different player.\n• Target opponent discards two cards.\n• Target opponent loses 5 life.\n• Target opponent mills four cards.",
    &[
        (" Each mode must target a different player.", ""),
        ("one or more", "one"),
        ("different player", "different opponent"),
        ("Target opponent loses", "Target player loses"),
        ("two cards", "a card"),
    ],
    &[
        (r#""different_players":true,"#, ""),
        (r#""min":1"#, r#""min":0"#),
        (r#"{"Players":"Opponents"}"#, r#"{"Players":"EachPlayer"}"#),
        (r#""what":"Opponent""#, r#""what":"Player""#),
        (r#"{"Players":"Opponents"}"#, "1"),
    ],
)]
#[case::a_base_size(
    r#"{"Triggered":{"when":{"Attacks":{"what":["This"]}},"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"Compare":{"stat":"BasePower","op":"Eq","to":1}},{"Compare":{"stat":"BaseToughness","op":"Eq","to":2}},"Other",{"ControlledBy":"You"}]},"mods":[{"AddKeyword":"Trample"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Whenever ~ attacks, each other creature you control with base power and toughness 1/2 gains trample until end of turn.",
    &[
        ("1/2", "2/1"),
        ("1/2", "1/1"),
        ("base power", "power"),
        ("with base power and toughness 1/2 ", ""),
        ("each other", "each"),
    ],
    &[
        (r#""BasePower""#, r#""Power""#),
        (r#""BaseToughness""#, r#""Toughness""#),
        (r#""op":"Eq","to":2"#, r#""op":"Ge","to":2"#),
        (r#""op":"Eq","to":1"#, r#""op":"Le","to":1"#),
        (r#"{"Compare":{"stat":"BasePower","op":"Eq","to":1}},"#, ""),
    ],
)]
#[case::from_a_graveyard_either_way(
    r#"{"Triggered":{"when":{"AnyOf":[{"ZoneChange":{"what":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"ControlledBy":"You"}},{"Not":"Other"}]}},"This"]}],"from":"Graveyard","to":"Battlefield"}},{"ZoneChange":{"what":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Creature"}},{"Not":{"ControlledBy":"You"}},{"Not":"Other"}]}},"This"]},{"WasCast":{"by":"You","from":"Graveyard"}}],"to":"Battlefield"}}]},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#,
    "Whenever ~ or another creature you control enters, if that creature entered from a graveyard or you cast it from a graveyard, put a +1/+1 counter on ~.",
    &[
        ("from a graveyard or", "from exile or"),
        ("or you cast it from a graveyard", ""),
        ("you cast it", "an opponent cast it"),
        ("another creature you control", "another creature"),
        ("+1/+1", "-1/-1"),
    ],
    &[
        (r#""from":"Graveyard","to""#, r#""from":"Exile","to""#),
        (r#"{"by":"You","from":"Graveyard"}"#, r#"{"by":"You"}"#),
        (r#"{"by":"You","from":"Graveyard"}"#, r#"{"by":"You","from":"Hand"}"#),
    ],
)]
#[case::a_found_land_becomes_a_creature(
    r#"{"Spell":{"effects":[{"Search":{"filter":[{"Type":"Land"},{"Supertype":"Basic"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":{"Battlefield":{}},"as":"moved"}},{"Shuffle":{}},{"Continuous":{"affected":{"Bound":"moved"},"mods":[{"SetPT":{"power":4,"toughness":3}},{"AddSubtype":"Insect"},{"AddType":"Creature"},{"AddKeyword":"Haste"}],"duration":"UntilEndOfTurn"}}]}}"#,
    "Search your library for a basic land card, put it onto the battlefield, then shuffle. Until end of turn, that land becomes a 4/3 Insect creature with haste. It's still a land.",
    &[
        (" It's still a land.", ""),
        ("still a land", "a land"),
        ("that land", "that creature"),
        ("4/3", "3/4"),
        ("Until end of turn, that", "That"),
        ("becomes", "is"),
        ("a basic land", "a land"),
    ],
    &[
        (r#"{"AddType":"Creature"}"#, r#"{"SetTypes":["Creature"]}"#),
        (r#""duration":"UntilEndOfTurn""#, r#""duration":"Forever""#),
        (r#""Battlefield":{}"#, r#""Battlefield":{"tapped":true}"#),
        (r#""power":4"#, r#""power":3"#),
    ],
)]
#[case::a_cost_paid_instead(
    r#"{"Spell":{"effects":[{"If":{"condition":{"CastWith":"Alternative"},"then":[{"Discard":{}}]}},{"Draw":{"count":3}}]}}"#,
    "If the {1}{B} cost was paid, discard a card. Draw three cards.",
    &[
        ("was paid", "wasn't paid"),
        ("If the", "Unless the"),
        ("Draw three", "Draw two"),
    ],
    &[
        (r#""CastWith":"Alternative""#, r#""CastWith":"Prowl""#),
        (r#"{"CastWith":"Alternative"}"#, r#"{"Not":{"CastWith":"Alternative"}}"#),
    ],
)]
fn czh_shared_parts_and_near_misses(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] texts: Swaps,
    #[case] data: Swaps,
) {
    let ability = |json: &str| serde_json::from_str::<Ability>(json).unwrap();
    assert!(clx_says(&ability(json), clause), "refused: {clause}");
    for (from, to) in texts {
        let near = clause.replacen(from, to, 1);
        assert_ne!(near, clause, "{from}");
        assert!(!clx_says(&ability(json), &near), "accepted: {near}");
    }
    for (from, to) in data {
        let near = json.replacen(from, to, 1);
        assert_ne!(near, json, "{from}");
        assert!(!clx_says(&ability(&near), clause), "accepted: {near}");
    }
}

#[rstest]
#[case::a_countered_spell_to_its_owners_hand(
    r#"{"Spell":{"targets":[{"what":{"Object":["Spell"]}}],"effects":[{"Shield":{"when":{"Countered":{"what":[{"Is":{"Target":0}},"Spell"]}},"by":{"MoveTo":"Hand"},"duration":"UntilEndOfTurn"}},{"Counter":{"what":{"Target":0}}}]}}"#,
    "Counter target spell. If that spell is countered this way, put it into its owner's hand instead of into that player's graveyard.",
    &[
        (r#"{"MoveTo":"Hand"}"#, r#"{"MoveTo":"Exile"}"#),
        (r#"{"MoveTo":"Hand"}"#, r#"{"MoveTo":"Command"}"#),
        (r#"[{"Is":{"Target":0}},"Spell"]"#, r#"["Spell"]"#),
        (r#""duration":"UntilEndOfTurn""#, r#""duration":"Forever""#),
    ],
)]
fn czh_written_whole_and_near_misses(#[case] json: &str, #[case] text: &str, #[case] data: Swaps) {
    let texts = |json: &str| {
        let ability: Ability = serde_json::from_str(json).unwrap();
        written_variants(&ability)
    };
    assert!(
        texts(json).iter().any(|one| one == text),
        "{:?}",
        texts(json)
    );
    for (from, to) in data {
        let near = json.replacen(from, to, 1);
        assert_ne!(near, json, "{from}");
        assert!(
            !texts(&near).iter().any(|one| one == text),
            "written: {near}"
        );
    }
}

#[rstest]
#[case::an_equip_cost_less_the_power_of_its_target(
    r#"{"Activated":{"cost":[{"Mana":"{10}"},{"Changed":{"change":"Reduce","mana":"{1}","per":{"Stat":{"of":{"Target":0},"stat":"Power"}}}}],"timing":"Sorcery","targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"effects":[{"Attach":{"what":"This","to":{"Target":0}}}]}}"#,
    "Equip {10}. This ability costs {X} less to activate, where X is the power of the creature it targets.",
    &[
        (r#""{10}""#, r#""{9}""#),
        (r#""mana":"{1}""#, r#""mana":"{2}""#),
        (r#""stat":"Power""#, r#""stat":"Toughness""#),
        (r#""change":"Reduce""#, r#""change":"Increase""#),
        (r#""of":{"Target":0}"#, r#""of":"This""#),
        (r#""timing":"Sorcery","#, ""),
    ],
)]
fn czh_equip_line_and_near_misses(#[case] json: &str, #[case] text: &str, #[case] data: Swaps) {
    let line = |json: &str| {
        let ability: Ability = serde_json::from_str(json).unwrap();
        crate::compile::equip_line(&[ability]).map(|(line, _)| line)
    };
    assert_eq!(line(json).as_deref(), Some(text));
    for (from, to) in data {
        let near = json.replacen(from, to, 1);
        assert_ne!(near, json, "{from}");
        assert_ne!(line(&near).as_deref(), Some(text), "written: {near}");
    }
}
