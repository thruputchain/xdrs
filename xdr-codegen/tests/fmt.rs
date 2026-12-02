//! Tests of `xdr_codegen::fmt`.

use std::path::{Path, PathBuf};

use xdr_codegen::fmt::format;

/// Checks that `src` formats to `expected`, and the properties every
/// formatting has.
#[track_caller]
fn check(src: &str, expected: &str) {
    let formatted = format(src);
    pretty(&formatted, expected);
    invariants(src, &formatted);
}

#[track_caller]
fn pretty(formatted: &str, expected: &str) {
    assert!(
        formatted == expected,
        "formatted:\n{formatted}\nexpected:\n{expected}"
    );
}

/// Formatting changes only whitespace, and formatting again changes nothing.
#[track_caller]
fn invariants(src: &str, formatted: &str) {
    let text = |s: &str| s.split_whitespace().collect::<String>();
    assert_eq!(text(src), text(formatted), "changed more than whitespace");
    pretty(&format(formatted), formatted);
}

#[test]
fn braces() {
    check(
        "\
struct Point {
int x;
        int y;
    };
enum Color { RED = 0,
GREEN = 1,
BLUE = 2 };
typedef struct {
Point corner;
struct {
unsigned int width;
} size;
} Box;
",
        "\
struct Point {
  int x;
  int y;
};
enum Color { RED = 0,
  GREEN = 1,
  BLUE = 2 };
typedef struct {
  Point corner;
  struct {
    unsigned int width;
  } size;
} Box;
",
    );
}

#[test]
fn brace_on_its_own_line() {
    check(
        "\
struct Point
  {
    int x;
  }
  ;
",
        "\
struct Point
{
  int x;
}
;
",
    );
}

#[test]
fn unions() {
    check(
        "\
union Result switch (Status status) {
  case OK:
  case PARTIAL:
      struct {
          opaque hash[32];
      } ok;
  case REJECTED: void;
  default:
      void;
  };
",
        "\
union Result switch (Status status) {
case OK:
case PARTIAL:
  struct {
    opaque hash[32];
  } ok;
case REJECTED: void;
default:
  void;
};
",
    );
}

#[test]
fn nested_unions() {
    check(
        "\
struct Envelope {
union switch (int v)
{
case 0:
union switch (bool ok) {
case TRUE:
int value;
case FALSE:
void;
} inner;
}
body;
};
",
        "\
struct Envelope {
  union switch (int v)
  {
  case 0:
    union switch (bool ok) {
    case TRUE:
      int value;
    case FALSE:
      void;
    } inner;
  }
  body;
};
",
    );
}

/// `case` and `default` are labels only in a union.
#[test]
fn labels_outside_unions() {
    check(
        "\
struct S {
int case;
int default;
};
",
        "\
struct S {
  int case;
  int default;
};
",
    );
}

#[test]
fn namespaces() {
    check(
        "\
namespace outer {
  namespace inner
  {
    const N = 1;
    struct S {
    int a;
    };
  }
  typedef int T;
}
",
        "\
namespace outer {
namespace inner
{
const N = 1;
struct S {
  int a;
};
}
typedef int T;
}
",
    );
}

#[test]
fn programs() {
    check(
        "\
program Calc {
version CalcV1 {
void null(void) = 0;
int add(int, int) = 1;
}
= 1;
version CalcV2
{
int add(int, int) = 1;
} = 2;
}
= 0x20000001;
",
        "\
program Calc {
  version CalcV1 {
    void null(void) = 0;
    int add(int, int) = 1;
  }
  = 1;
  version CalcV2
  {
    int add(int, int) = 1;
  } = 2;
}
= 0x20000001;
",
    );
}

#[test]
fn brackets() {
    check(
        "\
program P {
  version V {
    Result first(Hash,
  Height) = 1;
    Result second(Hash,
           Height,
     unsigned int) =
        2;
    Result third(
Hash, Height) = 3;
    Result fourth(
                Hash,
                Height
    ) = 4;
  } = 1;
} = 2;
struct S {
\tHash hashes<
\t\tMAX>;
\tunsigned\tint matrix[ROWS
\t][COLS];
};
",
        "\
program P {
  version V {
    Result first(Hash,
                 Height) = 1;
    Result second(Hash,
                  Height,
                  unsigned int) =
    2;
    Result third(
      Hash, Height) = 3;
    Result fourth(
      Hash,
      Height
      ) = 4;
  } = 1;
} = 2;
struct S {
  Hash hashes<
    MAX>;
  unsigned\tint matrix[ROWS
                           ][COLS];
};
",
    );
}

#[test]
fn continuation_lines() {
    check(
        "\
typedef unsigned
    hyper Height;
const MAX =
    10;
enum E {
  A
    = 1,
  B =
    2
};
",
        "\
typedef unsigned
hyper Height;
const MAX =
10;
enum E {
  A
  = 1,
  B =
  2
};
",
    );
}

#[test]
fn comments() {
    check(
        "\
// At the top.
struct S {
// Before a field.
int a; // after a field
/* One line. */ int b;
    /* Several lines,
       lined up with the text. */
    int c;
        /*
         * Starred.
         */
        int d;
/*
no indentation to keep
*/
// Before the end.
};
union U switch (int v) {
// Before the first case.
case 0:
// Before an arm.
int a;
// Before the next case.
case 1: // after a label
void;
// Before the end.
};
enum E {
// Before a member.
A = 1, // after a member
// Before the last member.
B = 2
// Before the end.
};
",
        "\
// At the top.
struct S {
  // Before a field.
  int a; // after a field
  /* One line. */ int b;
  /* Several lines,
     lined up with the text. */
  int c;
  /*
   * Starred.
   */
  int d;
  /*
  no indentation to keep
  */
  // Before the end.
};
union U switch (int v) {
  // Before the first case.
case 0:
  // Before an arm.
  int a;
  // Before the next case.
case 1: // after a label
  void;
  // Before the end.
};
enum E {
  // Before a member.
  A = 1, // after a member
  // Before the last member.
  B = 2
  // Before the end.
};
",
    );
}

/// Brackets, braces and keywords in comments are not code.
#[test]
fn comments_are_not_code() {
    check(
        "\
struct S {
int a; // {
int b; /* ( */
/* }
union { case */ int c;
/* { */ int d; /* ( */ int e; // [
int f;
};
",
        "\
struct S {
  int a; // {
  int b; /* ( */
  /* }
  union { case */ int c;
  /* { */ int d; /* ( */ int e; // [
  int f;
};
",
    );
}

#[test]
fn trailing_comment_continued() {
    check(
        "\
struct S {
        int a;    // This comment
                  // goes on,
                  // and on.
        // This one is on its own.
        int b; // So is
          // this one.
        int c; // A blank line

               // ends it.
};
",
        "\
struct S {
  int a;    // This comment
            // goes on,
            // and on.
  // This one is on its own.
  int b; // So is
  // this one.
  int c; // A blank line

  // ends it.
};
",
    );
}

#[test]
fn literals() {
    check(
        "\
%#include \"types.hh\"
namespace ns {
struct S {
%  // passed through {
int a;
};
/*
% not a literal in a comment
*/
}
",
        "\
%#include \"types.hh\"
namespace ns {
struct S {
%  // passed through {
  int a;
};
/*
% not a literal in a comment
*/
}
",
    );
}

/// A `%` line is passed through to C++, where its trailing spaces can
/// matter, as in a raw string.
#[test]
fn literals_keep_trailing_whitespace() {
    check(
        "%const char *s = R\"(a  \n%b)\";\t\nint a;  \n",
        "%const char *s = R\"(a  \n%b)\";\t\nint a;\n",
    );
}

/// An indented line that begins with `%` is an error. It is not moved to
/// the start of the line, where it would be a `%` line: the braces in it
/// would count when formatting it, and not when formatting the result.
#[test]
fn indented_literals() {
    check("  %{\nint a;\n", "  %{\nint a;\n");
    check(
        "struct S {\n\t%}  \nint a;\n};\n",
        "struct S {\n\t%}  \n  int a;\n};\n",
    );
}

#[test]
fn blank_lines_and_trailing_whitespace() {
    check(
        "\n\n  \nstruct S {  \n\n\n\tint a;\t\n  \n\n};\r\n\n/*\n\n\n*/\n \n\n",
        "struct S {\n\n  int a;\n\n};\n\n/*\n\n*/\n",
    );
    check("const A = 1;", "const A = 1;\n");
    check("", "");
    check("\n \n", "");
}

/// Unbalanced or meaningless input is still reindented, and nothing in it
/// is lost.
#[test]
fn malformed() {
    check("}\n  } ) ] >\nint a;\n", "}\n} ) ] >\nint a;\n");
    check(
        "struct S {\nint f(int,\n};\nconst A = 1;\n",
        "struct S {\n  int f(int,\n};\nconst A = 1;\n",
    );
    check(
        "union U switch (int v) {\ncase 0\nint a;\n",
        "union U switch (int v) {\ncase 0\nint a;\n",
    );
    check(
        "/* never closed\n  struct S {\n",
        "/* never closed\n  struct S {\n",
    );
    check("  \u{feff}héllo { wörld\n}\n", "\u{feff}héllo { wörld\n}\n");
}

fn x_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("{}: {e}", dir.display()))
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            x_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "x") {
            out.push(path);
        }
    }
}

/// Columns are counted with tab stops every 8 columns.
#[test]
fn tabs() {
    check(
        "\tint\tf(int,\n\t\t\tint) = 1;\n",
        "int\tf(int,\n          int) = 1;\n",
    );
    check("\t   /* a\n\t      b */\n", "/* a\n   b */\n");
}

/// The invariants hold for this workspace's `.x` files, and for those in
/// the directories listed, separated by `:`, in `XDRC_CORPUS`.
#[test]
fn corpus() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for dir in ["xdr-codegen/check", "rpc/xdr"] {
        x_files(&workspace.join(dir), &mut files);
    }
    assert!(!files.is_empty());
    let corpus = std::env::var("XDRC_CORPUS").unwrap_or_default();
    for dir in corpus.split(':').filter(|d| !d.is_empty()) {
        x_files(Path::new(dir), &mut files);
    }
    for path in &files {
        let src = std::fs::read_to_string(path).unwrap();
        let formatted = format(&src);
        let text = |s: &str| s.split_whitespace().collect::<String>();
        assert!(
            text(&src) == text(&formatted),
            "{}: changed more than whitespace",
            path.display()
        );
        assert!(
            format(&formatted) == formatted,
            "{}: formatting again changes it",
            path.display()
        );
    }
    eprintln!("formatted {} files", files.len());
}
