//! rem-graph-core crate

pub mod brand;
pub mod config;
pub mod deprioritize;
pub mod errors;
pub mod file_class;
pub mod flows;
pub mod generated_header;
pub mod index_paths;
pub mod logger;
pub mod node_id;
pub mod source_file;
pub mod terms;
pub mod traits;
pub mod types;
pub mod wsl;

pub use errors::{Result, RemGraphError};
pub use index_paths::{IndexPaths, IndexPathsError};
