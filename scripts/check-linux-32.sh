#!/usr/bin/env bash
# Compile-checks 32-bit Linux targets.
# Runtime tests still need a 32-bit root filesystem, QEMU or real 32-bit hardware.
set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."

export RUSTFLAGS="${RUSTFLAGS:+$RUSTFLAGS }-Dwarnings"

targets=(
    i686-unknown-linux-gnu
    armv7-unknown-linux-gnueabihf
    arm-unknown-linux-gnueabihf
    armv7-unknown-linux-musleabihf
    arm-unknown-linux-musleabihf
)
if [[ -n "${SINF_32BIT_TARGETS:-}" ]]; then
    read -r -a targets <<<"$SINF_32BIT_TARGETS"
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
    echo "==> check $target (default features)"
    cargo check --target "$target" --all-targets --locked

    echo "==> check $target (all features)"
    cargo check --target "$target" --all-targets --all-features --locked
done

echo "32-bit compile checks passed."
