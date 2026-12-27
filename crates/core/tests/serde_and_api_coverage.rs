//! Full-path integration tests for `fy-i18n-lang-tag-core`: lenient Serde adapters, carrier boundaries, field projections, extension queries, workspace overflow, and range filtering.

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

use core::cmp::Ordering;
use core::error::Error;
use core::str::FromStr;

use fy_i18n_lang_tag_core::fy_refine::prelude::*;
use fy_i18n_lang_tag_core::grammar::{
    IsCanonicalBasicLanguageRange, IsCanonicalExtendedLanguageRange, IsCanonicalLanguageId,
    IsCanonicalLanguageTag, IsCanonicalTagTail, IsCanonicalTransformExtension,
    IsCanonicalUnicodeExtension, IsRawLanguageId, IsRawLanguageTag, IsRawTagTail,
    IsRawTransformExtension, IsRawUnicodeExtension,
};
use fy_i18n_lang_tag_core::{
    BasicLanguageRangeExt, CapacityError, CoreTag, CoreTagParseError, DiagnosticOrigin,
    DiagnosticSpan, ExtendedLanguageRangeExt, ExtensionExt, ExtensionListExt, ExtensionMatchScore,
    ExtensionSingletonExt, ExtensionSubtagExt, ExtensionValueSubtagExt, FixedAsciiError,
    FixedAsciiStr, GetCoreTag, GetExtensionList, GetLanguage, GetLanguageId, GetPrivateExtension,
    GetRegion, GetScript, GetTagTail, GetTransformExtension, GetUnicodeExtension, GetVariantList,
    LanguageIdExt, LanguageMatcher, LanguageTag, LanguageTagExt, NormalizationError,
    NormalizationSlot, ParseError, ParseErrorKind, PreferenceStrategy, PrivateExtensionExt,
    RangeError, RangeErrorKind, RangeParseError, RawExtensionSingletonStr, RawExtensionStr,
    RawExtensionSubtagStr, RawExtensionValueSubtagStr, RawPrivateExtensionStr, RawRegionStr,
    RawSubtagListStr, RawVariantListStr, RawVariantStr, RefinedStrExt, RegionExt,
    StructuralMatcher, SubtagListExt, TagError, TagTailExt, TransformExtensionExt,
    UnicodeExtensionExt, VariantExt, VariantListExt, VariantMatchScore, WorkspaceError,
    basic_filter, const_parse_basic_language_range, const_parse_extended_language_range,
    const_parse_extension_list, const_parse_language_id, const_parse_language_tag,
    const_parse_tag_tail, const_parse_transform_extension, const_parse_unicode_extension,
    extended_filter, extended_range_to_basic_range_fixed, parse_basic_language_range_fixed,
    parse_extended_language_range_fixed, parse_extension_list_fixed,
    parse_extension_list_in_workspace, parse_language, parse_language_id,
    parse_language_id_in_workspace, parse_language_tag, parse_language_tag_fixed,
    parse_language_tag_in_workspace, parse_raw_basic_language_range,
    parse_raw_extended_language_range, parse_raw_extension_list, parse_raw_language_id,
    parse_raw_language_tag, parse_raw_tag_tail, parse_raw_transform_extension,
    parse_raw_unicode_extension, parse_region, parse_script, parse_tag_tail,
    parse_tag_tail_in_workspace, parse_transform_extension, parse_transform_extension_in_workspace,
    parse_transform_key, parse_unicode_extension, parse_unicode_extension_in_workspace,
    parse_unicode_key, parse_variant,
};

// ============================================================================
// 1. Complete FixedAsciiStr<N> and SmallAscii carrier boundaries, conversions, and safe cross-carrier comparisons
// ============================================================================

#[test]
fn fixed_ascii_str_mutations_boundaries_and_error_sources() {
    let mut buf = FixedAsciiStr::<8>::default();
    assert!(buf.is_empty());
    assert_eq!(buf.capacity(), 8);
    assert_eq!(buf.remaining(), 8);

    // `try_push_byte` valid and invalid atomic failures.
    assert!(buf.try_push_byte(b'z').is_ok());
    assert!(buf.try_push_byte(b'h').is_ok());
    assert_eq!(
        buf.try_push_byte(0),
        Err(FixedAsciiError::ContainsNul { offset: 0 })
    );
    assert_eq!(
        buf.try_push_byte(0xFF),
        Err(FixedAsciiError::NonAscii {
            offset: 0,
            byte: 0xFF
        })
    );
    assert_eq!(buf.as_str(), "zh");
    assert_eq!(buf.remaining(), 6);

    // `try_push_str` valid and invalid atomic failures.
    assert_eq!(
        buf.try_push_str("-\0CN"),
        Err(FixedAsciiError::ContainsNul { offset: 1 })
    );
    assert_eq!(
        buf.try_push_str("-中文"),
        Err(FixedAsciiError::NonAscii {
            offset: 1,
            byte: 0xE4
        })
    );
    assert_eq!(
        buf.try_push_str("-Hans-CN"),
        Err(FixedAsciiError::Capacity(CapacityError::new(10, 8)))
    );
    assert_eq!(buf.as_str(), "zh");

    assert!(buf.try_push_str("-CN").is_ok());
    assert_eq!(buf.as_str(), "zh-CN");
    assert_eq!(
        buf.into_raw_array(),
        [b'z', b'h', b'-', b'C', b'N', 0, 0, 0]
    );

    // `try_push_byte` returns an exact capacity error once full.
    assert!(buf.try_push_str("123").is_ok());
    assert_eq!(buf.len(), 8);
    assert_eq!(buf.remaining(), 0);
    assert_eq!(
        buf.try_push_byte(b'x'),
        Err(FixedAsciiError::Capacity(CapacityError::new(9, 8)))
    );

    // `clear`、`widen`、`try_resize`、`FromStr`、`TryFrom<&str>`、`AsRef`、`PartialOrd`
    let wider: FixedAsciiStr<16> = buf.widen();
    assert_eq!(wider, buf);
    assert_eq!(wider.try_resize::<8>(), Ok(buf));
    assert_eq!(wider.try_resize::<4>(), Err(CapacityError::new(8, 4)));

    buf.clear();
    assert!(buf.is_empty());
    let parsed = FixedAsciiStr::<8>::from_str("en-US").expect("from_str");
    assert_eq!(FixedAsciiStr::<8>::try_from("en-US").unwrap(), parsed);
    assert_eq!(AsRef::<[u8]>::as_ref(&parsed), b"en-US");
    assert!(parsed < *"zh-CN");
    assert!(parsed < "zh-CN");
    assert_eq!(parsed.cmp(&parsed), Ordering::Equal);

    // `Error::source` and conversions for `CapacityError` and `FixedAsciiError`.
    let cap = CapacityError::new(10, 8);
    let ferr: FixedAsciiError = cap.into();
    assert!(ferr.source().is_some());
    assert!(
        FixedAsciiError::ContainsNul { offset: 0 }
            .source()
            .is_none()
    );
    assert!(
        FixedAsciiError::NonAscii {
            offset: 0,
            byte: 0x80
        }
        .source()
        .is_none()
    );
}

#[cfg(feature = "alloc")]
#[test]
fn small_ascii_and_fixed_ascii_alloc_conversions_and_comparisons() {
    use alloc::borrow::Cow;
    use alloc::boxed::Box;
    use alloc::format;
    use alloc::string::String;
    use fy_i18n_lang_tag_core::SmallAscii;

    let def = SmallAscii::default();
    assert!(def.is_empty() && def.is_inline());

    // `FromStr` / `TryFrom<&str>` / `TryFrom<String>` covering both inline and heap-spilled states.
    let short_s = SmallAscii::from_str("zh-Hans-CN").expect("short");
    assert!(short_s.is_inline());
    assert_eq!(SmallAscii::try_from("zh-Hans-CN").unwrap(), short_s);
    assert_eq!(
        SmallAscii::try_from(String::from("zh-Hans-CN")).unwrap(),
        short_s
    );
    assert_eq!(AsRef::<str>::as_ref(&short_s), "zh-Hans-CN");
    assert_eq!(AsRef::<[u8]>::as_ref(&short_s), b"zh-Hans-CN");
    assert_eq!(format!("{short_s}"), "zh-Hans-CN");
    assert_eq!(format!("{short_s:?}"), "\"zh-Hans-CN\"");

    let long_raw = String::from("zh-Hans-CN-u-ca-chinese-kn");
    let long_s = SmallAscii::try_from(long_raw.clone()).expect("long heap");
    assert!(!long_s.is_inline());
    assert!(!long_s.is_empty());
    assert_eq!(long_s.len(), long_raw.len());
    assert_eq!(String::from(long_s.clone()), long_raw);
    assert_eq!(short_s.clone().into_string(), "zh-Hans-CN");

    // `TryFrom<String>` error paths for oversized strings containing NUL or non-ASCII bytes.
    assert_eq!(
        SmallAscii::try_from(String::from("aaaaaaaaaaaaaaaaaaaaaaaa\0")),
        Err(FixedAsciiError::ContainsNul { offset: 24 })
    );
    assert!(matches!(
        SmallAscii::try_from(String::from("aaaaaaaaaaaaaaaaaaaaaaaa中")),
        Err(FixedAsciiError::NonAscii { offset: 24, .. })
    ));

    // Forward cross-carrier comparisons (library carrier on LHS) and reverse `PartialEq` for `String`, ensuring no stdlib inference conflicts.
    let std_str = "zh-Hans-CN";
    let std_string = String::from("zh-Hans-CN");
    let std_box: Box<str> = Box::from("zh-Hans-CN");
    let std_cow: Cow<'_, str> = Cow::Borrowed("zh-Hans-CN");
    let fixed = FixedAsciiStr::<32>::try_from(std_string.clone()).unwrap();
    let tag = parse_language_tag("zh-Hans-CN").unwrap();

    assert!(std_str <= &*std_string);
    assert!(std_string >= String::default());
    assert_eq!(fixed, std_string);
    assert_eq!(std_string, fixed);
    assert_eq!(fixed, std_box);
    assert_eq!(fixed, std_cow);
    assert_eq!(fixed, tag);
    assert_eq!(fixed.partial_cmp(&std_string), Some(Ordering::Equal));
    assert_eq!(fixed.partial_cmp(&std_box), Some(Ordering::Equal));
    assert_eq!(fixed.partial_cmp(&std_cow), Some(Ordering::Equal));
    assert_eq!(fixed.partial_cmp(&tag), Some(Ordering::Equal));
    assert_eq!(String::from(fixed), std_string);

    assert_eq!(short_s, std_string);
    assert_eq!(std_string, short_s);
    assert_eq!(short_s, std_box);
    assert_eq!(short_s, std_cow);
    assert_eq!(short_s, tag);
    assert_eq!(short_s.partial_cmp(&fixed), Some(Ordering::Equal));
    assert_eq!(fixed.partial_cmp(&short_s), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(std_str), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(&std_str), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(&std_string), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(&std_box), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(&std_cow), Some(Ordering::Equal));
    assert_eq!(short_s.partial_cmp(&tag), Some(Ordering::Equal));
}

// ============================================================================
// 2. Direct verification of all 11 `tag::proj::Get*` combinators and white-box grammar predicates
// ============================================================================

#[test]
fn all_11_tag_projections_and_grammar_predicates() {
    type HasScript = Subset<then!(GetScript, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasRegion = Subset<then!(GetRegion, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasVariants = Subset<then!(GetVariantList, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasTail = Subset<then!(GetTagTail, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasExtList = Subset<then!(GetExtensionList, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasUExt = Subset<then!(GetUnicodeExtension, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasTExt = Subset<then!(GetTransformExtension, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type HasPriv = Subset<then!(GetPrivateExtension, IsSome), LanguageTag<FixedAsciiStr<96>>>;
    type LangIsSl = Subset<then!(GetLanguage, LenEq<2>), LanguageTag<FixedAsciiStr<96>>>;
    type LangIdHasMinLen = Subset<then!(GetLanguageId, LenGe<2>), LanguageTag<FixedAsciiStr<96>>>;

    let full = parse_language_tag_fixed::<96>(
        "sl-Latn-SI-1994-rozaj-a-foo-t-en-m0-bgn-u-ca-gregory-x-priv",
    )
    .expect("full canonical tag");
    let minimal = parse_language_tag("en").expect("minimal tag");

    assert!(HasScript::try_from_val(full).is_ok());
    assert!(HasRegion::try_from_val(full).is_ok());
    assert!(HasVariants::try_from_val(full).is_ok());
    assert!(HasTail::try_from_val(full).is_ok());
    assert!(HasExtList::try_from_val(full).is_ok());
    assert!(HasUExt::try_from_val(full).is_ok());
    assert!(HasTExt::try_from_val(full).is_ok());
    assert!(HasPriv::try_from_val(full).is_ok());
    assert!(LangIsSl::try_from_val(full).is_ok());
    assert!(LangIdHasMinLen::try_from_val(full).is_ok());
    assert_eq!(
        GetCoreTag::call(&full),
        CoreTag::parse("sl-Latn-SI").unwrap()
    );

    assert!(GetScript::call(&minimal).is_none());
    assert!(GetRegion::call(&minimal).is_none());
    assert!(GetVariantList::call(&minimal).is_none());
    assert!(GetTagTail::call(&minimal).is_none());
    assert!(GetExtensionList::call(&minimal).is_none());
    assert!(GetUnicodeExtension::call(&minimal).is_none());
    assert!(GetTransformExtension::call(&minimal).is_none());
    assert!(GetPrivateExtension::call(&minimal).is_none());

    // Directly invoke top-level grammar predicates covering `grammar::tag` and `grammar::range`.
    assert!(IsRawUnicodeExtension::call("u-CA-gregory"));
    assert!(IsCanonicalUnicodeExtension::call("u-ca-gregory"));
    assert!(IsRawTransformExtension::call("t-EN-m0-bgn"));
    assert!(IsCanonicalTransformExtension::call("t-en-m0-bgn"));
    assert!(IsRawTagTail::call("1994-u-ca-gregory"));
    assert!(IsCanonicalTagTail::call("1994-u-ca-gregory"));
    assert!(IsRawLanguageId::call("ZH-hans-cn"));
    assert!(IsCanonicalLanguageId::call("zh-Hans-CN"));
    assert!(IsRawLanguageTag::call("ZH-hans-cn-u-ca-chinese"));
    assert!(IsCanonicalLanguageTag::call("zh-Hans-CN-u-ca-chinese"));
    assert!(IsCanonicalBasicLanguageRange::call("zh-hans"));
    assert!(!IsCanonicalBasicLanguageRange::call("ZH-HANS"));
    assert!(IsCanonicalExtendedLanguageRange::call("zh-*-cn"));
    assert!(!IsCanonicalExtendedLanguageRange::call("ZH-*-CN"));
}

// ============================================================================
// 3. `const_parse_*` and `parse_raw_*` failure paths + all `subtag::ext` / `tag::ext` methods
// ============================================================================

#[test]
fn const_parse_and_raw_parse_error_paths() {
    // Syntax error paths for all `parse_raw_*` entry points.
    assert_eq!(
        parse_raw_unicode_extension("u-").unwrap_err().kind,
        ParseErrorKind::EmptySubtag
    );
    assert_eq!(
        parse_raw_transform_extension("t-m0").unwrap_err().kind,
        ParseErrorKind::InvalidTransformExtension
    );
    assert_eq!(
        parse_raw_extension_list("a-foo-A-bar").unwrap_err().kind,
        ParseErrorKind::DuplicateExtensionSingleton
    );
    assert_eq!(
        parse_raw_tag_tail("").unwrap_err().kind,
        ParseErrorKind::EmptyInput
    );
    assert_eq!(
        parse_raw_language_id("123").unwrap_err().kind,
        ParseErrorKind::InvalidLanguage
    );
    assert_eq!(
        parse_raw_language_tag("zh_CN").unwrap_err().kind,
        ParseErrorKind::InvalidLanguage
    );

    // Syntax error and `NotCanonical` failure paths for all `const_parse_*` entry points.
    assert_eq!(
        const_parse_unicode_extension("u-CA-gregory")
            .unwrap_err()
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_unicode_extension("u-1").unwrap_err().kind,
        ParseErrorKind::InvalidUnicodeExtension
    );
    assert_eq!(
        const_parse_transform_extension("t-EN-m0-bgn")
            .unwrap_err()
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_transform_extension("t-").unwrap_err().kind,
        ParseErrorKind::EmptySubtag
    );
    assert_eq!(
        const_parse_extension_list("u-ca-gregory-a-foo")
            .unwrap_err()
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_extension_list("x-priv").unwrap_err().kind,
        ParseErrorKind::InvalidExtension
    );
    assert_eq!(
        const_parse_tag_tail("ROZAJ-1994").unwrap_err().kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_tag_tail("x-").unwrap_err().kind,
        ParseErrorKind::EmptySubtag
    );
    assert_eq!(
        const_parse_language_id("ZH-hans-cn").unwrap_err().kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_language_id("zh-Hans-CN-u-ca-chinese")
            .unwrap_err()
            .kind,
        ParseErrorKind::InvalidSubtag
    );
    assert_eq!(
        const_parse_language_tag("zh-Hans-CN-u-kn-true")
            .unwrap_err()
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_language_tag("").unwrap_err().kind,
        ParseErrorKind::EmptyInput
    );
}

#[test]
fn subtag_ext_and_tag_ext_full_projection_methods() {
    // Cover all read-only projections, conversions, and iteration methods in `subtag::ext`.
    let raw_reg = RawRegionStr::try_from_ref("cn").unwrap();
    assert_eq!(raw_reg.as_raw_region().as_str(), "cn");
    assert_eq!(
        raw_reg.to_canonical_region().as_canonical_region().as_str(),
        "CN"
    );
    assert!(!raw_reg.is_numeric_region());
    assert!(parse_region("419").unwrap().is_numeric_region());

    let raw_var = RawVariantStr::try_from_ref("FONIPA").unwrap();
    assert_eq!(raw_var.as_raw_variant().as_str(), "FONIPA");
    assert_eq!(
        raw_var
            .to_canonical_variant()
            .as_canonical_variant()
            .as_str(),
        "fonipa"
    );

    let raw_s = RawExtensionSingletonStr::try_from_ref("U").unwrap();
    assert_eq!(raw_s.as_raw_extension_singleton().as_str(), "U");
    assert_eq!(raw_s.singleton_byte(), b'U');
    assert_eq!(raw_s.canonical_singleton_byte(), b'u');
    assert_eq!(raw_s.singleton_char(), 'U');
    assert_eq!(
        raw_s
            .to_canonical_extension_singleton()
            .as_canonical_extension_singleton()
            .as_str(),
        "u"
    );

    let raw_ext_subtag = RawExtensionSubtagStr::try_from_ref("AB12").unwrap();
    assert_eq!(raw_ext_subtag.as_raw_extension_subtag().as_str(), "AB12");
    assert_eq!(
        raw_ext_subtag
            .to_canonical_extension_subtag()
            .as_canonical_extension_subtag()
            .as_str(),
        "ab12"
    );

    let raw_ext_val = RawExtensionValueSubtagStr::try_from_ref("GREGORY").unwrap();
    assert_eq!(
        raw_ext_val.as_raw_extension_value_subtag().as_str(),
        "GREGORY"
    );
    assert_eq!(
        raw_ext_val
            .to_canonical_extension_value_subtag()
            .as_canonical_extension_value_subtag()
            .as_str(),
        "gregory"
    );

    let raw_subtag_list = RawSubtagListStr::try_from_ref("Foo-Bar").unwrap();
    assert_eq!(raw_subtag_list.subtag_count(), 2);
    assert_eq!(raw_subtag_list.raw_subtags().count(), 2);

    let raw_var_list = RawVariantListStr::try_from_ref("ROZAJ-1994").unwrap();
    assert_eq!(raw_var_list.variant_count(), 2);
    assert_eq!(raw_var_list.raw_variants().count(), 2);
    assert!(raw_var_list.contains_variant(&parse_variant("rozaj").unwrap()));

    let raw_ext = RawExtensionStr::try_from_ref("A-Foo-Bar").unwrap();
    assert_eq!(raw_ext.raw_extension_singleton().as_str(), "A");
    assert_eq!(raw_ext.extension_payload(), "Foo-Bar");
    assert_eq!(raw_ext.raw_extension_subtags().count(), 2);

    let raw_priv = RawPrivateExtensionStr::try_from_ref("X-Foo-Bar").unwrap();
    assert_eq!(raw_priv.raw_private_payload().as_str(), "Foo-Bar");
}

#[test]
fn tag_ext_full_projection_methods_and_structural_cmp() {
    let raw_s = RawExtensionSingletonStr::try_from_ref("U").unwrap();
    let raw_ext_val = RawExtensionValueSubtagStr::try_from_ref("GREGORY").unwrap();
    // Cover all projections, lookups, and structural comparisons for compound extensions and full tags in `tag::ext`.
    let u_ext = parse_unicode_extension("u-attr-ca-islamic-civil-kn").unwrap();
    assert_eq!(
        u_ext.as_raw_unicode_extension().as_str(),
        "u-attr-ca-islamic-civil-kn"
    );
    assert_eq!(
        u_ext.as_canonical_unicode_extension().as_str(),
        "u-attr-ca-islamic-civil-kn"
    );
    assert!(
        !u_ext.has_unicode_attribute(raw_ext_val.to_canonical_extension_value_subtag().as_view())
    );
    assert!(u_ext.has_unicode_attribute(RawExtensionValueSubtagStr::try_from_ref("ATTR").unwrap()));
    assert!(u_ext.has_unicode_key(&parse_unicode_key("ca").unwrap()));
    assert_eq!(
        u_ext
            .unicode_keyword_value_subtags(&parse_unicode_key("ca").unwrap())
            .count(),
        2
    );
    assert_eq!(
        u_ext
            .unicode_keyword_value_subtags(&parse_unicode_key("kn").unwrap())
            .count(),
        0
    );

    let u_only_attr = parse_unicode_extension("u-attr").unwrap();
    assert_eq!(u_only_attr.unicode_keywords().count(), 0);

    let t_ext = parse_transform_extension("t-en-Latn-US-m0-bgn-s0-ascii").unwrap();
    assert_eq!(
        t_ext.as_raw_transform_extension().as_str(),
        "t-en-latn-us-m0-bgn-s0-ascii"
    );
    assert_eq!(
        t_ext.as_canonical_transform_extension().as_str(),
        "t-en-latn-us-m0-bgn-s0-ascii"
    );
    assert_eq!(
        t_ext.transform_source_core_tag(),
        Some(CoreTag::parse("en-Latn-US").unwrap())
    );
    assert_eq!(
        t_ext.transform_field_list().map(RefinedStrExt::as_str),
        Some("m0-bgn-s0-ascii")
    );
    assert!(t_ext.has_transform_key(&parse_transform_key("m0").unwrap()));
    assert_eq!(
        t_ext
            .transform_field_value_subtags(&parse_transform_key("m0").unwrap())
            .count(),
        1
    );
    let t_only_lang = parse_transform_extension("t-en").unwrap();
    assert_eq!(t_only_lang.transform_fields().count(), 0);

    let exts = parse_extension_list_fixed::<48>("a-foo-t-en-m0-bgn-u-ca-gregory-z-bar").unwrap();
    assert_eq!(exts.as_raw_extension_list().as_str(), exts.as_str());
    assert_eq!(exts.as_canonical_extension_list().as_str(), exts.as_str());
    assert_eq!(exts.other_extension_blocks().count(), 2);
    assert_eq!(
        exts.find_extension_block(raw_s).map(RefinedStrExt::as_str),
        Some("u-ca-gregory")
    );
    assert!(exts.find_unicode_extension().is_some());
    assert!(exts.find_transform_extension().is_some());

    let tail = parse_tag_tail("1994-a-foo-x-priv").unwrap();
    assert_eq!(tail.as_raw_tag_tail().as_str(), "1994-a-foo-x-priv");
    assert_eq!(tail.as_canonical_tag_tail().as_str(), "1994-a-foo-x-priv");
    assert_eq!(
        tail.tail_variant_list().map(RefinedStrExt::as_str),
        Some("1994")
    );
    assert_eq!(
        tail.tail_extension_list().map(RefinedStrExt::as_str),
        Some("a-foo")
    );
    assert_eq!(
        tail.tail_private_extension()
            .map(|p| p.private_payload().canonical_subtags().count()),
        Some(1)
    );

    let lid_a = parse_language_id("sl-1994").unwrap();
    let lid_b = parse_language_id("sl").unwrap();
    assert_eq!(lid_a.as_raw_language_id().as_str(), "sl-1994");
    assert_eq!(lid_a.as_canonical_language_id().as_str(), "sl-1994");
    assert_eq!(lid_b.structural_cmp_language_id(&lid_a), Ordering::Less);
    assert_eq!(lid_a.structural_cmp_language_id(&lid_b), Ordering::Greater);
    assert_eq!(lid_a.structural_cmp_language_id(&lid_a), Ordering::Equal);
}

#[test]
fn language_tag_ext_projections_and_structural_cmp() {
    let raw_s = RawExtensionSingletonStr::try_from_ref("U").unwrap();
    let tag_a = parse_language_tag_fixed::<64>("en-a-foo-u-ca-gregory-x-abc").unwrap();
    let tag_b = parse_language_tag_fixed::<64>("en").unwrap();
    assert_eq!(tag_a.as_raw_language_tag().as_str(), tag_a.as_str());
    assert_eq!(tag_a.as_canonical_language_tag().as_str(), tag_a.as_str());
    assert!(tag_a.has_tag_tail());
    assert!(!tag_b.has_tag_tail());
    assert_eq!(tag_a.other_extensions().count(), 1);
    assert_eq!(
        tag_a
            .extension_by_singleton(raw_s)
            .map(RefinedStrExt::as_str),
        Some("u-ca-gregory")
    );
    assert_eq!(tag_b.extensions().count(), 0);
    assert_eq!(tag_b.structural_cmp(&tag_a), Ordering::Less);
    assert_eq!(tag_a.structural_cmp(&tag_b), Ordering::Greater);
    assert_eq!(tag_a.structural_cmp(&tag_a), Ordering::Equal);
    assert_eq!(
        parse_language_tag("en-x-a")
            .unwrap()
            .structural_cmp(&parse_language_tag("en-x-b").unwrap()),
        Ordering::Less
    );
}

// ============================================================================
// 4. Exact workspace slot overflow, DiagnosticSpan::rebase, and CoreTag/Range/Matcher boundaries
// ============================================================================

#[test]
fn workspace_slot_overflows_and_error_rebasing() {
    // `DiagnosticSpan::rebase` normal offset shift and overflow fallback to `None`.
    let sp = DiagnosticSpan::new(DiagnosticOrigin::TagTail, 2, 5);
    assert_eq!(
        sp.rebase(DiagnosticOrigin::Input, 10),
        Some(DiagnosticSpan::new(DiagnosticOrigin::Input, 12, 15))
    );
    assert_eq!(sp.rebase(DiagnosticOrigin::Input, usize::MAX), None);
    let no_span = ParseError::without_span(ParseErrorKind::EmptyInput);
    assert_eq!(no_span.rebase(DiagnosticOrigin::Input, 5).span, None);

    // Composite error conversions and `Error::source`.
    let pe = ParseError::without_span(ParseErrorKind::InvalidLanguage);
    let te: TagError = pe.into();
    assert!(te.source().is_some());
    let ne_from_te: NormalizationError = te.into();
    assert!(ne_from_te.source().is_some());
    let ne_from_cap: NormalizationError = TagError::from(CapacityError::new(10, 5)).into();
    assert!(ne_from_cap.source().is_some());
    let ne_from_ws: NormalizationError = WorkspaceError::new(3, 1).into();
    assert!(ne_from_ws.source().is_some());

    // Workspace exhaustion, capacity overflow, and duplicate detection across all 6 `*_in_workspace` entry points.
    let mut ws1 = [NormalizationSlot::EMPTY; 1];
    let mut ws4 = [NormalizationSlot::EMPTY; 4];

    assert_eq!(
        parse_language_tag_in_workspace::<64>("sl-rozaj-1994", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_language_tag_in_workspace::<4>("sl-rozaj-1994", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(13, 4)))
    );
    assert_eq!(
        parse_language_id_in_workspace::<64>("sl-rozaj-1994", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_language_id_in_workspace::<4>("sl-rozaj-1994", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(13, 4)))
    );
    assert_eq!(
        parse_tag_tail_in_workspace::<64>("rozaj-1994", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_tag_tail_in_workspace::<4>("rozaj-1994", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(10, 4)))
    );
    assert_eq!(
        parse_extension_list_in_workspace::<64>("u-kn-ca-gregory", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_extension_list_in_workspace::<4>("u-kn-ca-gregory", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(15, 4)))
    );
    assert_eq!(
        parse_unicode_extension_in_workspace::<64>("u-kn-ca-gregory", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_unicode_extension_in_workspace::<4>("u-kn-ca-gregory", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(15, 4)))
    );
    assert_eq!(
        parse_transform_extension_in_workspace::<64>("t-en-s0-ascii-m0-bgn", &mut ws1),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_transform_extension_in_workspace::<4>("t-en-s0-ascii-m0-bgn", &mut ws4),
        Err(NormalizationError::Capacity(CapacityError::new(20, 4)))
    );
}

#[test]
fn core_tag_range_and_structural_matcher_edges() {
    // All `CoreTag` boundary errors, builders, and conversions.
    assert_eq!(CoreTag::parse(""), Err(CoreTagParseError::EmptyInput));
    assert_eq!(
        CoreTag::parse("-en"),
        Err(CoreTagParseError::EmptySubtag { offset: 0 })
    );
    assert_eq!(
        CoreTag::parse("123"),
        Err(CoreTagParseError::InvalidLanguage)
    );
    assert_eq!(
        CoreTag::parse("en-"),
        Err(CoreTagParseError::EmptySubtag { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse("en--US"),
        Err(CoreTagParseError::EmptySubtag { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn-"),
        Err(CoreTagParseError::EmptySubtag { offset: 8 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn--US"),
        Err(CoreTagParseError::EmptySubtag { offset: 8 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn-bogus"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 8 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn-US-"),
        Err(CoreTagParseError::EmptySubtag { offset: 11 })
    );
    assert_eq!(
        CoreTag::parse("en-Latn-US-1994"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 11 })
    );
    assert_eq!(
        CoreTag::parse("en-US-"),
        Err(CoreTagParseError::EmptySubtag { offset: 6 })
    );
    assert_eq!(
        CoreTag::parse("en-US-1994"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 6 })
    );
    assert_eq!(
        CoreTag::parse("en-1994"),
        Err(CoreTagParseError::UnexpectedSubtag { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse_canonical("EN"),
        Err(CoreTagParseError::NotCanonical { offset: 0 })
    );
    assert_eq!(
        CoreTag::parse_canonical("en-latn"),
        Err(CoreTagParseError::NotCanonical { offset: 3 })
    );
    assert_eq!(
        CoreTag::parse_canonical("en-Latn-us"),
        Err(CoreTagParseError::NotCanonical { offset: 8 })
    );
    assert_eq!(
        CoreTag::parse_canonical("en-us"),
        Err(CoreTagParseError::NotCanonical { offset: 3 })
    );

    let built = CoreTag::from(parse_language("zh").unwrap())
        .with_language(parse_language("en").unwrap())
        .with_script(Some(parse_script("Latn").unwrap()))
        .with_region(Some(parse_region("GB").unwrap()));
    assert_eq!(CoreTag::from_str("en-Latn-GB").unwrap(), built);
    assert_eq!(CoreTag::try_from("en-Latn-GB").unwrap(), built);
}

#[test]
fn range_and_structural_matcher_edges() {
    // RFC 4647 range parsing, conversions, errors, and filtering boundaries.
    assert_eq!(
        parse_raw_basic_language_range("").unwrap_err().kind,
        RangeErrorKind::EmptyInput
    );
    assert_eq!(
        parse_raw_basic_language_range("en-").unwrap_err().kind,
        RangeErrorKind::EmptySubtag
    );
    assert_eq!(
        parse_raw_basic_language_range("en-\u{4e2d}")
            .unwrap_err()
            .kind,
        RangeErrorKind::NonAscii
    );
    assert_eq!(
        parse_raw_basic_language_range("123").unwrap_err().kind,
        RangeErrorKind::InvalidPrimarySubtag
    );
    assert_eq!(
        parse_raw_basic_language_range("en-*").unwrap_err().kind,
        RangeErrorKind::InvalidSubtag
    );
    assert_eq!(
        parse_raw_extended_language_range("123-*").unwrap_err().kind,
        RangeErrorKind::InvalidPrimarySubtag
    );
    assert_eq!(
        const_parse_basic_language_range("EN-US").unwrap_err().kind,
        RangeErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_extended_language_range("EN-*-US")
            .unwrap_err()
            .kind,
        RangeErrorKind::NotCanonical
    );
    let rerr: RangeError = RangeParseError::without_span(RangeErrorKind::EmptyInput).into();
    assert!(rerr.source().is_some());
    let rcap: RangeError = CapacityError::new(10, 2).into();
    assert!(rcap.source().is_some());

    let ext_r = parse_extended_language_range_fixed::<16>("zh-*-CN").unwrap();
    assert_eq!(ext_r.as_raw_extended_language_range().as_str(), "zh-*-cn");
    assert_eq!(
        ext_r.as_canonical_extended_language_range().as_str(),
        "zh-*-cn"
    );
    assert!(!ext_r.is_wildcard_range());
    assert_eq!(
        extended_range_to_basic_range_fixed::<4>(&ext_r),
        Err(CapacityError::new(5, 4))
    );
    let basic_r = parse_basic_language_range_fixed::<16>("zh-hans").unwrap();
    assert_eq!(basic_r.as_raw_basic_language_range().as_str(), "zh-hans");
    assert_eq!(
        basic_r.as_canonical_basic_language_range().as_str(),
        "zh-hans"
    );
    let tags = [
        parse_language_tag("zh-Hans-CN").unwrap(),
        parse_language_tag("en-US").unwrap(),
    ];
    assert_eq!(basic_filter(&[basic_r], &tags).count(), 1);
    assert_eq!(extended_filter(&[ext_r], &tags).count(), 1);
}

#[test]
fn structural_matcher_options_core_tag_and_score_edges() {
    let tags = [
        parse_language_tag("zh-Hans-CN").unwrap(),
        parse_language_tag("en-US").unwrap(),
    ];
    // `StructuralMatcher` option getters, Default, `CoreTag` matching, and `VariantMatchScore`/`ExtensionMatchScore` ordering.
    let m = StructuralMatcher::default()
        .with_allow_script_mismatch(true)
        .with_allow_region_mismatch(false)
        .with_ignore_extensions(true);
    assert!(m.allows_script_mismatch());
    assert!(!m.allows_region_mismatch());
    assert!(m.ignores_extensions());
    assert!(
        m.score(
            &CoreTag::parse("en-US").unwrap(),
            &CoreTag::parse("en-GB").unwrap()
        )
        .is_none()
    );
    let s_core = m
        .score(
            &CoreTag::parse("zh-Hans-CN").unwrap(),
            &CoreTag::parse("zh-Hant-CN").unwrap(),
        )
        .expect("script mismatch allowed");
    assert!(s_core.variants.is_exact());
    assert!(s_core.extensions.is_exact());
    assert_eq!(
        VariantMatchScore::Exact.cmp(&VariantMatchScore::Exact),
        Ordering::Equal
    );
    assert_eq!(
        ExtensionMatchScore::Exact.cmp(&ExtensionMatchScore::Exact),
        Ordering::Equal
    );

    let reqs = [
        parse_language_tag("ja-JP").unwrap(),
        parse_language_tag("en-US").unwrap(),
    ];
    let hit = StructuralMatcher::new()
        .select_best_for_preferences(&reqs, &tags, PreferenceStrategy::FirstMatchingPreference)
        .expect("en-US hits");
    let hit_copy = hit;
    assert_eq!(hit_copy.requested_index, 1);
    assert_eq!(hit_copy.candidate_index, 1);
}

// ============================================================================
// 5. Full `serde_normalize` adapter coverage (including `small`, `cow` zero-copy, escaped `visit_string`, and streaming `from_reader` `visit_str`)
// ============================================================================

#[cfg(feature = "serde")]
#[test]
fn serde_normalize_fixed_and_core_tag_adapters() {
    use fy_i18n_lang_tag_core::serde_normalize;
    use fy_i18n_lang_tag_core::{
        BasicLanguageRange, ExtendedLanguageRange, ExtensionList, LanguageId, TagTail,
        TransformExtension, UnicodeExtension,
    };

    macro_rules! check_fixed_adapter {
        ($mod:ident, $Ty:ident, $N:literal, $raw:literal, $expected:literal) => {{
            let mut de = serde_json::Deserializer::from_str($raw);
            let val: $Ty<FixedAsciiStr<$N>> = serde_normalize::$mod::deserialize(&mut de).unwrap();
            assert_eq!(val.as_str(), $expected);
            let mut buf = Vec::new();
            let mut ser = serde_json::Serializer::new(&mut buf);
            serde_normalize::$mod::serialize(&val, &mut ser).unwrap();
            assert_eq!(
                core::str::from_utf8(&buf).unwrap(),
                concat!("\"", $expected, "\"")
            );

            let mut de_bad = serde_json::Deserializer::from_str("123");
            assert!(serde_normalize::$mod::deserialize::<$N, _>(&mut de_bad).is_err());
        }};
    }

    check_fixed_adapter!(
        language_tag_fixed,
        LanguageTag,
        32,
        "\"ZH-hans-cn-u-kn-TRUE\"",
        "zh-Hans-CN-u-kn"
    );
    check_fixed_adapter!(
        language_id_fixed,
        LanguageId,
        32,
        "\"SL-latn-si-ROZAJ-1994\"",
        "sl-Latn-SI-1994-rozaj"
    );
    check_fixed_adapter!(
        tag_tail_fixed,
        TagTail,
        32,
        "\"ROZAJ-1994-U-KN-TRUE\"",
        "1994-rozaj-u-kn"
    );
    check_fixed_adapter!(
        extension_list_fixed,
        ExtensionList,
        32,
        "\"U-KN-TRUE-A-FOO\"",
        "a-foo-u-kn"
    );
    check_fixed_adapter!(
        unicode_extension_fixed,
        UnicodeExtension,
        32,
        "\"U-KN-TRUE-CA-GREGORY\"",
        "u-ca-gregory-kn"
    );
    check_fixed_adapter!(
        transform_extension_fixed,
        TransformExtension,
        32,
        "\"T-EN-S0-ASCII-M0-BGN\"",
        "t-en-m0-bgn-s0-ascii"
    );
    check_fixed_adapter!(
        basic_language_range_fixed,
        BasicLanguageRange,
        16,
        "\"ZH-HANS\"",
        "zh-hans"
    );
    check_fixed_adapter!(
        extended_language_range_fixed,
        ExtendedLanguageRange,
        16,
        "\"ZH-*-CN\"",
        "zh-*-cn"
    );

    let mut de_core = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
    let core_val = serde_normalize::core_tag::deserialize(&mut de_core).unwrap();
    assert_eq!(core_val, CoreTag::parse("zh-Hans-CN").unwrap());
    let mut core_buf = Vec::new();
    let mut core_ser = serde_json::Serializer::new(&mut core_buf);
    serde_normalize::core_tag::serialize(&core_val, &mut core_ser).unwrap();
    assert_eq!(core::str::from_utf8(&core_buf).unwrap(), "\"zh-Hans-CN\"");
    let mut de_core_bad = serde_json::Deserializer::from_str("123");
    assert!(serde_normalize::core_tag::deserialize(&mut de_core_bad).is_err());
}

#[cfg(all(feature = "serde", feature = "alloc"))]
#[test]
fn serde_normalize_all_alloc_adapters_borrowed_escaped_and_reader() {
    use alloc::string::String;
    use alloc::vec::Vec;
    use fy_i18n_lang_tag_core::serde_normalize;
    use fy_i18n_lang_tag_core::{LanguageId, SmallAscii};

    macro_rules! check_owned_adapter {
        ($mod:ident, $Ty:ty, $raw_str:literal, $esc_canon:literal, $esc_raw:literal, $expected:literal) => {{
            let mut de_plain = serde_json::Deserializer::from_str($raw_str);
            let val: $Ty = serde_normalize::$mod::deserialize(&mut de_plain).unwrap();
            assert_eq!(val.as_str(), $expected);
            let mut buf = Vec::new();
            let mut ser = serde_json::Serializer::new(&mut buf);
            serde_normalize::$mod::serialize(&val, &mut ser).unwrap();
            assert_eq!(
                core::str::from_utf8(&buf).unwrap(),
                concat!("\"", $expected, "\"")
            );

            let mut de_ec = serde_json::Deserializer::from_str($esc_canon);
            let v_ec: $Ty = serde_normalize::$mod::deserialize(&mut de_ec).unwrap();
            assert_eq!(v_ec.as_str(), $expected);

            let mut de_er = serde_json::Deserializer::from_str($esc_raw);
            let v_er: $Ty = serde_normalize::$mod::deserialize(&mut de_er).unwrap();
            assert_eq!(v_er.as_str(), $expected);

            let mut de_bad = serde_json::Deserializer::from_str("123");
            assert!(serde_normalize::$mod::deserialize(&mut de_bad).is_err());
        }};
    }

    check_owned_adapter!(
        language_tag_string,
        LanguageTag<String>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_id_string,
        LanguageId<String>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_tag_small,
        LanguageTag<SmallAscii>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_id_small,
        LanguageId<SmallAscii>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
}

#[cfg(all(feature = "serde", feature = "alloc"))]
#[test]
fn serde_normalize_box_arc_and_range_string_adapters() {
    use alloc::boxed::Box;
    use alloc::string::String;
    use alloc::sync::Arc;
    use alloc::vec::Vec;
    use fy_i18n_lang_tag_core::serde_normalize;
    use fy_i18n_lang_tag_core::{
        BasicLanguageRange, ExtendedLanguageRange, LanguageIdStr, LanguageTagStr,
    };

    macro_rules! check_owned_adapter {
        ($mod:ident, $Ty:ty, $raw_str:literal, $esc_canon:literal, $esc_raw:literal, $expected:literal) => {{
            let mut de_plain = serde_json::Deserializer::from_str($raw_str);
            let val: $Ty = serde_normalize::$mod::deserialize(&mut de_plain).unwrap();
            assert_eq!(val.as_str(), $expected);
            let mut buf = Vec::new();
            let mut ser = serde_json::Serializer::new(&mut buf);
            serde_normalize::$mod::serialize(&val, &mut ser).unwrap();
            assert_eq!(
                core::str::from_utf8(&buf).unwrap(),
                concat!("\"", $expected, "\"")
            );

            let mut de_ec = serde_json::Deserializer::from_str($esc_canon);
            let v_ec: $Ty = serde_normalize::$mod::deserialize(&mut de_ec).unwrap();
            assert_eq!(v_ec.as_str(), $expected);

            let mut de_er = serde_json::Deserializer::from_str($esc_raw);
            let v_er: $Ty = serde_normalize::$mod::deserialize(&mut de_er).unwrap();
            assert_eq!(v_er.as_str(), $expected);

            let mut de_bad = serde_json::Deserializer::from_str("123");
            assert!(serde_normalize::$mod::deserialize(&mut de_bad).is_err());
        }};
    }

    check_owned_adapter!(
        language_tag_box,
        Box<LanguageTagStr>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_tag_arc,
        Arc<LanguageTagStr>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_id_box,
        Box<LanguageIdStr>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        language_id_arc,
        Arc<LanguageIdStr>,
        "\"ZH-hans-cn\"",
        "\"zh\\u002dHans\\u002dCN\"",
        "\"ZH\\u002dhans\\u002dcn\"",
        "zh-Hans-CN"
    );
    check_owned_adapter!(
        basic_language_range_string,
        BasicLanguageRange<String>,
        "\"ZH-HANS\"",
        "\"zh\\u002dhans\"",
        "\"ZH\\u002dHANS\"",
        "zh-hans"
    );
    check_owned_adapter!(
        extended_language_range_string,
        ExtendedLanguageRange<String>,
        "\"ZH-*-CN\"",
        "\"zh\\u002d*\\u002dcn\"",
        "\"ZH\\u002d*\\u002dCN\"",
        "zh-*-cn"
    );
}

#[cfg(all(feature = "serde", feature = "alloc"))]
#[test]
fn serde_normalize_cow_and_small_escaped_reader_paths() {
    use alloc::borrow::Cow;
    use alloc::vec::Vec;
    use fy_i18n_lang_tag_core::SmallAscii;
    use fy_i18n_lang_tag_core::serde_normalize;

    // `language_tag_cow` and `language_id_cow`: zero-copy borrowing, automatic Owned promotion when non-canonical, JSON-escaped `visit_string`, and streaming `visit_str`.
    let mut de_tag_borrowed = serde_json::Deserializer::from_str("\"zh-Hans-CN\"");
    let tag_cow_borrowed =
        serde_normalize::language_tag_cow::deserialize(&mut de_tag_borrowed).unwrap();
    assert!(matches!(
        tag_cow_borrowed.as_inner(),
        Cow::Borrowed("zh-Hans-CN")
    ));
    let mut cow_buf = Vec::new();
    serde_normalize::language_tag_cow::serialize(
        &tag_cow_borrowed,
        &mut serde_json::Serializer::new(&mut cow_buf),
    )
    .unwrap();
    assert_eq!(core::str::from_utf8(&cow_buf).unwrap(), "\"zh-Hans-CN\"");

    let mut de_tag_norm = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
    let tag_cow_norm = serde_normalize::language_tag_cow::deserialize(&mut de_tag_norm).unwrap();
    assert!(matches!(tag_cow_norm.as_inner(), Cow::Owned(_)));
    assert_eq!(tag_cow_norm.as_str(), "zh-Hans-CN");

    let mut de_tag_escaped_canon = serde_json::Deserializer::from_str("\"zh\\u002dHans\\u002dCN\"");
    assert_eq!(
        serde_normalize::language_tag_cow::deserialize(&mut de_tag_escaped_canon)
            .unwrap()
            .as_str(),
        "zh-Hans-CN"
    );
    let mut de_tag_escaped_raw = serde_json::Deserializer::from_str("\"ZH\\u002dhans\\u002dcn\"");
    assert_eq!(
        serde_normalize::language_tag_cow::deserialize(&mut de_tag_escaped_raw)
            .unwrap()
            .as_str(),
        "zh-Hans-CN"
    );
    assert!(
        serde_normalize::language_tag_cow::deserialize(&mut serde_json::Deserializer::from_str(
            "123"
        ))
        .is_err()
    );

    let mut de_id_borrowed = serde_json::Deserializer::from_str("\"zh-Hans-CN\"");
    let id_cow_borrowed =
        serde_normalize::language_id_cow::deserialize(&mut de_id_borrowed).unwrap();
    assert!(matches!(
        id_cow_borrowed.as_inner(),
        Cow::Borrowed("zh-Hans-CN")
    ));
    let mut id_buf = Vec::new();
    serde_normalize::language_id_cow::serialize(
        &id_cow_borrowed,
        &mut serde_json::Serializer::new(&mut id_buf),
    )
    .unwrap();
    assert_eq!(core::str::from_utf8(&id_buf).unwrap(), "\"zh-Hans-CN\"");

    let mut de_id_norm = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
    let id_cow_norm = serde_normalize::language_id_cow::deserialize(&mut de_id_norm).unwrap();
    assert!(matches!(id_cow_norm.as_inner(), Cow::Owned(_)));
    assert_eq!(id_cow_norm.as_str(), "zh-Hans-CN");

    let mut de_id_escaped_canon = serde_json::Deserializer::from_str("\"zh\\u002dHans\\u002dCN\"");
    assert_eq!(
        serde_normalize::language_id_cow::deserialize(&mut de_id_escaped_canon)
            .unwrap()
            .as_str(),
        "zh-Hans-CN"
    );
    let mut de_id_escaped_raw = serde_json::Deserializer::from_str("\"ZH\\u002dhans\\u002dcn\"");
    assert_eq!(
        serde_normalize::language_id_cow::deserialize(&mut de_id_escaped_raw)
            .unwrap()
            .as_str(),
        "zh-Hans-CN"
    );
    assert!(
        serde_normalize::language_id_cow::deserialize(&mut serde_json::Deserializer::from_str(
            "123"
        ))
        .is_err()
    );

    #[cfg(feature = "std")]
    {
        let mut de_reader_tag = serde_json::Deserializer::from_reader("\"zh-Hans-CN\"".as_bytes());
        let reader_tag =
            serde_normalize::language_tag_cow::deserialize(&mut de_reader_tag).unwrap();
        assert!(matches!(reader_tag.as_inner(), Cow::Owned(_)));
        assert_eq!(reader_tag.as_str(), "zh-Hans-CN");

        let mut de_reader_id = serde_json::Deserializer::from_reader("\"zh-Hans-CN\"".as_bytes());
        let reader_id = serde_normalize::language_id_cow::deserialize(&mut de_reader_id).unwrap();
        assert!(matches!(reader_id.as_inner(), Cow::Owned(_)));
        assert_eq!(reader_id.as_str(), "zh-Hans-CN");
    }

    // Heap-spilled `SmallAscii` + JSON escape triggering `SmallAscii::deserialize::visit_string`.
    let long_esc = "\"zh\\u002dHans\\u002dCN\\u002du\\u002dca\\u002dchinese\\u002dkn\"";
    let de_small_long: SmallAscii = serde_json::from_str(long_esc).unwrap();
    assert!(!de_small_long.is_inline());
    assert_eq!(de_small_long.as_str(), "zh-Hans-CN-u-ca-chinese-kn");
    assert!(serde_json::from_str::<SmallAscii>("123").is_err());
    assert!(serde_json::from_str::<FixedAsciiStr<8>>("123").is_err());
}
