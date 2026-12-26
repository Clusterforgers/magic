//! Goal: fetching, caching and ingesting card data against local mock servers and a database per test; one test binary so the crate's integration tests share one link and run together on the thread pool.

mod ap23_propose_spend;
mod audit;
mod automatic;
mod c11i_propose_local;
mod check_rules;
mod choice_times;
mod clread5_judged;
mod clread6_judged;
mod clread7_judged;
mod clread8_judged;
mod clread9_judged;
mod commands;
mod common;
mod compile;
mod coverage;
mod coverage_all;
mod coverage_decks;
mod coverage_read;
mod d20b_translate;
mod draft_store;
mod drafts;
mod drafts_smoke;
mod en1_cards;
mod export_precon;
mod fb27_reported;
mod fetch_decks;
mod fetch_printings;
mod fetch_scryfall;
mod fix_marks;
mod fm1_reported;
mod fm2_reported;
mod fm3_reported;
mod fm4_drafts;
mod forge_check;
mod forge_hint;
mod gaps;
mod ingest;
mod ingest_printings;
mod lf23_lines_paid;
mod memory_runs;
mod promote_draft;
mod propose;
mod propose_http;
mod r2c_runs;
mod r3f2_runs;
mod r3p3_runs;
mod r4f2_runs;
mod r4p1_runs;
mod r4p2_runs;
mod r4p3_runs;
mod r4p5_runs;
mod r5p1_runs;
mod r5p4_runs;
mod r5p5_runs;
mod r5p6_runs;
mod r6p5_runs;
mod r7p5_runs;
mod r7p7_runs;
mod r7q1_runs;
mod r8p5_runs;
mod r8p6_runs;
mod r8q1_runs;
mod reads;
mod rebind_runs;
mod refresh;
mod refute;
mod rf1_judged;
mod rk1_judged;
mod rk2_judged;
mod rk3_judged;
mod rk4_judged;
mod semantic_audit;
mod sg57_top_cast;
mod t18a_propose_speed;
mod tp24_skipped;
mod translate_forge;
mod w2a_promote;
mod w3a_propose_schema;

/// The allocator of the binary, which takes 7% off the drafts checker test (`docs/performance.md`, Cards to read).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The verdicts kept between runs, shared with the tests of `mtg-cards`.
#[path = "../../../mtg-cards/tests/it/common/kept.rs"]
mod kept;
