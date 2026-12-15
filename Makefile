.PHONY: board check hooks compile dist dist-linux-x64 dist-linux-arm64 dist-darwin-x64 dist-darwin-arm64 deliver

PLUGIN := development-workflow
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
VERSION := $(shell sed -n 's/^version = "\(.*\)"$$/\1/p' Cargo.toml)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins
DIST_TARGETS := linux-x64:x86_64-unknown-linux-musl linux-arm64:aarch64-unknown-linux-musl darwin-x64:x86_64-apple-darwin darwin-arm64:aarch64-apple-darwin

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test

compile:
	cargo build --release --bin $(PLUGIN)
	mkdir -p "$(PLUGINS)/$(PLUGIN)"
	sed 's/^version = ".*"$$/version = "$(VERSION)"/' plugin.toml >"$(PLUGINS)/$(PLUGIN)/.plugin.toml.new"
	mv -f "$(PLUGINS)/$(PLUGIN)/.plugin.toml.new" "$(PLUGINS)/$(PLUGIN)/plugin.toml"
	cp "$(TARGET_DIR)/release/$(PLUGIN)" "$(PLUGINS)/$(PLUGIN)/.$(PLUGIN).new"
	mv -f "$(PLUGINS)/$(PLUGIN)/.$(PLUGIN).new" "$(PLUGINS)/$(PLUGIN)/$(PLUGIN)"
	@echo "$(PLUGIN) $(VERSION) -> $(PLUGINS)/$(PLUGIN) (restart $(NAME) to use it)"

dist: dist-linux-x64 dist-linux-arm64 dist-darwin-x64 dist-darwin-arm64

dist-linux-x64 dist-linux-arm64 dist-darwin-x64 dist-darwin-arm64: dist-%:
	$(eval TRIPLE := $(patsubst $*:%,%,$(filter $*:%,$(DIST_TARGETS))))
	cargo build --release --target $(TRIPLE) $(if $(findstring linux,$*),--config 'target.$(TRIPLE).linker="rust-lld"') --bin $(PLUGIN)
	rm -rf "dist/$*"
	mkdir -p "dist/$*"
	sed 's/^version = ".*"$$/version = "$(VERSION)"/' plugin.toml >"dist/$*/plugin.toml"
	cp "$(TARGET_DIR)/$(TRIPLE)/release/$(PLUGIN)" "dist/$*/$(PLUGIN)"
	chmod 644 "dist/$*/plugin.toml"
	chmod 755 "dist/$*/$(PLUGIN)"
	COPYFILE_DISABLE=1 tar -czf "dist/.$(PLUGIN)-$*.tar.gz.new" -C "dist/$*" plugin.toml $(PLUGIN)
	mv -f "dist/.$(PLUGIN)-$*.tar.gz.new" "dist/$(PLUGIN)-$*.tar.gz"
	@echo "$(PLUGIN) $(VERSION) -> dist/$(PLUGIN)-$*.tar.gz"

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh

board:
	cd web && bun test && bun server/main.ts
