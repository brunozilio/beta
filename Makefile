.PHONY: run check hooks compile deliver

BINDIR ?= $(HOME)/.local/bin
NAME := $(shell sed -n 's/^name = "\(.*\)"$$/\1/p' brand.toml)
PROVIDERS ?= claude,chatgpt,copilot,grok,antigravity
PUBLIC = -p builtin -p commands -p cli --no-default-features

run:
	cargo run --release -p cli --bin program --no-default-features --features bundled,$(PROVIDERS)

compile:
	cargo build --release -p cli --bin program --no-default-features --features bundled,$(PROVIDERS)
	mkdir -p "$(BINDIR)"
	cp target/release/program "$(BINDIR)/.$(NAME).new"
	mv -f "$(BINDIR)/.$(NAME).new" "$(BINDIR)/$(NAME)"
	@echo "$(NAME) -> $(BINDIR)/$(NAME)"

check:
	cargo fmt --check
	cargo clippy --all-targets -- -D warnings
	cargo test
	cargo clippy $(PUBLIC) --all-targets -- -D warnings
	cargo test $(PUBLIC)

hooks:
	git config core.hooksPath .githooks

deliver:
	sh scripts/deliver.sh
