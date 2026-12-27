//! Integration tests for modern UTS #35 language tag refined types, the normalization engine,
//! explicit `O(n + k log k)` workspaces, `LanguageId` subset-of `LanguageTag` monotonic inheritance,
//! `PureFunc` field projections, compositional editing, isolated legacy adapters, and strict/lenient `serde` (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]

use core::cmp::Ordering;
use core::mem::{align_of, size_of};

use fy_refine::func::branch::{IsSome, IsSomeAnd};
use fy_refine::func::len::LenEq;
use fy_refine::subset::Subset;
use fy_refine::then;

#[cfg(any(feature = "alloc", feature = "serde"))]
use fy_i18n_lang_tag_core::FixedAsciiStr;
use fy_i18n_lang_tag_core::{
    CapacityError, CoreTag, DiagnosticOrigin, DiagnosticSpan, ExtensionListExt, GetRegion,
    GetUnicodeExtension, LanguageHeaderExt, LanguageId, LanguageIdExt, LanguageMatcher,
    LanguageTag, LanguageTagExt, LanguageTagStr, NormalizationError, NormalizationSlot, ParseError,
    ParseErrorKind, RawExtensionSingletonStr, RawTransformKeyStr, RawUnicodeKeyStr, RefinedStrExt,
    StructuralMatcher, TagError, TagTailExt, TransformExtensionExt, UnicodeExtensionExt,
    WorkspaceError, basic_filter, basic_lookup, compose_language_tag, compose_language_tag_fixed,
    const_parse_extension_list, const_parse_extension_singleton, const_parse_language_id,
    const_parse_language_tag, const_parse_tag_tail, const_parse_transform_extension,
    const_parse_transform_key, const_parse_unicode_extension, const_parse_unicode_key,
    from_bcp47_language_tag, from_bcp47_language_tag_fixed, from_cldr_language_tag,
    from_cldr_language_tag_fixed, language_id_from_core_tag, language_tag_from_core_tag,
    parse_basic_language_range, parse_extension_list, parse_extension_list_in_workspace,
    parse_extension_singleton, parse_extension_value_subtag, parse_language, parse_language_id,
    parse_language_id_in_workspace, parse_language_tag, parse_language_tag_fixed,
    parse_language_tag_in_workspace, parse_raw_language_tag, parse_region, parse_script,
    parse_tag_tail, parse_tag_tail_in_workspace, parse_transform_extension,
    parse_transform_extension_fixed, parse_transform_extension_in_workspace, parse_transform_key,
    parse_unicode_extension, parse_unicode_extension_fixed, parse_unicode_extension_in_workspace,
    parse_unicode_key, strip_tag_tail, structural_fallback_chain, to_cldr_language_tag,
    to_cldr_language_tag_fixed, with_core_tag, with_tag_tail,
};

#[cfg(feature = "alloc")]
use fy_i18n_lang_tag_core::{
    compose_language_tag_string, from_bcp47_language_tag_string, from_cldr_language_tag_string,
    parse_extension_list_cow, parse_extension_list_string, parse_language_id_arc,
    parse_language_id_box, parse_language_id_cow, parse_language_id_string, parse_language_tag_arc,
    parse_language_tag_box, parse_language_tag_cow, parse_language_tag_string, parse_tag_tail_cow,
    parse_tag_tail_string, parse_transform_extension_cow, parse_transform_extension_string,
    parse_unicode_extension_cow, parse_unicode_extension_string, to_cldr_language_tag_string,
    with_core_tag_string, with_tag_tail_string,
};

const CONST_NORMALIZED_TAG: LanguageTag = match parse_language_tag("ZH-hans-cn-u-kn-true") {
    Ok(v) => v,
    Err(_) => panic!("valid const tag"),
};

const CONST_STRICT_TAG_REF: &LanguageTagStr = match const_parse_language_tag("zh-Hans-CN-u-kn") {
    Ok(v) => v,
    Err(_) => panic!("valid canonical tag ref"),
};

const CONST_FROM_CORE: LanguageTag = language_tag_from_core_tag(CoreTag::new(
    match parse_language("ja") {
        Ok(v) => v,
        Err(_) => panic!("valid lang"),
    },
    None,
    Some(match parse_region("jp") {
        Ok(v) => v,
        Err(_) => panic!("valid region"),
    }),
));

#[test]
fn layout_const_eval_and_strict_canonical_guards() {
    assert_eq!(size_of::<LanguageTag>(), 32);
    assert_eq!(align_of::<LanguageTag>(), 1);
    assert_eq!(size_of::<LanguageId>(), 32);
    assert_eq!(align_of::<LanguageId>(), 1);

    assert_eq!(CONST_NORMALIZED_TAG.as_str(), "zh-Hans-CN-u-kn");
    assert_eq!(CONST_STRICT_TAG_REF.as_str(), "zh-Hans-CN-u-kn");
    assert_eq!(CONST_NORMALIZED_TAG, *CONST_STRICT_TAG_REF);
    assert_eq!(CONST_FROM_CORE.as_str(), "ja-JP");

    // Strict canonical validators reject non-canonical casing, unsorted order, standalone `-u-` `"true"`, and uppercase `-t-` `tlang`.
    assert_eq!(
        const_parse_language_tag("zh-hans-cn")
            .expect_err("non-canonical")
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_language_tag("en-u-co-phonebk-t-zh")
            .expect_err("unsorted ext")
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_unicode_extension("u-kn-true")
            .expect_err("unfolded true")
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_transform_extension("t-zh-Hans")
            .expect_err("uppercase tlang")
            .kind,
        ParseErrorKind::NotCanonical
    );
    assert_eq!(
        const_parse_transform_extension("t-zh-hans-m0-true")
            .expect("t-m0-true is canonical")
            .as_str(),
        "t-zh-hans-m0-true"
    );
    assert_eq!(
        const_parse_unicode_extension("u-true")
            .expect("u-true attribute is canonical")
            .as_str(),
        "u-true"
    );
    assert_eq!(
        const_parse_unicode_extension("u-kn-true-foo")
            .expect("multi-subtag true value is canonical")
            .as_str(),
        "u-kn-true-foo"
    );
    assert_eq!(
        const_parse_language_id("sl-1994-biske-rozaj")
            .expect("sorted variants")
            .as_str(),
        "sl-1994-biske-rozaj"
    );
    assert_eq!(
        const_parse_extension_list("0-aa-t-en-u-ca-iso8601")
            .expect("sorted exts")
            .as_str(),
        "0-aa-t-en-u-ca-iso8601"
    );
    assert_eq!(
        const_parse_tag_tail("1994-u-kn-x-priv")
            .expect("canonical tail")
            .as_str(),
        "1994-u-kn-x-priv"
    );

    // Raw tier preserves original casing and order with zero copies.
    let raw = parse_raw_language_tag("ZH-hans-cn-u-co-phonebk-ca-buddhist").expect("valid raw");
    assert_eq!(raw.as_str(), "ZH-hans-cn-u-co-phonebk-ca-buddhist");
}

#[test]
fn uts35_canonicalization_edge_cases_and_capacity_on_canonical_length() {
    let complex = "EN-latn-us-rozaj-1994-biske-z-ZZ-aa-u-ZZZ-aaa-kn-TRUE-ca-ISLAMIC-CIVIL-co-true-foo-t-ZH-HANS-CN-fonipa-1996-s0-ASCII-m0-TRUE-0-BB-aa-x-ZZ-aa-zz";
    let expected = "en-Latn-US-1994-biske-rozaj-0-bb-aa-t-zh-hans-cn-1996-fonipa-m0-true-s0-ascii-u-aaa-zzz-ca-islamic-civil-co-true-foo-kn-z-zz-aa-x-zz-aa-zz";
    let parsed_fixed = parse_language_tag_fixed::<256>(complex).expect("valid complex tag");
    assert_eq!(parsed_fixed.as_str(), expected);

    let mut ws = [NormalizationSlot::EMPTY; 8];
    let parsed_ws =
        parse_language_tag_in_workspace::<256>(complex, &mut ws).expect("valid complex tag ws");
    assert_eq!(parsed_ws.as_str(), expected);

    assert_eq!(
        parse_language_tag("en-u-true")
            .expect("u-true attr")
            .as_str(),
        "en-u-true"
    );
    assert_eq!(
        parse_language_tag("en-u-true-attr-kn-true-co-true-true")
            .expect("mixed true")
            .as_str(),
        "en-u-attr-true-co-true-true-kn"
    );
    assert_eq!(
        parse_language_tag("en-u-kn-true-foo")
            .expect("kn-true-foo")
            .as_str(),
        "en-u-kn-true-foo"
    );

    // Capacity checks must use the final canonical length rather than raw input length.
    let fit7 = parse_language_tag_fixed::<7>("en-u-kn-true").expect("fits in 7 bytes");
    assert_eq!(fit7.as_str(), "en-u-kn");
    assert_eq!(
        parse_language_tag_fixed::<6>("en-u-kn-true"),
        Err(TagError::Capacity(CapacityError::new(7, 6)))
    );
    assert_eq!(
        parse_language_tag_in_workspace::<7>("en-u-kn-true", &mut [])
            .expect("ws fits in 7")
            .as_str(),
        "en-u-kn"
    );
    assert_eq!(
        parse_language_tag_in_workspace::<6>("en-u-kn-true", &mut []),
        Err(NormalizationError::Capacity(CapacityError::new(7, 6)))
    );
    assert_eq!(
        parse_unicode_extension_fixed::<4>("u-kn-true")
            .expect("u-kn fits in 4")
            .as_str(),
        "u-kn"
    );
}

#[test]
fn component_normalizers_and_workspace_parity() {
    let mut ws = [NormalizationSlot::EMPTY; 8];
    assert_eq!(
        parse_unicode_extension("U-zz1-aa1-kn-TRUE-ca-GREGORY")
            .expect("u ext")
            .as_str(),
        "u-aa1-zz1-ca-gregory-kn"
    );
    assert_eq!(
        parse_unicode_extension_in_workspace::<32>("U-zz1-aa1-kn-TRUE-ca-GREGORY", &mut ws)
            .expect("u ext ws")
            .as_str(),
        "u-aa1-zz1-ca-gregory-kn"
    );
    assert_eq!(
        parse_transform_extension("T-EN-m0-TRUE")
            .expect("short t ext")
            .as_str(),
        "t-en-m0-true"
    );
    assert_eq!(
        parse_transform_extension_fixed::<64>("T-ZH-HANS-CN-fonipa-1996-s0-ASCII-m0-TRUE")
            .expect("t ext 64")
            .as_str(),
        "t-zh-hans-cn-1996-fonipa-m0-true-s0-ascii"
    );
    assert_eq!(
        parse_transform_extension_in_workspace::<64>(
            "T-ZH-HANS-CN-fonipa-1996-s0-ASCII-m0-TRUE",
            &mut [NormalizationSlot::EMPTY; 1]
        ),
        Err(NormalizationError::Workspace(WorkspaceError::new(2, 1)))
    );
    assert_eq!(
        parse_transform_extension_in_workspace::<64>(
            "T-ZH-HANS-CN-fonipa-1996-s0-ASCII-m0-TRUE",
            &mut ws
        )
        .expect("t ext ws")
        .as_str(),
        "t-zh-hans-cn-1996-fonipa-m0-true-s0-ascii"
    );
    assert_eq!(
        parse_extension_list("u-kn-true-a-ZZ-aa-t-EN")
            .expect("ext list")
            .as_str(),
        "a-zz-aa-t-en-u-kn"
    );
    assert_eq!(
        parse_extension_list_in_workspace::<32>("u-kn-true-a-ZZ-aa-t-EN", &mut ws)
            .expect("ext list ws")
            .as_str(),
        "a-zz-aa-t-en-u-kn"
    );
    assert_eq!(
        parse_tag_tail("rozaj-1994-u-kn-true-x-Foo")
            .expect("tail")
            .as_str(),
        "1994-rozaj-u-kn-x-foo"
    );
    assert_eq!(
        parse_tag_tail_in_workspace::<32>("rozaj-1994-u-kn-true-x-Foo", &mut ws)
            .expect("tail ws")
            .as_str(),
        "1994-rozaj-u-kn-x-foo"
    );
    assert_eq!(
        parse_language_id("SL-latn-si-rozaj-1994")
            .expect("lang id")
            .as_str(),
        "sl-Latn-SI-1994-rozaj"
    );
    assert_eq!(
        parse_language_id_in_workspace::<32>("SL-latn-si-rozaj-1994", &mut ws)
            .expect("lang id ws")
            .as_str(),
        "sl-Latn-SI-1994-rozaj"
    );
}

#[test]
fn modern_fast_path_rejections_and_exact_diagnostic_spans() {
    let cases: &[(&str, ParseErrorKind, Option<&str>)] = &[
        ("", ParseErrorKind::EmptyInput, None),
        ("-en", ParseErrorKind::EmptySubtag, Some("-")),
        ("en-", ParseErrorKind::EmptySubtag, Some("")),
        ("en--US", ParseErrorKind::EmptySubtag, Some("-")),
        ("en-\0", ParseErrorKind::NonAscii, Some("\0")),
        // Multi-byte UTF-8 non-ASCII span must cover full char byte boundaries so slicing never panics.
        ("zh-中文", ParseErrorKind::NonAscii, Some("中")),
        // Main fast path rejects legacy compatibility syntax.
        ("en_US", ParseErrorKind::InvalidLanguage, Some("en_US")),
        ("root", ParseErrorKind::InvalidLanguage, Some("root")),
        ("Hans", ParseErrorKind::InvalidLanguage, Some("Hans")),
        ("x-foo", ParseErrorKind::InvalidLanguage, Some("x")),
        ("zh-cmn-Hans-CN", ParseErrorKind::InvalidSubtag, Some("cmn")),
        ("i-klingon", ParseErrorKind::InvalidLanguage, Some("i")),
        // Empty-payload `-u` / `-t` report consistent specific error kinds.
        ("en-u", ParseErrorKind::InvalidUnicodeExtension, Some("u")),
        ("en-t", ParseErrorKind::InvalidTransformExtension, Some("t")),
        // Ordering and duplicate errors.
        ("en-US-Latn", ParseErrorKind::InvalidSubtag, Some("Latn")),
        ("en-Latn-Cyrl", ParseErrorKind::InvalidSubtag, Some("Cyrl")),
        ("en-US-GB", ParseErrorKind::InvalidSubtag, Some("GB")),
        (
            "en-fonipa-FONIPA",
            ParseErrorKind::DuplicateVariant,
            Some("FONIPA"),
        ),
        (
            "en-u-ca-iso8601-U-co-phonebk",
            ParseErrorKind::DuplicateExtensionSingleton,
            Some("U"),
        ),
        (
            "en-u-foo-bar-FOO",
            ParseErrorKind::DuplicateUnicodeAttribute,
            Some("FOO"),
        ),
        (
            "en-u-ca-iso8601-CA-buddhist",
            ParseErrorKind::DuplicateUnicodeKey,
            Some("CA"),
        ),
        (
            "en-t-m0-true-M0-false",
            ParseErrorKind::DuplicateTransformKey,
            Some("M0"),
        ),
        (
            "en-t-en-fonipa-FONIPA",
            ParseErrorKind::DuplicateVariant,
            Some("FONIPA"),
        ),
        (
            "en-t-m0",
            ParseErrorKind::InvalidTransformExtension,
            Some(""),
        ),
        (
            "en-t-m0-s0-ascii",
            ParseErrorKind::InvalidTransformExtension,
            Some("s0"),
        ),
        ("en-a", ParseErrorKind::InvalidExtension, Some("a")),
        ("en-a-b-cd", ParseErrorKind::InvalidExtension, Some("a")),
        ("en-x", ParseErrorKind::InvalidPrivateExtension, Some("x")),
        (
            "en-x-123456789",
            ParseErrorKind::InvalidPrivateExtension,
            Some("123456789"),
        ),
        // Full-string syntax validation runs before sequence duplicate checks so const / workspace / alloc paths report identical errors.
        (
            "en-1996-1996-x",
            ParseErrorKind::InvalidPrivateExtension,
            Some("x"),
        ),
    ];

    let mut ws = [NormalizationSlot::EMPTY; 16];
    for &(input, expected_kind, expected_slice) in cases {
        let err_fixed = match parse_language_tag_fixed::<64>(input) {
            Err(TagError::Parse(e)) => e,
            other => panic!("expected ParseError for {input:?}, got {other:?}"),
        };
        let err_ws = match parse_language_tag_in_workspace::<64>(input, &mut ws) {
            Err(NormalizationError::Parse(e)) => e,
            other => panic!("expected ws ParseError for {input:?}, got {other:?}"),
        };
        assert_eq!(err_fixed, err_ws, "fixed vs ws parity for {input:?}");
        #[cfg(feature = "alloc")]
        {
            let err_str = parse_language_tag_string(input).expect_err("alloc must also fail");
            assert_eq!(err_fixed, err_str, "fixed vs alloc parity for {input:?}");
        }
        assert_eq!(err_fixed.kind, expected_kind, "kind for {input:?}");
        if let Some(slice) = expected_slice {
            let span = err_fixed
                .span
                .unwrap_or_else(|| panic!("expected span for {input:?}"));
            assert_eq!(span.origin, DiagnosticOrigin::Input);
            assert_eq!(&input[span.start..span.end], slice, "span for {input:?}");
        }
    }

    // Standalone `LanguageId` also preserves syntax-before-duplicate parity across all paths.
}

#[test]
fn language_id_error_order_parity() {
    let mut ws = [NormalizationSlot::EMPTY; 16];
    let lid_err_const = parse_language_id("en-1996-1996-ab").expect_err("invalid subtag");
    let lid_err_ws =
        parse_language_id_in_workspace::<32>("en-1996-1996-ab", &mut ws).expect_err("ws");
    assert_eq!(
        lid_err_const,
        TagError::Parse(ParseError::with_span(
            ParseErrorKind::InvalidSubtag,
            DiagnosticOrigin::LanguageId,
            13,
            15
        ))
    );
    assert_eq!(
        lid_err_ws,
        NormalizationError::Parse(ParseError::with_span(
            ParseErrorKind::InvalidSubtag,
            DiagnosticOrigin::LanguageId,
            13,
            15
        ))
    );
}

#[test]
fn earliest_duplicate_and_cross_section_error_order_parity() {
    let mut ws = [NormalizationSlot::EMPTY; 16];

    // With multiple duplicates, both workspace-free and workspace paths must point to the earliest second occurrence in the input.
    let multi_dup = "en-zz123-aa123-bb123-BB123-AA123";
    let e_fixed = match parse_language_tag_fixed::<64>(multi_dup) {
        Err(TagError::Parse(e)) => e,
        other => panic!("expected duplicate variant, got {other:?}"),
    };
    let e_ws = match parse_language_tag_in_workspace::<64>(multi_dup, &mut ws) {
        Err(NormalizationError::Parse(e)) => e,
        other => panic!("expected duplicate variant ws, got {other:?}"),
    };
    assert_eq!(e_fixed, e_ws);
    assert_eq!(
        e_fixed,
        ParseError {
            kind: ParseErrorKind::DuplicateVariant,
            span: Some(DiagnosticSpan::new(DiagnosticOrigin::Input, 21, 26)),
        }
    );

    let u_before_t = "en-u-ca-aaa-ca-bbb-t-m0-aaa-m0-bbb";
    assert_eq!(
        parse_language_tag_fixed::<64>(u_before_t),
        Err(TagError::Parse(ParseError::with_span(
            ParseErrorKind::DuplicateUnicodeKey,
            DiagnosticOrigin::Input,
            12,
            14
        )))
    );
    assert_eq!(
        parse_language_tag_in_workspace::<64>(u_before_t, &mut ws),
        Err(NormalizationError::Parse(ParseError::with_span(
            ParseErrorKind::DuplicateUnicodeKey,
            DiagnosticOrigin::Input,
            12,
            14
        )))
    );

    let t_before_u = "en-t-m0-aaa-m0-bbb-u-ca-aaa-ca-bbb";
    assert_eq!(
        parse_language_tag_fixed::<64>(t_before_u),
        Err(TagError::Parse(ParseError::with_span(
            ParseErrorKind::DuplicateTransformKey,
            DiagnosticOrigin::Input,
            12,
            14
        )))
    );
    assert_eq!(
        parse_language_tag_in_workspace::<64>(t_before_u, &mut ws),
        Err(NormalizationError::Parse(ParseError::with_span(
            ParseErrorKind::DuplicateTransformKey,
            DiagnosticOrigin::Input,
            12,
            14
        )))
    );
}

#[test]
fn projections_polymorphic_queries_and_language_id_subtyping() {
    let tag = parse_language_tag_fixed::<128>(
        "zh-HANS-cn-fonipa-1996-a-bb-aa-t-EN-latn-us-m0-true-u-attr2-attr1-ca-islamic-civil-kn-true-x-priv1-priv2",
    )
    .expect("valid rich tag");

    assert_eq!(tag.language().as_str(), "zh");
    assert_eq!(tag.script().map(RefinedStrExt::as_str), Some("Hans"));
    assert_eq!(tag.region().map(RefinedStrExt::as_str), Some("CN"));
    assert_eq!(
        tag.variant_list().map(RefinedStrExt::as_str),
        Some("1996-fonipa")
    );
    assert_eq!(tag.language_id().as_str(), "zh-Hans-CN-1996-fonipa");
    assert!(tag.has_tag_tail());
    let tail = tag.tag_tail().expect("has tail");
    assert_eq!(
        tail.tail_variant_list().map(RefinedStrExt::as_str),
        Some("1996-fonipa")
    );
    assert_eq!(
        tail.tail_private_extension().map(RefinedStrExt::as_str),
        Some("x-priv1-priv2")
    );

    // Extension block and carrier-polymorphic queries (directly accepting owned keys/singletons or raw uppercase views).
    let exts = tag.extension_list().expect("has extensions");
    let block_singletons: [u8; 3] = {
        let mut iter = tag.extensions();
        [
            iter.next().expect("a").as_bytes()[0],
            iter.next().expect("t").as_bytes()[0],
            iter.next().expect("u").as_bytes()[0],
        ]
    };
    assert_eq!(block_singletons, [b'a', b't', b'u']);
    let mut others = tag.other_extensions();
    assert_eq!(others.next().map(RefinedStrExt::as_str), Some("a-bb-aa"));
    assert_eq!(others.next(), None);

    let singleton_a_ref = const_parse_extension_singleton("a").expect("singleton a");
    let singleton_a_owned = parse_extension_singleton("A").expect("owned A");
    let singleton_a_raw = RawExtensionSingletonStr::try_from_ref("A").expect("raw A");
    assert_eq!(
        tag.extension_by_singleton(singleton_a_ref)
            .map(RefinedStrExt::as_str),
        Some("a-bb-aa")
    );
    assert_eq!(
        tag.extension_by_singleton(&singleton_a_owned)
            .map(RefinedStrExt::as_str),
        Some("a-bb-aa")
    );
    assert_eq!(
        exts.find_extension_block(singleton_a_raw)
            .map(RefinedStrExt::as_str),
        Some("a-bb-aa")
    );
    assert_eq!(
        exts.find_unicode_extension().map(RefinedStrExt::as_str),
        tag.unicode_extension().map(RefinedStrExt::as_str)
    );

    // Polymorphic queries on `UnicodeExtensionExt`.
    let u_ext = tag.unicode_extension().expect("has u ext");
    let mut attrs = u_ext.unicode_attributes();
    assert_eq!(attrs.next().map(RefinedStrExt::as_str), Some("attr1"));
    assert_eq!(attrs.next().map(RefinedStrExt::as_str), Some("attr2"));
    assert_eq!(attrs.next(), None);
    let attr1_owned = parse_extension_value_subtag("ATTR1").expect("attr1");
    assert!(u_ext.has_unicode_attribute(&attr1_owned));

    let key_ca_ref = const_parse_unicode_key("ca").expect("ca");
    let key_ca_owned = parse_unicode_key("CA").expect("owned ca");
    let key_ca_raw = RawUnicodeKeyStr::try_from_ref("CA").expect("raw ca");
    let key_kn = const_parse_unicode_key("kn").expect("kn");
    let key_collation = const_parse_unicode_key("co").expect("co");
    assert!(u_ext.has_unicode_key(&key_ca_owned));
    assert_eq!(
        u_ext.unicode_keyword_value(key_ca_raw),
        Some(Some("islamic-civil"))
    );
    assert_eq!(u_ext.unicode_keyword_value(key_kn), Some(None));
    assert_eq!(u_ext.unicode_keyword_value(key_collation), None);
    let mut ca_subs = u_ext.unicode_keyword_value_subtags(key_ca_ref);
    assert_eq!(ca_subs.next().map(RefinedStrExt::as_str), Some("islamic"));
    assert_eq!(ca_subs.next().map(RefinedStrExt::as_str), Some("civil"));
    assert_eq!(ca_subs.next(), None);

    // Polymorphic queries on `TransformExtensionExt` and `transform_field_list` projection.
}

#[test]
fn transform_extension_and_language_id_subtyping() {
    let tag = parse_language_tag_fixed::<128>(
        "zh-HANS-cn-fonipa-1996-a-bb-aa-t-EN-latn-us-m0-true-u-attr2-attr1-ca-islamic-civil-kn-true-x-priv1-priv2",
    )
    .expect("valid rich tag");
    let t_ext = tag.transform_extension().expect("has t ext");
    assert_eq!(
        t_ext.transform_source_language().map(RefinedStrExt::as_str),
        Some("en-latn-us")
    );
    assert_eq!(
        t_ext.transform_field_list().map(RefinedStrExt::as_str),
        Some("m0-true")
    );
    assert_eq!(
        t_ext.raw_transform_field_list().map(RefinedStrExt::as_str),
        Some("m0-true")
    );
    let t_core = t_ext.transform_source_core_tag().expect("has tlang core");
    assert_eq!(t_core.language().as_str(), "en");
    assert_eq!(
        t_core.script().as_ref().map(RefinedStrExt::as_str),
        Some("Latn")
    );
    assert_eq!(
        t_core.region().as_ref().map(RefinedStrExt::as_str),
        Some("US")
    );
    let key_m0_ref = const_parse_transform_key("m0").expect("m0");
    let key_m0_owned = parse_transform_key("M0").expect("owned m0");
    let key_m0_raw = RawTransformKeyStr::try_from_ref("M0").expect("raw m0");
    assert!(t_ext.has_transform_key(&key_m0_owned));
    assert_eq!(t_ext.transform_field_value(key_m0_raw), Some("true"));
    assert_eq!(
        t_ext
            .transform_field_value_subtags(key_m0_ref)
            .next()
            .map(RefinedStrExt::as_str),
        Some("true")
    );

    // `LanguageId` subset-of `LanguageTag` monotonic inheritance: directly usable with `LanguageTagExt`, matchers, fallback chains, and RFC 4647 without conversion.
    let lang_id = parse_language_id("zh-Hans-CN").expect("zh-Hans-CN id");
    assert_eq!(lang_id.as_canonical_language_tag().as_str(), "zh-Hans-CN");
    assert!(lang_id.extension_list().is_none());
    let matcher = StructuralMatcher::new();
    assert!(matcher.score(&lang_id, &tag).is_some());
    assert_eq!(structural_fallback_chain(&lang_id).count(), 3);
    let r = parse_basic_language_range("zh-hans").expect("range");
    assert_eq!(basic_filter(&[r], &[lang_id]).count(), 1);
    assert_eq!(
        basic_lookup(
            &[parse_basic_language_range("zh-hans-cn").unwrap()],
            &[lang_id]
        )
        .map(RefinedStrExt::as_str),
        Some("zh-Hans-CN")
    );
}

#[test]
fn pure_func_combinators_and_blockwise_structural_cmp() {
    type TagWithMacroRegion = Subset<then!(GetRegion, IsSomeAnd<LenEq<3>>), LanguageTag>;
    type TagWithUnicodeExt = Subset<then!(GetUnicodeExtension, IsSome), LanguageTag>;

    let es_419 = parse_language_tag("es-419-u-ca-gregory").expect("valid es-419");
    let macro_tag: TagWithMacroRegion =
        Subset::try_from_val(es_419).expect("419 is 3-digit macro region");
    assert_eq!(macro_tag.language().as_str(), "es");
    assert_eq!(macro_tag.region().map(RefinedStrExt::as_str), Some("419"));
    assert_eq!(
        macro_tag.unicode_extension().map(RefinedStrExt::as_str),
        Some("u-ca-gregory")
    );
    let es_es = parse_language_tag("es-ES").expect("valid es-ES");
    assert!(TagWithMacroRegion::try_from_val(es_es).is_err());

    let with_u: TagWithUnicodeExt = Subset::try_from_val(es_419).expect("has u ext");
    assert_eq!(with_u.as_str(), "es-419-u-ca-gregory");
    assert!(TagWithUnicodeExt::try_from_val(es_es).is_err());

    // Explicit semantic distinction between `structural_cmp` and canonical UTF-8 lexicographical `Ord`.
    let en_us = parse_language_tag("en-US").expect("en-US");
    let en_fonipa = parse_language_tag("en-fonipa").expect("en-fonipa");
    assert_eq!(en_us.cmp(&en_fonipa), Ordering::Less);
    assert_eq!(en_us.structural_cmp(&en_fonipa), Ordering::Greater);

    // Block-wise structural comparison: first block `a-bc` of `en-a-bc-u-ca` < `a-bc-def` of `en-a-bc-def` (opposite of flat string order).
    let two_blocks = parse_language_tag("en-a-bc-u-ca").expect("two blocks");
    let one_longer_block = parse_language_tag("en-a-bc-def").expect("one longer block");
    assert_eq!(two_blocks.cmp(&one_longer_block), Ordering::Greater);
    assert_eq!(two_blocks.structural_cmp(&one_longer_block), Ordering::Less);

    let id_us = parse_language_id("en-US").expect("id en-US");
    let id_fonipa = parse_language_id("en-fonipa").expect("id en-fonipa");
    assert_eq!(id_us.cmp(&id_fonipa), Ordering::Less);
    assert_eq!(
        id_us.structural_cmp_language_id(&id_fonipa),
        Ordering::Greater
    );
}

#[test]
fn composition_editing_and_strip_tag_tail() {
    let orig = parse_language_tag("zh-Hans-CN-1996-u-co-pinyin-x-a").expect("orig");
    let recomposed = compose_language_tag(orig.core_tag(), orig.tag_tail()).expect("recompose");
    assert_eq!(recomposed, orig);

    let new_core = CoreTag::new(
        parse_language("zh").expect("zh"),
        Some(parse_script("Hant").expect("Hant")),
        Some(parse_region("TW").expect("TW")),
    );
    let replaced_core = with_core_tag(&orig, new_core).expect("with_core_tag");
    assert_eq!(replaced_core.as_str(), "zh-Hant-TW-1996-u-co-pinyin-x-a");

    let new_tail = parse_tag_tail("u-ca-roc").expect("new tail");
    let replaced_tail =
        with_tag_tail(&replaced_core, Some(new_tail.as_view())).expect("with_tag_tail");
    assert_eq!(replaced_tail.as_str(), "zh-Hant-TW-u-ca-roc");

    let stripped = strip_tag_tail(&replaced_tail);
    assert_eq!(stripped.as_str(), "zh-Hant-TW");
    assert_eq!(stripped.as_str().as_ptr(), replaced_tail.as_str().as_ptr());

    let core_id = language_id_from_core_tag(new_core);
    assert_eq!(core_id.as_str(), "zh-Hant-TW");

    assert_eq!(
        compose_language_tag_fixed::<10>(new_core, Some(new_tail.as_view())),
        Err(CapacityError::new(19, 10))
    );
}

#[test]
fn legacy_bcp47_and_cldr_adapters() {
    assert_eq!(
        from_bcp47_language_tag("x-Foo-BAR")
            .expect("bcp47 private")
            .as_str(),
        "und-x-foo-bar"
    );
    assert_eq!(
        from_bcp47_language_tag("ZH-hans-cn")
            .expect("bcp47 normal")
            .as_str(),
        "zh-Hans-CN"
    );
    assert_eq!(
        from_bcp47_language_tag_fixed::<7>("x-a")
            .expect("fits in 7")
            .as_str(),
        "und-x-a"
    );
    assert_eq!(
        from_bcp47_language_tag_fixed::<6>("x-a"),
        Err(TagError::Capacity(CapacityError::new(7, 6)))
    );
    assert!(from_bcp47_language_tag("en_US").is_err());
    assert!(from_bcp47_language_tag("x").is_err());

    assert_eq!(
        from_cldr_language_tag("zh_HANS_cn")
            .expect("cldr zh")
            .as_str(),
        "zh-Hans-CN"
    );
    assert_eq!(
        from_cldr_language_tag("de_DE_u_co_phonebk_kn_true")
            .expect("cldr u")
            .as_str(),
        "de-DE-u-co-phonebk-kn"
    );
    assert_eq!(
        from_cldr_language_tag("root").expect("cldr root").as_str(),
        "und"
    );
    assert_eq!(
        from_cldr_language_tag("ROOT_u_cu_USD")
            .expect("cldr root ext")
            .as_str(),
        "und-u-cu-usd"
    );
    assert_eq!(
        from_cldr_language_tag("Latn")
            .expect("cldr script")
            .as_str(),
        "und-Latn"
    );
    assert_eq!(
        from_cldr_language_tag("Latn_DE_fonipa")
            .expect("cldr script region variant")
            .as_str(),
        "und-Latn-DE-fonipa"
    );
    assert_eq!(
        from_cldr_language_tag_fixed::<7>("en_u_kn_true")
            .expect("cldr u-true shrinks to 7")
            .as_str(),
        "en-u-kn"
    );

    assert_eq!(
        from_cldr_language_tag("root_US"),
        Err(TagError::Parse(ParseError::with_span(
            ParseErrorKind::InvalidSubtag,
            DiagnosticOrigin::Input,
            5,
            7,
        )))
    );
    assert_eq!(
        from_cldr_language_tag("en__US"),
        Err(TagError::Parse(ParseError::with_span(
            ParseErrorKind::EmptySubtag,
            DiagnosticOrigin::Input,
            3,
            4,
        )))
    );
}

#[test]
fn cldr_egress_formatting() {
    let und = parse_language_tag("und").expect("und");
    let und_u = parse_language_tag("und-u-cu-usd").expect("und-u");
    let und_us = parse_language_tag("und-US").expect("und-US");
    let en_us = parse_language_tag("en-US").expect("en-US");
    assert_eq!(to_cldr_language_tag(&und).expect("root").as_str(), "root");
    assert_eq!(
        to_cldr_language_tag_fixed::<16>(&und_u)
            .expect("root_u_cu_usd")
            .as_str(),
        "root_u_cu_usd"
    );
    assert_eq!(
        to_cldr_language_tag_fixed::<16>(&und_us)
            .expect("und_US")
            .as_str(),
        "und_US"
    );
    assert_eq!(
        to_cldr_language_tag_fixed::<16>(&en_us)
            .expect("en_US")
            .as_str(),
        "en_US"
    );
    assert_eq!(
        to_cldr_language_tag_fixed::<3>(&und),
        Err(CapacityError::new(4, 3))
    );
}

#[cfg(feature = "alloc")]
#[test]
fn large_item_counts_no_truncation_and_alloc_carriers_parity() {
    extern crate alloc;
    use alloc::borrow::Cow;
    use alloc::collections::BTreeSet;
    use alloc::format;
    use alloc::string::String;
    use alloc::vec::Vec;

    let mut raw = String::from("zh-HANS-cn");
    let mut expected_vars = Vec::new();
    for i in (1..=50).rev() {
        let v = format!("var{i:02}");
        raw.push('-');
        raw.push_str(&v.to_ascii_uppercase());
        expected_vars.push(v);
    }
    expected_vars.sort();

    raw.push_str("-u");
    let mut expected_attrs = Vec::new();
    for i in (1..=45).rev() {
        let a = format!("atr{i:02}");
        raw.push('-');
        raw.push_str(&a.to_ascii_uppercase());
        expected_attrs.push(a);
    }
    expected_attrs.sort();

    let mut expected_kws = Vec::new();
    for i in (0..45_u8).rev() {
        let c0 = (b'a' + (i / 26)) as char;
        let c1 = (b'a' + (i % 26)) as char;
        let k = format!("{c0}{c1}");
        raw.push('-');
        raw.push_str(&k.to_ascii_uppercase());
        if i % 3 == 0 {
            raw.push_str("-TRUE");
            expected_kws.push(k);
        } else {
            raw.push_str("-val");
            expected_kws.push(format!("{k}-val"));
        }
    }
    expected_kws.sort();

    raw.push_str("-t-EN-latn-us");
    let mut expected_tfields = Vec::new();
    for i in (0..20_u8).rev() {
        let c0 = (b'a' + (i / 10)) as char;
        let c1 = (b'0' + (i % 10)) as char;
        let k = format!("{c0}{c1}");
        raw.push('-');
        raw.push_str(&k.to_ascii_uppercase());
        raw.push_str("-TRUE");
        expected_tfields.push(format!("{k}-true"));
    }
    expected_tfields.sort();

    let expected = format!(
        "zh-Hans-CN-{}-t-en-latn-us-{}-u-{}-{}",
        expected_vars.join("-"),
        expected_tfields.join("-"),
        expected_attrs.join("-"),
        expected_kws.join("-")
    );

    let fixed_tag = parse_language_tag_fixed::<2048>(&raw).expect("fixed 2048");
    assert_eq!(fixed_tag.as_str(), expected);

    let mut ws49 = [NormalizationSlot::EMPTY; 49];
    assert_eq!(
        parse_language_tag_in_workspace::<2048>(&raw, &mut ws49),
        Err(NormalizationError::Workspace(WorkspaceError::new(50, 49)))
    );
    let mut ws50 = [NormalizationSlot::EMPTY; 50];
    let ws_tag = parse_language_tag_in_workspace::<2048>(&raw, &mut ws50).expect("ws 50");
    assert_eq!(ws_tag.as_str(), expected);

    let str_tag = parse_language_tag_string(&raw).expect("string tag");
    let cow_owned = parse_language_tag_cow(&raw).expect("cow owned");
    let cow_borrowed = parse_language_tag_cow(&expected).expect("cow borrowed");
    let box_tag = parse_language_tag_box(&raw).expect("box tag");
    let arc_tag = parse_language_tag_arc(&raw).expect("arc tag");

    assert_eq!(str_tag.as_str(), expected);
    assert_eq!(cow_owned.as_str(), expected);
    assert!(matches!(cow_owned.as_inner(), Cow::Owned(_)));
    assert!(matches!(cow_borrowed.as_inner(), Cow::Borrowed(b) if b.as_ptr() == expected.as_ptr()));
    assert_eq!(box_tag.as_str(), expected);
    assert_eq!(arc_tag.as_str(), expected);

    assert_eq!(fixed_tag, str_tag);
    assert_eq!(str_tag, *box_tag);
    assert_eq!(*box_tag, *arc_tag);
    let mut set = BTreeSet::new();
    set.insert(str_tag);
    assert!(set.contains(expected.as_str()));
    assert!(set.contains(box_tag.as_str()));

    let mut fixed_set = BTreeSet::new();
    let stack_tag = parse_language_tag("zh-Hans-CN").expect("stack zh-Hans-CN");
    fixed_set.insert(stack_tag);
    let key_fixed = FixedAsciiStr::<32>::try_from_str("zh-Hans-CN").expect("fixed key");
    assert!(fixed_set.contains(&key_fixed));

    let composed = compose_language_tag_string(box_tag.core_tag(), box_tag.tag_tail());
    assert_eq!(composed.as_str(), expected);
    let en_core = CoreTag::new(parse_language("en").expect("en"), None, None);
    let swapped = with_core_tag_string(&*box_tag, en_core);
    assert!(swapped.as_str().starts_with("en-var01"));
    let stripped_string = with_tag_tail_string(&*box_tag, None);
    assert_eq!(stripped_string.as_str(), "zh-Hans-CN");
}

#[cfg(feature = "alloc")]
#[test]
fn alloc_component_parsers_and_legacy_span_rebasing() {
    extern crate alloc;
    use alloc::borrow::Cow;

    assert_eq!(
        parse_language_id_string("ZH-hans-cn-rozaj-1994")
            .expect("id string")
            .as_str(),
        "zh-Hans-CN-1994-rozaj"
    );
    assert!(matches!(
        parse_language_id_cow("zh-Hans-CN")
            .expect("id cow")
            .as_inner(),
        Cow::Borrowed(_)
    ));
    assert_eq!(
        parse_language_id_box("ZH-hans").expect("id box").as_str(),
        "zh-Hans"
    );
    assert_eq!(
        parse_language_id_arc("ZH-hans").expect("id arc").as_str(),
        "zh-Hans"
    );
    assert_eq!(
        parse_unicode_extension_string("u-kn-TRUE")
            .expect("u string")
            .as_str(),
        "u-kn"
    );
    assert!(matches!(
        parse_unicode_extension_cow("u-kn")
            .expect("u cow")
            .as_inner(),
        Cow::Borrowed(_)
    ));
    assert_eq!(
        parse_transform_extension_string("t-EN-m0-TRUE")
            .expect("t string")
            .as_str(),
        "t-en-m0-true"
    );
    assert!(matches!(
        parse_transform_extension_cow("t-en-m0-true")
            .expect("t cow")
            .as_inner(),
        Cow::Borrowed(_)
    ));
    assert_eq!(
        parse_extension_list_string("u-kn-t-en")
            .expect("ext string")
            .as_str(),
        "t-en-u-kn"
    );
    assert!(matches!(
        parse_extension_list_cow("t-en-u-kn")
            .expect("ext cow")
            .as_inner(),
        Cow::Borrowed(_)
    ));
    assert_eq!(
        parse_tag_tail_string("rozaj-1994")
            .expect("tail string")
            .as_str(),
        "1994-rozaj"
    );
    assert!(matches!(
        parse_tag_tail_cow("1994-rozaj")
            .expect("tail cow")
            .as_inner(),
        Cow::Borrowed(_)
    ));
}

#[cfg(feature = "alloc")]
#[test]
fn alloc_legacy_adapters_and_span_rebasing() {
    assert_eq!(
        from_bcp47_language_tag_string("X-FOO-BAR")
            .expect("bcp47 str")
            .as_str(),
        "und-x-foo-bar"
    );
    assert_eq!(
        from_cldr_language_tag_string("Latn_DE_u_kn_true")
            .expect("cldr str")
            .as_str(),
        "und-Latn-DE-u-kn"
    );
    assert_eq!(
        from_cldr_language_tag_string("Latn_fonipa_FONIPA"),
        Err(ParseError::with_span(
            ParseErrorKind::DuplicateVariant,
            DiagnosticOrigin::Input,
            12,
            18,
        ))
    );
    assert_eq!(
        from_cldr_language_tag_string("root_u_ca_aaa_CA_bbb"),
        Err(ParseError::with_span(
            ParseErrorKind::DuplicateUnicodeKey,
            DiagnosticOrigin::Input,
            14,
            16,
        ))
    );
    let und_u = parse_language_tag("und-u-cu-usd").expect("und-u");
    assert_eq!(to_cldr_language_tag_string(&und_u), "root_u_cu_usd");
}

#[cfg(feature = "serde")]
#[test]
fn serde_strict_vs_normalizing_adapters() {
    use fy_i18n_lang_tag_core::serde_normalize;
    use fy_i18n_lang_tag_core::{BasicLanguageRange, ExtendedLanguageRange};

    // 1. Native `fy-refine` `serde` strictly rejects non-canonical form.
    let strict_ok: LanguageTag =
        serde_json::from_str("\"zh-Hans-CN-u-kn\"").expect("canonical passes strict serde");
    assert_eq!(strict_ok.as_str(), "zh-Hans-CN-u-kn");
    assert_eq!(
        serde_json::to_string(&strict_ok).expect("serialize"),
        "\"zh-Hans-CN-u-kn\""
    );
    assert!(serde_json::from_str::<LanguageTag>("\"zh-hans-cn\"").is_err());

    // 2. `serde_normalize` fixed-capacity adapters (including `core_tag`, `basic_language_range_fixed`, `extended_language_range_fixed`).
    let mut de = serde_json::Deserializer::from_str("\"ZH-hans-cn-u-kn-true\"");
    let norm_fixed: LanguageTag<FixedAsciiStr<32>> =
        serde_normalize::language_tag_fixed::deserialize(&mut de).expect("norm fixed de");
    assert_eq!(norm_fixed.as_str(), "zh-Hans-CN-u-kn");
    let mut out = serde_json::Serializer::new(Vec::new());
    serde_normalize::language_tag_fixed::serialize(&norm_fixed, &mut out).expect("norm fixed ser");
    assert_eq!(
        core::str::from_utf8(&out.into_inner()).expect("utf8"),
        "\"zh-Hans-CN-u-kn\""
    );

    let mut de_core = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
    let norm_core = serde_normalize::core_tag::deserialize(&mut de_core).expect("norm core");
    assert_eq!(norm_core, CoreTag::parse("zh-Hans-CN").unwrap());

    let mut de_basic = serde_json::Deserializer::from_str("\"DE-CH\"");
    let norm_basic: BasicLanguageRange<FixedAsciiStr<16>> =
        serde_normalize::basic_language_range_fixed::deserialize(&mut de_basic)
            .expect("norm basic");
    assert_eq!(norm_basic.as_str(), "de-ch");

    let mut de_extended = serde_json::Deserializer::from_str("\"DE-*-DE\"");
    let norm_extended: ExtendedLanguageRange<FixedAsciiStr<16>> =
        serde_normalize::extended_language_range_fixed::deserialize(&mut de_extended)
            .expect("norm extended");
    assert_eq!(norm_extended.as_str(), "de-*-de");

    let mut de_small = serde_json::Deserializer::from_str("\"zh-Hans-CN\"");
    assert!(serde_normalize::language_tag_fixed::deserialize::<8, _>(&mut de_small).is_err());

    // 3. `alloc` normalizing `serde` adapters (including zero-reallocation `visit_string` path for escaped JSON strings).
    #[cfg(feature = "alloc")]
    {
        extern crate alloc;
        use alloc::borrow::Cow;

        let mut de_str = serde_json::Deserializer::from_str("\"ZH-hans-cn-u-kn-true\"");
        let norm_str =
            serde_normalize::language_tag_string::deserialize(&mut de_str).expect("norm str");
        assert_eq!(norm_str.as_str(), "zh-Hans-CN-u-kn");

        // Canonical string with a JSON Unicode escape triggers the zero-reallocation `visit_string` fast path.
        let mut de_escaped = serde_json::Deserializer::from_str("\"zh-Hans-\\u0043N\"");
        let norm_escaped = serde_normalize::language_tag_string::deserialize(&mut de_escaped)
            .expect("escaped canonical");
        assert_eq!(norm_escaped.as_str(), "zh-Hans-CN");

        let canon_json = "\"zh-Hans-CN\"";
        let mut de_cow_borrow = serde_json::Deserializer::from_str(canon_json);
        let norm_cow_b = serde_normalize::language_tag_cow::deserialize(&mut de_cow_borrow)
            .expect("cow borrowed");
        assert!(matches!(norm_cow_b.as_inner(), Cow::Borrowed(_)));
        assert_eq!(norm_cow_b.as_str(), "zh-Hans-CN");

        let mut de_cow_owned = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
        let norm_cow_o =
            serde_normalize::language_tag_cow::deserialize(&mut de_cow_owned).expect("cow owned");
        assert!(matches!(norm_cow_o.as_inner(), Cow::Owned(_)));
        assert_eq!(norm_cow_o.as_str(), "zh-Hans-CN");

        let mut de_box = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
        let norm_box =
            serde_normalize::language_tag_box::deserialize(&mut de_box).expect("norm box");
        assert_eq!(norm_box.as_str(), "zh-Hans-CN");

        let mut de_arc = serde_json::Deserializer::from_str("\"ZH-hans-cn\"");
        let norm_arc =
            serde_normalize::language_tag_arc::deserialize(&mut de_arc).expect("norm arc");
        assert_eq!(norm_arc.as_str(), "zh-Hans-CN");

        let mut de_basic_str = serde_json::Deserializer::from_str("\"DE-CH\"");
        assert_eq!(
            serde_normalize::basic_language_range_string::deserialize(&mut de_basic_str)
                .expect("basic string")
                .as_str(),
            "de-ch"
        );
        let mut de_extended_str = serde_json::Deserializer::from_str("\"DE-*-DE\"");
        assert_eq!(
            serde_normalize::extended_language_range_string::deserialize(&mut de_extended_str)
                .expect("extended string")
                .as_str(),
            "de-*-de"
        );
    }
}

#[cfg(feature = "alloc")]
#[test]
fn stack_fixed_ascii_subset_supports_zero_alloc_borrow_lookup() {
    extern crate alloc;
    use alloc::collections::BTreeSet;

    // Via generalized `PureBorrow<str>` forwarding in `fy-refine` 0.3, the default 32-byte stack `LanguageTag`
    // supports typed lookup directly with `&str` and `&LanguageTagStr` without constructing temporary stack keys or switching to `String`.
    let mut stack_set: BTreeSet<LanguageTag> = BTreeSet::new();
    let zh = parse_language_tag("zh-Hans-CN").expect("zh");
    let en = parse_language_tag("en-US").expect("en");
    stack_set.insert(zh);
    stack_set.insert(en);

    assert_eq!(
        stack_set.get("zh-Hans-CN").map(RefinedStrExt::as_str),
        Some("zh-Hans-CN")
    );
    assert!(stack_set.contains("en-US"));
    assert!(!stack_set.contains("fr-FR"));

    let typed_key = const_parse_language_tag("zh-Hans-CN").expect("const key");
    assert_eq!(stack_set.get(typed_key), Some(&zh));
}
