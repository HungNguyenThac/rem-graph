mod chunks;
pub mod connection;
mod file_identity;
pub mod index_lease;
pub mod index_state;
pub mod index_state_publisher;
mod lens;
pub mod migrations;
pub mod queries;
pub mod rebuild;
pub mod schema;
#[cfg(any(test, feature = "test-hooks"))]
pub mod test_support;
pub mod uninit;
pub mod viewer;
pub mod wsl_shared_index;

pub use chunks::{
    ChunkLocation, ChunkRevision, ChunkRow, ChunkSnapshot, ChunkView, RootChunk, RootDeltaCounts,
    RootVectors, VectorViewKey,
};
pub use connection::{
    ExtractionStampIssue, LayerChanges, LayerEpochs, LayerInfo, LayerPin, Store, StoreError,
    StoreStatusOpen, StoreWriteAuthorization, StoreWriteOpen, StoreWritePurpose, daemon_region,
};
pub use file_identity::{PathIdentity, path_still_names_file};
pub use index_lease::{IndexLease, IndexLeaseError, IndexLeaseValidationError};
pub use index_state::{
    AuthoritativeSlot, CURRENT_EXTRACTION_VERSION, CURRENT_STORAGE_PROTOCOL, CorruptReason,
    EXTRACTION_VERSION_KEY, ExtractionStatus, IndexStateClassification, SlotOutcome, StatePhase,
    StateSlotRecord, canonical_checksum_payload, checksum_hex, classify, classify_slots,
};
pub use index_state_publisher::{
    ParentSyncStatus, PublishedState, StatePublishError, publish_index_state,
};
pub use lens::{
    LensError, LensMode, REGION_BRANCH_PREFIX, install as install_lens, is_region_head,
};
pub use queries::{
    DEFAULT_WAL_VALVE_MB, FileHealthRow, FilePinMatches, FuzzyNodeCandidate, NodePlace,
    REM_GRAPH_NO_WAL_DEFER, REM_GRAPH_WAL_VALVE_MB, import_path_keys, reference_name_tail,
    wal_valve_threshold_bytes,
};
pub use rebuild::{
    ActiveFullRebuild, FullRebuild, RebuildError, RebuildKind, begin_full_rebuild,
    begin_full_rebuild_dropping_layers, resume_full_rebuild,
};
pub use uninit::{UninitError, UninitOutcome, uninit_index, uninit_index_with_drain};
pub use viewer::{FilePairEdgeRow, RoutingRow, TopCallingFile};
pub use wsl_shared_index::wsl_shared_index_guidance;
