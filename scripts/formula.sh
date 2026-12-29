#!/usr/bin/env bash
# Prints the Homebrew formula of a release: formula.sh v0.28.0 SHA256SUMS
set -euo pipefail

tag=$1
sums=$2

archive() {
	local name=postal-$1.tar.gz sha
	sha=$(awk -v name="$name" '$2 == name { print $1 }' "$sums")
	if ! [[ $sha =~ ^[0-9a-f]{64}$ ]]; then
		echo "formula.sh: no checksum of $name in $sums" >&2
		return 1
	fi

	printf '      url "https://github.com/kryptamine/postal/releases/download/%s/%s"\n' "$tag" "$name"
	printf '      sha256 "%s"' "$sha"
}

# Assigned one by one: set -e does not see a failure inside the heredoc.
mac_arm=$(archive aarch64-apple-darwin)
mac_intel=$(archive x86_64-apple-darwin)
linux_arm=$(archive aarch64-unknown-linux-gnu)
linux_intel=$(archive x86_64-unknown-linux-gnu)

cat <<EOF
# Written by the release workflow of kryptamine/postal from scripts/formula.sh.
class Postal < Formula
  desc "Keyboard-driven mail client for the terminal"
  homepage "https://postalmail.dev"
  license "MIT"

  on_macos do
    on_arm do
$mac_arm
    end
    on_intel do
$mac_intel
    end
  end

  on_linux do
    on_arm do
$linux_arm
    end
    on_intel do
$linux_intel
    end
  end

  def install
    bin.install "postal"
    doc.install "THIRD_PARTY_LICENSES.md"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/postal --version")
  end
end
EOF
