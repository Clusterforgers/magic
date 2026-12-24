//! `Ref::CleMaker`: the object that makes a token, written into the token's abilities as it is made (CR 201.5a: a name in
//! the text of an ability a token gets refers to the object that made it).

use std::borrow::Cow;

use mtg_cards::card::TokenSpec;

use super::w6b_create_emblem::r6072_permanent;
use crate::resolve::Cx;

/// The description with the object that makes the token written in for `CleMaker`, as the incarnation it is now, so
/// every token and every copy of one names its own maker for good.
pub(super) fn cle_made_by<'a>(cx: &Cx<'_>, spec: &'a TokenSpec) -> Cow<'a, TokenSpec> {
    let maker = r6072_permanent(cx);
    let fixed = serde_json::to_value(&spec.abilities)
        .ok()
        .and_then(|mut abilities| {
            let named = serde_json::json!({
                "R6072Source": { "id": maker.id, "counter": maker.counter }
            });
            write_in(&mut abilities, &named).then_some(abilities)
        })
        .and_then(|abilities| serde_json::from_value(abilities).ok());
    match fixed {
        Some(abilities) => Cow::Owned(TokenSpec {
            abilities,
            ..spec.clone()
        }),
        None => Cow::Borrowed(spec),
    }
}

/// Replaces each `CleMaker` by `named`; whether there was one.
fn write_in(value: &mut serde_json::Value, named: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(text) if text == "CleMaker" => {
            *value = named.clone();
            true
        }
        serde_json::Value::Object(fields) => {
            fields
                .values_mut()
                .map(|inner| usize::from(write_in(inner, named)))
                .sum::<usize>()
                > 0
        }
        serde_json::Value::Array(items) => {
            items
                .iter_mut()
                .map(|inner| usize::from(write_in(inner, named)))
                .sum::<usize>()
                > 0
        }
        _ => false,
    }
}
