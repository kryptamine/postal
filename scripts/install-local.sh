#!/usr/bin/env bash
# Installs a release postal in ~/.cargo/bin, carrying LAUNCHER when given, and
# over a postal first on PATH elsewhere: a rename keeps a running one on the
# file it opened. A Developer ID signs it, so the keychain stops asking.
set -euo pipefail

launcher=$1
identifier=$2
root=$(cd "$(dirname "$0")/.." && pwd)
# shellcheck source=scripts/step.sh
. "$root/scripts/step.sh"

installed=${CARGO_INSTALL_ROOT:-${CARGO_HOME:-$HOME/.cargo}}/bin/postal

if [ -n "$launcher" ]; then
	step build "cargo install, release, launcher embedded"
else
	step build "cargo install, release"
fi
POSTAL_LAUNCHER=$launcher cargo install --path "$root" --locked --force

if grep -q 'Developer ID Application' <<<"$(security find-identity -v -p codesigning 2>/dev/null)"; then
	step sign "Developer ID Application, $identifier"
	quiet codesign --force --sign 'Developer ID Application' --identifier "$identifier" \
		--options runtime "$installed"
fi

step installed "$("$installed" --version)"
note cargo "$(shown "$installed")"
found=$(command -v postal || true)
if [ -n "$found" ] && [ "$(realpath "$found")" != "$(realpath "$installed")" ]; then
	replaced=$(realpath "$found")
	cp "$installed" "$replaced.new"
	mv -f "$replaced.new" "$replaced"
	note PATH "$(shown "$replaced"), first on PATH, replaced"
fi
