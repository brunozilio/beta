.PHONY: check engine engine-linux npm compile sdk-check hooks deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
VARIABLE := $(shell echo "$(NAME)" | tr a-z- A-Z_)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)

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

compile:
	cargo build --release -p stdio --bin engine
	mkdir -p "$(BINDIR)"
	cp "$(TARGET_DIR)/release/engine" "$(BINDIR)/.$(NAME)-engine.new"
	mv -f "$(BINDIR)/.$(NAME)-engine.new" "$(BINDIR)/$(NAME)-engine"
	@echo "$(NAME)-engine -> $(BINDIR)/$(NAME)-engine"
	cd sdk/typescript && npm ci && npm run build && cd dist/link && npm link
	@echo "@$(NAME)/sdk -> $(abspath sdk/typescript); in a channel run npm link @$(NAME)/sdk"

sdk-check:
	cargo build -p stdio --bin engine
	cd sdk/typescript && npm ci && $(VARIABLE)_BINARY="$(abspath $(TARGET_DIR))/debug/engine" npm test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
