//! CLDR 49.1 registry validation diagnostic error type [`ValidationError`] (`no_std`, with exact byte spans).

#![forbid(unsafe_code)]

use core::fmt;

use fy_i18n_lang_tag_core::{DiagnosticOrigin, DiagnosticSpan};

/// Specific failure reason for CLDR 49.1 registry validation.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValidationErrorKind {
    /// Primary language subtag is not registered in CLDR 49.1.
    UnknownLanguage,
    /// Primary language subtag is deprecated in CLDR 49.1 (replace via `canonicalize` first).
    DeprecatedLanguage,
    /// Primary language subtag falls in the private-use range (`qaa..=qtz`), not a public registered language.
    PrivateUseLanguage,
    /// Primary language subtag falls in a CLDR reserved range.
    ReservedLanguage,
    /// Script subtag is not registered in CLDR 49.1.
    UnknownScript,
    /// Script subtag is deprecated in CLDR 49.1 (e.g. `Qaai` -> `Zinh`).
    DeprecatedScript,
    /// Script subtag falls in the private-use range.
    PrivateUseScript,
    /// Script subtag falls in a CLDR reserved range.
    ReservedScript,
    /// Region subtag is not registered in CLDR 49.1.
    UnknownRegion,
    /// Region subtag is deprecated in CLDR 49.1 (e.g. `CS`, `SU`, `AN`).
    DeprecatedRegion,
    /// Region subtag falls in the private-use range.
    PrivateUseRegion,
    /// Region subtag falls in a CLDR reserved range.
    ReservedRegion,
    /// Variant subtag is not registered in CLDR 49.1.
    UnknownVariant,
    /// Variant subtag is deprecated in CLDR 49.1 (e.g. `polytoni`, `heploc`).
    DeprecatedVariant,
    /// Unicode `-u-` extension contains an attribute subtag undefined in CLDR 49.1.
    UnknownUnicodeAttribute,
    /// Unicode `-u-` extension key is not registered in CLDR 49.1.
    UnknownUnicodeKey,
    /// Unicode `-u-` extension key is deprecated (e.g. `kh`, `vt`).
    DeprecatedUnicodeKey,
    /// Unicode `-u-` extension keyword value is unregistered, missing a required value, or violates indirect type rules.
    InvalidUnicodeValue,
    /// Unicode `-u-` extension keyword value is deprecated (e.g. `ca-islamicc`).
    DeprecatedUnicodeValue,
    /// A `valueType="multiple"` `-u-` extension value (e.g. `kr`, `dx`) contains duplicate subtags.
    DuplicateUnicodeValueSubtag,
    /// The 2-letter region prefix of a Unicode `-u-sd-` subdivision code does not match the explicit region subtag (UTS #35 §3.6.5.1).
    SubdivisionRegionMismatch,
    /// Transform `-t-` extension key is not registered in CLDR 49.1.
    UnknownTransformKey,
    /// Transform `-t-` extension key is deprecated.
    DeprecatedTransformKey,
    /// Transform `-t-` extension field value is not registered in CLDR 49.1.
    InvalidTransformValue,
    /// Transform `-t-` extension field value is deprecated.
    DeprecatedTransformValue,
}

/// Registry validation error carrying a specific error kind and half-open byte span.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ValidationError {
    /// Specific reason validation failed.
    pub kind: ValidationErrorKind,
    /// Byte span in the canonical tag that triggered the error (`None` if unavailable).
    pub span: Option<DiagnosticSpan>,
}

impl ValidationError {
    /// Constructs a validation error with a byte span.
    #[must_use]
    #[inline]
    pub const fn with_span(
        kind: ValidationErrorKind,
        origin: DiagnosticOrigin,
        start: usize,
        end: usize,
    ) -> Self {
        Self {
            kind,
            span: Some(DiagnosticSpan::new(origin, start, end)),
        }
    }

    /// Constructs a validation error without a byte span (e.g. for [`CoreTag`](fy_i18n_lang_tag_core::CoreTag) validation).
    #[must_use]
    #[inline]
    pub const fn without_span(kind: ValidationErrorKind) -> Self {
        Self { kind, span: None }
    }

    /// Translates the current span into an outer origin coordinate space.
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

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self.kind {
            ValidationErrorKind::UnknownLanguage => "unregistered primary language subtag",
            ValidationErrorKind::DeprecatedLanguage => "deprecated primary language subtag",
            ValidationErrorKind::PrivateUseLanguage => "private-use primary language subtag",
            ValidationErrorKind::ReservedLanguage => "reserved primary language subtag",
            ValidationErrorKind::UnknownScript => "unregistered script subtag",
            ValidationErrorKind::DeprecatedScript => "deprecated script subtag",
            ValidationErrorKind::PrivateUseScript => "private-use script subtag",
            ValidationErrorKind::ReservedScript => "reserved script subtag",
            ValidationErrorKind::UnknownRegion => "unregistered region subtag",
            ValidationErrorKind::DeprecatedRegion => "deprecated region subtag",
            ValidationErrorKind::PrivateUseRegion => "private-use region subtag",
            ValidationErrorKind::ReservedRegion => "reserved region subtag",
            ValidationErrorKind::UnknownVariant => "unregistered variant subtag",
            ValidationErrorKind::DeprecatedVariant => "deprecated variant subtag",
            ValidationErrorKind::UnknownUnicodeAttribute => "unregistered unicode (-u-) attribute",
            ValidationErrorKind::UnknownUnicodeKey => "unregistered unicode (-u-) key",
            ValidationErrorKind::DeprecatedUnicodeKey => "deprecated unicode (-u-) key",
            ValidationErrorKind::InvalidUnicodeValue => {
                "invalid or unregistered unicode (-u-) value"
            }
            ValidationErrorKind::DeprecatedUnicodeValue => "deprecated unicode (-u-) value",
            ValidationErrorKind::DuplicateUnicodeValueSubtag => {
                "duplicate subtag in multiple-valued unicode (-u-) extension"
            }
            ValidationErrorKind::SubdivisionRegionMismatch => {
                "unicode (-u-sd-) subdivision region prefix does not match explicit region subtag"
            }
            ValidationErrorKind::UnknownTransformKey => "unregistered transform (-t-) key",
            ValidationErrorKind::DeprecatedTransformKey => "deprecated transform (-t-) key",
            ValidationErrorKind::InvalidTransformValue => {
                "invalid or unregistered transform (-t-) value"
            }
            ValidationErrorKind::DeprecatedTransformValue => "deprecated transform (-t-) value",
        };
        match self.span {
            Some(span) => write!(f, "{msg} at bytes {}..{}", span.start, span.end),
            None => f.write_str(msg),
        }
    }
}

impl core::error::Error for ValidationError {}
