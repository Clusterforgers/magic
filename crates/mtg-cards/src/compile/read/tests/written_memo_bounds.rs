//! Goal: the writers write each ability once per outer call and join the parts of a static three deep at most, so a static with many changes has a bounded number of wordings and writes and keeps its wordings of two and three parts, and a four-part chain is not written; every writer runs once per ability and form while a write lasts, and the wordings kept are those written anew; the abilities whose wordings once took minutes keep to a number of writes and wordings; the wordings of a condition are worked out once for all the combinations a write tries; the words the table shows stop at a bounded amount of work.
use super::super::render::if_texts::worked_count;
use super::super::written_memo::{bounded, local_count, unkept, whole_count, written_count};
use super::*;

/// Nissa's Zendikon: five changes, each a part another writer joins.
const ZENDIKON: &str = r#"{"Static":{"affected":"Attached","mods":[{"SetPT":{"power":4,"toughness":4}},{"AddKeyword":"Reach"},{"AddKeyword":"Haste"},{"AddType":"Creature"},{"AddSubtype":"Elemental"}],"condition":{"Matches":{"subject":"Attached","selector":[{"Type":"Land"}]}}}}"#;
const CAGEMAIL: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":2}},"CantAttack"]}}"#;
const ORZHOVA: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Lifelink"},{"AddKeyword":"Flying"}]}}"#;
const THREE: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":2}},"CantAttack","CantBlock"]}}"#;
const FOUR: &str = r#"{"Static":{"affected":"Attached","mods":[{"ModifyPT":{"power":2,"toughness":2}},"CantAttack","CantBlock",{"AddKeyword":"Flying"}]}}"#;

/// The wordings of an ability and the abilities written for them.
fn counted(json: &str) -> (Vec<String>, usize) {
    let before = written_count();
    let texts = written_variants(&ability(json));
    (texts, written_count() - before)
}

macro_rules! draft {
    ($slug:literal) => {
        include_str!(concat!("../../../../../mtg-cli/drafts/", $slug, ".json"))
    };
}

#[rstest]
#[case::zendikon(
    ZENDIKON,
    "Enchanted permanent has base power and toughness 4/4, has reach and haste, is a creature in addition to its other types, and is an Elemental in addition to its other types as long as it is a land.",
    61_000,
    40
)]
#[case::two_parts(CAGEMAIL, "Enchanted creature gets +2/+2 and can't attack.", 100, 20)]
#[case::keyword_pair(
    ORZHOVA,
    "Enchanted creature gets +1/+1 and has flying and lifelink.",
    200,
    20
)]
#[case::three_parts(
    THREE,
    "Enchanted creature gets +2/+2 and can't attack and can't block.",
    200,
    20
)]
fn a_static_of_many_changes_is_written_in_bounded_work(
    #[case] json: &str,
    #[case] clause: &str,
    #[case] most_wordings: usize,
    #[case] most_writes: usize,
) {
    let (texts, writes) = counted(json);
    assert!(
        texts.iter().any(|text| same_text(text, clause)),
        "{clause}: {texts:#?}"
    );
    assert!(texts.len() <= most_wordings, "{} wordings", texts.len());
    assert!(writes <= most_writes, "{writes} abilities written");
}

#[test]
fn a_part_of_a_part_joins_no_parts_of_its_own() {
    let (texts, _) = counted(FOUR);
    let nested = "Enchanted creature gets +2/+2 and can't attack and can't block and has flying.";
    assert!(
        !texts.iter().any(|text| same_text(text, nested)),
        "{nested}"
    );
}

#[test]
fn an_ability_written_twice_gives_the_same_wordings() {
    let first = written_variants(&ability(ZENDIKON));
    assert_eq!(written_variants(&ability(ZENDIKON)), first);
}

/// Bello, Bard of the Brambles as its draft spells it, in a Commander precon: six changes for "each non-Equipment
/// artifact and non-Aura enchantment you control with mana value 4 or greater", which the draft spells "not (not A or
/// not not B)", so two writers rewrite each part into the compiler's forms (ef1, bl1) and write it again.
const BELLO: &str = r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Not":{"AnyOf":[{"Not":{"Type":"Artifact"}},{"Not":{"Not":{"Subtype":"Equipment"}}}]}},{"Not":{"AnyOf":[{"Not":{"Type":"Enchantment"}},{"Not":{"Not":{"Subtype":"Aura"}}}]}}]},{"ControlledBy":"You"},{"Compare":{"stat":"ManaValue","op":"Ge","to":4}}]},"mods":[{"SetPT":{"power":4,"toughness":4}},{"AddKeyword":"Indestructible"},{"AddKeyword":"Haste"},{"AddType":"Creature"},{"AddSubtype":"Elemental"},{"GrantAbility":{"Triggered":{"when":{"DealsDamage":{"source":["This"],"to":"EachPlayer","combat":true}},"effects":[{"Draw":{}}]}}}],"condition":"YourTurn"}}"#;

#[rstest]
#[case::bello(BELLO, 400, 400)]
#[case::zendikon(ZENDIKON, 40, 40)]
fn a_static_written_in_other_forms_runs_every_writer_once_per_form(
    #[case] json: &str,
    #[case] most_wholes: usize,
    #[case] most_writes: usize,
) {
    let (wholes, writes) = (whole_count(), written_count());
    written_variants(&ability(json));
    let (wholes, writes) = (whole_count() - wholes, written_count() - writes);
    assert!(wholes <= most_wholes, "{wholes} whole writes");
    assert!(writes <= most_writes, "{writes} abilities written");
}

macro_rules! corpus_card {
    ($slug:literal) => {
        include_str!(concat!("../../../../cards/", $slug, ".json"))
    };
}

/// The abilities of a corpus card.
fn abilities_of(card: &str) -> Vec<Ability> {
    let card: serde_json::Value = serde_json::from_str(card).expect("a corpus card");
    card["faces"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|face| face["abilities"].as_array().cloned().unwrap_or_default())
        .map(|value| serde_json::from_value::<Ability>(value).expect("an ability"))
        .collect()
}

/// Triggers whose event the event writer words after stand-ins: some of what is written inside them holds only in its own
/// outer call.
#[rstest]
#[case::lurking_skirge(corpus_card!("lurking_skirge"))]
#[case::elrond_lord_of_rivendell(corpus_card!("elrond_lord_of_rivendell"))]
#[case::harvestrite_host(corpus_card!("harvestrite_host"))]
#[case::kros_defense_contractor(corpus_card!("kros_defense_contractor"))]
#[case::creeping_chill(corpus_card!("creeping_chill"))]
#[case::goldenhide_ox(corpus_card!("goldenhide_ox"))]
fn the_wordings_kept_are_those_written_anew(#[case] card: &str) {
    let locals = local_count();
    for ability in abilities_of(card).iter().chain([&ability(ZENDIKON)]) {
        let kept = written_variants(ability);
        assert_eq!(kept, unkept(|| written_variants(ability)), "{ability:?}");
    }
    assert!(
        local_count() > locals,
        "no write was local to its outer call"
    );
}

/// Triggers of several conditions in one resolution, each tried with every joint and wording of the effects: working the
/// wordings out for each combination takes 272 works for Sigil of Myrkul.
#[rstest]
#[case::beza(corpus_card!("beza_the_bounding_spring"), 6)]
#[case::vito(corpus_card!("vito_fanatic_of_aclazotz"), 6)]
#[case::omnath(corpus_card!("omnath_locus_of_creation"), 6)]
#[case::sigil(corpus_card!("sigil_of_myrkul"), 40)]
fn the_wordings_of_a_condition_are_worked_out_once_a_write(
    #[case] card: &str,
    #[case] most: usize,
) {
    let before = worked_count();
    for ability in abilities_of(card) {
        written_variants(&ability);
    }
    let works = worked_count() - before;
    assert!(works <= most, "{works} works");
}

/// Cards whose wordings take from a minute to many without a bound: the table shows no words instead of waiting.
#[rstest]
#[case::spinal_embrace(corpus_card!("spinal_embrace"))]
#[case::doom_foretold(corpus_card!("doom_foretold"))]
#[case::eshki(corpus_card!("eshki_temurs_roar"))]
#[case::thief_of_sanity(corpus_card!("thief_of_sanity"))]
#[case::yasova(corpus_card!("yasova_dragonclaw"))]
#[case::kellan_the_kid(draft!("kellan_the_kid"))]
#[case::saruman_of_many_colors(draft!("saruman_of_many_colors"))]
fn the_words_the_table_shows_stop_at_the_bound(#[case] card: &str) {
    for ability in abilities_of(card) {
        let before = whole_count() + written_count();
        let _ = crate::compile::rules_words(&ability);
        let writes = whole_count() + written_count() - before;
        assert!(writes <= 200, "{writes} writes: {ability:?}");
    }
}

/// A bound that ran out leaves nothing behind: the next words are those of an unbounded write.
#[test]
fn a_write_past_its_bound_leaves_the_next_whole() {
    let cagemail = ability(CAGEMAIL);
    let whole = written_variants(&cagemail);
    assert_eq!(bounded(1, || written_variants(&cagemail)), None);
    assert_eq!(written_variants(&cagemail), whole);
    assert_eq!(
        bounded(100_000, || written_variants(&cagemail)),
        Some(whole)
    );
}

/// Holds each ability of the card to so many abilities written and so many wordings.
fn hold_to(card: &str, most_writes: usize, most_wordings: usize) {
    for ability in abilities_of(card) {
        let before = written_count();
        let wordings = written_variants(&ability).len();
        let writes = written_count() - before;
        assert!(writes <= most_writes, "{writes} writes: {ability:?}");
        assert!(
            wordings <= most_wordings,
            "{wordings} wordings: {ability:?}"
        );
    }
}

/// Abilities no writer words, which every writer tries in the forms of the others, and one whose marker twin has a
/// wording for each pair of its head's and its steps' wordings.
#[rstest]
#[case::archghoul_of_thraben(corpus_card!("archghoul_of_thraben"), 200, 1_000)]
#[case::arcane_proxy(draft!("arcane_proxy"), 250, 1_000)]
#[case::cosmic_rebirth(draft!("cosmic_rebirth"), 65, 1_000)]
#[case::counterbalance(draft!("counterbalance"), 50, 1_000)]
#[case::deicide(draft!("deicide"), 175, 1_000)]
#[case::doom_foretold(corpus_card!("doom_foretold"), 15, 1_000)]
#[case::saruman_of_many_colors(draft!("saruman_of_many_colors"), 800, 1_000)]
#[case::uvilda(corpus_card!("uvilda_dean_of_perfection_nassari_dean_of_expression"), 380, 1_000)]
fn an_ability_of_many_forms_is_written_in_bounded_work(
    #[case] card: &str,
    #[case] most_writes: usize,
    #[case] most_wordings: usize,
) {
    hold_to(card, most_writes, most_wordings);
}

/// The two that take longest: one of most writes and one of most wordings.
#[rstest]
#[case::birthing_ritual(draft!("birthing_ritual"), 1_000, 1_000)]
#[case::spinal_embrace(corpus_card!("spinal_embrace"), 60, 720_000)]
fn the_longest_abilities_are_written_in_bounded_work(
    #[case] card: &str,
    #[case] most_writes: usize,
    #[case] most_wordings: usize,
) {
    hold_to(card, most_writes, most_wordings);
}
