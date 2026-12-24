//! Goal: an engine copied without its log and given the log again is the engine it was: at every decision of seeded games the copy holds no event, asks the same decision, takes the same answer to the same state and events, and a game played on such copies ends as the straight one.
#![allow(clippy::unwrap_used)]

use mtg_engine::Engine;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{RandomBot, fuzz_setup};
use rstest::rstest;

#[rstest]
fn a_copy_given_its_log_again_plays_on_as_the_engine(
    #[values(2, 4)] seats: usize,
    #[values(1, 2, 3)] seed: u64,
) {
    let mut engine = Engine::new(fuzz_setup(seats, seed)).unwrap();
    let mut other = engine.clone();
    let mut bot = RandomBot::new(seed, 0);
    for _ in 0..400 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let copy = other.without_log();
        assert_eq!(copy.events(), []);
        assert_eq!(copy.state_hash(), engine.state_hash());
        assert_eq!(copy.decision(), Some(&decision));
        other = copy.with_log(other.events().to_vec());
        let answer = bot.choose_in(&decision, engine.state());
        let straight = apply_answer(&mut engine, &decision, answer.clone());
        let copied = apply_answer(&mut other, &decision, answer);
        assert_eq!(straight.is_ok(), copied.is_ok());
        assert_eq!(engine.events(), other.events());
        assert_eq!(engine.state_hash(), other.state_hash());
    }
    assert_eq!(engine.result(), other.result());
}
