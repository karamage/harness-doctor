## Summary

<!-- Briefly describe what this PR changes and why. -->

## Verification Checklist

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --locked --all-targets -- -D warnings`
- [ ] `cargo test --locked`
- [ ] `cargo run --locked -- doctor . --fail-on warning --require-complete` exits `0`
- [ ] Updated `docs/rules.md`, `docs/rules.en.md`, and `examples/ready/` (if rules changed)
- [ ] Preserved read-only / zero-network / zero-content-leakage / `harness-doctor/v1` invariants
