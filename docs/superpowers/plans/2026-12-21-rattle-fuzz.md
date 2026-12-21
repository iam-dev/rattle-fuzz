# RattleFuzz implementation plan

Use Superpowers executing-plans in this checkout. Build a Rust CLI with serde JSON, SHA-256 and one Linux child per case.

1. Exercise rf init, wrapper emission and invalid manifests in tests/cli.rs. Run cargo test to observe failure. Implement project loading, bounds checks and example templates in src/project.rs and templates/. Verify repeated init preserves edits.
2. Add tests for IDs, statuses, timeouts, rejects and deterministic fixtures using a temporary executable. Implement dispatch in src/main.rs and child handling in src/runner.rs. Run cargo test after each change.
3. Exercise rounding and clear failures, confirmation, ID changes, schema mismatch and warnings. Implement seeded generation, reduction and durable replay in src/cases.rs and src/runner.rs. Check exact minimized records.
4. Check generated Rattle against the pinned harness. Provide a native trial script, run portable tests, cargo fmt --check and cargo clippy, and document native results separately in README.md.
