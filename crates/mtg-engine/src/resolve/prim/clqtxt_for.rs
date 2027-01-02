//! The price asked for each of several permanents names the one it is for: "Pay 3 life for Grizzly Bears?" (Killing Wave).

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;

use crate::choose::Target;
use crate::decision::DecisionKind;
use crate::resolve::{Cx, Run};

/// `run`, a payment that may ask, with the permanent in the question where the one asked is its controller.
pub(super) fn named(cx: &Cx<'_>, effect: &Effect, mut run: Run) -> Run {
    let Effect::Pay {
        who: Ref::ControllerOf(of) | Ref::OwnerOf(of),
        ..
    } = effect
    else {
        return run;
    };
    let Ref::Bound(name) = of.as_ref() else {
        return run;
    };
    let Some([Target::Object(object)]) = cx.scope.bindings.get(name).map(Vec::as_slice) else {
        return run;
    };
    if let Run::Ask(asked) = &mut run
        && let DecisionKind::YesNo(options) = &mut asked.kind
        && object.id != options.source
        && let Some(words) = options.text.strip_suffix('?')
        && let Some(said) = cx.state().object(object.id)
        && said.face_down().is_none()
    {
        options.text = format!("{words} for {}?", said.card().name);
    }
    run
}

#[cfg(test)]
mod tests {
    //! Goal: a price asked of the controller of a bound permanent names that permanent, and no other price is changed.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::zones::Zone;

    #[rstest]
    #[case::its_controller(r#"{"ControllerOf":{"Bound":"it"}}"#, "Pay 3 life for Island?")]
    #[case::you(r#""You""#, "Pay 3 life?")]
    #[case::of_itself(r#"{"ControllerOf":"This"}"#, "Pay 3 life?")]
    fn a_price_names_what_it_is_for(#[case] who: &str, #[case] asked: &str) {
        let seats = vec![
            vec![creature("Source", 1, 1)],
            vec![creature("Island", 1, 1)],
        ];
        let game = state(vec![Vec::new(); 2], seats);
        let of = |name: &str| {
            let mut all = game.zone(Zone::Battlefield).iter();
            let found = all.find_map(|id| game.object(*id).filter(|o| o.card().name == name));
            found.unwrap().reference()
        };
        let (source, land) = (of("Source"), of("Island"));
        let effect: Effect = serde_json::from_str(&format!(
            r#"{{"Pay":{{"who":{who},"cost":[{{"PayLife":3}}],"unpaid":[{{"Draw":{{}}}}]}}}}"#
        ))
        .unwrap();
        let mut resolving = Resolving::begin(source.id);
        let it = vec![Target::Object(land)];
        resolving.bindings.insert("it".into(), it);
        let cx = Cx {
            scope: Scope {
                bindings: &resolving.bindings,
                ..Scope::announcing(&game, PlayerId::from_index(0), source)
            },
            resolving: &resolving,
        };
        let run = named(&cx, &effect, super::super::pay::run(&cx, &effect).unwrap());
        let Run::Ask(decision) = run else {
            panic!("nobody is asked")
        };
        let DecisionKind::YesNo(options) = decision.kind else {
            panic!("no yes-or-no question")
        };
        assert_eq!(options.text, asked);
    }
}
