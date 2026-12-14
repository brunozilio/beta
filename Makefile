.PHONY: run check engine sdk-check hooks compile plugins linux linux-x86_64 linux-aarch64 deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins
CHOSEN ?= $(notdir $(wildcard channels/cli/plugins/*))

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
	cp "channels/cli/plugins/$*/plugin.toml" "$(PLUGINS)/$*/plugin.toml"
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

engine:
	cargo build --release -p stdio --bin engine
	mkdir -p dist/engine
	cp "$(TARGET_DIR)/release/engine" "dist/engine/.$(NAME)-engine.new"
	mv -f "dist/engine/.$(NAME)-engine.new" "dist/engine/$(NAME)-engine"
	@echo "$(NAME)-engine -> dist/engine/$(NAME)-engine"

sdk-check:
	cargo build -p stdio --bin engine
	cd sdk/typescript && npm ci && BETA_BINARY="$(abspath $(TARGET_DIR))/debug/engine" npm test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
