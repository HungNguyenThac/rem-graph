//! rem-graph-extract crate

#![allow(
    clippy::collapsible_if,
    clippy::collapsible_str_replace,
    clippy::filter_next,
    clippy::if_same_then_else,
    clippy::manual_contains
)]

mod commonjs_requires;
pub mod embedded;
pub mod engine;
pub mod ext_config;
pub mod function_ref;
pub mod lang;
mod links;
pub mod markdown;
mod pascal_include;
pub mod spec;
pub mod syntax_tokens;
mod value_refs;
pub mod walker;

pub use engine::{
    AdmissionError, ExtractOptions, ExtractionStage, PARSE_COLLAPSE_WARNING, ProjectGitignore,
    detect_language, detect_language_for_source, detect_language_of, detect_language_with,
    document_admission, extract_file, extract_file_with_options,
    extract_file_with_options_observer, extract_project, extract_source, extract_source_with,
    extract_source_with_observer, include_exclude_pattern_matches, is_extraction_warning,
};
pub use ext_config::ExtensionOverrides;
pub use rem_graph_core::source_file::{
    SourceText, is_source_file, oversize_stamp, read_source_file,
};
