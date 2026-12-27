//! Integration tests for CLDR 49.1 registry validation refinements, read-only status queries,
//! advisory variant `Prefix` diagnostics, `ResolvedCoreTag` / `ResolvedLanguageTag` construction-time caches,
//! UTS #35 §4.3 `maximize`/`minimize`, and Annex C semantic alias canonicalization (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use core::mem::size_of;

#[cfg(feature = "serde")]
use fy_i18n_lang_tag_core::FixedAsciiStr;
use fy_i18n_lang_tag_core::fy_refine::prelude::*;
use fy_i18n_lang_tag_core::{
    CoreTag, DiagnosticOrigin, DiagnosticSpan, GetRegion, LanguageHeaderExt, LanguageMatcher,
    LanguageTagExt, ParseErrorKind, RefinedStrExt, StructuralMatcher, TagError, basic_lookup,
    const_parse_language, const_parse_language_tag, const_parse_region, const_parse_script,
    parse_basic_language_range, parse_language, parse_language_id, parse_language_tag,
    parse_language_tag_fixed, parse_region, parse_script, parse_transform_extension,
    parse_transform_key, parse_unicode_extension, parse_unicode_key, parse_variant,
    structural_fallback_chain,
};
use fy_i18n_lang_tag_valid::{
    CLDR_VERSION, HasValidLanguageTag, HasValidRegion, IANA_REGISTRY_DATE, Resolution,
    ResolvedCoreTag, ResolvedLanguageTag, SubtagValidityStatus, ValidCoreTag, ValidLanguage,
    ValidLanguageTag, ValidLanguageTagStr, ValidRegion, ValidScript, ValidVariant,
    ValidationErrorKind, canonicalize_bcp47_language_tag, canonicalize_bcp47_language_tag_fixed,
    canonicalize_core_tag, canonicalize_language_tag, canonicalize_language_tag_fixed,
    inspect_variant_prefixes, language_validity_status, maximize_core_tag, maximize_language_tag,
    maximize_language_tag_fixed, minimize_core_tag, minimize_core_tag_favor_script,
    minimize_language_tag, minimize_language_tag_favor_script, region_validity_status,
    script_validity_status, subdivision_validity_status, validate_core_tag, validate_language,
    validate_language_fixed, validate_language_id, validate_language_ref, validate_language_tag,
    validate_language_tag_fixed, validate_language_tag_ref, validate_region, validate_region_ref,
    validate_script, validate_script_ref, validate_transform_extension, validate_transform_key,
    validate_unicode_extension, validate_unicode_key, validate_variant, variant_validity_status,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_valid::{
    canonicalize_bcp47_language_tag_string, canonicalize_language_tag_string,
    maximize_language_tag_string, minimize_language_tag_favor_script_string,
    minimize_language_tag_string,
};

// ============================================================================
// 1. Zero-cost memory layout, version constants, and compile-time `const` validation / resolution
// ============================================================================

const CONST_VALID_TAG: &ValidLanguageTagStr = match const_parse_language_tag("zh-Hans-CN") {
    Ok(tag) => match validate_language_tag_ref(tag) {
        Ok(valid) => valid,
        Err(_) => panic!("zh-Hans-CN must be CLDR 49.1 valid"),
    },
    Err(_) => panic!("zh-Hans-CN must be canonical"),
};

const CONST_VALID_TAG_OWNED: ValidLanguageTag = match parse_language_tag("zh-Hans-CN") {
    Ok(tag) => match validate_language_tag_fixed(tag) {
        Ok(valid) => valid,
        Err(_) => panic!("zh-Hans-CN must be CLDR 49.1 valid"),
    },
    Err(_) => panic!("zh-Hans-CN must be canonical"),
};

const CONST_VALID_CORE: ValidCoreTag = {
    let Ok(lang) = parse_language("zh") else {
        panic!("zh")
    };
    let Ok(script) = parse_script("Hant") else {
        panic!("Hant")
    };
    let Ok(region) = parse_region("TW") else {
        panic!("TW")
    };
    match validate_core_tag(CoreTag::new(lang, Some(script), Some(region))) {
        Ok(v) => v,
        Err(_) => panic!("zh-Hant-TW core must be valid"),
    }
};

const CONST_MAX_ZH_TW: CoreTag = maximize_core_tag(match CoreTag::parse("zh-TW") {
    Ok(v) => v,
    Err(_) => panic!("zh-TW"),
});

const CONST_MIN_ZH_HANT_TW: CoreTag = minimize_core_tag(CONST_MAX_ZH_TW);

const CONST_RESOLVED_CORE: ResolvedCoreTag =
    ResolvedCoreTag::from_core_tag(match CoreTag::parse("zh-TW") {
        Ok(v) => v,
        Err(_) => panic!("zh-TW"),
    });

#[test]
fn layout_metadata_and_const_eval_invariants() {
    assert_eq!(CLDR_VERSION, "49.1");
    assert_eq!(IANA_REGISTRY_DATE, "2026-12-19");

    assert_eq!(size_of::<ValidLanguageTag>(), 32);
    assert_eq!(size_of::<ValidCoreTag>(), 17);
    assert_eq!(size_of::<ValidLanguage>(), 8);
    assert_eq!(size_of::<ValidScript>(), 4);
    assert_eq!(size_of::<ValidRegion>(), 3);
    assert_eq!(size_of::<ValidVariant>(), 8);

    assert_eq!(CONST_VALID_TAG.as_str(), "zh-Hans-CN");
    assert_eq!(CONST_VALID_TAG_OWNED.as_str(), "zh-Hans-CN");
    assert_eq!(CONST_VALID_CORE.as_inner().language().as_str(), "zh");
    assert_eq!(CONST_MAX_ZH_TW, CoreTag::parse("zh-Hant-TW").unwrap());
    assert_eq!(CONST_MIN_ZH_HANT_TW, CoreTag::parse("zh-TW").unwrap());
    assert_eq!(
        CONST_RESOLVED_CORE
            .effective_script()
            .as_ref()
            .map(RefinedStrExt::as_str),
        Some("Hant")
    );

    let en = const_parse_language("en").expect("en");
    assert!(validate_language_ref(en).is_ok());
    assert!(validate_language_fixed(parse_language("en").unwrap()).is_ok());
    let hans = const_parse_script("Hans").expect("Hans");
    assert!(validate_script_ref(hans).is_ok());
    let cn = const_parse_region("CN").expect("CN");
    assert!(validate_region_ref(cn).is_ok());
}

// ============================================================================
// 2. Read-only `SubtagValidityStatus` queries
// ============================================================================

#[test]
fn subtag_validity_status_lang_and_script() {
    assert_eq!(
        language_validity_status(&parse_language("en").unwrap()),
        Some(SubtagValidityStatus::Regular)
    );
    assert_eq!(
        language_validity_status(&parse_language("mul").unwrap()),
        Some(SubtagValidityStatus::Special)
    );
    assert_eq!(
        language_validity_status(&parse_language("und").unwrap()),
        Some(SubtagValidityStatus::Unknown)
    );
    assert_eq!(
        language_validity_status(&parse_language("iw").unwrap()),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(
        language_validity_status(&parse_language("qaa").unwrap()),
        Some(SubtagValidityStatus::Reserved)
    );
    assert_eq!(
        language_validity_status(&parse_language("qga").unwrap()),
        Some(SubtagValidityStatus::PrivateUse)
    );
    assert_eq!(
        language_validity_status(&parse_language("zzz").unwrap()),
        None
    );

    assert_eq!(
        script_validity_status(&parse_script("Hans").unwrap()),
        Some(SubtagValidityStatus::Regular)
    );
    assert_eq!(
        script_validity_status(&parse_script("Zsye").unwrap()),
        Some(SubtagValidityStatus::Special)
    );
    assert_eq!(
        script_validity_status(&parse_script("Zyyy").unwrap()),
        Some(SubtagValidityStatus::Special)
    );
    assert_eq!(
        script_validity_status(&parse_script("Zzzz").unwrap()),
        Some(SubtagValidityStatus::Unknown)
    );
    assert_eq!(
        script_validity_status(&parse_script("Qaai").unwrap()),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(
        script_validity_status(&parse_script("Qaaa").unwrap()),
        Some(SubtagValidityStatus::Reserved)
    );
    assert_eq!(
        script_validity_status(&parse_script("Qaaq").unwrap()),
        Some(SubtagValidityStatus::PrivateUse)
    );
    assert_eq!(script_validity_status(&parse_script("Xxxx").unwrap()), None);
}

#[test]
fn subtag_validity_status_region_variant_subdivision() {
    assert_eq!(
        region_validity_status(&parse_region("CN").unwrap()),
        Some(SubtagValidityStatus::Regular)
    );
    assert_eq!(
        region_validity_status(&parse_region("XA").unwrap()),
        Some(SubtagValidityStatus::Special)
    );
    assert_eq!(
        region_validity_status(&parse_region("419").unwrap()),
        Some(SubtagValidityStatus::Macroregion)
    );
    assert_eq!(
        region_validity_status(&parse_region("001").unwrap()),
        Some(SubtagValidityStatus::Macroregion)
    );
    assert_eq!(
        region_validity_status(&parse_region("EU").unwrap()),
        Some(SubtagValidityStatus::Macroregion)
    );
    assert_eq!(
        region_validity_status(&parse_region("ZZ").unwrap()),
        Some(SubtagValidityStatus::Unknown)
    );
    assert_eq!(
        region_validity_status(&parse_region("CS").unwrap()),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(
        region_validity_status(&parse_region("SU").unwrap()),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(
        region_validity_status(&parse_region("AA").unwrap()),
        Some(SubtagValidityStatus::Reserved)
    );
    assert_eq!(
        region_validity_status(&parse_region("XC").unwrap()),
        Some(SubtagValidityStatus::PrivateUse)
    );
    assert_eq!(region_validity_status(&parse_region("000").unwrap()), None);

    assert_eq!(
        variant_validity_status(&parse_variant("oxendict").unwrap()),
        Some(SubtagValidityStatus::Regular)
    );
    assert_eq!(
        variant_validity_status(&parse_variant("heploc").unwrap()),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(
        variant_validity_status(&parse_variant("polytoni").unwrap()),
        None
    );
    assert_eq!(
        variant_validity_status(&parse_variant("19999999").unwrap()),
        None
    );
    assert_eq!(
        subdivision_validity_status("usca"),
        Some(SubtagValidityStatus::Regular)
    );
    assert_eq!(
        subdivision_validity_status("uszzzz"),
        Some(SubtagValidityStatus::Unknown)
    );
    assert_eq!(
        subdivision_validity_status("fi01"),
        Some(SubtagValidityStatus::Deprecated)
    );
    assert_eq!(subdivision_validity_status("xx99"), None);

    assert!(SubtagValidityStatus::Regular.is_valid_modern());
    assert!(SubtagValidityStatus::Special.is_valid_modern());
    assert!(SubtagValidityStatus::Unknown.is_valid_modern());
    assert!(SubtagValidityStatus::Macroregion.is_valid_modern());
    assert!(!SubtagValidityStatus::Deprecated.is_valid_modern());
    assert!(!SubtagValidityStatus::PrivateUse.is_valid_modern());
    assert!(!SubtagValidityStatus::Reserved.is_valid_modern());
}

// ============================================================================
// 3. Strict modern registry validation and exact `DiagnosticSpan` reporting (including `-u-sd-` region consistency)
// ============================================================================

#[test]
fn valid_acceptance_and_component_validators() {
    let valid_samples = [
        "zh-Hans-CN",
        "es-419",
        "en-XA",
        "mul-Zyyy",
        "und",
        "sl-1994-biske-rozaj",
        "en-u-ca-islamic-civil-dx-laoo-thai-kn-kr-digit-latn-others-rg-uszzzz-sd-usca",
        // Explicit region matching `-u-sd-` is valid; `-u-rg-` override may differ from explicit region.
        "en-GB-u-sd-gbsct",
        "en-US-u-rg-gbzzzz",
        "ja-a-foo-t-en-latn-us-m0-bgn-x0-custom-x-bar",
    ];
    for s in valid_samples {
        let parsed = parse_language_tag_fixed::<128>(s).unwrap_or_else(|e| panic!("{s}: {e}"));
        let validated = validate_language_tag(parsed).unwrap_or_else(|e| panic!("{s}: {e}"));
        assert_eq!(validated.as_str(), s);
        assert!(validate_language_tag_ref(validated.as_inner().as_view()).is_ok());
    }

    assert!(validate_language(parse_language("zh").unwrap()).is_ok());
    assert!(validate_script(parse_script("Hans").unwrap()).is_ok());
    assert!(validate_region(parse_region("CN").unwrap()).is_ok());
    assert!(validate_variant(parse_variant("fonipa").unwrap()).is_ok());
    assert!(validate_unicode_key(parse_unicode_key("ca").unwrap()).is_ok());
    assert!(validate_unicode_key(parse_unicode_key("kh").unwrap()).is_err());
    assert!(
        validate_unicode_extension(parse_unicode_extension("u-ca-gregory-kn").unwrap()).is_ok()
    );
    assert!(validate_transform_key(parse_transform_key("m0").unwrap()).is_ok());
    assert!(
        validate_transform_extension(parse_transform_extension("t-en-m0-bgn").unwrap()).is_ok()
    );
    assert!(validate_language_id(parse_language_id("zh-Hans-CN").unwrap()).is_ok());
    assert!(validate_core_tag(CoreTag::parse("iw-CS").unwrap()).is_err());
}

#[test]
fn invalid_tags_exact_error_kinds_and_spans() {
    let invalid_cases: &[(&str, ValidationErrorKind, usize, usize)] = &[
        ("zzz", ValidationErrorKind::UnknownLanguage, 0, 3),
        ("iw", ValidationErrorKind::DeprecatedLanguage, 0, 2),
        ("qaa", ValidationErrorKind::ReservedLanguage, 0, 3),
        ("qga", ValidationErrorKind::PrivateUseLanguage, 0, 3),
        ("en-Qaai", ValidationErrorKind::DeprecatedScript, 3, 7),
        ("en-Qaaa", ValidationErrorKind::ReservedScript, 3, 7),
        ("en-Qaaq", ValidationErrorKind::PrivateUseScript, 3, 7),
        ("en-Xxxx", ValidationErrorKind::UnknownScript, 3, 7),
        ("sr-CS", ValidationErrorKind::DeprecatedRegion, 3, 5),
        ("en-AA", ValidationErrorKind::ReservedRegion, 3, 5),
        ("en-XC", ValidationErrorKind::PrivateUseRegion, 3, 5),
        ("en-000", ValidationErrorKind::UnknownRegion, 3, 6),
        ("ja-heploc", ValidationErrorKind::DeprecatedVariant, 3, 9),
        ("el-polytoni", ValidationErrorKind::UnknownVariant, 3, 11),
        ("en-19999999", ValidationErrorKind::UnknownVariant, 3, 11),
        (
            "en-u-attr-ca-gregory",
            ValidationErrorKind::UnknownUnicodeAttribute,
            5,
            9,
        ),
    ];

    for &(input, expected_kind, start, end) in invalid_cases {
        let parsed = parse_language_tag_fixed::<64>(input).expect("syntactically canonical");
        let err = validate_language_tag(parsed).expect_err(input);
        assert_eq!(err.kind, expected_kind, "case `{input}`");
        assert_eq!(
            err.span,
            Some(DiagnosticSpan::new(DiagnosticOrigin::Input, start, end)),
            "span mismatch for `{input}`"
        );
    }
}

#[test]
fn invalid_extension_tags_exact_error_kinds_and_spans() {
    let invalid_cases: &[(&str, ValidationErrorKind, usize, usize)] = &[
        ("en-u-zz-foo", ValidationErrorKind::UnknownUnicodeKey, 5, 7),
        ("en-u-kh", ValidationErrorKind::DeprecatedUnicodeKey, 5, 7),
        ("en-u-ca", ValidationErrorKind::InvalidUnicodeValue, 5, 7),
        (
            "en-u-ca-islamicc",
            ValidationErrorKind::DeprecatedUnicodeValue,
            8,
            16,
        ),
        (
            "en-u-ca-bogus",
            ValidationErrorKind::InvalidUnicodeValue,
            8,
            13,
        ),
        (
            "en-u-sd-uszzzz",
            ValidationErrorKind::InvalidUnicodeValue,
            8,
            14,
        ),
        // UTS #35 §3.6.5.1: explicit region conflicts with `-u-sd-` subdivision region prefix.
        (
            "en-CA-u-sd-gbsct",
            ValidationErrorKind::SubdivisionRegionMismatch,
            11,
            16,
        ),
        (
            "en-001-u-sd-gbsct",
            ValidationErrorKind::SubdivisionRegionMismatch,
            12,
            17,
        ),
        (
            "en-u-sd-fi01",
            ValidationErrorKind::DeprecatedUnicodeValue,
            8,
            12,
        ),
        (
            "en-u-rg-fi01",
            ValidationErrorKind::DeprecatedUnicodeValue,
            8,
            12,
        ),
        // Deprecated script codes inside `-u-dx-` / `-u-kr-` report `DeprecatedUnicodeValue`.
        (
            "en-u-dx-qaai",
            ValidationErrorKind::DeprecatedUnicodeValue,
            8,
            12,
        ),
        (
            "en-u-kr-qaai-latn",
            ValidationErrorKind::DeprecatedUnicodeValue,
            8,
            12,
        ),
        (
            "en-u-kr-latn-latn",
            ValidationErrorKind::DuplicateUnicodeValueSubtag,
            13,
            17,
        ),
        (
            "en-u-dx-thai-thai",
            ValidationErrorKind::DuplicateUnicodeValueSubtag,
            13,
            17,
        ),
        ("en-t-iw", ValidationErrorKind::DeprecatedLanguage, 5, 7),
        (
            "en-t-z9-foo",
            ValidationErrorKind::UnknownTransformKey,
            5,
            7,
        ),
        (
            "en-t-m0-bogus",
            ValidationErrorKind::InvalidTransformValue,
            8,
            13,
        ),
    ];

    for &(input, expected_kind, start, end) in invalid_cases {
        let parsed = parse_language_tag_fixed::<64>(input).expect("syntactically canonical");
        let err = validate_language_tag(parsed).expect_err(input);
        assert_eq!(err.kind, expected_kind, "case `{input}`");
        assert_eq!(
            err.span,
            Some(DiagnosticSpan::new(DiagnosticOrigin::Input, start, end)),
            "span mismatch for `{input}`"
        );
    }
}

// ============================================================================
// 4. Monotonic inheritance (including `ValidLanguageId` ⊂ `ValidLanguageTag`) and combinator interop
// ============================================================================

fn accept_any_valid_tag(tag: &(impl ?Sized + HasValidLanguageTag)) -> &str {
    tag.language().as_str()
}

fn accept_any_valid_region(region: &(impl ?Sized + HasValidRegion)) -> &str {
    region.as_str()
}

#[test]
fn monotonic_inheritance_and_combinator_interop() {
    type ValidTagWithRegion = Subset<then!(GetRegion, IsSome), ValidLanguageTag>;

    let valid = validate_language_tag(parse_language_tag("zh-Hant-TW-u-ca-roc").unwrap()).unwrap();
    assert_eq!(accept_any_valid_tag(&valid), "zh");
    assert_eq!(accept_any_valid_tag(valid.as_view()), "zh");

    // Verify `ValidLanguageId` -> `ValidLanguageTag` monotonic inheritance.
    let valid_id = validate_language_id(parse_language_id("zh-Hant-TW").unwrap()).unwrap();
    assert_eq!(accept_any_valid_tag(&valid_id), "zh");

    let region = validate_region(parse_region("TW").unwrap()).unwrap();
    assert_eq!(accept_any_valid_region(&region), "TW");

    let with_region = ValidTagWithRegion::try_from_val(valid).expect("has region TW");
    assert_eq!(accept_any_valid_tag(&with_region), "zh");
    assert_eq!(with_region.region().map(RefinedStrExt::as_str), Some("TW"));
    assert!(with_region.unicode_extension().is_some());

    let matcher = StructuralMatcher::new();
    let available = [
        validate_language_tag(parse_language_tag("zh-Hans-CN").unwrap()).unwrap(),
        validate_language_tag(parse_language_tag("zh-Hant-TW").unwrap()).unwrap(),
    ];
    let best = matcher
        .select_best(&with_region, &available)
        .expect("should match zh-Hant-TW");
    assert_eq!(best.candidate_index, 1);

    let chain_len = structural_fallback_chain(&with_region).count();
    assert!(chain_len >= 3);

    let range = parse_basic_language_range("zh-Hant-TW").unwrap();
    let lookup = basic_lookup(&[range], &available).expect("lookup hit");
    assert_eq!(lookup.as_str(), "zh-Hant-TW");
}

// ============================================================================
// 5. IANA advisory variant `Prefix` diagnostics (including filtering legacy `sgn-ase` prefixes)
// ============================================================================

#[test]
fn iana_variant_prefix_advisory_diagnostics() {
    let ok1 = parse_language_tag("sl-1994-biske-rozaj").unwrap();
    assert_eq!(inspect_variant_prefixes(&ok1).count(), 0);

    let ok2 = parse_language_tag("ja-Latn-hepburn").unwrap();
    assert_eq!(inspect_variant_prefixes(&ok2).count(), 0);

    let no_vars = parse_language_tag("zh-Hans-CN").unwrap();
    let mut empty_iter = inspect_variant_prefixes(&no_vars);
    assert!(empty_iter.next().is_none());
    assert!(empty_iter.next().is_none());

    let bad1 = parse_language_tag("en-biske").unwrap();
    let mut issues1 = inspect_variant_prefixes(&bad1);
    let first1 = issues1.next().expect("biske should warn");
    assert_eq!(first1.variant, "biske");
    assert!(first1.recommended_prefixes.contains(&"sl-rozaj"));
    assert!(issues1.next().is_none());

    let bad2 = parse_language_tag("ja-hepburn").unwrap();
    let mut issues2 = inspect_variant_prefixes(&bad2);
    let first2 = issues2.next().expect("hepburn without Latn should warn");
    assert_eq!(first2.variant, "hepburn");
    assert!(first2.recommended_prefixes.contains(&"ja-Latn"));
    assert!(issues2.next().is_none());

    // `blasl` recommended prefixes retain only modern `"ase"`, excluding RFC 5646 legacy extlang `"sgn-ase"`.
    let bad3 = parse_language_tag("en-blasl").unwrap();
    let first3 = inspect_variant_prefixes(&bad3).next().expect("blasl warn");
    assert_eq!(first3.recommended_prefixes, &["ase"]);
}

// ============================================================================
// 6. `ResolvedCoreTag` and `ResolvedLanguageTag` construction-time inference caches (`#[refine(opaque)]`)
// ============================================================================

#[test]
fn resolved_cache_conversions_and_opaque_leibniz_semantics() {
    let zh_tw = ResolvedCoreTag::from(CONST_VALID_CORE);
    assert_eq!(zh_tw.language().as_str(), "zh");
    assert_eq!(CoreTag::from(zh_tw), CONST_VALID_CORE.into_inner());

    let zh_tw_inferred = ResolvedCoreTag::from_core_tag(CoreTag::parse("zh-TW").unwrap());
    assert_eq!(
        zh_tw_inferred.resolved_script(),
        Resolution::Inferred(parse_script("Hant").unwrap())
    );
    assert_eq!(
        zh_tw_inferred.resolved_script().copied(),
        Some(parse_script("Hant").unwrap())
    );
    assert_eq!(
        zh_tw_inferred.resolved_region().into_value(),
        Some(parse_region("TW").unwrap())
    );

    let zh = ResolvedCoreTag::from_core_tag(CoreTag::parse("zh").unwrap());
    assert_eq!(
        zh.resolved_script(),
        Resolution::Inferred(parse_script("Hans").unwrap())
    );
    assert_eq!(
        zh.resolved_region(),
        Resolution::Inferred(parse_region("CN").unwrap())
    );

    let und = ResolvedCoreTag::from_core_tag(CoreTag::UND);
    assert!(und.resolved_script().is_unknown());
    assert!(und.resolved_region().is_unknown());
    assert_eq!(und.effective_script(), None);
    assert_eq!(und.effective_region(), None);

    let und_sentinels = ResolvedCoreTag::from_core_tag(CoreTag::parse("und-Zzzz-ZZ").unwrap());
    assert!(und_sentinels.resolved_script().is_unknown());
    assert!(und_sentinels.resolved_region().is_unknown());

    // `-u-sd-` subdivision region inference + `Deref<Target = LanguageTagStr>` + `From<ValidLanguageTag>`.
    let valid_scot = validate_language_tag(parse_language_tag("en-u-sd-gbsct").unwrap()).unwrap();
    let en_scotland = ResolvedLanguageTag::from(valid_scot);
    assert_eq!(en_scotland.language().as_str(), "en");
    assert_eq!(
        en_scotland
            .subdivision_region_hint()
            .as_ref()
            .map(RefinedStrExt::as_str),
        Some("GB")
    );
    assert_eq!(
        en_scotland.resolved_region(),
        Resolution::Inferred(parse_region("GB").unwrap())
    );
    assert_eq!(
        en_scotland.resolved_script(),
        Resolution::Inferred(parse_script("Latn").unwrap())
    );

    let zh_taipei =
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-u-sd-twtpe").unwrap());
    assert_eq!(
        zh_taipei.resolved_script(),
        Resolution::Inferred(parse_script("Hant").unwrap())
    );
    assert_eq!(
        zh_taipei.resolved_region(),
        Resolution::Inferred(parse_region("TW").unwrap())
    );

    let zh_cn_tpe =
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-CN-u-sd-twtpe").unwrap());
    assert_eq!(
        zh_cn_tpe.resolved_region(),
        Resolution::Explicit(parse_region("CN").unwrap())
    );
    assert_eq!(
        zh_cn_tpe.resolved_script(),
        Resolution::Inferred(parse_script("Hans").unwrap())
    );

    let copy_a = zh_tw_inferred;
    let copy_b = ResolvedCoreTag::from(CoreTag::parse("zh-TW").unwrap());
    assert_eq!(copy_a, copy_b);
    assert_eq!(copy_a.cmp(&zh), core::cmp::Ordering::Greater);

    let tag_copy = en_scotland;
    assert_eq!(tag_copy, en_scotland);
    assert_eq!(tag_copy.as_tag_str().as_str(), "en-u-sd-gbsct");
}

// ============================================================================
// 7. UTS #35 §4.3 Likely Subtags maximize and minimize (bare `und`, sentinel cleanup, unlisted-language isolation)
// ============================================================================

#[test]
fn likely_subtags_maximize_minimize_and_edge_cases() {
    assert_eq!(
        maximize_core_tag(CoreTag::parse("zh-TW").unwrap()),
        CoreTag::parse("zh-Hant-TW").unwrap()
    );
    assert_eq!(
        maximize_core_tag(CoreTag::parse("zh").unwrap()),
        CoreTag::parse("zh-Hans-CN").unwrap()
    );
    assert_eq!(
        maximize_core_tag(CoreTag::parse("und-TW").unwrap()),
        CoreTag::parse("zh-Hant-TW").unwrap()
    );
    assert_eq!(
        maximize_core_tag(CoreTag::parse("zh-Zzzz-SG").unwrap()),
        CoreTag::parse("zh-Hans-SG").unwrap()
    );

    // Bare `und` and `und-Zzzz-ZZ` remain `und`; unknown languages strip sentinels without falling back to `und_*`.
    assert_eq!(maximize_core_tag(CoreTag::UND), CoreTag::UND);
    assert_eq!(
        maximize_core_tag(CoreTag::parse("und-Zzzz-ZZ").unwrap()),
        CoreTag::UND
    );
    assert_eq!(minimize_core_tag(CoreTag::UND), CoreTag::UND);
    assert_eq!(
        maximize_core_tag(CoreTag::parse("zzz-Zzzz-ZZ").unwrap()),
        CoreTag::parse("zzz").unwrap()
    );
    assert_eq!(
        maximize_core_tag(CoreTag::parse("qaa-CN").unwrap()),
        CoreTag::parse("qaa-CN").unwrap()
    );
    assert_eq!(
        minimize_language_tag(&parse_language_tag("und-u-ca-gregory").unwrap())
            .unwrap()
            .as_str(),
        "und-u-ca-gregory"
    );
    assert_eq!(
        maximize_language_tag(&parse_language_tag("ja-t-und-m0-bgn").unwrap())
            .unwrap()
            .as_str(),
        "ja-Jpan-JP-t-und-m0-bgn"
    );

    // Minimize favoring region vs. favoring script.
    let zh_hant_tw = CoreTag::parse("zh-Hant-TW").unwrap();
    assert_eq!(
        minimize_core_tag(zh_hant_tw),
        CoreTag::parse("zh-TW").unwrap()
    );
    assert_eq!(
        minimize_core_tag_favor_script(zh_hant_tw),
        CoreTag::parse("zh-Hant").unwrap()
    );

    let zh_hans_cn = CoreTag::parse("zh-Hans-CN").unwrap();
    assert_eq!(minimize_core_tag(zh_hans_cn), CoreTag::parse("zh").unwrap());
    assert_eq!(
        minimize_core_tag_favor_script(zh_hans_cn),
        CoreTag::parse("zh").unwrap()
    );

    // Official UTS #35 recursive `-t-` maximize and minimize examples.
    let ja_t_it = parse_language_tag("ja-Kana-t-it").unwrap();
    let max_ja = maximize_language_tag(&ja_t_it).unwrap();
    assert_eq!(max_ja.as_str(), "ja-Kana-JP-t-it-latn-it");

    let min_ja = minimize_language_tag(&max_ja).unwrap();
    assert_eq!(min_ja.as_str(), "ja-Kana-t-it");

    let zh_hant = parse_language_tag("zh-Hant").unwrap();
    assert_eq!(minimize_language_tag(&zh_hant).unwrap().as_str(), "zh-TW");
    assert_eq!(
        minimize_language_tag_favor_script(&zh_hant)
            .unwrap()
            .as_str(),
        "zh-Hant"
    );

    let cap_err = maximize_language_tag_fixed::<12>(&ja_t_it).expect_err("12 < 23");
    assert_eq!(cap_err.required, "ja-Kana-JP-t-it-latn-it".len());
    assert_eq!(cap_err.capacity, 12);

    #[cfg(feature = "alloc")]
    {
        assert_eq!(
            maximize_language_tag_string(&ja_t_it).as_str(),
            "ja-Kana-JP-t-it-latn-it"
        );
        assert_eq!(
            minimize_language_tag_string(&max_ja).as_str(),
            "ja-Kana-t-it"
        );
        assert_eq!(
            minimize_language_tag_favor_script_string(&zh_hant).as_str(),
            "zh-Hant"
        );
    }
}

// ============================================================================
// 8. UTS #35 Annex C semantic alias canonicalization (`L > S > R > V` precedence, convergence idempotence, BCP 47 spans & non-ASCII checks)
// ============================================================================

#[test]
fn annex_c_canonicalize_core_modern_priority_and_bcp47_legacy() {
    // Core triple canonicalization entry point.
    assert_eq!(
        canonicalize_core_tag(CoreTag::parse("iw-FX").unwrap()),
        CoreTag::parse("he-FR").unwrap()
    );
    assert_eq!(
        canonicalize_core_tag(CoreTag::parse("sr-CS").unwrap()),
        CoreTag::parse("sr-RS").unwrap()
    );
    assert_eq!(
        canonicalize_core_tag(CoreTag::parse("hy-SU").unwrap()),
        CoreTag::parse("hy-AM").unwrap()
    );
    assert_eq!(
        canonicalize_core_tag(CoreTag::parse("en-Qaai").unwrap()),
        CoreTag::parse("en-Zinh").unwrap()
    );

    // Annex C semantic replacements on canonical modern tags (verifying `L > S > R > V` precedence and `-u-dx`/`-u-kr` script aliases).
    let modern_cases: &[(&str, &str)] = &[
        ("iw-FX", "he-FR"),
        ("cmn-TW", "zh-TW"),
        ("sr-CS", "sr-RS"),
        ("sh", "sr-Latn"),
        ("sh-Cyrl", "sr-Cyrl"),
        ("hy-SU", "hy-AM"),
        ("kk-SU", "kk-KZ"),
        ("en-SU", "en-RU"),
        ("sgn-US", "ase"),
        // `L` takes precedence over single-variant `V`: `hye -> hy` fires before `und_arevmda -> und`, then `hy_arevmda -> hyw`.
        ("hye-arevmda", "hyw"),
        ("nor-bokmal", "nb"),
        ("cmn-hakka", "hak"),
        ("cnr-aaland", "sr-ME"),
        ("en-aaland", "en-AX"),
        ("en-arevmda", "en"),
        ("hy-arevmda", "hyw"),
        ("hy-arevela", "hy"),
        ("und-aaland", "und-AX"),
        ("ja-Latn-fonipa-hepburn-heploc", "ja-Latn-alalc97-fonipa"),
        ("el-polytoni", "el-polyton"),
        ("en-Qaai", "en-Zinh"),
        // `-u-` and `-t-` key/value aliases, `-u-dx`/`-u-kr` script aliases, and `"true"` omission.
        ("en-u-ms-imperial", "en-u-ms-uksystem"),
        ("en-u-ca-islamicc", "en-u-ca-islamic-civil"),
        ("en-u-kb-yes", "en-u-kb"),
        ("en-u-rg-fi01", "en-u-rg-axzzzz"),
        ("en-u-sd-cn11", "en-u-sd-cnbj"),
        ("en-u-dx-qaai", "en-u-dx-zinh"),
        ("en-u-kr-qaai-latn", "en-u-kr-zinh-latn"),
        ("en-u-kr-qaai-zinh", "en-u-kr-zinh"),
        ("en-t-iw-m0-names", "en-t-he-m0-prprname"),
    ];

    for &(input, expected) in modern_cases {
        let parsed =
            parse_language_tag_fixed::<64>(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        let canon = canonicalize_language_tag_fixed::<64>(&parsed)
            .unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(canon.as_str(), expected, "modern canonicalize `{input}`");

        let again = canonicalize_language_tag_fixed::<64>(&canon).unwrap();
        assert_eq!(again.as_str(), expected, "idempotence `{input}`");

        assert!(
            validate_language_tag(canon).is_ok(),
            "canonicalized `{expected}` (from `{input}`) should pass modern validation"
        );
    }

    // Inputs with 14 aliases must converge completely and remain idempotent.
    let multi_alias = parse_language_tag_fixed::<128>(
        "iw-Qaai-FX-aaland-arevela-arevmda-bokmal-hakka-heploc-lojban-nynorsk-polytoni-saaho-xiang",
    )
    .expect("valid syntax");
    let once = canonicalize_language_tag_fixed::<128>(&multi_alias).expect("converge once");
    let twice = canonicalize_language_tag_fixed::<128>(&once).expect("converge twice");
    assert_eq!(once, twice);
    assert_eq!(once.as_str(), "he-Zinh-FR-alalc97-polyton");

    // More than 32 variants must never be silently dropped.
    let mut raw40 = fy_i18n_lang_tag_core::FixedAsciiStr::<300>::new();
    raw40.try_push_str("iw").unwrap();
    for i in 1..=40_u8 {
        let seg = [b'-', b'v', b'a', b'r', b'0' + (i / 10), b'0' + (i % 10)];
        raw40
            .try_push_str(core::str::from_utf8(&seg).unwrap())
            .unwrap();
    }
    let parsed40 = parse_language_tag_fixed::<300>(raw40.as_str()).unwrap();
    let canon40 = canonicalize_language_tag_fixed::<300>(&parsed40).unwrap();
    assert!(canon40.as_str().starts_with("he-var01-"));
    assert!(canon40.as_str().ends_with("-var40"));
    assert_eq!(
        canon40.variant_list().unwrap().as_str().split('-').count(),
        40
    );

    // Default 32-byte entry point and capacity-exceeded error.
    let iw_fx = parse_language_tag("iw-FX").unwrap();
    assert_eq!(canonicalize_language_tag(&iw_fx).unwrap().as_str(), "he-FR");
    let too_small = canonicalize_language_tag_fixed::<4>(&iw_fx).expect_err("4 < 5");
    assert_eq!(too_small.required, 5);
    assert_eq!(too_small.capacity, 4);
}

#[test]
fn annex_c_canonicalize_overflow_variants_order_dedup_and_aliases() {
    // Inputs with > 128 variants remain strictly sorted, deduplicated, and alias-aware in both pure `no_std` and `alloc`:
    // 1) Main tag carries `alalc97`+`heploc` (duplicate after mapping), `baku1926`+`heploc` (inverted order after mapping),
    //    `polytoni` (single variant alias), `arevmda` (multi-field `hy-arevmda -> hyw`), and `aaland` (single-variant region `AX`).
    let mut raw_overflow = fy_i18n_lang_tag_core::FixedAsciiStr::<1200>::new();
    raw_overflow
        .try_push_str("hy-aaland-alalc97-arevmda-baku1926-heploc-polytoni")
        .unwrap();
    for i in 1..=130_u8 {
        let seg = [
            b'-',
            b'v',
            b'a',
            b'r',
            b'0' + (i / 100),
            b'0' + ((i / 10) % 10),
            b'0' + (i % 10),
        ];
        raw_overflow
            .try_push_str(core::str::from_utf8(&seg).unwrap())
            .unwrap();
    }
    let parsed_overflow = parse_language_tag_fixed::<1200>(raw_overflow.as_str()).unwrap();
    let canon_overflow = canonicalize_language_tag_fixed::<1200>(&parsed_overflow).unwrap();
    assert_eq!(canon_overflow.language().as_str(), "hyw");
    assert_eq!(
        canon_overflow.region().map(RefinedStrExt::as_str),
        Some("AX")
    );
    let vars = canon_overflow.variant_list().unwrap().as_str();
    assert!(vars.starts_with("alalc97-baku1926-polyton-var001-"));
    assert!(vars.ends_with("-var130"));
    assert_eq!(vars.split('-').filter(|&v| v == "alalc97").count(), 1);
    assert_eq!(vars.split('-').count(), 133);
    // Idempotence check.
    let canon_overflow_twice = canonicalize_language_tag_fixed::<1200>(&canon_overflow).unwrap();
    assert_eq!(canon_overflow, canon_overflow_twice);

    // 2) `tlang` inside `-t-` with > 128 variants plus inverted `baku1926`+`heploc` and multi-field `hy-arevmda`.
    let mut raw_tlang_overflow = fy_i18n_lang_tag_core::FixedAsciiStr::<1200>::new();
    raw_tlang_overflow
        .try_push_str("en-t-hy-arevmda-baku1926-heploc")
        .unwrap();
    for i in 1..=130_u8 {
        let seg = [
            b'-',
            b'v',
            b'a',
            b'r',
            b'0' + (i / 100),
            b'0' + ((i / 10) % 10),
            b'0' + (i % 10),
        ];
        raw_tlang_overflow
            .try_push_str(core::str::from_utf8(&seg).unwrap())
            .unwrap();
    }
    let parsed_tlang_overflow =
        parse_language_tag_fixed::<1200>(raw_tlang_overflow.as_str()).unwrap();
    let canon_tlang_overflow =
        canonicalize_language_tag_fixed::<1200>(&parsed_tlang_overflow).unwrap();
    assert!(
        canon_tlang_overflow
            .as_str()
            .starts_with("en-t-hyw-alalc97-baku1926-var001-")
    );
    assert!(canon_tlang_overflow.as_str().ends_with("-var130"));
}

#[test]
fn annex_c_bcp47_legacy_and_span_rebasing() {
    let bcp47_cases: &[(&str, &str)] = &[
        ("i-klingon", "tlh"),
        ("i-enochian", "und-x-i-enochian"),
        ("i-default", "en-x-i-default"),
        ("en-GB-oed", "en-GB-oxendict"),
        ("zh-yue", "yue"),
        ("zh-yue-HK", "yue-HK"),
        ("zh-cmn", "zh"),
        ("zh-cmn-Hans", "zh-Hans"),
        ("zh-cmn-TW", "zh-TW"),
        ("zh-cmn-Hans-CN", "zh-Hans-CN"),
        ("x-abc", "und-x-abc"),
        ("IW-fx-u-kb-YES", "he-FR-u-kb"),
    ];
    for &(input, expected) in bcp47_cases {
        let canon =
            canonicalize_bcp47_language_tag(input).unwrap_or_else(|e| panic!("{input}: {e}"));
        assert_eq!(canon.as_str(), expected, "bcp47 canonicalize `{input}`");
    }

    // Exact original-input span rebasing for non-ASCII, NUL bytes, and errors after valid extlang legacy prefix rewrites.
    let non_ascii_legacy = "zh-yue-u-ca-中文";
    let err_zh = match canonicalize_bcp47_language_tag(non_ascii_legacy) {
        Err(TagError::Parse(pe)) => pe,
        other => panic!("must reject non-ASCII in legacy rest, got {other:?}"),
    };
    assert_eq!(err_zh.kind, ParseErrorKind::NonAscii);
    let sp_zh = err_zh.span.expect("span");
    assert_eq!(&non_ascii_legacy[sp_zh.start..sp_zh.end], "中");

    let nul_legacy = "zh-yue-x-\0evil";
    let err_nul = match canonicalize_bcp47_language_tag(nul_legacy) {
        Err(TagError::Parse(pe)) => pe,
        other => panic!("must reject NUL in legacy rest, got {other:?}"),
    };
    assert_eq!(err_nul.kind, ParseErrorKind::NonAscii);
    assert_eq!(
        err_nul.span,
        Some(DiagnosticSpan::new(DiagnosticOrigin::Input, 9, 10))
    );

    let bad_rest_legacy = "zh-yue-u-ca-!";
    let err_bad = match canonicalize_bcp47_language_tag(bad_rest_legacy) {
        Err(TagError::Parse(pe)) => pe,
        other => panic!("must fail on `!`, got {other:?}"),
    };
    let sp_bad = err_bad.span.expect("span");
    assert_eq!(&bad_rest_legacy[sp_bad.start..sp_bad.end], "!");

    let bad_extlang = "zh-cmn-u-ca-!";
    let err_ext = match canonicalize_bcp47_language_tag(bad_extlang) {
        Err(TagError::Parse(pe)) => pe,
        other => panic!("must fail on `!`, got {other:?}"),
    };
    let sp_ext = err_ext.span.expect("span");
    assert_eq!(&bad_extlang[sp_ext.start..sp_ext.end], "!");

    // Valid extlang rules permit trailing modern extensions or private-use subtags.
    assert_eq!(
        canonicalize_bcp47_language_tag("zh-yue-u-ca-gregory")
            .unwrap()
            .as_str(),
        "yue-u-ca-gregory"
    );
    assert_eq!(
        canonicalize_bcp47_language_tag("zh-cmn-Hans-u-ca-chinese")
            .unwrap()
            .as_str(),
        "zh-Hans-u-ca-chinese"
    );

    let shrunk =
        canonicalize_bcp47_language_tag_fixed::<8>("en-u-kb-yes").expect("en-u-kb fits in 8");
    assert_eq!(shrunk.as_str(), "en-u-kb");

    // Strictly enforce RFC 5646 §2.1: all grandfathered whole tags reject trailing extensions or `-x-` private-use subtags.
    for forbidden_grandfathered in [
        "i-klingon-u-ca-gregory",
        "i-klingon-x-foo",
        "i-enochian-u-ca-gregory",
        "i-default-u-ca-gregory",
        "en-GB-oed-u-ca-gregory",
        "sgn-BE-FR-x-foo",
        "no-bok-u-ca-gregory",
        "no-nyn-x-foo",
        "zh-min-u-ca-gregory",
        "zh-min-nan-u-ca-gregory",
    ] {
        assert!(
            canonicalize_bcp47_language_tag(forbidden_grandfathered).is_err(),
            "grandfathered tag with trailing extension must be rejected: `{forbidden_grandfathered}`"
        );
    }

    #[cfg(feature = "alloc")]
    {
        let parsed = parse_language_tag("en-t-iw-m0-names").unwrap();
        assert_eq!(
            canonicalize_language_tag_string(&parsed).as_str(),
            "en-t-he-m0-prprname"
        );
        assert_eq!(
            canonicalize_bcp47_language_tag_string("zh-cmn-Hans-CN-u-ca-islamicc")
                .unwrap()
                .as_str(),
            "zh-Hans-CN-u-ca-islamic-civil"
        );
        let str_err = canonicalize_bcp47_language_tag_string(bad_rest_legacy).expect_err("bad");
        assert_eq!(str_err.span, err_bad.span);
    }
}

// ============================================================================
// 9. Transparent Serde serialization and strict CLDR 49.1 validated deserialization (including `Resolved*` cache rebuild)
// ============================================================================

#[cfg(feature = "serde")]
#[test]
fn valid_and_resolved_serde_roundtrip() {
    let ok: ValidLanguageTag = serde_json::from_str("\"zh-Hans-CN\"").expect("valid JSON tag");
    assert_eq!(ok.as_str(), "zh-Hans-CN");
    assert_eq!(serde_json::to_string(&ok).unwrap(), "\"zh-Hans-CN\"");

    for bad in [
        "\"iw\"",
        "\"zzz\"",
        "\"zh-hans-cn\"",
        "\"en-u-ca\"",
        "\"en-CA-u-sd-gbsct\"",
    ] {
        assert!(
            serde_json::from_str::<ValidLanguageTag>(bad).is_err(),
            "serde must reject {bad}"
        );
    }

    let small: ValidLanguageTag<FixedAsciiStr<16>> =
        serde_json::from_str("\"en-US\"").expect("fits in 16");
    assert_eq!(small.as_str(), "en-US");

    // `ResolvedCoreTag` and `ResolvedLanguageTag` serialize transparently and rebuild opaque inference caches on deserialization.
    let rc: ResolvedCoreTag = serde_json::from_str("\"zh-TW\"").expect("resolved core");
    assert_eq!(serde_json::to_string(&rc).unwrap(), "\"zh-TW\"");
    assert_eq!(
        rc.effective_script().as_ref().map(RefinedStrExt::as_str),
        Some("Hant")
    );

    let rt: ResolvedLanguageTag =
        serde_json::from_str("\"en-u-sd-gbsct\"").expect("resolved language tag");
    assert_eq!(serde_json::to_string(&rt).unwrap(), "\"en-u-sd-gbsct\"");
    assert_eq!(
        rt.effective_region().as_ref().map(RefinedStrExt::as_str),
        Some("GB")
    );
    assert_eq!(
        rt.subdivision_region_hint()
            .as_ref()
            .map(RefinedStrExt::as_str),
        Some("GB")
    );
}

#[test]
fn resolved_cross_carrier_cmp_and_multilayer_borrow_lookup() {
    use fy_i18n_lang_tag_core::LanguageTag;

    let fixed_zh =
        ResolvedLanguageTag::from_language_tag(parse_language_tag("zh-Hans-CN").unwrap());
    let ref_zh = ResolvedLanguageTag::from_language_tag(
        LanguageTag::<&str>::try_from_val("zh-Hans-CN").unwrap(),
    );
    let ref_en =
        ResolvedLanguageTag::from_language_tag(LanguageTag::<&str>::try_from_val("en-US").unwrap());

    // `#[refine(cross_carrier)]` enables boilerplate-free symmetric `==` / `<` across carriers.
    assert_eq!(fixed_zh, ref_zh);
    assert_eq!(ref_zh, fixed_zh);
    assert!(ref_en < fixed_zh);
    assert!(fixed_zh > ref_en);

    #[cfg(feature = "alloc")]
    {
        extern crate alloc;
        use alloc::collections::BTreeSet;
        use alloc::string::String;
        use fy_i18n_lang_tag_core::{const_parse_language_tag, parse_language_tag_string};

        let owned_zh = ResolvedLanguageTag::from_language_tag(
            parse_language_tag_string("zh-Hans-CN").unwrap(),
        );
        assert_eq!(fixed_zh, owned_zh);
        assert_eq!(owned_zh, ref_zh);

        // `ResolvedLanguageTag` supports zero-allocation lookup by `&str` and `&LanguageTagStr`.
        let mut resolved_set: BTreeSet<ResolvedLanguageTag> = BTreeSet::new();
        resolved_set.insert(fixed_zh);
        assert!(resolved_set.contains("zh-Hans-CN"));
        assert!(resolved_set.contains(const_parse_language_tag("zh-Hans-CN").unwrap()));
        assert!(!resolved_set.contains("en-US"));

        // `ResolvedCoreTag` supports zero-allocation lookup by `&CoreTag`.
        let core = CoreTag::parse("zh-Hans-CN").unwrap();
        let mut core_set: BTreeSet<ResolvedCoreTag> = BTreeSet::new();
        core_set.insert(ResolvedCoreTag::from_core_tag(core));
        assert!(core_set.contains(&core));

        // Two-layer nested stack carrier `ValidLanguageTag` (`FixedAsciiStr<32>`) supports lookup by `&str`, `&LanguageTagStr`, and `&ValidLanguageTagStr`.
        let tag_str = const_parse_language_tag("zh-Hans-CN").unwrap();
        let valid_ref = validate_language_tag_ref(tag_str).unwrap();
        let valid_zh = validate_language_tag(parse_language_tag("zh-Hans-CN").unwrap()).unwrap();
        let mut valid_set: BTreeSet<ValidLanguageTag> = BTreeSet::new();
        valid_set.insert(valid_zh);
        assert!(valid_set.contains("zh-Hans-CN"));
        assert!(valid_set.contains(tag_str));
        assert!(valid_set.contains(valid_ref));

        // Two-layer nested heap carrier `ValidLanguageTag<String>` supports the same three-layer lookup.
        let mut valid_str_set: BTreeSet<ValidLanguageTag<String>> = BTreeSet::new();
        let valid_owned = ValidLanguageTag::<String>::try_from_val(
            parse_language_tag_string("zh-Hans-CN").unwrap(),
        )
        .unwrap();
        valid_str_set.insert(valid_owned);
        assert!(valid_str_set.contains("zh-Hans-CN"));
        assert!(valid_str_set.contains(tag_str));
        assert!(valid_str_set.contains(valid_ref));
    }
}
