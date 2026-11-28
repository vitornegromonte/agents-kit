<!-- Managed by agent-kit. Project-specific changes belong in CLAUDE.md under "Project notes". -->

# Rust rules
<!-- Starter content: none of your existing rules cover Rust. -->

- Run `cargo fmt` and `cargo clippy -- -D warnings` before declaring done.
- No `unwrap` or `expect` in library code; use `thiserror` in libraries and `anyhow` in binaries.
- Every `unsafe` block needs a `// SAFETY:` comment stating the invariant.
- Prefer iterators and borrowing over cloning.
- Document public items.
- Test with `cargo test`, including doc tests.
