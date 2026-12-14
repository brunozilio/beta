.PHONY: run check engine engine-linux npm sdk-check hooks compile plugins linux linux-x86_64 linux-aarch64 deliver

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

HOST_OS := $(shell uname -s | tr A-Z a-z)
HOST_CPU := $(subst aarch64,arm64,$(subst x86_64,x64,$(shell uname -m)))
ENGINE_TARGETS := linux-x64:x86_64-unknown-linux-musl linux-arm64:aarch64-unknown-linux-musl darwin-x64:x86_64-apple-darwin darwin-arm64:aarch64-apple-darwin

engine:
	cargo build --release -p stdio --bin engine
	mkdir -p "dist/engine/$(HOST_OS)-$(HOST_CPU)"
	cp "$(TARGET_DIR)/release/engine" "dist/engine/$(HOST_OS)-$(HOST_CPU)/.$(NAME)-engine.new"
	mv -f "dist/engine/$(HOST_OS)-$(HOST_CPU)/.$(NAME)-engine.new" "dist/engine/$(HOST_OS)-$(HOST_CPU)/$(NAME)-engine"
	@echo "$(NAME)-engine -> dist/engine/$(HOST_OS)-$(HOST_CPU)/$(NAME)-engine"

engine-linux: engine-linux-x64 engine-linux-arm64

engine-linux-x64 engine-linux-arm64 engine-darwin-x64 engine-darwin-arm64: engine-%:
	$(eval TRIPLE := $(patsubst $*:%,%,$(filter $*:%,$(ENGINE_TARGETS))))
	cargo build --release --target $(TRIPLE) $(if $(findstring linux,$*),--config 'target.$(TRIPLE).linker="rust-lld"') -p stdio --bin engine
	mkdir -p "dist/engine/$*"
	cp "$(TARGET_DIR)/$(TRIPLE)/release/engine" "dist/engine/$*/.$(NAME)-engine.new"
	mv -f "dist/engine/$*/.$(NAME)-engine.new" "dist/engine/$*/$(NAME)-engine"
	@echo "$(NAME)-engine -> dist/engine/$*/$(NAME)-engine"

npm: engine
	cd sdk/typescript && npm ci && npm run build
	sh scripts/npm.sh

sdk-check:
	cargo build -p stdio --bin engine
	cd sdk/typescript && npm ci && BETA_BINARY="$(abspath $(TARGET_DIR))/debug/engine" npm test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
