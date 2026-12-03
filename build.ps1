# Build Terminute (release) and drop a fresh Terminute.exe at the repo root.
# Usage:  .\build.ps1
$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
$cargo = "$env:USERPROFILE\.cargo\bin\cargo.exe"
if (-not (Test-Path $cargo)) { $cargo = "cargo" }  # fall back to PATH

npm --prefix "$root\ui" run build
& $cargo build --release -p terminute-app --manifest-path "$root\Cargo.toml"
Copy-Item "$root\target\release\terminute-app.exe" "$root\Terminute.exe" -Force

Write-Host "Terminute.exe updated -> $root\Terminute.exe" -ForegroundColor Green
