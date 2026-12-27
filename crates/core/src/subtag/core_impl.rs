//! Structured core language triplet [`CoreTag`] (`language` + optional `script` + optional `region`).
//!
//! Derives the full [`fy_refine`] purity contract (`PureView`, `PureDrop`, `PureClone`, `PureEq`, `PureOrd`, `PureHash`),
//! automatically exporting pure field projection operators `core_tag::{Language, Script, Region}` so downstream crates can
//! compose refined predicates directly over its fields. Built on fixed-width [`crate::carrier::FixedAsciiStr`], it occupies
//! only 17 bytes and implements [`Copy`].

use core::fmt;
use core::str::FromStr;

use fy_refine::{PureClone, PureDrop, PureEq, PureHash, PureOrd, PureView};

use super::ext::RefinedStrExt;
use super::parse::{
    is_canonical_language_bytes, is_canonical_region_bytes, is_canonical_script_bytes,
    parse_language, parse_region, parse_script,
};
use super::types::{Language, Region, Script};

/// Compact core language tag triplet (primary language, optional explicit script, optional explicit region).
///
/// Each public field is itself a strongly refined [`fy_refine::subset::Subset`] value, so any combination of valid field
/// values upholds the core triplet grammar invariant. Callers can read or destructure fields directly, or compose
/// white-box refinement constraints via the derived `core_tag::{Language, Script, Region}` projection operators
/// (e.g. `Subset<then!(core_tag::Region, IsSome), CoreTag>`).
#[derive(Debug, Copy, PureView, PureDrop, PureClone, PureEq, PureOrd, PureHash)]
pub struct CoreTag {
    /// Primary language subtag (canonical lowercase, 8 bytes).
    pub language: Language,
    /// Optional explicit script subtag (canonical Titlecase, 4 bytes).
    pub script: Option<Script>,
    /// Optional explicit region subtag (canonical uppercase or 3 digits, 3 bytes).
    pub region: Option<Region>,
}

/// Error returned when parsing a [`CoreTag`] (pure `no_std`, implementing [`core::error::Error`]).
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoreTagParseError {
    /// Input string is empty.
    EmptyInput,
    /// Empty subtag caused by leading, trailing, or consecutive hyphens.
    EmptySubtag {
        /// Byte offset of the empty subtag in the original input.
        offset: usize,
    },
    /// Primary language subtag is invalid.
    InvalidLanguage,
    /// Encountered a subtag that does not fit `script` / `region` or extends beyond the core triplet (e.g. variant, extension, or duplicate field).
    UnexpectedSubtag {
        /// Start byte offset of the unexpected subtag in the original input.
        offset: usize,
    },
    /// Strict canonical parsing detected a subtag not in UTS #35 canonical casing.
    NotCanonical {
        /// Start byte offset of the first non-canonical subtag in the original input.
        offset: usize,
    },
}

impl fmt::Display for CoreTagParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::EmptyInput => f.write_str("core tag input is empty"),
            Self::EmptySubtag { offset } => write!(f, "empty subtag at byte offset {offset}"),
            Self::InvalidLanguage => f.write_str("invalid primary language subtag"),
            Self::UnexpectedSubtag { offset } => {
                write!(f, "unexpected subtag or suffix at byte offset {offset}")
            }
            Self::NotCanonical { offset } => {
                write!(f, "non-canonical core tag subtag at byte offset {offset}")
            }
        }
    }
}

impl core::error::Error for CoreTagParseError {}

impl CoreTag {
    /// Canonical undetermined-language core triplet constant `"und"`.
    pub const UND: Self = Self {
        language: match parse_language("und") {
            Ok(v) => v,
            Err(_) => panic!("und is a canonical language"),
        },
        script: None,
        region: None,
    };

    /// Infallibly constructs a core triplet from canonicalized strongly typed components.
    #[must_use]
    #[inline]
    pub const fn new(language: Language, script: Option<Script>, region: Option<Region>) -> Self {
        Self {
            language,
            script,
            region,
        }
    }

    /// Parses and case-normalizes a core triplet leniently (accepts only `language[-script][-region]`, rejecting variants and extensions).
    ///
    /// # Errors
    ///
    /// Returns [`CoreTagParseError`] if the input is empty, contains an empty subtag, has an invalid primary language,
    /// or carries any non-core suffix.
    pub const fn parse(s: &str) -> Result<Self, CoreTagParseError> {
        let bytes = s.as_bytes();
        if bytes.is_empty() {
            return Err(CoreTagParseError::EmptyInput);
        }

        // First segment: primary language
        let (lang_end, has_more) = find_hyphen(bytes, 0);
        if lang_end == 0 {
            return Err(CoreTagParseError::EmptySubtag { offset: 0 });
        }
        let lang_str = slice_str(s, 0, lang_end);
        let Ok(language) = parse_language(lang_str) else {
            return Err(CoreTagParseError::InvalidLanguage);
        };
        if !has_more {
            return Ok(Self::new(language, None, None));
        }

        // Second segment: optional script or region
        let seg2_start = lang_end.saturating_add(1);
        if seg2_start >= bytes.len() {
            return Err(CoreTagParseError::EmptySubtag { offset: seg2_start });
        }
        let (seg2_end, has_seg3) = find_hyphen(bytes, seg2_start);
        if seg2_end == seg2_start {
            return Err(CoreTagParseError::EmptySubtag { offset: seg2_start });
        }
        let seg2_str = slice_str(s, seg2_start, seg2_end);

        if let Ok(script) = parse_script(seg2_str) {
            if !has_seg3 {
                return Ok(Self::new(language, Some(script), None));
            }
            // Third segment: only region is allowed, with no trailing subtags.
            let seg3_start = seg2_end.saturating_add(1);
            if seg3_start >= bytes.len() {
                return Err(CoreTagParseError::EmptySubtag { offset: seg3_start });
            }
            let (seg3_end, has_seg4) = find_hyphen(bytes, seg3_start);
            if seg3_end == seg3_start {
                return Err(CoreTagParseError::EmptySubtag { offset: seg3_start });
            }
            let seg3_str = slice_str(s, seg3_start, seg3_end);
            let Ok(region) = parse_region(seg3_str) else {
                return Err(CoreTagParseError::UnexpectedSubtag { offset: seg3_start });
            };
            if has_seg4 {
                let seg4_start = seg3_end.saturating_add(1);
                if seg4_start >= bytes.len() || bytes[seg4_start] == b'-' {
                    return Err(CoreTagParseError::EmptySubtag { offset: seg4_start });
                }
                return Err(CoreTagParseError::UnexpectedSubtag { offset: seg4_start });
            }
            return Ok(Self::new(language, Some(script), Some(region)));
        }

        if let Ok(region) = parse_region(seg2_str) {
            if has_seg3 {
                let seg3_start = seg2_end.saturating_add(1);
                if seg3_start >= bytes.len() || bytes[seg3_start] == b'-' {
                    return Err(CoreTagParseError::EmptySubtag { offset: seg3_start });
                }
                return Err(CoreTagParseError::UnexpectedSubtag { offset: seg3_start });
            }
            return Ok(Self::new(language, None, Some(region)));
        }

        Err(CoreTagParseError::UnexpectedSubtag { offset: seg2_start })
    }

    /// Parses a core triplet in strict canonical form (requires UTS #35 canonical casing, rejecting non-canonical casing).
    ///
    /// # Errors
    ///
    /// Returns the corresponding syntax error for invalid grammar or trailing subtags, or
    /// [`CoreTagParseError::NotCanonical`] if any subtag is not in canonical casing.
    pub const fn parse_canonical(s: &str) -> Result<Self, CoreTagParseError> {
        let parsed = match Self::parse(s) {
            Ok(v) => v,
            Err(e) => return Err(e),
        };
        let bytes = s.as_bytes();
        let (lang_end, has_more) = find_hyphen(bytes, 0);
        if !is_canonical_language_bytes(slice_bytes(bytes, 0, lang_end)) {
            return Err(CoreTagParseError::NotCanonical { offset: 0 });
        }
        if !has_more {
            return Ok(parsed);
        }
        let seg2_start = lang_end.saturating_add(1);
        let (seg2_end, has_seg3) = find_hyphen(bytes, seg2_start);
        let seg2 = slice_bytes(bytes, seg2_start, seg2_end);
        if parsed.script.is_some() {
            if !is_canonical_script_bytes(seg2) {
                return Err(CoreTagParseError::NotCanonical { offset: seg2_start });
            }
            if has_seg3 {
                let seg3_start = seg2_end.saturating_add(1);
                if !is_canonical_region_bytes(slice_bytes(bytes, seg3_start, bytes.len())) {
                    return Err(CoreTagParseError::NotCanonical { offset: seg3_start });
                }
            }
        } else if !is_canonical_region_bytes(seg2) {
            return Err(CoreTagParseError::NotCanonical { offset: seg2_start });
        }
        Ok(parsed)
    }

    /// Returns the primary language subtag.
    #[must_use]
    #[inline]
    pub const fn language(self) -> Language {
        self.language
    }

    /// Returns the explicit script subtag, if present.
    #[must_use]
    #[inline]
    pub const fn script(self) -> Option<Script> {
        self.script
    }

    /// Returns the explicit region subtag, if present.
    #[must_use]
    #[inline]
    pub const fn region(self) -> Option<Region> {
        self.region
    }

    /// Replaces the primary language subtag and returns the updated value.
    #[must_use]
    #[inline]
    pub const fn with_language(mut self, language: Language) -> Self {
        self.language = language;
        self
    }

    /// Replaces the script subtag and returns the updated value.
    #[must_use]
    #[inline]
    pub const fn with_script(mut self, script: Option<Script>) -> Self {
        self.script = script;
        self
    }

    /// Replaces the region subtag and returns the updated value.
    #[must_use]
    #[inline]
    pub const fn with_region(mut self, region: Option<Region>) -> Self {
        self.region = region;
        self
    }
}

impl From<Language> for CoreTag {
    #[inline]
    fn from(language: Language) -> Self {
        Self::new(language, None, None)
    }
}

impl fmt::Display for CoreTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.language.as_str())?;
        if let Some(script) = self.script {
            f.write_str("-")?;
            f.write_str(script.as_str())?;
        }
        if let Some(region) = self.region {
            f.write_str("-")?;
            f.write_str(region.as_str())?;
        }
        Ok(())
    }
}

impl FromStr for CoreTag {
    type Err = CoreTagParseError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl TryFrom<&str> for CoreTag {
    type Error = CoreTagParseError;

    #[inline]
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl serde::Serialize for CoreTag {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // A core triplet is at most 8 + 1 + 4 + 1 + 3 = 17 bytes; serialize on the stack without allocating.
        let mut buf = crate::carrier::FixedAsciiStr::<17>::new();
        let _ = buf.try_push_str(self.language.as_str());
        if let Some(script) = self.script {
            let _ = buf.try_push_byte(b'-');
            let _ = buf.try_push_str(script.as_str());
        }
        if let Some(region) = self.region {
            let _ = buf.try_push_byte(b'-');
            let _ = buf.try_push_str(region.as_str());
        }
        serializer.serialize_str(buf.as_str())
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de> serde::Deserialize<'de> for CoreTag {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct CoreTagVisitor;

        impl serde::de::Visitor<'_> for CoreTagVisitor {
            type Value = CoreTag;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a canonical core language tag (language[-Script][-REGION])")
            }

            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                CoreTag::parse_canonical(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(CoreTagVisitor)
    }
}

const fn find_hyphen(bytes: &[u8], start: usize) -> (usize, bool) {
    let mut i = start;
    while i < bytes.len() {
        if bytes[i] == b'-' {
            return (i, true);
        }
        i = i.saturating_add(1);
    }
    (bytes.len(), false)
}

const fn slice_bytes(bytes: &[u8], start: usize, end: usize) -> &[u8] {
    let (_, rest) = bytes.split_at(start);
    let (seg, _) = rest.split_at(end.saturating_sub(start));
    seg
}

const fn slice_str(s: &str, start: usize, end: usize) -> &str {
    s.split_at(start).1.split_at(end.saturating_sub(start)).0
}
