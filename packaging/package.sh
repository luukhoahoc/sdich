#!/usr/bin/env bash
# package.sh: packs target/release into dist/sdich-linux-x86_64.tar.gz. The folders in the archive fit
# ~/.local and /usr.
set -euo pipefail
cd "$(dirname "$0")/.."
name=sdich-linux-x86_64
rm -rf dist
install -Dm755 target/release/sdich target/release/sdich-daemon -t "dist/$name/bin"
install -Dm644 assets/sdich.desktop -t "dist/$name/share/applications"
install -Dm644 assets/sdich.svg -t "dist/$name/share/icons/hicolor/scalable/apps"
install -Dm644 LICENSE -t "dist/$name/share/licenses/sdich"
python3 packaging/licenses.py >"dist/$name/share/licenses/sdich/THIRD-PARTY.txt"
tar -C dist --sort=name --owner=0 --group=0 --numeric-owner -czf "dist/$name.tar.gz" "$name"
rm -r "dist/$name"
(cd dist && sha256sum "$name.tar.gz" >SHA256SUMS && cat SHA256SUMS)
