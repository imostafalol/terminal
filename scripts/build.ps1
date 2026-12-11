# Build Parsi Terminal on Windows.
# Needs: Rust (https://rustup.rs) and, for the installer, NSIS (https://nsis.sourceforge.io)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
cargo build --release --target x86_64-pc-windows-msvc
New-Item -ItemType Directory -Force dist | Out-Null
$nsis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $nsis) { $nsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
if (Test-Path $nsis) {
  & $nsis "/DVERSION=$version" "/DEXEPATH=..\target\x86_64-pc-windows-msvc\release\parsiterminal.exe" installer\parsiterminal.nsi
} else {
  Write-Host "NSIS not found - skipping installer"
}
Write-Host "Done: target\x86_64-pc-windows-msvc\release\parsiterminal.exe"
