//! What the Rust backend rejects, and details of what it emits that the
//! `check` crate does not show.

use xdr_codegen::diag::LineIndex;
use xdr_codegen::rust::{Options, generate};

fn rust(src: &str) -> Result<String, String> {
    let spec = xdr_codegen::parse(src).expect("parses").spec;
    let lines = LineIndex::new(src);
    generate(&spec, &Options::default()).map_err(|diags| {
        diags
            .iter()
            .map(|d| format!("{}\n", d.display("t.x", &lines)))
            .collect()
    })
}

fn error(src: &str) -> String {
    rust(src).expect_err("generated")
}

#[test]
fn rejects_misplaced_untrusted() {
    const MISPLACED: &str = "`#[rust(untrusted)]` goes on a struct or union, or on a field, arm or \
                             typedef that holds one";
    const NEEDS_NAMED_TYPE: &str = "`#[rust(untrusted)]` on a field, arm or typedef needs the name \
                                    of a struct or union type";
    const MUST_MARK: &str = "`U` is `#[rust(untrusted)]`, so a field, arm or typedef that holds \
                             it must be marked `#[rust(untrusted)]` too";
    assert_eq!(
        error("// #[rust(untrusted)]\nenum E { A = 0 };\n"),
        format!("t.x:2:6: error: {MISPLACED}\n")
    );
    assert_eq!(
        error("typedef int T; // #[rust(untrusted)]\n"),
        format!("t.x:1:1: error: {NEEDS_NAMED_TYPE}\n")
    );
    assert_eq!(
        error("struct S {\n  int a; // #[rust(untrusted)]\n};\n"),
        format!("t.x:2:3: error: {NEEDS_NAMED_TYPE}\n")
    );
    assert_eq!(
        error("struct S {\n  opaque a<>; // #[rust(untrusted)]\n};\n"),
        format!("t.x:2:3: error: {NEEDS_NAMED_TYPE}\n")
    );
    assert_eq!(
        error("struct S {\n  void; // #[rust(untrusted)]\n};\n"),
        format!("t.x:2:3: error: {MISPLACED}\n")
    );
    assert_eq!(
        error("union U switch (int k) {\ncase 0:\n  void; // #[rust(untrusted)]\n};\n"),
        format!("t.x:3:3: error: {MISPLACED}\n")
    );
    assert_eq!(
        error("// #[rust(untrusted)]\nnamespace n {\nstruct S { int a; };\n}\n"),
        format!("t.x:2:11: error: {MISPLACED}\n")
    );
    assert_eq!(
        error("typedef int T; // #[rust(newtype)] #[rust(untrusted)]\n"),
        format!("t.x:1:13: error: {MISPLACED}\n")
    );
    // A field, arm or typedef of the file that holds an untrusted type says
    // so, or its decoder would need the reader the type does not have.
    assert_eq!(
        error(
            "// #[rust(untrusted)]\nstruct U { int a; };\n\
             struct S { U u; };\nstruct V { U us<>; };\ntypedef U W;\n"
        ),
        format!(
            "t.x:3:12: error: {MUST_MARK}\nt.x:4:12: error: {MUST_MARK}\nt.x:5:9: error: {MUST_MARK}\n"
        )
    );
}

#[test]
fn const_writers_cannot_hold_untrusted_fields() {
    const NO_CONST: &str = "a type marked `#[rust(ConstWriteXDR)]` cannot hold a field marked \
                            `#[rust(untrusted)]`: `Untrusted<T>` has no const writer";
    assert_eq!(
        error("// #[rust(ConstWriteXDR)]\nstruct S {\n  Foreign f; // #[rust(untrusted)]\n};\n"),
        format!("t.x:3:3: error: {NO_CONST}\n")
    );
    assert_eq!(
        error(
            "// #[rust(ConstWriteXDR)]\nunion U switch (int k) {\ncase 0:\n  \
             Foreign f; // #[rust(untrusted)]\ndefault:\n  void;\n};\n"
        ),
        format!("t.x:4:3: error: {NO_CONST}\n")
    );
}

#[test]
fn untrusted_fields_arms_and_typedefs_are_wrapped() {
    let out = rust(
        "// #[rust(untrusted)]\nstruct U { int a; };\n\
         struct S {\n  U one; // #[rust(untrusted)]\n  U *maybe; // #[rust(untrusted)]\n  \
         Foreign many<4>; // #[rust(untrusted)]\n  U fixed[2]; // #[rust(untrusted)]\n};\n\
         union V switch (int k) {\ncase 0:\n  U u; // #[rust(untrusted)]\ndefault:\n  void;\n};\n\
         typedef U Us<>; // #[rust(untrusted)]\n",
    )
    .unwrap();
    for wrapped in [
        "pub one: xdrs::Untrusted<U>",
        "pub maybe: Option<xdrs::Untrusted<U>>",
        "pub many: VecM<xdrs::Untrusted<Foreign>, 4>",
        "pub fixed: [xdrs::Untrusted<U>; 2]",
        "u: xdrs::Untrusted<U>",
        "pub type Us = VecM<xdrs::Untrusted<U>>;",
    ] {
        assert!(out.contains(wrapped), "missing `{wrapped}` in:\n{out}");
    }
}

#[test]
fn untrusted_inline_types_do_not_inherit_the_marker() {
    let out = rust("// #[rust(untrusted)]\nstruct U { struct { int b; } inner; };\n").unwrap();
    assert_eq!(out.matches("xdr(untrusted)").count(), 1, "{out}");
}

#[test]
fn rejects() {
    assert_eq!(
        error("struct S { quadruple q; };\n"),
        "t.x:1:12: error: `quadruple` has no Rust type\n"
    );
    assert_eq!(
        error("union U switch (hyper h) { case 1: void; };\n"),
        "t.x:1:23: error: a union can switch only on `int`, `unsigned int`, `bool` or an enum\n"
    );
    assert_eq!(
        error("union U switch (bool b) { case 1: void; };\n"),
        "t.x:1:32: error: a union switched on `bool` takes only `TRUE` and `FALSE`\n"
    );
    assert_eq!(
        error("struct S { int self; };\n"),
        "t.x:1:16: error: `self` cannot be a Rust identifier\n"
    );
    assert_eq!(
        error("struct S { opaque a<-1>; };\n"),
        "t.x:1:21: error: a length cannot be negative\n"
    );
    // A case value must fit the switch type, whether a number or a
    // constant, which Rust would truncate rather than reject.
    assert_eq!(
        error("union U switch (unsigned int k) { case 4294967296: void; case -1: void; };\n"),
        "t.x:1:40: error: case value `4294967296` does not fit the switch type `unsigned int`\n\
         t.x:1:63: error: case value `-1` does not fit the switch type `unsigned int`\n"
    );
    assert_eq!(
        error("const K = 3000000000;\nunion U switch (int k) { case K: void; };\n"),
        "t.x:2:31: error: case value `K` (3000000000) does not fit the switch type `int`\n"
    );
    assert_eq!(
        error(
            "typedef unsigned int T;\nconst K = 4294967296;\nunion U switch (T k) { case K: void; };\n"
        ),
        "t.x:3:29: error: case value `K` (4294967296) does not fit the switch type `unsigned int`\n"
    );
    // So must an enum value fit an `int`.
    assert_eq!(
        error("const K = 3000000000;\nenum E { A = K, B = -2147483649 };\n"),
        "t.x:2:14: error: enum value `K` (3000000000) does not fit an `int`\n\
         t.x:2:21: error: enum value `-2147483649` does not fit an `int`\n"
    );
    // A procedure's client method would collide.
    assert_eq!(
        error(
            "program P { version V { void new(void) = 0; void prog_vers(void) = 1; } = 1; } = 9;\n"
        ),
        "t.x:1:30: error: a procedure cannot be named `new`, which the Rust client uses\n\
         t.x:1:50: error: a procedure cannot be named `prog_vers`, which the Rust client uses\n"
    );
    assert_eq!(
        error("program P { version V { void f(void) = 0; void f(int) = 1; } = 1; } = 9;\n"),
        "t.x:1:48: error: duplicate procedure `f` in version `V`\n"
    );
}

#[test]
fn private_inner_keeps_the_wrapped_value_to_the_crate() {
    let open = rust("typedef unsigned hyper T; // #[rust(newtype)]\n").unwrap();
    for public in [
        "impl From<u64> for T",
        "impl Deref for T",
        "impl DerefMut for T",
        "pub fn into_inner(self) -> u64",
        "pub const fn new(_inner: u64) -> Self",
    ] {
        assert!(open.contains(public), "{public}\n{open}");
    }

    let private =
        rust("typedef unsigned hyper T; // #[rust(newtype)] #[rust(private_inner)]\n").unwrap();
    for absent in [
        "From<u64>",
        "impl Deref",
        "pub fn",
        "pub const fn",
        "pub inner",
    ] {
        assert!(!private.contains(absent), "{absent}\n{private}");
    }
    assert!(
        private.contains("pub(crate) const fn into_inner(self) -> u64"),
        "{private}"
    );
    assert!(
        private.contains("pub(crate) const fn new(_inner: u64) -> Self"),
        "{private}"
    );
    // The same either way.
    let type_and_derives = |code: &str| {
        let end = code.find("impl").unwrap();
        code[code.find("#[cfg_attr").unwrap()..end].to_owned()
    };
    assert_eq!(type_and_derives(&open), type_and_derives(&private));

    // A fixed opaque keeps its bytes too: it can be decoded in place, but
    // not viewed as a slice or built from a borrowed array.
    let bytes = rust("typedef opaque T[32]; // #[rust(newtype)] #[rust(private_inner)]\n").unwrap();
    for absent in ["AsRef", "From<&'a", "impl Deref", "pub fn", "pub const fn"] {
        assert!(!bytes.contains(absent), "{absent}\n{bytes}");
    }
    assert!(
        bytes.contains("pub(crate) const fn into_inner(self) -> [u8; 32]"),
        "{bytes}"
    );
    assert!(bytes.contains("ReadXDR<'r> for &'a T"), "{bytes}");

    // A type that may have a destructor cannot leave its wrapper in a
    // `const fn`, so only `new` is one.
    for src in [
        "typedef opaque T<16>; // #[rust(newtype)] #[rust(private_inner)]\n",
        "typedef Other T; // #[rust(newtype)] #[rust(private_inner)]\n",
    ] {
        let code = rust(src).unwrap();
        assert!(code.contains("pub(crate) fn into_inner(self)"), "{code}");
        assert!(code.contains("pub(crate) const fn new("), "{code}");
        assert!(!code.contains("impl Deref"), "{code}");
    }

    // Anywhere else the marker would be dropped without effect.
    for (src, at) in [
        (
            "typedef unsigned hyper T; // #[rust(private_inner)]\n",
            "1:24",
        ),
        ("// #[rust(private_inner)]\nenum E { A = 0 };\n", "2:6"),
        ("// #[rust(private_inner)]\nstruct S { int a; };\n", "2:8"),
        (
            "// #[rust(private_inner)]\nunion U switch (int k) { case 1: void; };\n",
            "2:7",
        ),
        ("// #[rust(private_inner)]\nconst K = 1;\n", "2:7"),
        ("struct S { int a; // #[rust(private_inner)]\n};\n", "1:16"),
        ("enum E { A = 0 // #[rust(private_inner)]\n};\n", "1:10"),
        (
            "union U switch (int k) { case 1: int a; // #[rust(private_inner)]\n};\n",
            "1:34",
        ),
        (
            "program P { version V { void f(void) = 0; // #[rust(private_inner)]\n} = 1; } = 9;\n",
            "1:30",
        ),
    ] {
        assert_eq!(
            error(src),
            format!(
                "t.x:{at}: error: `#[rust(private_inner)]` goes on a typedef marked `#[rust(newtype)]`\n"
            ),
            "{src}"
        );
    }
}

#[test]
fn no_clone_leaves_out_clone() {
    for src in [
        "// #[rust(no_clone)]\nstruct T { int a; };\n",
        "// #[rust(no_clone)]\ntypedef struct { int a; } T;\n",
        "// #[rust(no_clone)]\nunion T switch (int k) { case 1: void; };\n",
        "typedef Other T; // #[rust(newtype)] #[rust(no_clone)]\n",
        "typedef opaque T<16>; // #[rust(newtype)] #[rust(no_clone)]\n",
    ] {
        let marked = rust(src).unwrap();
        assert!(!marked.contains("Clone"), "{src}\n{marked}");
        // Nothing else changes.
        let unmarked = src
            .replace("// #[rust(no_clone)]\n", "")
            .replace(" #[rust(no_clone)]", "");
        let unmarked = rust(&unmarked).unwrap();
        assert!(unmarked.contains("derive(Clone, Debug"), "{unmarked}");
        assert_eq!(
            marked,
            unmarked.replace("derive(Clone, Debug", "derive(Debug")
        );
    }

    // Inline structs and unions inherit the marker, but an enum stays `Copy`.
    let code = rust(
        "// #[rust(no_clone)]\nstruct S {\n  struct { int a; } s;\n  \
         union switch (int k) { case 1: void; } u;\n  enum { A = 0 } e;\n};\n",
    )
    .unwrap();
    assert_eq!(code.matches("Clone").count(), 1, "{code}");
    let (_, after) = code.split_once("derive(Clone").unwrap();
    let (_, name) = after.split_once("pub struct ").unwrap();
    assert!(name.starts_with("S_e("), "{code}");

    // Anywhere else the marker would be dropped without effect.
    for (src, at) in [
        ("typedef int T; // #[rust(no_clone)]\n", "1:13"),
        (
            "typedef opaque T[32]; // #[rust(newtype)] #[rust(no_clone)]\n",
            "1:16",
        ),
        ("// #[rust(no_clone)]\nenum E { A = 0 };\n", "2:6"),
        ("// #[rust(no_clone)]\nconst K = 1;\n", "2:7"),
        ("struct S { int a; // #[rust(no_clone)]\n};\n", "1:16"),
        ("enum E { A = 0 // #[rust(no_clone)]\n};\n", "1:10"),
        (
            "union U switch (int k) { case 1: int a; // #[rust(no_clone)]\n};\n",
            "1:34",
        ),
        (
            "program P { version V { void f(void) = 0; // #[rust(no_clone)]\n} = 1; } = 9;\n",
            "1:30",
        ),
    ] {
        assert_eq!(
            error(src),
            format!(
                "t.x:{at}: error: `#[rust(no_clone)]` goes on a struct, a union, or a typedef \
                 marked `#[rust(newtype)]` that is not a fixed-length opaque\n"
            ),
            "{src}"
        );
    }
}

#[test]
fn rust_keywords_are_raw() {
    let code = rust("struct S { int type; int match; };\n").unwrap();
    assert!(code.contains("pub r#type: i32"), "{code}");
    assert!(code.contains("pub r#match: i32"), "{code}");
}

#[test]
fn numbers_keep_their_form() {
    let code = rust("const A = 1'000'000;\nconst B = 0xFF;\nconst C = 010;\n").unwrap();
    assert!(code.contains("pub const A: u32 = 1_000_000;"), "{code}");
    assert!(code.contains("pub const B: u32 = 0xFF;"), "{code}");
    // A leading zero is octal in XDR, but not in Rust.
    assert!(code.contains("pub const C: u32 = 0o10;"), "{code}");
}

#[test]
fn comments() {
    let code =
        rust("/// Doc.\n// Plain.\n// #[rust(newtype)]\n// #[doc(hidden)]\ntypedef int T;\n")
            .unwrap();
    assert!(
        code.contains("/// Doc.\n// Plain.\n#[doc(hidden)]\n#[cfg_attr"),
        "{code}"
    );
    assert!(!code.contains("#[rust("), "{code}");
}

#[test]
fn union_case_names() {
    let code = rust(
        "const K = 7;\nunion U switch (Kind k) {\n  case A: void;\n  case -1: void;\n  case 0x10: void;\n  case K: void;\n};\n",
    )
    .unwrap();
    // A name that is not a constant of the file is an enum member.
    assert!(code.contains("A = Kind::A.0 as i32,"), "{code}");
    assert!(code.contains("_neg1 = -1 as Kind as i32,"), "{code}");
    assert!(code.contains("_0x10 = 0x10 as Kind as i32,"), "{code}");
    assert!(code.contains("_K = K as Kind as i32,"), "{code}");
}

#[test]
fn features_can_be_forced() {
    let spec = xdr_codegen::parse("struct S { int a; };\n").unwrap().spec;
    let options = Options {
        features_on: ["xdrs".to_string()].into(),
        features_off: ["serde".to_string(), "spec".to_string()].into(),
        ..Options::default()
    };
    let code = generate(&spec, &options).unwrap();
    assert!(
        code.contains("#[derive(ReadXDR, WriteXDR, ConstXDRSize)]"),
        "{code}"
    );
    assert!(!code.contains("serde"), "{code}");
    assert!(!code.contains("XDR)]"), "{code}");
    assert!(code.contains("#[cfg_attr(feature = \"schema\""), "{code}");
}

/// The first line containing `needle` in the code for a union with a
/// default arm, generated with the features `on` and `off`.
fn line_with(needle: &str, on: &[&str], off: &[&str]) -> Option<String> {
    let src = "union U switch (int k) { case 1: int v; default: void; };\n";
    let spec = xdr_codegen::parse(src).expect("parses").spec;
    let options = Options {
        features_on: on.iter().map(ToString::to_string).collect(),
        features_off: off.iter().map(ToString::to_string).collect(),
        ..Options::default()
    };
    let code = generate(&spec, &options).expect("generates");
    let mut lines = code.lines();
    let found = lines.find(|l| l.contains(needle))?;
    // A gated item's `#[cfg]` is on the line before it.
    let cfg = code
        .lines()
        .zip(code.lines().skip(1))
        .find(|(_, next)| *next == found)
        .map(|(prev, _)| prev)
        .filter(|prev| prev.starts_with("#[cfg("));
    Some(match cfg {
        Some(cfg) => format!("{cfg} {}", found.trim()),
        None => found.trim().to_owned(),
    })
}

fn default_variant_attr(on: &[&str], off: &[&str]) -> Option<String> {
    line_with("default_variant", on, off)
}

#[test]
fn default_variant_serves_both_derives() {
    // `derive(XDR)` reads it too, so `spec` alone keeps it.
    assert_eq!(
        default_variant_attr(&["spec"], &["xdrs"]).as_deref(),
        Some("#[xdr(default_variant)]")
    );
    assert_eq!(
        default_variant_attr(&[], &["xdrs"]).as_deref(),
        Some(r#"#[cfg_attr(feature = "spec", xdr(default_variant))]"#)
    );
    assert_eq!(
        default_variant_attr(&[], &[]).as_deref(),
        Some(r#"#[cfg_attr(any(feature = "xdrs", feature = "spec"), xdr(default_variant))]"#)
    );
    assert_eq!(
        default_variant_attr(&[], &["spec"]).as_deref(),
        Some(r#"#[cfg_attr(feature = "xdrs", xdr(default_variant))]"#)
    );
    assert_eq!(default_variant_attr(&[], &["xdrs", "spec"]), None);

    // So does the import of the derive macros.
    let import = |on: &[&str], off: &[&str]| line_with("use xdrs::*;", on, off);
    assert_eq!(
        import(&["spec"], &["xdrs"]).as_deref(),
        Some("use xdrs::*;")
    );
    assert_eq!(
        import(&[], &[]).as_deref(),
        Some(r#"#[cfg(any(feature = "xdrs", feature = "spec"))] use xdrs::*;"#)
    );
    assert_eq!(import(&[], &["xdrs", "spec"]), None);
}

#[test]
fn one_field_of_an_untrusted_struct_can_be_signed() {
    let out = rust(
        "// #[rust(untrusted)]\nstruct S {\n  opaque sig[4];\n  int body; // #[rust(signed)]\n};\n",
    )
    .unwrap();
    assert!(
        out.contains("#[cfg_attr(feature = \"xdrs\", xdr(signed))]\n    pub body: i32"),
        "{out}"
    );

    for (src, at) in [
        ("struct S {\n  int a; // #[rust(signed)]\n};\n", "2:3"),
        (
            "// #[rust(untrusted)]\nstruct S {\n  int a; // #[rust(signed)]\n  int b; // #[rust(signed)]\n};\n",
            "4:3",
        ),
        (
            "// #[rust(untrusted)] #[rust(signed)]\nstruct S { int a; };\n",
            "2:1",
        ),
        ("typedef int T; // #[rust(signed)]\n", "1:1"),
        ("// #[rust(signed)]\nconst K = 1;\n", "2:1"),
        ("struct S {\n  void; // #[rust(signed)]\n};\n", "2:3"),
        ("enum E { A = 0 // #[rust(signed)]\n};\n", "1:10"),
        (
            "// #[rust(untrusted)]\nunion U switch (int k) { case 1: int a; // #[rust(signed)]\n};\n",
            "2:34",
        ),
        (
            "union U switch (int k) { case 1: void; // #[rust(signed)]\n};\n",
            "1:34",
        ),
        (
            "program P { version V { void f(void) = 0; // #[rust(signed)]\n} = 1; } = 9;\n",
            "1:30",
        ),
    ] {
        assert_eq!(
            error(src),
            format!(
                "t.x:{at}: error: `#[rust(signed)]` goes on one field of a struct marked \
                 `#[rust(untrusted)]`\n"
            ),
            "{src}"
        );
    }
}
