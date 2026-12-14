.PHONY: check hooks compile deliver

PLUGIN := provider-github-copilot
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
VERSION := $(shell sed -n 's/^version = "\(.*\)"$$/\1/p' Cargo.toml)
TARGET_DIR = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
PLUGINS ?= $(HOME)/.$(NAME)/plugins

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

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
