# Local Windows CI entry point. Mirrors the main checks from .github/workflows/CI.yml.
$ErrorActionPreference = "Stop"

Set-Location (Join-Path $PSScriptRoot "..")

if (-not $env:RUSTFLAGS) {
    $env:RUSTFLAGS = "-Dwarnings"
}

function Assert-Success {
    if ($LASTEXITCODE -ne 0) {
        exit $LASTEXITCODE
    }
}

Write-Host "==> rustfmt"
cargo fmt --all -- --check
Assert-Success

Write-Host "==> check (default features)"
cargo check --all-targets --locked
Assert-Success

Write-Host "==> check (all features)"
cargo check --all-targets --all-features --locked
Assert-Success

Write-Host "==> clippy (default features)"
cargo clippy --all-targets --locked -- -D warnings
Assert-Success

Write-Host "==> clippy (all features)"
cargo clippy --all-targets --all-features --locked -- -D warnings
Assert-Success

Write-Host "==> tests (default features)"
cargo test --locked
Assert-Success

Write-Host "==> tests (all features)"
cargo test --all-features --locked
Assert-Success

cargo audit --version *> $null
if ($LASTEXITCODE -eq 0) {
    Write-Host "==> cargo audit"
    cargo audit
    Assert-Success
}
else {
    Write-Host "==> cargo audit skipped (cargo-audit is not installed)"
}

Write-Host "Windows checks passed."
