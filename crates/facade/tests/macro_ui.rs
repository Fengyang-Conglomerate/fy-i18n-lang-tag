//! End-to-end compile-time diagnostic UI tests for procedural macros (`trybuild`).

#![forbid(unsafe_code)]

#[cfg(feature = "macro")]
#[test]
fn macro_syntax_ui_diagnostics() {
    let t = trybuild::TestCases::new();
    t.pass("tests/ui/syntax/standalone_core_pass.rs");
    t.compile_fail("tests/ui/syntax/non_canonical_suggestion.rs");
    t.compile_fail("tests/ui/syntax/invalid_syntax_and_args.rs");
}

#[cfg(feature = "valid-macro")]
#[test]
fn macro_valid_ui_diagnostics() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/ui/valid/cldr49_rejections.rs");
}
