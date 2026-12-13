.PHONY: run check hooks compile plugins linux linux-x86_64 linux-aarch64 deliver desktop desktop-run desktop-check desktop-bundle desktop-linux

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins
CHOSEN ?= $(notdir $(wildcard plugins/*))

run:
	cargo run --release -p cli --bin program --features bundled

compile:
	cargo build --release -p cli --bin program --features bundled
	mkdir -p "$(BINDIR)"
	cp target/release/program "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"
	$(MAKE) --no-print-directory plugins

plugins:
	$(if $(strip $(CHOSEN)),cargo build --release $(addprefix -p ,$(CHOSEN)))
	for plugin in $(CHOSEN); do $(MAKE) --no-print-directory installed-$$plugin; done

plugin-%:
	cargo build --release -p $*
	$(MAKE) --no-print-directory installed-$*

installed-%:
	mkdir -p "$(PLUGINS)/$*"
	cp "plugins/$*/plugin.toml" "$(PLUGINS)/$*/plugin.toml"
	cp "$(TARGET_DIR)/release/$*" "$(PLUGINS)/$*/.$*.new"
	mv -f "$(PLUGINS)/$*/.$*.new" "$(PLUGINS)/$*/$*"
	@echo "$* -> $(PLUGINS)/$* (restart $(NAME) to use it)"

linux: linux-x86_64 linux-aarch64

linux-x86_64 linux-aarch64: linux-%:
	cargo build --release --target $*-unknown-linux-musl --config 'target.$*-unknown-linux-musl.linker="rust-lld"' -p cli --bin program --features bundled
	mkdir -p dist/linux
	cp "$(TARGET_DIR)/$*-unknown-linux-musl/release/program" "dist/linux/.$(NAME)-$*.new"
	mv -f "dist/linux/.$(NAME)-$*.new" "dist/linux/$(NAME)-$*"
	@echo "$(NAME) -> dist/linux/$(NAME)-$*"

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

hooks:
	git config core.hooksPath .githooks

desktop:
	cd desktop && cargo build --release -p beta-desktop --features desk/bundled

desktop-run:
	cd desktop && cargo run --release -p beta-desktop --features desk/bundled -- "$(CURDIR)"

desktop-check:
	cd desktop && cargo fmt --all --check
	cd desktop && cargo clippy --all-targets -- -D warnings
	cd desktop && cargo test

desktop-bundle: desktop
	rm -rf "dist/$(NAME).app"
	mkdir -p "dist/$(NAME).app/Contents/MacOS"
	cp desktop/assets/Info.plist "dist/$(NAME).app/Contents/Info.plist"
	cp desktop/target/release/beta-desktop "dist/$(NAME).app/Contents/MacOS/beta-desktop"
	codesign --force --sign - "dist/$(NAME).app"
	@echo "$(NAME) desktop -> dist/$(NAME).app"

desktop-linux:
	docker run --rm -v "$(CURDIR):/beta" -v beta-desktop-target:/target -e CARGO_TARGET_DIR=/target -w /beta/desktop rust:1-bookworm sh -c '\
	  apt-get update -qq && apt-get install -y -qq libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev \
	  libx11-xcb-dev libxcb1-dev libfontconfig-dev libfreetype-dev pkg-config clang cmake >/dev/null && \
	  cargo build -p beta-desktop && cargo test'

deliver:
	sh scripts/deliver.sh
