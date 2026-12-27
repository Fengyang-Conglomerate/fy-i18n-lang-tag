//! Refined type aliases, monotonic inheritance markers, read-only projection extension traits, `PureFunc` operators,
//! and compile-time `const` validators for complete modern language tags (`LanguageTag`, `LanguageId`, `TagTail`,
//! `ExtensionList`, `UnicodeExtension`, and `TransformExtension`).

mod const_parse;
mod ext;
mod markers;
mod proj;
mod types;

pub use const_parse::{
    const_parse_extension_list, const_parse_language_id, const_parse_language_tag,
    const_parse_tag_tail, const_parse_transform_extension, const_parse_unicode_extension,
    parse_raw_extension_list, parse_raw_language_id, parse_raw_language_tag, parse_raw_tag_tail,
    parse_raw_transform_extension, parse_raw_unicode_extension,
};
pub use ext::{
    ExtensionListExt, ExtensionsIter, LanguageHeaderExt, LanguageIdExt, LanguageTagExt,
    OtherExtensionsIter, RawExtensionsIter, RawTransformFieldsIter, RawUnicodeKeywordsIter,
    TagTailExt, TransformExtensionExt, TransformFieldsIter, UnicodeExtensionExt,
    UnicodeKeywordsIter,
};
pub use markers::{
    HasCanonicalExtensionList, HasCanonicalExtensionListView, HasCanonicalLanguageHeader,
    HasCanonicalLanguageHeaderView, HasCanonicalLanguageId, HasCanonicalLanguageIdView,
    HasCanonicalLanguageTag, HasCanonicalLanguageTagView, HasCanonicalTagTail,
    HasCanonicalTagTailView, HasCanonicalTransformExtension, HasCanonicalTransformExtensionView,
    HasCanonicalUnicodeExtension, HasCanonicalUnicodeExtensionView, HasRawExtensionList,
    HasRawExtensionListView, HasRawLanguageId, HasRawLanguageIdView, HasRawLanguageTag,
    HasRawLanguageTagView, HasRawTagTail, HasRawTagTailView, HasRawTransformExtension,
    HasRawTransformExtensionView, HasRawUnicodeExtension, HasRawUnicodeExtensionView,
};
pub use proj::{
    GetCoreTag, GetExtensionList, GetLanguage, GetLanguageId, GetPrivateExtension, GetRegion,
    GetScript, GetTagTail, GetTransformExtension, GetUnicodeExtension, GetVariantList,
};
pub use types::{
    CanonicalExtensionList, CanonicalExtensionListStr, CanonicalLanguageId, CanonicalLanguageIdStr,
    CanonicalLanguageTag, CanonicalLanguageTagStr, CanonicalTagTail, CanonicalTagTailStr,
    CanonicalTransformExtension, CanonicalTransformExtensionStr, CanonicalUnicodeExtension,
    CanonicalUnicodeExtensionStr, ExtensionList, ExtensionListStr, LanguageId, LanguageIdStr,
    LanguageTag, LanguageTagStr, RawExtensionList, RawExtensionListStr, RawLanguageId,
    RawLanguageIdStr, RawLanguageTag, RawLanguageTagStr, RawTagTail, RawTagTailStr,
    RawTransformExtension, RawTransformExtensionStr, RawUnicodeExtension, RawUnicodeExtensionStr,
    TagTail, TagTailStr, TransformExtension, TransformExtensionStr, UnicodeExtension,
    UnicodeExtensionStr,
};
