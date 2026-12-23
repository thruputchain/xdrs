//! Tests of the `thruput-xdr-codegen` command.

use std::path::PathBuf;
use std::process::{Command, Output};

fn run(args: &[&str], src: &str) -> Output {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli.x");
    std::fs::write(&path, src).unwrap();
    Command::new(env!("CARGO_BIN_EXE_thruput-xdr-codegen"))
        .args(args)
        .args(["-o", "-"])
        .arg(path)
        .output()
        .unwrap()
}

#[test]
fn max_depth_sets_how_deep_a_file_may_nest() {
    let src = "struct S { struct { struct { int a; } b; } c; };\n";
    let error = |depth| {
        let out = run(&["--max-depth", depth], src);
        assert!(!out.status.success(), "{out:?}");
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(run(&["--max-depth", "2"], src).status.success());
    assert!(error("1").contains("nested more than 1 levels deep"));
    assert!(error("many").contains("--max-depth needs a number"));
}
