//! Goal: checks that play every card of the corpus and every draft on made boards and look for what no single play of a card would show, whatever the card says (`docs/testing.md`, Card walks); one binary of the `mtg-testkit` families.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod accepted;
mod boards;
mod crowds;
mod doubled;
mod firsts;
mod floated;
mod happened;
mod leaves;
mod logs;
mod mana_costs;
mod mates;
mod means;
mod offered;
mod once;
mod pool;
mod same;
mod shot;
mod silent;
mod spared;
mod turned_over;
mod twins;
mod walk;
mod wards;
mod ways;
mod zones;
