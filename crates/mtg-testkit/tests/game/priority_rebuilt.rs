//! Goal: the priority options a game offers, read through the caches a state keeps between events (the layers, the battlefield picks and the layers of face views kept with them, the objects and histories shared with its clones), equal those of the same game rebuilt from its log, in bot games of plain decks, of the cards that give spells keywords, change costs and spend mana as another type, and of the cards with several faces or unusual ways to be cast.

use mtg_engine::Engine;
use mtg_engine::decision::DecisionKind;
use mtg_engine::setup::GameSetup;
use mtg_testkit::PlayOptions;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::harness::bots_for;
use rstest::rstest;

/// Every this many priority decisions the game is rebuilt from its log and the options compared.
const EVERY: usize = 9;

#[rstest]
#[case::plain(mtg_testkit::fuzz_setup as fn(usize, u64) -> GameSetup)]
#[case::card_grants(mtg_testkit::card_grants_fuzz_setup)]
#[case::improvise(mtg_testkit::improvise_fuzz_setup)]
#[case::statics(|p, s| mtg_testkit::statics_fuzz_setup(p, s).unwrap())]
#[case::reductions(|p, s| mtg_testkit::reduction_fuzz_setup(p, s).unwrap())]
#[case::rules(|p, s| mtg_testkit::rules_fuzz_setup(p, s).unwrap())]
#[case::faces(mtg_testkit::face_fuzz_setup)]
#[case::cast_ways(mtg_testkit::cast_way_fuzz_setup)]
fn priority_options_equal_those_of_the_game_rebuilt_from_its_log(
    #[case] setup: fn(usize, u64) -> GameSetup,
) {
    for (players, seed) in [(2, 3), (4, 11)] {
        let mut bots = bots_for(players, seed, PlayOptions::default());
        let mut engine = Engine::new(setup(players, seed)).unwrap();
        let (mut answers, mut priority) = (0, 0);
        while let Some(decision) = engine.decision().cloned() {
            if answers > 1500 {
                break;
            }
            if let DecisionKind::Priority(options) = &decision.kind
                && !engine.announcing()
            {
                priority += 1;
                if priority % EVERY == 0 {
                    let rebuilt =
                        Engine::resume(engine.setup().clone(), engine.events().to_vec()).unwrap();
                    let Some(DecisionKind::Priority(again)) =
                        rebuilt.decision().map(|decision| &decision.kind)
                    else {
                        panic!("seed {seed}: the rebuilt game asks something else");
                    };
                    assert_eq!(options, again, "seed {seed}, answer {answers}");
                }
            }
            let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
            apply_answer(&mut engine, &decision, answer).unwrap();
            answers += 1;
        }
    }
}
