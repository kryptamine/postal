#!/usr/bin/env bash
# Prints the Homebrew formula of a release: formula.sh v0.28.0 SHA256SUMS
set -euo pipefail

archives=https://github.com/kryptamine/postal/releases/download/$1
sums=$2

sha() {
	awk -v name="postal-$1.tar.gz" '
		$2 == name { print $1; found = 1 }
		END { if (!found) { print "no checksum of " name > "/dev/stderr"; exit 1 } }
	' "$sums"
}

# Assigned one by one: set -e does not see a failure inside the heredoc.
mac_arm=$(sha aarch64-apple-darwin)
mac_intel=$(sha x86_64-apple-darwin)
linux_arm=$(sha aarch64-unknown-linux-gnu)
linux_intel=$(sha x86_64-unknown-linux-gnu)

cat <<EOF
# Written by the release workflow of kryptamine/postal from scripts/formula.sh.
class Postal < Formula
  desc "Keyboard-driven mail client for the terminal"
  homepage "https://postalmail.dev"
  license "MIT"

  on_macos do
    on_arm do
      url "$archives/postal-aarch64-apple-darwin.tar.gz"
      sha256 "$mac_arm"
    end
    on_intel do
      url "$archives/postal-x86_64-apple-darwin.tar.gz"
      sha256 "$mac_intel"
    end
  end

  on_linux do
    on_arm do
      url "$archives/postal-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "$linux_arm"
    end
    on_intel do
      url "$archives/postal-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "$linux_intel"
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
