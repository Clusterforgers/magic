//! What asks a question, as the seat it is put to sees it: the view of `mtg-protocol`, and whether what is asked for
//! harms its target, which the bots' reading of a card tells (`mtg_testkit::brain::aim`).

use mtg_engine::{Decision, DecisionKind, Engine};
use mtg_protocol::AskingView;
use mtg_testkit::brain::Seen;
use mtg_testkit::brain::aim::{self, Aim};

/// The spell or ability that asks `decision`, as its seat may see it now.
pub(crate) fn asking_view(engine: &Engine, decision: &Decision) -> Option<Box<AskingView>> {
    let mut asking = AskingView::in_game(engine, decision.player, decision)?;
    if let DecisionKind::ChooseTargets(options) = &decision.kind {
        let seen = Seen::new(engine.state(), decision.player);
        asking.harms = aim::of_options(&seen, options) == Aim::Bad;
    }
    Some(Box::new(asking))
}

#[cfg(test)]
mod tests {
    //! Goal: the view of what asks for a target says that it harms it for removal, damage, bounce, a weakening Aura and
    //! the ability of a permanent, and says nothing where it helps the target, where whose the target is depends on the
    //! game, and at a question for no target.
    use mtg_engine::decision::{Answer, PriorityAction};
    use mtg_engine::turn::Step;
    use mtg_testkit::{Driver, Scenario, corpus, ready};
    use rstest::rstest;

    use super::*;

    /// The view of what asks once seat 0 casts `name` with creatures on both sides.
    fn asked(name: &str) -> (AskingView, bool) {
        let card = |name: &str| corpus::card(name).unwrap();
        let lands = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
        let mine = lands
            .iter()
            .chain(&lands)
            .chain(&["Grizzly Bears"])
            .map(|name| ready(card(name)));
        let mut driver = Driver::from_scenario(
            Scenario::new(2)
                .at(2, 0, Step::Main1)
                .hand(0, vec![card(name)])
                .battlefield(0, mine)
                .battlefield(1, vec![ready(card("Serra Angel"))]),
        )
        .unwrap();
        let DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
            panic!("priority was expected");
        };
        let cast = *options.castable.first().unwrap();
        driver
            .answer(Answer::Priority(PriorityAction::CastSpell(cast)))
            .unwrap();
        let decision = driver.decision().unwrap().clone();
        let targets = matches!(decision.kind, DecisionKind::ChooseTargets(_));
        (*asking_view(driver.engine(), &decision).unwrap(), targets)
    }

    #[rstest]
    #[case::destroyed("Murder", true)]
    #[case::exiled("Swords to Plowshares", true)]
    #[case::damaged("Lightning Bolt", true)]
    #[case::returned("Repulse", true)]
    #[case::an_aura_that_binds("Pacifism", true)]
    #[case::made_larger("Giant Growth", false)]
    #[case::an_aura_that_helps("Rancor", false)]
    fn a_question_says_whether_it_harms(#[case] name: &str, #[case] harms: bool) {
        let (asking, targets) = asked(name);
        assert!(targets, "{name} asks for a target");
        assert_eq!(asking.harms, harms, "{name}");
    }

    #[test]
    fn a_question_for_no_target_says_nothing() {
        let (asking, targets) = asked("Serra Angel");
        assert!(!targets);
        assert!(!asking.harms);
    }
}
