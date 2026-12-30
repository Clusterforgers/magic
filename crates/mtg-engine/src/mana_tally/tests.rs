//! Goal: the mana a seat can make now is what a payment can reach over every kind of source (lands of one, two and a counted number of mana, sources that cost mana or a permanent, bonuses and replacements of others, abilities announced, the pool, restricted mana), each of its parts is named once and the parts of the total add up to it, and nothing in a hand changes it.
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use rstest::rstest;

use super::*;
use crate::fixtures::state;
use crate::mana::can_afford;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

fn land(color: Color) -> Arc<CardDefinition> {
    Arc::new(CardDefinition::basic_land(Some(color)))
}

fn plains(n: usize) -> Vec<Arc<CardDefinition>> {
    vec![land(Color::White); n]
}

/// A card named `name` of the type `kind` with the abilities `rules`.
fn card(name: &str, kind: CardType, rules: &[&str]) -> Arc<CardDefinition> {
    let card = CardDefinition::new(name).with_type(kind);
    Arc::new(rules.iter().fold(card, |card, json| {
        card.with_rules(serde_json::from_str(json).unwrap())
    }))
}

/// `cost`: Add `mana`, as JSON parts.
fn adds(cost: &str, mana: &str) -> String {
    format!(
        r#"{{"Activated":{{"cost":[{cost}],"effects":[{{"AddMana":{{"mana":{{"Fixed":[{mana}]}}}}}}]}}}}"#
    )
}

fn source(name: &str, kind: CardType, cost: &str, mana: &str) -> Arc<CardDefinition> {
    card(name, kind, &[&adds(cost, mana)])
}

fn tomb() -> Arc<CardDefinition> {
    source(
        "Tomb",
        CardType::Land,
        r#""Tap""#,
        r#""Colorless","Colorless""#,
    )
}

fn karoo() -> Arc<CardDefinition> {
    source("Karoo", CardType::Land, r#""Tap""#, r#""White","Blue""#)
}

fn signet() -> Arc<CardDefinition> {
    source(
        "Signet",
        CardType::Artifact,
        r#"{"Mana":"{1}"},"Tap""#,
        r#""White","Blue""#,
    )
}

/// "{T}: Add {C}." and "{1}, {T}: Add {W}{W}", "{W}{U}" or "{U}{U}".
fn gate() -> Arc<CardDefinition> {
    let ways = [
        r#""White","White""#,
        r#""White","Blue""#,
        r#""Blue","Blue""#,
    ];
    let mut rules = vec![adds(r#""Tap""#, r#""Colorless""#)];
    rules.extend(ways.map(|mana| adds(r#"{"Mana":"{1}"},"Tap""#, mana)));
    let rules: Vec<&str> = rules.iter().map(String::as_str).collect();
    card("Gate", CardType::Land, &rules)
}

fn treasure() -> Arc<CardDefinition> {
    source(
        "Treasure",
        CardType::Artifact,
        r#""Tap","SacrificeSelf""#,
        r#""Red""#,
    )
}

fn elf() -> Arc<CardDefinition> {
    source("Elf", CardType::Creature, r#""Tap""#, r#""Green""#)
}

/// "Whenever a player taps a land for mana, that player adds one mana of any type that land produced."
fn overflow() -> Arc<CardDefinition> {
    let json = r#"{"Triggered":{"when":{"TappedForMana":{"what":[{"Type":"Land"}],"by":"EachPlayer"}},"effects":[{"AddMana":{"who":"Triggering","mana":"OfTapped"}}]}}"#;
    card("Overflow", CardType::Enchantment, &[json])
}

/// "If you tap a permanent for mana, it produces three times as much of that mana instead."
fn triple() -> Arc<CardDefinition> {
    let json = r#"{"Rule":{"rule":{"ManaProduced":{"what":[],"who":"You","change":{"Times":3}}}}}"#;
    card("Triple", CardType::Enchantment, &[json])
}

/// "If a land is tapped for two or more mana, it produces {C} instead."
fn damping() -> Arc<CardDefinition> {
    let json = r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Type":"Land"}],"who":"EachPlayer","change":{"SeveralToOne":"Colorless"}}}}}"#;
    card("Damping", CardType::Artifact, &[json])
}

/// `cost`: Add one mana of any color. Roll a d20.
fn puzzlebox(cost: &str) -> Arc<CardDefinition> {
    let rule = format!(
        r#"{{"Activated":{{"cost":[{cost}],"effects":[{{"AddMana":{{"mana":{{"AnyColor":1}}}}}},{{"RollDice":{{"sides":20,"results":[]}}}}]}}}}"#
    );
    card("Puzzlebox", CardType::Artifact, &[&rule])
}

fn table(mine: Vec<Arc<CardDefinition>>, hand: Vec<Arc<CardDefinition>>) -> GameState {
    state(vec![hand, vec![]], vec![mine, plains(2)])
}

/// The parts in short: "2 lands 2", "Tomb×1 2", "+Overflow 3", "pool 1".
fn short(game: &GameState, now: &ManaNow) -> Vec<String> {
    let name = |id: ObjectId| game.object(id).unwrap().card().name.clone();
    now.parts
        .iter()
        .map(|part| {
            let from = match part.from {
                ManaFrom::Pool => "pool".to_owned(),
                ManaFrom::Lands => format!("{} lands", part.count),
                ManaFrom::Creatures => format!("{} creatures", part.count),
                ManaFrom::Named(id) => format!("{}×{}", name(id), part.count),
                ManaFrom::Bonus(id) => format!("+{}", name(id)),
            };
            let lean = if part.only.is_empty() { "" } else { " only" };
            format!("{from} {}{lean}", part.mana)
        })
        .collect()
}

fn with(
    mut cards: Vec<Arc<CardDefinition>>,
    more: Vec<Arc<CardDefinition>>,
) -> Vec<Arc<CardDefinition>> {
    cards.extend(more);
    cards
}

#[rstest]
#[case::nothing(vec![], 0, &[])]
#[case::lands_of_one(plains(5), 5, &["5 lands 5"])]
#[case::doubled_lands(with(plains(5), vec![overflow()]), 10, &["5 lands 5", "+Overflow 5"])]
#[case::two_mana_lands(with(plains(1), vec![tomb(), tomb(), karoo()]), 7, &["1 lands 1", "Tomb×2 4", "Karoo×1 2"])]
#[case::a_filter_land_is_a_land(with(plains(1), vec![gate()]), 2, &["2 lands 2"])]
#[case::a_doubled_filter_land(with(plains(1), vec![gate(), overflow()]), 4, &["2 lands 2", "+Overflow 2"])]
#[case::a_filter_land_among_many(with(plains(3), vec![gate(), karoo(), elf(), tomb(), overflow()]), 15, &["4 lands 4", "1 creatures 1", "Karoo×1 2", "Tomb×1 2", "+Overflow 6"])]
#[case::a_signet_alone_makes_nothing(vec![signet()], 0, &[])]
#[case::a_signet_and_a_land(with(plains(1), vec![signet()]), 2, &["1 lands 1", "Signet×1 1"])]
#[case::treasures_and_creatures(with(plains(2), vec![treasure(), treasure(), elf()]), 5, &["2 lands 2", "1 creatures 1", "Treasure×2 2"])]
#[case::three_times(with(plains(2), vec![elf(), triple()]), 9, &["2 lands 2", "1 creatures 1", "+Triple 6"])]
#[case::less_than_printed(vec![tomb(), damping()], 1, &["Tomb×1 2", "+Damping -1"])]
#[case::a_bonus_on_a_replacement(with(plains(1), vec![triple(), overflow()]), 4, &["1 lands 1", "+Triple 2", "+Overflow 1"])]
fn the_total_is_the_sum_of_its_parts_and_no_payment_reaches_more(
    #[case] mine: Vec<Arc<CardDefinition>>,
    #[case] total: u32,
    #[case] parts: &[&str],
) {
    let game = table(mine, vec![]);
    let now = mana_now(&game, ME);
    assert_eq!(now.total, total);
    assert_eq!(short(&game, &now), parts);
    let sum: i32 = now.parts.iter().map(|part| part.mana).sum();
    assert_eq!(sum, i32::try_from(total).unwrap());
    let options = crate::mana_ability::options(&game, ME);
    let pays = |n| {
        can_afford(
            &cost_of(None, n),
            &ManaPool::default(),
            &options,
            20,
            &Spend::other(),
        )
    };
    assert!(pays(total));
    assert!(!pays(total + 1));
}

#[rstest]
#[case::one_kind(plains(3), [3, 0, 0, 0, 0, 0])]
#[case::two_kinds_of_one_land(vec![gate(), land(Color::White)], [2, 2, 0, 0, 0, 1])]
#[case::doubled(with(plains(2), vec![karoo(), overflow()]), [6, 2, 0, 0, 0, 0])]
#[case::a_mix(vec![land(Color::Green), elf(), tomb()], [0, 0, 0, 0, 2, 2])]
fn a_kind_counts_the_most_of_it(#[case] mine: Vec<Arc<CardDefinition>>, #[case] kinds: [u32; 6]) {
    assert_eq!(mana_now(&table(mine, vec![]), ME).kinds, kinds);
}

#[rstest]
#[case::with_a_land(plains(1), r#""Tap""#, 2)]
#[case::alone(vec![], r#""Tap""#, 1)]
#[case::for_a_land_s_mana(plains(1), r#"{"Mana":"{1}"},"Tap""#, 1)]
#[case::doubled_lands_beside_it(with(plains(1), vec![overflow()]), r#""Tap""#, 3)]
#[case::for_a_card_of_the_hand(plains(1), r#""Tap",{"Discard":{}}"#, 1)]
fn the_mana_of_an_announced_ability_counts_where_it_is_known(
    #[case] beside: Vec<Arc<CardDefinition>>,
    #[case] cost: &str,
    #[case] total: u32,
) {
    let mine = with(beside, vec![puzzlebox(cost)]);
    for held in [vec![], vec![land(Color::Red)]] {
        let now = mana_now(&table(mine.clone(), held), ME);
        assert_eq!(now.total, total);
        let sum: i32 = now.parts.iter().map(|part| part.mana).sum();
        assert_eq!(sum, i32::try_from(total).unwrap());
    }
}

#[rstest]
#[case::a_spirit_guide(card("Guide", CardType::Creature, &[
    r#"{"Activated":{"cost":["ExileSelf"],"from":"Hand","effects":[{"AddMana":{"mana":{"Fixed":["Red"]}}}]}}"#,
]))]
#[case::a_land(land(Color::Red))]
fn a_hand_changes_no_number(#[case] held: Arc<CardDefinition>) {
    let open = mana_now(&table(plains(2), vec![]), ME);
    assert_eq!(mana_now(&table(plains(2), vec![held]), ME), open);
}

#[test]
fn each_seat_is_counted_by_what_it_controls() {
    let game = table(with(plains(1), vec![overflow(), triple()]), vec![]);
    assert_eq!(mana_now(&game, ME).total, 4);
    let theirs = mana_now(&game, FOE);
    assert_eq!(short(&game, &theirs), ["2 lands 2", "+Overflow 2"]);
}

#[test]
fn a_permanent_tells_who_adds_to_its_mana() {
    let game = table(with(plains(1), vec![overflow(), triple()]), vec![]);
    let land = game.zone(Zone::Battlefield)[0];
    let made = mana_made(&game, land);
    let [(None, ways)] = made.as_slice() else {
        panic!("one plain ability: {made:?}");
    };
    let [way] = ways.as_slice() else {
        panic!("one way: {ways:?}");
    };
    assert_eq!(way.own, [ManaType::White]);
    assert_eq!(way.option.amount(), 4);
    assert_eq!(
        way.changed
            .iter()
            .map(|(_, more)| *more)
            .collect::<Vec<_>>(),
        [2]
    );
    assert_eq!(
        way.added
            .iter()
            .map(|(_, mana)| mana.len())
            .collect::<Vec<_>>(),
        [1]
    );
}
