//! Compact small-string-optimized (SSO) non-NUL ASCII string carrier [`SmallAscii`] under the `alloc` feature.
//!
//! # Memory Layout and Properties
//!
//! - Occupies exactly 24 bytes on 64-bit platforms (same size as `String`), with an inline capacity
//!   of [`SmallAscii::INLINE_CAPACITY`] (23 bytes).
//! - Lengths `<= 23` bytes (covering most common language tags such as `"zh-Hans-CN"` and
//!   `"zh-Hans-CN-u-ca-chinese"`) are stored inline on the stack with zero heap allocation.
//! - Lengths exceeding 23 bytes spill seamlessly into a compact `Box<str>`, never returning a capacity error.
//! - Every active byte is strictly in `0x01..=0x7F` (non-NUL 7-bit ASCII, thus always valid UTF-8).
//! - Implements [`HasView<View = str>`] and [`PureBorrow<str>`] for seamless cross-carrier comparison,
//!   hashing, and zero-allocation lookups via `Borrow<str>` / `Borrow<Subset<P, str>>` alongside
//!   `FixedAsciiStr<N>`, `str`, `String`, and any [`Subset`].

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::string::String;
use core::borrow::Borrow;
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::str::FromStr;

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::ty::{HasBase, IsBase, PureBorrow, PureClone, PureDrop};
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use super::error::FixedAsciiError;
use super::fixed_ascii_str::FixedAsciiStr;

/// Compact small-string-optimized (SSO) non-NUL ASCII string carrier (`<= 23` bytes inline with zero heap allocation; spills to heap when longer).
#[derive(Clone)]
pub struct SmallAscii {
    repr: Repr,
}

#[derive(Clone)]
enum Repr {
    Inline(FixedAsciiStr<23>),
    Heap(Box<str>),
}

impl SmallAscii {
    /// Maximum inline byte capacity (keeps `SmallAscii` at 24 bytes on 64-bit platforms, matching `String`).
    pub const INLINE_CAPACITY: usize = 23;

    /// Constructs an empty string (inline, zero heap allocation).
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self {
            repr: Repr::Inline(FixedAsciiStr::new()),
        }
    }

    /// Returns the active byte length.
    #[must_use]
    #[inline]
    pub fn len(&self) -> usize {
        self.as_str().len()
    }

    /// Returns `true` if the string is empty.
    #[must_use]
    #[inline]
    pub fn is_empty(&self) -> bool {
        match &self.repr {
            Repr::Inline(inline) => inline.is_empty(),
            Repr::Heap(heap) => heap.is_empty(),
        }
    }

    /// Returns `true` if the contents are currently stored inline without heap allocation.
    #[must_use]
    #[inline]
    pub const fn is_inline(&self) -> bool {
        matches!(self.repr, Repr::Inline(_))
    }

    /// Returns the active ASCII byte slice.
    #[must_use]
    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        self.as_str().as_bytes()
    }

    /// Returns the active UTF-8 string slice.
    #[must_use]
    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.repr {
            Repr::Inline(inline) => inline.as_str(),
            Repr::Heap(heap) => heap,
        }
    }

    /// Consumes this carrier and converts it into a `String`.
    #[must_use]
    #[inline]
    pub fn into_string(self) -> String {
        match self.repr {
            Repr::Inline(inline) => String::from(inline.as_str()),
            Repr::Heap(heap) => String::from(heap),
        }
    }

    /// Checked construction of [`SmallAscii`] from a string slice (inline if `<= 23` bytes, heap-allocated otherwise).
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if the input contains a NUL byte or a non-ASCII byte (never returns a capacity error).
    pub fn try_from_str(s: &str) -> Result<Self, FixedAsciiError> {
        Self::try_from_bytes(s.as_bytes())
    }

    /// Checked construction of [`SmallAscii`] from a byte slice (inline if `<= 23` bytes, heap-allocated otherwise).
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if the input contains a NUL byte or a non-ASCII byte (never returns a capacity error).
    pub fn try_from_bytes(bytes: &[u8]) -> Result<Self, FixedAsciiError> {
        if bytes.len() <= Self::INLINE_CAPACITY {
            let inline = FixedAsciiStr::<23>::try_from_bytes(bytes)?;
            return Ok(Self {
                repr: Repr::Inline(inline),
            });
        }
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0 {
                return Err(FixedAsciiError::ContainsNul { offset: i });
            }
            if !b.is_ascii() {
                return Err(FixedAsciiError::NonAscii { offset: i, byte: b });
            }
            i = i.saturating_add(1);
        }
        // SAFETY: The loop above verified every byte is 7-bit ASCII (`0x01..=0x7F`), which is always valid UTF-8.
        let s = unsafe { core::str::from_utf8_unchecked(bytes) };
        Ok(Self {
            repr: Repr::Heap(Box::from(s)),
        })
    }

    /// Internal constructor from an already-validated fixed inline buffer (zero heap allocation).
    #[must_use]
    #[inline]
    pub(crate) const fn from_inline(inline: FixedAsciiStr<23>) -> Self {
        Self {
            repr: Repr::Inline(inline),
        }
    }

    /// Internal constructor from an already-validated heap `String` (stores inline when `<= 23` bytes to maintain a unique representation).
    #[must_use]
    #[inline]
    pub(crate) fn from_validated_string(s: String) -> Self {
        debug_assert!(
            s.bytes().all(|b| b != 0 && b.is_ascii()),
            "SmallAscii::from_validated_string requires non-NUL 7-bit ASCII bytes"
        );
        if let Ok(inline) = FixedAsciiStr::<23>::try_from_str(&s) {
            Self {
                repr: Repr::Inline(inline),
            }
        } else {
            debug_assert!(
                s.len() > Self::INLINE_CAPACITY,
                "SmallAscii heap representation must strictly exceed INLINE_CAPACITY"
            );
            Self {
                repr: Repr::Heap(s.into_boxed_str()),
            }
        }
    }
}

impl Default for SmallAscii {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl AsRef<str> for SmallAscii {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<[u8]> for SmallAscii {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl Borrow<str> for SmallAscii {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl PartialEq for SmallAscii {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.as_str() == other.as_str()
    }
}

impl Eq for SmallAscii {}

impl<const N: usize> PartialEq<FixedAsciiStr<N>> for SmallAscii {
    #[inline]
    fn eq(&self, other: &FixedAsciiStr<N>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> PartialEq<SmallAscii> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &SmallAscii) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<str> for SmallAscii {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for SmallAscii {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl PartialEq<SmallAscii> for str {
    #[inline]
    fn eq(&self, other: &SmallAscii) -> bool {
        self == other.as_str()
    }
}

impl PartialEq<SmallAscii> for &str {
    #[inline]
    fn eq(&self, other: &SmallAscii) -> bool {
        *self == other.as_str()
    }
}

impl PartialEq<String> for SmallAscii {
    #[inline]
    fn eq(&self, other: &String) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<SmallAscii> for String {
    #[inline]
    fn eq(&self, other: &SmallAscii) -> bool {
        self.as_str() == other.as_str()
    }
}

impl PartialEq<Box<str>> for SmallAscii {
    #[inline]
    fn eq(&self, other: &Box<str>) -> bool {
        self.as_str() == other.as_ref()
    }
}

impl PartialEq<Cow<'_, str>> for SmallAscii {
    #[inline]
    fn eq(&self, other: &Cow<'_, str>) -> bool {
        self.as_str() == other.as_ref()
    }
}

impl<P, R> PartialEq<Subset<P, R>> for SmallAscii
where
    R: ?Sized + HasView,
    R::View: HasBase<Base = str>,
    P: PredOnView<R>,
{
    #[inline]
    fn eq(&self, other: &Subset<P, R>) -> bool {
        self.as_str() == other.view().as_base()
    }
}

impl PartialOrd for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SmallAscii {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl<const N: usize> PartialOrd<FixedAsciiStr<N>> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &FixedAsciiStr<N>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl<const N: usize> PartialOrd<SmallAscii> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &SmallAscii) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl PartialOrd<str> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &str) -> Option<Ordering> {
        Some(self.as_str().cmp(other))
    }
}

impl PartialOrd<&str> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &&str) -> Option<Ordering> {
        Some(self.as_str().cmp(*other))
    }
}

impl PartialOrd<String> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &String) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl PartialOrd<Box<str>> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &Box<str>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_ref()))
    }
}

impl PartialOrd<Cow<'_, str>> for SmallAscii {
    #[inline]
    fn partial_cmp(&self, other: &Cow<'_, str>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_ref()))
    }
}

impl<P, R> PartialOrd<Subset<P, R>> for SmallAscii
where
    R: ?Sized + HasView,
    R::View: HasBase<Base = str>,
    P: PredOnView<R>,
{
    #[inline]
    fn partial_cmp(&self, other: &Subset<P, R>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.view().as_base()))
    }
}

impl Hash for SmallAscii {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.as_str().hash(state);
    }
}

impl fmt::Display for SmallAscii {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Debug for SmallAscii {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<const N: usize> From<FixedAsciiStr<N>> for SmallAscii {
    #[inline]
    fn from(value: FixedAsciiStr<N>) -> Self {
        if let Ok(inline) = value.try_resize::<23>() {
            Self {
                repr: Repr::Inline(inline),
            }
        } else {
            Self {
                repr: Repr::Heap(Box::from(value.as_str())),
            }
        }
    }
}

impl From<SmallAscii> for String {
    #[inline]
    fn from(value: SmallAscii) -> Self {
        value.into_string()
    }
}

impl TryFrom<&str> for SmallAscii {
    type Error = FixedAsciiError;

    #[inline]
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from_str(value)
    }
}

impl TryFrom<String> for SmallAscii {
    type Error = FixedAsciiError;

    #[inline]
    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.len() <= Self::INLINE_CAPACITY {
            let inline = FixedAsciiStr::<23>::try_from_str(&value)?;
            return Ok(Self {
                repr: Repr::Inline(inline),
            });
        }
        let bytes = value.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 0 {
                return Err(FixedAsciiError::ContainsNul { offset: i });
            }
            if !b.is_ascii() {
                return Err(FixedAsciiError::NonAscii { offset: i, byte: b });
            }
            i = i.saturating_add(1);
        }
        Ok(Self {
            repr: Repr::Heap(value.into_boxed_str()),
        })
    }
}

impl FromStr for SmallAscii {
    type Err = FixedAsciiError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from_str(s)
    }
}

// ============================================================================
// `fy-refine` purity and view contract implementations
// ============================================================================

impl IsBase for SmallAscii {}

// SAFETY: `SmallAscii` has no interior mutability, and `as_str()` always terminates
// deterministically and projects to the idempotent pure view `str`.
unsafe impl HasView for SmallAscii {
    type View = str;

    #[inline]
    fn view(&self) -> &str {
        self.as_str()
    }
}

// SAFETY: `SmallAscii` holds only `FixedAsciiStr<23>` or `Box<str>`; dropping only frees owned heap memory, has no observable side effects, and always terminates.
unsafe impl PureDrop for SmallAscii {}

// SAFETY: `SmallAscii::clone` performs a bitwise copy when inline and a byte-for-byte copy when heap-allocated, with no external side effects and identical `view()` after cloning.
unsafe impl PureClone for SmallAscii {}

// SAFETY: `Borrow<str>` returns `self.as_str()` directly, and `Eq` / `Ord` / `Hash` are strictly congruent with `str`.
unsafe impl PureBorrow<str> for SmallAscii {}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl serde::Serialize for SmallAscii {
    #[inline]
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de> serde::Deserialize<'de> for SmallAscii {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct SmallAsciiVisitor;

        impl serde::de::Visitor<'_> for SmallAsciiVisitor {
            type Value = SmallAscii;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("an ASCII string without NUL bytes")
            }

            #[inline]
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                SmallAscii::try_from_str(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: serde::de::Error>(self, v: String) -> Result<Self::Value, E> {
                SmallAscii::try_from(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(SmallAsciiVisitor)
    }
}
