//! Refined types, monotonic inheritance markers, read-only extension traits, checked parsers, and [`CoreTag`] for atomic subtags and basic sequences.

mod core_impl;
mod ext;
mod markers;
mod parse;
mod types;

pub use core_impl::{CoreTag, CoreTagParseError, CoreTagView, core_tag};
pub use ext::{
    ExtensionExt, ExtensionSingletonExt, ExtensionSubtagExt, ExtensionValueSubtagExt, LanguageExt,
    PrivateExtensionExt, RefinedStrExt, RegionExt, ScriptExt, SubtagExt, SubtagListExt,
    TransformKeyExt, UnicodeKeyExt, VariantExt, VariantListExt,
};
pub use markers::{
    HasCanonicalExtension, HasCanonicalExtensionSingleton, HasCanonicalExtensionSingletonView,
    HasCanonicalExtensionSubtag, HasCanonicalExtensionSubtagView, HasCanonicalExtensionValueSubtag,
    HasCanonicalExtensionValueSubtagView, HasCanonicalExtensionView, HasCanonicalLanguage,
    HasCanonicalLanguageView, HasCanonicalPrivateExtension, HasCanonicalPrivateExtensionView,
    HasCanonicalRegion, HasCanonicalRegionView, HasCanonicalScript, HasCanonicalScriptView,
    HasCanonicalSubtag, HasCanonicalSubtagList, HasCanonicalSubtagListView, HasCanonicalSubtagView,
    HasCanonicalTransformFieldList, HasCanonicalTransformFieldListView, HasCanonicalTransformKey,
    HasCanonicalTransformKeyView, HasCanonicalUnicodeKey, HasCanonicalUnicodeKeyView,
    HasCanonicalVariant, HasCanonicalVariantList, HasCanonicalVariantListView,
    HasCanonicalVariantView, HasRawExtension, HasRawExtensionSingleton,
    HasRawExtensionSingletonView, HasRawExtensionSubtag, HasRawExtensionSubtagView,
    HasRawExtensionValueSubtag, HasRawExtensionValueSubtagView, HasRawExtensionView,
    HasRawLanguage, HasRawLanguageView, HasRawPrivateExtension, HasRawPrivateExtensionView,
    HasRawRegion, HasRawRegionView, HasRawScript, HasRawScriptView, HasRawSubtag, HasRawSubtagList,
    HasRawSubtagListView, HasRawSubtagView, HasRawTransformFieldList, HasRawTransformFieldListView,
    HasRawTransformKey, HasRawTransformKeyView, HasRawUnicodeKey, HasRawUnicodeKeyView,
    HasRawUnicodeSubtagList, HasRawUnicodeSubtagListView, HasRawVariant, HasRawVariantList,
    HasRawVariantListView, HasRawVariantView,
};
pub use parse::{
    SubtagError, const_parse_extension_singleton, const_parse_extension_subtag,
    const_parse_extension_value_subtag, const_parse_language, const_parse_region,
    const_parse_script, const_parse_subtag, const_parse_transform_key, const_parse_unicode_key,
    const_parse_variant, parse_extension_singleton, parse_extension_subtag,
    parse_extension_value_subtag, parse_language, parse_region, parse_script, parse_subtag,
    parse_transform_key, parse_unicode_key, parse_variant,
};
pub(crate) use parse::{
    is_canonical_extension_singleton_bytes, is_canonical_extension_subtag_bytes,
    is_canonical_extension_value_subtag_bytes, is_canonical_language_bytes,
    is_canonical_region_bytes, is_canonical_script_bytes, is_canonical_subtag_bytes,
    is_canonical_transform_key_bytes, is_canonical_unicode_key_bytes, is_canonical_variant_bytes,
    is_raw_extension_singleton_bytes, is_raw_extension_subtag_bytes,
    is_raw_extension_value_subtag_bytes, is_raw_language_bytes, is_raw_region_bytes,
    is_raw_script_bytes, is_raw_subtag_bytes, is_raw_transform_key_bytes, is_raw_unicode_key_bytes,
    is_raw_variant_bytes,
};
pub use types::{
    CanonicalExtension, CanonicalExtensionSingleton, CanonicalExtensionSingletonStr,
    CanonicalExtensionStr, CanonicalExtensionSubtag, CanonicalExtensionSubtagStr,
    CanonicalExtensionValueSubtag, CanonicalExtensionValueSubtagStr, CanonicalLanguage,
    CanonicalLanguageStr, CanonicalPrivateExtension, CanonicalPrivateExtensionStr, CanonicalRegion,
    CanonicalRegionStr, CanonicalScript, CanonicalScriptStr, CanonicalSubtag, CanonicalSubtagList,
    CanonicalSubtagListStr, CanonicalSubtagStr, CanonicalTransformFieldList,
    CanonicalTransformFieldListStr, CanonicalTransformKey, CanonicalTransformKeyStr,
    CanonicalUnicodeKey, CanonicalUnicodeKeyStr, CanonicalVariant, CanonicalVariantList,
    CanonicalVariantListStr, CanonicalVariantStr, Extension, ExtensionSingleton,
    ExtensionSingletonStr, ExtensionStr, ExtensionSubtag, ExtensionSubtagStr, ExtensionValueSubtag,
    ExtensionValueSubtagStr, Language, LanguageStr, PrivateExtension, PrivateExtensionStr,
    RawExtension, RawExtensionSingleton, RawExtensionSingletonStr, RawExtensionStr,
    RawExtensionSubtag, RawExtensionSubtagStr, RawExtensionValueSubtag, RawExtensionValueSubtagStr,
    RawLanguage, RawLanguageStr, RawPrivateExtension, RawPrivateExtensionStr, RawRegion,
    RawRegionStr, RawScript, RawScriptStr, RawSubtag, RawSubtagList, RawSubtagListStr,
    RawSubtagStr, RawTransformFieldList, RawTransformFieldListStr, RawTransformKey,
    RawTransformKeyStr, RawUnicodeKey, RawUnicodeKeyStr, RawUnicodeSubtagList,
    RawUnicodeSubtagListStr, RawVariant, RawVariantList, RawVariantListStr, RawVariantStr, Region,
    RegionStr, Script, ScriptStr, Subtag, SubtagList, SubtagListStr, SubtagStr, TransformFieldList,
    TransformFieldListStr, TransformKey, TransformKeyStr, UnicodeKey, UnicodeKeyStr, Variant,
    VariantList, VariantListStr, VariantStr,
};
