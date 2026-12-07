## What & why

<!-- What does this change, and why? -->

Closes #

## Checks

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `stellar contract build` (or `bash scripts/build.sh`)
- [ ] New/changed behaviour has tests: happy path, auth failure, and every new error path (soroban-sdk testutils, no network)

## Contract impact

<!-- Answer each line; write "none" where it doesn't apply. -->

- **Storage / TTL:** <!-- new or changed keys, instance vs persistent vs temporary, TTL extension -->
- **Auth:** <!-- who must require_auth for what; any change to admin / oracle / arbiter / committee powers -->
- **Events:** <!-- events added, removed, or with changed topics/data (indexers depend on these) -->
- **Errors / public interface:** <!-- new error codes, changed function signatures or return types -->
- [ ] README.md / ARCHITECTURE.md updated for any of the above
