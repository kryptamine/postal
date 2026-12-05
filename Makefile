.DEFAULT_GOAL := help

.PHONY: help launcher build run demo-build demo media stills install dist fmt lint deny test coverage mutants mutants-diff nvim sanitize rendered-diff brand landing landing-dev check

# Homebrew's llvm is keg-only: its clang tools are not on PATH by default.
LLVM := /opt/homebrew/opt/llvm/bin
CLANG_FORMAT ?= $(or $(shell command -v clang-format),$(LLVM)/clang-format)
CLANG_TIDY ?= $(or $(shell command -v clang-tidy),$(LLVM)/clang-tidy)
TARGET ?= $(shell rustc -vV | sed -n 's/^host: //p')
DIST := postal-$(TARGET)
# The keychain grants an item to the signing team and this identifier: once
# changed, every user allows access again. See docs/adr/0029.
IDENTIFIER := dev.postalmail.postal
INSTALLED := $(or $(CARGO_INSTALL_ROOT),$(CARGO_HOME),$(HOME)/.cargo)/bin/postal
# The mailto: launcher a macOS postal carries (docs/adr/0034), built here and
# never on a user's machine; none for Linux.
APP := target/$(TARGET)/launcher/Postal.app
LAUNCHER := $(if $(filter %-apple-darwin,$(TARGET)),$(abspath target/$(TARGET)/launcher/Postal.zip))
ICON := assets/brand/postal-app-icon-macos-1024.png
ICONSET := target/$(TARGET)/launcher/AppIcon.iconset
SWIFT_TARGET := $(subst aarch64,arm64,$(firstword $(subst -, ,$(TARGET))))-apple-macos13.0

help: ## list every target
	@grep -E '^[a-z-]+:.*## ' $(MAKEFILE_LIST) | awk -F':.*## ' '{printf "  %-13s %s\n", $$1, $$2}'

build: ## build the release binary
	cargo build --release

run: ## run the release build
	cargo run --release

demo-build:
	cargo build --release --bins --example demo

demo: demo-build ## run postal over the demo mailbox, touching nothing of your own
	target/release/examples/demo target/release/postal

media: demo-build ## record the landing page's videos from demo/tapes with VHS
	for tape in demo/tapes/*.tape; do \
		[ "$$tape" = demo/tapes/setup.tape ] || vhs "$$tape" || exit 1; \
	done

stills: demo-build ## shoot the landing page's screenshots in your Ghostty (macOS)
	demo/stills.sh

# A Developer ID signs the build as a release, so the keychain stops asking
# after each rebuild; else it stays ad-hoc. A postal first on PATH elsewhere is
# replaced too, by a rename that keeps a running one on the file it opened.
install: $(if $(LAUNCHER),launcher) ## install a release postal in ~/.cargo/bin and over the one on PATH
	POSTAL_LAUNCHER=$(LAUNCHER) cargo install --path . --locked --force
	@if security find-identity -v -p codesigning 2>/dev/null | grep -q 'Developer ID Application'; then \
		codesign --force --sign 'Developer ID Application' --identifier $(IDENTIFIER) \
			--options runtime $(INSTALLED); \
	fi
	@echo "postal: $(INSTALLED)"
	@found=$$(command -v postal); \
	if [ -n "$$found" ] && [ "$$(realpath "$$found")" != "$$(realpath $(INSTALLED))" ]; then \
		target=$$(realpath "$$found"); \
		cp $(INSTALLED) "$$target.new" && mv -f "$$target.new" "$$target" && \
		echo "postal: $$target"; \
	fi

# install.sh reads the binary from $(DIST)/postal in this archive.
# SIGN, when set, is run on the binary and the identifier before it is packed.
dist: ## pack the release archive of postal for TARGET
	$(if $(LAUNCHER),$(MAKE) launcher TARGET=$(TARGET) SIGN=$(SIGN))
	POSTAL_LAUNCHER=$(LAUNCHER) cargo build --release --locked --target $(TARGET)
	rm -rf dist/$(DIST) && mkdir -p dist/$(DIST)
	cp target/$(TARGET)/release/postal LICENSE THIRD_PARTY_LICENSES.md README.md dist/$(DIST)/
	$(if $(SIGN),$(SIGN) dist/$(DIST)/postal $(IDENTIFIER))
	tar -czf dist/$(DIST).tar.gz -C dist $(DIST)
	cd dist && shasum -a 256 $(DIST).tar.gz > $(DIST).tar.gz.sha256

# SIGN, when set, signs and notarizes the app as it does the binary; else ad-hoc.
launcher: ## build the macOS mailto: launcher postal carries
	rm -rf $(dir $(APP)) && mkdir -p $(APP)/Contents/MacOS $(APP)/Contents/Resources $(ICONSET)
	cp macos/Info.plist $(APP)/Contents/
	for size in 16 32 128 256 512; do \
		sips -z $$size $$size $(ICON) --out $(ICONSET)/icon_$${size}x$${size}.png >/dev/null && \
		sips -z $$((size * 2)) $$((size * 2)) $(ICON) --out $(ICONSET)/icon_$${size}x$${size}@2x.png >/dev/null || exit 1; \
	done
	iconutil -c icns $(ICONSET) -o $(APP)/Contents/Resources/AppIcon.icns
	swiftc -O -target $(SWIFT_TARGET) macos/*.swift -o $(APP)/Contents/MacOS/postal-mailto
	$(if $(SIGN),$(SIGN) $(APP) dev.postalmail.app,codesign --force --sign - $(APP))
	ditto -c -k --keepParent $(APP) $(LAUNCHER)

fmt: ## format the Rust, the C++ and the Lua
	cargo fmt
	$(CLANG_FORMAT) -i cpp/*
	$(MAKE) -C nvim fmt

lint: ## fail on unformatted code, a clippy lint or a clang-tidy check
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	$(CLANG_FORMAT) --dry-run --Werror cpp/*
	$(CLANG_TIDY) --quiet cpp/*.cpp

deny: ## check the dependencies' advisories, licenses and sources
	cargo deny check

# nextest runs the tests of every binary in parallel; cargo test runs one
# binary after another (91 s against 28 s on 12 cores).
test: ## run every Rust test (needs cargo-nextest)
	cargo nextest run

coverage: ## report the lines the tests run, in target/llvm-cov/html (needs cargo-llvm-cov)
	cargo llvm-cov nextest --html
	@echo "coverage: target/llvm-cov/html/index.html"

# Each mutant rebuilds and runs the whole suite, so a run names one file.
mutants: ## list the changes to FILE no test notices (needs cargo-mutants)
	@test -n "$(FILE)" || { echo "usage: make mutants FILE=src/mail/connection/backoff.rs"; exit 1; }
	cargo mutants --file $(FILE)

# Mutates only the lines this branch changed, uncommitted ones included,
# and writes to target/ so a layer run in mutants.out/ is kept (ADR 0042).
# A diff config such as mnemonicPrefix renames a/ and b/, which cargo-mutants
# needs to find the files. Three jobs: each mutant builds and runs the suite.
mutants-diff: ## list the changes in this branch no test notices (needs cargo-mutants)
	@mkdir -p target
	git diff --src-prefix=a/ --dst-prefix=b/ $$(git merge-base main HEAD) > target/mutants.diff
	cargo mutants --in-diff target/mutants.diff --output target --jobs 3

nvim: ## format, lint and smoke-test the Neovim plugin
	$(MAKE) -C nvim check

sanitize: ## lay out every cached HTML mail under ASan and UBSan
	scripts/sanitize.sh

rendered-diff: ## diff laid-out HTML mails between BASE (default main) and the working tree
	python3 -B scripts/rendered-diff.py $(if $(BASE),--base $(BASE)) $(if $(COLS),--cols $(COLS)) $(if $(CACHE),--cache $(CACHE)) $(if $(DIFF),--diff)

brand: ## write the design tokens and draw the logo files in assets/brand
	uv run scripts/tokens.py
	uv run scripts/brand.py

landing: ## lint, type-check and build the landing page
	cd landing && pnpm install --frozen-lockfile && pnpm lint && pnpm check && pnpm build

landing-dev: ## serve the landing page at http://localhost:4321, reloading on edits
	cd landing && pnpm install --frozen-lockfile && pnpm dev

check: lint deny test mutants-diff nvim ## the gate before a commit
