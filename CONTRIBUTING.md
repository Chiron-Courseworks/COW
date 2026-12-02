# Contributing

## Build and test

    cargo fmt --check
    cargo clippy --all-targets -- -D warnings
    cargo test
    python3 -m unittest discover -s python/tests

All four must pass before a change is proposed.

## Guidelines

- Commit subjects use Conventional Commit style (`fix: ...`, `feat: ...`,
  `docs: ...`).
- Tests use synthetic fixtures only; never commit real model weights or
  third-party data. Keep tests fast: independent cases go in separate tests so
  they run in parallel.
- Code comments state what an item does (its behavior and contract), not the
  history or circumstances around it.
- Lossless round-trip and fail-closed verification are invariants: a change
  must never weaken them.

## Licensing of contributions

This project is licensed under AGPL-3.0-only (see `LICENSE`) and is also
offered under a commercial license (see `COMMERCIAL-LICENSE.md`).

By submitting a contribution you agree that it is accepted under
AGPL-3.0-only, and you grant the project owner, Matthew D. Murphy, and Chiron
Courseworks a perpetual, worldwide, non-exclusive, royalty-free right to also
distribute your contribution under the project's commercial license. You
confirm you have the right to make the contribution and to grant this right.
