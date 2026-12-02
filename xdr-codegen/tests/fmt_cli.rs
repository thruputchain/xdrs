//! Tests of the `thruput-xdr-fmt` command.

use std::path::PathBuf;
use std::process::{Command, Output};

const UNFORMATTED: &str = "struct S {\nint a;\n};\n";
const FORMATTED: &str = "struct S {\n  int a;\n};\n";

/// A file of this test's own, holding `contents`.
fn file(name: &str, contents: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fmt_cli");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, contents).unwrap();
    path
}

fn run(args: &[&str], files: &[&PathBuf]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_thruput-xdr-fmt"))
        .args(args)
        .args(files)
        .output()
        .unwrap()
}

#[test]
fn formats_in_place() {
    let changed = file("changed.x", UNFORMATTED);
    let unchanged = file("unchanged.x", FORMATTED);
    let out = run(&[], &[&changed, &unchanged]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(std::fs::read_to_string(&changed).unwrap(), FORMATTED);
    assert_eq!(std::fs::read_to_string(&unchanged).unwrap(), FORMATTED);
}

#[test]
fn check_names_unformatted_files_and_changes_nothing() {
    let bad = file("check_bad.x", UNFORMATTED);
    let good = file("check_good.x", FORMATTED);

    let out = run(&["--check"], &[&good]);
    assert!(out.status.success(), "{out:?}");

    let out = run(&["--check"], &[&good, &bad]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr, format!("{}:2: not formatted\n", bad.display()));
    assert_eq!(std::fs::read_to_string(&bad).unwrap(), UNFORMATTED);

    let unterminated = file("check_unterminated.x", FORMATTED.trim_end());
    let out = run(&["--check"], &[&unterminated]);
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(
        stderr,
        format!("{}:3: not formatted\n", unterminated.display())
    );
}

#[test]
fn fails_on_a_missing_file_after_formatting_the_rest() {
    let present = file("present.x", UNFORMATTED);
    let missing = present.with_file_name("missing.x");
    let out = run(&[], &[&missing, &present]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(std::fs::read_to_string(&present).unwrap(), FORMATTED);
}

#[test]
fn rejects_bad_usage() {
    assert_eq!(run(&[], &[]).status.code(), Some(1));
    assert_eq!(run(&["--bogus"], &[]).status.code(), Some(1));
}
