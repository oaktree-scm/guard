use oaktree_guard::Rule;

use crate::folder::assert_lines;

#[test]
fn every_kind_of_rust_comment_is_refused() {
    assert_lines(
        "src/lib.rs",
        Rule::RustComment,
        &[
            ("// a\nfn f() {}\n", &[1]),
            ("/// a\nfn f() {}\n", &[1]),
            ("//! a\nfn f() {}\n", &[1]),
            ("fn f() {} // a", &[1]),
            ("fn f() {}\n\n/* a\n /* b */ // c\n */\nfn g() {} // d\n", &[3, 6]),
            ("/** a */\nfn f() {}\n", &[1]),
            ("fn f<'a>(x: &'a str) {} // a\n", &[1]),
            ("const A: char = '\"'; // a\n", &[1]),
            ("const A: char = '\\''; // a\n", &[1]),
            ("const A: char = 'é'; // a\n", &[1]),
            ("const A: u8 = b'\\\\'; // a\n", &[1]),
            ("const A: &str = \"\\\\\"; // a\n", &[1]),
            ("const A: &str = r\"\\\"; // a\n", &[1]),
            ("const A: &str = r#\"\"\"#; // a\n", &[1]),
            ("const A: &str = \"é\n\"; // a\n", &[2]),
            ("fn r#type() {} // a\n", &[1]),
            ("\u{feff}// a\n", &[1]),
            ("/* never closed", &[1]),
        ],
    );
}

#[test]
fn what_only_looks_like_a_rust_comment_passes() {
    assert_lines(
        "src/lib.rs",
        Rule::RustComment,
        &[
            ("const A: &str = \"https://oaktree.invalid/*x*/\";\n", &[]),
            ("const A: &str = \"\\\"// a\";\n", &[]),
            ("const A: &str = r\"\\\"; const B: &str = \"// a\";\n", &[]),
            ("const A: &str = r#\"\"// a\"#;\n", &[]),
            ("const A: &str = r##\"\"# // a\"##;\n", &[]),
            ("const A: &[u8] = b\"// a\"; const B: &[u8] = br#\"\"// a\"#;\n", &[]),
            ("const A: &std::ffi::CStr = c\"// a\"; const B: &std::ffi::CStr = cr#\"\"// a\"#;\n", &[]),
            ("const A: [char; 3] = ['/', '/', '\"']; const B: &str = \"// a\";\n", &[]),
            ("fn f<'a, 'b>(x: &'a str, y: &'b str) -> &'a str { \"// a\" }\n", &[]),
            ("const A: &str = \"two\n// lines\n\";\n", &[]),
            ("const A: u32 = 8 / 4 / 2;\n", &[]),
            ("#![allow(dead_code)]\n", &[]),
        ],
    );
}

#[test]
fn unsafe_code_is_refused() {
    assert_lines(
        "src/lib.rs",
        Rule::UnsafeCode,
        &[
            ("fn f() {\n    unsafe { g() }\n}\n", &[2]),
            ("unsafe fn f() {}\nunsafe impl Send for A {}\n", &[1, 2]),
            ("#[unsafe(no_mangle)]\nfn f() {}\n", &[1]),
            ("fn f<'a>() { unsafe{} }\n", &[1]),
        ],
    );
}

#[test]
fn what_only_mentions_unsafe_passes() {
    assert_lines(
        "src/lib.rs",
        Rule::UnsafeCode,
        &[
            ("#![forbid(unsafe_code)]\n", &[]),
            ("const A: &str = \"unsafe\"; const B: &str = r#\"\"unsafe\"#;\n", &[]),
            ("fn r#unsafe() { is_unsafe(); unsafely(); }\n", &[]),
        ],
    );
}
