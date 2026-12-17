//! Application layer: slice digests (stage 1), report aggregation (stage 2), engine dispatch and source anchor verification.

pub mod anchors;
pub mod batch;
pub mod brief;
pub mod chunk;
pub mod config;
pub mod daily;
pub mod diagnose;
pub mod digest;
pub mod edits;
pub mod engine;
pub mod export;
pub mod human;
pub mod keystore;
pub mod lang;
pub mod layered;
pub mod local_tools;
pub mod manifest;
pub mod material;
pub mod model_json;
pub mod monthly;
pub mod openai;
pub mod period;
pub mod presets;
mod process;
pub mod progress;
pub mod prompt_library;
pub mod prompts;
pub mod quarterly;
pub mod report_io;
pub mod rollup;
pub mod scan;
pub mod search;
pub mod self_stats;
pub mod sidebar;
pub mod stage1;
pub mod structure;
pub mod summarize;
mod textsim;
pub mod versions;
pub mod warning;
pub mod weekly;
pub mod yearly;

pub use config::{
    AgentSettings, AppConfig, KeyUpdate, ModelConfig, ProviderConfig, MAX_DAY_BOUNDARY_HOUR,
};
pub use daily::{generate_daily, DailyOptions, DailyResult};
pub use digest::{Digest, Point, StoredDigest};
pub use engine::{Engine, ModelInfo};
pub use keystore::KeyStore;
pub use report_io::{ReportMode, ReportOptions, DEFAULT_CONCURRENCY};
pub use summarize::Budgets;
pub use warning::Warning;
