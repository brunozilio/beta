.PHONY: check plugins-linux-x64 plugins-linux-arm64 plugins-darwin-x64 plugins-darwin-arm64 board run engine engine-linux npm compile compile-engine sdk plugins linux linux-x86_64 linux-aarch64 sdk-check hooks deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
VARIABLE := $(shell echo "$(NAME)" | tr a-z- A-Z_)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins
CHOSEN ?= $(notdir $(wildcard cli/plugins/*))
BUN := $(shell command -v bun 2>/dev/null)
BOARD := cli/native/development-workflow/web

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test
	$(if $(BUN),cd $(BOARD) && bun test,@echo "bun is not installed; the board's tests were skipped")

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

run:
	cargo run --release -p cli --bin program --features bundled

compile: compile-engine
	cargo build --release -p cli --bin program --features bundled
	mkdir -p "$(BINDIR)"
	cp "$(TARGET_DIR)/release/program" "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"
	$(if $(BUN),$(MAKE) --no-print-directory board,@echo "bun is not installed; the board was not built")
	$(MAKE) --no-print-directory plugins

board:
	bun build --compile $(BOARD)/server/main.ts --outfile "$(BINDIR)/.$(NAME)-board.new"
	mv -f "$(BINDIR)/.$(NAME)-board.new" "$(BINDIR)/$(NAME)-board"
	@echo "$(NAME)-board -> $(BINDIR)/$(NAME)-board"

compile-engine:
	cargo build --release -p stdio --bin engine
	mkdir -p "$(BINDIR)"
	cp "$(TARGET_DIR)/release/engine" "$(BINDIR)/.$(NAME)-engine.new"
	mv -f "$(BINDIR)/.$(NAME)-engine.new" "$(BINDIR)/$(NAME)-engine"
	@echo "$(NAME)-engine -> $(BINDIR)/$(NAME)-engine"

sdk: compile-engine
	cd sdk/typescript && npm ci && npm run build && cd dist/link && npm link
	@echo "@$(NAME)/sdk -> $(abspath sdk/typescript); in a channel run npm link @$(NAME)/sdk"

plugins:
	$(if $(strip $(CHOSEN)),cargo build --release $(addprefix -p ,$(CHOSEN)))
	for plugin in $(CHOSEN); do $(MAKE) --no-print-directory installed-$$plugin; done

plugins-linux-x64 plugins-linux-arm64 plugins-darwin-x64 plugins-darwin-arm64: plugins-%:
	$(eval TRIPLE := $(patsubst $*:%,%,$(filter $*:%,$(ENGINE_TARGETS))))
	cargo build --release --target $(TRIPLE) $(if $(findstring linux,$*),--config 'target.$(TRIPLE).linker="rust-lld"') $(addprefix -p ,$(CHOSEN))
	mkdir -p dist/plugins
	for plugin in $(CHOSEN); do \
		stage="dist/plugins/.$$plugin-$*"; \
		rm -rf "$$stage" && mkdir -p "$$stage" && \
		install -m 644 "cli/plugins/$$plugin/plugin.toml" "$$stage/plugin.toml" && \
		install -m 755 "$(TARGET_DIR)/$(TRIPLE)/release/$$plugin" "$$stage/$$plugin" && \
		COPYFILE_DISABLE=1 tar -czf "dist/plugins/$$plugin-$*.tar.gz" -C "$$stage" plugin.toml "$$plugin" && \
		rm -rf "$$stage" || exit 1; \
	done
	@echo "$(CHOSEN) -> dist/plugins/"

plugin-%:
	cargo build --release -p $*
	$(MAKE) --no-print-directory installed-$*

installed-%:
	mkdir -p "$(PLUGINS)/$*"
	cp "cli/plugins/$*/plugin.toml" "$(PLUGINS)/$*/plugin.toml"
	cp "$(TARGET_DIR)/release/$*" "$(PLUGINS)/$*/.$*.new"
	mv -f "$(PLUGINS)/$*/.$*.new" "$(PLUGINS)/$*/$*"
	rm -f "$(PLUGINS)/$*/source"
	@echo "$* -> $(PLUGINS)/$* (restart $(NAME) to use it)"

linux: linux-x86_64 linux-aarch64

linux-x86_64 linux-aarch64: linux-%:
	cargo build --release --target $*-unknown-linux-musl --config 'target.$*-unknown-linux-musl.linker="rust-lld"' -p cli --bin program --features bundled
	mkdir -p dist/linux
	cp "$(TARGET_DIR)/$*-unknown-linux-musl/release/program" "dist/linux/.$(NAME)-$*.new"
	mv -f "dist/linux/.$(NAME)-$*.new" "dist/linux/$(NAME)-$*"
	@echo "$(NAME) -> dist/linux/$(NAME)-$*"

sdk-check:
	cargo build -p stdio --bin engine
	cd sdk/typescript && npm ci && $(VARIABLE)_BINARY="$(abspath $(TARGET_DIR))/debug/engine" npm test

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
