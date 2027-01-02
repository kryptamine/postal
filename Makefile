.DEFAULT_GOAL := help

.PHONY: help launcher build run demo-build demo media stills install dist fmt lint lint-cpp lint-sh deny test coverage mutants mutants-diff nvim sanitize rendered-diff brand landing landing-dev check

# Homebrew's llvm is keg-only: its clang tools are not on PATH by default.
LLVM := /opt/homebrew/opt/llvm/bin
CLANG_FORMAT ?= $(or $(shell command -v clang-format),$(LLVM)/clang-format)
CLANG_TIDY ?= $(or $(shell command -v clang-tidy),$(LLVM)/clang-tidy)
TARGET ?= $(shell rustc -vV | sed -n 's/^host: //p')
DIST := postal-$(TARGET)
# The keychain grants an item to the signing team and this identifier: once
# changed, every user allows access again. See docs/adr/0029.
IDENTIFIER := dev.postalmail.postal
# The mailto: launcher a macOS postal carries (docs/adr/0034), built here and
# never on a user's machine; none for Linux.
LAUNCHER := $(if $(filter %-apple-darwin,$(TARGET)),$(abspath target/$(TARGET)/launcher/Postal.zip))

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
	for frame in tour:0.5 search:10 labels:5.6 compose:12 agent:6; do \
		name=$${frame%:*}; \
		ffmpeg -v error -y -ss $${frame#*:} -i landing/public/media/$$name.mp4 \
			-frames:v 1 landing/src/assets/posters/$$name.png || exit 1; \
	done
	ffmpeg -v error -y -i landing/public/media/tour.mp4 \
		-vf "fps=12,scale=1200:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=64:stats_mode=diff[p];[b][p]paletteuse=dither=none:diff_mode=rectangle" \
		assets/tour.gif

stills: demo-build ## shoot the landing page's screenshots in your Ghostty (macOS)
	demo/stills.sh

install: $(if $(LAUNCHER),launcher) ## install a release postal in ~/.cargo/bin and over the one on PATH
	@scripts/install-local.sh "$(LAUNCHER)" $(IDENTIFIER)

# install.sh reads the binary from $(DIST)/postal in this archive.
# SIGN, when set, is run on the binary and the identifier before it is packed.
dist: $(if $(LAUNCHER),launcher) ## pack the release archive of postal for TARGET
	POSTAL_LAUNCHER=$(LAUNCHER) cargo build --release --locked --target $(TARGET)
	rm -rf dist/$(DIST) && mkdir -p dist/$(DIST)
	cp target/$(TARGET)/release/postal LICENSE THIRD_PARTY_LICENSES.md README.md dist/$(DIST)/
	$(if $(SIGN),$(SIGN) dist/$(DIST)/postal $(IDENTIFIER))
	tar -czf dist/$(DIST).tar.gz -C dist $(DIST)
	cd dist && shasum -a 256 $(DIST).tar.gz > $(DIST).tar.gz.sha256

launcher: ## build the macOS mailto: launcher postal carries
	@SIGN=$(SIGN) macos/launcher.sh $(TARGET) $(LAUNCHER)

fmt: ## format the Rust, the C++ and the Lua
	cargo fmt
	$(CLANG_FORMAT) -i cpp/*
	$(MAKE) -C nvim fmt

lint: lint-cpp lint-sh ## fail on unformatted code or a clippy, clang-tidy or shellcheck finding
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings

lint-cpp: ## fail on unformatted C++ or a clang-tidy check
	$(CLANG_FORMAT) --dry-run --Werror cpp/*
	$(CLANG_TIDY) --quiet cpp/*.cpp

lint-sh: ## fail on a shellcheck finding in any shell script
	shellcheck $$(git ls-files '*.sh' ':!vendor') nvim/scripts/postal-stub

deny: ## check the dependencies' advisories, licenses and sources
	cargo deny check

# nextest runs the tests of every binary in parallel; cargo test runs one
# binary after another. How many at once is in .config/nextest.toml.
test: ## run every Rust test (needs cargo-nextest)
	cargo nextest run

coverage: ## report the lines the tests run, in target/llvm-cov/html (needs cargo-llvm-cov)
	cargo llvm-cov nextest --html
	@echo "coverage: target/llvm-cov/html/index.html"

# Each mutant rebuilds and runs the whole suite, so a run names one file.
mutants: ## list the changes to FILE no test notices (needs cargo-mutants)
	@test -n "$(FILE)" || { echo "usage: make mutants FILE=src/mail/connection/backoff.rs"; exit 1; }
	cargo mutants --file $(FILE)

# Run by hand before a release, not for a pull request: each mutant rebuilds
# and runs the suite (ADR 0042). Writes to target/ to keep a layer's mutants.out/.
# cargo-mutants needs a/ and b/, which a config such as mnemonicPrefix renames.
mutants-diff: SINCE ?= $(shell git describe --tags --abbrev=0 --match 'v*' origin/main)
mutants-diff: ## list the changes since the last release no test notices (needs cargo-mutants)
	@mkdir -p target
	git diff --src-prefix=a/ --dst-prefix=b/ $$(git merge-base $(SINCE) HEAD) > target/mutants.diff
	NEXTEST_TEST_THREADS=num-cpus cargo mutants --in-diff target/mutants.diff --output target --jobs 3

nvim: ## lint and smoke-test the Neovim plugin
	$(MAKE) -C nvim check

sanitize: ## lay out every cached HTML mail under ASan and UBSan
	scripts/sanitize.sh

rendered-diff: ## diff laid-out HTML mails between BASE (default the merge base) and the working tree
	python3 -B scripts/rendered-diff.py $(if $(BASE),--base $(BASE)) $(if $(COLS),--cols $(COLS)) $(if $(CACHE),--cache $(CACHE)) $(if $(DIFF),--diff)

brand: ## write the design tokens and draw the logo files in assets/brand
	uv run scripts/tokens.py
	uv run scripts/brand.py

landing: ## lint, type-check and build the landing page
	cd landing && pnpm install --frozen-lockfile && pnpm lint && pnpm check && pnpm build

landing-dev: ## serve the landing page at http://localhost:4321, reloading on edits
	cd landing && pnpm install --frozen-lockfile && pnpm dev

check: lint deny test nvim ## the gate before a push, run once over the final code
