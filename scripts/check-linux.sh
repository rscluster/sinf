#!/usr/bin/env bash
# Local Linux CI entry point. Mirrors the main checks from .github/workflows/CI.yml.
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

echo "==> rustfmt"
cargo fmt --all -- --check

echo "==> check (default features)"
cargo check --all-targets --locked

echo "==> check (all features)"
cargo check --all-targets --all-features --locked

echo "==> clippy (default features)"
cargo clippy --all-targets --locked -- -D warnings

echo "==> clippy (all features)"
cargo clippy --all-targets --all-features --locked -- -D warnings

echo "==> tests (default features)"
cargo test --locked

echo "==> tests (all features)"
cargo test --all-features --locked

echo "==> docs"
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked

if cargo audit --version >/dev/null 2>&1; then
    echo "==> cargo audit"
    cargo audit
else
    echo "==> cargo audit skipped (cargo-audit is not installed)"
fi

echo "Linux checks passed."
