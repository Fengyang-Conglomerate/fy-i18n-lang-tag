//! Strictly `N`-byte, 1-byte-aligned `no_std` stack-allocated fixed-capacity non-NUL ASCII string carrier [`FixedAsciiStr`].
//!
//! # Memory Layout and Invariants
//!
//! - Stores only `buf: [u8; N]` with no extra length field, so `size_of::<FixedAsciiStr<N>>() == N`
//!   and `align_of::<FixedAsciiStr<N>>() == 1`.
//! - Every active byte is strictly in `0x01..=0x7F` (non-NUL 7-bit ASCII, thus always valid UTF-8).
//! - All unused trailing bytes are zero-padded (`0x00`), so the index of the first `0x00` (or `N` if none)
//!   equals the string length, and lexicographical comparison of the fixed byte array is mathematically
//!   identical to UTF-8 string comparison.
//! - Implements [`HasView<View = str>`], serving as a zero-allocation `Copy` carrier for
//!   [`fy_refine::subset::Subset`] with seamless cross-carrier comparison and hashing against
//!   `str`, `String`, `Box<str>`, `Arc<str>`, `Rc<str>`, and `Cow<'_, str>`.

use core::borrow::Borrow;
use core::cmp::Ordering;
use core::fmt;
use core::hash::{Hash, Hasher};
use core::str::FromStr;

use fy_refine::pure::pred::PredOnView;
use fy_refine::pure::ty::{HasBase, IsBase, PureBorrow, PureClone, PureDrop};
use fy_refine::pure::view::HasView;
use fy_refine::subset::Subset;

use super::error::{CapacityError, FixedAsciiError};

/// Strictly `N`-byte `no_std` stack-allocated fixed-capacity non-NUL ASCII string carrier.
///
/// Unused trailing slots are zero-filled (`0x00`). Embedded `0x00` and non-ASCII bytes are forbidden,
/// and there is no 255-byte capacity limit.
#[repr(transparent)]
#[derive(Clone, Copy)]
pub struct FixedAsciiStr<const N: usize> {
    buf: [u8; N],
}

impl<const N: usize> FixedAsciiStr<N> {
    /// Constructs an empty string (all bytes initialized to `0x00`).
    #[must_use]
    #[inline]
    pub const fn new() -> Self {
        Self { buf: [0; N] }
    }

    /// Returns the maximum byte capacity `N` of this carrier.
    #[must_use]
    #[inline]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Computes the active byte length by locating the first `0x00` sentinel (`O(actual_len)`).
    #[must_use]
    #[inline]
    pub const fn len(&self) -> usize {
        let mut i = 0;
        while i < N {
            if self.buf[i] == 0 {
                return i;
            }
            i = i.saturating_add(1);
        }
        N
    }

    /// Returns `true` if the string is empty.
    #[must_use]
    #[inline]
    pub const fn is_empty(&self) -> bool {
        N == 0 || self.buf[0] == 0
    }

    /// Returns the remaining appendable byte capacity.
    #[must_use]
    #[inline]
    pub const fn remaining(&self) -> usize {
        N.saturating_sub(self.len())
    }

    /// Returns the active ASCII byte slice.
    #[must_use]
    #[inline]
    pub const fn as_bytes(&self) -> &[u8] {
        self.buf.split_at(self.len()).0
    }

    /// Returns the active UTF-8 string slice.
    #[must_use]
    #[inline]
    pub const fn as_str(&self) -> &str {
        let bytes = self.as_bytes();
        // SAFETY: All public constructors and mutators enforce that every active byte is in
        // `0x01..=0x7F`; a 7-bit ASCII byte sequence is always valid UTF-8.
        unsafe { core::str::from_utf8_unchecked(bytes) }
    }

    /// Returns the underlying fixed `N`-byte array (unused trailing slots are guaranteed to be `0x00`).
    #[must_use]
    #[inline]
    pub const fn into_raw_array(self) -> [u8; N] {
        self.buf
    }

    /// Checked construction from a string slice.
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if the input exceeds `N` bytes, contains a NUL byte,
    /// or contains a non-ASCII byte.
    #[inline]
    pub const fn try_from_str(s: &str) -> Result<Self, FixedAsciiError> {
        Self::try_from_bytes(s.as_bytes())
    }

    /// Checked construction from a byte slice.
    ///
    /// Validates all bytes as non-NUL ASCII before checking capacity so character validity errors
    /// take precedence over capacity errors.
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if the input contains a NUL byte, a non-ASCII byte,
    /// or exceeds `N` bytes.
    pub const fn try_from_bytes(bytes: &[u8]) -> Result<Self, FixedAsciiError> {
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
        if bytes.len() > N {
            return Err(FixedAsciiError::Capacity(CapacityError::new(
                bytes.len(),
                N,
            )));
        }
        let mut buf = [0u8; N];
        let mut j = 0;
        while j < bytes.len() {
            buf[j] = bytes[j];
            j = j.saturating_add(1);
        }
        Ok(Self { buf })
    }

    /// Clears all contents (zeroes every slot).
    #[inline]
    pub const fn clear(&mut self) {
        self.buf = [0; N];
    }

    /// Appends a single non-NUL ASCII byte; leaves the contents unchanged on failure.
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if `byte == 0`, `!byte.is_ascii()`, or capacity is exceeded.
    pub const fn try_push_byte(&mut self, byte: u8) -> Result<(), FixedAsciiError> {
        if byte == 0 {
            return Err(FixedAsciiError::ContainsNul { offset: 0 });
        }
        if !byte.is_ascii() {
            return Err(FixedAsciiError::NonAscii { offset: 0, byte });
        }
        let len = self.len();
        if len >= N {
            return Err(FixedAsciiError::Capacity(CapacityError::new(
                len.saturating_add(1),
                N,
            )));
        }
        self.buf[len] = byte;
        Ok(())
    }

    /// Appends a non-NUL ASCII string slice atomically (leaves contents unchanged on failure).
    ///
    /// # Errors
    ///
    /// Returns the corresponding [`FixedAsciiError`] if `s` contains a NUL byte, a non-ASCII byte,
    /// or appending would exceed `N` bytes. `ContainsNul.offset` and `NonAscii.offset` are relative
    /// to the appended slice `s`.
    pub const fn try_push_str(&mut self, s: &str) -> Result<(), FixedAsciiError> {
        let bytes = s.as_bytes();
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
        let cur_len = self.len();
        let required = cur_len.saturating_add(bytes.len());
        if required > N {
            return Err(FixedAsciiError::Capacity(CapacityError::new(required, N)));
        }
        let mut j = 0;
        while j < bytes.len() {
            self.buf[cur_len.saturating_add(j)] = bytes[j];
            j = j.saturating_add(1);
        }
        Ok(())
    }

    /// Infallibly widens (or preserves) capacity; enforces `M >= N` via a compile-time assertion at monomorphization.
    #[must_use]
    pub const fn widen<const M: usize>(self) -> FixedAsciiStr<M> {
        const {
            assert!(M >= N, "target capacity M must be >= source capacity N");
        }
        let mut out = [0u8; M];
        let mut i = 0;
        while i < N {
            out[i] = self.buf[i];
            i = i.saturating_add(1);
        }
        FixedAsciiStr { buf: out }
    }

    /// Checked conversion to any target capacity `M` based on the current active length (supports narrowing, keeping, or widening).
    ///
    /// # Errors
    ///
    /// Returns [`CapacityError`] without truncation if the current active byte length exceeds `M`.
    pub const fn try_resize<const M: usize>(self) -> Result<FixedAsciiStr<M>, CapacityError> {
        let len = self.len();
        if len > M {
            return Err(CapacityError::new(len, M));
        }
        let mut out = [0u8; M];
        let mut i = 0;
        while i < len {
            out[i] = self.buf[i];
            i = i.saturating_add(1);
        }
        Ok(FixedAsciiStr { buf: out })
    }

    /// Internal fast-path constructor from a buffer already validated as non-NUL ASCII with trailing zero padding (avoids redundant checks).
    ///
    /// # Safety
    ///
    /// The caller must guarantee that all active bytes in `buf` are non-NUL 7-bit ASCII (`0x01..=0x7F`)
    /// and that every byte after the first `0x00` is also `0x00`.
    #[must_use]
    #[inline]
    pub(crate) const unsafe fn from_validated_array(buf: [u8; N]) -> Self {
        Self { buf }
    }
}

impl<const N: usize> Default for FixedAsciiStr<N> {
    #[inline]
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> AsRef<str> for FixedAsciiStr<N> {
    #[inline]
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize> AsRef<[u8]> for FixedAsciiStr<N> {
    #[inline]
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl<const N: usize> Borrow<str> for FixedAsciiStr<N> {
    #[inline]
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

impl<const N: usize, const M: usize> PartialEq<FixedAsciiStr<M>> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &FixedAsciiStr<M>) -> bool {
        self.as_str() == other.as_str()
    }
}

impl<const N: usize> PartialEq<str> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl<const N: usize> PartialEq<&str> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl<const N: usize> PartialEq<FixedAsciiStr<N>> for str {
    #[inline]
    fn eq(&self, other: &FixedAsciiStr<N>) -> bool {
        self == other.as_str()
    }
}

impl<const N: usize> PartialEq<FixedAsciiStr<N>> for &str {
    #[inline]
    fn eq(&self, other: &FixedAsciiStr<N>) -> bool {
        *self == other.as_str()
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialEq<alloc::string::String> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &alloc::string::String) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialEq<FixedAsciiStr<N>> for alloc::string::String {
    #[inline]
    fn eq(&self, other: &FixedAsciiStr<N>) -> bool {
        self.as_str() == other.as_str()
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialEq<alloc::boxed::Box<str>> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &alloc::boxed::Box<str>) -> bool {
        self.as_str() == other.as_ref()
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialEq<alloc::borrow::Cow<'_, str>> for FixedAsciiStr<N> {
    #[inline]
    fn eq(&self, other: &alloc::borrow::Cow<'_, str>) -> bool {
        self.as_str() == other.as_ref()
    }
}

impl<const N: usize, P, R> PartialEq<Subset<P, R>> for FixedAsciiStr<N>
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

impl<const N: usize> Eq for FixedAsciiStr<N> {}

impl<const N: usize, const M: usize> PartialOrd<FixedAsciiStr<M>> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &FixedAsciiStr<M>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

impl<const N: usize> PartialOrd<str> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &str) -> Option<Ordering> {
        Some(self.as_str().cmp(other))
    }
}

impl<const N: usize> PartialOrd<&str> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &&str) -> Option<Ordering> {
        Some(self.as_str().cmp(*other))
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialOrd<alloc::string::String> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &alloc::string::String) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_str()))
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialOrd<alloc::boxed::Box<str>> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &alloc::boxed::Box<str>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_ref()))
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> PartialOrd<alloc::borrow::Cow<'_, str>> for FixedAsciiStr<N> {
    #[inline]
    fn partial_cmp(&self, other: &alloc::borrow::Cow<'_, str>) -> Option<Ordering> {
        Some(self.as_str().cmp(other.as_ref()))
    }
}

impl<const N: usize, P, R> PartialOrd<Subset<P, R>> for FixedAsciiStr<N>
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

impl<const N: usize> Ord for FixedAsciiStr<N> {
    #[inline]
    fn cmp(&self, other: &Self) -> Ordering {
        // All active bytes are `>= 1` and trailing bytes are `0`, so fixed array comparison is strictly equivalent to `self.as_str().cmp(other.as_str())`.
        self.buf.cmp(&other.buf)
    }
}

impl<const N: usize> Hash for FixedAsciiStr<N> {
    #[inline]
    fn hash<H: Hasher>(&self, state: &mut H) {
        // Maintains byte-for-byte hash equivalence with `Borrow<str>` and `HasView<View = str>`.
        self.as_str().hash(state);
    }
}

impl<const N: usize> fmt::Display for FixedAsciiStr<N> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl<const N: usize> fmt::Debug for FixedAsciiStr<N> {
    #[inline]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl<const N: usize> TryFrom<&str> for FixedAsciiStr<N> {
    type Error = FixedAsciiError;

    #[inline]
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::try_from_str(value)
    }
}

impl<const N: usize> FromStr for FixedAsciiStr<N> {
    type Err = FixedAsciiError;

    #[inline]
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from_str(s)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> From<FixedAsciiStr<N>> for alloc::string::String {
    #[inline]
    fn from(value: FixedAsciiStr<N>) -> Self {
        Self::from(value.as_str())
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
impl<const N: usize> TryFrom<alloc::string::String> for FixedAsciiStr<N> {
    type Error = FixedAsciiError;

    #[inline]
    fn try_from(value: alloc::string::String) -> Result<Self, Self::Error> {
        Self::try_from_str(&value)
    }
}

// ============================================================================
// `fy-refine` purity and view contract implementations
// ============================================================================

impl<const N: usize> IsBase for FixedAsciiStr<N> {}

// SAFETY: `FixedAsciiStr<N>` has no interior mutability, and `as_str()` always terminates
// deterministically while erasing the fixed capacity `N` into an idempotent pure view `str`.
unsafe impl<const N: usize> HasView for FixedAsciiStr<N> {
    type View = str;

    #[inline]
    fn view(&self) -> &str {
        self.as_str()
    }
}

// SAFETY: `FixedAsciiStr<N>` contains only `[u8; N]` with no custom `Drop`; dropping is side-effect-free and always terminates.
unsafe impl<const N: usize> PureDrop for FixedAsciiStr<N> {}

// SAFETY: `FixedAsciiStr<N>` is bitwise `Copy` with no side effects, and cloning preserves `view()` identically.
unsafe impl<const N: usize> PureClone for FixedAsciiStr<N> {}

// SAFETY: `Borrow<str>` returns `self.as_str()` directly, and `Eq` / `Ord` / `Hash` are strictly congruent with `str`.
unsafe impl<const N: usize> PureBorrow<str> for FixedAsciiStr<N> {}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<const N: usize> serde::Serialize for FixedAsciiStr<N> {
    #[inline]
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

#[cfg(feature = "serde")]
#[cfg_attr(docsrs, doc(cfg(feature = "serde")))]
impl<'de, const N: usize> serde::Deserialize<'de> for FixedAsciiStr<N> {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct FixedAsciiVisitor<const N: usize>;

        impl<const N: usize> serde::de::Visitor<'_> for FixedAsciiVisitor<N> {
            type Value = FixedAsciiStr<N>;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    formatter,
                    "an ASCII string without NUL bytes of length <= {N}"
                )
            }

            #[inline]
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Self::Value, E> {
                FixedAsciiStr::try_from_str(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(FixedAsciiVisitor::<N>)
    }
}
