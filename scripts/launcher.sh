#!/usr/bin/env bash
# Builds the macOS mailto: launcher postal carries (docs/adr/0034) for TARGET
# into the zip ZIP. SIGN, when set, signs and notarizes the app as it does the
# binary; else it is signed ad hoc.
set -euo pipefail

target=$1
zip=$2
root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=scripts/step.sh
. "$root/scripts/step.sh"

out=$(dirname "$zip")
app=$out/Postal.app
iconset=$out/AppIcon.iconset
icon=$root/assets/brand/postal-app-icon-macos-1024.png
arch=${target%%-*}
swift_target=${arch/aarch64/arm64}-apple-macos13.0

step launcher "Postal.app for $target"
rm -rf "$out"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" "$iconset"
cp "$root/macos/Info.plist" "$app/Contents/"

for size in 16 32 128 256 512; do
	quiet sips -z "$size" "$size" "$icon" --out "$iconset/icon_${size}x${size}.png"
	quiet sips -z $((size * 2)) $((size * 2)) "$icon" --out "$iconset/icon_${size}x${size}@2x.png"
done
quiet iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
note icon "AppIcon.icns, 16 to 1024 px"

quiet swiftc -O -target "$swift_target" "$root"/macos/*.swift -o "$app/Contents/MacOS/postal-mailto"
note mailto "postal-mailto for $swift_target"

if [ -n "${SIGN:-}" ]; then
	"$SIGN" "$app" dev.postalmail.app
	note sign "Developer ID, notarized"
else
	quiet codesign --force --sign - "$app"
	note sign "ad hoc"
fi

quiet ditto -c -k --keepParent "$app" "$zip"
note pack "${zip#"$root"/}"
