//! Goal: however many permanents the table holds, the layers are worked out once for all the reads between two events (the options of a priority round, an attack and a block, the snapshots of a sweep) and once more for each face of a card the options try, and a block offers every blocker every attacker it may block.
use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use rstest::rstest;

use super::tests::rules;
use super::*;
use crate::combat::{AttackTarget, attack_options, block_options};
use crate::fixtures::{creature, state};
use crate::fold::apply_event;
use crate::priority::priority_options;
use crate::snapshot::snapshot;
use crate::turn::Step;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

/// An enchantment that gives every creature +1/+1, so the layers have something to work out.
fn anthem() -> Arc<CardDefinition> {
    let ability = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
    Arc::new(
        CardDefinition::new("Anthem")
            .with_type(CardType::Enchantment)
            .with_rules(rules(ability)),
    )
}

/// An anthem and `size` creatures for seat 0, `size` creatures for seat 1; the game stands at the declaration of blockers
/// after seat 0 attacked with all of its creatures.
fn crowd(size: usize) -> GameState {
    let mut mine = vec![anthem()];
    mine.extend((0..size).map(|n| creature(&format!("Crowd {n}"), 1, 1)));
    let theirs = (0..size)
        .map(|n| creature(&format!("Foe {n}"), 0, 5))
        .collect();
    let mut game = state(vec![vec![], vec![]], vec![mine, theirs]);
    let attackers: Vec<_> = game
        .objects()
        .filter(|object| object.card().name.starts_with("Crowd"))
        .map(|object| (object.id(), AttackTarget::Player(FOE)))
        .collect();
    let declared = Event::AttackersDeclared {
        player: ME,
        attackers,
    };
    apply_event(&mut game, &declared).unwrap();
    game.turn.step = Step::DeclareBlockers;
    // A plain clone keeps nothing worked out before.
    game.clone()
}

/// How many times the layers were worked out while `read` ran.
fn computed(read: impl FnOnce()) -> u64 {
    COMPUTED.with(|count| count.set(0));
    read();
    COMPUTED.with(Cell::get)
}

#[rstest]
fn a_block_works_out_the_layers_once_and_offers_every_pair(#[values(30, 120)] size: usize) {
    let game = crowd(size);
    let mut options = None;
    let count = computed(|| options = Some(block_options(&game, FOE)));
    assert_eq!(count, 1);
    let options = options.unwrap();
    assert_eq!(options.blockers.len(), size);
    assert!(options.blockers.iter().all(|b| b.can_block.len() == size));
}

#[rstest]
fn the_options_of_a_round_work_out_the_layers_once(#[values(30, 120)] size: usize) {
    let game = crowd(size);
    let count = computed(|| {
        let _ = (priority_options(&game, ME), priority_options(&game, FOE));
        let _ = (attack_options(&game, ME), block_options(&game, FOE));
    });
    assert_eq!(count, 1);
}

#[rstest]
fn the_snapshots_of_a_sweep_work_out_the_layers_once(#[values(30, 120)] size: usize) {
    let game = crowd(size);
    let everything: Vec<_> = game.zone(crate::zones::Zone::Battlefield).to_vec();
    let mut shots = 0;
    let count = computed(|| {
        shots = everything
            .iter()
            .filter_map(|id| snapshot(&game, *id))
            .count();
    });
    assert_eq!((count, shots), (1, 2 * size + 1));
}

/// A split card of two instant halves that cost more than a player without lands has.
fn split_card() -> Arc<CardDefinition> {
    let half = |name: &str| {
        CardDefinition::new(name)
            .with_type(CardType::Instant)
            .with_mana_cost(mtg_core::mana::ManaCost::parse("{3}").unwrap())
    };
    let (left, right) = (half("Left"), half("Right"));
    Arc::new(
        left.clone()
            .with_faces(mtg_cards::definition::Layout::Split, vec![left, right]),
    )
}

#[rstest]
fn the_options_of_a_round_work_out_each_face_of_a_card_once(#[values(1, 3)] cards: usize) {
    let hand = (0..cards).map(|_| split_card()).collect();
    let game = state(vec![hand, vec![]], vec![vec![anthem()], vec![]]);
    let mut options = None;
    let count = computed(|| options = Some(priority_options(&game, ME)));
    // The state itself, then one view for each half of each card: whether it can be cast, and why not, read the same.
    assert_eq!(count, 1 + 2 * cards as u64);
    let options = options.unwrap();
    assert_eq!(options.castable, Vec::new());
    assert_eq!(options.unplayable.len(), cards);
}

/// How the count of a crowd is written: what an effect on each creature adds up, all of which the pass keeps.
#[rstest]
#[case::by_controller(r#"[{"Type":"Creature"},{"ControlledBy":"You"}]"#)]
#[case::of_two_types(r#"[{"AnyOf":[{"Type":"Creature"},{"Type":"Enchantment"}]}]"#)]
#[case::of_its_kind(
    r#"[{"Type":"Creature"},{"SharesSubtype":"Affected"},{"Not":{"Is":"Affected"}}]"#
)]
#[case::of_all_others(r#"[{"Type":"Creature"},{"Not":{"Is":"Affected"}}]"#)]
#[case::of_other_players(r#"[{"Type":"Creature"},{"ControlledBy":"Opponents"}]"#)]
fn a_kept_count_is_the_one_made_afresh_for_every_creature(#[case] counted: &str) {
    let coat = |name: &str, extra: &str| {
        let text = format!(
            r#"{{"Static":{{"affected":{{"Each":[{{"Type":"Creature"}}]}},"mods":[{extra}{{"ModifyPT":{{"power":{{"Count":{counted}}},"toughness":0}}}}]}}}}"#
        );
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Enchantment)
                .with_rules(rules(&text)),
        )
    };
    let of_kind = |name: &str, kinds: &[&str]| {
        let mut card = (*creature(name, 1, 1)).clone();
        card.subtypes = kinds
            .iter()
            .map(|kind| mtg_core::card::Subtype((*kind).to_owned()))
            .collect();
        Arc::new(card)
    };
    let mine = vec![
        coat("One", ""),
        coat("Two", r#"{"AddSubtype":"Elf"},"#),
        of_kind("Elf", &["Elf"]),
        of_kind("Elf Druid", &["Elf", "Druid"]),
        of_kind("Bare", &[]),
        of_kind("Goblin", &["Goblin"]),
    ];
    let theirs = vec![
        coat("Three", ""),
        of_kind("Druid", &["Druid"]),
        of_kind("Other Goblin", &["Goblin"]),
    ];
    let game = state(vec![vec![], vec![]], vec![mine, theirs]);
    let selector: Named = serde_json::from_str(counted).unwrap();
    // The three effects write power alone in the layer that counts, so every count is that of the finished layers.
    let in_play = || {
        let battlefield = game.zone(crate::zones::Zone::Battlefield).iter();
        battlefield.filter_map(|id| game.object(*id))
    };
    for creature in in_play().filter(|o| o.card().types.contains(&CardType::Creature)) {
        let expected: i64 = in_play()
            .filter(|o| o.card().types.contains(&CardType::Enchantment))
            .map(|source| {
                let read = Cell::new(false);
                let scope = Scope::announcing(&game, source.controller(), source.reference())
                    .with_affected(creature.reference(), &read);
                i64::try_from(scope.matching(&selector).unwrap().len()).unwrap()
            })
            .sum();
        let power = game.layers().get(creature.id()).unwrap().chars.power;
        assert_eq!(
            power.map(i64::from),
            Some(1 + expected),
            "{} counts {counted}",
            creature.card().name
        );
    }
}

/// "Each `of` you control is a `into` in addition to its other types."
fn also(name: &str, of: &str, into: &str) -> Arc<CardDefinition> {
    let text = format!(
        r#"{{"Static":{{"affected":{{"Each":[{{"Subtype":"{of}"}},{{"ControlledBy":"You"}}]}},"mods":[{{"AddSubtype":"{into}"}}]}}}}"#
    );
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Enchantment)
            .with_rules(rules(&text)),
    )
}

/// The effects of one layer that apply to the same permanents share the set, until one of them changes who is in it: a
/// Goblin maker waits for the Druid maker that feeds it, whichever came first, and each player's set is their own. An
/// effect that depends on none when its turn comes applies then, to nobody if nobody is there yet (CR 613.8a).
#[rstest]
#[case::fed_last(&[("Druid", "Goblin"), ("Druid", "Goblin"), ("Elf", "Druid")])]
#[case::fed_first(&[("Elf", "Druid"), ("Druid", "Goblin"), ("Druid", "Goblin")])]
#[case::an_orc_maker_too_early(&[("Goblin", "Orc"), ("Druid", "Goblin"), ("Elf", "Druid"), ("Druid", "Goblin")])]
fn a_kept_set_is_forgotten_when_an_effect_changes_who_is_in_it(#[case] chain: &[(&str, &str)]) {
    let elf = |name: &str| {
        let mut card = (*creature(name, 1, 1)).clone();
        card.subtypes = vec![mtg_core::card::Subtype("Elf".to_owned())];
        Arc::new(card)
    };
    let mut mine: Vec<Arc<CardDefinition>> = chain
        .iter()
        .enumerate()
        .map(|(at, (of, into))| also(&format!("Maker {at}"), of, into))
        .collect();
    mine.push(elf("Mine"));
    let theirs = vec![also("Their Maker", "Druid", "Goblin"), elf("Theirs")];
    let game = state(vec![vec![], vec![]], vec![mine, theirs]);
    let kinds = |name: &str| -> std::collections::BTreeSet<String> {
        let id = game
            .zone(crate::zones::Zone::Battlefield)
            .iter()
            .copied()
            .find(|id| game.object(*id).unwrap().card().name == name)
            .unwrap();
        let held = game.layers().get(id).unwrap();
        held.chars
            .subtypes
            .iter()
            .map(|kind| kind.0.clone())
            .collect()
    };
    // What the layers add to the printed Elf.
    let added = ["Druid", "Goblin"].map(str::to_owned);
    assert_eq!(kinds("Mine"), std::collections::BTreeSet::from(added));
    assert_eq!(kinds("Theirs"), std::collections::BTreeSet::new());
}

/// An Aura that changes the creature it enchants by `mods`.
fn aura(name: &str, mods: &str) -> Arc<CardDefinition> {
    let text = format!(r#"{{"Static":{{"affected":"Attached","mods":[{mods}]}}}}"#);
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Enchantment)
            .with_subtype("Aura")
            .with_rules(rules(&text)),
    )
}

/// An Aura that takes the abilities of one creature leaves every other Aura as it is, so none of them is tried for a
/// dependency (CR 613.8); only the creature whose own ability it takes is.
#[rstest]
#[case::creatures_without_abilities(None, 0)]
#[case::a_lord_loses_its_ability(Some(()), 1)]
fn one_aura_that_takes_abilities_does_not_try_the_others(
    #[values(10, 60)] size: usize,
    #[case] lord: Option<()>,
    #[case] tried: u64,
) {
    let mut first = (*creature("First", 1, 1)).clone();
    if lord.is_some() {
        first = first.with_rules(rules(
            r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Flying"}]}}"#,
        ));
    }
    let mut mine = vec![Arc::new(first)];
    mine.extend((1..size).map(|n| creature(&format!("Crowd {n}"), 1, 1)));
    mine.push(aura("Piranhas", r#""LoseAbilities""#));
    mine.extend((1..size).map(|n| aura(&format!("Wings {n}"), r#"{"AddKeyword":"Flying"}"#)));
    let mut game = state(vec![vec![], vec![]], vec![mine, vec![]]);
    let here = game.zone(crate::zones::Zone::Battlefield).to_vec();
    for (to, object) in here[..size].iter().zip(&here[size..]) {
        let (object, to) = (*object, *to);
        apply_event(&mut game, &Event::Attached { object, to }).unwrap();
    }
    let game = game.clone();
    TRIED.with(|count| count.set(0));
    let flying = here[..size]
        .iter()
        .filter(|id| !crate::keywords::keywords_of(&game, **id).is_empty())
        .count();
    assert_eq!(flying, size - 1, "all but the first fly");
    assert_eq!(TRIED.with(Cell::get), tried);
}

/// Creatures with an ability of their own, each under an Aura that takes it: every round applies one of these effects, which
/// touches nothing the others read, so each pair is tried once and not once a round (CR 613.8c).
#[rstest]
fn what_one_round_found_is_not_asked_again_in_the_next(#[values(2, 5, 12)] size: usize) {
    let own = rules(r#"{"Static":{"affected":"This","mods":[{"AddKeyword":"Flying"}]}}"#);
    let flier = |n| {
        Arc::new(
            (*creature(&format!("Flier {n}"), 1, 1))
                .clone()
                .with_rules(own.clone()),
        )
    };
    let mut mine: Vec<_> = (0..size).map(flier).collect();
    mine.extend((0..size).map(|n| aura(&format!("Piranhas {n}"), r#""LoseAbilities""#)));
    let mut game = state(vec![vec![], vec![]], vec![mine, vec![]]);
    let here = game.zone(crate::zones::Zone::Battlefield).to_vec();
    for (to, object) in here[..size].iter().zip(&here[size..]) {
        let (object, to) = (*object, *to);
        apply_event(&mut game, &Event::Attached { object, to }).unwrap();
    }
    let game = game.clone();
    TRIED.with(|count| count.set(0));
    let mut fliers = here[..size].iter();
    assert!(fliers.all(|id| crate::keywords::keywords_of(&game, *id).is_empty()));
    let tried = TRIED.with(Cell::get);
    assert!(tried <= 2 * size as u64, "{tried} tries for {size} pairs");
}

/// The permanents that may have an ability to activate are listed in battlefield order: one that an effect gives counts
/// while it is there, a printed one always.
#[rstest]
#[case::gives(
    r#"{"GrantAbility":{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}}"#,
    1,
    4
)]
#[case::takes_a_printed_one(r#""LoseAbilities""#, 0, 3)]
#[case::leaves_it(r#"{"AddKeyword":"Flying"}"#, 0, 3)]
fn the_list_of_those_that_act_follows_what_gives(
    #[case] mods: &str,
    #[case] host: usize,
    #[case] acting: usize,
) {
    let taps = rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"Draw":{}}]}}"#);
    let kind = |n: usize| {
        let plain = (*creature(&format!("Creature {n}"), 1, 1)).clone();
        Arc::new(if n.is_multiple_of(2) {
            plain.with_rules(taps.clone())
        } else {
            plain
        })
    };
    let mut mine: Vec<_> = (0..6).map(kind).collect();
    mine.push(aura("Aura", mods));
    // A small battlefield is not listed.
    mine.extend((7..CROWD).map(|n| creature(&format!("Crowd {n}"), 1, 1)));
    let mut game = state(vec![vec![], vec![]], vec![mine, vec![]]);
    let here = game.zone(crate::zones::Zone::Battlefield).to_vec();
    assert_eq!(game.acting_permanents(), [here[0], here[2], here[4]]);
    let (object, to) = (here[6], here[host]);
    apply_event(&mut game, &Event::Attached { object, to }).unwrap();
    let listed = game.acting_permanents().to_vec();
    assert_eq!(listed.len(), acting);
    assert!(listed.contains(&to), "what it has or is given counts");
    assert!(listed.is_sorted_by_key(|id| here.iter().position(|one| one == id)));
}

/// Lords that change each other creature of their kind share the set of that kind, each but for itself, also once one of
/// them has made another creature one of the kind.
#[rstest]
fn lords_that_spare_themselves_share_a_set(
    #[values(1, 2, 5)] lords: usize,
    #[values(0, 2)] others: usize,
    #[values(false, true)] taught: bool,
) {
    let of_kind = |name: String, kind: &str| {
        let mut card = (*creature(&name, 1, 1)).clone();
        card.subtypes = vec![mtg_core::card::Subtype(kind.to_owned())];
        card
    };
    let boost = rules(
        r#"{"Static":{"affected":{"Each":[{"Subtype":"Elf"},"Other",{"ControlledBy":"You"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#,
    );
    let lord = |n: usize| Arc::new(of_kind(format!("Lord {n}"), "Elf").with_rules(boost.clone()));
    let mut mine: Vec<_> = (0..lords).map(lord).collect();
    mine.extend((0..others).map(|n| Arc::new(of_kind(format!("Elf {n}"), "Elf"))));
    mine.push(Arc::new(of_kind("Druid".to_owned(), "Druid")));
    mine.extend(taught.then(|| also("Maker", "Druid", "Elf")));
    let game = state(vec![vec![], vec![]], vec![mine, vec![lord(9)]]);
    for id in game.zone(crate::zones::Zone::Battlefield) {
        let object = game.object(*id).unwrap();
        let name = object.card().name.as_str();
        let lords = i32::try_from(lords).unwrap();
        let more = match name.split(' ').next().unwrap() {
            "Lord" if object.controller() == FOE => 0,
            "Lord" => lords - 1,
            "Elf" => lords,
            "Druid" if taught => lords,
            _ => 0,
        };
        if name != "Maker" {
            let power = game.layers().get(*id).unwrap().chars.power;
            assert_eq!(power, Some(1 + more), "{name}");
        }
    }
}
