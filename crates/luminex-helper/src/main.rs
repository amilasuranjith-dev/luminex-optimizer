#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::todo,
    clippy::unimplemented,
    clippy::dbg_macro
)]

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub enum HelperOperation {
    Ping,
    QueryStatus,
}

fn main() {
    // Isolated helper binary stub
    let op = HelperOperation::Ping;
    if let Ok(json) = serde_json::to_string(&op) {
        let _ = json;
    }
}
