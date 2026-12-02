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

/// The file is replaced by renaming a new one over it. That leaves nothing
/// else behind, keeps the file's permissions, and goes through a symbolic
/// link.
#[cfg(unix)]
#[test]
fn replaces_the_file_whole() {
    use std::os::unix::fs::PermissionsExt;

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fmt_cli_replace");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let target = dir.join("target.x");
    std::fs::write(&target, UNFORMATTED).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o640)).unwrap();
    let link = dir.join("link.x");
    std::os::unix::fs::symlink("target.x", &link).unwrap();

    let out = run(&[], &[&link]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), FORMATTED);
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    let mode = std::fs::metadata(&target).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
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
