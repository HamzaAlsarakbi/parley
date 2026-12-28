pub mod client;
pub mod framing;
pub mod state;
pub mod types;
pub mod validation;

pub use framing::{McpResponse, UNTRUSTED_DATA_FRAMING, build_watch_prompt};
pub use state::{
    EffectiveAutonomy, KanbanColumn, project_received_column, project_sent_column,
    resolve_autonomy, sanitize_phase_for_viewer,
};
pub use types::*;
pub use validation::*;
