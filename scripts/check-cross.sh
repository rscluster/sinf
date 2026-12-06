#!/usr/bin/env bash
# Compile-checks every target used by CI. This is a compile-only cross-check:
# native tests still run in the CI VMs/runners.
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-Dwarnings"

targets=(
    x86_64-unknown-linux-gnu
    i686-unknown-linux-gnu
    aarch64-unknown-linux-gnu
    armv7-unknown-linux-gnueabihf
    arm-unknown-linux-gnueabihf
    x86_64-unknown-linux-musl
    aarch64-unknown-linux-musl
    armv7-unknown-linux-musleabihf
    arm-unknown-linux-musleabihf
    aarch64-linux-android
    armv7-linux-androideabi
    x86_64-linux-android
    i686-linux-android
    x86_64-apple-darwin
    aarch64-apple-darwin
    aarch64-apple-ios-sim
    x86_64-pc-windows-msvc
    x86_64-unknown-freebsd
    x86_64-unknown-netbsd
)
if [[ -n "${SINF_CROSS_TARGETS:-}" ]]; then
    read -r -a targets <<<"$SINF_CROSS_TARGETS"
fi

if command -v rustup >/dev/null 2>&1; then
    installed="$(rustup target list --installed)"
    missing=0
    for target in "${targets[@]}"; do
        if ! grep -qx "$target" <<<"$installed"; then
            echo "missing target: $target (run: rustup target add $target)" >&2
            missing=1
        fi
    done
    if [[ $missing -ne 0 ]]; then
        exit 1
    fi
fi

for target in "${targets[@]}"; do
    echo "==> check $target"
    cargo check --target "$target" --locked
    cargo check --target "$target" --no-default-features --locked
    cargo check --target "$target" --all-features --locked

    if [[ "$target" == *apple* ]]; then
        cargo check --target "$target" --no-default-features --features apple-sandbox --locked
        cargo check --target "$target" --no-default-features --features system,apple-sandbox --locked
    fi
done

echo "Cross-target compile checks passed."
