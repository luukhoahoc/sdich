#!/usr/bin/env bash
# package.sh: packs target/release into an installer and a zip in dist/. For Git Bash on Windows,
# with Inno Setup 6.
set -euo pipefail
cd "$(dirname "$0")/../.."
name=sdich-windows-x86_64
files=dist/$name
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
rm -rf dist
mkdir -p "$files"
cp target/release/sdich.exe target/release/sdich-daemon.exe "$files"
cp LICENSE "$files/LICENSE.txt"
PYTHONUTF8=1 python packaging/licenses.py >"$files/THIRD-PARTY.txt"

# Inno Setup does not come with Vietnamese. Its authors keep this file beside the source.
curl -fsSL -o dist/Vietnamese.isl https://raw.githubusercontent.com/jrsoftware/issrc/is-6_7_1/Files/Languages/Unofficial/Vietnamese.isl
echo "130222e3473bd646c4925b55a2504c9b68f134ce522f095763be9dcd298f6a7a *dist/Vietnamese.isl" | sha256sum -c -

# Git Bash would take an option that starts with a slash for a path.
MSYS2_ARG_CONV_EXCL='*' "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" /Qp "/DVersion=$version" \
  "/DFiles=$(cygpath -w "$PWD/$files")" "/DVietnamese=$(cygpath -w "$PWD/dist/Vietnamese.isl")" \
  "$(cygpath -w packaging/windows/sdich.iss)"
(cd dist && 7z a -bso0 "$name.zip" "$name")
rm -r "$files" dist/Vietnamese.isl
(cd dist && sha256sum "$name"* && ls -l)
