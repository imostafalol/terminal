#!/usr/bin/env bash
# Build Parsi Terminal for Windows (x64, x86, arm64) from Linux:
#   sudo apt install gcc-mingw-w64-x86-64 gcc-mingw-w64-i686 nsis zip
#   rustup target add x86_64-pc-windows-gnu i686-pc-windows-gnu aarch64-pc-windows-gnullvm
#   arm64 also needs llvm-mingw (github.com/mstorsjo/llvm-mingw) at the END of PATH.
# Usage: ./scripts/build-cross.sh [x64] [x86] [arm64]   (default: all)
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
ARCHES=("$@")
[ $# -eq 0 ] && ARCHES=(x64 x86 arm64)
mkdir -p dist
for A in "${ARCHES[@]}"; do
  case $A in
    x64)   T=x86_64-pc-windows-gnu ;;
    x86)   T=i686-pc-windows-gnu ;;
    arm64) T=aarch64-pc-windows-gnullvm ;;
  esac
  if [ $A = arm64 ]; then
    # the huge `windows` crate needs less RAM this way
    cargo build -j1 --release --target $T --config 'profile.release.package.windows.opt-level=1' --config 'profile.release.package.windows.codegen-units=16'
  else
    cargo build --release --target $T
  fi
  EXE="target/$T/release/parsiterminal.exe"
  ( cd installer && makensis -V2 -DVERSION="$VERSION" -DARCH="$A" -DEXEPATH="..\\$(echo $EXE | tr / '\\')" parsiterminal.nsi )
  rm -rf dist/portable && mkdir -p dist/portable
  cp "$EXE" README.md LICENSE dist/portable/
  ( cd dist/portable && zip -q -9 "../ParsiTerminal-$VERSION-portable-$A.zip" * )
  rm -rf dist/portable
done
ls -la dist
