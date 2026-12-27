//! Lenient normalizing parsers and compile-time `const` constructors for atomic subtags and basic sequences.
//!
//! Strictly separates pure validation from normalizing parsing:
//! - For zero-copy strict validation, use [`fy_refine::subset::Subset::try_from_ref`] / `try_prove_ref` directly.
//! - This module provides `parse_*` (accepting any ASCII casing and normalizing into compact stack carriers [`FixedAsciiStr`])
//!   and `const_parse_*` (zero-copy checked proofs over already-canonical static strings in `const` contexts).

use core::fmt;

use fy_refine::subset::Subset;

use crate::carrier::FixedAsciiStr;

use super::types::{
    ExtensionSingleton, ExtensionSingletonStr, ExtensionSubtag, ExtensionSubtagStr,
    ExtensionValueSubtag, ExtensionValueSubtagStr, Language, LanguageStr, Region, RegionStr,
    Script, ScriptStr, Subtag, SubtagStr, TransformKey, TransformKeyStr, UnicodeKey, UnicodeKeyStr,
    Variant, VariantStr,
};

/// Syntax parse error for atomic subtags (pure `no_std`, implementing [`core::error::Error`]).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubtagError {
    /// Does not match primary language subtag grammar (`2*3ALPHA / 5*8ALPHA`, or non-canonical when canonical casing is required).
    InvalidLanguage,
    /// Does not match script subtag grammar (`4ALPHA`, or non-canonical when canonical casing is required).
    InvalidScript,
    /// Does not match region subtag grammar (`2ALPHA / 3DIGIT`, or non-canonical when canonical casing is required).
    InvalidRegion,
    /// Does not match variant subtag grammar (`5*8alphanum / DIGIT 3alphanum`, or non-canonical when canonical casing is required).
    InvalidVariant,
    /// Does not match generic subtag grammar (`1*8alphanum`, or non-canonical when canonical casing is required).
    InvalidSubtag,
    /// Does not match standard extension singleton grammar (1 alphanumeric character other than `x`/`X`, or uppercase when canonical lowercase is required).
    InvalidExtensionSingleton,
    /// Does not match generic extension payload subtag grammar (`2*8alphanum`, or uppercase when canonical lowercase is required).
    InvalidExtensionSubtag,
    /// Does not match extension attribute/value subtag grammar (`3*8alphanum`, or uppercase when canonical lowercase is required).
    InvalidExtensionValueSubtag,
    /// Does not match Unicode `-u-` key grammar (`alphanum alpha`, or uppercase when canonical lowercase is required).
    InvalidUnicodeKey,
    /// Does not match Transform `-t-` key grammar (`alpha digit`, or uppercase when canonical lowercase is required).
    InvalidTransformKey,
}

impl fmt::Display for SubtagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidLanguage => "invalid language subtag",
            Self::InvalidScript => "invalid script subtag",
            Self::InvalidRegion => "invalid region subtag",
            Self::InvalidVariant => "invalid variant subtag",
            Self::InvalidSubtag => "invalid generic subtag",
            Self::InvalidExtensionSingleton => "invalid extension singleton",
            Self::InvalidExtensionSubtag => "invalid extension subtag",
            Self::InvalidExtensionValueSubtag => "invalid extension value subtag",
            Self::InvalidUnicodeKey => "invalid unicode extension key",
            Self::InvalidTransformKey => "invalid transform extension key",
        };
        f.write_str(msg)
    }
}

impl core::error::Error for SubtagError {}

// ============================================================================
// Internal `const` byte validation kernel (strictly isomorphic to `grammar::atomic` white-box predicates)
// ============================================================================

#[inline]
pub(crate) const fn is_raw_language_bytes(b: &[u8]) -> bool {
    let len = b.len();
    if !((len >= 2 && len <= 3) || (len >= 5 && len <= 8)) {
        return false;
    }
    all_ascii_alpha(b)
}

#[inline]
pub(crate) const fn is_canonical_language_bytes(b: &[u8]) -> bool {
    let len = b.len();
    if !((len >= 2 && len <= 3) || (len >= 5 && len <= 8)) {
        return false;
    }
    all_ascii_lowercase(b)
}

#[inline]
pub(crate) const fn is_raw_script_bytes(b: &[u8]) -> bool {
    b.len() == 4 && all_ascii_alpha(b)
}

#[inline]
pub(crate) const fn is_canonical_script_bytes(b: &[u8]) -> bool {
    b.len() == 4
        && b[0].is_ascii_uppercase()
        && b[1].is_ascii_lowercase()
        && b[2].is_ascii_lowercase()
        && b[3].is_ascii_lowercase()
}

#[inline]
pub(crate) const fn is_raw_region_bytes(b: &[u8]) -> bool {
    (b.len() == 2 && b[0].is_ascii_alphabetic() && b[1].is_ascii_alphabetic())
        || (b.len() == 3 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2].is_ascii_digit())
}

#[inline]
pub(crate) const fn is_canonical_region_bytes(b: &[u8]) -> bool {
    (b.len() == 2 && b[0].is_ascii_uppercase() && b[1].is_ascii_uppercase())
        || (b.len() == 3 && b[0].is_ascii_digit() && b[1].is_ascii_digit() && b[2].is_ascii_digit())
}

#[inline]
pub(crate) const fn is_raw_variant_bytes(b: &[u8]) -> bool {
    let len = b.len();
    if len == 4 {
        b[0].is_ascii_digit() && all_ascii_alnum(b)
    } else {
        len >= 5 && len <= 8 && all_ascii_alnum(b)
    }
}

#[inline]
pub(crate) const fn is_canonical_variant_bytes(b: &[u8]) -> bool {
    is_raw_variant_bytes(b) && no_ascii_uppercase(b)
}

#[inline]
pub(crate) const fn is_raw_subtag_bytes(b: &[u8]) -> bool {
    !b.is_empty() && b.len() <= 8 && all_ascii_alnum(b)
}

#[inline]
pub(crate) const fn is_canonical_subtag_bytes(b: &[u8]) -> bool {
    is_raw_subtag_bytes(b) && no_ascii_uppercase(b)
}

#[inline]
pub(crate) const fn is_raw_extension_singleton_bytes(b: &[u8]) -> bool {
    b.len() == 1 && b[0].is_ascii_alphanumeric() && !b[0].eq_ignore_ascii_case(&b'x')
}

#[inline]
pub(crate) const fn is_canonical_extension_singleton_bytes(b: &[u8]) -> bool {
    is_raw_extension_singleton_bytes(b) && !b[0].is_ascii_uppercase()
}

#[inline]
pub(crate) const fn is_raw_extension_subtag_bytes(b: &[u8]) -> bool {
    b.len() >= 2 && b.len() <= 8 && all_ascii_alnum(b)
}

#[inline]
pub(crate) const fn is_canonical_extension_subtag_bytes(b: &[u8]) -> bool {
    is_raw_extension_subtag_bytes(b) && no_ascii_uppercase(b)
}

#[inline]
pub(crate) const fn is_raw_extension_value_subtag_bytes(b: &[u8]) -> bool {
    b.len() >= 3 && b.len() <= 8 && all_ascii_alnum(b)
}

#[inline]
pub(crate) const fn is_canonical_extension_value_subtag_bytes(b: &[u8]) -> bool {
    is_raw_extension_value_subtag_bytes(b) && no_ascii_uppercase(b)
}

#[inline]
pub(crate) const fn is_raw_unicode_key_bytes(b: &[u8]) -> bool {
    b.len() == 2 && b[0].is_ascii_alphanumeric() && b[1].is_ascii_alphabetic()
}

#[inline]
pub(crate) const fn is_canonical_unicode_key_bytes(b: &[u8]) -> bool {
    is_raw_unicode_key_bytes(b) && no_ascii_uppercase(b)
}

#[inline]
pub(crate) const fn is_raw_transform_key_bytes(b: &[u8]) -> bool {
    b.len() == 2 && b[0].is_ascii_alphabetic() && b[1].is_ascii_digit()
}

#[inline]
pub(crate) const fn is_canonical_transform_key_bytes(b: &[u8]) -> bool {
    is_raw_transform_key_bytes(b) && no_ascii_uppercase(b)
}

const fn all_ascii_alpha(b: &[u8]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_alphabetic() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn all_ascii_lowercase(b: &[u8]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_lowercase() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn all_ascii_alnum(b: &[u8]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_alphanumeric() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn no_ascii_uppercase(b: &[u8]) -> bool {
    let mut i = 0;
    while i < b.len() {
        if b[i].is_ascii_uppercase() {
            return false;
        }
        i = i.saturating_add(1);
    }
    true
}

const fn copy_lowercase<const N: usize>(bytes: &[u8]) -> FixedAsciiStr<N> {
    let mut buf = [0u8; N];
    let mut i = 0;
    while i < bytes.len() {
        buf[i] = bytes[i].to_ascii_lowercase();
        i = i.saturating_add(1);
    }
    // SAFETY: All callers validate that `bytes` has length `<= N` and consists solely of ASCII alphanumeric bytes;
    // lowercasing preserves non-zero ASCII invariant with zeroed trailing padding.
    unsafe { FixedAsciiStr::from_validated_array(buf) }
}

const fn copy_uppercase<const N: usize>(bytes: &[u8]) -> FixedAsciiStr<N> {
    let mut buf = [0u8; N];
    let mut i = 0;
    while i < bytes.len() {
        buf[i] = bytes[i].to_ascii_uppercase();
        i = i.saturating_add(1);
    }
    // SAFETY: All callers validate that `bytes` has length `<= N` and consists solely of ASCII alphanumeric bytes;
    // uppercasing preserves non-zero ASCII invariant with zeroed trailing padding.
    unsafe { FixedAsciiStr::from_validated_array(buf) }
}

const fn copy_titlecase_4(bytes: &[u8]) -> FixedAsciiStr<4> {
    // SAFETY: Callers validate that `bytes` is 4 ASCII letters; Titlecase preserves 4 non-zero ASCII bytes.
    unsafe {
        FixedAsciiStr::from_validated_array([
            bytes[0].to_ascii_uppercase(),
            bytes[1].to_ascii_lowercase(),
            bytes[2].to_ascii_lowercase(),
            bytes[3].to_ascii_lowercase(),
        ])
    }
}

// ============================================================================
// Lenient case-normalizing `const` parsers (outputting compact stack carriers)
// ============================================================================

/// Validates and normalizes a primary language subtag (any ASCII case -> lowercase, 8-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidLanguage`] if the input does not match `2*3ALPHA / 5*8ALPHA`.
pub const fn parse_language(s: &str) -> Result<Language, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_language_bytes(bytes) {
        return Err(SubtagError::InvalidLanguage);
    }
    let fixed = copy_lowercase::<8>(bytes);
    // SAFETY: `bytes` passed `is_raw_language_bytes` and was lowercased to ASCII letters,
    // strictly satisfying `IsCanonicalLanguage` and the non-zero ASCII invariant of `FixedAsciiStr<8>`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a script subtag (any ASCII case -> Titlecase, 4-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidScript`] if the input does not match `4ALPHA`.
pub const fn parse_script(s: &str) -> Result<Script, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_script_bytes(bytes) {
        return Err(SubtagError::InvalidScript);
    }
    let fixed = copy_titlecase_4(bytes);
    // SAFETY: `bytes` passed `is_raw_script_bytes` and was normalized to 1 uppercase + 3 lowercase ASCII letters,
    // strictly satisfying `IsCanonicalScript`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a region subtag (any ASCII case -> uppercase or 3 digits, 3-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidRegion`] if the input does not match `2ALPHA / 3DIGIT`.
pub const fn parse_region(s: &str) -> Result<Region, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_region_bytes(bytes) {
        return Err(SubtagError::InvalidRegion);
    }
    let fixed = copy_uppercase::<3>(bytes);
    // SAFETY: `bytes` passed `is_raw_region_bytes` with letters uppercased (digits unchanged),
    // strictly satisfying `IsCanonicalRegion`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a single variant subtag (any ASCII case -> lowercase, 8-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidVariant`] if the input does not match `5*8alphanum / DIGIT 3alphanum`.
pub const fn parse_variant(s: &str) -> Result<Variant, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_variant_bytes(bytes) {
        return Err(SubtagError::InvalidVariant);
    }
    let fixed = copy_lowercase::<8>(bytes);
    // SAFETY: `bytes` passed `is_raw_variant_bytes` and was lowercased, strictly satisfying `IsCanonicalVariant`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a generic subtag (any ASCII case -> lowercase, 8-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidSubtag`] if the input does not match `1*8alphanum`.
pub const fn parse_subtag(s: &str) -> Result<Subtag, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_subtag_bytes(bytes) {
        return Err(SubtagError::InvalidSubtag);
    }
    let fixed = copy_lowercase::<8>(bytes);
    // SAFETY: `bytes` passed `is_raw_subtag_bytes` and was lowercased, strictly satisfying `IsCanonicalSubtag`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a standard extension singleton (any case -> lowercase, 1-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionSingleton`] if the input is not a single ASCII alphanumeric character other than `x`/`X`.
pub const fn parse_extension_singleton(s: &str) -> Result<ExtensionSingleton, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_extension_singleton_bytes(bytes) {
        return Err(SubtagError::InvalidExtensionSingleton);
    }
    let fixed = copy_lowercase::<1>(bytes);
    // SAFETY: `bytes` passed `is_raw_extension_singleton_bytes` and was lowercased, strictly satisfying `IsCanonicalExtensionSingleton`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a generic extension payload subtag (any case -> lowercase, 8-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionSubtag`] if the input does not match `2*8alphanum`.
pub const fn parse_extension_subtag(s: &str) -> Result<ExtensionSubtag, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_extension_subtag_bytes(bytes) {
        return Err(SubtagError::InvalidExtensionSubtag);
    }
    let fixed = copy_lowercase::<8>(bytes);
    // SAFETY: `bytes` passed `is_raw_extension_subtag_bytes` and was lowercased, strictly satisfying `IsCanonicalExtensionSubtag`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes an extension attribute or value subtag (any case -> lowercase, 8-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionValueSubtag`] if the input does not match `3*8alphanum`.
pub const fn parse_extension_value_subtag(s: &str) -> Result<ExtensionValueSubtag, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_extension_value_subtag_bytes(bytes) {
        return Err(SubtagError::InvalidExtensionValueSubtag);
    }
    let fixed = copy_lowercase::<8>(bytes);
    // SAFETY: `bytes` passed `is_raw_extension_value_subtag_bytes` and was lowercased, strictly satisfying `IsCanonicalExtensionValueSubtag`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a Unicode `-u-` extension key (any case -> lowercase, 2-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidUnicodeKey`] if the input does not match `alphanum alpha`.
pub const fn parse_unicode_key(s: &str) -> Result<UnicodeKey, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_unicode_key_bytes(bytes) {
        return Err(SubtagError::InvalidUnicodeKey);
    }
    let fixed = copy_lowercase::<2>(bytes);
    // SAFETY: `bytes` passed `is_raw_unicode_key_bytes` and was lowercased, strictly satisfying `IsCanonicalUnicodeKey`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

/// Validates and normalizes a Transform `-t-` extension key (any case -> lowercase, 2-byte stack carrier).
///
/// # Errors
///
/// Returns [`SubtagError::InvalidTransformKey`] if the input does not match `alpha digit`.
pub const fn parse_transform_key(s: &str) -> Result<TransformKey, SubtagError> {
    let bytes = s.as_bytes();
    if !is_raw_transform_key_bytes(bytes) {
        return Err(SubtagError::InvalidTransformKey);
    }
    let fixed = copy_lowercase::<2>(bytes);
    // SAFETY: `bytes` passed `is_raw_transform_key_bytes` and was lowercased, strictly satisfying `IsCanonicalTransformKey`.
    Ok(unsafe { Subset::from_val_unchecked(fixed) })
}

// ============================================================================
// Compile-time zero-copy strict canonical `const_parse_*` entry points (for `const` and macro target-side re-verification)
// ============================================================================

/// Compile-time zero-copy validation for a canonical primary language string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidLanguage`] if the input does not match canonical lowercase primary language grammar.
pub const fn const_parse_language(s: &str) -> Result<&LanguageStr, SubtagError> {
    if !is_canonical_language_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidLanguage);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalLanguage`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical script string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidScript`] if the input does not match canonical Titlecase script grammar.
pub const fn const_parse_script(s: &str) -> Result<&ScriptStr, SubtagError> {
    if !is_canonical_script_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidScript);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalScript`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical region string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidRegion`] if the input does not match canonical uppercase/numeric region grammar.
pub const fn const_parse_region(s: &str) -> Result<&RegionStr, SubtagError> {
    if !is_canonical_region_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidRegion);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalRegion`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical single variant string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidVariant`] if the input does not match canonical lowercase variant grammar.
pub const fn const_parse_variant(s: &str) -> Result<&VariantStr, SubtagError> {
    if !is_canonical_variant_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidVariant);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalVariant`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical generic subtag string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidSubtag`] if the input does not match canonical lowercase generic subtag grammar.
pub const fn const_parse_subtag(s: &str) -> Result<&SubtagStr, SubtagError> {
    if !is_canonical_subtag_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidSubtag);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalSubtag`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical standard extension singleton string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionSingleton`] if the input does not match canonical lowercase singleton grammar.
pub const fn const_parse_extension_singleton(
    s: &str,
) -> Result<&ExtensionSingletonStr, SubtagError> {
    if !is_canonical_extension_singleton_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidExtensionSingleton);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalExtensionSingleton`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical generic extension payload subtag string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionSubtag`] if the input does not match canonical lowercase extension subtag grammar.
pub const fn const_parse_extension_subtag(s: &str) -> Result<&ExtensionSubtagStr, SubtagError> {
    if !is_canonical_extension_subtag_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidExtensionSubtag);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalExtensionSubtag`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical extension attribute or value subtag string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidExtensionValueSubtag`] if the input does not match canonical lowercase attribute/value subtag grammar.
pub const fn const_parse_extension_value_subtag(
    s: &str,
) -> Result<&ExtensionValueSubtagStr, SubtagError> {
    if !is_canonical_extension_value_subtag_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidExtensionValueSubtag);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalExtensionValueSubtag`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical Unicode `-u-` extension key string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidUnicodeKey`] if the input does not match canonical lowercase `-u-` key grammar.
pub const fn const_parse_unicode_key(s: &str) -> Result<&UnicodeKeyStr, SubtagError> {
    if !is_canonical_unicode_key_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidUnicodeKey);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalUnicodeKey`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}

/// Compile-time zero-copy validation for a canonical Transform `-t-` extension key string slice.
///
/// # Errors
///
/// Returns [`SubtagError::InvalidTransformKey`] if the input does not match canonical lowercase `-t-` key grammar.
pub const fn const_parse_transform_key(s: &str) -> Result<&TransformKeyStr, SubtagError> {
    if !is_canonical_transform_key_bytes(s.as_bytes()) {
        return Err(SubtagError::InvalidTransformKey);
    }
    // SAFETY: `s` passed byte-level validation equivalent to `IsCanonicalTransformKey`.
    Ok(unsafe { Subset::from_ref_unchecked(s) })
}
