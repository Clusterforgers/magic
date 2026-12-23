//! Goal: rules of the pieces en1 adds read back as printed (a spell or land played that enters tapped, another player who amasses, a player who can't lose life, abilities had that work once each turn, a counter on the exiled card, an ability given only to a creature without it, a kind of counter for each other creature, spells of one mana value barred, a card each opponent exiles to play, all the targets of one spell as one event); data with one part changed never does.
use super::*;

/// Whether some wording the checker accepts for the rules is the clause.
fn en1_written(json: &str, clause: &str) -> bool {
    written_variants(&ability(json))
        .iter()
        .any(|wording| same_written_text(wording, clause))
}

const EN1_AZOG: (&str, &str) = (
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"targets":[{"what":{"Object":[{"Type":"Creature"},"Other"]},"bounds":{"min":0,"max":1}}],"effects":[{"Destroy":{"what":{"Target":0}}},{"Amass":{"who":{"ControllerOf":{"Target":0}},"subtype":"Goblin","count":{"Stat":{"of":{"Target":0},"stat":"Power"}}}},{"If":{"condition":{"Matches":{"subject":{"Departed":{"Target":0}},"selector":[{"ControlledBy":"You"}]}},"then":[{"Draw":{}}]}}]}}"#,
    "When ~ enters, destroy up to one other target creature. Its controller amasses Goblins X, where X is that creature's power. If you controlled that creature, draw a card.",
);
const EN1_SAFEGUARD: (&str, &str) = (
    r#"{"Spell":{"effects":[{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},"HasAnyCounter"]},"as":"holder"}},{"PutCountersOf":{"on":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"},{"Not":{"Is":{"Bound":"holder"}}}]},"of":{"Bound":"holder"},"each":1,"one_kind":true}}]}}"#,
    "Choose a kind of counter on a creature you control. Put a counter of that kind on each other creature you control.",
);
const EN1_LIVES: (&str, &str) = (
    r#"{"Spell":{"effects":[{"Continuous":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Hexproof"},{"AddKeyword":"Indestructible"}],"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"PlayersHave":{"who":"EachPlayer","keyword":"Hexproof"}},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"CantLoseLife":"EachPlayer"},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"CantLoseGame":{"who":"EachPlayer","opponents_cant_win":true}},"duration":"UntilEndOfTurn"}}]}}"#,
    "All creatures gain hexproof and indestructible until end of turn. Players gain hexproof until end of turn. Players can't lose life this turn and players can't lose the game or win the game this turn.",
);
const EN1_KALDRING: (&str, &str) = (
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Supertype":"Snow"},{"AnyOf":[{"Type":"Artifact"},{"Type":"Battle"},{"Type":"Creature"},{"Type":"Enchantment"},{"Type":"Land"},{"Type":"Planeswalker"}]},{"In":"Graveyard"},{"OwnedBy":"You"}]}}],"effects":[{"Rule":{"rule":{"MayCast":{"from":"Graveyard","only":{"Target":0},"play":true,"riders":["EntersTapped"]}},"duration":"UntilEndOfTurn"}}]}}"#,
    "{T}: You may play target snow permanent card from your graveyard this turn. If you do, it enters tapped.",
);
const EN1_LOCUS: (&str, &str) = (
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOfOnceEachTurn":"R6702CraftedWith"}]}}"#,
    "~ has each activated ability of the exiled cards used to craft it. You may activate each of those abilities only once each turn.",
);
const EN1_COPY: (&str, &str) = (
    r#"{"Triggered":{"when":{"Did":{"action":"Activated","who":"You"}},"effects":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}"#,
    "Whenever you activate an ability that isn't a mana ability, copy it. You may choose new targets for the copy.",
);
const EN1_INQUISITOR: (&str, &str) = (
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"RepeatEach":{"over":"Opponents","as":"player","effects":[{"Choose":{"who":{"Bound":"player"},"from":{"Each":[{"In":"Hand"},{"OwnedBy":{"Bound":"player"}}]},"as":"card"}},{"Exile":{"what":{"Bound":"card"},"as":"exiled"}},{"Rule":{"rule":{"MayCast":{"who":{"Bound":"player"},"from":"Exile","only":{"Bound":"exiled"},"play":true,"additional":"{1}","riders":["LandEntersTapped"]}},"duration":"Forever"}}]}}]}}"#,
    "When ~ enters, each opponent exiles a card from their hand and may play that card for as long as it remains exiled. Each spell cast this way costs {1} more to cast. Each land played this way enters tapped.",
);
const EN1_CAGE: (&str, &str) = (
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"May":{"effects":[{"Choose":{"from":{"Each":[{"AnyOf":[{"Type":"Artifact"},{"Type":"Creature"}]},{"OwnedBy":"You"},{"AnyOf":[{"In":"Hand"},{"In":"Graveyard"}]}]},"as":"caged"}},{"Exile":{"what":{"Bound":"caged"}}},{"PutCounters":{"on":{"Arrived":{"of":{"Bound":"caged"},"zone":"Exile"}},"counter":{"Other":"cage"}}}]}}]}}"#,
    "When ~ enters, you may exile an artifact or creature card from your hand or graveyard and put a cage counter on it.",
);
const EN1_MAIRSIL: (&str, &str) = (
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOfOnceEachTurn":{"Each":[{"OwnedBy":"You"},{"In":"Exile"},{"HasCounter":{"Other":"cage"}}]}}]}}"#,
    "~ has all activated abilities of all cards you own in exile with cage counters on them. You may activate each of those abilities only once each turn.",
);
const EN1_MUSICIAN: (&str, &str) = (
    r#"{"Activated":{"cost":["Tap"],"targets":[{"what":{"Object":[{"Type":"Creature"}]}}],"effects":[{"PutCounters":{"on":{"Target":0},"counter":{"Other":"music"}}},{"If":{"condition":{"Not":{"Matches":{"subject":{"Target":0},"selector":[{"HasThisAbility":{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":"{1}","times":{"Counters":{"on":"This","counter":{"Other":"music"}}},"unpaid":[{"Destroy":{"what":"This"}}]}}]}}}]}}},"then":[{"Continuous":{"affected":{"Target":0},"mods":[{"GrantAbility":{"Triggered":{"when":{"StepBegins":{"step":"Upkeep","whose":"You"}},"effects":[{"Pay":{"cost":"{1}","times":{"Counters":{"on":"This","counter":{"Other":"music"}}},"unpaid":[{"Destroy":{"what":"This"}}]}}]}}}],"duration":"Forever"}}]}}]}}"#,
    "{T}: Put a music counter on target creature. If it doesn't have \"At the beginning of your upkeep, destroy this creature unless you pay {1} for each music counter on it,\" it gains that ability.",
);
const EN1_LEYLINE: (&str, &str) = (
    r#"{"Triggered":{"when":{"Batch":{"AnyOf":[{"PlayerBecomesTarget":{"who":"You","by":[{"ControlledBy":"Opponents"}]}},{"BecomesTarget":{"what":[{"ControlledBy":"You"}],"by":[{"ControlledBy":"Opponents"}]}}]}},"effects":[{"DealDamage":{"to":{"ControllerOf":"Dealer"},"amount":2}}]}}"#,
    "Whenever you and/or at least one permanent you control becomes the target of a spell or ability an opponent controls, ~ deals 2 damage to that player.",
);
const EN1_BREAKTHROUGH: (&str, &str) = (
    r#"{"Triggered":{"when":{"SpellCast":{"by":"You"}},"effects":[{"Rule":{"rule":{"Cant":{"who":"Opponents","action":{"Cast":{"filter":[{"Compare":{"stat":"ManaValue","op":"Eq","to":{"Stat":{"of":"Triggering","stat":"ManaValue"}}}}]}}}},"duration":"UntilYourNextTurn"}}]}}"#,
    "Whenever you cast a spell, your opponents can't cast spells with the same mana value as that spell until your next turn.",
);
const EN1_REX: (&str, &str) = (
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"HasCounter":{"Other":"brain"}},{"In":"Exile"}]}}]}}"#,
    "~ has all activated abilities of all cards in exile with brain counters on them.",
);
const EN1_DOOM: (&str, &str) = (
    r#"{"Triggered":{"when":{"StepBegins":{"step":"Upkeep"}},"effects":[{"Sacrifice":{"who":"Triggering","filter":[{"Not":{"Type":"Land"}},{"Not":"Token"}],"as":"sacrificed"}},{"If":{"condition":{"CountOf":{"subject":{"Bound":"sacrificed"},"selector":[],"op":"Eq","right":0}},"then":[{"Discard":{"who":"Triggering"}},{"LoseLife":{"who":"Triggering","amount":2}},{"Draw":{}},{"GainLife":{"amount":2}},{"CreateToken":{"token":{"Custom":{"name":"Knight","colors":["White"],"types":["Creature"],"subtypes":["Knight"],"power":2,"toughness":2,"abilities":[{"Keyword":"Vigilance"}]}}}},{"Sacrifice":{"filter":["This"]}}]}}]}}"#,
    "At the beginning of each player's upkeep, that player sacrifices a nonland, nontoken permanent of their choice. If that player can't, they discard a card, they lose 2 life, you draw a card, you gain 2 life, you create a 2/2 white Knight creature token with vigilance, then you sacrifice ~.",
);
const EN1_ITERATION: (&str, &str) = (
    r#"{"Triggered":{"when":{"Chapter":{"number":2}},"effects":[{"Choose":{"from":{"Each":[{"Type":"Artifact"},{"In":"Graveyard"},{"OwnedBy":"You"}]},"as":"card"}},{"Move":{"what":{"Bound":"card"},"to":"Hand"}},{"If":{"condition":{"Not":"Performed"},"then":[{"Draw":{}}]}}]}}"#,
    "II — Return an artifact card from your graveyard to your hand. If you can't, draw a card.",
);
const EN1_FATEFUL: (&str, &str) = (
    r#"{"Spell":{"effects":[{"If":{"condition":{"Compare":{"left":{"Life":"You"},"op":"Le","right":5}},"then":[{"Rule":{"rule":{"CantLoseLife":"You"},"duration":"UntilEndOfTurn"}},{"Rule":{"rule":{"CantLoseGame":{"who":"You","opponents_cant_win":true}},"duration":"UntilEndOfTurn"}}]}}]}}"#,
    "If you have 5 or less life, you can't lose life this turn, you can't lose the game this turn, and your opponents can't win the game this turn.",
);

#[rstest]
#[case::azog(EN1_AZOG)]
#[case::safeguard(EN1_SAFEGUARD)]
#[case::lives(EN1_LIVES)]
#[case::kaldring(EN1_KALDRING)]
#[case::locus(EN1_LOCUS)]
#[case::copy(EN1_COPY)]
#[case::inquisitor(EN1_INQUISITOR)]
#[case::cage(EN1_CAGE)]
#[case::mairsil(EN1_MAIRSIL)]
#[case::musician(EN1_MUSICIAN)]
#[case::leyline(EN1_LEYLINE)]
#[case::breakthrough(EN1_BREAKTHROUGH)]
#[case::rex(EN1_REX)]
#[case::doom(EN1_DOOM)]
#[case::iteration(EN1_ITERATION)]
#[case::fateful(EN1_FATEFUL)]
fn the_rules_read_back_as_printed(#[case] (json, clause): (&str, &str)) {
    assert!(
        en1_written(json, clause),
        "{:#?}",
        written_variants(&ability(json))
    );
}

#[rstest]
#[case::azog_1(EN1_AZOG, r#""stat":"Power""#, r#""stat":"Toughness""#)]
#[case::azog_2(EN1_AZOG, r#""Goblin""#, r#""Orc""#)]
#[case::azog_3(EN1_AZOG, r#""who":{"ControllerOf":{"Target":0}},"#, r#""#)]
#[case::safeguard_1(EN1_SAFEGUARD, r#""one_kind":true"#, r#""one_kind":false"#)]
#[case::safeguard_2(EN1_SAFEGUARD, r#""each":1"#, r#""each":2"#)]
#[case::safeguard_3(EN1_SAFEGUARD, r#",{"Not":{"Is":{"Bound":"holder"}}}"#, r#""#)]
#[case::fateful_1(EN1_FATEFUL, r#"{"CantLoseLife":"You"}"#, r#"{"CantGainLife":"You"}"#)]
#[case::fateful_2(
    EN1_FATEFUL,
    r#"{"CantLoseLife":"You"}"#,
    r#"{"CantLoseLife":"Opponents"}"#
)]
#[case::fateful_3(EN1_FATEFUL, r#""right":5"#, r#""right":6"#)]
#[case::lives_1(
    EN1_LIVES,
    r#"{"CantLoseLife":"EachPlayer"}"#,
    r#"{"CantLoseLife":"You"}"#
)]
#[case::lives_2(
    EN1_LIVES,
    r#""opponents_cant_win":true"#,
    r#""opponents_cant_win":false"#
)]
#[case::kaldring_1(EN1_KALDRING, r#""EntersTapped""#, r#""LandEntersTapped""#)]
#[case::kaldring_2(EN1_KALDRING, r#","riders":["EntersTapped"]"#, r#""#)]
#[case::locus_1(EN1_LOCUS, r#"OnceEachTurn"#, r#""#)]
#[case::locus_2(
    EN1_LOCUS,
    r#""R6702CraftedWith""#,
    r#"{"Each":[{"ExiledWith":"This"},{"In":"Exile"}]}"#
)]
#[case::copy_1(EN1_COPY, r#""new_targets":true"#, r#""new_targets":false"#)]
#[case::inquisitor_1(EN1_INQUISITOR, r#""LandEntersTapped""#, r#""EntersTapped""#)]
#[case::inquisitor_2(EN1_INQUISITOR, r#""{1}""#, r#""{2}""#)]
#[case::inquisitor_3(EN1_INQUISITOR, r#""Opponents""#, r#""EachPlayer""#)]
#[case::cage_1(EN1_CAGE, r#""cage""#, r#""time""#)]
#[case::cage_2(EN1_CAGE, r#""zone":"Exile""#, r#""zone":"Graveyard""#)]
#[case::mairsil_1(EN1_MAIRSIL, r#"OnceEachTurn"#, r#""#)]
#[case::mairsil_2(EN1_MAIRSIL, r#"{"OwnedBy":"You"},"#, r#""#)]
#[case::musician_1(EN1_MUSICIAN, r#""cost":"{1}""#, r#""cost":"{2}""#)]
#[case::leyline_2(EN1_LEYLINE, r#""amount":2"#, r#""amount":3"#)]
#[case::breakthrough_1(EN1_BREAKTHROUGH, r#""op":"Eq""#, r#""op":"Le""#)]
#[case::breakthrough_2(EN1_BREAKTHROUGH, r#"UntilYourNextTurn"#, r#"UntilEndOfTurn"#)]
#[case::doom_1(
    EN1_DOOM,
    r#"{"LoseLife":{"who":"Triggering","amount":2}}"#,
    r#"{"LoseLife":{"amount":2}}"#
)]
#[case::doom_2(EN1_DOOM, r#""right":0"#, r#""right":1"#)]
#[case::iteration_1(EN1_ITERATION, r#"{"Not":"Performed"}"#, r#""Performed""#)]
#[case::rex_1(EN1_REX, r#""brain""#, r#""cage""#)]
fn rules_with_another_part_do_not(
    #[case] (json, clause): (&str, &str),
    #[case] part: &str,
    #[case] other: &str,
) {
    let changed = json.replacen(part, other, 1);
    assert_ne!(changed, json);
    assert!(!en1_written(&changed, clause), "{changed}");
}
