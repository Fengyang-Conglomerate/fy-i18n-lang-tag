//! Structured syntax diagnostics, workspace index slots, and the single-pass `const` UTS #35 state-machine scanner kernel.

mod error;
pub(crate) mod scanner;
pub(crate) mod workspace;

pub use error::{
    DiagnosticOrigin, DiagnosticSpan, NormalizationError, ParseError, ParseErrorKind, TagError,
    WorkspaceError,
};
pub use workspace::NormalizationSlot;
