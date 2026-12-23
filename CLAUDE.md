## Before pushing

Run all three, and fix what they report; CI runs the same checks.

```
cargo fmt --check
cargo clippy --locked --workspace --all-features --all-targets -- -D warnings
cargo clippy-strict
```

`cargo clippy-strict` (an alias in `.cargo/config.toml`) forbids what can
panic, or silently change a value, in library and binary code: `unwrap`,
`expect`, `panic!`, indexing, unchecked arithmetic and lossy casts. It also
forbids holding a lock past its last use (`significant_drop_tightening`).

- Anything a peer, a client or a file controls is an error, never a panic.
- Do not add an error variant, a `Result` or an `Option` for a case that
  cannot happen.
- Fix the code where the fix is at least as clear as what it replaces. A
  fallback or saturating arithmetic that only quiets the lint is not a fix.
- Where the direct code is the clearest, keep it, and mark the narrowest item
  `#[expect(clippy::<lint>, reason = "<why>")]`, which fails
  once it no longer applies.
