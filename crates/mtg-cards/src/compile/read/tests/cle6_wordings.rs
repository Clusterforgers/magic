//! Goal: the wordings of the fifth engine pack read back: two abilities written as the one clause they stand for, and
//! single abilities with the pieces it adds; a pair that differs in more than its clause says is written as none.
use super::czb_toward::{Swaps, refused};
use super::*;

fn paired(first: &str, second: &str) -> Vec<String> {
    super::super::static_pairs::texts(&ability(first), &ability(second))
}

const COPIED: [&str; 2] = [
    r#"{"AdditionalCost":{"cost":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}],"repeatable":true}}"#,
    r#"{"Triggered":{"when":{"SpellCast":{"what":["This"],"by":"You"}},"if":{"Compare":{"left":"AdditionalPaid","op":"Ge","right":1}},"from":"Stack","effects":[{"CopySpell":{"what":"This","count":"AdditionalPaid"}}]}}"#,
];
const SIZES: [&str; 2] = [
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"BecomesChoice":[[{"SetPT":{"power":5,"toughness":1}}],[{"SetPT":{"power":1,"toughness":5}}]]}}}"#,
    r#"{"Replacement":{"when":{"TurnedFaceUp":{"what":["This"]}},"by":{"BecomesChoice":[[{"SetPT":{"power":5,"toughness":1}}],[{"SetPT":{"power":1,"toughness":5}}]]}}}"#,
];
const COUNTERS: [&str; 2] = [
    r#"{"Activated":{"cost":[{"Mana":"{1}{R}"},{"RemoveCounters":{"counter":"+1/+1","from":[]}}],"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#,
    r#"{"Activated":{"cost":[{"Mana":"{1}{R}"},{"RemoveCounters":{"counter":"charge","from":[]}}],"targets":[{"what":"AnyTarget"}],"effects":[{"DealDamage":{"to":{"Target":0},"amount":2}}]}}"#,
];

#[rstest]
#[case::plumb(
    COPIED,
    "As an additional cost to cast ~, you may sacrifice one or more creatures. When you do, copy ~ for each creature sacrificed this way."
)]
#[case::sizes(
    SIZES,
    "As ~ enters or is turned face up, it becomes your choice of 5/1 or 1/5."
)]
#[case::counters(
    COUNTERS,
    "{1}{R}, Remove a +1/+1 counter or a charge counter from a permanent you control: ~ deals 2 damage to any target."
)]
fn two_abilities_are_one_clause(#[case] pair: [&str; 2], #[case] clause: &str) {
    let written = paired(pair[0], pair[1]);
    assert!(
        written.iter().any(|text| same_text(text, clause)),
        "{written:?}"
    );
    assert!(
        paired(pair[1], pair[0])
            .iter()
            .all(|text| !same_text(text, clause))
    );
}

#[rstest]
#[case::the_copies_alone(COPIED[1], COPIED[0])]
#[case::other_sizes(SIZES[0], &SIZES[1].replace(":5", ":6"))]
#[case::other_costs(COUNTERS[0], &COUNTERS[1].replace("{1}{R}", "{2}{R}"))]
#[case::other_damage(COUNTERS[0], &COUNTERS[1].replace("\"amount\":2", "\"amount\":3"))]
#[case::one_kind_twice(COUNTERS[0], COUNTERS[0])]
fn another_pair_is_no_clause(#[case] first: &str, #[case] second: &str) {
    assert_eq!(paired(first, second), Vec::<String>::new());
}

#[rstest]
#[case::snare(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"}]},"rule":"SharedCreatureType"}},"bounds":{"min":"X","max":"X"}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Return X target creatures of the creature type of your choice to their owner's hand."
)]
#[case::dredging(
    r#"{"Spell":{"targets":[{"what":{"Together":{"what":{"Object":[{"Type":"Creature"},{"OwnedBy":"You"},{"In":"Graveyard"}]},"rule":"SharedCreatureType"}},"bounds":{"min":0,"max":3}}],"effects":[{"Move":{"what":{"Target":0},"to":"Hand"}}]}}"#,
    "Return up to three target creature cards of the creature type of your choice from your graveyard to your hand."
)]
#[case::outlast(
    r#"{"Triggered":{"when":{"Did":{"action":"ActivatedOutlast","who":"You","what":["This"]}},"effects":[{"CreateToken":{"token":{"Custom":{"name":"Warrior","colors":["White"],"types":["Creature"],"subtypes":["Warrior"],"power":1,"toughness":1}}}}]}}"#,
    "Whenever you activate ~'s outlast ability, create a 1/1 white Warrior creature token."
)]
#[case::morph_mana(
    r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Colorless"]},"only":[{"Spell":{"types":["Creature"],"facts":["FaceDown"]}},{"Special":"TurnUpMorphOrManifest"}]}}]}}"#,
    "{T}: Add {C}. Spend this mana only to cast a face-down creature spell, pay a mana cost to turn a manifested creature face up, or pay a morph cost."
)]
fn one_ability_reads_back(#[case] json: &str, #[case] clause: &str) {
    let written = written_variants(&ability(json));
    assert!(
        written.iter().any(|text| same_text(text, clause)),
        "{written:?}"
    );
}

#[rstest]
#[case::lent_mana(
    r#"{"Rule":{"rule":{"SpendManaAs":{"who":"You","spend_as":"AnyColor","abilities":["This"],"given":true}}}}"#,
    "You may spend mana as though it were mana of any color to activate those abilities.",
    &[("any color", "any type"), ("those abilities", "abilities")],
    &[(r#","given":true"#, ""), (r#""AnyColor""#, r#""AnyType""#)],
)]
#[case::exhaust(
    r#"{"Activated":{"cost":[{"Mana":"{2}"},"Tap"],"effects":[{"DelayedTrigger":{"when":{"Did":{"action":"ActivatedExhaustNotMana","who":"You"}},"this_turn":true,"effects":[{"CopyAbility":{"what":"Dealer","new_targets":true}}]}}]}}"#,
    "{2}, {T}: When you next activate an exhaust ability that isn't a mana ability this turn, copy it. You may choose new targets for the copy.",
    &[(" that isn't a mana ability", ""), ("When you next activate", "Whenever you activate"), (" You may choose new targets for the copy.", "")],
    &[("ActivatedExhaustNotMana", "ActivatedOutlast"), (r#","new_targets":true"#, ""), (r#""who":"You""#, r#""who":"Opponents""#)],
)]
#[case::elsewhere(
    r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},{"AnyOf":[{"In":"Stack"},{"In":"Hand"},{"In":"Library"},{"In":"Graveyard"},{"In":"Exile"},{"In":"Command"}]}]},"mods":[{"AddKeyword":"Flash"}]}}"#,
    "Creature cards you own that aren't on the battlefield have flash.",
    &[("Creature cards", "Artifact cards"), ("you own", "your opponents own"), ("have flash", "have flying"), (" that aren't on the battlefield", "")],
    &[(r#",{"In":"Exile"}"#, ""), (r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#)],
)]
#[case::chosen_as_it_enters(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"Choose":{"from":{"Each":[{"Not":{"Type":"Land"}}]},"count":{"min":0,"max":1},"as":"chosen"}},{"Remember":{"what":{"Bound":"chosen"},"slot":"chosen"}}]}}}"#,
    "As this creature enters, you may choose a nonland permanent.",
    &[("you may choose", "choose"), ("nonland permanent", "permanent")],
    &[(r#""min":0"#, r#""min":1"#), (r#"{"Not":{"Type":"Land"}}"#, r#"{"Type":"Creature"}"#)],
)]
#[case::the_chosen_one_is_barred(
    r#"{"Rule":{"rule":{"Cant":{"who":"EachPlayer","action":{"ActivateKind":{"kind":"Every","sources":[{"Is":{"Remembered":{"on":"This","slot":"chosen"}}}]}}}}}}"#,
    "Activated abilities of the chosen permanent can't be activated.",
    &[("Activated abilities", "Loyalty abilities"), ("the chosen permanent", "enchanted permanent")],
    &[(r#""EachPlayer""#, r#""Opponents""#)],
)]
#[case::the_chosen_one_lends(
    r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Remembered":{"on":"This","slot":"chosen"}}}]}}"#,
    "This creature has all activated abilities of the chosen permanent except for loyalty abilities.",
    &[("all activated abilities", "all abilities"), (" except for loyalty abilities", "")],
    &[("GainAbilitiesOf", "GainAbilitiesOfOnceEachTurn")],
)]
#[case::a_form_a_coin_gives(
    r#"{"Replacement":{"when":{"Enters":{"what":["This"]}},"by":{"AsEnters":[{"FlipCoin":{"win":[{"BecomeCopy":{"what":"This","of":"This","except":[{"SetPT":{"power":5,"toughness":2}},{"AddKeyword":"Haste"}],"duration":"Forever"}}],"lose":[{"BecomeCopy":{"what":"This","of":"This","except":[{"SetPT":{"power":2,"toughness":5}},{"AddKeyword":"Defender"}],"duration":"Forever"}}],"heads":true}}]}}}"#,
    "As this creature enters, flip a coin. If the coin comes up heads, this creature enters as a 5/2 creature with haste. If it comes up tails, this creature enters as a 2/5 creature with defender.",
    &[("5/2", "5/3"), ("heads", "tails"), ("with defender", "with haste")],
    &[(r#""power":5"#, r#""power":4"#), (r#""Haste""#, r#""Trample""#)],
)]
#[case::milled_creatures_face_down(
    r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"Mill":{"who":"Opponents","count":"X","as":"milled"}},{"Move":{"what":{"Each":[{"Is":{"Bound":"milled"}},{"Type":"Creature"},{"AnyOf":[{"In":"Graveyard"},{"In":"Exile"}]}]},"to":{"R6502BattlefieldAs":{"becomes":[{"SetPT":{"power":2,"toughness":2}},{"AddType":"Artifact"},{"AddSubtype":"Cyberman"}],"under":"You","face_down":true}}}}]}}"#,
    "When this creature enters, each opponent mills X cards. Put all creature cards milled this way onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures.",
    &[("each opponent mills", "each player mills"), ("all creature cards", "all cards"), (" face down", ""), ("2/2", "3/3")],
    &[(r#","face_down":true"#, ""), (r#""Opponents""#, r#""EachPlayer""#)],
)]
#[case::never_copied(
    r#"{"Activated":{"cost":[{"Mana":"{X}{X}"},"Tap",{"XAtLeast":1}],"uncopiable":true,"targets":[{"what":{"Object":[{"AnyOf":[{"Ability":"Activated"},{"Ability":"Triggered"}]},{"ControlledBy":"You"}]}}],"effects":[{"CopyAbility":{"what":{"Target":0},"count":"X","new_targets":true}}]}}"#,
    "{X}{X}, {T}: Copy target activated or triggered ability you control X times. You may choose new targets for the copies. This ability can't be copied and X can't be 0.",
    &[(" can't be copied and", " can't be countered and"), ("This ability can't be copied and X can't be 0.", "X can't be 0.")],
    &[(r#""uncopiable":true,"#, "")],
)]
#[case::blocked_by(
    r#"{"Activated":{"cost":"{U}","condition":{"Matches":{"subject":"This","selector":[{"BlockedThisTurn":[{"Type":"Creature"},{"Color":"Blue"}]}]}},"effects":[{"Regenerate":{"what":"This"}}]}}"#,
    "{U}: Regenerate this creature. Activate only if this creature blocked or was blocked by a blue creature this turn.",
    &[("a blue creature", "a creature"), ("blocked or was blocked", "blocked"), (" this turn", "")],
    &[(r#""Blue""#, r#""Red""#)],
)]
fn a_clause_says_no_more_than_its_rules(
    #[case] data: &str,
    #[case] clause: &str,
    #[case] words: Swaps<'_>,
    #[case] rules: Swaps<'_>,
) {
    refused(data, clause, words, rules);
}
