#!/usr/bin/env bash
# macos.sh: makes dist/sdich-macos.dmg with sdich.app, one app for Apple silicon and Intel. Runs on
# macOS. Set SDICH_SIGN to the name of a certificate to sign with it: macOS then keeps the permission
# of the user across updates. Without it the signature is ad hoc.
set -euo pipefail
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
targets=(aarch64-apple-darwin x86_64-apple-darwin)

rustup target add "${targets[@]}"
for target in "${targets[@]}"; do
  cargo build --release --locked --target "$target" -p sdich-app -p sdich-cli
done

rm -rf dist
app=dist/image/sdich.app/Contents
mkdir -p "$app/MacOS" "$app/Resources" dist/sdich.iconset
for program in sdich sdich-daemon; do
  lipo -create target/{aarch64,x86_64}-apple-darwin/release/"$program" -output "$app/MacOS/$program"
done
sed "s/VERSION/$version/g" packaging/macos/Info.plist >"$app/Info.plist"
for size in 16 32 128 256 512; do
  sips -z $size $size packaging/macos/icon.png --out "dist/sdich.iconset/icon_${size}x$size.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) packaging/macos/icon.png \
    --out "dist/sdich.iconset/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns dist/sdich.iconset -o "$app/Resources/sdich.icns"
cp LICENSE "$app/Resources/LICENSE"
python3 packaging/licenses.py >"$app/Resources/THIRD-PARTY.txt"

identity=${SDICH_SIGN:--}
codesign --force --sign "$identity" "$app/MacOS/sdich"
codesign --force --sign "$identity" dist/image/sdich.app
codesign --verify --strict --verbose=2 dist/image/sdich.app

ln -s /Applications dist/image/Applications
hdiutil create -volname sdich -srcfolder dist/image -format UDZO -ov dist/sdich-macos.dmg
rm -r dist/image dist/sdich.iconset
(cd dist && shasum -a 256 sdich-macos.dmg >SHA256SUMS && cat SHA256SUMS)
