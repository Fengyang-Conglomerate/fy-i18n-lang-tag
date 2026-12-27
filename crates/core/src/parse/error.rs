//! Error types for full language tag parsing, capacity limits, and normalization workspaces (pure `no_std`, implementing [`core::error::Error`]).

use core::fmt;

use crate::carrier::CapacityError;

/// Input source to which a diagnostic byte span belongs.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DiagnosticOrigin {
    /// Complete input string.
    Input,
    /// Language identifier segment (`LanguageId`).
    LanguageId,
    /// Tag tail segment (`TagTail`).
    TagTail,
    /// Variant sequence segment (`VariantList`).
    VariantList,
    /// Standard extension list segment (`ExtensionList`).
    ExtensionList,
    /// Unicode `-u-` extension segment (`UnicodeExtension`).
    UnicodeExtension,
    /// Transform `-t-` extension segment (`TransformExtension`).
    TransformExtension,
    /// Private-use `-x-` extension segment (`PrivateExtension`).
    PrivateExtension,
    /// RFC 4647 basic language range (`BasicLanguageRange`).
    BasicLanguageRange,
    /// RFC 4647 extended language range (`ExtendedLanguageRange`).
    ExtendedLanguageRange,
}

/// Half-open byte range `[start, end)` pointing directly to the source slice that triggered a diagnostic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DiagnosticSpan {
    /// Input source to which the span belongs.
    pub origin: DiagnosticOrigin,
    /// Inclusive start byte offset.
    pub start: usize,
    /// Exclusive end byte offset.
    pub end: usize,
}

impl DiagnosticSpan {
    /// Constructs a diagnostic byte span.
    #[must_use]
    #[inline]
    pub const fn new(origin: DiagnosticOrigin, start: usize, end: usize) -> Self {
        Self { origin, start, end }
    }

    /// Shifts this span into an outer origin and base offset, returning `None` on overflow.
    #[must_use]
    #[inline]
    pub const fn rebase(self, origin: DiagnosticOrigin, base_offset: usize) -> Option<Self> {
        let Some(start) = base_offset.checked_add(self.start) else {
            return None;
        };
        let Some(end) = base_offset.checked_add(self.end) else {
            return None;
        };
        Some(Self { origin, start, end })
    }
}

/// Fine-grained syntax error categories for modern Unicode language tags.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParseErrorKind {
    /// Input string is empty.
    EmptyInput,
    /// Empty subtag caused by consecutive, leading, or trailing hyphens.
    EmptySubtag,
    /// Input contains a non-7-bit ASCII byte (or NUL byte).
    NonAscii,
    /// Primary language subtag does not match `2*3ALPHA / 5*8ALPHA`.
    InvalidLanguage,
    /// Invalid or out-of-order subtag at a general position (e.g. invalid length/characters, duplicate script/region, `_` separator, or `extlang`).
    InvalidSubtag,
    /// Duplicate variant subtag (comparing ASCII case-insensitively).
    DuplicateVariant,
    /// Standard extension block is too short, has an invalid payload subtag, or has an invalid singleton.
    InvalidExtension,
    /// Duplicate standard extension singleton (comparing ASCII case-insensitively).
    DuplicateExtensionSingleton,
    /// Invalid Unicode `-u-` extension syntax.
    InvalidUnicodeExtension,
    /// Duplicate attribute in a Unicode `-u-` extension (comparing ASCII case-insensitively).
    DuplicateUnicodeAttribute,
    /// Duplicate key in a Unicode `-u-` extension (comparing ASCII case-insensitively).
    DuplicateUnicodeKey,
    /// Invalid Transform `-t-` extension syntax (including a valueless `tkey`, missing `tlang`/`tfield`, or invalid `tlang`).
    InvalidTransformExtension,
    /// Duplicate `tkey` in a Transform `-t-` extension (comparing ASCII case-insensitively).
    DuplicateTransformKey,
    /// Invalid private-use `-x-` extension syntax (missing payload or payload subtag length outside `1..=8`).
    InvalidPrivateExtension,
    /// Strict canonical check detected non-canonical casing, ordering, or uncollapsed `"true"` value.
    NotCanonical,
}

/// Language tag parse error carrying a precise error category and an optional byte span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ParseError {
    /// Specific syntax error kind.
    pub kind: ParseErrorKind,
    /// Half-open byte span in the source input where the error occurred (`None` if unknown or offset overflowed).
    pub span: Option<DiagnosticSpan>,
}

impl ParseError {
    /// Constructs a parse error with a diagnostic span.
    #[must_use]
    #[inline]
    pub const fn with_span(
        kind: ParseErrorKind,
        origin: DiagnosticOrigin,
        start: usize,
        end: usize,
    ) -> Self {
        Self {
            kind,
            span: Some(DiagnosticSpan::new(origin, start, end)),
        }
    }

    /// Constructs a parse error without a diagnostic span.
    #[must_use]
    #[inline]
    pub const fn without_span(kind: ParseErrorKind) -> Self {
        Self { kind, span: None }
    }

    /// Rebases this error's span into an outer origin coordinate space.
    #[must_use]
    #[inline]
    pub const fn rebase(self, origin: DiagnosticOrigin, base_offset: usize) -> Self {
        let span = match self.span {
            Some(s) => s.rebase(origin, base_offset),
            None => None,
        };
        Self {
            kind: self.kind,
            span,
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self.kind {
            ParseErrorKind::EmptyInput => "language tag input is empty",
            ParseErrorKind::EmptySubtag => "empty subtag in language tag",
            ParseErrorKind::NonAscii => "non-ASCII or NUL byte in language tag",
            ParseErrorKind::InvalidLanguage => "invalid primary language subtag",
            ParseErrorKind::InvalidSubtag => "invalid or misplaced subtag",
            ParseErrorKind::DuplicateVariant => "duplicate variant subtag",
            ParseErrorKind::InvalidExtension => "invalid extension subtag sequence",
            ParseErrorKind::DuplicateExtensionSingleton => "duplicate extension singleton",
            ParseErrorKind::InvalidUnicodeExtension => "invalid unicode (-u-) extension",
            ParseErrorKind::DuplicateUnicodeAttribute => "duplicate unicode extension attribute",
            ParseErrorKind::DuplicateUnicodeKey => "duplicate unicode extension key",
            ParseErrorKind::InvalidTransformExtension => "invalid transform (-t-) extension",
            ParseErrorKind::DuplicateTransformKey => "duplicate transform extension key",
            ParseErrorKind::InvalidPrivateExtension => "invalid private (-x-) extension",
            ParseErrorKind::NotCanonical => "language tag is not in canonical form",
        };
        match self.span {
            Some(span) => write!(f, "{msg} at bytes {}..{}", span.start, span.end),
            None => f.write_str(msg),
        }
    }
}

impl core::error::Error for ParseError {}

/// Combined error for parsing into a fixed-capacity carrier, separating syntax failures from capacity exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TagError {
    /// Input syntax is invalid.
    Parse(ParseError),
    /// Target carrier capacity is too small to hold the normalized result.
    Capacity(CapacityError),
}

impl From<ParseError> for TagError {
    #[inline]
    fn from(err: ParseError) -> Self {
        Self::Parse(err)
    }
}

impl From<CapacityError> for TagError {
    #[inline]
    fn from(err: CapacityError) -> Self {
        Self::Capacity(err)
    }
}

impl fmt::Display for TagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(err) => err.fmt(f),
            Self::Capacity(err) => err.fmt(f),
        }
    }
}

impl core::error::Error for TagError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Parse(err) => Some(err),
            Self::Capacity(err) => Some(err),
        }
    }
}

/// Error indicating that the caller-provided normalization workspace has too few [`NormalizationSlot`](super::NormalizationSlot) entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WorkspaceError {
    /// Number of slots required to complete the operation.
    pub required: usize,
    /// Number of slots actually provided by the caller.
    pub available: usize,
}

impl WorkspaceError {
    /// Constructs a workspace capacity error.
    #[must_use]
    #[inline]
    pub const fn new(required: usize, available: usize) -> Self {
        Self {
            required,
            available,
        }
    }
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "normalization workspace too small: required {} slots, available {} slots",
            self.required, self.available
        )
    }
}

impl core::error::Error for WorkspaceError {}

/// Error for explicit-workspace parsing and normalization, distinguishing syntax failure, workspace exhaustion, and target carrier capacity exhaustion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NormalizationError {
    /// Input syntax is invalid.
    Parse(ParseError),
    /// Provided [`NormalizationSlot`](super::NormalizationSlot) slice is too small.
    Workspace(WorkspaceError),
    /// Target carrier capacity is too small to hold the normalized result.
    Capacity(CapacityError),
}

impl From<ParseError> for NormalizationError {
    #[inline]
    fn from(err: ParseError) -> Self {
        Self::Parse(err)
    }
}

impl From<WorkspaceError> for NormalizationError {
    #[inline]
    fn from(err: WorkspaceError) -> Self {
        Self::Workspace(err)
    }
}

impl From<CapacityError> for NormalizationError {
    #[inline]
    fn from(err: CapacityError) -> Self {
        Self::Capacity(err)
    }
}

impl From<TagError> for NormalizationError {
    #[inline]
    fn from(err: TagError) -> Self {
        match err {
            TagError::Parse(e) => Self::Parse(e),
            TagError::Capacity(e) => Self::Capacity(e),
        }
    }
}

impl fmt::Display for NormalizationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(err) => err.fmt(f),
            Self::Workspace(err) => err.fmt(f),
            Self::Capacity(err) => err.fmt(f),
        }
    }
}

impl core::error::Error for NormalizationError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Parse(err) => Some(err),
            Self::Workspace(err) => Some(err),
            Self::Capacity(err) => Some(err),
        }
    }
}
