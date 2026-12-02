//! Lossless compression of model weight files.
//!
//! Files are split into tensor segments; identical segments are stored once, each
//! segment is split into byte planes by dtype, and each plane is entropy coded.
//! Restoring a file reproduces its original bytes exactly.

pub mod archive;
pub(crate) mod blob;
pub mod ctx;
pub mod derive;
pub mod error;
pub mod lifecycle;
pub mod planes;
pub mod rans;
pub mod safetensors;
pub mod store;
pub mod tree;

pub use archive::{Archive, Stats};
pub use error::{Error, Result};
pub use lifecycle::{ExtractOpts, ExtractReceipt, FileState, RepackFile, RepackReport};
pub use store::{IngestOpts, IngestReport, Store, StoreStats, CHUNK_BYTES};
pub use tree::{
    SafetensorsTensorMeta, TreeExtractReceipt, TreeFileInfo, TreeIngestReport, TreeReleaseReport,
    TreeRepackReport,
};
