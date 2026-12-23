//! `thruput-xdr-fmt`: reindents `.x` files in place.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::ffi::OsStr;
use std::io::{Read, Write};
use std::path::Path;
use std::process::ExitCode;

const NAME: &str = env!("CARGO_BIN_NAME");

const USAGE: &str = concat!(
    "usage: ",
    env!("CARGO_BIN_NAME"),
    " [--check] FILE...
  --check     change nothing; name the files that are not formatted, and
              fail if there are any
  --help      print usage and exit
  --version   print version and exit
FILE `-` formats standard input to standard output.
"
);

fn main() -> ExitCode {
    let mut check = false;
    let mut files = Vec::new();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help") => {
                print!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            Some("--version") => {
                println!("{NAME} {}", xdr_codegen::VERSION);
                return ExitCode::SUCCESS;
            }
            Some("--check") => check = true,
            Some("--") => files.extend(args.by_ref()),
            Some(text) if text.starts_with('-') && text != "-" => {
                eprint!("{NAME}: unknown option `{text}`\n{USAGE}");
                return ExitCode::FAILURE;
            }
            _ => files.push(arg),
        }
    }
    if files.is_empty() {
        eprint!("{NAME}: no input files\n{USAGE}");
        return ExitCode::FAILURE;
    }

    let mut ok = true;
    for file in &files {
        let name = file.to_string_lossy();
        match format_file(file, check) {
            Ok(None) => {}
            Ok(Some(line)) => {
                eprintln!("{name}:{line}: not formatted");
                ok = false;
            }
            Err(e) => {
                eprintln!("{name}: {e}");
                ok = false;
            }
        }
    }
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Formats `file`. Under `check`, changes nothing, and returns the first
/// line that formatting would change, if there is one.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "`line` is at most the number of lines in the text"
)]
fn format_file(file: &OsStr, check: bool) -> std::io::Result<Option<usize>> {
    let stdin = file == "-";
    let src = if stdin {
        let mut src = String::new();
        std::io::stdin().read_to_string(&mut src)?;
        src
    } else {
        std::fs::read_to_string(file)?
    };
    let formatted = xdr_codegen::fmt::format(&src);
    if check {
        if formatted == src {
            return Ok(None);
        }
        let same = |(a, b): &(&str, &str)| a == b;
        let line = src.lines().zip(formatted.lines()).take_while(same).count();
        // If every line is the same, the last lacks its newline.
        return Ok(Some((line + 1).min(src.lines().count())));
    }
    if stdin {
        std::io::stdout().write_all(formatted.as_bytes())?;
    } else if formatted != src {
        // An unchanged file keeps its modification time.
        replace(Path::new(file), &formatted)?;
    }
    Ok(None)
}

/// Replaces the contents of `file` with `contents`, or fails leaving the
/// file as it was.
///
/// Writing to the file itself would empty it first, and a write that then
/// failed, as on a full disk, would lose the source. So this writes a file
/// beside it and renames that over it.
fn replace(file: &Path, contents: &str) -> std::io::Result<()> {
    // The file a symbolic link names, so that the link stays one.
    let file = std::fs::canonicalize(file)?;
    let mut temporary = file.clone().into_os_string();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let write = || {
        std::fs::write(&temporary, contents)?;
        std::fs::set_permissions(&temporary, std::fs::metadata(&file)?.permissions())?;
        std::fs::rename(&temporary, &file)
    };
    write().inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}
