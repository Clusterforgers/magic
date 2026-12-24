//! The named flows of the dev table: `flows.json`, read at each request so a flow can be edited while the server runs.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::deal::Deal;

/// One flow: a table and what to do on it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flow {
    /// Its id, for `?flow=`.
    pub id: String,
    /// What the player does, in one line.
    pub play: String,
    /// The table.
    pub table: Deal,
}

/// Every named flow, in file order.
pub fn all() -> Result<Vec<Flow>, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/dev_table/flows.json");
    let text = std::fs::read_to_string(&path).map_err(|error| format!("flows.json: {error}"))?;
    serde_json::from_str(&text).map_err(|error| format!("flows.json: {error}"))
}

/// The flow called `id`.
pub fn named(id: &str) -> Result<Flow, String> {
    all()?
        .into_iter()
        .find(|flow| flow.id == id)
        .ok_or_else(|| format!("there is no flow {id:?}"))
}

#[cfg(test)]
mod tests {
    //! Goal: every named flow has an id of its own and describes a table the engine starts.
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_flow_deals() {
        let flows = all().unwrap();
        let ids: BTreeSet<&str> = flows.iter().map(|flow| flow.id.as_str()).collect();
        assert_eq!(ids.len(), flows.len(), "an id twice");
        for flow in &flows {
            let setup = flow
                .table
                .setup()
                .unwrap_or_else(|error| panic!("{}: {error}", flow.id));
            mtg_engine::Engine::new(setup).unwrap_or_else(|error| panic!("{}: {error}", flow.id));
        }
    }
}
