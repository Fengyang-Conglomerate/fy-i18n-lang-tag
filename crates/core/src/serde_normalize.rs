//! Optional lenient normalizing `serde` deserialization adapters (coexisting with [`fy_refine`]'s strict canonical `serde` support).
//!
//! By default, [`fy_refine::subset::Subset`]'s `Deserialize` strictly rejects non-canonical input (such as `"zh-hans-cn"`).
//! When an API boundary needs automatic canonicalization during deserialization (e.g. `"ZH-hans-cn"` -> `"zh-Hans-CN"`),
//! annotate the field with `#[serde(with = "fy_i18n_lang_tag_core::serde_normalize::language_tag_fixed")]`
//! (or `fy_i18n_lang_tag::serde_normalize::language_tag_fixed` when using the facade crate).
//!
//! When the `alloc` feature is enabled, all `*_fixed` adapters automatically switch to the `O(n + k log k)` workspace
//! normalization path (using a small stack workspace for typical inputs and growing dynamically for adversarial inputs
//! with many repeated items, preventing quadratic degradation).

use core::fmt;

use serde::de::{self, Deserializer, Visitor};
use serde::{Serialize, Serializer};

use crate::carrier::FixedAsciiStr;
#[cfg(not(feature = "alloc"))]
use crate::normalize::{
    parse_extension_list_fixed, parse_language_id_fixed, parse_language_tag_fixed,
    parse_tag_tail_fixed, parse_transform_extension_fixed, parse_unicode_extension_fixed,
};
#[cfg(feature = "alloc")]
use crate::normalize::{
    parse_extension_list_fixed_serde, parse_language_id_fixed_serde,
    parse_language_tag_fixed_serde, parse_tag_tail_fixed_serde,
    parse_transform_extension_fixed_serde, parse_unicode_extension_fixed_serde,
};
use crate::tag::{
    ExtensionList, LanguageId, LanguageTag, TagTail, TransformExtension, UnicodeExtension,
};

macro_rules! define_fixed_serde_module {
    ($mod_name:ident, $Ty:ident, $parse_no_alloc:ident, $parse_alloc:ident, $expecting:literal) => {
        #[doc = concat!("Lenient normalizing `serde(with)` adapter module for `", stringify!($Ty), "<FixedAsciiStr<N>>`.")]
        pub mod $mod_name {
            use super::*;

            /// Transparently serializes the canonical value as a string.
            ///
            /// # Errors
            ///
            /// Propagates errors from the underlying [`Serializer`].
            #[inline]
            pub fn serialize<const N: usize, S: Serializer>(
                value: &$Ty<FixedAsciiStr<N>>,
                serializer: S,
            ) -> Result<S::Ok, S::Error> {
                value.serialize(serializer)
            }

            /// Deserializes any well-formed string regardless of casing or subtag order and normalizes it into `FixedAsciiStr<N>`.
            ///
            /// # Errors
            ///
            /// Returns a deserialization error if the input syntax is invalid or the normalized result exceeds capacity `N`.
            pub fn deserialize<'de, const N: usize, D: Deserializer<'de>>(
                deserializer: D,
            ) -> Result<$Ty<FixedAsciiStr<N>>, D::Error> {
                struct NormVisitor<const N: usize>;

                impl<const N: usize> Visitor<'_> for NormVisitor<N> {
                    type Value = $Ty<FixedAsciiStr<N>>;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        write!(
                            f,
                            concat!($expecting, " fitting in {} bytes after canonicalization"),
                            N
                        )
                    }

                    #[inline]
                    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                        #[cfg(feature = "alloc")]
                        {
                            $parse_alloc::<N>(v).map_err(E::custom)
                        }
                        #[cfg(not(feature = "alloc"))]
                        {
                            $parse_no_alloc::<N>(v).map_err(E::custom)
                        }
                    }
                }

                deserializer.deserialize_str(NormVisitor::<N>)
            }
        }
    };
}

define_fixed_serde_module!(
    language_tag_fixed,
    LanguageTag,
    parse_language_tag_fixed,
    parse_language_tag_fixed_serde,
    "a modern Unicode language tag"
);
define_fixed_serde_module!(
    language_id_fixed,
    LanguageId,
    parse_language_id_fixed,
    parse_language_id_fixed_serde,
    "a modern Unicode language identifier"
);
define_fixed_serde_module!(
    tag_tail_fixed,
    TagTail,
    parse_tag_tail_fixed,
    parse_tag_tail_fixed_serde,
    "a modern Unicode language tag tail"
);
define_fixed_serde_module!(
    extension_list_fixed,
    ExtensionList,
    parse_extension_list_fixed,
    parse_extension_list_fixed_serde,
    "a modern Unicode extension list"
);
define_fixed_serde_module!(
    unicode_extension_fixed,
    UnicodeExtension,
    parse_unicode_extension_fixed,
    parse_unicode_extension_fixed_serde,
    "a Unicode (-u-) extension"
);
define_fixed_serde_module!(
    transform_extension_fixed,
    TransformExtension,
    parse_transform_extension_fixed,
    parse_transform_extension_fixed_serde,
    "a Transform (-t-) extension"
);

/// Lenient case-normalizing `serde(with)` adapter module for [`crate::subtag::CoreTag`].
pub mod core_tag {
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::subtag::CoreTag;

    /// Transparently serializes a canonical [`CoreTag`] as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(value: &CoreTag, serializer: S) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes any well-formed casing of a core triplet and normalizes it into a [`CoreTag`].
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not match `language[-script][-region]`.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<CoreTag, D::Error> {
        struct CoreTagVisitor;

        impl Visitor<'_> for CoreTagVisitor {
            type Value = CoreTag;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a Unicode core language tag (language[-script][-region])")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                CoreTag::parse(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(CoreTagVisitor)
    }
}

/// Lenient normalizing `serde(with)` adapter module for `BasicLanguageRange<FixedAsciiStr<N>>`.
pub mod basic_language_range_fixed {
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::carrier::FixedAsciiStr;
    use crate::range::{BasicLanguageRange, parse_basic_language_range_fixed};

    /// Transparently serializes a canonical basic language range as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<const N: usize, S: Serializer>(
        value: &BasicLanguageRange<FixedAsciiStr<N>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes an RFC 4647 basic language range in any casing and lowercases it into `FixedAsciiStr<N>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input is invalid or exceeds capacity `N`.
    pub fn deserialize<'de, const N: usize, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BasicLanguageRange<FixedAsciiStr<N>>, D::Error> {
        struct RangeVisitor<const N: usize>;

        impl<const N: usize> Visitor<'_> for RangeVisitor<N> {
            type Value = BasicLanguageRange<FixedAsciiStr<N>>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "an RFC 4647 basic language range fitting in {N} bytes")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_basic_language_range_fixed::<N>(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(RangeVisitor::<N>)
    }
}

/// Lenient normalizing `serde(with)` adapter module for `ExtendedLanguageRange<FixedAsciiStr<N>>`.
pub mod extended_language_range_fixed {
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::carrier::FixedAsciiStr;
    use crate::range::{ExtendedLanguageRange, parse_extended_language_range_fixed};

    /// Transparently serializes a canonical extended language range as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<const N: usize, S: Serializer>(
        value: &ExtendedLanguageRange<FixedAsciiStr<N>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes an RFC 4647 extended language range in any casing and lowercases it into `FixedAsciiStr<N>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input is invalid or exceeds capacity `N`.
    pub fn deserialize<'de, const N: usize, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ExtendedLanguageRange<FixedAsciiStr<N>>, D::Error> {
        struct RangeVisitor<const N: usize>;

        impl<const N: usize> Visitor<'_> for RangeVisitor<N> {
            type Value = ExtendedLanguageRange<FixedAsciiStr<N>>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    f,
                    "an RFC 4647 extended language range fitting in {N} bytes"
                )
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_extended_language_range_fixed::<N>(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(RangeVisitor::<N>)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `LanguageTag<String>`.
pub mod language_tag_string {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_tag_string;
    use crate::parse::scanner::is_canonical_language_tag_bytes;
    use crate::tag::LanguageTag;

    /// Transparently serializes a canonical tag as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageTag<String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes any well-formed language tag string and normalizes it into `LanguageTag<String>` (reusing already-canonical owned strings with zero extra allocation).
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageTag<String>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = LanguageTag<String>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language tag")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_tag_string(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_tag_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_tag_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(v) });
                }
                parse_language_tag_string(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_string(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `LanguageId<String>`.
pub mod language_id_string {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_id_string;
    use crate::parse::scanner::is_canonical_language_id_bytes;
    use crate::tag::LanguageId;

    /// Transparently serializes a canonical language identifier as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageId<String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes any well-formed language identifier string and normalizes it into `LanguageId<String>` (reusing already-canonical owned strings with zero extra allocation).
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 language identifier syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageId<String>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = LanguageId<String>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language identifier")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_id_string(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_id_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_id_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(v) });
                }
                parse_language_id_string(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_string(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Zero-copy-first normalizing `serde(with)` adapter module for `LanguageTag<Cow<'de, str>>`.
///
/// Returns `Cow::Borrowed` without allocating when the input is already canonical and borrowable,
/// and reuses already-canonical owned strings without a second allocation.
pub mod language_tag_cow {
    use alloc::borrow::Cow;
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::{parse_language_tag_cow, parse_language_tag_string};
    use crate::parse::scanner::is_canonical_language_tag_bytes;
    use crate::tag::LanguageTag;

    /// Transparently serializes a canonical tag as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageTag<Cow<'_, str>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into `LanguageTag<Cow<'de, str>>` (zero-copy when borrowed input is already canonical).
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageTag<Cow<'de, str>>, D::Error> {
        struct NormVisitor;

        impl<'de> Visitor<'de> for NormVisitor {
            type Value = LanguageTag<Cow<'de, str>>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language tag")
            }

            #[inline]
            fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
                parse_language_tag_cow(v).map_err(E::custom)
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                let owned = parse_language_tag_string(v)
                    .map_err(E::custom)?
                    .into_inner();
                // SAFETY: `owned` comes from `parse_language_tag_string`, which strictly satisfies `IsCanonicalLanguageTag`.
                Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_tag_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_tag_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(v)) });
                }
                let owned = parse_language_tag_string(&v)
                    .map_err(E::custom)?
                    .into_inner();
                // SAFETY: `owned` comes from `parse_language_tag_string`, which strictly satisfies `IsCanonicalLanguageTag`.
                Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `LanguageTag<SmallAscii>`
/// (inline stack storage with zero heap allocation up to `<= 23` bytes, spilling automatically for longer inputs, and taking ownership of already-canonical owned strings without an extra copy).
pub mod language_tag_small {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::carrier::SmallAscii;
    use crate::normalize::parse_language_tag_small;
    use crate::parse::scanner::is_canonical_language_tag_bytes;
    use crate::tag::LanguageTag;

    /// Transparently serializes a canonical language tag as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageTag<SmallAscii>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes any well-formed language tag string and normalizes it into `LanguageTag<SmallAscii>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageTag<SmallAscii>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = LanguageTag<SmallAscii>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language tag")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_tag_small(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_tag_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_tag_bytes`, containing only non-NUL 7-bit ASCII in strict canonical form.
                    return Ok(unsafe {
                        Subset::from_val_unchecked(SmallAscii::from_validated_string(v))
                    });
                }
                parse_language_tag_small(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `LanguageId<SmallAscii>`.
pub mod language_id_small {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::carrier::SmallAscii;
    use crate::normalize::parse_language_id_small;
    use crate::parse::scanner::is_canonical_language_id_bytes;
    use crate::tag::LanguageId;

    /// Transparently serializes a canonical language identifier as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageId<SmallAscii>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes any well-formed language identifier string and normalizes it into `LanguageId<SmallAscii>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 language identifier syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageId<SmallAscii>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = LanguageId<SmallAscii>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language identifier")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_id_small(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_id_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_id_bytes`, containing only non-NUL 7-bit ASCII in strict canonical form.
                    return Ok(unsafe {
                        Subset::from_val_unchecked(SmallAscii::from_validated_string(v))
                    });
                }
                parse_language_id_small(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Zero-copy-first normalizing `serde(with)` adapter module for `LanguageId<Cow<'de, str>>`.
pub mod language_id_cow {
    use alloc::borrow::Cow;
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::{parse_language_id_cow, parse_language_id_string};
    use crate::parse::scanner::is_canonical_language_id_bytes;
    use crate::tag::LanguageId;

    /// Transparently serializes a canonical language identifier as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageId<Cow<'_, str>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into `LanguageId<Cow<'de, str>>` (zero-copy when borrowed input is already canonical).
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 language identifier syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<LanguageId<Cow<'de, str>>, D::Error> {
        struct NormVisitor;

        impl<'de> Visitor<'de> for NormVisitor {
            type Value = LanguageId<Cow<'de, str>>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language identifier")
            }

            #[inline]
            fn visit_borrowed_str<E: de::Error>(self, v: &'de str) -> Result<Self::Value, E> {
                parse_language_id_cow(v).map_err(E::custom)
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                let owned = parse_language_id_string(v).map_err(E::custom)?.into_inner();
                // SAFETY: `owned` comes from `parse_language_id_string`, which strictly satisfies `IsCanonicalLanguageId`.
                Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_language_id_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_language_id_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(v)) });
                }
                let owned = parse_language_id_string(&v)
                    .map_err(E::custom)?
                    .into_inner();
                // SAFETY: `owned` comes from `parse_language_id_string`, which strictly satisfies `IsCanonicalLanguageId`.
                Ok(unsafe { Subset::from_val_unchecked(Cow::Owned(owned)) })
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `Box<LanguageIdStr>`.
pub mod language_id_box {
    use alloc::boxed::Box;
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_id_box;
    use crate::tag::LanguageIdStr;

    /// Transparently serializes a boxed canonical language identifier slice as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageIdStr,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into a compact heap slice `Box<LanguageIdStr>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 language identifier syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Box<LanguageIdStr>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = Box<LanguageIdStr>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language identifier")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_id_box(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `Arc<LanguageIdStr>`.
pub mod language_id_arc {
    use alloc::sync::Arc;
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_id_arc;
    use crate::tag::LanguageIdStr;

    /// Transparently serializes a shared canonical language identifier slice as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageIdStr,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into a shared heap slice `Arc<LanguageIdStr>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 language identifier syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<LanguageIdStr>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = Arc<LanguageIdStr>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language identifier")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_id_arc(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `Box<LanguageTagStr>`.
pub mod language_tag_box {
    use alloc::boxed::Box;
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_tag_box;
    use crate::tag::LanguageTagStr;

    /// Transparently serializes a boxed canonical tag slice as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageTagStr,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into a compact heap slice `Box<LanguageTagStr>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Box<LanguageTagStr>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = Box<LanguageTagStr>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language tag")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_tag_box(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `Arc<LanguageTagStr>`.
pub mod language_tag_arc {
    use alloc::sync::Arc;
    use core::fmt;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::normalize::parse_language_tag_arc;
    use crate::tag::LanguageTagStr;

    /// Transparently serializes a shared canonical tag slice as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &LanguageTagStr,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes and normalizes into a shared heap slice `Arc<LanguageTagStr>`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to modern UTS #35 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<LanguageTagStr>, D::Error> {
        struct NormVisitor;

        impl Visitor<'_> for NormVisitor {
            type Value = Arc<LanguageTagStr>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a modern Unicode language tag")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_language_tag_arc(v).map_err(E::custom)
            }
        }

        deserializer.deserialize_str(NormVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `BasicLanguageRange<String>`.
pub mod basic_language_range_string {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::range::parse::is_canonical_basic_language_range_bytes;
    use crate::range::{BasicLanguageRange, parse_basic_language_range_string};

    /// Transparently serializes a canonical basic language range as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &BasicLanguageRange<String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes an RFC 4647 basic language range in any casing and lowercases it into a `String`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to RFC 4647 §2.1 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BasicLanguageRange<String>, D::Error> {
        struct RangeVisitor;

        impl Visitor<'_> for RangeVisitor {
            type Value = BasicLanguageRange<String>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an RFC 4647 basic language range")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_basic_language_range_string(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_basic_language_range_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_basic_language_range_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(v) });
                }
                parse_basic_language_range_string(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_string(RangeVisitor)
    }
}

#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
/// Lenient normalizing `serde(with)` adapter module for `ExtendedLanguageRange<String>`.
pub mod extended_language_range_string {
    use alloc::string::String;
    use core::fmt;
    use fy_refine::subset::Subset;
    use serde::de::{self, Deserializer, Visitor};
    use serde::{Serialize, Serializer};

    use crate::range::parse::is_canonical_extended_language_range_bytes;
    use crate::range::{ExtendedLanguageRange, parse_extended_language_range_string};

    /// Transparently serializes a canonical extended language range as a string.
    ///
    /// # Errors
    ///
    /// Propagates errors from the underlying [`Serializer`].
    #[inline]
    pub fn serialize<S: Serializer>(
        value: &ExtendedLanguageRange<String>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        value.serialize(serializer)
    }

    /// Deserializes an RFC 4647 extended language range in any casing and lowercases it into a `String`.
    ///
    /// # Errors
    ///
    /// Returns a deserialization error if the input does not conform to RFC 4647 §2.2 syntax.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<ExtendedLanguageRange<String>, D::Error> {
        struct RangeVisitor;

        impl Visitor<'_> for RangeVisitor {
            type Value = ExtendedLanguageRange<String>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an RFC 4647 extended language range")
            }

            #[inline]
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
                parse_extended_language_range_string(v).map_err(E::custom)
            }

            #[inline]
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> {
                if is_canonical_extended_language_range_bytes(v.as_bytes()) {
                    // SAFETY: `v` passed `is_canonical_extended_language_range_bytes`; take ownership directly with no extra allocation.
                    return Ok(unsafe { Subset::from_val_unchecked(v) });
                }
                parse_extended_language_range_string(&v).map_err(E::custom)
            }
        }

        deserializer.deserialize_string(RangeVisitor)
    }
}
