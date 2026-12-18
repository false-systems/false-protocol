//! The *event* half of the FALSE Protocol ("Functional AI-native Semantic
//! Events"): the raw Occurrence, its blocks, and the enrichment state. The
//! *fact* half — the typed `SemanticFact`/`Relation` — lives in `semantic`.
//!
//! The two halves meet at enrichment: an Occurrence is born `Raw` (facts only),
//! and a downstream process resolves it into a typed `SemanticFact`. The
//! protocol owns shapes, never decisions; a product names itself and declares
//! its own authority, elsewhere.
mod blocks;
mod chain;
mod error;
mod event;
mod payloads;
mod store;
mod time;
mod types;

pub use blocks::*;
pub use chain::*;
pub use error::ProtocolError;
pub use event::*;
pub use payloads::*;
pub use store::*;
pub use types::*;
