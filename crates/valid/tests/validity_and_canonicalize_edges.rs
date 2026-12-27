//! Full-path integration tests for `fy-i18n-lang-tag-valid`: component-level registry validation, predicates, inference caches, `canonicalize` boundaries, and knowledge matcher options.

#![forbid(unsafe_code)]

#[cfg(feature = "alloc")]
extern crate alloc;

use fy_i18n_lang_tag_core::fy_refine::prelude::*;
use fy_i18n_lang_tag_core::{
    CoreTag, DiagnosticOrigin, DiagnosticSpan, FixedAsciiStr, LanguageMatcher, LanguageTag,
    LanguageTagStr, RefinedStrExt, VariantList, const_parse_language, const_parse_language_id,
    const_parse_language_tag, const_parse_region, const_parse_script,
    const_parse_transform_extension, const_parse_transform_key, const_parse_unicode_extension,
    const_parse_unicode_key, const_parse_variant, parse_language, parse_language_id,
    parse_language_tag, parse_language_tag_fixed, parse_region, parse_script,
    parse_transform_extension, parse_transform_key, parse_unicode_extension, parse_unicode_key,
    parse_variant,
};
use fy_i18n_lang_tag_valid::{
    IsValidCoreTag, IsValidLanguage, IsValidLanguageId, IsValidLanguageTag, IsValidRegion,
    IsValidScript, IsValidTransformExtension, IsValidTransformKey, IsValidUnicodeExtension,
    IsValidUnicodeKey, IsValidVariant, IsValidVariantList, KnowledgeMatcher, Resolution,
    ResolvedCoreTag, ResolvedLanguageTag, ValidCoreTag, ValidLanguage, ValidLanguageId,
    ValidLanguageTag, ValidRegion, ValidScript, ValidTransformExtension, ValidTransformKey,
    ValidUnicodeExtension, ValidUnicodeKey, ValidVariant, ValidVariantList, ValidationError,
    ValidationErrorKind, canonicalize_bcp47_language_tag_fixed, canonicalize_language_tag_fixed,
    maximize_language_tag_fixed, minimize_language_tag_favor_script_fixed,
    minimize_language_tag_fixed, validate_core_tag, validate_language_id_fixed,
    validate_language_id_ref, validate_script_fixed, validate_transform_extension,
    validate_transform_extension_fixed, validate_transform_extension_ref,
    validate_transform_key_fixed, validate_transform_key_ref, validate_unicode_extension,
    validate_unicode_extension_fixed, validate_unicode_extension_ref, validate_unicode_key_fixed,
    validate_unicode_key_ref, validate_variant_fixed, validate_variant_list,
    validate_variant_list_fixed, validate_variant_list_ref, validate_variant_ref,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_valid::{
    canonicalize_bcp47_language_tag_string, canonicalize_language_tag_string,
};

// ============================================================================
// 1. All 12 `IsValid*` refinement predicates and component-level `validate_*` / `*_fixed` / `*_ref`
// ============================================================================

#[test]
fn all_12_validity_predicates_and_component_validators() {
    // Exercise positive and negative paths of all 12 `IsValid*` predicates directly via `Subset::try_from_val` / `try_from_ref`.
    assert!(Subset::<IsValidLanguage, _>::try_from_val(parse_language("zh").unwrap()).is_ok());
    assert!(Subset::<IsValidLanguage, _>::try_from_val(parse_language("iw").unwrap()).is_err());

    assert!(Subset::<IsValidScript, _>::try_from_val(parse_script("Hans").unwrap()).is_ok());
    assert!(Subset::<IsValidScript, _>::try_from_val(parse_script("Qaai").unwrap()).is_err());

    assert!(Subset::<IsValidRegion, _>::try_from_val(parse_region("CN").unwrap()).is_ok());
    assert!(Subset::<IsValidRegion, _>::try_from_val(parse_region("CS").unwrap()).is_err());

    assert!(Subset::<IsValidVariant, _>::try_from_val(parse_variant("fonipa").unwrap()).is_ok());
    assert!(Subset::<IsValidVariant, _>::try_from_val(parse_variant("heploc").unwrap()).is_err());

    let vl_ok =
        VariantList::try_from_val(FixedAsciiStr::<32>::try_from_str("1994-biske-rozaj").unwrap())
            .unwrap();
    let vl_bad =
        VariantList::try_from_val(FixedAsciiStr::<32>::try_from_str("1994-heploc").unwrap())
            .unwrap();
    assert!(Subset::<IsValidVariantList, _>::try_from_val(vl_ok).is_ok());
    assert!(Subset::<IsValidVariantList, _>::try_from_val(vl_bad).is_err());
    assert!(validate_variant_list(vl_ok).is_ok());
    assert!(validate_variant_list_fixed(vl_ok).is_ok());
    assert_eq!(
        validate_variant_list_ref(vl_bad.as_view())
            .unwrap_err()
            .kind,
        ValidationErrorKind::DeprecatedVariant
    );

    assert!(Subset::<IsValidUnicodeKey, _>::try_from_val(parse_unicode_key("ca").unwrap()).is_ok());
    assert!(
        Subset::<IsValidUnicodeKey, _>::try_from_val(parse_unicode_key("kh").unwrap()).is_err()
    );
    assert!(validate_unicode_key_fixed(parse_unicode_key("ca").unwrap()).is_ok());
    assert_eq!(
        validate_unicode_key_ref(const_parse_unicode_key("zz").unwrap())
            .unwrap_err()
            .kind,
        ValidationErrorKind::UnknownUnicodeKey
    );

    let u_ok = parse_unicode_extension("u-ca-gregory-kn").unwrap();
    let u_bad = parse_unicode_extension("u-ca-islamicc").unwrap();
    assert!(Subset::<IsValidUnicodeExtension, _>::try_from_val(u_ok).is_ok());
    assert!(Subset::<IsValidUnicodeExtension, _>::try_from_val(u_bad).is_err());
    assert!(validate_unicode_extension_fixed(u_ok).is_ok());
    assert!(validate_unicode_extension_ref(const_parse_unicode_extension("u-kn").unwrap()).is_ok());

    assert!(
        Subset::<IsValidTransformKey, _>::try_from_val(parse_transform_key("m0").unwrap()).is_ok()
    );
    assert!(
        Subset::<IsValidTransformKey, _>::try_from_val(parse_transform_key("z9").unwrap()).is_err()
    );
    assert!(validate_transform_key_fixed(parse_transform_key("m0").unwrap()).is_ok());
    assert_eq!(
        validate_transform_key_ref(const_parse_transform_key("z9").unwrap())
            .unwrap_err()
            .kind,
        ValidationErrorKind::UnknownTransformKey
    );

    let t_ok = parse_transform_extension("t-en-latn-us-m0-bgn-x0-priv").unwrap();
    let t_bad = parse_transform_extension("t-en-m0-names").unwrap();
    assert!(Subset::<IsValidTransformExtension, _>::try_from_val(t_ok).is_ok());
    assert!(Subset::<IsValidTransformExtension, _>::try_from_val(t_bad).is_err());
    assert!(validate_transform_extension_fixed(t_ok).is_ok());
    assert_eq!(
        validate_transform_extension_ref(const_parse_transform_extension("t-en-m0-names").unwrap())
            .unwrap_err()
            .kind,
        ValidationErrorKind::InvalidTransformValue
    );

    let id_ok = parse_language_id("zh-Hans-CN").unwrap();
    let id_bad = parse_language_id("iw-Qaai-CS").unwrap();
    assert!(Subset::<IsValidLanguageId, _>::try_from_val(id_ok).is_ok());
    assert!(Subset::<IsValidLanguageId, _>::try_from_val(id_bad).is_err());
    assert!(validate_language_id_fixed(id_ok).is_ok());
    assert!(validate_language_id_ref(const_parse_language_id("zh-Hans-CN").unwrap()).is_ok());

    let tag_ok = parse_language_tag("zh-Hans-CN").unwrap();
    let tag_bad = parse_language_tag("iw-CN").unwrap();
    assert!(Subset::<IsValidLanguageTag, _>::try_from_val(tag_ok).is_ok());
    assert!(Subset::<IsValidLanguageTag, _>::try_from_val(tag_bad).is_err());

    let core_ok = CoreTag::parse("zh-Hans-CN").unwrap();
    let core_bad_script = CoreTag::parse("zh-Qaai-CN").unwrap();
    let core_bad_region = CoreTag::parse("zh-Hans-CS").unwrap();
    assert!(Subset::<IsValidCoreTag, _>::try_from_val(core_ok).is_ok());
    assert!(Subset::<IsValidCoreTag, _>::try_from_val(core_bad_script).is_err());
    assert!(Subset::<IsValidCoreTag, _>::try_from_val(core_bad_region).is_err());
}

#[test]
fn validity_type_aliases_and_const_ref_validators() {
    let vl_ok =
        VariantList::try_from_val(FixedAsciiStr::<32>::try_from_str("1994-biske-rozaj").unwrap())
            .unwrap();
    let u_ok = parse_unicode_extension("u-ca-gregory-kn").unwrap();
    let t_ok = parse_transform_extension("t-en-latn-us-m0-bgn-x0-priv").unwrap();
    let id_ok = parse_language_id("zh-Hans-CN").unwrap();
    let core_ok = CoreTag::parse("zh-Hans-CN").unwrap();

    // Verify all type aliases directly accept `try_from_val` validation results.
    let _: ValidLanguage = ValidLanguage::try_from_val(parse_language("en").unwrap()).unwrap();
    let _: ValidScript = validate_script_fixed(parse_script("Latn").unwrap()).unwrap();
    let _: ValidRegion = ValidRegion::try_from_val(parse_region("US").unwrap()).unwrap();
    let _: ValidVariant = validate_variant_fixed(parse_variant("fonipa").unwrap()).unwrap();
    assert!(validate_variant_ref(const_parse_variant("fonipa").unwrap()).is_ok());
    let _: ValidVariantList = validate_variant_list(vl_ok).unwrap();
    let _: ValidUnicodeKey =
        ValidUnicodeKey::try_from_val(parse_unicode_key("ca").unwrap()).unwrap();
    let _: ValidUnicodeExtension = validate_unicode_extension(u_ok).unwrap();
    let _: ValidTransformKey =
        ValidTransformKey::try_from_val(parse_transform_key("m0").unwrap()).unwrap();
    let _: ValidTransformExtension = validate_transform_extension(t_ok).unwrap();
    let _: ValidLanguageId = validate_language_id_fixed(id_ok).unwrap();
    let _: ValidLanguageTag =
        ValidLanguageTag::try_from_val(parse_language_tag("en-US").unwrap()).unwrap();
    let _: ValidCoreTag = validate_core_tag(core_ok).unwrap();
    let _ = (
        const_parse_language("en"),
        const_parse_script("Latn"),
        const_parse_region("US"),
    );
    let _ = const_parse_language_tag("en-US");
}

#[test]
fn validation_check_extension_edge_cases_and_error_rebasing() {
    // 1. Multi-segment `-u-` keys, missing values, invalid indirect types, deprecated reorder / invalid script, and invalid script/region/variant inside `-t-`.
    let u_bad_cases: &[(&str, ValidationErrorKind)] = &[
        ("u-ca-kn", ValidationErrorKind::InvalidUnicodeValue),
        ("u-dx-xxxx", ValidationErrorKind::InvalidUnicodeValue),
        ("u-kr-xxxx", ValidationErrorKind::InvalidUnicodeValue),
        ("u-rg-xx99", ValidationErrorKind::InvalidUnicodeValue),
        ("u-sd-xx99", ValidationErrorKind::InvalidUnicodeValue),
        ("u-vt-0061", ValidationErrorKind::DeprecatedUnicodeKey),
    ];
    for &(input, kind) in u_bad_cases {
        let parsed = parse_unicode_extension(input).unwrap();
        assert_eq!(
            validate_unicode_extension(parsed).unwrap_err().kind,
            kind,
            "u-ext `{input}`"
        );
    }

    let t_bad_cases: &[(&str, ValidationErrorKind)] = &[
        ("t-en-qaai", ValidationErrorKind::DeprecatedScript),
        ("t-en-cs", ValidationErrorKind::DeprecatedRegion),
        ("t-en-000", ValidationErrorKind::UnknownRegion),
        ("t-en-heploc", ValidationErrorKind::DeprecatedVariant),
        ("t-m0-bogus", ValidationErrorKind::InvalidTransformValue),
        ("t-m0-names", ValidationErrorKind::InvalidTransformValue),
    ];
    for &(input, kind) in t_bad_cases {
        let parsed = parse_transform_extension(input).unwrap();
        assert_eq!(
            validate_transform_extension(parsed).unwrap_err().kind,
            kind,
            "t-ext `{input}`"
        );
    }

    // Script/region errors from `CoreTag` validation carry no byte span.
    let err_core = validate_core_tag(CoreTag::parse("en-CS").unwrap()).unwrap_err();
    assert_eq!(err_core.kind, ValidationErrorKind::DeprecatedRegion);
    assert_eq!(err_core.span, None);
    let rebased_none = err_core.rebase(DiagnosticOrigin::Input, 3);
    assert_eq!(rebased_none.span, None);

    // `ValidationError::without_span` and `with_span` constructors.
    let e_span = ValidationError::with_span(
        ValidationErrorKind::UnknownRegion,
        DiagnosticOrigin::Input,
        3,
        5,
    );
    assert_eq!(
        e_span.span,
        Some(DiagnosticSpan::new(DiagnosticOrigin::Input, 3, 5))
    );
    let e_none = ValidationError::without_span(ValidationErrorKind::UnknownRegion);
    assert_eq!(e_none.span, None);
}

// ============================================================================
// 2. Long `canonicalize` paths (>128B BCP 47), `tlang`/`tfield`, and extension interactions
// ============================================================================

#[test]
fn canonicalize_long_bcp47_paths_and_tlang_extension_interactions() {
    // `tlang` combining multi-field alias + script alias + region alias + variant alias + `tfield` alias.
    let complex_t =
        parse_language_tag_fixed::<96>("en-a-foo-t-hy-qaai-su-arevmda-heploc-m0-names-x-priv")
            .unwrap();
    let canon_t = canonicalize_language_tag_fixed::<96>(&complex_t).unwrap();
    assert_eq!(
        canon_t.as_str(),
        "en-a-foo-t-hyw-zinh-am-alalc97-m0-prprname-x-priv"
    );

    // `-u-` attribute pass-through, `-u-kb-yes -> -u-kb` elision, and `-u-dx-`/`-u-kr-` deduplication preserving non-4-letter segments.
    let complex_u = parse_language_tag_fixed::<96>(
        "en-u-attr-dx-qaai-zinh-thai-kb-yes-kr-digit-qaai-zinh-others",
    )
    .unwrap();
    let canon_u = canonicalize_language_tag_fixed::<96>(&complex_u).unwrap();
    assert_eq!(
        canon_u.as_str(),
        "en-u-attr-dx-zinh-thai-kb-kr-digit-zinh-others"
    );

    // BCP 47 inputs exceeding 128 bytes: valid extlang + long private-use, pure modern long tag, and insufficient capacity branch.
    let mut long_yue = FixedAsciiStr::<160>::new();
    long_yue.try_push_str("zh-yue-u-kb-yes-x-").unwrap();
    for _ in 0..16 {
        long_yue.try_push_str("abcdefg-").unwrap();
    }
    long_yue.try_push_str("end").unwrap();
    assert!(long_yue.len() > 128);
    let canon_long_yue = canonicalize_bcp47_language_tag_fixed::<160>(long_yue.as_str()).unwrap();
    assert!(canon_long_yue.as_str().starts_with("yue-u-kb-x-abcdefg-"));

    let mut long_cmn = FixedAsciiStr::<160>::new();
    long_cmn.try_push_str("zh-cmn-TW-u-kb-yes-x-").unwrap();
    for _ in 0..16 {
        long_cmn.try_push_str("abcdefg-").unwrap();
    }
    long_cmn.try_push_str("end").unwrap();
    assert!(long_cmn.len() > 128);
    let canon_long_cmn = canonicalize_bcp47_language_tag_fixed::<160>(long_cmn.as_str()).unwrap();
    assert!(canon_long_cmn.as_str().starts_with("zh-TW-u-kb-x-abcdefg-"));

    // Exact original-input span rebasing for syntax errors in legacy suffixes exceeding 128 bytes.
    let mut long_yue_bad = FixedAsciiStr::<160>::new();
    long_yue_bad.try_push_str("zh-yue-x-").unwrap();
    for _ in 0..16 {
        long_yue_bad.try_push_str("abcdefg-").unwrap();
    }
    long_yue_bad.try_push_str("!").unwrap();
    let bad_offset = long_yue_bad.len() - 1;
    let err_long = canonicalize_bcp47_language_tag_fixed::<160>(long_yue_bad.as_str()).unwrap_err();
    match err_long {
        fy_i18n_lang_tag_core::TagError::Parse(pe) => {
            assert_eq!(
                pe.span,
                Some(DiagnosticSpan::new(
                    DiagnosticOrigin::Input,
                    bad_offset,
                    bad_offset + 1
                ))
            );
        }
        other @ fy_i18n_lang_tag_core::TagError::Capacity(_) => {
            panic!("expected parse error, got {other:?}")
        }
    }

    #[cfg(feature = "alloc")]
    {
        assert_eq!(
            canonicalize_language_tag_string(&complex_t).as_str(),
            canon_t.as_str()
        );
        assert_eq!(
            canonicalize_bcp47_language_tag_string(long_yue.as_str())
                .unwrap()
                .as_str(),
            canon_long_yue.as_str()
        );
        assert_eq!(
            canonicalize_bcp47_language_tag_string(long_cmn.as_str())
                .unwrap()
                .as_str(),
            canon_long_cmn.as_str()
        );
        assert!(canonicalize_bcp47_language_tag_string("i-klingon-u-ca-gregory").is_err());
        assert_eq!(
            canonicalize_bcp47_language_tag_string("zh-cmn-u-ca-!")
                .unwrap_err()
                .span,
            Some(DiagnosticSpan::new(DiagnosticOrigin::Input, 12, 13))
        );
    }
}

// ============================================================================
// 3. `Resolved*` / `Resolution`, `maximize`/`minimize` boundaries, and `KnowledgeMatcher` options
// ============================================================================

#[test]
fn resolved_types_likely_edges_and_knowledge_matcher_options() {
    // All status query methods on `Resolution`.
    let r_exp = Resolution::Explicit(parse_region("CN").unwrap());
    let r_inf = Resolution::Inferred(parse_region("GB").unwrap());
    let r_unk: Resolution<fy_i18n_lang_tag_core::Region> = Resolution::Unknown;
    assert!(r_exp.is_explicit() && !r_exp.is_inferred() && !r_exp.is_unknown());
    assert!(!r_inf.is_explicit() && r_inf.is_inferred() && !r_inf.is_unknown());
    assert!(!r_unk.is_explicit() && !r_unk.is_inferred() && r_unk.is_unknown());
    assert_eq!(r_exp.value().map(RefinedStrExt::as_str), Some("CN"));
    assert_eq!(r_unk.value(), None);
    assert_eq!(r_unk.copied(), None);
    assert_eq!(r_unk.into_value(), None);

    // `AsRef`/`into_tag`/`as_tag`/`Display` on `ResolvedCoreTag` and `ResolvedLanguageTag`.
    let rc = ResolvedCoreTag::from(CoreTag::parse("zh-TW").unwrap());
    assert_eq!(AsRef::<CoreTag>::as_ref(&rc), &rc.core_tag());
    let tag_en = parse_language_tag("en-u-sd-gbsct").unwrap();
    let rt = ResolvedLanguageTag::from(tag_en);
    assert_eq!(rt.as_tag(), &tag_en);
    assert_eq!(AsRef::<str>::as_ref(&rt), "en-u-sd-gbsct");
    assert_eq!(
        AsRef::<LanguageTagStr>::as_ref(&rt).as_str(),
        "en-u-sd-gbsct"
    );
    assert_eq!(LanguageTag::from(rt), tag_en);
    assert_eq!(rt.into_tag(), tag_en);

    // Capacity overflow errors and complex tail preservation for `maximize_language_tag_fixed` / `minimize_language_tag_fixed`.
    let rich =
        parse_language_tag_fixed::<64>("ja-Kana-JP-a-foo-t-it-latn-it-m0-bgn-u-ca-japanese-x-p")
            .unwrap();
    let min_rich = minimize_language_tag_fixed::<64>(&rich).unwrap();
    assert_eq!(
        min_rich.as_str(),
        "ja-Kana-a-foo-t-it-m0-bgn-u-ca-japanese-x-p"
    );
    let min_script = minimize_language_tag_favor_script_fixed::<64>(&rich).unwrap();
    assert_eq!(
        min_script.as_str(),
        "ja-Kana-a-foo-t-it-m0-bgn-u-ca-japanese-x-p"
    );
    assert!(maximize_language_tag_fixed::<10>(&min_rich).is_err());
    assert!(minimize_language_tag_fixed::<10>(&rich).is_err());
    assert!(minimize_language_tag_favor_script_fixed::<10>(&rich).is_err());

    // `KnowledgeMatcher` default construction, getters, `with_ignore_extensions(true)`, and `ResolvedLanguageTag<SmallAscii>`.
    let km = KnowledgeMatcher::default()
        .with_allow_script_mismatch(true)
        .with_ignore_extensions(true);
    assert!(km.allows_script_mismatch());
    assert!(km.ignores_extensions());

    let t_u1 = parse_language_tag("en-GB-u-ca-gregory").unwrap();
    let t_u2 = parse_language_tag("en-GB-u-ca-iso8601").unwrap();
    let s_ignored = km.score(&t_u1, &t_u2).unwrap();
    assert!(s_ignored.extensions.is_exact());
    let s_strict = KnowledgeMatcher::new().score(&t_u1, &t_u2).unwrap();
    assert!(!s_strict.extensions.is_exact());

    #[cfg(feature = "alloc")]
    {
        use alloc::format;
        use fy_i18n_lang_tag_core::parse_language_tag_small;
        use fy_i18n_lang_tag_valid::KnowledgeRegionMatch;

        assert_eq!(format!("{rc}"), "zh-TW");
        assert_eq!(format!("{rt}"), "en-u-sd-gbsct");

        let req_small = ResolvedLanguageTag::from_language_tag(
            parse_language_tag_small("en-u-sd-gbsct").unwrap(),
        );
        let avail_small = [
            ResolvedLanguageTag::from_language_tag(parse_language_tag_small("en-US").unwrap()),
            ResolvedLanguageTag::from_language_tag(parse_language_tag_small("en-AU").unwrap()),
        ];
        let best = KnowledgeMatcher::new()
            .select_best(&req_small, &avail_small)
            .expect("en-AU wins for SmallAscii resolved tag");
        assert_eq!(best.candidate.as_str(), "en-AU");
        assert_eq!(
            best.score.region,
            KnowledgeRegionMatch::SameParentRegion { distance: 2 }
        );
    }
}
